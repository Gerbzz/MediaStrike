//! Pure-Rust port of `modules/gui/macosx/views/VLCStatusNotifierView.m` from `videolan/vlc`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (`GPL-2.0-or-later`, compatible with `LGPL-2.1-or-later` / `GPL-2.0-or-later`
//! VideoLAN provenance).

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Notification name posted when `VLCStatusNotifierView` transitions from idle to displaying
/// at least one status message.
pub const VLC_STATUS_NOTIFIER_VIEW_ACTIVATED: &str = "VLCStatusNotifierViewActivated";

/// Notification name posted when `VLCStatusNotifierView` removes its last active message.
pub const VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED: &str = "VLCStatusNotifierViewDeactivated";

/// Timer user-info dictionary key holding the message associated with a transient timeout.
pub const VLC_MESSAGE_TIMEOUT_TIMER_USER_INFO_MESSAGE_KEY: &str =
    "VLCMessageTimeoutTimerUserInfoMessageKey";

/// Library model notification posted when media discovery starts.
pub const VLC_LIBRARY_MODEL_DISCOVERY_STARTED: &str = "VLCLibraryModelDiscoveryStarted";

/// Library model notification posted when media discovery completes.
pub const VLC_LIBRARY_MODEL_DISCOVERY_COMPLETED: &str = "VLCLibraryModelDiscoveryCompleted";

/// Library model notification posted when media discovery fails.
pub const VLC_LIBRARY_MODEL_DISCOVERY_FAILED: &str = "VLCLibraryModelDiscoveryFailed";

/// Suffix identifying the start of a long-running library model notification pair.
pub const VLC_LONG_NOTIFICATION_NAME_START_SUFFIX: &str = "Loading";

/// Suffix identifying the completion of a long-running library model notification pair.
pub const VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX: &str = "Finished";

/// Collection view notification posted when grid view item size is increased.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER: &str =
    "VLCLibraryCollectionViewItemAdjustmentBigger";

/// Collection view notification posted when grid view item size is decreased.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER: &str =
    "VLCLibraryCollectionViewItemAdjustmentSmaller";

/// Default duration for transient status messages in seconds (2.0s in upstream `NSTimer`).
pub const VLC_TRANSIENT_MESSAGE_TIMEOUT_SECS: f64 = 2.0;

/// Default duration for transient status messages expressed in `VlcTick` (2,000,000 us).
pub const VLC_TRANSIENT_MESSAGE_TIMEOUT_TICKS: VlcTick = vlc_tick_from_sec(2);

/// Default localized/untranslated UI strings used by `VLCStatusNotifierView`.
pub const DEFAULT_LOADING_LIBRARY_ITEMS_MESSAGE: &str = "Loading library items";
pub const DEFAULT_LIBRARY_ITEMS_LOADED_MESSAGE: &str = "Library items loaded";
pub const DEFAULT_DISCOVERING_MEDIA_MESSAGE: &str = "Discovering media";
pub const DEFAULT_DISCOVERY_COMPLETED_MESSAGE: &str = "Media discovery completed";
pub const DEFAULT_DISCOVERY_FAILED_MESSAGE: &str = "Media discovery failed";
pub const DEFAULT_IDLE_LABEL: &str = "Idle";
pub const DEFAULT_GRID_ITEM_BIGGER_MESSAGE: &str = "Increased grid view item size";
pub const DEFAULT_GRID_ITEM_SMALLER_MESSAGE: &str = "Decreased grid view item size";

/// Represents a scheduled single-shot message expiration timer (`NSTimer` equivalent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageTimeoutTimer {
    /// Monotonic timer identifier.
    pub id: u64,
    /// Scheduled firing timestamp in `VlcTick`.
    pub fire_at: VlcTick,
    /// Whether this timer was explicitly invalidated before firing.
    pub invalidated: bool,
    /// User info payload mapping `VLC_MESSAGE_TIMEOUT_TIMER_USER_INFO_MESSAGE_KEY` to message.
    pub user_info: HashMap<String, String>,
}

