//! Pure-Rust port of `videolan/vlc` `src/interface/dialog.c` (and `include/vlc_dialog.h` contracts).
//!
//! Upstream source: `src/interface/dialog.c` (~890 LOC)
//! Copyright (C) 2009 Rémi Denis-Courmont
//! Copyright (C) 2016 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::any::Any;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Dialog question severity, matching `vlc_dialog_question_type` in `include/vlc_dialog.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VlcDialogQuestionType {
    /// Standard informational/confirmation question (`VLC_DIALOG_QUESTION_NORMAL`).
    #[default]
    Normal = 0,
    /// Warning question (`VLC_DIALOG_QUESTION_WARNING`).
    Warning = 1,
    /// Critical question (`VLC_DIALOG_QUESTION_CRITICAL`).
    Critical = 2,
}

/// Internal dialog discriminant, matching `enum dialog_type` in `src/interface/dialog.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum DialogType {
    /// `VLC_DIALOG_ERROR`
    Error = 0,
    /// `VLC_DIALOG_LOGIN`
    Login = 1,
    /// `VLC_DIALOG_QUESTION`
    Question = 2,
    /// `VLC_DIALOG_PROGRESS`
    Progress = 3,
}

/// Credentials returned by a completed login dialog (`vlc_dialog_wait_login`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LoginCredentials {
    pub username: String,
    pub password: String,
    pub store: bool,
}

/// Typed answer stored on a `VlcDialogId`, matching `struct dialog_answer`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DialogAnswer {
    Login(LoginCredentials),
    Question { action: i32 },
}

impl DialogAnswer {
    /// Returns the `DialogType` corresponding to this answer variant.
    pub const fn dialog_type(&self) -> DialogType {
        match self {
            Self::Login(_) => DialogType::Login,
            Self::Question { .. } => DialogType::Question,
        }
    }
}

/// Dialog specification payload, matching `struct dialog` in `src/interface/dialog.c`.
#[derive(Debug, Clone, PartialEq)]
pub enum DialogKind {
    Error,
    Login {
        default_username: Option<String>,
        ask_store: bool,
    },
    Question {
        question_type: VlcDialogQuestionType,
        cancel: String,
        action1: Option<String>,
        action2: Option<String>,
    },
    Progress {
        indeterminate: bool,
        position: f32,
        cancel: Option<String>,
    },
}

/// Full dialog descriptor, matching `struct dialog`.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogDescriptor {
    pub title: String,
    pub text: String,
    pub kind: DialogKind,
}

impl DialogDescriptor {
    pub const fn dialog_type(&self) -> DialogType {
        match self.kind {
            DialogKind::Error => DialogType::Error,
            DialogKind::Login { .. } => DialogType::Login,
            DialogKind::Question { .. } => DialogType::Question,
            DialogKind::Progress { .. } => DialogType::Progress,
        }
    }
}

/// Extension dialog payload placeholder (`extension_dialog_t` in `vlc_extensions.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionDialog {
    pub title: String,
    pub visible: bool,
    pub opaque_tag: u64,
}

/// Callback invoked to display a login dialog (`vlc_dialog_cbs.pf_display_login`).
pub type DisplayLoginCb =
    Arc<dyn Fn(&Arc<VlcDialogId>, &str, &str, Option<&str>, bool) + Send + Sync>;

/// Callback invoked to display a question dialog (`vlc_dialog_cbs.pf_display_question`).
pub type DisplayQuestionCb = Arc<
    dyn Fn(
            &Arc<VlcDialogId>,
            &str,
            &str,
            VlcDialogQuestionType,
            &str,
            Option<&str>,
            Option<&str>,
        ) + Send
        + Sync,
>;

/// Callback invoked to display a progress dialog (`vlc_dialog_cbs.pf_display_progress`).
pub type DisplayProgressCb =
    Arc<dyn Fn(&Arc<VlcDialogId>, &str, &str, bool, f32, Option<&str>) + Send + Sync>;

/// Callback invoked when a displayed dialog is cancelled (`vlc_dialog_cbs.pf_cancel`).
pub type CancelDialogCb = Arc<dyn Fn(&Arc<VlcDialogId>) + Send + Sync>;

/// Callback invoked when a progress dialog is updated (`vlc_dialog_cbs.pf_update_progress`).
pub type UpdateProgressCb = Arc<dyn Fn(&Arc<VlcDialogId>, f32, &str) + Send + Sync>;

/// Callback invoked to display an error dialog (`vlc_dialog_error_cbs`).
pub type ErrorDialogCb = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// Callback invoked to update an extension dialog (`vlc_dialog_ext_update_cb`).
pub type ExtDialogUpdateCb = Arc<dyn Fn(&mut ExtensionDialog) + Send + Sync>;

/// User dialog callbacks structure, matching `vlc_dialog_cbs`.
#[derive(Clone, Default)]
pub struct VlcDialogCallbacks {
    pub display_login: Option<DisplayLoginCb>,
    pub display_question: Option<DisplayQuestionCb>,
    pub display_progress: Option<DisplayProgressCb>,
    pub cancel: Option<CancelDialogCb>,
    pub update_progress: Option<UpdateProgressCb>,
}

impl fmt::Debug for VlcDialogCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcDialogCallbacks")
            .field("has_display_login", &self.display_login.is_some())
            .field("has_display_question", &self.display_question.is_some())
            .field("has_display_progress", &self.display_progress.is_some())
            .field("has_cancel", &self.cancel.is_some())
            .field("has_update_progress", &self.update_progress.is_some())
            .finish()
    }
}

