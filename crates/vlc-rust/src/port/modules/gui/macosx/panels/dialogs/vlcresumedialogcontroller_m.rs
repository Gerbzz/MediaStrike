//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/panels/dialogs/VLCResumeDialogController.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/panels/dialogs/VLCResumeDialogController.m`
//! - Copyright (C) 2015 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later (and compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Models the macOS resume-playback dialog controller state machine, countdown
//! timer, localized UI label formatting, configuration persistence for
//! `"macosx-continue-playback"`, and Cocoa window-level notification updates in
//! self-contained safe Rust.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Default countdown duration (in seconds) before auto-restarting playback.
pub const DEFAULT_RESUME_TIMEOUT_SECS: i32 = 10;

/// Interface Builder nib name passed to `initWithWindowNibName:`.
pub const RESUME_DIALOG_NIB_NAME: &str = "ResumeDialog";

/// VLC configuration key updated when the "Always continue media playback" checkbox changes.
pub const CONFIG_KEY_MACOSX_CONTINUE_PLAYBACK: &str = "macosx-continue-playback";

/// Notification name observed for window-level updates.
pub const VLC_WINDOW_SHOULD_UPDATE_LEVEL: &str = "VLCWindowShouldUpdateLevel";

/// Notification userInfo dictionary key holding the target window level.
pub const VLC_WINDOW_LEVEL_KEY: &str = "VLCWindowLevelKey";

/// Outcome returned to the completion callback when the resume dialog closes
/// (`enum ResumeResult` in `VLCResumeDialogController.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ResumeResult {
    /// Restart playback from the beginning (`RESUME_RESTART`).
    Restart,
    /// Resume playback from the saved position (`RESUME_NOW`).
    Now,
    /// Dialog closed without choosing restart or resume (`RESUME_FAIL`).
    #[default]
    Fail,
}

/// Identifies which control triggered [`VlcResumeDialogController::button_clicked`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResumeDialogButton {
    /// The "Restart playback" button (`_restartButton`).
    Restart,
    /// The "Continue playback" button (`_resumeButton`).
    Resume,
    /// Any other / unknown sender.
    Other,
}

/// Minimal representation of `VLCInputItem` needed by the resume dialog.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ResumeInputItem {
    pub title: String,
    pub meta: VlcMeta,
}

impl ResumeInputItem {
    /// Creates a new input item with the given display title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            meta: VlcMeta::new(),
        }
    }

    /// Creates an input item from `VlcMeta`, reading `"title"` or falling back to `""`.
    pub fn from_meta(meta: VlcMeta) -> Self {
        let title = meta.get("title").unwrap_or_default().to_owned();
        Self { title, meta }
    }
}

/// Completion callback invoked when the user or countdown resolves the dialog.
pub type CompletionCallback = Box<dyn FnOnce(ResumeResult) + Send>;

/// Trait abstracting VLC configuration integer persistence (`config_PutInt`) and
/// debug logging (`msg_Dbg`) for `VLCResumeDialogController`.
pub trait ResumeConfigBackend {
    /// Persists an integer configuration key (`config_PutInt`).
    fn put_int(&mut self, key: &str, value: i64);

    /// Emits a debug log line (`msg_Dbg`).
    fn log_debug(&mut self, message: &str);
}

/// Default in-memory configuration and debug log backend.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InMemoryResumeConfig {
    pub values: HashMap<String, VlcValue>,
    pub debug_logs: Vec<String>,
}

impl InMemoryResumeConfig {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads an integer configuration value if set.
    pub fn get_int(&self, key: &str) -> Option<i64> {
        match self.values.get(key) {
            Some(VlcValue::Int(v)) => Some(*v),
            _ => None,
        }
    }
}

impl ResumeConfigBackend for InMemoryResumeConfig {
    fn put_int(&mut self, key: &str, value: i64) {
        self.values.insert(key.to_owned(), VlcValue::Int(value));
    }

    fn log_debug(&mut self, message: &str) {
        self.debug_logs.push(message.to_owned());
    }
}