impl MessageTimeoutTimer {
    /// Creates a new non-repeating timer for `message` scheduled at `fire_at`.
    pub fn new(id: u64, fire_at: VlcTick, message: impl Into<String>) -> Self {
        let mut user_info = HashMap::new();
        user_info.insert(
            VLC_MESSAGE_TIMEOUT_TIMER_USER_INFO_MESSAGE_KEY.to_string(),
            message.into(),
        );
        Self {
            id,
            fire_at,
            invalidated: false,
            user_info,
        }
    }

    /// Invalidates the timer so it will not fire.
    pub fn invalidate(&mut self) {
        self.invalidated = true;
    }

    /// Returns the message stored in `user_info`, if present.
    pub fn message(&self) -> Option<&str> {
        self.user_info
            .get(VLC_MESSAGE_TIMEOUT_TIMER_USER_INFO_MESSAGE_KEY)
            .map(String::as_str)
    }
}

/// Pure-Rust representation of `VLCStatusNotifierView` (`NSVisualEffectView` subclass).
///
/// Tracks concurrent library loading/discovery operations, aggregates active status lines,
/// deduplicates repeated lines with an incremented trailing counter (`"msg (2)"`), manages
/// transient 2-second message timers, and records activation/deactivation notifications.
#[derive(Debug, Clone)]
pub struct VLCStatusNotifierView {
    /// Active reference count of loading/discovery operations driving the spinner.
    pub loading_count: usize,
    /// Whether a permanent media discovery status message is currently active.
    pub permanent_discovery_message_active: bool,
    /// Active long-running notification names (e.g. `*Loading`) awaiting `*Finished`.
    pub long_notifications: HashSet<String>,
    /// Ordered list of currently displayed status lines.
    pub messages: Vec<String>,
    /// Active transient message timeout timers keyed by base message text.
    pub active_timers: HashMap<String, MessageTimeoutTimer>,

    /// Message displayed while long library operations are running.
    pub loading_library_items_message: String,
    /// Transient message displayed when all long library operations finish.
    pub library_items_loaded_message: String,
    /// Message displayed while media discovery is running.
    pub discovering_media_message: String,
    /// Transient message displayed when media discovery completes.
    pub discovery_completed_message: String,
    /// Transient message displayed when media discovery fails.
    pub discovery_failed_message: String,

    /// Text displayed in the `label` outlet (`NSTextField`).
    pub label_text: String,
    /// Whether `progressIndicator` is hidden.
    pub progress_indicator_hidden: bool,
    /// Whether `progressIndicator` animation is currently running.
    pub progress_indicator_animating: bool,
    /// Whether `infoImageView` is hidden.
    pub info_image_view_hidden: bool,
    /// Whether the status notifier view itself is hidden.
    pub hidden: bool,
    /// View opacity (`0.0` to `1.0`).
    pub alpha_value: f64,
    /// Whether notification observation is registered (set in `awake_from_nib`).
    pub observing_notifications: bool,

    /// Queue of notification names emitted by this view (`Activated` / `Deactivated`).
    emitted_notifications: Vec<String>,
    /// Monotonic counter for assigning deterministic timer IDs.
    next_timer_id: u64,
}

impl Default for VLCStatusNotifierView {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCStatusNotifierView {
    /// Creates a new `VLCStatusNotifierView` initialized as in `awakeFromNib`.
    pub fn new() -> Self {
        let mut view = Self {
            loading_count: 0,
            permanent_discovery_message_active: false,
            long_notifications: HashSet::new(),
            messages: Vec::new(),
            active_timers: HashMap::new(),
            loading_library_items_message: String::new(),
            library_items_loaded_message: String::new(),
            discovering_media_message: String::new(),
            discovery_completed_message: String::new(),
            discovery_failed_message: String::new(),
            label_text: String::new(),
            progress_indicator_hidden: true,
            progress_indicator_animating: false,
            info_image_view_hidden: false,
            hidden: true,
            alpha_value: 0.0,
            observing_notifications: false,
            emitted_notifications: Vec::new(),
            next_timer_id: 1,
        };
        view.awake_from_nib();
        view
    }

