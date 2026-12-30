//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/panels/dialogs/VLCCoreDialogProvider.h`.
//!
//! Upstream source: `modules/gui/macosx/panels/dialogs/VLCCoreDialogProvider.h`
//! Copyright (C) 2005-2016 VLC authors and VideoLAN
//! Authors: Derk-Jan Hartman <hartman at videolan dot org>
//!          Felix Paul Kühne <fkuehne at videolan dot org>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Default localized label strings applied during `awakeFromNib` for the
/// macOS core dialog outlets.
pub const DEFAULT_USERNAME_LABEL: &str = "Username";
pub const DEFAULT_PASSWORD_LABEL: &str = "Password";
pub const DEFAULT_CANCEL_TITLE: &str = "Cancel";
pub const DEFAULT_OK_TITLE: &str = "OK";
pub const DEFAULT_REMEMBER_TITLE: &str = "Remember";

/// Modal stop codes returned by `VLCCoreDialogProvider` IBAction handlers.
pub const MODAL_STOP_CANCEL: i32 = 0;
pub const MODAL_STOP_OK: i32 = 1;
pub const MODAL_STOP_PROGRESS_CANCEL: i32 = -1;

/// Pure-Rust representation of a Cocoa `NSWindow` outlet (`@property NSWindow *`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsWindowState {
    pub title: String,
    pub visible: bool,
    pub centered: bool,
}

impl NsWindowState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn center(&mut self) {
        self.centered = true;
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn close(&mut self) {
        self.visible = false;
    }
}

/// Pure-Rust representation of a Cocoa `NSButton` outlet (`@property NSButton *`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsButtonState {
    pub title: String,
    pub enabled: bool,
    pub hidden: bool,
    pub checked: bool,
}

impl Default for NsButtonState {
    fn default() -> Self {
        Self {
            title: String::new(),
            enabled: true,
            hidden: false,
            checked: false,
        }
    }
}

impl NsButtonState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }
}

/// Pure-Rust representation of a Cocoa `NSTextField` outlet (`@property NSTextField *`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTextFieldState {
    pub string_value: String,
}

impl NsTextFieldState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }
}

/// Pure-Rust representation of a Cocoa `NSProgressIndicator` outlet.
#[derive(Debug, Clone, PartialEq)]
pub struct NsProgressIndicatorState {
    pub indeterminate: bool,
    pub double_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub animating: bool,
    pub uses_threaded_animation: bool,
}

impl Default for NsProgressIndicatorState {
    fn default() -> Self {
        Self {
            indeterminate: false,
            double_value: 0.0,
            min_value: 0.0,
            max_value: 1.0,
            animating: false,
            uses_threaded_animation: false,
        }
    }
}

impl NsProgressIndicatorState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start_animation(&mut self) {
        self.animating = true;
    }

    pub fn stop_animation(&mut self) {
        self.animating = false;
    }
}

/// Single error entry recorded in `VLCErrorWindowController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorLogEntry {
    pub title: String,
    pub message: String,
}

/// Pure-Rust representation of forward-declared `@class VLCErrorWindowController;`
/// exposed via `@property (readonly) VLCErrorWindowController* errorPanel;`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCErrorWindowController {
    visible: bool,
    errors: Vec<ErrorLogEntry>,
}

impl VLCErrorWindowController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn show_window(&mut self) {
        self.visible = true;
    }

    pub fn close_window(&mut self) {
        self.visible = false;
    }

    pub fn add_error(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.errors.push(ErrorLogEntry {
            title: title.into(),
            message: message.into(),
        });
    }

    pub fn errors(&self) -> &[ErrorLogEntry] {
        &self.errors
    }
}

/// Modal lifecycle state of `VLCCoreDialogProvider`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum DialogModalState {
    #[default]
    Idle,
    RunningAuthentication,
    RunningProgress,
    Stopped(i32),
}

/// Outcome produced when an authentication modal dialog completes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthenticationSubmission {
    Dismissed,
    Submitted {
        username: String,
        password: String,
        store_password: bool,
    },
}

