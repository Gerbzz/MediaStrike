//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/panels/dialogs/VLCCoreDialogProvider.m`
//! (and its companion interface `VLCCoreDialogProvider.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/panels/dialogs/VLCCoreDialogProvider.m`
//! - Copyright (C) 2005-2019 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC dialog headers and macOS GUI module).
//!
//! This module implements the macOS Core Dialogs provider state machine (`VLCCoreDialogProvider`),
//! handling error panels, login/authentication modals, question alerts, and progress modals along
//! with VLC dialog callback registration and response dispatch.

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Nib resource name loaded by `VLCCoreDialogProvider::new`.
pub const CORE_DIALOGS_NIB_NAME: &str = "CoreDialogs";

/// Default localized/standard UI strings applied in `awake_from_nib`.
pub const DEFAULT_LABEL_USERNAME: &str = "Username";
pub const DEFAULT_LABEL_PASSWORD: &str = "Password";
pub const DEFAULT_BUTTON_CANCEL: &str = "Cancel";
pub const DEFAULT_BUTTON_OK: &str = "OK";
pub const DEFAULT_CHECKBOX_REMEMBER: &str = "Remember";

/// Escape key equivalent (`0x1b`) bound to the cancel button on question alerts.
pub const ESCAPE_KEY_EQUIVALENT: &str = "\u{001b}";

/// Modal return code used when a dialog is cancelled externally or via Cancel button in auth.
pub const MODAL_RETURN_CANCEL: i64 = 0;
/// Modal return code used when the OK button confirms authentication.
pub const MODAL_RETURN_OK: i64 = 1;
/// Modal return code used by `progress_dialog_action`.
pub const MODAL_RETURN_PROGRESS_CANCEL: i64 = -1;

/// Action index for the first question button (`vlc_dialog_id_post_action(id, 1)`).
pub const DIALOG_ACTION_PRIMARY: i32 = 1;
/// Action index for the second question button (`vlc_dialog_id_post_action(id, 2)`).
pub const DIALOG_ACTION_SECONDARY: i32 = 2;

/// Opaque identifier for an active VLC dialog (`vlc_dialog_id *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcDialogId(pub u64);

impl VlcDialogId {
    /// Returns `true` when the identifier represents a valid non-null dialog handle.
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

impl fmt::Display for VlcDialogId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "vlc_dialog_id({})", self.0)
    }
}

/// Severity/type of a question dialog (`vlc_dialog_question_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcDialogQuestionType {
    #[default]
    Normal = 0,
    Warning = 1,
    Critical = 2,
}

/// macOS `NSAlertStyle` mapped from `VlcDialogQuestionType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AlertStyle {
    #[default]
    Informational,
    Warning,
    Critical,
}

impl From<VlcDialogQuestionType> for AlertStyle {
    fn from(question_type: VlcDialogQuestionType) -> Self {
        match question_type {
            VlcDialogQuestionType::Warning => Self::Warning,
            VlcDialogQuestionType::Critical => Self::Critical,
            VlcDialogQuestionType::Normal => Self::Informational,
        }
    }
}

/// Button selection returned by a modal `NSAlert` question dialog.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QuestionButtonReturn {
    FirstButton,
    SecondButton,
    ThirdButton,
    Other,
}

/// Single error record stored by `VlcErrorWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ErrorEntry {
    pub title: String,
    pub message: String,
}

/// Pure-Rust model of `VLCErrorWindowController` (`_errorPanel`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcErrorWindowController {
    pub window_visible: bool,
    pub errors: Vec<ErrorEntry>,
}

impl VlcErrorWindowController {
    /// Creates a new hidden error window controller with an empty error log.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `[_errorPanel showWindow:nil]`.
    pub fn show_window(&mut self) {
        self.window_visible = true;
    }

    /// Mirrors `[_errorPanel addError:title withMsg:text]`.
    pub fn add_error(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.errors.push(ErrorEntry {
            title: title.into(),
            message: message.into(),
        });
    }
}

/// UI state of the authentication/login dialog outlets from `VLCCoreDialogProvider.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AuthenticationDialogState {
    pub window_title: String,
    pub title_label: String,
    pub description_label: String,
    pub login_label: String,
    pub password_label: String,
    pub login_text_field: String,
    pub password_text_field: String,
    pub ok_button_title: String,
    pub cancel_button_title: String,
    pub store_password_checkbox_title: String,
    pub store_password_hidden: bool,
    pub store_password_checked: bool,
    pub window_open: bool,
    pub centered: bool,
}