/// Recorded fallback error message emitted when no error dialog callback is available.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogErrorLog {
    pub title: String,
    pub message: String,
}

#[derive(Default)]
struct InterruptInner {
    interrupted: bool,
    callback: Option<Box<dyn FnOnce() + Send>>,
}

/// Cooperative interrupt token mirroring `vlc_interrupt_t` for `dialog_wait`.
#[derive(Default)]
pub struct VlcInterrupt {
    inner: Mutex<InterruptInner>,
}

impl fmt::Debug for VlcInterrupt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let interrupted = self
            .inner
            .lock()
            .map(|g| g.interrupted)
            .unwrap_or(false);
        f.debug_struct("VlcInterrupt")
            .field("interrupted", &interrupted)
            .finish()
    }
}

impl VlcInterrupt {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Registers an interrupt callback; if already interrupted, runs it immediately.
    pub fn register<F>(&self, cb: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let immediate = {
            let mut inner = self.inner.lock().expect("interrupt mutex poisoned");
            if inner.interrupted {
                Some(Box::new(cb) as Box<dyn FnOnce() + Send>)
            } else {
                inner.callback = Some(Box::new(cb));
                None
            }
        };
        if let Some(f) = immediate {
            f();
        }
    }

    /// Unregisters any pending interrupt callback.
    pub fn unregister(&self) {
        let mut inner = self.inner.lock().expect("interrupt mutex poisoned");
        inner.callback = None;
    }

    /// Marks this interrupt token as triggered and invokes any registered handler.
    pub fn interrupt(&self) {
        let cb = {
            let mut inner = self.inner.lock().expect("interrupt mutex poisoned");
            inner.interrupted = true;
            inner.callback.take()
        };
        if let Some(f) = cb {
            f();
        }
    }

    /// Resets the interrupted state (useful when reusing a token across waits).
    pub fn reset(&self) {
        let mut inner = self.inner.lock().expect("interrupt mutex poisoned");
        inner.interrupted = false;
        inner.callback = None;
    }

    pub fn is_interrupted(&self) -> bool {
        self.inner
            .lock()
            .expect("interrupt mutex poisoned")
            .interrupted
    }
}

struct DialogIdInner {
    dialog_type: DialogType,
    context: Option<Arc<dyn Any + Send + Sync>>,
    /// Logical reference count mirroring `i_refcount` (provider + callbacks = 2).
    refcount: i32,
    callback_completed: bool,
    cancelled: bool,
    answered: bool,
    progress_indeterminate: bool,
    progress_text: Option<String>,
    answer: Option<DialogAnswer>,
}

/// Opaque handle representing a live dialog instance (`struct vlc_dialog_id`).
pub struct VlcDialogId {
    inner: Mutex<DialogIdInner>,
    wait: Condvar,
}

impl fmt::Debug for VlcDialogId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let g = self.inner.lock().expect("dialog id mutex poisoned");
        f.debug_struct("VlcDialogId")
            .field("dialog_type", &g.dialog_type)
            .field("refcount", &g.refcount)
            .field("cancelled", &g.cancelled)
            .field("answered", &g.answered)
            .field("progress_indeterminate", &g.progress_indeterminate)
            .finish()
    }
}

impl VlcDialogId {
    fn new(dialog_type: DialogType) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(DialogIdInner {
                dialog_type,
                context: None,
                refcount: 2, // provider and callbacks
                callback_completed: false,
                cancelled: false,
                answered: false,
                progress_indeterminate: false,
                progress_text: None,
                answer: None,
            }),
            wait: Condvar::new(),
        })
    }

    /// Returns the dialog type of this handle.
    pub fn dialog_type(&self) -> DialogType {
        self.inner
            .lock()
            .expect("dialog id mutex poisoned")
            .dialog_type
    }

    /// Returns the logical reference count (`provider` + `callbacks`).
    pub fn refcount(&self) -> i32 {
        self.inner
            .lock()
            .expect("dialog id mutex poisoned")
            .refcount
    }

    fn release_fields(inner: &mut DialogIdInner) {
        // Mirrors `dialog_id_release`: clears answer credentials and progress text.
        inner.answer = None;
        inner.progress_text = None;
        inner.context = None;
    }

    fn post_answer(&self, answer: Option<DialogAnswer>) -> VlcResult<()> {
        let mut inner = self.inner.lock().expect("dialog id mutex poisoned");
        if inner.callback_completed {
            return Err(VlcError::InvalidArg(
                "dialog id has already been posted or dismissed".to_string(),
            ));
        }
        inner.callback_completed = true;
        match answer {
            None => {
                inner.cancelled = true;
            }
            Some(ans) => {
                inner.answer = Some(ans);
                inner.answered = true;
            }
        }
        inner.refcount -= 1;
        if inner.refcount > 0 {
            self.wait.notify_all();
        } else {
            Self::release_fields(&mut inner);
        }
        Ok(())
    }
}

#[derive(Default)]
struct ProviderState {
    dialogs: Vec<Arc<VlcDialogId>>,
    cbs: VlcDialogCallbacks,
    err_cb: Option<ErrorDialogCb>,
    ext_update_cb: Option<ExtDialogUpdateCb>,
}

/// Dialog provider instance attached to a `libvlc` host (`struct vlc_dialog_provider`).
#[derive(Default)]
pub struct VlcDialogProvider {
    state: Mutex<ProviderState>,
}