/// Pure-Rust port of `@interface VLCCoreDialogProvider : NSObject` declared in
/// `modules/gui/macosx/panels/dialogs/VLCCoreDialogProvider.h`.
#[derive(Debug, Clone)]
pub struct VLCCoreDialogProvider {
    // Authentication dialog outlets
    pub authentication_window: NsWindowState,
    pub authentication_cancel_button: NsButtonState,
    pub authentication_description_label: NsTextFieldState,
    pub authentication_login_text_field: NsTextFieldState,
    pub authentication_login_label: NsTextFieldState,
    pub authentication_ok_button: NsButtonState,
    pub authentication_password_text_field: NsTextFieldState,
    pub authentication_password_label: NsTextFieldState,
    pub authentication_title_label: NsTextFieldState,
    pub authentication_store_password_checkbox: NsButtonState,

    // Progress dialog outlets
    pub progress_window: NsWindowState,
    pub progress_indicator: NsProgressIndicatorState,
    pub progress_cancel_button: NsButtonState,
    pub progress_description_label: NsTextFieldState,
    pub progress_title_label: NsTextFieldState,

    // Readonly lazily-created error panel (`@property (readonly) VLCErrorWindowController* errorPanel;`)
    error_panel: Option<VLCErrorWindowController>,
    modal_state: DialogModalState,
}

impl Default for VLCCoreDialogProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCCoreDialogProvider {
    /// Creates a new `VLCCoreDialogProvider` with `awakeFromNib` defaults applied.
    pub fn new() -> Self {
        let mut provider = Self {
            authentication_window: NsWindowState::new(),
            authentication_cancel_button: NsButtonState::new(),
            authentication_description_label: NsTextFieldState::new(),
            authentication_login_text_field: NsTextFieldState::new(),
            authentication_login_label: NsTextFieldState::new(),
            authentication_ok_button: NsButtonState::new(),
            authentication_password_text_field: NsTextFieldState::new(),
            authentication_password_label: NsTextFieldState::new(),
            authentication_title_label: NsTextFieldState::new(),
            authentication_store_password_checkbox: NsButtonState::new(),
            progress_window: NsWindowState::new(),
            progress_indicator: NsProgressIndicatorState::new(),
            progress_cancel_button: NsButtonState::new(),
            progress_description_label: NsTextFieldState::new(),
            progress_title_label: NsTextFieldState::new(),
            error_panel: None,
            modal_state: DialogModalState::Idle,
        };
        provider.awake_from_nib();
        provider
    }

    /// Port of `- (void)awakeFromNib` configuring default authentication and
    /// progress dialog labels and threaded indicator animation.
    pub fn awake_from_nib(&mut self) {
        self.authentication_login_label
            .set_string_value(DEFAULT_USERNAME_LABEL);
        self.authentication_password_label
            .set_string_value(DEFAULT_PASSWORD_LABEL);
        self.authentication_cancel_button
            .set_title(DEFAULT_CANCEL_TITLE);
        self.authentication_ok_button.set_title(DEFAULT_OK_TITLE);
        self.authentication_store_password_checkbox
            .set_title(DEFAULT_REMEMBER_TITLE);

        self.progress_cancel_button.set_title(DEFAULT_CANCEL_TITLE);
        self.progress_indicator.uses_threaded_animation = true;
    }

    /// Port of `@property (readonly) VLCErrorWindowController* errorPanel;`.
    /// Lazily instantiates the error window controller on first access.
    pub fn error_panel(&mut self) -> &mut VLCErrorWindowController {
        self.error_panel
            .get_or_insert_with(VLCErrorWindowController::new)
    }

    /// Non-mutating inspection of the error panel if already instantiated.
    pub fn existing_error_panel(&self) -> Option<&VLCErrorWindowController> {
        self.error_panel.as_ref()
    }

    /// Returns the current modal state of the dialog provider.
    pub fn modal_state(&self) -> DialogModalState {
        self.modal_state
    }

