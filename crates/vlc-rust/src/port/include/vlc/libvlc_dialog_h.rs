//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_dialog.h` — LibVLC dialog external API.
//!
//! Upstream source: `videolan/vlc/include/vlc/libvlc_dialog.h`
//! Copyright © 2016 VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Current version of [`LibvlcDialogCbs`] (`libvlc_dialog_cbs.version`).
pub const LIBVLC_DIALOG_CBS_VERSION: u32 = 1;

/// Action index for the first button in [`libvlc_dialog_post_action`].
pub const LIBVLC_DIALOG_ACTION_1: i32 = 1;

/// Action index for the second button in [`libvlc_dialog_post_action`].
pub const LIBVLC_DIALOG_ACTION_2: i32 = 2;

/// Question dialog severity/type (`libvlc_dialog_question_type`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcDialogQuestionType {
    /// Normal question dialog (`LIBVLC_DIALOG_QUESTION_NORMAL`).
    #[default]
    Normal = 0,
    /// Warning question dialog (`LIBVLC_DIALOG_QUESTION_WARNING`).
    Warning = 1,
    /// Critical question dialog (`LIBVLC_DIALOG_QUESTION_CRITICAL`).
    Critical = 2,
}

/// Upstream C constant alias for [`LibvlcDialogQuestionType::Normal`].
pub const LIBVLC_DIALOG_QUESTION_NORMAL: LibvlcDialogQuestionType =
    LibvlcDialogQuestionType::Normal;

/// Upstream C constant alias for [`LibvlcDialogQuestionType::Warning`].
pub const LIBVLC_DIALOG_QUESTION_WARNING: LibvlcDialogQuestionType =
    LibvlcDialogQuestionType::Warning;

/// Upstream C constant alias for [`LibvlcDialogQuestionType::Critical`].
pub const LIBVLC_DIALOG_QUESTION_CRITICAL: LibvlcDialogQuestionType =
    LibvlcDialogQuestionType::Critical;

impl From<LibvlcDialogQuestionType> for i32 {
    fn from(value: LibvlcDialogQuestionType) -> Self {
        value as i32
    }
}

impl TryFrom<i32> for LibvlcDialogQuestionType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Normal),
            1 => Ok(Self::Warning),
            2 => Ok(Self::Critical),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid libvlc_dialog_question_type value: {value}"
            ))),
        }
    }
}

/// Kind and immutable/current parameters of an active dialog.
#[derive(Debug, Clone, PartialEq)]
pub enum LibvlcDialogKind {
    Login {
        title: String,
        text: String,
        default_username: Option<String>,
        ask_store: bool,
    },
    Question {
        title: String,
        text: String,
        question_type: LibvlcDialogQuestionType,
        cancel: String,
        action1: Option<String>,
        action2: Option<String>,
    },
    Progress {
        title: String,
        text: String,
        indeterminate: bool,
        position: f32,
        cancel: Option<String>,
    },
}

/// Recorded response or dismissal for a completed dialog.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum LibvlcDialogAnswer {
    Login {
        username: String,
        password: String,
        store: bool,
    },
    Action(i32),
    Dismissed,
}

/// Dialog identifier and state handle (`libvlc_dialog_id`).
///
/// Once answered via [`Self::post_login`], [`Self::post_action`], or [`Self::dismiss`]
/// (or their C-named free-function counterparts), the handle becomes inactive/invalid.
pub struct LibvlcDialogId {
    id: u64,
    kind: LibvlcDialogKind,
    active: bool,
    cancel_requested: bool,
    answer: Option<LibvlcDialogAnswer>,
    context: Option<Box<dyn Any + Send + Sync>>,
}

impl fmt::Debug for LibvlcDialogId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcDialogId")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("active", &self.active)
            .field("cancel_requested", &self.cancel_requested)
            .field("answer", &self.answer)
            .field("has_context", &self.context.is_some())
            .finish()
    }
}