impl fmt::Debug for VlcDialogProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let g = self.state.lock().expect("dialog provider mutex poisoned");
        f.debug_struct("VlcDialogProvider")
            .field("active_dialogs", &g.dialogs.len())
            .field("cbs", &g.cbs)
            .field("has_err_cb", &g.err_cb.is_some())
            .field("has_ext_update_cb", &g.ext_update_cb.is_some())
            .finish()
    }
}

impl VlcDialogProvider {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Returns the number of currently tracked dialogs in `dialog_array`.
    pub fn active_dialog_count(&self) -> usize {
        self.state
            .lock()
            .expect("dialog provider mutex poisoned")
            .dialogs
            .len()
    }

    fn cancel_locked(state: &ProviderState, id: &Arc<VlcDialogId>) {
        {
            let mut id_inner = id.inner.lock().expect("dialog id mutex poisoned");
            if id_inner.cancelled || id_inner.answered {
                return;
            }
            id_inner.cancelled = true;
            id.wait.notify_all();
        }
        if let Some(ref cancel_cb) = state.cbs.cancel {
            cancel_cb(id);
        }
    }

    fn add_locked(state: &mut ProviderState, dialog_type: DialogType) -> Arc<VlcDialogId> {
        let id = VlcDialogId::new(dialog_type);
        state.dialogs.push(Arc::clone(&id));
        id
    }

    fn remove_locked(state: &mut ProviderState, id: &Arc<VlcDialogId>) {
        let idx = state
            .dialogs
            .iter()
            .position(|existing| Arc::ptr_eq(existing, id))
            .expect("dialog id not found in provider array");
        state.dialogs.remove(idx);

        let mut id_inner = id.inner.lock().expect("dialog id mutex poisoned");
        id_inner.refcount -= 1;
        if id_inner.refcount == 0 {
            VlcDialogId::release_fields(&mut id_inner);
        }
    }

    fn clear_all_locked(state: &ProviderState) {
        // Snapshot pointers so cancellation callbacks cannot invalidate iteration.
        for id in &state.dialogs {
            Self::cancel_locked(state, id);
        }
    }
}

/// Host representing `libvlc_int_t`'s dialog provider slot.
#[derive(Default, Debug)]
pub struct LibvlcDialogHost {
    provider: Mutex<Option<Arc<VlcDialogProvider>>>,
}

impl LibvlcDialogHost {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn provider(&self) -> Option<Arc<VlcDialogProvider>> {
        self.provider
            .lock()
            .expect("libvlc host mutex poisoned")
            .clone()
    }
}

/// Object context mirroring `vlc_object_t` properties needed by `dialog.c`.
#[derive(Clone)]
pub struct VlcDialogObject {
    host: Arc<LibvlcDialogHost>,
    pub no_interact: bool,
    killed: Arc<AtomicBool>,
    interrupt: Option<Arc<VlcInterrupt>>,
    error_logs: Arc<Mutex<Vec<DialogErrorLog>>>,
}

impl fmt::Debug for VlcDialogObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcDialogObject")
            .field("no_interact", &self.no_interact)
            .field("killed", &self.is_killed())
            .field("has_interrupt", &self.interrupt.is_some())
            .finish()
    }
}

impl VlcDialogObject {
    pub fn new(host: Arc<LibvlcDialogHost>) -> Self {
        Self {
            host,
            no_interact: false,
            killed: Arc::new(AtomicBool::new(false)),
            interrupt: None,
            error_logs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn with_interrupt(mut self, interrupt: Arc<VlcInterrupt>) -> Self {
        self.interrupt = Some(interrupt);
        self
    }

    pub fn set_killed(&self, killed: bool) {
        self.killed.store(killed, Ordering::Release);
    }

    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Acquire)
    }

    /// Returns all fallback error logs emitted when dialogs were unavailable.
    pub fn error_logs(&self) -> Vec<DialogErrorLog> {
        self.error_logs
            .lock()
            .expect("error log mutex poisoned")
            .clone()
    }

    fn record_error_log(&self, title: &str, message: &str) {
        self.error_logs
            .lock()
            .expect("error log mutex poisoned")
            .push(DialogErrorLog {
                title: title.to_string(),
                message: message.to_string(),
            });
    }

    fn get_dialog_provider(&self) -> Arc<VlcDialogProvider> {
        self.host
            .provider()
            .expect("libvlc dialog provider must be initialized")
    }

    fn get_interactive_dialog_provider(&self) -> Option<Arc<VlcDialogProvider>> {
        if self.no_interact || self.is_killed() {
            return None;
        }
        Some(self.get_dialog_provider())
    }
}

/// Initializes the dialog provider on a `LibvlcDialogHost`, mirroring `libvlc_InternalDialogInit`.
pub fn libvlc_InternalDialogInit(host: &LibvlcDialogHost) -> VlcResult<Arc<VlcDialogProvider>> {
    let provider = VlcDialogProvider::new();
    let mut slot = host.provider.lock().expect("libvlc host mutex poisoned");
    *slot = Some(Arc::clone(&provider));
    Ok(provider)
}

/// Cleans up and detaches the dialog provider, mirroring `libvlc_InternalDialogClean`.
pub fn libvlc_InternalDialogClean(host: &LibvlcDialogHost) {
    let provider = {
        let mut slot = host.provider.lock().expect("libvlc host mutex poisoned");
        slot.take()
    };
    let Some(provider) = provider else {
        return;
    };
    let state = provider.state.lock().expect("dialog provider mutex poisoned");
    VlcDialogProvider::clear_all_locked(&state);
}

