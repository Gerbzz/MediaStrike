//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/library/VLCLibraryModelChangeDelegate.h`
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under the GNU General Public License v2.0 or later
//!   (`GPL-2.0-or-later`; crate-wide pure-Rust target `LGPL-2.1-or-later`).
//!
//! Declares the `VLCLibraryModelChangeDelegate` interface, notification suffix
//! constants (`VLCLongNotificationNameStartSuffix`,
//! `VLCLongNotificationNameFinishSuffix`), and the deterministic
//! notification-throttling state machine for macOS media library model updates.

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::prelude::*;

/// Cocoa `NSTimeInterval` equivalent (duration in seconds).
pub type NSTimeInterval = f64;

/// Default throttle window in seconds (`0.5s` / `500 ms` upstream).
pub const VLC_LIBRARY_MODEL_DEFAULT_THROTTLE_INTERVAL: NSTimeInterval = 0.5;

/// Default throttle window in `VlcTick` microseconds (`500_000` ticks).
pub const VLC_LIBRARY_MODEL_DEFAULT_THROTTLE_TICKS: VlcTick = vlc_tick_from_ms(500);

/// Suffix appended to a notification name when repeated model updates trigger
/// an active loading burst (`"Loading"`).
pub const VLC_LONG_NOTIFICATION_NAME_START_SUFFIX: &str = "Loading";

/// Suffix appended to a notification name when a throttled long-running
/// update burst completes (`"Finished"`).
pub const VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX: &str = "Finished";

/// Upstream Objective-C symbol alias for [`VLC_LONG_NOTIFICATION_NAME_START_SUFFIX`].
#[allow(non_upper_case_globals)]
pub const VLCLongNotificationNameStartSuffix: &str = VLC_LONG_NOTIFICATION_NAME_START_SUFFIX;

/// Upstream Objective-C symbol alias for [`VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX`].
#[allow(non_upper_case_globals)]
pub const VLCLongNotificationNameFinishSuffix: &str = VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX;

/// User-info dictionary key for the notification name carried by a throttle timer.
pub const VLC_TIMER_NOTIFICATION_NAME_USER_INFO_KEY: &str = "notificationName";

/// User-info dictionary key for the notification object carried by a throttle timer.
pub const VLC_TIMER_NOTIFICATION_OBJECT_USER_INFO_KEY: &str = "notificationObject";

/// Forward-declared representation of `VLCLibraryModel` (`@class VLCLibraryModel;`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VLCLibraryModel {
    /// Stable model instance identifier used for identity comparison (`object == self.model`).
    pub id: u64,
    /// Human-readable model label for diagnostics.
    pub label: String,
}

impl VLCLibraryModel {
    /// Creates a new `VLCLibraryModel` handle with the given identity and label.
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

impl Default for VLCLibraryModel {
    fn default() -> Self {
        Self {
            id: 1,
            label: String::from("VLCLibraryModel"),
        }
    }
}

/// Object payload passed to [`VLCLibraryModelChangeDelegate::notify_change`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum VLCLibraryNotificationObject {
    /// Notification targeting a `VLCLibraryModel` instance by ID.
    Model(u64),
    /// Notification targeting a specific media/library item (unthrottled).
    Item { id: u64, kind: String },
    /// Arbitrary non-model payload (unthrottled).
    Custom(String),
}

impl VLCLibraryNotificationObject {
    /// Wraps a [`VLCLibraryModel`] as a model notification object.
    pub fn from_model(model: &VLCLibraryModel) -> Self {
        Self::Model(model.id)
    }

    /// Creates an item notification object.
    pub fn item(id: u64, kind: impl Into<String>) -> Self {
        Self::Item {
            id,
            kind: kind.into(),
        }
    }

    /// Returns `true` when this object refers to `model` (equivalent to `object == self.model`).
    pub fn is_model(&self, model: &VLCLibraryModel) -> bool {
        matches!(self, Self::Model(id) if *id == model.id)
    }
}