impl LibvlcDialogId {
    /// Creates a new active login dialog handle.
    pub fn new_login(
        id: u64,
        title: impl Into<String>,
        text: impl Into<String>,
        default_username: Option<impl Into<String>>,
        ask_store: bool,
    ) -> Self {
        Self {
            id,
            kind: LibvlcDialogKind::Login {
                title: title.into(),
                text: text.into(),
                default_username: default_username.map(Into::into),
                ask_store,
            },
            active: true,
            cancel_requested: false,
            answer: None,
            context: None,
        }
    }

    /// Creates a new active question dialog handle.
    pub fn new_question(
        id: u64,
        title: impl Into<String>,
        text: impl Into<String>,
        question_type: LibvlcDialogQuestionType,
        cancel: impl Into<String>,
        action1: Option<impl Into<String>>,
        action2: Option<impl Into<String>>,
    ) -> Self {
        Self {
            id,
            kind: LibvlcDialogKind::Question {
                title: title.into(),
                text: text.into(),
                question_type,
                cancel: cancel.into(),
                action1: action1.map(Into::into),
                action2: action2.map(Into::into),
            },
            active: true,
            cancel_requested: false,
            answer: None,
            context: None,
        }
    }

    /// Creates a new active progress dialog handle, validating finite position.
    pub fn new_progress(
        id: u64,
        title: impl Into<String>,
        text: impl Into<String>,
        indeterminate: bool,
        position: f32,
        cancel: Option<impl Into<String>>,
    ) -> VlcResult<Self> {
        if !position.is_finite() {
            return Err(VlcError::InvalidArg(
                "progress position must be finite".into(),
            ));
        }
        Ok(Self {
            id,
            kind: LibvlcDialogKind::Progress {
                title: title.into(),
                text: text.into(),
                indeterminate,
                position: position.clamp(0.0, 1.0),
                cancel: cancel.map(Into::into),
            },
            active: true,
            cancel_requested: false,
            answer: None,
            context: None,
        })
    }

    /// Numeric identifier of this dialog handle.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Kind and current metadata of this dialog.
    pub fn kind(&self) -> &LibvlcDialogKind {
        &self.kind
    }

    /// Returns `true` if the dialog has not yet been answered or dismissed.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Returns `true` if cancellation has been requested for this dialog.
    pub fn is_cancel_requested(&self) -> bool {
        self.cancel_requested
    }

    /// Returns the recorded answer or dismissal once the dialog is closed.
    pub fn answer(&self) -> Option<&LibvlcDialogAnswer> {
        self.answer.as_ref()
    }

    /// Associates an opaque context value with this dialog (`libvlc_dialog_set_context`).
    pub fn set_context(&mut self, context: Option<Box<dyn Any + Send + Sync>>) {
        self.context = context;
    }

    /// Convenience helper to associate a concrete typed context with this dialog.
    pub fn set_typed_context<T: Any + Send + Sync>(&mut self, value: T) {
        self.context = Some(Box::new(value));
    }

    /// Returns the opaque context associated with this dialog (`libvlc_dialog_get_context`).
    pub fn get_context(&self) -> Option<&(dyn Any + Send + Sync)> {
        self.context.as_deref()
    }

