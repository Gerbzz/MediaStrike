//! Pure-Rust port of `videolan/vlc` `include/vlc_dialog.h` (user interaction dialogs).
//!
//! Upstream provenance:
//! - File: `include/vlc_dialog.h`
//! - Copyright (C) 2009 Rémi Denis-Courmont
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::{VlcError, VlcResult};

/// Dialog question type / severity (`enum vlc_dialog_question_type`).
///
/// See [`vlc_dialog_wait_question`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcDialogQuestionType {
    /// Normal informational / confirmation question (`VLC_DIALOG_QUESTION_NORMAL`).
    #[default]
    Normal = 0,
    /// Warning question (`VLC_DIALOG_QUESTION_WARNING`).
    Warning = 1,
    /// Critical question (`VLC_DIALOG_QUESTION_CRITICAL`).
    Critical = 2,
}

pub const VLC_DIALOG_QUESTION_NORMAL: VlcDialogQuestionType = VlcDialogQuestionType::Normal;
pub const VLC_DIALOG_QUESTION_WARNING: VlcDialogQuestionType = VlcDialogQuestionType::Warning;
pub const VLC_DIALOG_QUESTION_CRITICAL: VlcDialogQuestionType = VlcDialogQuestionType::Critical;

impl VlcDialogQuestionType {
    /// Converts from the upstream C `int` representation.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Normal),
            1 => Some(Self::Warning),
            2 => Some(Self::Critical),
            _ => None,
        }
    }

    /// Converts to the upstream C `int` representation.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Credentials returned by [`vlc_dialog_wait_login`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDialogCredentials {
    pub username: String,
    pub password: String,
    pub store: bool,
}

/// Outcome of a login dialog (`vlc_dialog_wait_login`).
///
/// Mirrors the C return contract: `0` when cancelled, `1` when credentials are provided.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcDialogLoginOutcome {
    Cancelled,
    Accepted(VlcDialogCredentials),
}

impl VlcDialogLoginOutcome {
    /// Converts to the C integer convention (`0` if cancelled, `1` if accepted).
    pub const fn as_c_status(&self) -> i32 {
        match self {
            Self::Cancelled => 0,
            Self::Accepted(_) => 1,
        }
    }
}

/// Outcome of a question dialog (`vlc_dialog_wait_question`).
///
/// Mirrors the C return contract: `0` on cancel, `1` on action1, `2` on action2.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcDialogQuestionAction {
    Cancelled = 0,
    Action1 = 1,
    Action2 = 2,
}

impl VlcDialogQuestionAction {
    /// Converts an action code (`1` or `2`) into a non-cancelled action.
    pub const fn from_post_action(action: i32) -> Option<Self> {
        match action {
            1 => Some(Self::Action1),
            2 => Some(Self::Action2),
            _ => None,
        }
    }

    /// Converts to the C integer convention (`0`, `1`, or `2`).
    pub const fn as_c_status(self) -> i32 {
        self as i32
    }
}

/// Extension dialog descriptor (`extension_dialog_t` forward-declared in `vlc_dialog.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExtensionDialog {
    pub id: u64,
    pub title: String,
    pub visible: bool,
    pub opaque_tag: Option<String>,
}

/// Callback invoked when an error message needs to be displayed (`vlc_dialog_error_cbs`).
pub type VlcDialogErrorCallback = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// Callback invoked when an extension dialog needs an update (`vlc_dialog_ext_update_cb`).
pub type VlcDialogExtUpdateCallback = Arc<dyn Fn(&ExtensionDialog) + Send + Sync>;

/// Login display callback signature matching `vlc_dialog_cbs.pf_display_login`.
pub type DisplayLoginCallback =
    Arc<dyn Fn(VlcDialogId, &str, &str, &str, bool) + Send + Sync>;

/// Question display callback signature matching `vlc_dialog_cbs.pf_display_question`.
pub type DisplayQuestionCallback = Arc<
    dyn Fn(VlcDialogId, &str, &str, VlcDialogQuestionType, &str, Option<&str>, Option<&str>)
        + Send
        + Sync,
>;

/// Progress display callback signature matching `vlc_dialog_cbs.pf_display_progress`.
pub type DisplayProgressCallback =
    Arc<dyn Fn(VlcDialogId, &str, &str, bool, f32, Option<&str>) + Send + Sync>;

/// Cancellation callback signature matching `vlc_dialog_cbs.pf_cancel`.
pub type CancelDialogCallback = Arc<dyn Fn(VlcDialogId) + Send + Sync>;

/// Progress update callback signature matching `vlc_dialog_cbs.pf_update_progress`.
pub type UpdateProgressCallback = Arc<dyn Fn(VlcDialogId, f32, Option<&str>) + Send + Sync>;