impl Default for AuthenticationDialogState {
    fn default() -> Self {
        Self {
            window_title: String::new(),
            title_label: String::new(),
            description_label: String::new(),
            login_label: DEFAULT_LABEL_USERNAME.to_owned(),
            password_label: DEFAULT_LABEL_PASSWORD.to_owned(),
            login_text_field: String::new(),
            password_text_field: String::new(),
            ok_button_title: DEFAULT_BUTTON_OK.to_owned(),
            cancel_button_title: DEFAULT_BUTTON_CANCEL.to_owned(),
            store_password_checkbox_title: DEFAULT_CHECKBOX_REMEMBER.to_owned(),
            store_password_hidden: true,
            store_password_checked: false,
            window_open: false,
            centered: false,
        }
    }
}

/// UI state of the progress dialog outlets from `VLCCoreDialogProvider.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressDialogState {
    pub window_title: String,
    pub title_label: String,
    pub description_label: String,
    pub indeterminate: bool,
    pub position: f64,
    pub cancel_button_title: String,
    pub cancel_button_enabled: bool,
    pub uses_threaded_animation: bool,
    pub animating: bool,
    pub window_open: bool,
    pub centered: bool,
}

impl Default for ProgressDialogState {
    fn default() -> Self {
        Self {
            window_title: String::new(),
            title_label: String::new(),
            description_label: String::new(),
            indeterminate: false,
            position: 0.0,
            cancel_button_title: DEFAULT_BUTTON_CANCEL.to_owned(),
            cancel_button_enabled: false,
            uses_threaded_animation: true,
            animating: false,
            window_open: false,
            centered: false,
        }
    }
}

/// Constructed alert configuration corresponding to `NSAlert` in `displayQuestion`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestionAlertConfig {
    pub dialog_id: VlcDialogId,
    pub message_text: String,
    pub informative_text: String,
    pub action1_button: String,
    pub action2_button: String,
    pub cancel_button: String,
    pub cancel_key_equivalent: String,
    pub alert_style: AlertStyle,
}

/// Response dispatched back to VLC dialog core (`vlc_dialog_id_*`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DialogResponse {
    /// `vlc_dialog_id_dismiss(dialogID)`
    Dismissed(VlcDialogId),
    /// `vlc_dialog_id_post_login(dialogID, username, password, store)`
    Login {
        id: VlcDialogId,
        username: String,
        password: String,
        store: bool,
    },
    /// `vlc_dialog_id_post_action(dialogID, i_action)`
    Action { id: VlcDialogId, action: i32 },
}

/// Optional sink receiving VLC dialog responses (`vlc_dialog_id_dismiss`, `post_login`, `post_action`).
pub trait VlcDialogSink {
    fn dismiss(&mut self, id: VlcDialogId) -> VlcResult<()>;
    fn post_login(
        &mut self,
        id: VlcDialogId,
        username: &str,
        password: &str,
        store: bool,
    ) -> VlcResult<()>;
    fn post_action(&mut self, id: VlcDialogId, action: i32) -> VlcResult<()>;
}

/// Callback descriptor flags mirroring `vlc_dialog_cbs` and `vlc_dialog_error_cbs` registration.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct RegisteredCallbacks {
    pub display_error: bool,
    pub display_login: bool,
    pub display_question: bool,
    pub display_progress: bool,
    pub cancel: bool,
    pub update_progress: bool,
}

impl RegisteredCallbacks {
    pub const fn all_enabled() -> Self {
        Self {
            display_error: true,
            display_login: true,
            display_question: true,
            display_progress: true,
            cancel: true,
            update_progress: true,
        }
    }

    pub const fn none() -> Self {
        Self {
            display_error: false,
            display_login: false,
            display_question: false,
            display_progress: false,
            cancel: false,
            update_progress: false,
        }
    }
}

/// Pure-Rust port of `VLCCoreDialogProvider`.
///
/// Tracks registration of the VLC core dialog callbacks, lazily owns the error window controller,
/// manages authentication/question/progress dialog state transitions, and emits typed
/// [`DialogResponse`] values instead of raw `vlc_dialog_id_*` C FFI calls.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCoreDialogProvider {
    pub nib_name: &'static str,
    pub callbacks: RegisteredCallbacks,
    pub error_panel: Option<VlcErrorWindowController>,
    pub auth_dialog: AuthenticationDialogState,
    pub progress_dialog: ProgressDialogState,
    pub active_modal_code: Option<i64>,
    pub modal_running: bool,
    pub active_progress_dialog_id: Option<VlcDialogId>,
    pub responses: Vec<DialogResponse>,
}