    /// Convenience helper to downcast the associated context to `T`.
    pub fn get_typed_context<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.context
            .as_deref()
            .and_then(|ctx| ctx.downcast_ref::<T>())
    }

    /// Convenience helper to mutably downcast the associated context to `T`.
    pub fn get_typed_context_mut<T: Any + Send + Sync>(&mut self) -> Option<&mut T> {
        self.context
            .as_deref_mut()
            .and_then(|ctx| ctx.downcast_mut::<T>())
    }

    /// Posts a login answer (`libvlc_dialog_post_login`).
    ///
    /// `username` must be non-empty; `password` may be empty.
    /// On success, the dialog is marked inactive and cannot be used again.
    pub fn post_login(&mut self, username: &str, password: &str, store: bool) -> VlcResult<()> {
        if !self.active {
            return Err(VlcError::InvalidArg("dialog is no longer valid".into()));
        }
        if !matches!(self.kind, LibvlcDialogKind::Login { .. }) {
            return Err(VlcError::InvalidArg("dialog is not a login dialog".into()));
        }
        if username.is_empty() {
            return Err(VlcError::InvalidArg(
                "login username must be non-empty".into(),
            ));
        }

        self.active = false;
        self.answer = Some(LibvlcDialogAnswer::Login {
            username: username.to_string(),
            password: password.to_string(),
            store,
        });
        Ok(())
    }

    /// Posts a question answer (`libvlc_dialog_post_action`).
    ///
    /// `action` must be `1` (for `action1`) or `2` (for `action2`), and the
    /// corresponding button label must have been provided.
    /// On success, the dialog is marked inactive and cannot be used again.
    pub fn post_action(&mut self, action: i32) -> VlcResult<()> {
        if !self.active {
            return Err(VlcError::InvalidArg("dialog is no longer valid".into()));
        }
        let (has_action1, has_action2) = match &self.kind {
            LibvlcDialogKind::Question {
                action1, action2, ..
            } => (action1.is_some(), action2.is_some()),
            _ => {
                return Err(VlcError::InvalidArg(
                    "dialog is not a question dialog".into(),
                ));
            }
        };

        match action {
            LIBVLC_DIALOG_ACTION_1 if has_action1 => {}
            LIBVLC_DIALOG_ACTION_2 if has_action2 => {}
            LIBVLC_DIALOG_ACTION_1 | LIBVLC_DIALOG_ACTION_2 => {
                return Err(VlcError::InvalidArg(format!(
                    "dialog action {action} is not defined for this question"
                )));
            }
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "invalid question dialog action {action}: expected 1 or 2"
                )));
            }
        }

        self.active = false;
        self.answer = Some(LibvlcDialogAnswer::Action(action));
        Ok(())
    }

    /// Dismisses the dialog (`libvlc_dialog_dismiss`).
    ///
    /// On success, the dialog is marked inactive and cannot be used again.
    pub fn dismiss(&mut self) -> VlcResult<()> {
        if !self.active {
            return Err(VlcError::InvalidArg("dialog is no longer valid".into()));
        }

        self.active = false;
        self.answer = Some(LibvlcDialogAnswer::Dismissed);
        Ok(())
    }

    /// Updates progress position `[0.0, 1.0]` and text on an active progress dialog.
    pub fn update_progress(&mut self, position: f32, text: &str) -> VlcResult<()> {
        if !self.active {
            return Err(VlcError::InvalidArg("dialog is no longer valid".into()));
        }
        if !position.is_finite() {
            return Err(VlcError::InvalidArg(
                "progress position must be finite".into(),
            ));
        }

        match &mut self.kind {
            LibvlcDialogKind::Progress {
                position: pos,
                text: current_text,
                ..
            } => {
                *pos = position.clamp(0.0, 1.0);
                *current_text = text.to_string();
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(
                "dialog is not a progress dialog".into(),
            )),
        }
    }

    /// Marks this active dialog as having a pending cancellation request.
    pub fn request_cancel(&mut self) -> VlcResult<()> {
        if !self.active {
            return Err(VlcError::InvalidArg("dialog is no longer valid".into()));
        }
        self.cancel_requested = true;
        Ok(())
    }
}

/// Callback invoked when a login dialog needs to be displayed (`pf_display_login`).
pub type LibvlcDialogDisplayLoginFn =
    Arc<dyn Fn(&mut LibvlcDialogId, &str, &str, Option<&str>, bool) + Send + Sync>;

/// Callback invoked when a question dialog needs to be displayed (`pf_display_question`).
pub type LibvlcDialogDisplayQuestionFn = Arc<
    dyn Fn(
            &mut LibvlcDialogId,
            &str,
            &str,
            LibvlcDialogQuestionType,
            &str,
            Option<&str>,
            Option<&str>,
        ) + Send
        + Sync,
>;