/// A notification emitted by [`VLCLibraryModelChangeDelegate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryNotification {
    /// Notification name (including `"Loading"` or `"Finished"` suffix when applicable).
    pub name: String,
    /// Target object associated with the notification.
    pub object: VLCLibraryNotificationObject,
    /// Logical timestamp (`VlcTick`) at which the notification was emitted.
    pub emitted_at: VlcTick,
}

impl fmt::Display for VLCLibraryNotification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} @ {}", self.name, self.emitted_at)
    }
}

/// Pending coalesce timer entry tracked per notification name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingThrottleTimer {
    timer_id: u64,
    fire_at: VlcTick,
    notification_name: String,
    notification_object: VLCLibraryNotificationObject,
}

/// Converts a Cocoa `NSTimeInterval` (seconds) into microsecond `VlcTick` units.
pub fn throttle_interval_to_ticks(interval_secs: NSTimeInterval) -> VlcResult<VlcTick> {
    if !interval_secs.is_finite() || interval_secs < 0.0 {
        return Err(VlcError::InvalidArg(format!(
            "throttleInterval must be finite and non-negative, got {interval_secs}"
        )));
    }
    let scaled = (interval_secs * (CLOCK_FREQ as f64)).round();
    if scaled >= (i64::MAX as f64) {
        return Ok(i64::MAX);
    }
    Ok(scaled as VlcTick)
}

/// Converts microsecond `VlcTick` units into Cocoa `NSTimeInterval` seconds.
pub fn ticks_to_throttle_interval(ticks: VlcTick) -> NSTimeInterval {
    if ticks <= 0 {
        0.0
    } else {
        (ticks as f64) / (CLOCK_FREQ as f64)
    }
}

/// Formats the start notification name for a long-running model update burst.
pub fn long_notification_start_name(base_name: &str) -> String {
    format!("{base_name}{VLC_LONG_NOTIFICATION_NAME_START_SUFFIX}")
}

/// Formats the finish notification name for a completed long-running model update burst.
pub fn long_notification_finish_name(base_name: &str) -> String {
    format!("{base_name}{VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX}")
}

/// Trait mirroring the public Objective-C interface of `VLCLibraryModelChangeDelegate`.
pub trait VLCLibraryNotificationDelegate {
    /// `@property (readonly) VLCLibraryModel *model;`
    fn model(&self) -> &VLCLibraryModel;

    /// `@property (readwrite) NSTimeInterval throttleInterval;`
    fn throttle_interval(&self) -> NSTimeInterval;

    /// Updates `throttleInterval`, validating finiteness and non-negativity.
    fn set_throttle_interval(&mut self, interval: NSTimeInterval) -> VlcResult<()>;

    /// `- (void)notifyChange:(NSString *)notificationName withObject:(id)object;`
    fn notify_change(
        &mut self,
        notification_name: &str,
        object: VLCLibraryNotificationObject,
        now: VlcTick,
    ) -> VlcResult<Vec<VLCLibraryNotification>>;
}

/// Pure-Rust implementation of `VLCLibraryModelChangeDelegate`.
///
/// Coalesces rapid repeated notifications targeting the associated [`VLCLibraryModel`]
/// over [`Self::throttle_interval`], emitting `<name>Loading` when a second update
/// arrives before the active timer expires and `<name>` + `<name>Finished` when the
/// coalesced burst settles. Notifications targeting specific items bypass throttling
/// and are emitted immediately.
#[derive(Debug, Clone)]
pub struct VLCLibraryModelChangeDelegate {
    model: VLCLibraryModel,
    throttle_interval: NSTimeInterval,
    throttle_ticks: VlcTick,
    recent_notifications: HashMap<String, PendingThrottleTimer>,
    long_notifications: HashSet<String>,
    history: Vec<VLCLibraryNotification>,
    next_timer_id: u64,
}