    /// Initializes or resets all view outlets, messages, and observer state (`- (void)awakeFromNib`).
    pub fn awake_from_nib(&mut self) {
        self.loading_count = 0;
        self.permanent_discovery_message_active = false;
        self.long_notifications.clear();
        self.messages.clear();

        self.loading_library_items_message = DEFAULT_LOADING_LIBRARY_ITEMS_MESSAGE.to_string();
        self.library_items_loaded_message = DEFAULT_LIBRARY_ITEMS_LOADED_MESSAGE.to_string();
        self.discovering_media_message = DEFAULT_DISCOVERING_MEDIA_MESSAGE.to_string();
        self.discovery_completed_message = DEFAULT_DISCOVERY_COMPLETED_MESSAGE.to_string();
        self.discovery_failed_message = DEFAULT_DISCOVERY_FAILED_MESSAGE.to_string();
        self.active_timers.clear();

        self.label_text = DEFAULT_IDLE_LABEL.to_string();
        self.progress_indicator_hidden = true;
        self.progress_indicator_animating = false;
        self.info_image_view_hidden = false;
        self.hidden = true;
        self.alpha_value = 0.0;
        self.observing_notifications = true;
    }

    /// Begins a loading indicator cycle (`- (void)displayStartLoad`).
    pub fn display_start_load(&mut self) {
        if self.loading_count == 0 {
            self.info_image_view_hidden = true;
            self.progress_indicator_hidden = false;
            self.progress_indicator_animating = true;
        }
        self.loading_count = self.loading_count.saturating_add(1);
    }

    /// Ends a loading indicator cycle (`- (void)displayFinishLoad`).
    pub fn display_finish_load(&mut self) {
        if self.loading_count == 0 {
            return;
        }
        self.loading_count -= 1;
        if self.loading_count == 0 {
            self.progress_indicator_animating = false;
            self.progress_indicator_hidden = true;
            self.info_image_view_hidden = false;
        }
    }

    /// Adds a status message line, incrementing its trailing count if a matching prefix exists
    /// (`- (void)addMessage:`).
    pub fn add_message(&mut self, message: &str) {
        if self.messages.is_empty() {
            self.emitted_notifications
                .push(VLC_STATUS_NOTIFIER_VIEW_ACTIVATED.to_string());
        }

        let mut final_message = message.to_string();
        if let Some(matching_index) = self
            .messages
            .iter()
            .position(|existing| existing.starts_with(message))
        {
            let existing = self.messages.remove(matching_index);
            final_message = increment_trailing_number(&existing);
        }

        self.messages.push(final_message);
        self.label_text = self.messages.join("\n");
    }

    /// Removes the first status message matching `message` as a prefix (`- (void)removeMessage:`).
    pub fn remove_message(&mut self, message: Option<&str>) {
        let Some(message) = message else {
            return;
        };

        if let Some(matching_index) = self
            .messages
            .iter()
            .position(|existing| existing.starts_with(message))
        {
            self.messages.remove(matching_index);
        }

        if self.messages.is_empty() {
            self.emitted_notifications
                .push(VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED.to_string());
            return;
        }

        self.label_text = self.messages.join("\n");
    }