/// Dialog callbacks to be implemented by GUI modules or libvlc (`struct vlc_dialog_cbs`).
#[derive(Clone, Default)]
pub struct VlcDialogCbs {
    /// Called when a login dialog needs to be displayed.
    ///
    /// Upstream note: `cancel` must also be `Some` to receive this callback.
    pub display_login: Option<DisplayLoginCallback>,
    /// Called when a question dialog needs to be displayed.
    ///
    /// Upstream note: `cancel` must also be `Some` to receive this callback.
    pub display_question: Option<DisplayQuestionCallback>,
    /// Called when a progress dialog needs to be displayed.
    ///
    /// Upstream note: both `cancel` and `update_progress` must be `Some` to receive this callback.
    pub display_progress: Option<DisplayProgressCallback>,
    /// Called when a displayed dialog needs to be cancelled.
    ///
    /// Implementations should call [`vlc_dialog_id_dismiss`] (or [`VlcDialogId::dismiss`])
    /// to release the dialog.
    pub cancel: Option<CancelDialogCallback>,
    /// Called when a progress dialog needs to be updated.
    pub update_progress: Option<UpdateProgressCallback>,
}

impl fmt::Debug for VlcDialogCbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcDialogCbs")
            .field("display_login", &self.display_login.is_some())
            .field("display_question", &self.display_question.is_some())
            .field("display_progress", &self.display_progress.is_some())
            .field("cancel", &self.cancel.is_some())
            .field("update_progress", &self.update_progress.is_some())
            .finish()
    }
}

#[derive(Debug, Clone)]
enum DialogKind {
    Login,
    Question {
        has_action1: bool,
        has_action2: bool,
    },
    Progress {
        indeterminate: bool,
        position: f32,
        text: String,
    },
}

#[derive(Debug, Clone)]
enum DialogResolution {
    Pending,
    Login(VlcDialogCredentials),
    Action(VlcDialogQuestionAction),
    Dismissed,
}

struct DialogEntryInner {
    kind: DialogKind,
    resolution: DialogResolution,
    consumed: bool,
    cancelled: bool,
    release_requested: bool,
    context: Option<Arc<dyn Any + Send + Sync>>,
}

struct DialogEntry {
    id: u64,
    inner: Mutex<DialogEntryInner>,
    cvar: Condvar,
}

/// Opaque handle representing an active dialog (`vlc_dialog_id`).
#[derive(Clone)]
pub struct VlcDialogId {
    entry: Arc<DialogEntry>,
}

impl fmt::Debug for VlcDialogId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcDialogId")
            .field("id", &self.entry.id)
            .finish()
    }
}

impl PartialEq for VlcDialogId {
    fn eq(&self, other: &Self) -> bool {
        self.entry.id == other.entry.id
    }
}

impl Eq for VlcDialogId {}

impl VlcDialogId {
    /// Numeric identifier of this dialog handle.
    pub fn id(&self) -> u64 {
        self.entry.id
    }

    /// Associates an opaque context value with this dialog id (`vlc_dialog_id_set_context`).
    pub fn set_context<T: Any + Send + Sync>(&self, context: Option<Arc<T>>) {
        let mut guard = self
            .entry
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.context = context.map(|c| c as Arc<dyn Any + Send + Sync>);
    }

    /// Associates a dynamically typed context value with this dialog id.
    pub fn set_any_context(&self, context: Option<Arc<dyn Any + Send + Sync>>) {
        let mut guard = self
            .entry
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.context = context;
    }

    /// Retrieves the opaque context associated with this dialog id (`vlc_dialog_id_get_context`).
    pub fn get_any_context(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        let guard = self
            .entry
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.context.clone()
    }

    /// Retrieves the typed context associated with this dialog id, if the type matches.
    pub fn get_context<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        self.get_any_context()
            .and_then(|ctx| ctx.downcast::<T>().ok())
    }

    /// Posts a login answer (`vlc_dialog_id_post_login`).
    ///
    /// `username` must be non-empty; `password` may be empty.
    pub fn post_login(&self, username: &str, password: &str, store: bool) -> VlcResult<()> {
        if username.is_empty() {
            return Err(VlcError::InvalidArg(
                "login username must not be empty".to_string(),
            ));
        }

        let mut guard = self
            .entry
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if guard.consumed {
            return Err(VlcError::InvalidArg(
                "dialog id is no longer valid".to_string(),
            ));
        }
        if !matches!(guard.kind, DialogKind::Login) {
            return Err(VlcError::BadVar);
        }

        guard.resolution = DialogResolution::Login(VlcDialogCredentials {
            username: username.to_string(),
            password: password.to_string(),
            store,
        });
        guard.consumed = true;
        self.entry.cvar.notify_all();
        Ok(())
    }

    /// Posts a question answer (`vlc_dialog_id_post_action`).
    ///
    /// `action` must be `1` (action1) or `2` (action2).
    pub fn post_action(&self, action: i32) -> VlcResult<()> {
        let parsed = VlcDialogQuestionAction::from_post_action(action).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "invalid dialog action {action}: expected 1 or 2"
            ))
        })?;

        let mut guard = self
            .entry
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if guard.consumed {
            return Err(VlcError::InvalidArg(
                "dialog id is no longer valid".to_string(),
            ));
        }

        match guard.kind {
            DialogKind::Question {
                has_action1,
                has_action2,
            } => {
                if parsed == VlcDialogQuestionAction::Action1 && !has_action1 {
                    return Err(VlcError::InvalidArg(
                        "action1 is not available on this question dialog".to_string(),
                    ));
                }
                if parsed == VlcDialogQuestionAction::Action2 && !has_action2 {
                    return Err(VlcError::InvalidArg(
                        "action2 is not available on this question dialog".to_string(),
                    ));
                }
            }
            _ => return Err(VlcError::BadVar),
        }

        guard.resolution = DialogResolution::Action(parsed);
        guard.consumed = true;
        self.entry.cvar.notify_all();
        Ok(())
    }

    /// Dismisses/cancels this dialog (`vlc_dialog_id_dismiss`).
    pub fn dismiss(&self) -> VlcResult<()> {
        let mut guard = self
            .entry
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if guard.consumed {
            return Err(VlcError::InvalidArg(
                "dialog id is no longer valid".to_string(),
            ));
        }

        guard.resolution = DialogResolution::Dismissed;
        guard.cancelled = true;
        guard.consumed = true;
        self.entry.cvar.notify_all();
        Ok(())
    }

    /// Returns `true` if this dialog has been dismissed or cancelled.
    pub fn is_cancelled(&self) -> bool {
        let guard = self
            .entry
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.cancelled
    }

    /// Returns `(indeterminate, position, text)` if this handle is a progress dialog.
    pub fn progress_state(&self) -> Option<(bool, f32, String)> {
        let guard = self
            .entry
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match &guard.kind {
            DialogKind::Progress {
                indeterminate,
                position,
                text,
            } => Some((*indeterminate, *position, text.clone())),
            _ => None,
        }
    }
}