impl VLCLibraryModelChangeDelegate {
    /// Initializes a delegate bound to `model` with the default `0.5s` throttle interval
    /// (`- (instancetype)initWithLibraryModel:(VLCLibraryModel *)model;`).
    pub fn init_with_library_model(model: VLCLibraryModel) -> Self {
        Self {
            model,
            throttle_interval: VLC_LIBRARY_MODEL_DEFAULT_THROTTLE_INTERVAL,
            throttle_ticks: VLC_LIBRARY_MODEL_DEFAULT_THROTTLE_TICKS,
            recent_notifications: HashMap::new(),
            long_notifications: HashSet::new(),
            history: Vec::new(),
            next_timer_id: 1,
        }
    }

    /// Alias for [`Self::init_with_library_model`].
    pub fn new(model: VLCLibraryModel) -> Self {
        Self::init_with_library_model(model)
    }

    /// Returns a reference to the readonly associated [`VLCLibraryModel`].
    pub fn model(&self) -> &VLCLibraryModel {
        &self.model
    }

    /// Returns the configured throttle interval in seconds.
    pub fn throttle_interval(&self) -> NSTimeInterval {
        self.throttle_interval
    }

    /// Returns the configured throttle interval in `VlcTick` microseconds.
    pub fn throttle_interval_ticks(&self) -> VlcTick {
        self.throttle_ticks
    }

    /// Sets the throttle interval in seconds, rejecting `NaN`, infinite, or negative values.
    pub fn set_throttle_interval(&mut self, interval: NSTimeInterval) -> VlcResult<()> {
        let ticks = throttle_interval_to_ticks(interval)?;
        self.throttle_interval = interval;
        self.throttle_ticks = ticks;
        Ok(())
    }

    /// Notifies the delegate of a model or item change at logical timestamp `now`.
    ///
    /// Returns the list of notifications emitted synchronously as a result of this call
    /// (for non-model objects, the notification itself; for repeated model notifications
    /// within the active throttle window, `<name>Loading`).
    pub fn notify_change(
        &mut self,
        notification_name: &str,
        object: VLCLibraryNotificationObject,
        now: VlcTick,
    ) -> VlcResult<Vec<VLCLibraryNotification>> {
        if notification_name.is_empty() {
            return Err(VlcError::InvalidArg(String::from(
                "notificationName must not be empty",
            )));
        }

        let mut emitted = Vec::new();

        // Specific item updates/deletions are never throttled.
        if !object.is_model(&self.model) {
            let note = VLCLibraryNotification {
                name: notification_name.to_owned(),
                object,
                emitted_at: now,
            };
            self.history.push(note.clone());
            emitted.push(note);
            return Ok(emitted);
        }

        if self.recent_notifications.remove(notification_name).is_some() {
            let loading_note = VLCLibraryNotification {
                name: long_notification_start_name(notification_name),
                object: object.clone(),
                emitted_at: now,
            };
            self.history.push(loading_note.clone());
            emitted.push(loading_note);
            self.long_notifications.insert(notification_name.to_owned());
        }

        let timer_id = self.next_timer_id;
        self.next_timer_id = self.next_timer_id.saturating_add(1);
        let fire_at = now.saturating_add(self.throttle_ticks);

        self.recent_notifications.insert(
            notification_name.to_owned(),
            PendingThrottleTimer {
                timer_id,
                fire_at,
                notification_name: notification_name.to_owned(),
                notification_object: object,
            },
        );

        Ok(emitted)
    }

    /// Fires all pending throttle timers whose deadline is `<= now` in deterministic
    /// `(fire_at, timer_id)` order, returning all newly emitted notifications.
    pub fn advance_time(&mut self, now: VlcTick) -> Vec<VLCLibraryNotification> {
        self.drain_timers(Some(now), now)
    }

    /// Immediately fires all pending throttle timers regardless of deadline at timestamp `now`.
    pub fn flush(&mut self, now: VlcTick) -> Vec<VLCLibraryNotification> {
        self.drain_timers(None, now)
    }

