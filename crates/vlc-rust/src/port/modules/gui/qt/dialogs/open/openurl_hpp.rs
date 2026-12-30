//! Pure-Rust port of `videolan/vlc` header: `modules/gui/qt/dialogs/open/openurl.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/open/openurl.hpp` ("Open a MRL or clipboard content")
//! - Copyright © 2009 the VideoLAN team
//! - Authors: Jean-Philippe André <jpeg@videolan.org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   ported within MediaStrike alongside LGPL-2.1-or-later / GPL-2.0-or-later VLC sources.

use std::path::Path;

use crate::prelude::{VlcError, VlcResult};

/// Header guard macro parity (`QVLC_OPEN_URL_H_`).
pub const QVLC_OPEN_URL_H: i32 = 1;

/// Default window role assigned to `OpenUrlDialog` (`vlc-open-url`).
pub const OPEN_URL_WINDOW_ROLE: &str = "vlc-open-url";

/// Default window title assigned to `OpenUrlDialog`.
pub const OPEN_URL_WINDOW_TITLE: &str = "Open URL";

/// Focus reason passed when activating the URL input field (`Qt::FocusReason`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FocusReason {
    Mouse,
    Tab,
    Backtab,
    ActiveWindow,
    Popup,
    Shortcut,
    MenuBar,
    #[default]
    Other,
}

/// Dialog acceptance state corresponding to `QDialog::DialogCode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DialogCode {
    #[default]
    Rejected,
    Accepted,
}

/// Show event metadata corresponding to `QShowEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ShowEvent {
    pub spontaneous: bool,
}

impl ShowEvent {
    /// Creates a new `ShowEvent`.
    pub const fn new(spontaneous: bool) -> Self {
        Self { spontaneous }
    }
}

/// Snapshot of clipboard buffers (`QClipboard::Selection` and `QClipboard::Clipboard`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ClipboardSnapshot {
    /// Primary X11/Wayland selection buffer (`QClipboard::Selection`).
    pub selection: String,
    /// Standard system clipboard buffer (`QClipboard::Clipboard`).
    pub clipboard: String,
}

impl ClipboardSnapshot {
    /// Creates a snapshot from selection and clipboard text.
    pub fn new(selection: impl Into<String>, clipboard: impl Into<String>) -> Self {
        Self {
            selection: selection.into(),
            clipboard: clipboard.into(),
        }
    }
}

/// State model for the dialog's URL input widget (`QLineEdit *edit`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LineEditState {
    text: String,
    placeholder_text: String,
    has_focus: bool,
    focus_reason: Option<FocusReason>,
}

impl LineEditState {
    /// Creates a new line edit with placeholder text.
    pub fn new(placeholder_text: impl Into<String>) -> Self {
        Self {
            text: String::new(),
            placeholder_text: placeholder_text.into(),
            has_focus: false,
            focus_reason: None,
        }
    }

    /// Returns the current text (`QLineEdit::text()`).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Sets the current text (`QLineEdit::setText()`).
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Clears the current text (`QLineEdit::clear()`).
    pub fn clear(&mut self) {
        self.text.clear();
    }

    /// Returns the placeholder text (`QLineEdit::placeholderText()`).
    pub fn placeholder_text(&self) -> &str {
        &self.placeholder_text
    }

    /// Grants input focus with the given reason (`QWidget::setFocus(Qt::FocusReason)`).
    pub fn set_focus(&mut self, reason: FocusReason) {
        self.has_focus = true;
        self.focus_reason = Some(reason);
    }

    /// Returns whether the line edit currently has focus.
    pub fn has_focus(&self) -> bool {
        self.has_focus
    }

    /// Returns the most recent focus reason, if focused.
    pub fn focus_reason(&self) -> Option<FocusReason> {
        self.focus_reason
    }
}

/// Pure-Rust representation of `OpenUrlDialog` (`class OpenUrlDialog : public QVLCDialog`).
///
/// Manages entering a Media Resource Locator (MRL) or local file path, optionally
/// auto-populating from the clipboard on show, and distinguishing immediate playback
/// (`play`) from playlist queueing (`enqueue`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OpenUrlDialog {
    last_url: String,
    b_clipboard: bool,
    b_should_enqueue: bool,
    edit: LineEditState,
    window_title: String,
    window_role: String,
    result: DialogCode,
}

