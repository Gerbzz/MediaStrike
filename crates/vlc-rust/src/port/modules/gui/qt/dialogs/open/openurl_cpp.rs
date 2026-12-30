//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/open/openurl.cpp`
//! (and companion header `modules/gui/qt/dialogs/open/openurl.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/open/openurl.cpp` ("Open a MRL or clipboard content")
//! - Copyright © 2009 the VideoLAN team
//! - Author: Jean-Philippe André <jpeg@videolan.org>
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later crate provenance)

use std::collections::HashSet;
use std::path::Path;

use crate::prelude::{VlcError, VlcResult};

/// Dialog window title (`setWindowTitle( qtr( "Open URL" ) )`).
pub const OPEN_URL_WINDOW_TITLE: &str = "Open URL";

/// Dialog window role (`setWindowRole( "vlc-open-url" )`).
pub const OPEN_URL_WINDOW_ROLE: &str = "vlc-open-url";

/// Play button label (`"&Play"`).
pub const PLAY_BUTTON_TEXT: &str = "&Play";

/// Enqueue button label (`"&Enqueue"`).
pub const ENQUEUE_BUTTON_TEXT: &str = "&Enqueue";

/// Cancel button label (`"&Cancel"`).
pub const CANCEL_BUTTON_TEXT: &str = "&Cancel";

/// Line-edit placeholder text (`"Enter URL here..."`).
pub const URL_PLACEHOLDER_TEXT: &str = "Enter URL here...";

/// Instructional label text shown above the URL line edit.
pub const URL_INFO_TEXT: &str = "Please enter the URL or path to the media you want to play.";

/// Dialog tooltip explaining automatic clipboard selection.
pub const URL_TOOLTIP_TEXT: &str = "If your clipboard contains a valid URL\nor the path to a file on your computer,\nit will be automatically selected.";

/// Scheme delimiter checked when inspecting clipboard text (`"://"`).
pub const SCHEME_SEPARATOR: &str = "://";

/// Qt focus reason subset used by `OpenUrlDialog::showEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FocusReason {
    MouseFocusReason,
    TabFocusReason,
    BacktabFocusReason,
    ActiveWindowFocusReason,
    OtherFocusReason,
}

/// Button role in `QDialogButtonBox`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonRole {
    AcceptRole,
    RejectRole,
}

/// Action wired to each button in `OpenUrlDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogButtonAction {
    Play,
    Enqueue,
    Cancel,
}

/// Descriptor for a button added to `QDialogButtonBox`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogButton {
    pub text: String,
    pub role: ButtonRole,
    pub action: DialogButtonAction,
}

/// Result state of `QVLCDialog` / `QDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DialogResult {
    #[default]
    Pending,
    Accepted,
    Rejected,
}

/// Clipboard buffer mode mirroring `QClipboard::Mode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ClipboardMode {
    Clipboard,
    Selection,
}

/// Abstraction over `QClipboard` for reading clipboard and X11 selection buffers.
pub trait ClipboardSource {
    fn text(&self, mode: ClipboardMode) -> String;
}

/// In-memory clipboard source holding `Selection` and `Clipboard` buffers.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MemoryClipboard {
    pub selection: String,
    pub clipboard: String,
}

impl MemoryClipboard {
    pub fn new(selection: impl Into<String>, clipboard: impl Into<String>) -> Self {
        Self {
            selection: selection.into(),
            clipboard: clipboard.into(),
        }
    }
}

impl ClipboardSource for MemoryClipboard {
    fn text(&self, mode: ClipboardMode) -> String {
        match mode {
            ClipboardMode::Selection => self.selection.clone(),
            ClipboardMode::Clipboard => self.clipboard.clone(),
        }
    }
}

/// Abstraction over `QFile::exists(txt)` so callers and tests can probe local paths safely.
pub trait PathProbe {
    fn exists(&self, path: &str) -> bool;
}

/// Standard filesystem probe backed by `std::path::Path::exists`.
#[derive(Debug, Copy, Clone, Default)]
pub struct StdPathProbe;

