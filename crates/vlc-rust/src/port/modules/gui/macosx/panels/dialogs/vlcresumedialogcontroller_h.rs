//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/panels/dialogs/VLCResumeDialogController.h`
//!
//! Upstream provenance:
//! - Copyright (C) 2015 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - Licensed under GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC headers).
//!
//! Models the Cocoa `VLCResumeDialogController` dialog interface, result enum,
//! completion callback, UI outlets, and state transitions in self-contained safe Rust.

use std::fmt;

use crate::prelude::*;

/// Default countdown timeout (in seconds) before automatic restart in `VLCResumeDialogController`.
pub const DEFAULT_RESUME_TIMEOUT_SECS: i32 = 10;

/// VLC configuration key updated by `resumeSettingChanged:`.
pub const CONFIG_KEY_CONTINUE_PLAYBACK: &str = "macosx-continue-playback";

/// Result produced by the resume playback dialog (`enum ResumeResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ResumeResult {
    /// Restart playback from the beginning (`RESUME_RESTART`).
    Restart = 0,
    /// Resume playback from the saved last position (`RESUME_NOW`).
    Now = 1,
    /// Dialog failed or was triggered by an unrecognized sender (`RESUME_FAIL`).
    #[default]
    Fail = 2,
}

pub const RESUME_RESTART: ResumeResult = ResumeResult::Restart;
pub const RESUME_NOW: ResumeResult = ResumeResult::Now;
pub const RESUME_FAIL: ResumeResult = ResumeResult::Fail;

impl fmt::Display for ResumeResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Restart => f.write_str("RESUME_RESTART"),
            Self::Now => f.write_str("RESUME_NOW"),
            Self::Fail => f.write_str("RESUME_FAIL"),
        }
    }
}

/// Callback invoked once when the user selects an action (`typedef void(^CompletionBlock)(enum ResumeResult)`).
pub type CompletionBlock = Box<dyn FnOnce(ResumeResult)>;

/// Minimal pure-Rust counterpart to `@class VLCInputItem`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcInputItem {
    pub title: String,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcInputItem {
    pub fn new(title: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Checkbox / button control state (`NSControlStateValue`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlStateValue {
    #[default]
    Off = 0,
    On = 1,
    Mixed = -1,
}

/// Pure-Rust representation of an `NSTextField` outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextFieldOutlet {
    pub string_value: String,
}

impl TextFieldOutlet {
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }
}

/// Pure-Rust representation of an `NSButton` outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ButtonOutlet {
    pub title: String,
    pub state: ControlStateValue,
}

impl ButtonOutlet {
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn set_state(&mut self, state: ControlStateValue) {
        self.state = state;
    }
}

/// Identifies the sender passed to `buttonClicked:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResumeDialogButton {
    RestartButton,
    ResumeButton,
    Other,
}

/// Pure-Rust port of `@interface VLCResumeDialogController : NSWindowController`.
pub struct VLCResumeDialogController {
    pub title_label: TextFieldOutlet,
    pub description_label: TextFieldOutlet,
    pub restart_button: ButtonOutlet,
    pub resume_button: ButtonOutlet,
    pub always_resume_checkbox: ButtonOutlet,

    current_resume_timeout: i32,
    completion_block: Option<CompletionBlock>,
    countdown_active: bool,
    window_loaded: bool,
    window_visible: bool,
    window_level: i64,
    input_item: Option<VlcInputItem>,
    last_position: i64,
    continue_playback_setting: i32,
}

impl Default for VLCResumeDialogController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VLCResumeDialogController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VLCResumeDialogController")
            .field("title_label", &self.title_label)
            .field("description_label", &self.description_label)
            .field("restart_button", &self.restart_button)
            .field("resume_button", &self.resume_button)
            .field("always_resume_checkbox", &self.always_resume_checkbox)
            .field("current_resume_timeout", &self.current_resume_timeout)
            .field("has_completion_block", &self.completion_block.is_some())
            .field("countdown_active", &self.countdown_active)
            .field("window_loaded", &self.window_loaded)
            .field("window_visible", &self.window_visible)
            .field("window_level", &self.window_level)
            .field("input_item", &self.input_item)
            .field("last_position", &self.last_position)
            .field("continue_playback_setting", &self.continue_playback_setting)
            .finish()
    }
}