/// Callback invoked when a progress dialog needs to be displayed (`pf_display_progress`).
pub type LibvlcDialogDisplayProgressFn =
    Arc<dyn Fn(&mut LibvlcDialogId, &str, &str, bool, f32, Option<&str>) + Send + Sync>;

/// Callback invoked when a displayed dialog needs to be cancelled (`pf_cancel`).
pub type LibvlcDialogCancelFn = Arc<dyn Fn(&mut LibvlcDialogId) + Send + Sync>;

/// Callback invoked when a progress dialog needs to be updated (`pf_update_progress`).
pub type LibvlcDialogUpdateProgressFn = Arc<dyn Fn(&mut LibvlcDialogId, f32, &str) + Send + Sync>;

/// Callback invoked when an error message needs to be displayed (`libvlc_dialog_error_cbs`).
///
/// Starting with VLC 4.0.0, error callbacks are registered separately via
/// [`libvlc_dialog_set_error_callback`].
pub type LibvlcDialogErrorCbs = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// Dialog callbacks to be implemented (`libvlc_dialog_cbs`).
///
/// Note from upstream VLC 4.0.0: the error callback (`pf_display_error`) is no
/// longer part of this struct and must be registered separately using
/// [`libvlc_dialog_set_error_callback`].
#[derive(Clone)]
pub struct LibvlcDialogCbs {
    /// Version of struct `libvlc_dialog_cbs`.
    pub version: u32,
    /// Called when a login dialog needs to be displayed. Requires `pf_cancel` to be `Some`.
    pub pf_display_login: Option<LibvlcDialogDisplayLoginFn>,
    /// Called when a question dialog needs to be displayed. Requires `pf_cancel` to be `Some`.
    pub pf_display_question: Option<LibvlcDialogDisplayQuestionFn>,
    /// Called when a progress dialog needs to be displayed.
    /// Requires both `pf_cancel` and `pf_update_progress` to be `Some`.
    pub pf_display_progress: Option<LibvlcDialogDisplayProgressFn>,
    /// Called when a displayed dialog needs to be cancelled.
    /// The implementation must call `libvlc_dialog_dismiss` to release the dialog.
    pub pf_cancel: Option<LibvlcDialogCancelFn>,
    /// Called when a progress dialog needs to be updated.
    pub pf_update_progress: Option<LibvlcDialogUpdateProgressFn>,
}

impl Default for LibvlcDialogCbs {
    fn default() -> Self {
        Self {
            version: LIBVLC_DIALOG_CBS_VERSION,
            pf_display_login: None,
            pf_display_question: None,
            pf_display_progress: None,
            pf_cancel: None,
            pf_update_progress: None,
        }
    }
}

impl fmt::Debug for LibvlcDialogCbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcDialogCbs")
            .field("version", &self.version)
            .field("pf_display_login", &self.pf_display_login.is_some())
            .field("pf_display_question", &self.pf_display_question.is_some())
            .field("pf_display_progress", &self.pf_display_progress.is_some())
            .field("pf_cancel", &self.pf_cancel.is_some())
            .field("pf_update_progress", &self.pf_update_progress.is_some())
            .finish()
    }
}

impl LibvlcDialogCbs {
    /// Creates an empty callback table with [`LIBVLC_DIALOG_CBS_VERSION`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if login dialogs can be dispatched (`pf_display_login` and `pf_cancel` set).
    pub fn can_display_login(&self) -> bool {
        self.pf_display_login.is_some() && self.pf_cancel.is_some()
    }

    /// Returns `true` if question dialogs can be dispatched (`pf_display_question` and `pf_cancel` set).
    pub fn can_display_question(&self) -> bool {
        self.pf_display_question.is_some() && self.pf_cancel.is_some()
    }

    /// Returns `true` if progress dialogs can be dispatched
    /// (`pf_display_progress`, `pf_cancel`, and `pf_update_progress` all set).
    pub fn can_display_progress(&self) -> bool {
        self.pf_display_progress.is_some()
            && self.pf_cancel.is_some()
            && self.pf_update_progress.is_some()
    }
}