impl Default for VlcCoreDialogProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VlcCoreDialogProvider {
    fn drop(&mut self) {
        self.deinit();
    }
}

impl VlcCoreDialogProvider {
    /// Initializes `VLCCoreDialogProvider`, loads `"CoreDialogs"` nib defaults, and registers
    /// error + interactive dialog callbacks.
    pub fn new() -> Self {
        let mut provider = Self {
            nib_name: CORE_DIALOGS_NIB_NAME,
            callbacks: RegisteredCallbacks::all_enabled(),
            error_panel: None,
            auth_dialog: AuthenticationDialogState::default(),
            progress_dialog: ProgressDialogState::default(),
            active_modal_code: None,
            modal_running: false,
            active_progress_dialog_id: None,
            responses: Vec::new(),
        };
        provider.awake_from_nib();
        provider
    }

    /// Mirrors `- (void)dealloc`: unregisters dialog and error callbacks.
    pub fn deinit(&mut self) {
        self.callbacks = RegisteredCallbacks::none();
    }

    /// Mirrors `- (void)awakeFromNib`: resets standard control labels and threaded animation flag.
    pub fn awake_from_nib(&mut self) {
        self.auth_dialog.login_label = DEFAULT_LABEL_USERNAME.to_owned();
        self.auth_dialog.password_label = DEFAULT_LABEL_PASSWORD.to_owned();
        self.auth_dialog.cancel_button_title = DEFAULT_BUTTON_CANCEL.to_owned();
        self.auth_dialog.ok_button_title = DEFAULT_BUTTON_OK.to_owned();
        self.auth_dialog.store_password_checkbox_title = DEFAULT_CHECKBOX_REMEMBER.to_owned();

        self.progress_dialog.cancel_button_title = DEFAULT_BUTTON_CANCEL.to_owned();
        self.progress_dialog.uses_threaded_animation = true;
    }

    /// Mirrors `- (VLCErrorWindowController *)errorPanel`: lazily allocates and returns the panel.
    pub fn error_panel(&mut self) -> &mut VlcErrorWindowController {
        self.error_panel
            .get_or_insert_with(VlcErrorWindowController::new)
    }

    /// Mirrors `displayErrorCallback` / `- (void)displayErrorWithTitle:text:`.
    pub fn display_error_with_title(&mut self, title: Option<&str>, text: Option<&str>) {
        let title_str = to_ns_str(title);
        let text_str = to_ns_str(text);
        let panel = self.error_panel();
        panel.show_window();
        panel.add_error(title_str, text_str);
    }

    /// Prepares the authentication dialog outlets before running the modal loop.
    pub fn prepare_login_dialog(
        &mut self,
        dialog_id: VlcDialogId,
        title: Option<&str>,
        text: Option<&str>,
        username: Option<&str>,
        ask_to_store: bool,
    ) -> VlcResult<()> {
        validate_dialog_id(dialog_id)?;
        let title_str = to_ns_str(title);
        self.auth_dialog.title_label = title_str.clone();
        self.auth_dialog.window_title = title_str;
        self.auth_dialog.description_label = to_ns_str(text);
        self.auth_dialog.login_text_field = to_ns_str(username);
        self.auth_dialog.password_text_field.clear();
        self.auth_dialog.store_password_hidden = !ask_to_store;
        self.auth_dialog.store_password_checked = false;
        self.auth_dialog.centered = true;
        self.auth_dialog.window_open = true;
        self.modal_running = true;
        self.active_modal_code = None;
        Ok(())
    }

    /// Completes the authentication dialog after the modal exits with `return_value`.
    pub fn finish_login_dialog(
        &mut self,
        dialog_id: VlcDialogId,
        return_value: i64,
    ) -> VlcResult<DialogResponse> {
        validate_dialog_id(dialog_id)?;
        self.auth_dialog.window_open = false;
        self.modal_running = false;
        self.active_modal_code = Some(return_value);

        let response = if return_value == MODAL_RETURN_CANCEL {
            DialogResponse::Dismissed(dialog_id)
        } else {
            DialogResponse::Login {
                id: dialog_id,
                username: self.auth_dialog.login_text_field.clone(),
                password: self.auth_dialog.password_text_field.clone(),
                store: self.auth_dialog.store_password_checked,
            }
        };
        self.responses.push(response.clone());
        Ok(response)
    }