impl PathProbe for StdPathProbe {
    fn exists(&self, path: &str) -> bool {
        !path.is_empty() && Path::new(path).exists()
    }
}

/// Deterministic in-memory path probe for headless UI logic and tests.
#[derive(Debug, Clone, Default)]
pub struct VirtualPathProbe {
    existing_paths: HashSet<String>,
}

impl VirtualPathProbe {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, path: impl Into<String>) {
        self.existing_paths.insert(path.into());
    }
}

impl PathProbe for VirtualPathProbe {
    fn exists(&self, path: &str) -> bool {
        !path.is_empty() && self.existing_paths.contains(path)
    }
}

/// Validation state mirroring `QValidator::State`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ValidationState {
    Invalid,
    Intermediate,
    Acceptable,
}

/// URL validator attached to `OpenUrlDialog::edit` (`new UrlValidator( edit )`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct UrlValidator;

impl UrlValidator {
    /// Validates a URL string according to `UrlValidator::validate`:
    /// - Leading or trailing ASCII spaces are `Invalid`.
    /// - Empty strings or strings without a valid scheme are `Intermediate`.
    /// - Strings with a valid RFC 3986 scheme and non-empty body/syntax are `Acceptable`.
    pub fn validate(&self, input: &str) -> ValidationState {
        if input.starts_with(' ') || input.ends_with(' ') {
            return ValidationState::Invalid;
        }

        if input.is_empty() {
            return ValidationState::Intermediate;
        }

        match extract_scheme(input) {
            Some(_) if !input.chars().any(char::is_control) => ValidationState::Acceptable,
            _ => ValidationState::Intermediate,
        }
    }

    /// Normalizes a candidate URL string (`UrlValidator::fixup`).
    pub fn fixup(&self, input: &str) -> String {
        input.trim().to_string()
    }
}

/// Extracts a valid RFC 3986 URI scheme before `:` if present.
fn extract_scheme(input: &str) -> Option<&str> {
    let colon_idx = input.find(':')?;
    if colon_idx == 0 {
        return None;
    }
    let scheme = &input[..colon_idx];
    let mut chars = scheme.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        Some(scheme)
    } else {
        None
    }
}

/// Checks `txt.contains("://") || QFile::exists(txt)` safely.
fn is_mrl_or_existing_path(candidate: &str, probe: &dyn PathProbe) -> bool {
    !candidate.is_empty() && (candidate.contains(SCHEME_SEPARATOR) || probe.exists(candidate))
}

/// State model for the `QLineEdit` widget owned by `OpenUrlDialog`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LineEditState {
    text: String,
    placeholder_text: String,
    has_focus: bool,
    focus_reason: Option<FocusReason>,
    validator: UrlValidator,
}

impl Default for LineEditState {
    fn default() -> Self {
        Self::new()
    }
}