/// Registers or unregisters dialog UI callbacks, mirroring `vlc_dialog_provider_set_callbacks`.
pub fn vlc_dialog_provider_set_callbacks(
    obj: &VlcDialogObject,
    cbs: Option<VlcDialogCallbacks>,
) {
    let provider = obj.get_dialog_provider();
    let mut state = provider.state.lock().expect("dialog provider mutex poisoned");
    VlcDialogProvider::clear_all_locked(&state);
    state.cbs = cbs.unwrap_or_default();
}

/// Registers or unregisters the error dialog callback, mirroring `vlc_dialog_provider_set_error_callback`.
pub fn vlc_dialog_provider_set_error_callback(
    obj: &VlcDialogObject,
    cb: Option<ErrorDialogCb>,
) {
    let provider = obj.get_dialog_provider();
    let mut state = provider.state.lock().expect("dialog provider mutex poisoned");
    state.err_cb = cb;
}

fn dialog_wait_interrupted(provider: &Arc<VlcDialogProvider>, id: &Arc<VlcDialogId>) {
    {
        let state = provider.state.lock().expect("dialog provider mutex poisoned");
        VlcDialogProvider::cancel_locked(&state, id);
    }
    let _guard = id.inner.lock().expect("dialog id mutex poisoned");
    id.wait.notify_all();
}

fn dialog_wait(
    obj: &VlcDialogObject,
    provider: &Arc<VlcDialogProvider>,
    id: &Arc<VlcDialogId>,
    expected_type: DialogType,
) -> VlcResult<Option<DialogAnswer>> {
    if let Some(ref interrupt) = obj.interrupt {
        let p = Arc::clone(provider);
        let d = Arc::clone(id);
        interrupt.register(move || {
            dialog_wait_interrupted(&p, &d);
        });
    }

    let result = {
        let mut inner = id.inner.lock().expect("dialog id mutex poisoned");
        while !inner.cancelled && !inner.answered {
            inner = id.wait.wait(inner).expect("dialog id condvar poisoned");
        }

        if inner.cancelled {
            Ok(None)
        } else {
            match inner.answer.take() {
                Some(ans) if ans.dialog_type() == expected_type => Ok(Some(ans)),
                _ => Err(VlcError::Generic(
                    "dialog answer type mismatch or missing answer".to_string(),
                )),
            }
        }
    };

    if let Some(ref interrupt) = obj.interrupt {
        interrupt.unregister();
    }

    let mut state = provider.state.lock().expect("dialog provider mutex poisoned");
    VlcDialogProvider::remove_locked(&mut state, id);

    result
}

fn dialog_display_error_str(
    provider: &VlcDialogProvider,
    title: &str,
    text: &str,
) -> VlcResult<()> {
    let state = provider.state.lock().expect("dialog provider mutex poisoned");
    let Some(ref err_cb) = state.err_cb else {
        return Err(VlcError::Generic(
            "no error dialog callback registered".to_string(),
        ));
    };
    err_cb(title, text);
    Ok(())
}

/// Sends an error message (`vlc_dialog_display_error_va` / `vlc_dialog_display_error`).
///
/// Falls back to recording the error on `obj` when interactive dialogs are disabled or
/// no error callback is registered.
pub fn vlc_dialog_display_error_va(
    obj: &VlcDialogObject,
    title: &str,
    args: fmt::Arguments<'_>,
) -> VlcResult<()> {
    let text = args.to_string();
    vlc_dialog_display_error(obj, title, &text)
}

/// Sends an error message (`vlc_dialog_display_error`).
pub fn vlc_dialog_display_error(obj: &VlcDialogObject, title: &str, text: &str) -> VlcResult<()> {
    let res = match obj.get_interactive_dialog_provider() {
        Some(provider) => dialog_display_error_str(&provider, title, text),
        None => Err(VlcError::Generic(
            "interactive dialog provider unavailable".to_string(),
        )),
    };

    if res.is_err() {
        obj.record_error_log(title, text);
    }
    res
}

fn dialog_display_login(
    provider: &VlcDialogProvider,
    default_username: Option<&str>,
    ask_store: bool,
    title: &str,
    text: &str,
) -> VlcResult<Arc<VlcDialogId>> {
    let mut state = provider.state.lock().expect("dialog provider mutex poisoned");
    let Some(display_login) = state.cbs.display_login.clone() else {
        return Err(VlcError::Generic(
            "login dialog callback not registered".to_string(),
        ));
    };
    if state.cbs.cancel.is_none() {
        return Err(VlcError::Generic(
            "cancel dialog callback not registered".to_string(),
        ));
    }

    let id = VlcDialogProvider::add_locked(&mut state, DialogType::Login);
    display_login(&id, title, text, default_username, ask_store);
    Ok(id)
}

/// Requests a username and password (`vlc_dialog_wait_login_va`).
///
/// Returns `Ok(None)` if cancelled/dismissed, `Ok(Some(LoginCredentials))` if answered,
/// or `Err` on error.
pub fn vlc_dialog_wait_login_va(
    obj: &VlcDialogObject,
    ask_store: bool,
    default_username: Option<&str>,
    title: &str,
    args: fmt::Arguments<'_>,
) -> VlcResult<Option<LoginCredentials>> {
    let text = args.to_string();
    vlc_dialog_wait_login(obj, ask_store, default_username, title, &text)
}