    /// Mirrors `displayLoginCallback` + `- (void)displayLoginDialog:...` end-to-end.
    ///
    /// The `run_modal` closure receives mutable access to [`AuthenticationDialogState`] so callers
    /// can enter credentials, toggle the store checkbox, and return the modal exit code
    /// (`MODAL_RETURN_OK` or `MODAL_RETURN_CANCEL`).
    pub fn display_login_dialog<F>(
        &mut self,
        dialog_id: VlcDialogId,
        title: Option<&str>,
        text: Option<&str>,
        username: Option<&str>,
        ask_to_store: bool,
        run_modal: F,
    ) -> VlcResult<DialogResponse>
    where
        F: FnOnce(&mut AuthenticationDialogState) -> i64,
    {
        self.prepare_login_dialog(dialog_id, title, text, username, ask_to_store)?;
        let return_value = run_modal(&mut self.auth_dialog);
        self.finish_login_dialog(dialog_id, return_value)
    }

    /// Mirrors `- (IBAction)authenticationDialogAction:(id)sender`.
    ///
    /// Stops the modal with `1` when `sender_title` equals `"OK"`, otherwise `0`.
    pub fn authentication_dialog_action(&mut self, sender_title: &str) -> i64 {
        let code = if sender_title == self.auth_dialog.ok_button_title {
            MODAL_RETURN_OK
        } else {
            MODAL_RETURN_CANCEL
        };
        self.stop_modal_with_code(code);
        code
    }

    /// Builds the `NSAlert` configuration for `displayQuestion`.
    pub fn build_question_alert(
        &self,
        dialog_id: VlcDialogId,
        title: Option<&str>,
        text: Option<&str>,
        question_type: VlcDialogQuestionType,
        cancel_text: Option<&str>,
        action1_text: Option<&str>,
        action2_text: Option<&str>,
    ) -> VlcResult<QuestionAlertConfig> {
        validate_dialog_id(dialog_id)?;
        Ok(QuestionAlertConfig {
            dialog_id,
            message_text: to_ns_str(title),
            informative_text: to_ns_str(text),
            action1_button: to_ns_str(action1_text),
            action2_button: to_ns_str(action2_text),
            cancel_button: to_ns_str(cancel_text),
            cancel_key_equivalent: ESCAPE_KEY_EQUIVALENT.to_owned(),
            alert_style: AlertStyle::from(question_type),
        })
    }

    /// Maps the `NSAlert` return value into a VLC dialog action or dismissal.
    pub fn resolve_question_alert(
        &mut self,
        dialog_id: VlcDialogId,
        selection: QuestionButtonReturn,
    ) -> VlcResult<DialogResponse> {
        validate_dialog_id(dialog_id)?;
        let response = match selection {
            QuestionButtonReturn::FirstButton => DialogResponse::Action {
                id: dialog_id,
                action: DIALOG_ACTION_PRIMARY,
            },
            QuestionButtonReturn::SecondButton => DialogResponse::Action {
                id: dialog_id,
                action: DIALOG_ACTION_SECONDARY,
            },
            QuestionButtonReturn::ThirdButton | QuestionButtonReturn::Other => {
                DialogResponse::Dismissed(dialog_id)
            }
        };
        self.responses.push(response.clone());
        Ok(response)
    }

    /// Mirrors `displayQuestionCallback` + `- (void)displayQuestion:...` end-to-end.
    #[allow(clippy::too_many_arguments)]
    pub fn display_question<F>(
        &mut self,
        dialog_id: VlcDialogId,
        title: Option<&str>,
        text: Option<&str>,
        question_type: VlcDialogQuestionType,
        cancel_text: Option<&str>,
        action1_text: Option<&str>,
        action2_text: Option<&str>,
        run_alert: F,
    ) -> VlcResult<DialogResponse>
    where
        F: FnOnce(&QuestionAlertConfig) -> QuestionButtonReturn,
    {
        let alert = self.build_question_alert(
            dialog_id,
            title,
            text,
            question_type,
            cancel_text,
            action1_text,
            action2_text,
        )?;
        let selection = run_alert(&alert);
        self.resolve_question_alert(dialog_id, selection)
    }