    /// Records an error into `errorPanel` and shows the panel window.
    pub fn display_error_with_title(
        &mut self,
        title: impl Into<String>,
        text: impl Into<String>,
    ) {
        let panel = self.error_panel();
        panel.show_window();
        panel.add_error(title, text);
    }

    /// Prepares the authentication dialog outlets before running the modal loop.
    pub fn prepare_login_dialog(
        &mut self,
        title: impl Into<String>,
        text: impl Into<String>,
        username: impl Into<String>,
        ask_to_store: bool,
    ) {
        let title = title.into();
        self.authentication_title_label.set_string_value(title.clone());
        self.authentication_window.title = title;
        self.authentication_description_label.set_string_value(text);
        self.authentication_login_text_field.set_string_value(username);
        self.authentication_password_text_field.set_string_value("");
        self.authentication_store_password_checkbox.hidden = !ask_to_store;
        self.authentication_store_password_checkbox.checked = false;
        self.authentication_window.center();
        self.authentication_window.show();
        self.modal_state = DialogModalState::RunningAuthentication;
    }

    /// Port of `- (IBAction)authenticationDialogAction:(id)sender;`.
    ///
    /// Stops the authentication modal with `MODAL_STOP_OK` (`1`) when triggered
    /// by the OK button, or `MODAL_STOP_CANCEL` (`0`) otherwise.
    pub fn authentication_dialog_action(&mut self, sender_title: &str) -> i32 {
        let code = if sender_title == self.authentication_ok_button.title {
            MODAL_STOP_OK
        } else {
            MODAL_STOP_CANCEL
        };
        self.modal_state = DialogModalState::Stopped(code);
        self.authentication_window.close();
        code
    }

    /// Extracts the authentication dialog result after the modal session stops.
    pub fn finish_authentication_dialog(&mut self) -> AuthenticationSubmission {
        self.authentication_window.close();
        match self.modal_state {
            DialogModalState::Stopped(MODAL_STOP_OK) => AuthenticationSubmission::Submitted {
                username: self.authentication_login_text_field.string_value.clone(),
                password: self.authentication_password_text_field.string_value.clone(),
                store_password: self.authentication_store_password_checkbox.checked,
            },
            _ => AuthenticationSubmission::Dismissed,
        }
    }

    /// Prepares the progress dialog outlets before running the modal loop.
    pub fn prepare_progress_dialog(
        &mut self,
        title: impl Into<String>,
        text: impl Into<String>,
        indeterminate: bool,
        position: f64,
        cancel_title: Option<&str>,
    ) -> VlcResult<()> {
        if !position.is_finite() {
            return Err(VlcError::InvalidArg(
                "progress position must be finite".to_string(),
            ));
        }
        let title = title.into();
        self.progress_title_label.set_string_value(title.clone());
        self.progress_window.title = title;
        self.progress_description_label.set_string_value(text);
        self.progress_indicator.indeterminate = indeterminate;
        self.progress_indicator.double_value = position;

        match cancel_title {
            Some(label) if !label.is_empty() => {
                self.progress_cancel_button.set_title(label);
                self.progress_cancel_button.enabled = true;
            }
            _ => {
                self.progress_cancel_button.set_title(DEFAULT_CANCEL_TITLE);
                self.progress_cancel_button.enabled = false;
            }
        }

        self.progress_indicator.start_animation();
        self.progress_window.center();
        self.progress_window.show();
        self.modal_state = DialogModalState::RunningProgress;
        Ok(())
    }

    /// Updates a displayed determinate progress dialog with a new position and text.
    pub fn update_progress_dialog(
        &mut self,
        position: f64,
        text: impl Into<String>,
    ) -> VlcResult<()> {
        if !position.is_finite() {
            return Err(VlcError::InvalidArg(
                "progress position must be finite".to_string(),
            ));
        }
        if !self.progress_indicator.indeterminate {
            self.progress_indicator.double_value = position;
            self.progress_description_label.set_string_value(text);
        }
        Ok(())
    }