/// Requests a username and password (`vlc_dialog_wait_login`).
pub fn vlc_dialog_wait_login(
    obj: &VlcDialogObject,
    ask_store: bool,
    default_username: Option<&str>,
    title: &str,
    text: &str,
) -> VlcResult<Option<LoginCredentials>> {
    let Some(provider) = obj.get_interactive_dialog_provider() else {
        return Err(VlcError::Generic(
            "interactive dialog provider unavailable".to_string(),
        ));
    };

    let id = dialog_display_login(&provider, default_username, ask_store, title, text)?;
    match dialog_wait(obj, &provider, &id, DialogType::Login)? {
        None => Ok(None),
        Some(DialogAnswer::Login(mut creds)) => {
            if !ask_store {
                creds.store = false;
            }
            Ok(Some(creds))
        }
        Some(_) => Err(VlcError::Generic("unexpected login answer type".to_string())),
    }
}

fn dialog_display_question(
    provider: &VlcDialogProvider,
    question_type: VlcDialogQuestionType,
    cancel: &str,
    action1: Option<&str>,
    action2: Option<&str>,
    title: &str,
    text: &str,
) -> VlcResult<Arc<VlcDialogId>> {
    let mut state = provider.state.lock().expect("dialog provider mutex poisoned");
    let Some(display_question) = state.cbs.display_question.clone() else {
        return Err(VlcError::Generic(
            "question dialog callback not registered".to_string(),
        ));
    };
    if state.cbs.cancel.is_none() {
        return Err(VlcError::Generic(
            "cancel dialog callback not registered".to_string(),
        ));
    }

    let id = VlcDialogProvider::add_locked(&mut state, DialogType::Question);
    display_question(&id, title, text, question_type, cancel, action1, action2);
    Ok(id)
}

/// Asks a question (`vlc_dialog_wait_question_va`).
///
/// Returns `Ok(None)` if cancelled, `Ok(Some(1))` for `action1`, `Ok(Some(2))` for `action2`,
/// or `Err` on error (including invalid action values other than `1` or `2`).
pub fn vlc_dialog_wait_question_va(
    obj: &VlcDialogObject,
    question_type: VlcDialogQuestionType,
    cancel: &str,
    action1: Option<&str>,
    action2: Option<&str>,
    title: &str,
    args: fmt::Arguments<'_>,
) -> VlcResult<Option<i32>> {
    let text = args.to_string();
    vlc_dialog_wait_question(obj, question_type, cancel, action1, action2, title, &text)
}

/// Asks a question (`vlc_dialog_wait_question`).
pub fn vlc_dialog_wait_question(
    obj: &VlcDialogObject,
    question_type: VlcDialogQuestionType,
    cancel: &str,
    action1: Option<&str>,
    action2: Option<&str>,
    title: &str,
    text: &str,
) -> VlcResult<Option<i32>> {
    let Some(provider) = obj.get_interactive_dialog_provider() else {
        return Err(VlcError::Generic(
            "interactive dialog provider unavailable".to_string(),
        ));
    };

    let id =
        dialog_display_question(&provider, question_type, cancel, action1, action2, title, text)?;
    match dialog_wait(obj, &provider, &id, DialogType::Question)? {
        None => Ok(None),
        Some(DialogAnswer::Question { action }) => {
            if action != 1 && action != 2 {
                return Err(VlcError::Generic(format!(
                    "invalid question action {action}; expected 1 or 2"
                )));
            }
            Ok(Some(action))
        }
        Some(_) => Err(VlcError::Generic(
            "unexpected question answer type".to_string(),
        )),
    }
}

fn display_progress(
    provider: &VlcDialogProvider,
    indeterminate: bool,
    position: f32,
    cancel: Option<&str>,
    title: &str,
    text: &str,
) -> VlcResult<Arc<VlcDialogId>> {
    let mut state = provider.state.lock().expect("dialog provider mutex poisoned");
    let Some(display_progress_cb) = state.cbs.display_progress.clone() else {
        return Err(VlcError::Generic(
            "progress dialog callback not registered".to_string(),
        ));
    };
    if state.cbs.update_progress.is_none() || state.cbs.cancel.is_none() {
        return Err(VlcError::Generic(
            "progress update/cancel callbacks not registered".to_string(),
        ));
    }

    let id = VlcDialogProvider::add_locked(&mut state, DialogType::Progress);
    {
        let mut id_inner = id.inner.lock().expect("dialog id mutex poisoned");
        id_inner.progress_indeterminate = indeterminate;
        id_inner.progress_text = Some(text.to_string());
    }
    display_progress_cb(&id, title, text, indeterminate, position, cancel);
    Ok(id)
}

/// Displays a progress dialog (`vlc_dialog_display_progress_va`).
pub fn vlc_dialog_display_progress_va(
    obj: &VlcDialogObject,
    indeterminate: bool,
    position: f32,
    cancel: Option<&str>,
    title: &str,
    args: fmt::Arguments<'_>,
) -> Option<Arc<VlcDialogId>> {
    let text = args.to_string();
    vlc_dialog_display_progress(obj, indeterminate, position, cancel, title, &text)
}

/// Displays a progress dialog (`vlc_dialog_display_progress`).
pub fn vlc_dialog_display_progress(
    obj: &VlcDialogObject,
    indeterminate: bool,
    position: f32,
    cancel: Option<&str>,
    title: &str,
    text: &str,
) -> Option<Arc<VlcDialogId>> {
    let provider = obj.get_interactive_dialog_provider()?;
    display_progress(&provider, indeterminate, position, cancel, title, text).ok()
}