#[derive(Default)]
struct ProviderCallbacks {
    dialog: Option<VlcDialogCbs>,
    error: Option<VlcDialogErrorCallback>,
    ext_update: Option<VlcDialogExtUpdateCallback>,
    active_dialogs: HashMap<u64, Arc<DialogEntry>>,
}

/// Dialog provider managing registered UI callbacks and active dialogs (`vlc_dialog_provider`).
pub struct VlcDialogProvider {
    next_id: AtomicU64,
    closed: AtomicBool,
    state: Mutex<ProviderCallbacks>,
}

impl Default for VlcDialogProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcDialogProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        f.debug_struct("VlcDialogProvider")
            .field("closed", &self.closed.load(Ordering::Acquire))
            .field("has_dialog_cbs", &guard.dialog.is_some())
            .field("has_error_cb", &guard.error.is_some())
            .field("has_ext_cb", &guard.ext_update.is_some())
            .field("active_dialog_count", &guard.active_dialogs.len())
            .finish()
    }
}

impl VlcDialogProvider {
    /// Creates a new dialog provider (`libvlc_InternalDialogInit`).
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            closed: AtomicBool::new(false),
            state: Mutex::new(ProviderCallbacks::default()),
        }
    }

    /// Cleans up the dialog provider, cancelling any active dialogs (`libvlc_InternalDialogClean`).
    pub fn clean(&self) {
        self.closed.store(true, Ordering::Release);

        let (active, cancel_cb) = {
            let mut guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let cancel_cb = guard.dialog.as_ref().and_then(|c| c.cancel.clone());
            let entries: Vec<Arc<DialogEntry>> = guard.active_dialogs.drain().map(|(_, v)| v).collect();
            guard.dialog = None;
            guard.error = None;
            guard.ext_update = None;
            (entries, cancel_cb)
        };

        for entry in active {
            let should_invoke_cancel = {
                let mut inner = entry
                    .inner
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let notify_cb = !inner.consumed && !inner.release_requested;
                inner.release_requested = true;
                notify_cb
            };

            if should_invoke_cancel {
                if let Some(ref cb) = cancel_cb {
                    cb(VlcDialogId {
                        entry: Arc::clone(&entry),
                    });
                }
            }

            let mut inner = entry
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if !inner.consumed {
                inner.resolution = DialogResolution::Dismissed;
                inner.cancelled = true;
                inner.consumed = true;
                entry.cvar.notify_all();
            }
        }
    }

    fn check_open(&self) -> VlcResult<()> {
        if self.closed.load(Ordering::Acquire) {
            Err(VlcError::NoObj)
        } else {
            Ok(())
        }
    }

    fn allocate_dialog(&self, kind: DialogKind) -> VlcResult<VlcDialogId> {
        self.check_open()?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let entry = Arc::new(DialogEntry {
            id,
            inner: Mutex::new(DialogEntryInner {
                kind,
                resolution: DialogResolution::Pending,
                consumed: false,
                cancelled: false,
                release_requested: false,
                context: None,
            }),
            cvar: Condvar::new(),
        });

        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if self.closed.load(Ordering::Acquire) {
            return Err(VlcError::NoObj);
        }
        guard.active_dialogs.insert(id, Arc::clone(&entry));
        Ok(VlcDialogId { entry })
    }

    fn remove_dialog(&self, id: u64) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.active_dialogs.remove(&id);
    }

    /// Registers or clears dialog callbacks (`vlc_dialog_provider_set_callbacks`).
    pub fn set_callbacks(&self, callbacks: Option<VlcDialogCbs>) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.dialog = callbacks;
    }

    /// Registers or clears the error callback (`vlc_dialog_provider_set_error_callback`).
    pub fn set_error_callback(&self, callback: Option<VlcDialogErrorCallback>) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.error = callback;
    }

    /// Registers or clears the extension dialog update callback (`vlc_dialog_provider_set_ext_callback`).
    pub fn set_ext_callback(&self, callback: Option<VlcDialogExtUpdateCallback>) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.ext_update = callback;
    }

    /// Sends an error message immediately (`vlc_dialog_display_error`).
    pub fn display_error(&self, title: &str, message: &str) -> VlcResult<()> {
        self.check_open()?;
        let cb = {
            let guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.error.clone()
        }
        .ok_or_else(|| VlcError::Unsupported("no error dialog callback registered".to_string()))?;

        cb(title, message);
        Ok(())
    }

    /// Sends a formatted error message immediately (`vlc_dialog_display_error_va` equivalent).
    pub fn display_error_fmt(&self, title: &str, args: fmt::Arguments<'_>) -> VlcResult<()> {
        let msg = fmt::format(args);
        self.display_error(title, &msg)
    }

    /// Requests a user name and password and waits until answered or dismissed
    /// (`vlc_dialog_wait_login`).
    pub fn wait_login(
        &self,
        default_username: Option<&str>,
        title: &str,
        message: &str,
        ask_store: bool,
    ) -> VlcResult<VlcDialogLoginOutcome> {
        let display_cb = {
            let guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let cbs = guard.dialog.as_ref().ok_or_else(|| {
                VlcError::Unsupported("no dialog callbacks registered".to_string())
            })?;
            // Upstream contract: pf_cancel must not be NULL to receive pf_display_login.
            if cbs.cancel.is_none() {
                return Err(VlcError::Unsupported(
                    "dialog cancel callback must be registered for login dialogs".to_string(),
                ));
            }
            cbs.display_login.clone().ok_or_else(|| {
                VlcError::Unsupported("no login dialog callback registered".to_string())
            })?
        };

        let dialog_id = self.allocate_dialog(DialogKind::Login)?;
        display_cb(
            dialog_id.clone(),
            title,
            message,
            default_username.unwrap_or(""),
            ask_store,
        );

        let result = {
            let mut inner = dialog_id
                .entry
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            while matches!(inner.resolution, DialogResolution::Pending) {
                inner = dialog_id
                    .entry
                    .cvar
                    .wait(inner)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
            }
            match &inner.resolution {
                DialogResolution::Login(creds) => Ok(VlcDialogLoginOutcome::Accepted(creds.clone())),
                DialogResolution::Dismissed => Ok(VlcDialogLoginOutcome::Cancelled),
                DialogResolution::Pending | DialogResolution::Action(_) => {
                    Err(VlcError::Generic("unexpected login dialog state".to_string()))
                }
            }
        };

        self.remove_dialog(dialog_id.id());
        result
    }

    /// Asks a question with up to two actions plus a mandatory cancel button and waits
    /// until answered or dismissed (`vlc_dialog_wait_question`).
    pub fn wait_question(
        &self,
        question_type: VlcDialogQuestionType,
        cancel: &str,
        action1: Option<&str>,
        action2: Option<&str>,
        title: &str,
        message: &str,
    ) -> VlcResult<VlcDialogQuestionAction> {
        if cancel.is_empty() {
            return Err(VlcError::InvalidArg(
                "cancel button text is mandatory for question dialogs".to_string(),
            ));
        }

        let display_cb = {
            let guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let cbs = guard.dialog.as_ref().ok_or_else(|| {
                VlcError::Unsupported("no dialog callbacks registered".to_string())
            })?;
            // Upstream contract: pf_cancel must not be NULL to receive pf_display_question.
            if cbs.cancel.is_none() {
                return Err(VlcError::Unsupported(
                    "dialog cancel callback must be registered for question dialogs".to_string(),
                ));
            }
            cbs.display_question.clone().ok_or_else(|| {
                VlcError::Unsupported("no question dialog callback registered".to_string())
            })?
        };

        let dialog_id = self.allocate_dialog(DialogKind::Question {
            has_action1: action1.is_some(),
            has_action2: action2.is_some(),
        })?;

        display_cb(
            dialog_id.clone(),
            title,
            message,
            question_type,
            cancel,
            action1,
            action2,
        );

        let result = {
            let mut inner = dialog_id
                .entry
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            while matches!(inner.resolution, DialogResolution::Pending) {
                inner = dialog_id
                    .entry
                    .cvar
                    .wait(inner)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
            }
            match inner.resolution {
                DialogResolution::Action(act) => Ok(act),
                DialogResolution::Dismissed => Ok(VlcDialogQuestionAction::Cancelled),
                DialogResolution::Pending | DialogResolution::Login(_) => Err(VlcError::Generic(
                    "unexpected question dialog state".to_string(),
                )),
            }
        };

        self.remove_dialog(dialog_id.id());
        result
    }

    /// Displays a non-blocking progress dialog (`vlc_dialog_display_progress`).
    pub fn display_progress(
        &self,
        indeterminate: bool,
        position: f32,
        cancel: Option<&str>,
        title: &str,
        message: &str,
    ) -> VlcResult<VlcDialogId> {
        let clamped_pos = normalize_progress_position(position)?;

        let display_cb = {
            let guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let cbs = guard.dialog.as_ref().ok_or_else(|| {
                VlcError::Unsupported("no dialog callbacks registered".to_string())
            })?;
            // Upstream contract: pf_cancel and pf_update_progress must not be NULL.
            if cbs.cancel.is_none() || cbs.update_progress.is_none() {
                return Err(VlcError::Unsupported(
                    "cancel and update_progress callbacks must be registered for progress dialogs"
                        .to_string(),
                ));
            }
            cbs.display_progress.clone().ok_or_else(|| {
                VlcError::Unsupported("no progress dialog callback registered".to_string())
            })?
        };

        let dialog_id = self.allocate_dialog(DialogKind::Progress {
            indeterminate,
            position: clamped_pos,
            text: message.to_string(),
        })?;

        display_cb(
            dialog_id.clone(),
            title,
            message,
            indeterminate,
            clamped_pos,
            cancel,
        );

        Ok(dialog_id)
    }

    /// Updates the position of an active progress dialog (`vlc_dialog_update_progress`).
    pub fn update_progress(&self, dialog_id: &VlcDialogId, position: f32) -> VlcResult<()> {
        self.update_progress_inner(dialog_id, position, None)
    }

    /// Updates the position and text of an active progress dialog
    /// (`vlc_dialog_update_progress_text`).
    pub fn update_progress_text(
        &self,
        dialog_id: &VlcDialogId,
        position: f32,
        message: &str,
    ) -> VlcResult<()> {
        self.update_progress_inner(dialog_id, position, Some(message))
    }

    fn update_progress_inner(
        &self,
        dialog_id: &VlcDialogId,
        position: f32,
        message: Option<&str>,
    ) -> VlcResult<()> {
        self.check_open()?;
        let clamped_pos = normalize_progress_position(position)?;

        {
            let mut inner = dialog_id
                .entry
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if inner.consumed || inner.cancelled {
                return Err(VlcError::InvalidArg(
                    "progress dialog has been cancelled or released".to_string(),
                ));
            }
            match &mut inner.kind {
                DialogKind::Progress {
                    position: stored_pos,
                    text: stored_text,
                    ..
                } => {
                    *stored_pos = clamped_pos;
                    if let Some(msg) = message {
                        stored_text.clear();
                        stored_text.push_str(msg);
                    }
                }
                _ => return Err(VlcError::BadVar),
            }
        }

        let update_cb = {
            let guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard
                .dialog
                .as_ref()
                .and_then(|cbs| cbs.update_progress.clone())
        };

        if let Some(cb) = update_cb {
            cb(dialog_id.clone(), clamped_pos, message);
        }
        Ok(())
    }

    /// Releases a progress dialog id and invokes the registered cancel callback
    /// (`vlc_dialog_release`).
    pub fn release(&self, dialog_id: &VlcDialogId) {
        let should_invoke_cancel = {
            let mut inner = dialog_id
                .entry
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let should = !inner.consumed && !inner.release_requested;
            inner.release_requested = true;
            should
        };

        if should_invoke_cancel {
            let cancel_cb = {
                let guard = self
                    .state
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                guard.dialog.as_ref().and_then(|cbs| cbs.cancel.clone())
            };
            if let Some(cb) = cancel_cb {
                cb(dialog_id.clone());
            }
        }

        // Ensure the dialog is marked dismissed even if the callback did not call dismiss().
        let _ = dialog_id.dismiss();
        self.remove_dialog(dialog_id.id());
    }

    /// Returns `true` if the dialog has been cancelled (`vlc_dialog_is_cancelled`).
    pub fn is_cancelled(&self, dialog_id: &VlcDialogId) -> bool {
        dialog_id.is_cancelled()
    }

    /// Updates an extension dialog via the registered extension callback
    /// (`vlc_ext_dialog_update`).
    pub fn ext_dialog_update(&self, dialog: &ExtensionDialog) -> VlcResult<()> {
        self.check_open()?;
        let ext_cb = {
            let guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.ext_update.clone()
        }
        .ok_or_else(|| {
            VlcError::Unsupported("no extension dialog callback registered".to_string())
        })?;

        ext_cb(dialog);
        Ok(())
    }
}