impl VLCResumeDialogController {
    /// Creates a new `VLCResumeDialogController` instance.
    pub fn new() -> Self {
        Self {
            title_label: TextFieldOutlet::default(),
            description_label: TextFieldOutlet::default(),
            restart_button: ButtonOutlet::default(),
            resume_button: ButtonOutlet::default(),
            always_resume_checkbox: ButtonOutlet::default(),
            current_resume_timeout: 0,
            completion_block: None,
            countdown_active: false,
            window_loaded: false,
            window_visible: false,
            window_level: 0,
            input_item: None,
            last_position: 0,
            continue_playback_setting: 0,
        }
    }

    /// Initializes localized labels and outlets (`windowDidLoad`).
    pub fn window_did_load(&mut self) {
        self.window_loaded = true;
        self.title_label.set_string_value("Continue playback");
        self.resume_button.set_title("Continue playback");
        self.always_resume_checkbox
            .set_title("Always continue media playback");
        self.update_text_labels();
    }

    /// Displays the resume dialog for `input_item` at `pos` seconds and installs `block`
    /// (`showWindowWithItem:withLastPosition:completionBlock:`).
    pub fn show_window_with_item(
        &mut self,
        input_item: Option<VlcInputItem>,
        pos: i64,
        block: Option<CompletionBlock>,
    ) {
        if !self.window_loaded {
            self.window_did_load();
        }
        self.input_item = input_item;
        self.last_position = pos;
        self.current_resume_timeout = DEFAULT_RESUME_TIMEOUT_SECS;
        self.completion_block = block;

        self.update_text_labels();

        self.countdown_active = true;
        self.window_visible = true;
    }

    /// Refreshes label and button text from current controller state.
    pub fn update_text_labels(&mut self) {
        self.restart_button
            .set_title(format!("Restart playback ({})", self.current_resume_timeout));

        let Some(ref item) = self.input_item else {
            return;
        };

        let formatted_time = format_playback_time(self.last_position);
        self.description_label.set_string_value(format!(
            "Playback of \"{}\" will continue at {}",
            item.title, formatted_time
        ));
        self.always_resume_checkbox
            .set_state(ControlStateValue::Off);
    }

    /// Advances the 1-second countdown timer (`updateAlertWindow:`), returning `Some(ResumeResult)`
    /// if the countdown expired and triggered `RestartButton`.
    pub fn tick_countdown(&mut self) -> Option<ResumeResult> {
        if !self.countdown_active {
            return None;
        }

        self.current_resume_timeout -= 1;
        let result = if self.current_resume_timeout <= 0 {
            self.countdown_active = false;
            Some(self.button_clicked(ResumeDialogButton::RestartButton))
        } else {
            None
        };

        self.restart_button
            .set_title(format!("Restart playback ({})", self.current_resume_timeout));

        result
    }

    /// Handles a dialog button click (`buttonClicked:`), closes the window, and invokes the
    /// completion callback once if registered.
    pub fn button_clicked(&mut self, sender: ResumeDialogButton) -> ResumeResult {
        let resume_result = match sender {
            ResumeDialogButton::RestartButton => ResumeResult::Restart,
            ResumeDialogButton::ResumeButton => ResumeResult::Now,
            ResumeDialogButton::Other => ResumeResult::Fail,
        };

        self.window_visible = false;
        self.countdown_active = false;

        if let Some(block) = self.completion_block.take() {
            block(resume_result);
        }

        resume_result
    }

    /// Handles toggling the "Always continue media playback" checkbox (`resumeSettingChanged:`).
    pub fn resume_setting_changed(&mut self, state: ControlStateValue) -> i32 {
        self.always_resume_checkbox.set_state(state);
        let new_state = if state == ControlStateValue::On { 1 } else { 0 };
        self.continue_playback_setting = new_state;
        new_state
    }

    /// Updates the window level when loaded and visible (`updateCocoaWindowLevel:`).
    pub fn update_cocoa_window_level(&mut self, level: i64) {
        if self.window_loaded && self.window_visible && self.window_level != level {
            self.window_level = level;
        }
    }

    /// Cancels the countdown timer and closes the dialog without invoking the completion block (`cancel`).
    pub fn cancel(&mut self) {
        if !self.window_loaded {
            return;
        }
        self.countdown_active = false;
        self.window_visible = false;
    }

    pub const fn current_resume_timeout(&self) -> i32 {
        self.current_resume_timeout
    }

    pub const fn is_countdown_active(&self) -> bool {
        self.countdown_active
    }

    pub const fn is_window_loaded(&self) -> bool {
        self.window_loaded
    }

    pub const fn is_window_visible(&self) -> bool {
        self.window_visible
    }

    pub const fn window_level(&self) -> i64 {
        self.window_level
    }

    pub const fn last_position(&self) -> i64 {
        self.last_position
    }

    pub const fn continue_playback_setting(&self) -> i32 {
        self.continue_playback_setting
    }