impl Default for OpenUrlDialog {
    fn default() -> Self {
        Self::new(true)
    }
}

impl OpenUrlDialog {
    /// Constructs an `OpenUrlDialog` (`OpenUrlDialog(qt_intf_t *, bool bClipboard = true)`).
    pub fn new(b_clipboard: bool) -> Self {
        Self {
            last_url: String::new(),
            b_clipboard,
            b_should_enqueue: false,
            edit: LineEditState::new("Enter URL here..."),
            window_title: OPEN_URL_WINDOW_TITLE.to_string(),
            window_role: OPEN_URL_WINDOW_ROLE.to_string(),
            result: DialogCode::Rejected,
        }
    }

    /// Returns the last accepted URL/MRL (`QString url() const`).
    pub fn url(&self) -> &str {
        &self.last_url
    }

    /// Returns whether the user chose to enqueue rather than play immediately
    /// (`bool shouldEnqueue() const`).
    pub fn should_enqueue(&self) -> bool {
        self.b_should_enqueue
    }

    /// Returns whether clipboard inspection on show is enabled (`bClipboard`).
    pub fn clipboard_enabled(&self) -> bool {
        self.b_clipboard
    }

    /// Enables or disables clipboard inspection on show.
    pub fn set_clipboard_enabled(&mut self, enabled: bool) {
        self.b_clipboard = enabled;
    }

    /// Returns the dialog window title.
    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    /// Returns the dialog window role (`vlc-open-url`).
    pub fn window_role(&self) -> &str {
        &self.window_role
    }

    /// Returns the current dialog acceptance state.
    pub fn result(&self) -> DialogCode {
        self.result
    }

    /// Provides read access to the underlying line edit state.
    pub fn edit(&self) -> &LineEditState {
        &self.edit
    }

    /// Provides mutable access to the underlying line edit state.
    pub fn edit_mut(&mut self) -> &mut LineEditState {
        &mut self.edit
    }

    /// Private slot `enqueue()`: marks enqueue mode and accepts the dialog.
    pub fn enqueue(&mut self) {
        self.b_should_enqueue = true;
        self.accept();
    }

    /// Private slot `play()`: accepts the dialog for immediate playback.
    pub fn play(&mut self) {
        self.accept();
    }

    /// Handles `showEvent(QShowEvent *ev)` using a filesystem existence check for local paths.
    pub fn show_event(&mut self, ev: &ShowEvent, clipboard: Option<&ClipboardSnapshot>) {
        self.show_event_with(ev, clipboard, |candidate| Path::new(candidate).exists());
    }

    /// Handles `showEvent(QShowEvent *ev)` with a caller-supplied path existence predicate.
    ///
    /// Resets `b_should_enqueue`, focuses the URL edit box, restores `last_url` only when
    /// the edit box is empty (or clears unaccepted text), and when `b_clipboard` is enabled
    /// checks `Selection` then `Clipboard` for a scheme (`"://"`) or existing file path.
    pub fn show_event_with<F>(
        &mut self,
        _ev: &ShowEvent,
        clipboard: Option<&ClipboardSnapshot>,
        path_exists: F,
    ) where
        F: Fn(&str) -> bool,
    {
        self.b_should_enqueue = false;
        self.edit.set_focus(FocusReason::Other);

        if !self.last_url.is_empty() && self.edit.text().is_empty() {
            self.edit.set_text(self.last_url.clone());
        } else {
            self.edit.clear();
        }

        if self.b_clipboard {
            if let Some(snap) = clipboard {
                let mut txt = snap.selection.trim();
                if !is_mrl_or_path(txt, &path_exists) {
                    txt = snap.clipboard.trim();
                }
                if is_mrl_or_path(txt, &path_exists) {
                    self.edit.set_text(txt);
                }
            }
        }
    }

    /// Public slot `accept()`: captures the trimmed URL from `edit` and marks the dialog accepted.
    pub fn accept(&mut self) {
        self.last_url = self.edit.text().trim().to_string();
        self.result = DialogCode::Accepted;
    }