    /// Processes a VLC notification at timestamp `now_tick` (`- (void)updateStatus:`).
    pub fn update_status(&mut self, notification_name: &str, now_tick: VlcTick) {
        if !notification_name.starts_with("VLC") {
            return;
        }

        if notification_name == VLC_LIBRARY_MODEL_DISCOVERY_STARTED {
            let discovering = self.discovering_media_message.clone();
            let completed = self.discovery_completed_message.clone();
            let failed = self.discovery_failed_message.clone();
            self.add_message(&discovering);
            self.remove_message(Some(&completed));
            self.remove_message(Some(&failed));
            self.permanent_discovery_message_active = true;
            self.display_start_load();
        } else if notification_name == VLC_LIBRARY_MODEL_DISCOVERY_COMPLETED {
            let completed = self.discovery_completed_message.clone();
            let discovering = self.discovering_media_message.clone();
            self.permanent_discovery_message_active = false;
            self.display_finish_load();
            self.present_transient_message(&completed, now_tick);
            self.remove_message(Some(&discovering));
        } else if notification_name == VLC_LIBRARY_MODEL_DISCOVERY_FAILED {
            let failed = self.discovery_failed_message.clone();
            let discovering = self.discovering_media_message.clone();
            self.permanent_discovery_message_active = false;
            self.display_finish_load();
            self.present_transient_message(&failed, now_tick);
            self.remove_message(Some(&discovering));
        } else if notification_name.ends_with(VLC_LONG_NOTIFICATION_NAME_START_SUFFIX)
            && !self.long_notifications.contains(notification_name)
        {
            if self.long_notifications.is_empty() {
                let loading = self.loading_library_items_message.clone();
                let loaded = self.library_items_loaded_message.clone();
                self.add_message(&loading);
                self.remove_message(Some(&loaded));
                self.display_start_load();
            }
            self.long_notifications.insert(notification_name.to_string());
        } else if notification_name.ends_with(VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX) {
            let loading_notification = notification_name.replace(
                VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX,
                VLC_LONG_NOTIFICATION_NAME_START_SUFFIX,
            );
            self.long_notifications.remove(&loading_notification);
            if self.long_notifications.is_empty() {
                let loaded = self.library_items_loaded_message.clone();
                let loading = self.loading_library_items_message.clone();
                self.display_finish_load();
                self.present_transient_message(&loaded, now_tick);
                self.remove_message(Some(&loading));
            }
        } else if notification_name == VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER {
            self.present_transient_message(DEFAULT_GRID_ITEM_BIGGER_MESSAGE, now_tick);
        } else if notification_name == VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER {
            self.present_transient_message(DEFAULT_GRID_ITEM_SMALLER_MESSAGE, now_tick);
        }
    }

    /// Handles expiration of a transient message timer (`- (void)messageTimeout:`).
    pub fn message_timeout(&mut self, timer: &MessageTimeoutTimer) {
        if timer.invalidated {
            return;
        }
        let Some(message) = timer.message() else {
            return;
        };
        self.remove_message(Some(message));
        self.active_timers.remove(message);
    }

    /// Displays `message` and schedules (or resets) a 2-second expiration timer
    /// (`- (void)presentTransientMessage:`).
    pub fn present_transient_message(&mut self, message: &str, now_tick: VlcTick) {
        self.add_message(message);

        if let Some(mut existing_timer) = self.active_timers.remove(message) {
            existing_timer.invalidate();
        }

        let timer_id = self.next_timer_id;
        self.next_timer_id = self.next_timer_id.saturating_add(1);
        let fire_at = now_tick.saturating_add(VLC_TRANSIENT_MESSAGE_TIMEOUT_TICKS);
        let new_timer = MessageTimeoutTimer::new(timer_id, fire_at, message);
        self.active_timers.insert(message.to_string(), new_timer);
    }

    /// Fires all active transient timers whose scheduled `fire_at` timestamp is `<= now_tick`,
    /// returning the number of expired timers processed.
    pub fn poll_timers(&mut self, now_tick: VlcTick) -> usize {
        let mut due_timers: Vec<MessageTimeoutTimer> = self
            .active_timers
            .values()
            .filter(|timer| !timer.invalidated && timer.fire_at <= now_tick)
            .cloned()
            .collect();

        due_timers.sort_by_key(|timer| (timer.fire_at, timer.id));

        let fired_count = due_timers.len();
        for timer in &due_timers {
            self.message_timeout(timer);
        }
        fired_count
    }