    pub fn input_item(&self) -> Option<&VlcInputItem> {
        self.input_item.as_ref()
    }
}

/// Formats a position in seconds into `MM:SS` or `HH:MM:SS` (mirroring `[NSString stringWithTime:]`).
pub fn format_playback_time(seconds: i64) -> String {
    let clamped = seconds.max(0);
    let hours = clamped / 3600;
    let minutes = (clamped % 3600) / 60;
    let secs = clamped % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn resume_result_constants_and_display() {
        assert_eq!(RESUME_RESTART as i32, 0);
        assert_eq!(RESUME_NOW as i32, 1);
        assert_eq!(RESUME_FAIL as i32, 2);
        assert_eq!(ResumeResult::Restart.to_string(), "RESUME_RESTART");
        assert_eq!(ResumeResult::Now.to_string(), "RESUME_NOW");
        assert_eq!(ResumeResult::Fail.to_string(), "RESUME_FAIL");
    }

    #[test]
    fn show_window_populates_outlets_and_invokes_completion_once() {
        let mut controller = VLCResumeDialogController::new();
        let captured = Rc::new(Cell::new(None));
        let captured_clone = Rc::clone(&captured);

        let item = VlcInputItem::new("Sample Clip", "file:///sample.mkv");
        controller.show_window_with_item(
            Some(item),
            125,
            Some(Box::new(move |res| {
                captured_clone.set(Some(res));
            })),
        );

        assert!(controller.is_window_loaded());
        assert!(controller.is_window_visible());
        assert!(controller.is_countdown_active());
        assert_eq!(controller.current_resume_timeout(), DEFAULT_RESUME_TIMEOUT_SECS);
        assert_eq!(controller.title_label.string_value, "Continue playback");
        assert_eq!(
            controller.description_label.string_value,
            "Playback of \"Sample Clip\" will continue at 02:05"
        );
        assert_eq!(controller.restart_button.title, "Restart playback (10)");

        let res = controller.button_clicked(ResumeDialogButton::ResumeButton);
        assert_eq!(res, ResumeResult::Now);
        assert_eq!(captured.get(), Some(ResumeResult::Now));
        assert!(!controller.is_window_visible());
        assert!(!controller.is_countdown_active());

        // Subsequent click does not re-invoke consumed completion block.
        captured.set(None);
        let res2 = controller.button_clicked(ResumeDialogButton::Other);
        assert_eq!(res2, ResumeResult::Fail);
        assert_eq!(captured.get(), None);
    }

    #[test]
    fn countdown_expires_and_triggers_restart() {
        let mut controller = VLCResumeDialogController::new();
        let captured = Rc::new(Cell::new(None));
        let captured_clone = Rc::clone(&captured);

        controller.show_window_with_item(
            Some(VlcInputItem::new("Movie", "file:///movie.mp4")),
            3661,
            Some(Box::new(move |res| {
                captured_clone.set(Some(res));
            })),
        );
        assert_eq!(
            controller.description_label.string_value,
            "Playback of \"Movie\" will continue at 01:01:01"
        );

        for expected_remaining in (1..DEFAULT_RESUME_TIMEOUT_SECS).rev() {
            assert_eq!(controller.tick_countdown(), None);
            assert_eq!(controller.current_resume_timeout(), expected_remaining);
            assert_eq!(
                controller.restart_button.title,
                format!("Restart playback ({expected_remaining})")
            );
        }

        // 10th tick reaches 0 and triggers Restart.
        assert_eq!(controller.tick_countdown(), Some(ResumeResult::Restart));
        assert_eq!(captured.get(), Some(ResumeResult::Restart));
        assert!(!controller.is_window_visible());
        assert!(!controller.is_countdown_active());
    }

    #[test]
    fn cancel_and_resume_setting_changed_update_state() {
        let mut controller = VLCResumeDialogController::new();

        // Cancel before window loads is a safe no-op.
        controller.cancel();
        assert!(!controller.is_window_loaded());

        controller.show_window_with_item(None, 0, None);
        assert!(controller.is_window_visible());
        controller.update_cocoa_window_level(5);
        assert_eq!(controller.window_level(), 5);

        assert_eq!(controller.resume_setting_changed(ControlStateValue::On), 1);
        assert_eq!(controller.continue_playback_setting(), 1);
        assert_eq!(controller.resume_setting_changed(ControlStateValue::Off), 0);
        assert_eq!(controller.continue_playback_setting(), 0);

        controller.cancel();
        assert!(!controller.is_window_visible());
        assert!(!controller.is_countdown_active());
    }
}