/// Formats a time in whole seconds matching `[NSString stringWithTime:]` in
/// `modules/gui/macosx/extensions/NSString+Helpers.m`.
///
/// - `time <= 0` returns `"--:--"`.
/// - `time >= 3600` returns `"H:MM:SS"`.
/// - `0 < time < 3600` returns `"MM:SS"`.
pub fn format_time_seconds(time_secs: i64) -> String {
    if time_secs > 0 {
        if time_secs >= 3600 {
            format!(
                "{}:{:02}:{:02}",
                time_secs / 3600,
                (time_secs / 60) % 60,
                time_secs % 60
            )
        } else {
            format!("{:02}:{:02}", (time_secs / 60) % 60, time_secs % 60)
        }
    } else {
        "--:--".to_owned()
    }
}

/// Formats a `VlcTick` position using [`sec_from_vlc_tick`] and [`format_time_seconds`].
pub fn format_time_from_tick(tick: VlcTick) -> String {
    if tick <= VLC_TICK_INVALID {
        "--:--".to_owned()
    } else {
        format_time_seconds(sec_from_vlc_tick(tick))
    }
}

/// Pure-Rust controller equivalent to `VLCResumeDialogController`.
pub struct VlcResumeDialogController {
    nib_name: String,
    observer_registered: bool,
    window_loaded: bool,
    window_visible: bool,
    window_centered: bool,
    window_level: isize,
    current_resume_timeout: i32,
    countdown_timer_active: bool,
    input_item: Option<ResumeInputItem>,
    last_position_secs: i64,
    completion_block: Option<CompletionCallback>,

    // UI outlets mirrored from VLCResumeDialogController.h
    title_label: String,
    description_label: String,
    restart_button_title: String,
    resume_button_title: String,
    always_resume_checkbox_title: String,
    always_resume_checked: bool,
}

impl fmt::Debug for VlcResumeDialogController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcResumeDialogController")
            .field("nib_name", &self.nib_name)
            .field("observer_registered", &self.observer_registered)
            .field("window_loaded", &self.window_loaded)
            .field("window_visible", &self.window_visible)
            .field("window_centered", &self.window_centered)
            .field("window_level", &self.window_level)
            .field("current_resume_timeout", &self.current_resume_timeout)
            .field("countdown_timer_active", &self.countdown_timer_active)
            .field("input_item", &self.input_item)
            .field("last_position_secs", &self.last_position_secs)
            .field("has_completion_block", &self.completion_block.is_some())
            .field("title_label", &self.title_label)
            .field("description_label", &self.description_label)
            .field("restart_button_title", &self.restart_button_title)
            .field("resume_button_title", &self.resume_button_title)
            .field(
                "always_resume_checkbox_title",
                &self.always_resume_checkbox_title,
            )
            .field("always_resume_checked", &self.always_resume_checked)
            .finish()
    }
}

impl Default for VlcResumeDialogController {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VlcResumeDialogController {
    /// Mirrors `-[VLCResumeDialogController dealloc]` by unregistering the
    /// notification observer and stopping any active countdown timer.
    fn drop(&mut self) {
        self.observer_registered = false;
        self.countdown_timer_active = false;
    }
}

impl VlcResumeDialogController {
    /// Mirrors `-[VLCResumeDialogController init]`.
    pub fn new() -> Self {
        Self {
            nib_name: RESUME_DIALOG_NIB_NAME.to_owned(),
            observer_registered: true,
            window_loaded: false,
            window_visible: false,
            window_centered: false,
            window_level: 0,
            current_resume_timeout: 0,
            countdown_timer_active: false,
            input_item: None,
            last_position_secs: 0,
            completion_block: None,
            title_label: String::new(),
            description_label: String::new(),
            restart_button_title: String::new(),
            resume_button_title: String::new(),
            always_resume_checkbox_title: String::new(),
            always_resume_checked: false,
        }
    }

    /// Returns the nib name (`"ResumeDialog"`).
    pub fn nib_name(&self) -> &str {
        &self.nib_name
    }

    /// Returns whether the window-level notification observer is active.
    pub fn is_observer_registered(&self) -> bool {
        self.observer_registered
    }

    /// Returns whether the window has been loaded.
    pub fn is_window_loaded(&self) -> bool {
        self.window_loaded
    }

    /// Returns whether the window is currently visible.
    pub fn is_window_visible(&self) -> bool {
        self.window_visible
    }

    /// Returns whether the window has been centered.
    pub fn is_window_centered(&self) -> bool {
        self.window_centered
    }

    /// Returns the current window level.
    pub fn window_level(&self) -> isize {
        self.window_level
    }