    fn drain_timers(
        &mut self,
        max_fire_at: Option<VlcTick>,
        now: VlcTick,
    ) -> Vec<VLCLibraryNotification> {
        let mut keys: Vec<(VlcTick, u64, String)> = self
            .recent_notifications
            .iter()
            .filter(|(_, timer)| max_fire_at.is_none_or(|cutoff| timer.fire_at <= cutoff))
            .map(|(name, timer)| (timer.fire_at, timer.timer_id, name.clone()))
            .collect();

        keys.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        let mut emitted = Vec::new();
        for (_, _, key) in keys {
            if let Some(timer) = self.recent_notifications.remove(&key) {
                self.fire_timer_entry(timer, now, &mut emitted);
            }
        }
        emitted
    }

    fn fire_timer_entry(
        &mut self,
        timer: PendingThrottleTimer,
        now: VlcTick,
        emitted: &mut Vec<VLCLibraryNotification>,
    ) {
        let base_note = VLCLibraryNotification {
            name: timer.notification_name.clone(),
            object: timer.notification_object.clone(),
            emitted_at: now,
        };
        self.history.push(base_note.clone());
        emitted.push(base_note);

        // Clear the long-notification flag once the burst finishes so a subsequent
        // isolated update does not emit a stale "Finished" notification.
        if self.long_notifications.remove(&timer.notification_name) {
            let finish_note = VLCLibraryNotification {
                name: long_notification_finish_name(&timer.notification_name),
                object: timer.notification_object,
                emitted_at: now,
            };
            self.history.push(finish_note.clone());
            emitted.push(finish_note);
        }
    }

    /// Returns the number of currently armed throttle timers.
    pub fn pending_timer_count(&self) -> usize {
        self.recent_notifications.len()
    }

    /// Returns `true` if `notification_name` currently has an armed throttle timer.
    pub fn has_pending_notification(&self, notification_name: &str) -> bool {
        self.recent_notifications.contains_key(notification_name)
    }

    /// Returns `true` if `notification_name` is currently in an active long-loading burst.
    pub fn is_long_notification_active(&self, notification_name: &str) -> bool {
        self.long_notifications.contains(notification_name)
    }

    /// Returns the earliest pending timer deadline, if any timer is armed.
    pub fn next_deadline(&self) -> Option<VlcTick> {
        self.recent_notifications
            .values()
            .map(|timer| timer.fire_at)
            .min()
    }

    /// Returns all notifications emitted since initialization or the last [`Self::clear_history`].
    pub fn history(&self) -> &[VLCLibraryNotification] {
        &self.history
    }

    /// Clears the recorded notification emission history without cancelling pending timers.
    pub fn clear_history(&mut self) {
        self.history.clear();
    }
}

impl VLCLibraryNotificationDelegate for VLCLibraryModelChangeDelegate {
    fn model(&self) -> &VLCLibraryModel {
        self.model()
    }

    fn throttle_interval(&self) -> NSTimeInterval {
        self.throttle_interval()
    }

    fn set_throttle_interval(&mut self, interval: NSTimeInterval) -> VlcResult<()> {
        self.set_throttle_interval(interval)
    }