    /// Returns the earliest pending timer deadline, if any timer is active.
    pub fn next_timer_deadline(&self) -> Option<VlcTick> {
        self.active_timers
            .values()
            .filter(|timer| !timer.invalidated)
            .map(|timer| timer.fire_at)
            .min()
    }

    /// Drains and returns all emitted view notifications in chronological order.
    pub fn drain_notifications(&mut self) -> Vec<String> {
        std::mem::take(&mut self.emitted_notifications)
    }

    /// Returns a read-only slice of notifications emitted since the last drain.
    pub fn emitted_notifications(&self) -> &[String] {
        &self.emitted_notifications
    }
}

/// Ports `-[NSString stringWithIncrementedTrailingNumber]` from `NSString+Helpers.m`.
///
/// Matches regex `\((\d+)\)$` at the end of `input`:
/// - If present, increments the captured integer by `1`.
/// - Otherwise, appends `" (2)"`.
pub fn increment_trailing_number(input: &str) -> String {
    if let Some(without_close) = input.strip_suffix(')') {
        if let Some(open_idx) = without_close.rfind('(') {
            let digits = &without_close[open_idx + 1..];
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(num) = digits.parse::<u64>() {
                    let prefix = &without_close[..open_idx + 1];
                    return format!("{prefix}{})", num.saturating_add(1));
                }
            }
        }
    }

    format!("{input} (2)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_awake_from_nib_defaults_and_trailing_number_increment() {
        let view = VLCStatusNotifierView::new();
        assert_eq!(view.label_text, "Idle");
        assert_eq!(view.loading_count, 0);
        assert!(!view.permanent_discovery_message_active);
        assert!(view.progress_indicator_hidden);
        assert!(!view.progress_indicator_animating);
        assert!(!view.info_image_view_hidden);
        assert!(view.hidden);
        assert_eq!(view.alpha_value, 0.0);
        assert!(view.observing_notifications);

        assert_eq!(
            increment_trailing_number("Increased grid view item size"),
            "Increased grid view item size (2)"
        );
        assert_eq!(
            increment_trailing_number("Increased grid view item size (2)"),
            "Increased grid view item size (3)"
        );
        assert_eq!(increment_trailing_number("Item (9)"), "Item (10)");
        assert_eq!(increment_trailing_number("Item ()"), "Item () (2)");
    }