    /// Returns the current countdown timeout in seconds.
    pub fn current_resume_timeout(&self) -> i32 {
        self.current_resume_timeout
    }

    /// Returns whether the 1-second countdown timer is currently scheduled.
    pub fn is_countdown_timer_active(&self) -> bool {
        self.countdown_timer_active
    }

    /// Returns the currently associated input item, if any.
    pub fn input_item(&self) -> Option<&ResumeInputItem> {
        self.input_item.as_ref()
    }

    /// Returns the last playback position in seconds.
    pub fn last_position_secs(&self) -> i64 {
        self.last_position_secs
    }

    /// Returns the title label text.
    pub fn title_label(&self) -> &str {
        &self.title_label
    }

    /// Returns the description label text.
    pub fn description_label(&self) -> &str {
        &self.description_label
    }

    /// Returns the restart button title text.
    pub fn restart_button_title(&self) -> &str {
        &self.restart_button_title
    }

    /// Returns the resume ("Continue playback") button title text.
    pub fn resume_button_title(&self) -> &str {
        &self.resume_button_title
    }

    /// Returns the "Always continue media playback" checkbox title text.
    pub fn always_resume_checkbox_title(&self) -> &str {
        &self.always_resume_checkbox_title
    }

    /// Returns whether the "Always continue media playback" checkbox is checked.
    pub fn is_always_resume_checked(&self) -> bool {
        self.always_resume_checked
    }

    /// Mirrors `-[VLCResumeDialogController windowDidLoad]`.
    pub fn window_did_load(&mut self) {
        self.window_loaded = true;
        self.title_label = "Continue playback".to_owned();
        self.resume_button_title = "Continue playback".to_owned();
        self.always_resume_checkbox_title = "Always continue media playback".to_owned();
        self.update_text_labels();
    }

    /// Mirrors `-[VLCResumeDialogController showWindowWithItem:withLastPosition:completionBlock:]`.
    ///
    /// `status_window_level` corresponds to
    /// `VLCMain.sharedInstance.voutProvider.currentStatusWindowLevel`.
    pub fn show_window_with_item(
        &mut self,
        input_item: Option<ResumeInputItem>,
        last_position_secs: i64,
        status_window_level: isize,
        completion_block: Option<CompletionCallback>,
    ) {
        self.input_item = input_item;
        self.last_position_secs = last_position_secs;
        self.current_resume_timeout = DEFAULT_RESUME_TIMEOUT_SECS;
        self.completion_block = completion_block;

        if !self.window_loaded {
            self.window_did_load();
        } else {
            self.update_text_labels();
        }

        self.countdown_timer_active = true;
        self.window_level = status_window_level;
        self.window_centered = true;
        self.window_visible = true;
    }

    /// Convenience variant accepting a `VlcTick` position via [`sec_from_vlc_tick`].
    pub fn show_window_with_item_tick(
        &mut self,
        input_item: Option<ResumeInputItem>,
        last_position_tick: VlcTick,
        status_window_level: isize,
        completion_block: Option<CompletionCallback>,
    ) {
        let pos_secs = if last_position_tick <= VLC_TICK_INVALID {
            0
        } else {
            sec_from_vlc_tick(last_position_tick)
        };
        self.show_window_with_item(input_item, pos_secs, status_window_level, completion_block);
    }

    /// Mirrors `-[VLCResumeDialogController updateTextLabels]`.
    pub fn update_text_labels(&mut self) {
        self.restart_button_title = format!("Restart playback ({})", self.current_resume_timeout);

        let Some(item) = &self.input_item else {
            return;
        };

        let formatted_time = format_time_seconds(self.last_position_secs);
        self.description_label = format!(
            "Playback of \"{}\" will continue at {}",
            item.title, formatted_time
        );
        self.always_resume_checked = false;
    }

    /// Mirrors one 1-second tick of `-[VLCResumeDialogController updateAlertWindow:]`.
    ///
    /// Returns `Some(ResumeResult)` if the countdown reached `0` and auto-clicked
    /// the restart button, or `None` if the timer is still counting down (or inactive).
    pub fn update_alert_window(&mut self) -> Option<ResumeResult> {
        if !self.countdown_timer_active {
            return None;
        }

        self.current_resume_timeout -= 1;
        let auto_result = if self.current_resume_timeout <= 0 {
            let res = self.button_clicked(ResumeDialogButton::Restart);
            self.countdown_timer_active = false;
            Some(res)
        } else {
            None
        };

        self.restart_button_title = format!("Restart playback ({})", self.current_resume_timeout);
        auto_result
    }