fn dialog_update_progress_inner(
    obj: &VlcDialogObject,
    id: &Arc<VlcDialogId>,
    mut value: f32,
    new_text: Option<String>,
) -> VlcResult<()> {
    let provider = obj.get_dialog_provider();
    let state = provider.state.lock().expect("dialog provider mutex poisoned");
    let Some(ref update_cb) = state.cbs.update_progress else {
        return Err(VlcError::Generic(
            "progress update callback not registered".to_string(),
        ));
    };
    if vlc_dialog_is_cancelled(obj, id) {
        return Err(VlcError::Generic("dialog has been cancelled".to_string()));
    }

    let current_text = {
        let mut id_inner = id.inner.lock().expect("dialog id mutex poisoned");
        if id_inner.progress_indeterminate {
            value = 0.0;
        }
        if let Some(txt) = new_text {
            id_inner.progress_text = Some(txt);
        }
        id_inner.progress_text.clone().unwrap_or_default()
    };

    update_cb(id, value, &current_text);
    Ok(())
}

/// Updates the position of a progress dialog (`vlc_dialog_update_progress`).
pub fn vlc_dialog_update_progress(
    obj: &VlcDialogObject,
    id: &Arc<VlcDialogId>,
    value: f32,
) -> VlcResult<()> {
    dialog_update_progress_inner(obj, id, value, None)
}

/// Updates the position and text of a progress dialog (`vlc_dialog_update_progress_text_va`).
pub fn vlc_dialog_update_progress_text_va(
    obj: &VlcDialogObject,
    id: &Arc<VlcDialogId>,
    value: f32,
    args: fmt::Arguments<'_>,
) -> VlcResult<()> {
    dialog_update_progress_inner(obj, id, value, Some(args.to_string()))
}

/// Updates the position and text of a progress dialog (`vlc_dialog_update_progress_text`).
pub fn vlc_dialog_update_progress_text(
    obj: &VlcDialogObject,
    id: &Arc<VlcDialogId>,
    value: f32,
    text: &str,
) -> VlcResult<()> {
    dialog_update_progress_inner(obj, id, value, Some(text.to_string()))
}

/// Releases a progress dialog id and cancels it (`vlc_dialog_release`).
pub fn vlc_dialog_release(obj: &VlcDialogObject, id: &Arc<VlcDialogId>) {
    let provider = obj.get_dialog_provider();
    let mut state = provider.state.lock().expect("dialog provider mutex poisoned");
    VlcDialogProvider::cancel_locked(&state, id);
    VlcDialogProvider::remove_locked(&mut state, id);
}

/// Returns `true` if the dialog has been cancelled (`vlc_dialog_is_cancelled`).
pub fn vlc_dialog_is_cancelled(_obj: &VlcDialogObject, id: &VlcDialogId) -> bool {
    id.inner
        .lock()
        .expect("dialog id mutex poisoned")
        .cancelled
}

/// Associates an opaque context with a dialog id (`vlc_dialog_id_set_context`).
pub fn vlc_dialog_id_set_context(
    id: &VlcDialogId,
    context: Option<Arc<dyn Any + Send + Sync>>,
) {
    let mut inner = id.inner.lock().expect("dialog id mutex poisoned");
    inner.context = context;
}

/// Retrieves the opaque context associated with a dialog id (`vlc_dialog_id_get_context`).
pub fn vlc_dialog_id_get_context(id: &VlcDialogId) -> Option<Arc<dyn Any + Send + Sync>> {
    id.inner
        .lock()
        .expect("dialog id mutex poisoned")
        .context
        .clone()
}

/// Typed convenience wrapper around `vlc_dialog_id_get_context`.
pub fn vlc_dialog_id_get_context_as<T: Any + Send + Sync>(id: &VlcDialogId) -> Option<Arc<T>> {
    vlc_dialog_id_get_context(id).and_then(|ctx| ctx.downcast::<T>().ok())
}

/// Posts a login answer (`vlc_dialog_id_post_login`).
pub fn vlc_dialog_id_post_login(
    id: &VlcDialogId,
    username: &str,
    password: &str,
    store: bool,
) -> VlcResult<()> {
    id.post_answer(Some(DialogAnswer::Login(LoginCredentials {
        username: username.to_string(),
        password: password.to_string(),
        store,
    })))
}

/// Posts a question action (`vlc_dialog_id_post_action`).
pub fn vlc_dialog_id_post_action(id: &VlcDialogId, action: i32) -> VlcResult<()> {
    id.post_answer(Some(DialogAnswer::Question { action }))
}

/// Dismisses/cancels a dialog (`vlc_dialog_id_dismiss`).
pub fn vlc_dialog_id_dismiss(id: &VlcDialogId) -> VlcResult<()> {
    id.post_answer(None)
}

/// Registers or unregisters an extension dialog update callback (`vlc_dialog_provider_set_ext_callback`).
pub fn vlc_dialog_provider_set_ext_callback(
    obj: &VlcDialogObject,
    cb: Option<ExtDialogUpdateCb>,
) {
    let provider = obj.get_dialog_provider();
    let mut state = provider.state.lock().expect("dialog provider mutex poisoned");
    state.ext_update_cb = cb;
}