    /// Prepares and opens the progress dialog before running the modal loop.
    pub fn prepare_progress_dialog(
        &mut self,
        dialog_id: VlcDialogId,
        title: Option<&str>,
        text: Option<&str>,
        indeterminate: bool,
        position: f32,
        cancel_title: Option<&str>,
    ) -> VlcResult<()> {
        validate_dialog_id(dialog_id)?;
        let title_str = to_ns_str(title);
        self.progress_dialog.title_label = title_str.clone();
        self.progress_dialog.window_title = title_str;
        self.progress_dialog.description_label = to_ns_str(text);
        self.progress_dialog.indeterminate = indeterminate;
        self.progress_dialog.position = f64::from(position);

        let cancel_str = to_ns_str(cancel_title);
        if !cancel_str.is_empty() {
            self.progress_dialog.cancel_button_title = cancel_str;
            self.progress_dialog.cancel_button_enabled = true;
        } else {
            self.progress_dialog.cancel_button_title = DEFAULT_BUTTON_CANCEL.to_owned();
            self.progress_dialog.cancel_button_enabled = false;
        }

        self.progress_dialog.animating = true;
        self.progress_dialog.centered = true;
        self.progress_dialog.window_open = true;
        self.active_progress_dialog_id = Some(dialog_id);
        self.modal_running = true;
        self.active_modal_code = None;
        Ok(())
    }

    /// Closes the progress dialog, stops animation, and dismisses the dialog ID.
    pub fn finish_progress_dialog(&mut self, dialog_id: VlcDialogId) -> VlcResult<DialogResponse> {
        validate_dialog_id(dialog_id)?;
        self.progress_dialog.window_open = false;
        self.progress_dialog.animating = false;
        self.modal_running = false;
        if self.active_progress_dialog_id == Some(dialog_id) {
            self.active_progress_dialog_id = None;
        }
        let response = DialogResponse::Dismissed(dialog_id);
        self.responses.push(response.clone());
        Ok(response)
    }

    /// Mirrors `displayProgressCallback` + `- (void)displayProgressDialog:...` end-to-end.
    #[allow(clippy::too_many_arguments)]
    pub fn display_progress_dialog<F>(
        &mut self,
        dialog_id: VlcDialogId,
        title: Option<&str>,
        text: Option<&str>,
        indeterminate: bool,
        position: f32,
        cancel_title: Option<&str>,
        run_modal: F,
    ) -> VlcResult<DialogResponse>
    where
        F: FnOnce(&mut Self) -> i64,
    {
        self.prepare_progress_dialog(
            dialog_id,
            title,
            text,
            indeterminate,
            position,
            cancel_title,
        )?;
        let code = run_modal(self);
        if self.active_modal_code.is_none() {
            self.active_modal_code = Some(code);
        }
        self.finish_progress_dialog(dialog_id)
    }

    /// Mirrors `updateProgressCallback` + `- (void)updateDisplayedProgressDialog:position:text:`.
    ///
    /// Updates `position` and `description_label` only when the progress indicator is determinate.
    pub fn update_displayed_progress_dialog(
        &mut self,
        dialog_id: VlcDialogId,
        position: f32,
        text: Option<&str>,
    ) -> VlcResult<bool> {
        validate_dialog_id(dialog_id)?;
        if !self.progress_dialog.indeterminate {
            self.progress_dialog.position = f64::from(position);
            self.progress_dialog.description_label = to_ns_str(text);
            return Ok(true);
        }
        Ok(false)
    }

    /// Mirrors `cancelCallback`: stops any running modal with code `0`.
    pub fn cancel_callback(&mut self, _dialog_id: VlcDialogId) {
        self.stop_modal_with_code(MODAL_RETURN_CANCEL);
    }

    /// Mirrors `- (IBAction)progressDialogAction:(id)sender`: stops modal with code `-1`.
    pub fn progress_dialog_action(&mut self) -> i64 {
        self.stop_modal_with_code(MODAL_RETURN_PROGRESS_CANCEL);
        MODAL_RETURN_PROGRESS_CANCEL
    }