    /// Mirrors `-[VLCResumeDialogController buttonClicked:]`.
    pub fn button_clicked(&mut self, sender: ResumeDialogButton) -> ResumeResult {
        let resume_result = match sender {
            ResumeDialogButton::Restart => ResumeResult::Restart,
            ResumeDialogButton::Resume => ResumeResult::Now,
            ResumeDialogButton::Other => ResumeResult::Fail,
        };

        self.window_visible = false;

        if let Some(callback) = self.completion_block.take() {
            callback(resume_result);
        }

        resume_result
    }

    /// Mirrors `-[VLCResumeDialogController resumeSettingChanged:]`.
    ///
    /// Updates `"macosx-continue-playback"` via [`ResumeConfigBackend::put_int`]
    /// to `1` when checked or `0` when unchecked, logs the debug message, and
    /// returns the stored integer value.
    pub fn resume_setting_changed<B: ResumeConfigBackend>(
        &mut self,
        checked: bool,
        backend: &mut B,
    ) -> VlcResult<i64> {
        let new_state: i64 = if checked { 1 } else { 0 };
        self.always_resume_checked = checked;
        backend.log_debug(&format!("Changing resume setting to {new_state}"));
        backend.put_int(CONFIG_KEY_MACOSX_CONTINUE_PLAYBACK, new_state);
        Ok(new_state)
    }

    /// Mirrors `-[VLCResumeDialogController updateCocoaWindowLevel:]`.
    ///
    /// Only updates the window level when the window is loaded, visible, and the
    /// requested level differs from the current level. Returns `true` if updated.
    pub fn update_cocoa_window_level(&mut self, level: isize) -> bool {
        if self.window_loaded && self.window_visible && self.window_level != level {
            self.window_level = level;
            true
        } else {
            false
        }
    }

    /// Handles a notification map carrying `VLC_WINDOW_LEVEL_KEY`, mirroring
    /// `updateCocoaWindowLevel:` extraction from `aNotification.userInfo`.
    pub fn handle_window_level_notification(
        &mut self,
        notification_name: &str,
        user_info: &HashMap<String, VlcValue>,
    ) -> VlcResult<bool> {
        if notification_name != VLC_WINDOW_SHOULD_UPDATE_LEVEL {
            return Ok(false);
        }
        let Some(val) = user_info.get(VLC_WINDOW_LEVEL_KEY) else {
            return Err(VlcError::NotFound(VLC_WINDOW_LEVEL_KEY.to_owned()));
        };
        match val {
            VlcValue::Int(level) => Ok(self.update_cocoa_window_level(*level as isize)),
            _ => Err(VlcError::BadVar),
        }
    }