fn normalize_progress_position(position: f32) -> VlcResult<f32> {
    if position.is_nan() {
        return Err(VlcError::InvalidArg(
            "progress position must not be NaN".to_string(),
        ));
    }
    Ok(position.clamp(0.0, 1.0))
}

/// Initializes a new internal dialog provider (`libvlc_InternalDialogInit`).
pub fn libvlc_internal_dialog_init() -> VlcDialogProvider {
    VlcDialogProvider::new()
}

/// Cleans up an internal dialog provider (`libvlc_InternalDialogClean`).
pub fn libvlc_internal_dialog_clean(provider: &VlcDialogProvider) {
    provider.clean();
}

/// Sends an error message immediately (`vlc_dialog_display_error`).
pub fn vlc_dialog_display_error(
    provider: &VlcDialogProvider,
    title: &str,
    message: &str,
) -> VlcResult<()> {
    provider.display_error(title, message)
}

/// Sends a formatted error message immediately (`vlc_dialog_display_error_va`).
pub fn vlc_dialog_display_error_va(
    provider: &VlcDialogProvider,
    title: &str,
    args: fmt::Arguments<'_>,
) -> VlcResult<()> {
    provider.display_error_fmt(title, args)
}

/// Requests a user name and password (`vlc_dialog_wait_login`).
pub fn vlc_dialog_wait_login(
    provider: &VlcDialogProvider,
    default_username: Option<&str>,
    title: &str,
    message: &str,
    ask_store: bool,
) -> VlcResult<VlcDialogLoginOutcome> {
    provider.wait_login(default_username, title, message, ask_store)
}