impl LineEditState {
    pub fn new() -> Self {
        Self {
            text: String::new(),
            placeholder_text: String::new(),
            has_focus: false,
            focus_reason: None,
            validator: UrlValidator,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn clear(&mut self) {
        self.text.clear();
    }

    pub fn placeholder_text(&self) -> &str {
        &self.placeholder_text
    }

    pub fn set_placeholder_text(&mut self, text: impl Into<String>) {
        self.placeholder_text = text.into();
    }

    pub fn set_focus(&mut self, reason: FocusReason) {
        self.has_focus = true;
        self.focus_reason = Some(reason);
    }

    pub fn has_focus(&self) -> bool {
        self.has_focus
    }

    pub fn focus_reason(&self) -> Option<FocusReason> {
        self.focus_reason
    }

    pub fn validator(&self) -> &UrlValidator {
        &self.validator
    }

    pub fn validate(&self) -> ValidationState {
        self.validator.validate(&self.text)
    }

    pub fn fixup(&mut self) {
        self.text = self.validator.fixup(&self.text);
    }
}

/// Pure-Rust state machine porting `OpenUrlDialog` from `modules/gui/qt/dialogs/open/openurl.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OpenUrlDialog {
    last_url: String,
    b_clipboard: bool,
    b_should_enqueue: bool,
    edit: LineEditState,
    window_title: String,
    window_role: String,
    info_text: String,
    tool_tip: String,
    buttons: Vec<DialogButton>,
    result: DialogResult,
    visible: bool,
}

impl Default for OpenUrlDialog {
    fn default() -> Self {
        Self::new(true)
    }
}

impl OpenUrlDialog {
    /// Constructs a new `OpenUrlDialog` matching `OpenUrlDialog::OpenUrlDialog(qt_intf_t *, bool _bClipboard)`.
    ///
    /// Upstream defaults `_bClipboard` to `true` in `openurl.hpp`.
    pub fn new(b_clipboard: bool) -> Self {
        let mut edit = LineEditState::new();
        edit.set_placeholder_text(URL_PLACEHOLDER_TEXT);

        let buttons = vec![
            DialogButton {
                text: PLAY_BUTTON_TEXT.to_string(),
                role: ButtonRole::AcceptRole,
                action: DialogButtonAction::Play,
            },
            DialogButton {
                text: ENQUEUE_BUTTON_TEXT.to_string(),
                role: ButtonRole::AcceptRole,
                action: DialogButtonAction::Enqueue,
            },
            DialogButton {
                text: CANCEL_BUTTON_TEXT.to_string(),
                role: ButtonRole::RejectRole,
                action: DialogButtonAction::Cancel,
            },
        ];

        Self {
            last_url: String::new(),
            b_clipboard,
            b_should_enqueue: false,
            edit,
            window_title: OPEN_URL_WINDOW_TITLE.to_string(),
            window_role: OPEN_URL_WINDOW_ROLE.to_string(),
            info_text: URL_INFO_TEXT.to_string(),
            tool_tip: URL_TOOLTIP_TEXT.to_string(),
            buttons,
            result: DialogResult::Pending,
            visible: false,
        }
    }

    /// Slot `OpenUrlDialog::enqueue()`: marks enqueue mode and accepts the dialog.
    pub fn enqueue(&mut self) {
        self.b_should_enqueue = true;
        self.accept();
    }

    /// Slot `OpenUrlDialog::play()`: accepts the dialog without setting enqueue mode.
    pub fn play(&mut self) {
        self.accept();
    }

    /// Returns the last accepted URL (`OpenUrlDialog::url() const`).
    pub fn url(&self) -> &str {
        &self.last_url
    }

    /// Returns whether the dialog was accepted via Enqueue (`OpenUrlDialog::shouldEnqueue() const`).
    pub fn should_enqueue(&self) -> bool {
        self.b_should_enqueue
    }

    /// Handles `OpenUrlDialog::showEvent(QShowEvent *)` using the standard filesystem probe.
    pub fn show_event(&mut self, clipboard: &dyn ClipboardSource) {
        self.show_event_with_probe(clipboard, &StdPathProbe);
    }

    /// Handles `OpenUrlDialog::showEvent(QShowEvent *)` using an explicit path existence probe.
    pub fn show_event_with_probe(
        &mut self,
        clipboard: &dyn ClipboardSource,
        probe: &dyn PathProbe,
    ) {
        self.visible = true;
        self.result = DialogResult::Pending;
        self.b_should_enqueue = false;
        self.edit.set_focus(FocusReason::OtherFocusReason);

        if !self.last_url.is_empty() && self.edit.text().is_empty() {
            // The text should not have been changed, except if the user clicked Cancel before.
            let prev = self.last_url.clone();
            self.edit.set_text(prev);
        } else {
            self.edit.clear();
        }

        if self.b_clipboard {
            let mut txt = clipboard.text(ClipboardMode::Selection).trim().to_string();

            if txt.is_empty() || !is_mrl_or_existing_path(&txt, probe) {
                txt = clipboard.text(ClipboardMode::Clipboard).trim().to_string();
            }

            if is_mrl_or_existing_path(&txt, probe) {
                self.edit.set_text(txt);
            }
        }
    }