    /// Port of `- (IBAction)progressDialogAction:(id)sender;`.
    ///
    /// Stops the progress modal with `MODAL_STOP_PROGRESS_CANCEL` (`-1`).
    pub fn progress_dialog_action(&mut self) -> i32 {
        self.progress_indicator.stop_animation();
        self.progress_window.close();
        self.modal_state = DialogModalState::Stopped(MODAL_STOP_PROGRESS_CANCEL);
        MODAL_STOP_PROGRESS_CANCEL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_from_nib_initializes_default_outlets() {
        let provider = VLCCoreDialogProvider::new();
        assert_eq!(provider.authentication_login_label.string_value, "Username");
        assert_eq!(provider.authentication_password_label.string_value, "Password");
        assert_eq!(provider.authentication_cancel_button.title, "Cancel");
        assert_eq!(provider.authentication_ok_button.title, "OK");
        assert_eq!(provider.authentication_store_password_checkbox.title, "Remember");
        assert_eq!(provider.progress_cancel_button.title, "Cancel");
        assert!(provider.progress_indicator.uses_threaded_animation);
        assert!(provider.existing_error_panel().is_none());
    }

    #[test]
    fn authentication_dialog_action_ok_and_cancel_transitions() {
        let mut provider = VLCCoreDialogProvider::new();
        provider.prepare_login_dialog("SMB Auth", "Enter credentials", "alice", true);
        assert!(provider.authentication_window.visible);
        assert!(!provider.authentication_store_password_checkbox.hidden);

        provider
            .authentication_password_text_field
            .set_string_value("secret");
        provider.authentication_store_password_checkbox.checked = true;

        let ok_code = provider.authentication_dialog_action("OK");
        assert_eq!(ok_code, MODAL_STOP_OK);
        assert_eq!(
            provider.finish_authentication_dialog(),
            AuthenticationSubmission::Submitted {
                username: "alice".to_string(),
                password: "secret".to_string(),
                store_password: true,
            }
        );

        provider.prepare_login_dialog("SMB Auth", "Retry", "alice", false);
        assert!(provider.authentication_store_password_checkbox.hidden);
        let cancel_code = provider.authentication_dialog_action("Cancel");
        assert_eq!(cancel_code, MODAL_STOP_CANCEL);
        assert_eq!(
            provider.finish_authentication_dialog(),
            AuthenticationSubmission::Dismissed
        );
    }

    #[test]
    fn progress_dialog_lifecycle_and_validation() {
        let mut provider = VLCCoreDialogProvider::new();
        assert!(provider
            .prepare_progress_dialog("Indexing", "Scanning media", false, 0.25, Some("Abort"))
            .is_ok());
        assert!(provider.progress_window.visible);
        assert!(provider.progress_indicator.animating);
        assert!(provider.progress_cancel_button.enabled);
        assert_eq!(provider.progress_cancel_button.title, "Abort");

        assert!(provider.update_progress_dialog(0.75, "Almost done").is_ok());
        assert_eq!(provider.progress_indicator.double_value, 0.75);
        assert_eq!(
            provider.progress_description_label.string_value,
            "Almost done"
        );

        let err = provider.update_progress_dialog(f64::NAN, "bad");
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));

        assert_eq!(provider.progress_dialog_action(), MODAL_STOP_PROGRESS_CANCEL);
        assert!(!provider.progress_window.visible);
        assert!(!provider.progress_indicator.animating);
        assert_eq!(
            provider.modal_state(),
            DialogModalState::Stopped(MODAL_STOP_PROGRESS_CANCEL)
        );
    }

    #[test]
    fn error_panel_is_lazily_created_and_records_errors() {
        let mut provider = VLCCoreDialogProvider::new();
        assert!(provider.existing_error_panel().is_none());

        provider.display_error_with_title("Playback Failed", "Unsupported codec");
        let panel = provider
            .existing_error_panel()
            .expect("error panel should be initialized");
        assert!(panel.is_visible());
        assert_eq!(
            panel.errors(),
            &[ErrorLogEntry {
                title: "Playback Failed".to_string(),
                message: "Unsupported codec".to_string(),
            }]
        );
    }
}