/// Requests a user name and password with formatted message (`vlc_dialog_wait_login_va`).
pub fn vlc_dialog_wait_login_va(
    provider: &VlcDialogProvider,
    default_username: Option<&str>,
    title: &str,
    args: fmt::Arguments<'_>,
    ask_store: bool,
) -> VlcResult<VlcDialogLoginOutcome> {
    let message = fmt::format(args);
    provider.wait_login(default_username, title, &message, ask_store)
}

/// Asks a question (`vlc_dialog_wait_question`).
pub fn vlc_dialog_wait_question(
    provider: &VlcDialogProvider,
    question_type: VlcDialogQuestionType,
    cancel: &str,
    action1: Option<&str>,
    action2: Option<&str>,
    title: &str,
    message: &str,
) -> VlcResult<VlcDialogQuestionAction> {
    provider.wait_question(question_type, cancel, action1, action2, title, message)
}

/// Asks a formatted question (`vlc_dialog_wait_question_va`).
pub fn vlc_dialog_wait_question_va(
    provider: &VlcDialogProvider,
    question_type: VlcDialogQuestionType,
    cancel: &str,
    action1: Option<&str>,
    action2: Option<&str>,
    title: &str,
    args: fmt::Arguments<'_>,
) -> VlcResult<VlcDialogQuestionAction> {
    let message = fmt::format(args);
    provider.wait_question(question_type, cancel, action1, action2, title, &message)
}