    /// Mirrors `-[VLCResumeDialogController cancel]`.
    pub fn cancel(&mut self) {
        if !self.window_loaded {
            return;
        }

        if self.countdown_timer_active {
            self.countdown_timer_active = false;
        }

        self.window_visible = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn test_time_formatting_matches_nsstring_helpers() {
        assert_eq!(format_time_seconds(0), "--:--");
        assert_eq!(format_time_seconds(-42), "--:--");
        assert_eq!(format_time_seconds(5), "00:05");
        assert_eq!(format_time_seconds(125), "02:05");
        assert_eq!(format_time_seconds(3661), "1:01:01");
        assert_eq!(format_time_from_tick(VLC_TICK_INVALID), "--:--");
        assert_eq!(format_time_from_tick(vlc_tick_from_sec(90)), "01:30");
    }

    #[test]
    fn test_show_window_and_manual_resume_click() {
        let mut ctrl = VlcResumeDialogController::new();
        assert_eq!(ctrl.nib_name(), "ResumeDialog");
        assert!(ctrl.is_observer_registered());
        assert!(!ctrl.is_window_loaded());

        let (tx, rx) = mpsc::channel();
        ctrl.show_window_with_item(
            Some(ResumeInputItem::new("Big Buck Bunny")),
            125,
            3,
            Some(Box::new(move |res| {
                let _ = tx.send(res);
            })),
        );

        assert!(ctrl.is_window_loaded());
        assert!(ctrl.is_window_visible());
        assert!(ctrl.is_window_centered());
        assert_eq!(ctrl.window_level(), 3);
        assert!(ctrl.is_countdown_timer_active());
        assert_eq!(ctrl.current_resume_timeout(), 10);
        assert_eq!(ctrl.title_label(), "Continue playback");
        assert_eq!(ctrl.resume_button_title(), "Continue playback");
        assert_eq!(
            ctrl.always_resume_checkbox_title(),
            "Always continue media playback"
        );
        assert_eq!(ctrl.restart_button_title(), "Restart playback (10)");
        assert_eq!(
            ctrl.description_label(),
            "Playback of \"Big Buck Bunny\" will continue at 02:05"
        );
        assert!(!ctrl.is_always_resume_checked());

        let res = ctrl.button_clicked(ResumeDialogButton::Resume);
        assert_eq!(res, ResumeResult::Now);
        assert!(!ctrl.is_window_visible());
        assert_eq!(rx.try_recv().unwrap(), ResumeResult::Now);
        // Subsequent click does not re-fire completion block.
        assert_eq!(ctrl.button_clicked(ResumeDialogButton::Other), ResumeResult::Fail);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn test_countdown_expires_and_auto_restarts() {
        let mut ctrl = VlcResumeDialogController::new();
        let (tx, rx) = mpsc::channel();

        ctrl.show_window_with_item(
            Some(ResumeInputItem::new("Demo")),
            3661,
            0,
            Some(Box::new(move |res| {
                let _ = tx.send(res);
            })),
        );

        for expected_remaining in (1..=9).rev() {
            assert_eq!(ctrl.update_alert_window(), None);
            assert_eq!(ctrl.current_resume_timeout(), expected_remaining);
            assert_eq!(
                ctrl.restart_button_title(),
                format!("Restart playback ({expected_remaining})")
            );
            assert!(ctrl.is_countdown_timer_active());
            assert!(ctrl.is_window_visible());
        }

        // 10th tick reaches 0 and triggers Restart + timer invalidation.
        assert_eq!(ctrl.update_alert_window(), Some(ResumeResult::Restart));
        assert_eq!(ctrl.current_resume_timeout(), 0);
        assert_eq!(ctrl.restart_button_title(), "Restart playback (0)");
        assert!(!ctrl.is_countdown_timer_active());
        assert!(!ctrl.is_window_visible());
        assert_eq!(rx.try_recv().unwrap(), ResumeResult::Restart);
    }

    #[test]
    fn test_resume_setting_changed_and_window_level_and_cancel() {
        let mut ctrl = VlcResumeDialogController::new();
        let mut cfg = InMemoryResumeConfig::new();

        // Cancel before window is loaded is a no-op.
        ctrl.cancel();
        assert!(!ctrl.is_window_loaded());

        // Window level update ignored while not loaded/visible.
        assert!(!ctrl.update_cocoa_window_level(5));

        ctrl.show_window_with_item(None, 0, 2, None);
        assert!(ctrl.is_window_loaded());
        assert!(ctrl.is_window_visible());
        assert_eq!(ctrl.description_label(), "");

        // Same level does not update; different level updates.
        assert!(!ctrl.update_cocoa_window_level(2));
        let mut info = HashMap::new();
        info.insert(VLC_WINDOW_LEVEL_KEY.to_owned(), VlcValue::Int(8));
        assert_eq!(
            ctrl.handle_window_level_notification(VLC_WINDOW_SHOULD_UPDATE_LEVEL, &info)
                .unwrap(),
            true
        );
        assert_eq!(ctrl.window_level(), 8);

        assert_eq!(ctrl.resume_setting_changed(true, &mut cfg).unwrap(), 1);
        assert_eq!(cfg.get_int(CONFIG_KEY_MACOSX_CONTINUE_PLAYBACK), Some(1));
        assert_eq!(ctrl.resume_setting_changed(false, &mut cfg).unwrap(), 0);
        assert_eq!(cfg.get_int(CONFIG_KEY_MACOSX_CONTINUE_PLAYBACK), Some(0));
        assert_eq!(cfg.debug_logs.len(), 2);

        ctrl.cancel();
        assert!(!ctrl.is_countdown_timer_active());
        assert!(!ctrl.is_window_visible());
    }
}