/// Dialog registration host attached to a LibVLC instance.
#[derive(Default)]
pub struct LibvlcDialogInstance {
    cbs: Option<LibvlcDialogCbs>,
    error_cb: Option<LibvlcDialogErrorCbs>,
    next_id: u64,
}

impl fmt::Debug for LibvlcDialogInstance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcDialogInstance")
            .field("cbs", &self.cbs)
            .field("has_error_cb", &self.error_cb.is_some())
            .field("next_id", &self.next_id)
            .finish()
    }
}

impl LibvlcDialogInstance {
    /// Creates a new dialog instance with no callbacks registered.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or clears interactive dialog callbacks.
    pub fn set_callbacks(&mut self, cbs: Option<LibvlcDialogCbs>) {
        self.cbs = cbs;
    }

    /// Returns the currently registered dialog callbacks, if any.
    pub fn callbacks(&self) -> Option<&LibvlcDialogCbs> {
        self.cbs.as_ref()
    }

    /// Registers or clears the error dialog callback.
    pub fn set_error_callback(&mut self, cb: Option<LibvlcDialogErrorCbs>) {
        self.error_cb = cb;
    }

    /// Returns the currently registered error callback, if any.
    pub fn error_callback(&self) -> Option<&LibvlcDialogErrorCbs> {
        self.error_cb.as_ref()
    }

    fn alloc_id(&mut self) -> u64 {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.next_id
    }

    /// Dispatches an error message to the registered error callback.
    /// Returns `true` if a callback was registered and invoked.
    pub fn display_error(&self, title: &str, text: &str) -> bool {
        if let Some(cb) = &self.error_cb {
            cb(title, text);
            true
        } else {
            false
        }
    }

    /// Dispatches a login dialog if `pf_display_login` and `pf_cancel` are registered.
    pub fn display_login(
        &mut self,
        title: &str,
        text: &str,
        default_username: Option<&str>,
        ask_store: bool,
    ) -> VlcResult<LibvlcDialogId> {
        let cb = self
            .cbs
            .as_ref()
            .filter(|c| c.can_display_login())
            .and_then(|c| c.pf_display_login.clone())
            .ok_or_else(|| {
                VlcError::Unsupported(
                    "login dialog requires both pf_display_login and pf_cancel".into(),
                )
            })?;

        let id = self.alloc_id();
        let mut dialog = LibvlcDialogId::new_login(id, title, text, default_username, ask_store);
        cb(&mut dialog, title, text, default_username, ask_store);
        Ok(dialog)
    }

    /// Dispatches a question dialog if `pf_display_question` and `pf_cancel` are registered.
    pub fn display_question(
        &mut self,
        title: &str,
        text: &str,
        question_type: LibvlcDialogQuestionType,
        cancel: &str,
        action1: Option<&str>,
        action2: Option<&str>,
    ) -> VlcResult<LibvlcDialogId> {
        let cb = self
            .cbs
            .as_ref()
            .filter(|c| c.can_display_question())
            .and_then(|c| c.pf_display_question.clone())
            .ok_or_else(|| {
                VlcError::Unsupported(
                    "question dialog requires both pf_display_question and pf_cancel".into(),
                )
            })?;

        let id = self.alloc_id();
        let mut dialog = LibvlcDialogId::new_question(
            id,
            title,
            text,
            question_type,
            cancel,
            action1,
            action2,
        );
        cb(
            &mut dialog,
            title,
            text,
            question_type,
            cancel,
            action1,
            action2,
        );
        Ok(dialog)
    }

