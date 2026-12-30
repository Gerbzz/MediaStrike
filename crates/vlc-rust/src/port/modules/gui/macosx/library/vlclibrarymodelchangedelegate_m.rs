//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryModelChangeDelegate.m`
//! (and its companion interface `VLCLibraryModelChangeDelegate.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryModelChangeDelegate.m`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).
//!
//! Coalesces/throttles repeated change notifications targeting the library model itself while
//! dispatching item-specific notifications immediately, and emits `<name>Loading` / `<name>Finished`
//! lifecycle notifications whenever a model notification is re-triggered before its throttle
//! interval elapses.

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// User-info key storing the notification name inside a scheduled throttle timer.
pub const VLC_TIMER_NOTIFICATION_NAME_USER_INFO_KEY: &str = "notificationName";

/// User-info key storing the notification object inside a scheduled throttle timer.
pub const VLC_TIMER_NOTIFICATION_OBJECT_USER_INFO_KEY: &str = "notificationObject";

/// Suffix appended to a throttled notification name when a long-running update starts.
pub const VLC_LONG_NOTIFICATION_NAME_START_SUFFIX: &str = "Loading";

/// Suffix appended to a throttled notification name when a long-running update finishes.
pub const VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX: &str = "Finished";

/// Default throttle interval in seconds (`0.5` seconds in upstream `VLCLibraryModelChangeDelegate`).
pub const DEFAULT_THROTTLE_INTERVAL_SECS: f64 = 0.5;

/// Default throttle interval expressed in `VlcTick` microseconds (`500_000` ticks).
pub const DEFAULT_THROTTLE_INTERVAL_TICKS: VlcTick = vlc_tick_from_ms(500);

/// Notification emitted by [`NotificationCenter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification<T> {
    pub name: String,
    pub object: T,
}

/// Sink interface mirroring Cocoa's `NSNotificationCenter` posting API.
pub trait NotificationCenter<T> {
    /// Post a notification with `name` and associated `object`.
    fn post_notification(&mut self, name: &str, object: T);
}

/// In-memory recording [`NotificationCenter`] used by default when no custom center is provided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultNotificationCenter<T> {
    notifications: Vec<Notification<T>>,
}

impl<T> Default for DefaultNotificationCenter<T> {
    fn default() -> Self {
        Self {
            notifications: Vec::new(),
        }
    }
}

impl<T> DefaultNotificationCenter<T> {
    /// Create an empty recording notification center.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inspect all posted notifications in chronological order.
    pub fn notifications(&self) -> &[Notification<T>] {
        &self.notifications
    }

    /// Drain and return all posted notifications.
    pub fn take_notifications(&mut self) -> Vec<Notification<T>> {
        std::mem::take(&mut self.notifications)
    }

    /// Clear all recorded notifications.
    pub fn clear(&mut self) {
        self.notifications.clear();
    }
}

impl<T> NotificationCenter<T> for DefaultNotificationCenter<T> {
    fn post_notification(&mut self, name: &str, object: T) {
        self.notifications.push(Notification {
            name: name.to_string(),
            object,
        });
    }
}

/// User-info payload attached to a scheduled [`ThrottleTimer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerUserInfo<T> {
    pub notification_name: String,
    pub notification_object: T,
}

impl<T> TimerUserInfo<T> {
    /// Look up string-valued metadata by upstream user-info key.
    pub fn get_str(&self, key: &str) -> Option<&str> {
        if key == VLC_TIMER_NOTIFICATION_NAME_USER_INFO_KEY {
            Some(self.notification_name.as_str())
        } else {
            None
        }
    }
}

/// Non-repeating timer handle scheduled when a model-level notification is throttled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottleTimer<T> {
    id: u64,
    fire_at: VlcTick,
    valid: bool,
    user_info: TimerUserInfo<T>,
}

impl<T> ThrottleTimer<T> {
    /// Unique monotonic timer identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Scheduled firing timestamp in `VlcTick` units.
    pub fn fire_at(&self) -> VlcTick {
        self.fire_at
    }

    /// Whether the timer is still active (not invalidated).
    pub fn is_valid(&self) -> bool {
        self.valid
    }

    /// Invalidate the timer so it will not fire.
    pub fn invalidate(&mut self) {
        self.valid = false;
    }