    #[test]
    fn test_discovery_and_long_notification_lifecycle() {
        let mut view = VLCStatusNotifierView::new();
        let t0 = VLC_TICK_0;

        view.update_status("NonVlcNotification", t0);
        assert!(view.messages.is_empty());
        assert_eq!(view.loading_count, 0);

        view.update_status(VLC_LIBRARY_MODEL_DISCOVERY_STARTED, t0);
        assert!(view.permanent_discovery_message_active);
        assert_eq!(view.loading_count, 1);
        assert!(!view.progress_indicator_hidden);
        assert!(view.progress_indicator_animating);
        assert!(view.info_image_view_hidden);
        assert_eq!(view.label_text, DEFAULT_DISCOVERING_MEDIA_MESSAGE);
        assert_eq!(
            view.drain_notifications(),
            vec![VLC_STATUS_NOTIFIER_VIEW_ACTIVATED]
        );

        view.update_status("VLCLibraryModelAudioMediaListLoading", t0);
        assert_eq!(view.loading_count, 2);
        assert_eq!(view.long_notifications.len(), 1);
        assert_eq!(
            view.label_text,
            format!(
                "{DEFAULT_DISCOVERING_MEDIA_MESSAGE}\n{DEFAULT_LOADING_LIBRARY_ITEMS_MESSAGE}"
            )
        );

        // Duplicate start notification must not increment loading_count twice.
        view.update_status("VLCLibraryModelAudioMediaListLoading", t0);
        assert_eq!(view.loading_count, 2);

        view.update_status("VLCLibraryModelAudioMediaListFinished", t0 + vlc_tick_from_ms(100));
        assert_eq!(view.loading_count, 1);
        assert!(view.long_notifications.is_empty());
        assert!(view.progress_indicator_animating);

        view.update_status(VLC_LIBRARY_MODEL_DISCOVERY_COMPLETED, t0 + vlc_tick_from_ms(200));
        assert!(!view.permanent_discovery_message_active);
        assert_eq!(view.loading_count, 0);
        assert!(view.progress_indicator_hidden);
        assert!(!view.progress_indicator_animating);
        assert!(!view.info_image_view_hidden);
        assert_eq!(
            view.messages,
            vec![
                DEFAULT_LIBRARY_ITEMS_LOADED_MESSAGE.to_string(),
                DEFAULT_DISCOVERY_COMPLETED_MESSAGE.to_string(),
            ]
        );

        // Before 2s from t0+100ms, neither timer has fired.
        assert_eq!(view.poll_timers(t0 + vlc_tick_from_ms(1999)), 0);
        // At t0 + 2100ms, the first transient message expires.
        assert_eq!(view.poll_timers(t0 + vlc_tick_from_ms(2100)), 1);
        assert_eq!(view.label_text, DEFAULT_DISCOVERY_COMPLETED_MESSAGE);
        assert!(view.emitted_notifications().is_empty());

        // At t0 + 2200ms, the second transient message expires and deactivates the view.
        assert_eq!(view.poll_timers(t0 + vlc_tick_from_ms(2200)), 1);
        assert!(view.messages.is_empty());
        assert_eq!(
            view.drain_notifications(),
            vec![VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED]
        );
    }

    #[test]
    fn test_repeated_transient_message_resets_timer_and_increments_counter() {
        let mut view = VLCStatusNotifierView::new();
        let t0 = VLC_TICK_0;

        view.update_status(VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER, t0);
        assert_eq!(view.label_text, DEFAULT_GRID_ITEM_BIGGER_MESSAGE);
        assert_eq!(
            view.next_timer_deadline(),
            Some(t0 + VLC_TRANSIENT_MESSAGE_TIMEOUT_TICKS)
        );

        let t1 = t0 + vlc_tick_from_sec(1);
        view.update_status(VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER, t1);
        assert_eq!(
            view.label_text,
            format!("{DEFAULT_GRID_ITEM_BIGGER_MESSAGE} (2)")
        );
        // Original timer at t0 + 2s was invalidated; new deadline is t1 + 2s.
        assert_eq!(
            view.next_timer_deadline(),
            Some(t1 + VLC_TRANSIENT_MESSAGE_TIMEOUT_TICKS)
        );

        assert_eq!(view.poll_timers(t0 + VLC_TRANSIENT_MESSAGE_TIMEOUT_TICKS), 0);
        assert_eq!(view.poll_timers(t1 + VLC_TRANSIENT_MESSAGE_TIMEOUT_TICKS), 1);
        assert!(view.messages.is_empty());
    }

    #[test]
    fn test_discovery_failed_replaces_discovering_message() {
        let mut view = VLCStatusNotifierView::new();
        let t0 = VLC_TICK_0;

        view.update_status(VLC_LIBRARY_MODEL_DISCOVERY_STARTED, t0);
        view.update_status(VLC_LIBRARY_MODEL_DISCOVERY_FAILED, t0 + vlc_tick_from_ms(50));

        assert!(!view.permanent_discovery_message_active);
        assert_eq!(view.loading_count, 0);
        assert_eq!(view.messages, vec![DEFAULT_DISCOVERY_FAILED_MESSAGE.to_string()]);
        assert_eq!(view.label_text, DEFAULT_DISCOVERY_FAILED_MESSAGE);
    }
}