    /// Rejects the dialog without updating `last_url`.
    pub fn reject(&mut self) {
        self.result = DialogCode::Rejected;
    }

    /// Accepts the dialog and returns an error if the trimmed URL is empty.
    pub fn try_accept(&mut self) -> VlcResult<&str> {
        let trimmed = self.edit.text().trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("URL must not be empty".to_string()));
        }
        self.accept();
        Ok(self.url())
    }
}

/// Returns `true` when `candidate` is non-empty and looks like an MRL (`"://"`) or an existing path.
fn is_mrl_or_path<F>(candidate: &str, path_exists: &F) -> bool
where
    F: Fn(&str) -> bool,
{
    !candidate.is_empty() && (candidate.contains("://") || path_exists(candidate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_and_constants() {
        assert_eq!(QVLC_OPEN_URL_H, 1);
        let dlg = OpenUrlDialog::default();
        assert!(dlg.clipboard_enabled());
        assert!(!dlg.should_enqueue());
        assert_eq!(dlg.url(), "");
        assert_eq!(dlg.window_title(), "Open URL");
        assert_eq!(dlg.window_role(), "vlc-open-url");
        assert_eq!(dlg.result(), DialogCode::Rejected);
    }

    #[test]
    fn test_play_and_enqueue_accept_trims_url() {
        let mut dlg = OpenUrlDialog::new(false);
        dlg.edit_mut().set_text("  https://example.org/stream.m3u8  ");
        dlg.play();

        assert_eq!(dlg.url(), "https://example.org/stream.m3u8");
        assert!(!dlg.should_enqueue());
        assert_eq!(dlg.result(), DialogCode::Accepted);

        dlg.edit_mut().set_text("  rtsp://127.0.0.1:8554/live ");
        dlg.enqueue();

        assert_eq!(dlg.url(), "rtsp://127.0.0.1:8554/live");
        assert!(dlg.should_enqueue());
        assert_eq!(dlg.result(), DialogCode::Accepted);
    }

    #[test]
    fn test_show_event_restores_last_url_or_clears_stale_text() {
        let mut dlg = OpenUrlDialog::new(false);
        dlg.edit_mut().set_text("file:///tmp/video.mkv");
        dlg.enqueue();
        assert!(dlg.should_enqueue());

        // Clear edit text (simulating reopen after accept) -> last_url should be restored
        dlg.edit_mut().clear();
        dlg.show_event(&ShowEvent::default(), None);
        assert!(!dlg.should_enqueue());
        assert!(dlg.edit().has_focus());
        assert_eq!(dlg.edit().focus_reason(), Some(FocusReason::Other));
        assert_eq!(dlg.edit().text(), "file:///tmp/video.mkv");

        // If user edited text and cancelled before showing again, edit is cleared
        dlg.edit_mut().set_text("cancelled_partial_input");
        dlg.reject();
        dlg.show_event(&ShowEvent::default(), None);
        assert_eq!(dlg.edit().text(), "");
    }

    #[test]
    fn test_show_event_clipboard_selection_and_fallback() {
        let mut dlg = OpenUrlDialog::new(true);
        let ev = ShowEvent::new(false);

        // Selection lacks scheme and path -> falls back to clipboard MRL
        let snap = ClipboardSnapshot::new("not a url", "  http://streams.videolan.org/test.mp4 ");
        dlg.show_event_with(&ev, Some(&snap), |_| false);
        assert_eq!(dlg.edit().text(), "http://streams.videolan.org/test.mp4");

        // Selection has existing local file path -> takes precedence over clipboard
        let snap2 = ClipboardSnapshot::new("/media/movie.mp4", "http://fallback.invalid/a");
        dlg.show_event_with(&ev, Some(&snap2), |p| p == "/media/movie.mp4");
        assert_eq!(dlg.edit().text(), "/media/movie.mp4");

        // Empty edit rejects in try_accept
        dlg.edit_mut().set_text("   ");
        assert!(matches!(dlg.try_accept(), Err(VlcError::InvalidArg(_))));
    }
}