    /// Borrow the timer's `userInfo` dictionary fields.
    pub fn user_info(&self) -> &TimerUserInfo<T> {
        &self.user_info
    }
}

/// Delegate that throttles model-wide library change notifications while forwarding
/// item-specific notifications immediately.
#[derive(Debug, Clone)]
pub struct VlcLibraryModelChangeDelegate<T, C = DefaultNotificationCenter<T>> {
    model: T,
    throttle_interval: f64,
    notification_center: C,
    recent_notifications: HashMap<String, ThrottleTimer<T>>,
    long_notifications: HashSet<String>,
    current_tick: VlcTick,
    next_timer_id: u64,
}

impl<T> VlcLibraryModelChangeDelegate<T, DefaultNotificationCenter<T>>
where
    T: Clone + PartialEq,
{
    /// Equivalent to `-[VLCLibraryModelChangeDelegate initWithLibraryModel:]`.
    pub fn new(model: T) -> Self {
        Self::with_notification_center(model, DefaultNotificationCenter::new())
    }
}

impl<T, C> VlcLibraryModelChangeDelegate<T, C>
where
    T: Clone + PartialEq,
    C: NotificationCenter<T>,
{
    /// Create a delegate with an explicit [`NotificationCenter`] implementation.
    pub fn with_notification_center(model: T, notification_center: C) -> Self {
        Self {
            model,
            throttle_interval: DEFAULT_THROTTLE_INTERVAL_SECS,
            notification_center,
            recent_notifications: HashMap::new(),
            long_notifications: HashSet::new(),
            current_tick: VLC_TICK_0,
            next_timer_id: 1,
        }
    }

    /// Associated library model (`@property (readonly) VLCLibraryModel *model`).
    pub fn model(&self) -> &T {
        &self.model
    }

    /// Active throttle interval in seconds (`@property (readwrite) NSTimeInterval throttleInterval`).
    pub fn throttle_interval(&self) -> f64 {
        self.throttle_interval
    }

    /// Set the throttle interval in seconds. Rejects negative or non-finite values.
    pub fn set_throttle_interval(&mut self, interval_secs: f64) -> VlcResult<()> {
        if !interval_secs.is_finite() || interval_secs < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid throttle interval: {interval_secs}"
            )));
        }
        self.throttle_interval = interval_secs;
        Ok(())
    }

    /// Current throttle interval converted to `VlcTick` microseconds.
    pub fn throttle_interval_ticks(&self) -> VlcTick {
        let ticks = self.throttle_interval * (CLOCK_FREQ as f64);
        if !ticks.is_finite() || ticks <= 0.0 {
            0
        } else if ticks >= (i64::MAX as f64) {
            i64::MAX
        } else {
            ticks.round() as VlcTick
        }
    }

    /// Borrow the underlying notification center.
    pub fn notification_center(&self) -> &C {
        &self.notification_center
    }

    /// Mutably borrow the underlying notification center.
    pub fn notification_center_mut(&mut self) -> &mut C {
        &mut self.notification_center
    }

    /// Current virtual clock tick used for deterministic timer scheduling.
    pub fn current_tick(&self) -> VlcTick {
        self.current_tick
    }

    /// Currently pending throttled timers keyed by notification name.
    pub fn recent_notifications(&self) -> &HashMap<String, ThrottleTimer<T>> {
        &self.recent_notifications
    }

    /// Set of notification names that have emitted a `<name>Loading` notification.
    pub fn long_notifications(&self) -> &HashSet<String> {
        &self.long_notifications
    }

    /// Equivalent to `-[VLCLibraryModelChangeDelegate notifyChange:withObject:]`.
    ///
    /// If `object != self.model`, posts immediately without throttling. Otherwise, any
    /// existing pending timer for `notification_name` is invalidated, `<name>Loading` is
    /// emitted, `notification_name` is recorded in `long_notifications`, and a fresh
    /// non-repeating throttle timer is scheduled.
    pub fn notify_change(&mut self, notification_name: &str, object: T) {
        // If the object received is not the model then we are dealing with a notification carrying
        // a specific object (i.e. a media item) that is updated or deleted, do not throttle.
        if object != self.model {
            self.notification_center
                .post_notification(notification_name, object);
            return;
        }

        if let Some(existing_timer) = self.recent_notifications.get_mut(notification_name) {
            existing_timer.invalidate();
            let loading_notification =
                format!("{notification_name}{VLC_LONG_NOTIFICATION_NAME_START_SUFFIX}");
            self.notification_center
                .post_notification(&loading_notification, object.clone());
            self.long_notifications.insert(notification_name.to_string());
        }

        let timer_id = self.next_timer_id;
        self.next_timer_id = self.next_timer_id.saturating_add(1);
        let fire_at = self
            .current_tick
            .saturating_add(self.throttle_interval_ticks());

        let throttle_timer = ThrottleTimer {
            id: timer_id,
            fire_at,
            valid: true,
            user_info: TimerUserInfo {
                notification_name: notification_name.to_string(),
                notification_object: object,
            },
        };
        self.recent_notifications
            .insert(notification_name.to_string(), throttle_timer);
    }

    /// Equivalent to `-[VLCLibraryModelChangeDelegate throttleTimerFired:]`.
    ///
    /// Ignores `None`, invalidated, or superseded timer handles.
    pub fn throttle_timer_fired(&mut self, timer: Option<&ThrottleTimer<T>>) {
        let Some(timer) = timer else {
            return;
        };
        if !timer.is_valid() {
            return;
        }

        let notification_name = timer.user_info.notification_name.clone();
        let is_current_active_timer = self
            .recent_notifications
            .get(&notification_name)
            .is_some_and(|active| active.id == timer.id && active.valid);
        if !is_current_active_timer {
            return;
        }

        let notification_object = timer.user_info.notification_object.clone();
        self.recent_notifications.remove(&notification_name);
        self.notification_center
            .post_notification(&notification_name, notification_object.clone());

        if self.long_notifications.contains(&notification_name) {
            let finished_name =
                format!("{notification_name}{VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX}");
            self.notification_center
                .post_notification(&finished_name, notification_object);
        }
    }

    /// Advance the virtual clock by `delta` `VlcTick` units and fire all due timers
    /// in deterministic `(fire_at, id)` order.
    pub fn advance_time_by(&mut self, delta: VlcTick) -> VlcResult<usize> {
        if delta < 0 {
            return Err(VlcError::InvalidArg(format!(
                "cannot advance time by negative tick delta: {delta}"
            )));
        }

        self.current_tick = self.current_tick.saturating_add(delta);

        let mut due_timers: Vec<ThrottleTimer<T>> = self
            .recent_notifications
            .values()
            .filter(|timer| timer.valid && timer.fire_at <= self.current_tick)
            .cloned()
            .collect();
        due_timers.sort_by_key(|timer| (timer.fire_at, timer.id));

        let fired_count = due_timers.len();
        for timer in &due_timers {
            self.throttle_timer_fired(Some(timer));
        }
        Ok(fired_count)
    }

    /// Advance the virtual clock by `delta_secs` seconds and fire all due timers.
    pub fn advance_time_secs(&mut self, delta_secs: f64) -> VlcResult<usize> {
        if !delta_secs.is_finite() || delta_secs < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "cannot advance time by invalid seconds delta: {delta_secs}"
            )));
        }
        let ticks = (delta_secs * (CLOCK_FREQ as f64)).round() as VlcTick;
        self.advance_time_by(ticks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum MockObject {
        LibraryModel,
        MediaItem(u64),
    }

    #[test]
    fn constants_and_defaults_match_upstream() {
        assert_eq!(
            VLC_TIMER_NOTIFICATION_NAME_USER_INFO_KEY,
            "notificationName"
        );
        assert_eq!(
            VLC_TIMER_NOTIFICATION_OBJECT_USER_INFO_KEY,
            "notificationObject"
        );
        assert_eq!(VLC_LONG_NOTIFICATION_NAME_START_SUFFIX, "Loading");
        assert_eq!(VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX, "Finished");
        assert_eq!(DEFAULT_THROTTLE_INTERVAL_TICKS, 500_000);

        let mut delegate = VlcLibraryModelChangeDelegate::new(MockObject::LibraryModel);
        assert_eq!(delegate.model(), &MockObject::LibraryModel);
        assert_eq!(delegate.throttle_interval(), 0.5);
        assert_eq!(delegate.throttle_interval_ticks(), 500_000);
        assert!(delegate.set_throttle_interval(-0.1).is_err());
        assert!(delegate.set_throttle_interval(f64::NAN).is_err());
        assert!(delegate.set_throttle_interval(0.25).is_ok());
        assert_eq!(delegate.throttle_interval_ticks(), 250_000);
    }

    #[test]
    fn non_model_object_bypasses_throttling() {
        let mut delegate = VlcLibraryModelChangeDelegate::new(MockObject::LibraryModel);
        delegate.notify_change("VLCLibraryModelMediaItemUpdated", MockObject::MediaItem(42));

        assert!(delegate.recent_notifications().is_empty());
        assert!(delegate.long_notifications().is_empty());
        assert_eq!(
            delegate.notification_center().notifications(),
            &[Notification {
                name: "VLCLibraryModelMediaItemUpdated".to_string(),
                object: MockObject::MediaItem(42),
            }]
        );
    }

    #[test]
    fn single_model_notification_is_throttled_without_long_suffixes() {
        let mut delegate = VlcLibraryModelChangeDelegate::new(MockObject::LibraryModel);
        delegate.notify_change("VLCLibraryModelVideoMediaListReset", MockObject::LibraryModel);

        assert!(delegate.notification_center().notifications().is_empty());
        assert_eq!(delegate.recent_notifications().len(), 1);
        assert!(delegate.long_notifications().is_empty());

        // Not due yet at 499 ms.
        assert_eq!(delegate.advance_time_by(vlc_tick_from_ms(499)).unwrap(), 0);
        assert!(delegate.notification_center().notifications().is_empty());

        // Fires exactly at 500 ms.
        assert_eq!(delegate.advance_time_by(vlc_tick_from_ms(1)).unwrap(), 1);
        assert!(delegate.recent_notifications().is_empty());
        assert_eq!(
            delegate.notification_center().notifications(),
            &[Notification {
                name: "VLCLibraryModelVideoMediaListReset".to_string(),
                object: MockObject::LibraryModel,
            }]
        );
    }

    #[test]
    fn repeated_model_notifications_emit_loading_and_finished_and_ignore_stale_timer() {
        let mut delegate = VlcLibraryModelChangeDelegate::new(MockObject::LibraryModel);
        let name = "VLCLibraryModelAudioMediaListReset";

        delegate.notify_change(name, MockObject::LibraryModel);
        let first_timer = delegate
            .recent_notifications()
            .get(name)
            .expect("first timer scheduled")
            .clone();
        assert_eq!(
            first_timer
                .user_info()
                .get_str(VLC_TIMER_NOTIFICATION_NAME_USER_INFO_KEY),
            Some(name)
        );

        // Advance partway and re-notify with the model.
        assert_eq!(delegate.advance_time_by(vlc_tick_from_ms(200)).unwrap(), 0);
        delegate.notify_change(name, MockObject::LibraryModel);

        // Loading notification is emitted immediately and longNotifications tracks `name`.
        assert!(delegate.long_notifications().contains(name));
        assert_eq!(
            delegate.notification_center().notifications(),
            &[Notification {
                name: "VLCLibraryModelAudioMediaListResetLoading".to_string(),
                object: MockObject::LibraryModel,
            }]
        );

        // Firing None or the superseded first timer handle must be a no-op.
        delegate.throttle_timer_fired(None);
        delegate.throttle_timer_fired(Some(&first_timer));
        assert_eq!(delegate.notification_center().notifications().len(), 1);

        // Advancing 300ms reaches 500ms from start, still 200ms shy of the reset timer.
        assert_eq!(delegate.advance_time_by(vlc_tick_from_ms(300)).unwrap(), 0);
        // Advancing remaining 200ms fires the reset timer and emits main + Finished.
        assert_eq!(delegate.advance_time_by(vlc_tick_from_ms(200)).unwrap(), 1);

        assert_eq!(
            delegate.notification_center().notifications(),
            &[
                Notification {
                    name: "VLCLibraryModelAudioMediaListResetLoading".to_string(),
                    object: MockObject::LibraryModel,
                },
                Notification {
                    name: "VLCLibraryModelAudioMediaListReset".to_string(),
                    object: MockObject::LibraryModel,
                },
                Notification {
                    name: "VLCLibraryModelAudioMediaListResetFinished".to_string(),
                    object: MockObject::LibraryModel,
                },
            ]
        );
    }
}