    /// Dispatches a progress dialog if `pf_display_progress`, `pf_cancel`, and
    /// `pf_update_progress` are all registered.
    pub fn display_progress(
        &mut self,
        title: &str,
        text: &str,
        indeterminate: bool,
        position: f32,
        cancel: Option<&str>,
    ) -> VlcResult<LibvlcDialogId> {
        let cb = self
            .cbs
            .as_ref()
            .filter(|c| c.can_display_progress())
            .and_then(|c| c.pf_display_progress.clone())
            .ok_or_else(|| {
                VlcError::Unsupported(
                    "progress dialog requires pf_display_progress, pf_cancel, and pf_update_progress"
                        .into(),
                )
            })?;

        let id = self.alloc_id();
        let mut dialog =
            LibvlcDialogId::new_progress(id, title, text, indeterminate, position, cancel)?;
        let clamped_pos = match &dialog.kind {
            LibvlcDialogKind::Progress { position, .. } => *position,
            _ => position.clamp(0.0, 1.0),
        };
        cb(
            &mut dialog,
            title,
            text,
            indeterminate,
            clamped_pos,
            cancel,
        );
        Ok(dialog)
    }

    /// Updates an active progress dialog and invokes `pf_update_progress` if registered.
    pub fn update_progress(
        &self,
        dialog: &mut LibvlcDialogId,
        position: f32,
        text: &str,
    ) -> VlcResult<()> {
        dialog.update_progress(position, text)?;
        let clamped_pos = match &dialog.kind {
            LibvlcDialogKind::Progress { position, .. } => *position,
            _ => position.clamp(0.0, 1.0),
        };
        if let Some(cb) = self.cbs.as_ref().and_then(|c| c.pf_update_progress.as_ref()) {
            cb(dialog, clamped_pos, text);
        }
        Ok(())
    }

    /// Requests cancellation of an active dialog and invokes `pf_cancel` if registered.
    pub fn cancel_dialog(&self, dialog: &mut LibvlcDialogId) -> VlcResult<()> {
        dialog.request_cancel()?;
        if let Some(cb) = self.cbs.as_ref().and_then(|c| c.pf_cancel.as_ref()) {
            cb(dialog);
        }
        Ok(())
    }
}

/// Register callbacks in order to handle VLC dialogs (`libvlc_dialog_set_callbacks`).
///
/// Pass `None` for `cbs` to unregister callbacks.
pub fn libvlc_dialog_set_callbacks(
    instance: &mut LibvlcDialogInstance,
    cbs: Option<LibvlcDialogCbs>,
) {
    instance.set_callbacks(cbs);
}

/// Register callback in order to handle VLC error messages (`libvlc_dialog_set_error_callback`).
///
/// Pass `None` for `cb` to unregister the callback.
pub fn libvlc_dialog_set_error_callback(
    instance: &mut LibvlcDialogInstance,
    cb: Option<LibvlcDialogErrorCbs>,
) {
    instance.set_error_callback(cb);
}

/// Associate an opaque context value with the dialog id (`libvlc_dialog_set_context`).
pub fn libvlc_dialog_set_context(
    id: &mut LibvlcDialogId,
    context: Option<Box<dyn Any + Send + Sync>>,
) {
    id.set_context(context);
}

/// Return the opaque context associated with the dialog id (`libvlc_dialog_get_context`).
pub fn libvlc_dialog_get_context(id: &LibvlcDialogId) -> Option<&(dyn Any + Send + Sync)> {
    id.get_context()
}

/// Post a login answer (`libvlc_dialog_post_login`).
///
/// After a successful call, `id` is no longer valid.
/// Returns `0` on success, or `-1` on error.
pub fn libvlc_dialog_post_login(
    id: &mut LibvlcDialogId,
    username: &str,
    password: &str,
    store: bool,
) -> i32 {
    if id.post_login(username, password, store).is_ok() {
        0
    } else {
        -1
    }
}

/// Post a question answer (`libvlc_dialog_post_action`).
///
/// `action` is `1` for action1, `2` for action2.
/// After a successful call, `id` is no longer valid.
/// Returns `0` on success, or `-1` on error.
pub fn libvlc_dialog_post_action(id: &mut LibvlcDialogId, action: i32) -> i32 {
    if id.post_action(action).is_ok() {
        0
    } else {
        -1
    }
}