/// Displays a progress dialog (`vlc_dialog_display_progress`).
pub fn vlc_dialog_display_progress(
    provider: &VlcDialogProvider,
    indeterminate: bool,
    position: f32,
    cancel: Option<&str>,
    title: &str,
    message: &str,
) -> VlcResult<VlcDialogId> {
    provider.display_progress(indeterminate, position, cancel, title, message)
}

/// Displays a progress dialog with formatted message (`vlc_dialog_display_progress_va`).
pub fn vlc_dialog_display_progress_va(
    provider: &VlcDialogProvider,
    indeterminate: bool,
    position: f32,
    cancel: Option<&str>,
    title: &str,
    args: fmt::Arguments<'_>,
) -> VlcResult<VlcDialogId> {
    let message = fmt::format(args);
    provider.display_progress(indeterminate, position, cancel, title, &message)
}

/// Updates the position of a progress dialog (`vlc_dialog_update_progress`).
pub fn vlc_dialog_update_progress(
    provider: &VlcDialogProvider,
    dialog_id: &VlcDialogId,
    position: f32,
) -> VlcResult<()> {
    provider.update_progress(dialog_id, position)
}

/// Updates the position and message of a progress dialog (`vlc_dialog_update_progress_text`).
pub fn vlc_dialog_update_progress_text(
    provider: &VlcDialogProvider,
    dialog_id: &VlcDialogId,
    position: f32,
    message: &str,
) -> VlcResult<()> {
    provider.update_progress_text(dialog_id, position, message)
}

/// Updates the position and formatted message of a progress dialog
/// (`vlc_dialog_update_progress_text_va`).
pub fn vlc_dialog_update_progress_text_va(
    provider: &VlcDialogProvider,
    dialog_id: &VlcDialogId,
    position: f32,
    args: fmt::Arguments<'_>,
) -> VlcResult<()> {
    let message = fmt::format(args);
    provider.update_progress_text(dialog_id, position, &message)
}

/// Releases a progress dialog id (`vlc_dialog_release`).
pub fn vlc_dialog_release(provider: &VlcDialogProvider, dialog_id: &VlcDialogId) {
    provider.release(dialog_id);
}

/// Returns `true` if the dialog id is cancelled (`vlc_dialog_is_cancelled`).
pub fn vlc_dialog_is_cancelled(provider: &VlcDialogProvider, dialog_id: &VlcDialogId) -> bool {
    provider.is_cancelled(dialog_id)
}

/// Registers callbacks to handle VLC dialogs (`vlc_dialog_provider_set_callbacks`).
pub fn vlc_dialog_provider_set_callbacks(
    provider: &VlcDialogProvider,
    callbacks: Option<VlcDialogCbs>,
) {
    provider.set_callbacks(callbacks);
}

/// Registers a callback to handle VLC error messages (`vlc_dialog_provider_set_error_callback`).
pub fn vlc_dialog_provider_set_error_callback(
    provider: &VlcDialogProvider,
    callback: Option<VlcDialogErrorCallback>,
) {
    provider.set_error_callback(callback);
}

/// Associates an opaque pointer/context with the dialog id (`vlc_dialog_id_set_context`).
pub fn vlc_dialog_id_set_context<T: Any + Send + Sync>(
    dialog_id: &VlcDialogId,
    context: Option<Arc<T>>,
) {
    dialog_id.set_context(context);
}

/// Returns the opaque context associated with the dialog id (`vlc_dialog_id_get_context`).
pub fn vlc_dialog_id_get_context<T: Any + Send + Sync>(
    dialog_id: &VlcDialogId,
) -> Option<Arc<T>> {
    dialog_id.get_context()
}