    /// Flushes all recorded responses through a [`VlcDialogSink`].
    pub fn dispatch_responses(&mut self, sink: &mut dyn VlcDialogSink) -> VlcResult<usize> {
        let pending = std::mem::take(&mut self.responses);
        let count = pending.len();
        for resp in pending {
            match resp {
                DialogResponse::Dismissed(id) => sink.dismiss(id)?,
                DialogResponse::Login {
                    id,
                    username,
                    password,
                    store,
                } => sink.post_login(id, &username, &password, store)?,
                DialogResponse::Action { id, action } => sink.post_action(id, action)?,
            }
        }
        Ok(count)
    }

    fn stop_modal_with_code(&mut self, code: i64) {
        self.active_modal_code = Some(code);
        self.modal_running = false;
    }
}

/// Converts an optional C string (`const char *`) to an owned Rust `String` (`toNSStr`).
fn to_ns_str(s: Option<&str>) -> String {
    s.unwrap_or_default().to_owned()
}

fn validate_dialog_id(id: VlcDialogId) -> VlcResult<()> {
    if !id.is_valid() {
        return Err(VlcError::InvalidArg("dialog_id must be non-zero".to_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingSink {
        events: Vec<DialogResponse>,
    }

    impl VlcDialogSink for RecordingSink {
        fn dismiss(&mut self, id: VlcDialogId) -> VlcResult<()> {
            self.events.push(DialogResponse::Dismissed(id));
            Ok(())
        }

        fn post_login(
            &mut self,
            id: VlcDialogId,
            username: &str,
            password: &str,
            store: bool,
        ) -> VlcResult<()> {
            self.events.push(DialogResponse::Login {
                id,
                username: username.to_owned(),
                password: password.to_owned(),
                store,
            });
            Ok(())
        }

        fn post_action(&mut self, id: VlcDialogId, action: i32) -> VlcResult<()> {
            self.events.push(DialogResponse::Action { id, action });
            Ok(())
        }
    }

    #[test]
    fn init_awake_and_deinit_lifecycle() {
        let mut provider = VlcCoreDialogProvider::new();
        assert_eq!(provider.nib_name, CORE_DIALOGS_NIB_NAME);
        assert_eq!(provider.callbacks, RegisteredCallbacks::all_enabled());
        assert_eq!(provider.auth_dialog.login_label, "Username");
        assert_eq!(provider.auth_dialog.password_label, "Password");
        assert_eq!(provider.auth_dialog.cancel_button_title, "Cancel");
        assert_eq!(provider.auth_dialog.ok_button_title, "OK");
        assert_eq!(provider.auth_dialog.store_password_checkbox_title, "Remember");
        assert_eq!(provider.progress_dialog.cancel_button_title, "Cancel");
        assert!(provider.progress_dialog.uses_threaded_animation);

        provider.deinit();
        assert_eq!(provider.callbacks, RegisteredCallbacks::none());
    }

    #[test]
    fn error_panel_is_lazily_allocated_and_collects_errors() {
        let mut provider = VlcCoreDialogProvider::new();
        assert!(provider.error_panel.is_none());

        provider.display_error_with_title(Some("Codec error"), Some("Unsupported stream"));
        let panel = provider.error_panel();
        assert!(panel.window_visible);
        assert_eq!(
            panel.errors,
            vec![ErrorEntry {
                title: "Codec error".to_owned(),
                message: "Unsupported stream".to_owned(),
            }]
        );
    }

    #[test]
    fn login_dialog_ok_and_cancel_flows() {
        let mut provider = VlcCoreDialogProvider::new();
        let id_ok = VlcDialogId(10);

        let resp_ok = provider
            .display_login_dialog(
                id_ok,
                Some("Auth"),
                Some("Enter credentials"),
                Some("alice"),
                true,
                |state| {
                    assert!(!state.store_password_hidden);
                    assert!(!state.store_password_checked);
                    assert_eq!(state.login_text_field, "alice");
                    state.password_text_field = "secret".to_owned();
                    state.store_password_checked = true;
                    MODAL_RETURN_OK
                },
            )
            .expect("valid login dialog");

        assert_eq!(
            resp_ok,
            DialogResponse::Login {
                id: id_ok,
                username: "alice".to_owned(),
                password: "secret".to_owned(),
                store: true,
            }
        );

        let id_cancel = VlcDialogId(11);
        let cancel_code = provider.authentication_dialog_action("Cancel");
        assert_eq!(cancel_code, MODAL_RETURN_CANCEL);

        let resp_cancel = provider
            .display_login_dialog(
                id_cancel,
                Some("Auth"),
                Some("Enter credentials"),
                None,
                false,
                |state| {
                    assert!(state.store_password_hidden);
                    MODAL_RETURN_CANCEL
                },
            )
            .expect("valid cancel flow");
        assert_eq!(resp_cancel, DialogResponse::Dismissed(id_cancel));

        let mut sink = RecordingSink::default();
        let count = provider.dispatch_responses(&mut sink).expect("dispatch");
        assert_eq!(count, 2);
        assert_eq!(sink.events.len(), 2);
    }

    #[test]
    fn question_alert_maps_styles_and_button_actions() {
        let mut provider = VlcCoreDialogProvider::new();

        let r1 = provider
            .display_question(
                VlcDialogId(21),
                Some("Confirm"),
                Some("Continue?"),
                VlcDialogQuestionType::Warning,
                Some("Cancel"),
                Some("Yes"),
                Some("No"),
                |cfg| {
                    assert_eq!(cfg.alert_style, AlertStyle::Warning);
                    assert_eq!(cfg.cancel_key_equivalent, "\u{001b}");
                    QuestionButtonReturn::FirstButton
                },
            )
            .expect("action 1");
        assert_eq!(
            r1,
            DialogResponse::Action {
                id: VlcDialogId(21),
                action: 1
            }
        );

        let r2 = provider
            .display_question(
                VlcDialogId(22),
                Some("Fatal"),
                Some("Abort?"),
                VlcDialogQuestionType::Critical,
                Some("Cancel"),
                Some("Retry"),
                Some("Ignore"),
                |cfg| {
                    assert_eq!(cfg.alert_style, AlertStyle::Critical);
                    QuestionButtonReturn::SecondButton
                },
            )
            .expect("action 2");
        assert_eq!(
            r2,
            DialogResponse::Action {
                id: VlcDialogId(22),
                action: 2
            }
        );

        let r3 = provider
            .display_question(
                VlcDialogId(23),
                Some("Info"),
                Some("Notice"),
                VlcDialogQuestionType::Normal,
                Some("Close"),
                Some("Ok"),
                None,
                |cfg| {
                    assert_eq!(cfg.alert_style, AlertStyle::Informational);
                    QuestionButtonReturn::ThirdButton
                },
            )
            .expect("dismiss");
        assert_eq!(r3, DialogResponse::Dismissed(VlcDialogId(23)));
    }

    #[test]
    fn progress_dialog_updates_only_when_determinate_and_dismisses_on_close() {
        let mut provider = VlcCoreDialogProvider::new();
        let pid = VlcDialogId(30);

        let resp = provider
            .display_progress_dialog(
                pid,
                Some("Indexing"),
                Some("Starting..."),
                false,
                0.1,
                Some("Stop"),
                |p| {
                    assert!(p.progress_dialog.cancel_button_enabled);
                    assert_eq!(p.progress_dialog.cancel_button_title, "Stop");
                    let updated = p
                        .update_displayed_progress_dialog(pid, 0.75, Some("75%"))
                        .expect("update");
                    assert!(updated);
                    assert!((p.progress_dialog.position - 0.75).abs() < 1e-6);
                    assert_eq!(p.progress_dialog.description_label, "75%");
                    p.progress_dialog_action()
                },
            )
            .expect("determinate progress");
        assert_eq!(resp, DialogResponse::Dismissed(pid));
        assert_eq!(provider.active_modal_code, Some(MODAL_RETURN_PROGRESS_CANCEL));
        assert!(!provider.progress_dialog.animating);

        let pid_indet = VlcDialogId(31);
        let resp_indet = provider
            .display_progress_dialog(
                pid_indet,
                Some("Buffering"),
                Some("Please wait"),
                true,
                0.0,
                None,
                |p| {
                    assert!(!p.progress_dialog.cancel_button_enabled);
                    assert_eq!(p.progress_dialog.cancel_button_title, "Cancel");
                    let updated = p
                        .update_displayed_progress_dialog(pid_indet, 0.5, Some("Ignored"))
                        .expect("update ignored");
                    assert!(!updated);
                    assert_eq!(p.progress_dialog.description_label, "Please wait");
                    p.cancel_callback(pid_indet);
                    MODAL_RETURN_CANCEL
                },
            )
            .expect("indeterminate progress");
        assert_eq!(resp_indet, DialogResponse::Dismissed(pid_indet));
        assert!(provider.display_login_dialog(VlcDialogId(0), None, None, None, false, |_| 0).is_err());
    }
}