/// Dismiss a dialog (`libvlc_dialog_dismiss`).
///
/// After a successful call, `id` is no longer valid.
/// Returns `0` on success, or `-1` on error.
pub fn libvlc_dialog_dismiss(id: &mut LibvlcDialogId) -> i32 {
    if id.dismiss().is_ok() { 0 } else { -1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn question_type_conversions_match_c_enum() {
        assert_eq!(i32::from(LIBVLC_DIALOG_QUESTION_NORMAL), 0);
        assert_eq!(i32::from(LIBVLC_DIALOG_QUESTION_WARNING), 1);
        assert_eq!(i32::from(LIBVLC_DIALOG_QUESTION_CRITICAL), 2);
        assert_eq!(
            LibvlcDialogQuestionType::try_from(1).unwrap(),
            LibvlcDialogQuestionType::Warning
        );
        assert!(LibvlcDialogQuestionType::try_from(99).is_err());
    }

    #[test]
    fn callback_preconditions_require_cancel_and_update_progress() {
        let mut instance = LibvlcDialogInstance::new();
        let mut cbs = LibvlcDialogCbs::new();
        cbs.pf_display_login = Some(Arc::new(|_, _, _, _, _| {}));
        cbs.pf_display_question = Some(Arc::new(|_, _, _, _, _, _, _| {}));
        cbs.pf_display_progress = Some(Arc::new(|_, _, _, _, _, _| {}));
        libvlc_dialog_set_callbacks(&mut instance, Some(cbs.clone()));

        assert!(
            instance
                .display_login("Auth", "Enter creds", None, false)
                .is_err()
        );
        assert!(
            instance
                .display_question(
                    "Confirm",
                    "Proceed?",
                    LibvlcDialogQuestionType::Warning,
                    "Cancel",
                    Some("OK"),
                    None,
                )
                .is_err()
        );
        assert!(
            instance
                .display_progress("Loading", "Please wait", false, 0.0, Some("Cancel"))
                .is_err()
        );

        cbs.pf_cancel = Some(Arc::new(|_| {}));
        libvlc_dialog_set_callbacks(&mut instance, Some(cbs.clone()));
        assert!(
            instance
                .display_login("Auth", "Enter creds", Some("alice"), true)
                .is_ok()
        );
        assert!(
            instance
                .display_progress("Loading", "Please wait", false, 0.0, Some("Cancel"))
                .is_err()
        );

        cbs.pf_update_progress = Some(Arc::new(|_, _, _| {}));
        libvlc_dialog_set_callbacks(&mut instance, Some(cbs));
        assert!(
            instance
                .display_progress("Loading", "Please wait", false, 0.25, Some("Cancel"))
                .is_ok()
        );
    }

    #[test]
    fn login_dialog_context_validation_and_invalidation() {
        let mut instance = LibvlcDialogInstance::new();
        let mut cbs = LibvlcDialogCbs::new();
        cbs.pf_cancel = Some(Arc::new(|_| {}));
        cbs.pf_display_login = Some(Arc::new(|id, _, _, default_user, _| {
            let tag = default_user.unwrap_or("anon").to_string();
            libvlc_dialog_set_context(id, Some(Box::new(tag)));
        }));
        libvlc_dialog_set_callbacks(&mut instance, Some(cbs));

        let mut dialog = instance
            .display_login("Sign in", "Password required", Some("neil"), true)
            .unwrap();
        assert_eq!(
            libvlc_dialog_get_context(&dialog).and_then(|c| c.downcast_ref::<String>()),
            Some(&"neil".to_string())
        );

        // Empty username fails without invalidating the dialog.
        assert_eq!(libvlc_dialog_post_login(&mut dialog, "", "secret", true), -1);
        assert!(dialog.is_active());

        // Valid login succeeds and invalidates the dialog handle.
        assert_eq!(
            libvlc_dialog_post_login(&mut dialog, "neil", "", true),
            0
        );
        assert!(!dialog.is_active());
        assert_eq!(
            dialog.answer(),
            Some(&LibvlcDialogAnswer::Login {
                username: "neil".to_string(),
                password: String::new(),
                store: true,
            })
        );
        assert_eq!(
            libvlc_dialog_post_login(&mut dialog, "neil", "pw", false),
            -1
        );
        assert_eq!(libvlc_dialog_dismiss(&mut dialog), -1);
    }

    #[test]
    fn question_dialog_action_bounds_and_dismiss() {
        let mut instance = LibvlcDialogInstance::new();
        let mut cbs = LibvlcDialogCbs::new();
        cbs.pf_cancel = Some(Arc::new(|_| {}));
        cbs.pf_display_question = Some(Arc::new(|_, _, _, _, _, _, _| {}));
        libvlc_dialog_set_callbacks(&mut instance, Some(cbs));

        let mut q1 = instance
            .display_question(
                "Certificate",
                "Trust unknown certificate?",
                LIBVLC_DIALOG_QUESTION_CRITICAL,
                "Reject",
                Some("Accept Once"),
                None,
            )
            .unwrap();

        assert_eq!(libvlc_dialog_post_action(&mut q1, 0), -1);
        assert_eq!(libvlc_dialog_post_action(&mut q1, 2), -1);
        assert_eq!(libvlc_dialog_post_action(&mut q1, 1), 0);
        assert!(!q1.is_active());
        assert_eq!(q1.answer(), Some(&LibvlcDialogAnswer::Action(1)));
        assert_eq!(libvlc_dialog_post_action(&mut q1, 1), -1);

        let mut q2 = instance
            .display_question(
                "Continue",
                "Abort?",
                LIBVLC_DIALOG_QUESTION_NORMAL,
                "Cancel",
                Some("Yes"),
                Some("No"),
            )
            .unwrap();
        assert_eq!(libvlc_dialog_dismiss(&mut q2), 0);
        assert!(!q2.is_active());
        assert_eq!(q2.answer(), Some(&LibvlcDialogAnswer::Dismissed));
    }

    #[test]
    fn progress_update_cancel_and_error_callback() {
        let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let mut instance = LibvlcDialogInstance::new();

        let err_events = Arc::clone(&events);
        libvlc_dialog_set_error_callback(
            &mut instance,
            Some(Arc::new(move |title, text| {
                err_events
                    .lock()
                    .unwrap()
                    .push(format!("error:{title}:{text}"));
            })),
        );
        assert!(instance.display_error("Decoder", "Unsupported codec"));
        libvlc_dialog_set_error_callback(&mut instance, None);
        assert!(!instance.display_error("Decoder", "Ignored"));

        let upd_events = Arc::clone(&events);
        let cancel_events = Arc::clone(&events);
        let mut cbs = LibvlcDialogCbs::new();
        cbs.pf_display_progress = Some(Arc::new(|_, _, _, _, _, _| {}));
        cbs.pf_update_progress = Some(Arc::new(move |_, pos, text| {
            upd_events
                .lock()
                .unwrap()
                .push(format!("progress:{pos:.2}:{text}"));
        }));
        cbs.pf_cancel = Some(Arc::new(move |id| {
            cancel_events.lock().unwrap().push(format!("cancel:{}", id.id()));
            assert_eq!(libvlc_dialog_dismiss(id), 0);
        }));
        libvlc_dialog_set_callbacks(&mut instance, Some(cbs));

        let mut prog = instance
            .display_progress("Transcoding", "Starting...", false, 0.1, Some("Stop"))
            .unwrap();
        instance.update_progress(&mut prog, 1.5, "Done").unwrap();
        assert!(matches!(
            prog.kind(),
            LibvlcDialogKind::Progress { position, text, .. }
            if (*position - 1.0).abs() < f32::EPSILON && text == "Done"
        ));

        instance.cancel_dialog(&mut prog).unwrap();
        assert!(!prog.is_active());
        assert!(prog.is_cancel_requested());
        assert_eq!(prog.answer(), Some(&LibvlcDialogAnswer::Dismissed));

        let log = events.lock().unwrap();
        assert_eq!(
            log.as_slice(),
            &[
                "error:Decoder:Unsupported codec".to_string(),
                "progress:1.00:Done".to_string(),
                format!("cancel:{}", prog.id()),
            ]
        );
    }
}