    /// Slot `OpenUrlDialog::accept()`: trims the edit text into `last_url` and marks accepted.
    pub fn accept(&mut self) {
        self.last_url = self.edit.text().trim().to_string();
        self.result = DialogResult::Accepted;
        self.visible = false;
    }

    /// Convenience helper validating that a non-empty URL or path was entered before accepting.
    pub fn accept_non_empty(&mut self) -> VlcResult<&str> {
        if self.edit.text().trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "openurl dialog requires a non-empty URL or file path".to_string(),
            ));
        }
        self.accept();
        Ok(&self.last_url)
    }

    /// Rejects/cancels the dialog without updating `last_url` (`QVLCDialog::reject()`).
    pub fn reject(&mut self) {
        self.result = DialogResult::Rejected;
        self.visible = false;
    }

    /// Dispatches one of the dialog's configured button actions.
    pub fn trigger_button(&mut self, action: DialogButtonAction) {
        match action {
            DialogButtonAction::Play => self.play(),
            DialogButtonAction::Enqueue => self.enqueue(),
            DialogButtonAction::Cancel => self.reject(),
        }
    }

    pub fn is_clipboard_enabled(&self) -> bool {
        self.b_clipboard
    }

    pub fn set_clipboard_enabled(&mut self, enabled: bool) {
        self.b_clipboard = enabled;
    }

    pub fn edit(&self) -> &LineEditState {
        &self.edit
    }

    pub fn edit_mut(&mut self) -> &mut LineEditState {
        &mut self.edit
    }

    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    pub fn window_role(&self) -> &str {
        &self.window_role
    }

    pub fn info_text(&self) -> &str {
        &self.info_text
    }

    pub fn tool_tip(&self) -> &str {
        &self.tool_tip
    }

    pub fn buttons(&self) -> &[DialogButton] {
        &self.buttons
    }

    pub fn result(&self) -> DialogResult {
        self.result
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_initial_layout_and_defaults() {
        let dlg = OpenUrlDialog::default();
        assert_eq!(dlg.window_title(), OPEN_URL_WINDOW_TITLE);
        assert_eq!(dlg.window_role(), OPEN_URL_WINDOW_ROLE);
        assert_eq!(dlg.info_text(), URL_INFO_TEXT);
        assert_eq!(dlg.tool_tip(), URL_TOOLTIP_TEXT);
        assert_eq!(dlg.edit().placeholder_text(), URL_PLACEHOLDER_TEXT);
        assert!(dlg.is_clipboard_enabled());
        assert!(!dlg.should_enqueue());
        assert_eq!(dlg.url(), "");
        assert_eq!(dlg.result(), DialogResult::Pending);
        assert!(!dlg.is_visible());

        assert_eq!(dlg.buttons().len(), 3);
        assert_eq!(dlg.buttons()[0].text, PLAY_BUTTON_TEXT);
        assert_eq!(dlg.buttons()[0].role, ButtonRole::AcceptRole);
        assert_eq!(dlg.buttons()[1].text, ENQUEUE_BUTTON_TEXT);
        assert_eq!(dlg.buttons()[1].role, ButtonRole::AcceptRole);
        assert_eq!(dlg.buttons()[2].text, CANCEL_BUTTON_TEXT);
        assert_eq!(dlg.buttons()[2].role, ButtonRole::RejectRole);
    }

    #[test]
    fn play_and_enqueue_trim_url_and_reset_on_show() {
        let mut dlg = OpenUrlDialog::new(false);
        let empty_clip = MemoryClipboard::default();
        let probe = VirtualPathProbe::new();

        dlg.show_event_with_probe(&empty_clip, &probe);
        assert!(dlg.is_visible());
        assert!(dlg.edit().has_focus());
        assert_eq!(dlg.edit().focus_reason(), Some(FocusReason::OtherFocusReason));

        dlg.edit_mut().set_text("  https://example.org/video.mp4 \n");
        dlg.enqueue();
        assert!(dlg.should_enqueue());
        assert_eq!(dlg.url(), "https://example.org/video.mp4");
        assert_eq!(dlg.result(), DialogResult::Accepted);
        assert!(!dlg.is_visible());

        // Subsequent showEvent resets b_should_enqueue and restores last_url when edit is empty
        dlg.edit_mut().clear();
        dlg.show_event_with_probe(&empty_clip, &probe);
        assert!(!dlg.should_enqueue());
        assert_eq!(dlg.edit().text(), "https://example.org/video.mp4");

        dlg.edit_mut().set_text("  rtsp://127.0.0.1:8554/live  ");
        dlg.play();
        assert!(!dlg.should_enqueue());
        assert_eq!(dlg.url(), "rtsp://127.0.0.1:8554/live");
    }

    #[test]
    fn show_event_clipboard_selection_fallback_and_existing_file() {
        let mut dlg = OpenUrlDialog::new(true);
        let mut probe = VirtualPathProbe::new();
        probe.insert("/media/sample.mkv");

        // Selection has a valid MRL -> takes precedence over Clipboard
        let clip_sel = MemoryClipboard::new(
            "  https://cdn.example.org/a.ts  ",
            "https://cdn.example.org/b.ts",
        );
        dlg.show_event_with_probe(&clip_sel, &probe);
        assert_eq!(dlg.edit().text(), "https://cdn.example.org/a.ts");

        // Selection is non-URL/non-file text -> falls back to Clipboard existing file path
        let clip_fallback = MemoryClipboard::new("random copied words", "  /media/sample.mkv ");
        dlg.show_event_with_probe(&clip_fallback, &probe);
        assert_eq!(dlg.edit().text(), "/media/sample.mkv");

        // Neither Selection nor Clipboard is valid -> edit stays cleared
        let clip_invalid = MemoryClipboard::new("not a url", "/nonexistent/file.mp4");
        dlg.show_event_with_probe(&clip_invalid, &probe);
        assert_eq!(dlg.edit().text(), "");
    }

    #[test]
    fn show_event_edit_clear_branch_and_reject_preserves_last_url() {
        let mut dlg = OpenUrlDialog::new(false);
        let empty_clip = MemoryClipboard::default();
        let probe = VirtualPathProbe::new();

        dlg.edit_mut().set_text("file:///tmp/first.mp4");
        dlg.play();
        assert_eq!(dlg.url(), "file:///tmp/first.mp4");

        // User typed temporary text and clicked Cancel; last_url remains unchanged
        dlg.edit_mut().set_text("unconfirmed-text");
        dlg.trigger_button(DialogButtonAction::Cancel);
        assert_eq!(dlg.result(), DialogResult::Rejected);
        assert_eq!(dlg.url(), "file:///tmp/first.mp4");

        // Because edit.text() was non-empty on show_event, C++ hits the `else edit->clear()` branch
        dlg.show_event_with_probe(&empty_clip, &probe);
        assert_eq!(dlg.edit().text(), "");

        // Now edit.text() IS empty and last_url is non-empty -> restores last_url
        dlg.show_event_with_probe(&empty_clip, &probe);
        assert_eq!(dlg.edit().text(), "file:///tmp/first.mp4");
    }

    #[test]
    fn url_validator_and_accept_non_empty() {
        let validator = UrlValidator;
        assert_eq!(validator.validate(" https://a.b"), ValidationState::Invalid);
        assert_eq!(validator.validate("https://a.b "), ValidationState::Invalid);
        assert_eq!(validator.validate(""), ValidationState::Intermediate);
        assert_eq!(validator.validate("example.com/foo"), ValidationState::Intermediate);
        assert_eq!(
            validator.validate("http://example.com/video.mp4"),
            ValidationState::Acceptable
        );
        assert_eq!(validator.fixup("  http://example.com  "), "http://example.com");

        let mut dlg = OpenUrlDialog::new(false);
        dlg.edit_mut().set_text("   ");
        assert!(matches!(dlg.accept_non_empty(), Err(VlcError::InvalidArg(_))));

        dlg.edit_mut().set_text("  udp://@239.0.0.1:1234 ");
        let accepted = dlg.accept_non_empty().expect("non-empty URL should succeed");
        assert_eq!(accepted, "udp://@239.0.0.1:1234");
    }
}