/// Posts a login answer (`vlc_dialog_id_post_login`).
pub fn vlc_dialog_id_post_login(
    dialog_id: &VlcDialogId,
    username: &str,
    password: &str,
    store: bool,
) -> VlcResult<()> {
    dialog_id.post_login(username, password, store)
}

/// Posts a question answer (`vlc_dialog_id_post_action`).
pub fn vlc_dialog_id_post_action(dialog_id: &VlcDialogId, action: i32) -> VlcResult<()> {
    dialog_id.post_action(action)
}

/// Dismisses a dialog (`vlc_dialog_id_dismiss`).
pub fn vlc_dialog_id_dismiss(dialog_id: &VlcDialogId) -> VlcResult<()> {
    dialog_id.dismiss()
}

/// Updates an extension dialog (`vlc_ext_dialog_update`).
pub fn vlc_ext_dialog_update(
    provider: &VlcDialogProvider,
    dialog: &ExtensionDialog,
) -> VlcResult<()> {
    provider.ext_dialog_update(dialog)
}

/// Registers a callback for VLC extension dialogs (`vlc_dialog_provider_set_ext_callback`).
pub fn vlc_dialog_provider_set_ext_callback(
    provider: &VlcDialogProvider,
    callback: Option<VlcDialogExtUpdateCallback>,
) {
    provider.set_ext_callback(callback);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn question_type_and_action_conversions() {
        assert_eq!(VlcDialogQuestionType::default(), VLC_DIALOG_QUESTION_NORMAL);
        assert_eq!(VLC_DIALOG_QUESTION_NORMAL.as_i32(), 0);
        assert_eq!(VLC_DIALOG_QUESTION_WARNING.as_i32(), 1);
        assert_eq!(VLC_DIALOG_QUESTION_CRITICAL.as_i32(), 2);
        assert_eq!(
            VlcDialogQuestionType::from_i32(2),
            Some(VlcDialogQuestionType::Critical)
        );
        assert_eq!(VlcDialogQuestionType::from_i32(99), None);

        assert_eq!(
            VlcDialogQuestionAction::from_post_action(1),
            Some(VlcDialogQuestionAction::Action1)
        );
        assert_eq!(
            VlcDialogQuestionAction::from_post_action(2),
            Some(VlcDialogQuestionAction::Action2)
        );
        assert_eq!(VlcDialogQuestionAction::from_post_action(0), None);
        assert_eq!(VlcDialogQuestionAction::Cancelled.as_c_status(), 0);
    }

    #[test]
    fn login_dialog_post_and_invalidate() {
        let provider = libvlc_internal_dialog_init();

        let cbs = VlcDialogCbs {
            display_login: Some(Arc::new(|id, title, text, default_user, ask_store| {
                assert_eq!(title, "Auth Required");
                assert_eq!(text, "Enter credentials");
                assert_eq!(default_user, "guest");
                assert!(ask_store);

                vlc_dialog_id_set_context(&id, Some(Arc::new(42_u32)));
                assert_eq!(
                    vlc_dialog_id_get_context::<u32>(&id).as_deref(),
                    Some(&42_u32)
                );

                // Empty username is rejected by the contract.
                assert!(vlc_dialog_id_post_login(&id, "", "pw", true).is_err());
                vlc_dialog_id_post_login(&id, "alice", "secret", true).unwrap();
                // Subsequent calls on the same id fail because it is no longer valid.
                assert!(vlc_dialog_id_post_login(&id, "bob", "pw", false).is_err());
            })),
            cancel: Some(Arc::new(|_id| {})),
            ..Default::default()
        };
        vlc_dialog_provider_set_callbacks(&provider, Some(cbs));

        let outcome = vlc_dialog_wait_login(
            &provider,
            Some("guest"),
            "Auth Required",
            "Enter credentials",
            true,
        )
        .unwrap();
        assert_eq!(outcome.as_c_status(), 1);
        assert_eq!(
            outcome,
            VlcDialogLoginOutcome::Accepted(VlcDialogCredentials {
                username: "alice".to_string(),
                password: "secret".to_string(),
                store: true,
            })
        );
    }

    #[test]
    fn question_dialog_validation_and_dismissal() {
        let provider = VlcDialogProvider::new();

        // Missing cancel button text fails validation.
        let err = vlc_dialog_wait_question(
            &provider,
            VLC_DIALOG_QUESTION_WARNING,
            "",
            Some("Proceed"),
            None,
            "Title",
            "Body",
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        // Registering display_question without cancel callback fails precondition.
        vlc_dialog_provider_set_callbacks(
            &provider,
            Some(VlcDialogCbs {
                display_question: Some(Arc::new(|id, _, _, _, _, _, _| {
                    let _ = vlc_dialog_id_dismiss(&id);
                })),
                ..Default::default()
            }),
        );
        assert!(matches!(
            vlc_dialog_wait_question(
                &provider,
                VLC_DIALOG_QUESTION_CRITICAL,
                "Cancel",
                Some("Retry"),
                None,
                "Error",
                "Retry?",
            ),
            Err(VlcError::Unsupported(_))
        ));

        // Now provide cancel callback and verify action2 selection.
        vlc_dialog_provider_set_callbacks(
            &provider,
            Some(VlcDialogCbs {
                display_question: Some(Arc::new(|id, _, _, kind, cancel, a1, a2| {
                    assert_eq!(kind, VLC_DIALOG_QUESTION_CRITICAL);
                    assert_eq!(cancel, "Cancel");
                    assert_eq!(a1, Some("Retry"));
                    assert_eq!(a2, Some("Ignore"));
                    vlc_dialog_id_post_action(&id, 2).unwrap();
                })),
                cancel: Some(Arc::new(|_id| {})),
                ..Default::default()
            }),
        );
        let action = vlc_dialog_wait_question(
            &provider,
            VLC_DIALOG_QUESTION_CRITICAL,
            "Cancel",
            Some("Retry"),
            Some("Ignore"),
            "Error",
            "Retry?",
        )
        .unwrap();
        assert_eq!(action, VlcDialogQuestionAction::Action2);
        assert_eq!(action.as_c_status(), 2);
    }

    #[test]
    fn progress_dialog_lifecycle_and_cancellation() {
        let provider = VlcDialogProvider::new();
        let updates = Arc::new(Mutex::new(Vec::<(f32, Option<String>)>::new()));
        let cancel_hits = Arc::new(AtomicUsize::new(0));

        let updates_clone = Arc::clone(&updates);
        let cancel_clone = Arc::clone(&cancel_hits);

        vlc_dialog_provider_set_callbacks(
            &provider,
            Some(VlcDialogCbs {
                display_progress: Some(Arc::new(|_id, title, text, indet, pos, cancel| {
                    assert_eq!(title, "Buffering");
                    assert_eq!(text, "Starting...");
                    assert!(!indet);
                    assert!((pos - 0.0).abs() < f32::EPSILON);
                    assert_eq!(cancel, Some("Abort"));
                })),
                update_progress: Some(Arc::new(move |_id, pos, text| {
                    updates_clone
                        .lock()
                        .unwrap()
                        .push((pos, text.map(str::to_string)));
                })),
                cancel: Some(Arc::new(move |id| {
                    cancel_clone.fetch_add(1, Ordering::SeqCst);
                    let _ = vlc_dialog_id_dismiss(&id);
                })),
                ..Default::default()
            }),
        );

        let id = vlc_dialog_display_progress(
            &provider,
            false,
            -0.5,
            Some("Abort"),
            "Buffering",
            "Starting...",
        )
        .unwrap();
        assert!(!vlc_dialog_is_cancelled(&provider, &id));

        vlc_dialog_update_progress(&provider, &id, 0.5).unwrap();
        vlc_dialog_update_progress_text(&provider, &id, 1.5, "Done").unwrap();
        assert!(vlc_dialog_update_progress(&provider, &id, f32::NAN).is_err());
        let (indet, pos, text) = id.progress_state().unwrap();
        assert!(!indet);
        assert!((pos - 1.0).abs() < f32::EPSILON);
        assert_eq!(text, "Done");

        {
            let recorded = updates.lock().unwrap();
            assert_eq!(recorded.len(), 2);
            assert!((recorded[0].0 - 0.5).abs() < f32::EPSILON);
            assert_eq!(recorded[0].1, None);
            assert!((recorded[1].0 - 1.0).abs() < f32::EPSILON);
            assert_eq!(recorded[1].1.as_deref(), Some("Done"));
        }

        vlc_dialog_release(&provider, &id);
        assert_eq!(cancel_hits.load(Ordering::SeqCst), 1);
        assert!(vlc_dialog_is_cancelled(&provider, &id));
        assert!(vlc_dialog_update_progress(&provider, &id, 0.8).is_err());
    }

    #[test]
    fn error_and_extension_callbacks_and_clean() {
        let provider = libvlc_internal_dialog_init();
        let last_err = Arc::new(Mutex::new(None::<(String, String)>));
        let last_ext = Arc::new(Mutex::new(None::<ExtensionDialog>));

        let err_clone = Arc::clone(&last_err);
        vlc_dialog_provider_set_error_callback(
            &provider,
            Some(Arc::new(move |title, text| {
                *err_clone.lock().unwrap() = Some((title.to_string(), text.to_string()));
            })),
        );

        let ext_clone = Arc::clone(&last_ext);
        vlc_dialog_provider_set_ext_callback(
            &provider,
            Some(Arc::new(move |dlg| {
                *ext_clone.lock().unwrap() = Some(dlg.clone());
            })),
        );

        vlc_dialog_display_error(&provider, "Playback Failed", "Missing codec").unwrap();
        assert_eq!(
            last_err.lock().unwrap().as_ref(),
            Some(&("Playback Failed".to_string(), "Missing codec".to_string()))
        );

        let ext_dlg = ExtensionDialog {
            id: 7,
            title: "Subtitles".to_string(),
            visible: true,
            opaque_tag: Some("ext-1".to_string()),
        };
        vlc_ext_dialog_update(&provider, &ext_dlg).unwrap();
        assert_eq!(last_ext.lock().unwrap().as_ref(), Some(&ext_dlg));

        libvlc_internal_dialog_clean(&provider);
        assert!(matches!(
            vlc_dialog_display_error(&provider, "After clean", "Should fail"),
            Err(VlcError::NoObj)
        ));
    }
}