    fn notify_change(
        &mut self,
        notification_name: &str,
        object: VLCLibraryNotificationObject,
        now: VlcTick,
    ) -> VlcResult<Vec<VLCLibraryNotification>> {
        self.notify_change(notification_name, object, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_defaults_match_upstream() {
        assert_eq!(VLC_LONG_NOTIFICATION_NAME_START_SUFFIX, "Loading");
        assert_eq!(VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX, "Finished");
        assert_eq!(VLCLongNotificationNameStartSuffix, "Loading");
        assert_eq!(VLCLongNotificationNameFinishSuffix, "Finished");

        let model = VLCLibraryModel::new(42, "MediaLibrary");
        let delegate = VLCLibraryModelChangeDelegate::init_with_library_model(model.clone());
        assert_eq!(delegate.model(), &model);
        assert!((delegate.throttle_interval() - 0.5).abs() < f64::EPSILON);
        assert_eq!(delegate.throttle_interval_ticks(), 500_000);
        assert_eq!(
            ticks_to_throttle_interval(delegate.throttle_interval_ticks()),
            0.5
        );
    }

    #[test]
    fn non_model_object_bypasses_throttling() {
        let model = VLCLibraryModel::new(7, "Library");
        let mut delegate = VLCLibraryModelChangeDelegate::init_with_library_model(model);
        let item = VLCLibraryNotificationObject::item(99, "VLCMediaLibraryMediaItem");

        let emitted = delegate
            .notify_change("VLCLibraryModelMediaItemUpdated", item.clone(), 10_000)
            .expect("valid notification");

        assert_eq!(emitted.len(), 1);
        assert_eq!(emitted[0].name, "VLCLibraryModelMediaItemUpdated");
        assert_eq!(emitted[0].object, item);
        assert_eq!(emitted[0].emitted_at, 10_000);
        assert_eq!(delegate.pending_timer_count(), 0);
    }

    #[test]
    fn single_model_notification_fires_after_throttle_interval() {
        let model = VLCLibraryModel::new(1, "Library");
        let mut delegate = VLCLibraryModelChangeDelegate::init_with_library_model(model.clone());
        let model_obj = VLCLibraryNotificationObject::from_model(&model);

        let sync = delegate
            .notify_change("VLCLibraryModelAudioMediaListReset", model_obj.clone(), 1_000)
            .expect("first notification");
        assert!(sync.is_empty());
        assert_eq!(delegate.pending_timer_count(), 1);
        assert_eq!(delegate.next_deadline(), Some(501_000));

        assert!(delegate.advance_time(500_999).is_empty());

        let fired = delegate.advance_time(501_000);
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].name, "VLCLibraryModelAudioMediaListReset");
        assert_eq!(fired[0].object, model_obj);
        assert_eq!(fired[0].emitted_at, 501_000);
        assert_eq!(delegate.pending_timer_count(), 0);
        assert!(!delegate.is_long_notification_active("VLCLibraryModelAudioMediaListReset"));
    }

    #[test]
    fn repeated_model_notifications_emit_loading_and_finished_lifecycle() {
        let model = VLCLibraryModel::new(3, "Library");
        let mut delegate = VLCLibraryModelChangeDelegate::init_with_library_model(model.clone());
        delegate.set_throttle_interval(0.25).expect("valid interval");
        assert_eq!(delegate.throttle_interval_ticks(), 250_000);

        let model_obj = VLCLibraryNotificationObject::from_model(&model);
        let name = "VLCLibraryModelVideoMediaListReset";

        // First event arms the timer silently.
        assert!(
            delegate
                .notify_change(name, model_obj.clone(), 100_000)
                .unwrap()
                .is_empty()
        );

        // Second event inside throttle window emits *Loading and reschedules to 200_000 + 250_000.
        let second = delegate
            .notify_change(name, model_obj.clone(), 200_000)
            .unwrap();
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].name, "VLCLibraryModelVideoMediaListResetLoading");
        assert!(delegate.is_long_notification_active(name));
        assert_eq!(delegate.next_deadline(), Some(450_000));

        // Original deadline passes without firing because timer was rescheduled.
        assert!(delegate.advance_time(350_000).is_empty());

        // Settling fires base notification followed by *Finished.
        let settled = delegate.advance_time(450_000);
        assert_eq!(settled.len(), 2);
        assert_eq!(settled[0].name, name);
        assert_eq!(settled[1].name, "VLCLibraryModelVideoMediaListResetFinished");
        assert!(!delegate.is_long_notification_active(name));
        assert_eq!(delegate.history().len(), 3);
    }

    #[test]
    fn invalid_inputs_return_errors() {
        let mut delegate =
            VLCLibraryModelChangeDelegate::init_with_library_model(VLCLibraryModel::default());

        assert!(matches!(
            delegate.set_throttle_interval(-0.1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.set_throttle_interval(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.notify_change("", VLCLibraryNotificationObject::Custom(String::new()), 0),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