/// Triggers an extension dialog update (`vlc_ext_dialog_update`).
pub fn vlc_ext_dialog_update(
    obj: &VlcDialogObject,
    ext_dialog: &mut ExtensionDialog,
) -> VlcResult<()> {
    let provider = obj.get_dialog_provider();
    let state = provider.state.lock().expect("dialog provider mutex poisoned");
    let Some(ref cb) = state.ext_update_cb else {
        return Err(VlcError::Generic(
            "extension dialog update callback not registered".to_string(),
        ));
    };
    cb(ext_dialog);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn make_host_and_obj() -> (Arc<LibvlcDialogHost>, Arc<VlcDialogProvider>, VlcDialogObject) {
        let host = LibvlcDialogHost::new();
        let provider = libvlc_InternalDialogInit(&host).expect("init dialog provider");
        let obj = VlcDialogObject::new(Arc::clone(&host));
        (host, provider, obj)
    }

    #[test]
    fn error_dialog_callback_and_non_interactive_fallback() {
        let (host, _provider, mut obj) = make_host_and_obj();

        // No callback registered: logs error and returns Err.
        assert!(vlc_dialog_display_error(&obj, "Disk Full", "No space left").is_err());
        assert_eq!(
            obj.error_logs(),
            vec![DialogErrorLog {
                title: "Disk Full".to_string(),
                message: "No space left".to_string(),
            }]
        );

        // Register error callback: routes to callback without adding to fallback logs.
        let captured = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
        let captured_clone = Arc::clone(&captured);
        vlc_dialog_provider_set_error_callback(
            &obj,
            Some(Arc::new(move |title, msg| {
                captured_clone
                    .lock()
                    .unwrap()
                    .push((title.to_string(), msg.to_string()));
            })),
        );
        assert!(vlc_dialog_display_error_va(
            &obj,
            "Codec Error",
            format_args!("code {}", 42)
        )
        .is_ok());
        assert_eq!(
            *captured.lock().unwrap(),
            vec![("Codec Error".to_string(), "code 42".to_string())]
        );
        assert_eq!(obj.error_logs().len(), 1);

        // `no_interact` and `killed` skip provider and fall back to object error log.
        obj.no_interact = true;
        assert!(vlc_dialog_display_error(&obj, "Muted", "suppressed").is_err());
        assert_eq!(obj.error_logs().len(), 2);

        obj.no_interact = false;
        obj.set_killed(true);
        assert!(vlc_dialog_display_error(&obj, "Killed", "shutting down").is_err());
        assert_eq!(obj.error_logs().len(), 3);

        libvlc_InternalDialogClean(&host);
        libvlc_InternalDialogClean(&host); // idempotent
        assert!(host.provider().is_none());
    }

    #[test]
    fn login_dialog_answer_dismiss_and_context() {
        let (_host, provider, obj) = make_host_and_obj();

        // Missing cancel callback must fail.
        vlc_dialog_provider_set_callbacks(
            &obj,
            Some(VlcDialogCallbacks {
                display_login: Some(Arc::new(|id, _, _, _, _| {
                    let _ = vlc_dialog_id_dismiss(id);
                })),
                ..Default::default()
            }),
        );
        assert!(vlc_dialog_wait_login(&obj, true, None, "Auth", "Login").is_err());

        // Full login flow with synchronous post and opaque context.
        let dismiss_next = Arc::new(AtomicBool::new(false));
        let dismiss_flag = Arc::clone(&dismiss_next);
        vlc_dialog_provider_set_callbacks(
            &obj,
            Some(VlcDialogCallbacks {
                display_login: Some(Arc::new(move |id, title, text, default_user, ask_store| {
                    assert_eq!(title, "SMB Auth");
                    assert_eq!(text, "Enter credentials");
                    assert_eq!(default_user, Some("guest"));
                    assert!(ask_store);
                    vlc_dialog_id_set_context(id, Some(Arc::new(1234_u32)));
                    assert_eq!(
                        vlc_dialog_id_get_context_as::<u32>(id).as_deref(),
                        Some(&1234_u32)
                    );
                    if dismiss_flag.load(Ordering::Acquire) {
                        vlc_dialog_id_dismiss(id).unwrap();
                    } else {
                        vlc_dialog_id_post_login(id, "alice", "s3cr3t", true).unwrap();
                    }
                })),
                cancel: Some(Arc::new(|id| {
                    let _ = vlc_dialog_id_dismiss(id);
                })),
                ..Default::default()
            }),
        );

        let creds = vlc_dialog_wait_login(&obj, true, Some("guest"), "SMB Auth", "Enter credentials")
            .expect("wait_login should succeed")
            .expect("login should not be cancelled");
        assert_eq!(
            creds,
            LoginCredentials {
                username: "alice".to_string(),
                password: "s3cr3t".to_string(),
                store: true,
            }
        );
        assert_eq!(provider.active_dialog_count(), 0);

        dismiss_next.store(true, Ordering::Release);
        let cancelled =
            vlc_dialog_wait_login(&obj, true, Some("guest"), "SMB Auth", "Enter credentials")
                .expect("cancelled login returns Ok(None)");
        assert!(cancelled.is_none());
        assert_eq!(provider.active_dialog_count(), 0);
    }

    #[test]
    fn question_dialog_actions_and_invalid_action_guard() {
        let (_host, provider, obj) = make_host_and_obj();
        let next_action = Arc::new(Mutex::new(Some(1_i32)));
        let action_ref = Arc::clone(&next_action);

        vlc_dialog_provider_set_callbacks(
            &obj,
            Some(VlcDialogCallbacks {
                display_question: Some(Arc::new(
                    move |id, _title, _text, qtype, cancel, a1, a2| {
                        assert_eq!(qtype, VlcDialogQuestionType::Warning);
                        assert_eq!(cancel, "Cancel");
                        assert_eq!(a1, Some("Keep"));
                        assert_eq!(a2, Some("Replace"));
                        match *action_ref.lock().unwrap() {
                            Some(act) => vlc_dialog_id_post_action(id, act).unwrap(),
                            None => vlc_dialog_id_dismiss(id).unwrap(),
                        }
                    },
                )),
                cancel: Some(Arc::new(|id| {
                    let _ = vlc_dialog_id_dismiss(id);
                })),
                ..Default::default()
            }),
        );

        assert_eq!(
            vlc_dialog_wait_question(
                &obj,
                VlcDialogQuestionType::Warning,
                "Cancel",
                Some("Keep"),
                Some("Replace"),
                "Overwrite?",
                "File exists",
            )
            .unwrap(),
            Some(1)
        );

        *next_action.lock().unwrap() = Some(2);
        assert_eq!(
            vlc_dialog_wait_question(
                &obj,
                VlcDialogQuestionType::Warning,
                "Cancel",
                Some("Keep"),
                Some("Replace"),
                "Overwrite?",
                "File exists",
            )
            .unwrap(),
            Some(2)
        );

        *next_action.lock().unwrap() = None;
        assert_eq!(
            vlc_dialog_wait_question(
                &obj,
                VlcDialogQuestionType::Warning,
                "Cancel",
                Some("Keep"),
                Some("Replace"),
                "Overwrite?",
                "File exists",
            )
            .unwrap(),
            None
        );

        // Actions outside {1, 2} must return an error.
        *next_action.lock().unwrap() = Some(99);
        assert!(vlc_dialog_wait_question(
            &obj,
            VlcDialogQuestionType::Warning,
            "Cancel",
            Some("Keep"),
            Some("Replace"),
            "Overwrite?",
            "File exists",
        )
        .is_err());
        assert_eq!(provider.active_dialog_count(), 0);
    }

    #[test]
    fn progress_dialog_indeterminate_clamp_and_release() {
        let (_host, provider, obj) = make_host_and_obj();
        let updates = Arc::new(Mutex::new(Vec::<(f32, String)>::new()));
        let updates_ref = Arc::clone(&updates);
        let cancel_count = Arc::new(AtomicUsize::new(0));
        let cancel_ref = Arc::clone(&cancel_count);

        vlc_dialog_provider_set_callbacks(
            &obj,
            Some(VlcDialogCallbacks {
                display_progress: Some(Arc::new(|_id, _t, _txt, _indet, _pos, _c| {})),
                update_progress: Some(Arc::new(move |_id, pos, txt| {
                    updates_ref.lock().unwrap().push((pos, txt.to_string()));
                })),
                cancel: Some(Arc::new(move |id| {
                    cancel_ref.fetch_add(1, Ordering::AcqRel);
                    let _ = vlc_dialog_id_dismiss(id);
                })),
                ..Default::default()
            }),
        );

        let id = vlc_dialog_display_progress(&obj, true, 0.0, Some("Stop"), "Indexing", "Scanning")
            .expect("progress dialog created");
        assert_eq!(provider.active_dialog_count(), 1);
        assert!(!vlc_dialog_is_cancelled(&obj, &id));

        // Indeterminate progress forces position to 0.0 and preserves initial text.
        vlc_dialog_update_progress(&obj, &id, 0.75).unwrap();
        vlc_dialog_update_progress_text_va(&obj, &id, 0.9, format_args!("Step {}", 2)).unwrap();
        assert_eq!(
            *updates.lock().unwrap(),
            vec![
                (0.0, "Scanning".to_string()),
                (0.0, "Step 2".to_string()),
            ]
        );

        vlc_dialog_release(&obj, &id);
        assert!(vlc_dialog_is_cancelled(&obj, &id));
        assert_eq!(cancel_count.load(Ordering::Acquire), 1);
        assert_eq!(provider.active_dialog_count(), 0);
        // Updating after cancellation must fail.
        assert!(vlc_dialog_update_progress(&obj, &id, 1.0).is_err());
    }

    #[test]
    fn interrupt_cancels_wait_and_ext_callback_updates_dialog() {
        let (_host, provider, obj) = make_host_and_obj();
        let interrupt = VlcInterrupt::new();
        let obj = obj.with_interrupt(Arc::clone(&interrupt));
        let cancel_hits = Arc::new(AtomicUsize::new(0));
        let cancel_ref = Arc::clone(&cancel_hits);

        vlc_dialog_provider_set_callbacks(
            &obj,
            Some(VlcDialogCallbacks {
                display_question: Some(Arc::new(|_id, _, _, _, _, _, _| {
                    // Intentionally leave unanswered; interrupt will cancel it.
                })),
                cancel: Some(Arc::new(move |id| {
                    cancel_ref.fetch_add(1, Ordering::AcqRel);
                    let _ = vlc_dialog_id_dismiss(id);
                })),
                ..Default::default()
            }),
        );

        // Pre-trigger interrupt so `dialog_wait` cancels immediately upon registering.
        interrupt.interrupt();
        let outcome = vlc_dialog_wait_question(
            &obj,
            VlcDialogQuestionType::Critical,
            "Abort",
            Some("Retry"),
            None,
            "Network",
            "Timed out",
        )
        .expect("interrupted wait returns Ok(None)");
        assert!(outcome.is_none());
        assert_eq!(cancel_hits.load(Ordering::Acquire), 1);
        assert_eq!(provider.active_dialog_count(), 0);

        // Extension dialog update callback lifecycle.
        let mut ext = ExtensionDialog {
            title: "Lua Ext".to_string(),
            visible: false,
            opaque_tag: 7,
        };
        assert!(vlc_ext_dialog_update(&obj, &mut ext).is_err());

        vlc_dialog_provider_set_ext_callback(
            &obj,
            Some(Arc::new(|d| {
                d.visible = true;
                d.opaque_tag += 1;
            })),
        );
        vlc_ext_dialog_update(&obj, &mut ext).unwrap();
        assert!(ext.visible);
        assert_eq!(ext.opaque_tag, 8);
    }
}
