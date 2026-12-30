//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/test_vlc_dialog_model.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/tests/test_vlc_dialog_model.cpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides a self-contained safe Rust implementation of the Qt dialog model
//! test harness (`TestVLCDialogModel`), including `VLCDialogModel`, `VLCDialog`,
//! `DialogId`, `SignalSpy`, `VLCTestingEnv`, and the synchronous/asynchronous
//! `vlc_dialog_*` test flows (login, question, progress, late provider binding,
//! model destruction while blocked, and same-thread dispatch with/without a
//! provider).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Standard VLC success return code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC generic error return code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Default bounded timeout used for deterministic condition waits (`500 ms`).
const DEFAULT_WAIT_TIMEOUT: Duration = Duration::from_millis(500);

/// User reply action simulated in `TestVLCDialogModel` (`TestVLCDialogModel::UserAnswer`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UserAnswer {
    Dismiss,
    PostLogin,
    PostAction1,
    PostAction2,
}

/// Question severity classification (`VLCDialog::QuestionType` / `vlc_dialog_question_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QuestionType {
    #[default]
    Normal = 0,
    Warning = 1,
    Critical = 2,
}

/// Opaque dialog identifier wrapper (`DialogId` / `vlc_dialog_id *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DialogId(pub u64);

impl DialogId {
    /// Sentinel invalid dialog identifier (`nullptr`).
    pub const INVALID: Self = Self(0);

    /// Returns `true` when this identifier represents an active dialog.
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Internal dialog kind tracked by the stub VLC dialog registry.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum DialogKind {
    Login,
    Question,
    Progress,
}

/// Reply payload posted by `VLCDialog` back to a waiting `vlc_dialog_*` call.
#[derive(Debug, Clone, Eq, PartialEq)]
enum DialogReplyPayload {
    Dismissed,
    Login {
        username: String,
        password: String,
        store: bool,
    },
    Action(i32),
    InvalidReplyType,
}

/// Per-dialog synchronization entry managed by `VlcIntf`.
struct DialogEntry {
    kind: DialogKind,
    reply: Mutex<Option<DialogReplyPayload>>,
    reply_cond: Condvar,
    cancelled: Mutex<bool>,
}

impl DialogEntry {
    fn new(kind: DialogKind) -> Self {
        Self {
            kind,
            reply: Mutex::new(None),
            reply_cond: Condvar::new(),
            cancelled: Mutex::new(false),
        }
    }

    fn set_reply(&self, payload: DialogReplyPayload) {
        let mut guard = self.reply.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(payload);
            self.reply_cond.notify_all();
        }
    }

    fn wait_reply(&self, timeout: Duration) -> VlcResult<DialogReplyPayload> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.reply.lock().unwrap_or_else(|e| e.into_inner());
        while guard.is_none() {
            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let (next_guard, wait_res) = self
                .reply_cond
                .wait_timeout(guard, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() && guard.is_none() {
                return Err(VlcError::Timeout);
            }
        }
        guard.clone().ok_or(VlcError::Timeout)
    }
}

/// Result returned by `vlc_dialog_wait_login`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LoginReply {
    /// `1` on login, `0` on dismiss, `< 0` (`VLC_EGENERIC`) on invalid reply/error.
    pub status: i32,
    pub username: Option<String>,
    pub password: Option<String>,
    pub store: bool,
}

/// Captured `VLCDialog::login` signal payload.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LoginSignal {
    pub dialog_id: DialogId,
    pub title: String,
    pub text: String,
    pub default_username: String,
    pub ask_store: bool,
}

/// Captured `VLCDialog::question` signal payload.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuestionSignal {
    pub dialog_id: DialogId,
    pub title: String,
    pub text: String,
    pub question_type: QuestionType,
    pub cancel: String,
    pub action1: String,
    pub action2: String,
}

/// Captured `VLCDialog::progress` signal payload.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressSignal {
    pub dialog_id: DialogId,
    pub title: String,
    pub text: String,
    pub indeterminate: bool,
    pub position: f32,
    pub cancel: String,
}

/// Captured `VLCDialog::progressUpdated` signal payload.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressUpdatedSignal {
    pub dialog_id: DialogId,
    pub value: f32,
    pub text: String,
}

/// Lightweight signal spy mirroring Qt's `QSignalSpy`.
#[derive(Debug, Default)]
pub struct SignalSpy<T> {
    events: Mutex<Vec<T>>,
}

impl<T: Clone> SignalSpy<T> {
    pub fn new() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
        }
    }

    pub fn record(&self, event: T) {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(event);
    }

    pub fn count(&self) -> usize {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn events(&self) -> Vec<T> {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn clear(&self) {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

type LoginHandler = Arc<dyn Fn(&VlcDialog, &LoginSignal) + Send + Sync>;
type QuestionHandler = Arc<dyn Fn(&VlcDialog, &QuestionSignal) + Send + Sync>;
type ProgressHandler = Arc<dyn Fn(&VlcDialog, &ProgressSignal) + Send + Sync>;
type ProgressUpdatedHandler = Arc<dyn Fn(&VlcDialog, &ProgressUpdatedSignal) + Send + Sync>;
type CancelledHandler = Arc<dyn Fn(&VlcDialog, DialogId) + Send + Sync>;

#[derive(Default)]
struct VlcDialogHandlers {
    on_login: Option<LoginHandler>,
    on_question: Option<QuestionHandler>,
    on_progress: Option<ProgressHandler>,
    on_progress_updated: Option<ProgressUpdatedHandler>,
    on_cancelled: Option<CancelledHandler>,
}

/// Exposes `vlc_dialog` events and allows UI handlers to post replies (`VLCDialog`).
pub struct VlcDialog {
    intf: Arc<VlcIntf>,
    handlers: Mutex<VlcDialogHandlers>,
    pub login_spy: SignalSpy<LoginSignal>,
    pub question_spy: SignalSpy<QuestionSignal>,
    pub progress_spy: SignalSpy<ProgressSignal>,
    pub progress_updated_spy: SignalSpy<ProgressUpdatedSignal>,
    pub cancelled_spy: SignalSpy<DialogId>,
}

impl VlcDialog {
    /// Creates a new `VLCDialog` bound to `intf`.
    pub fn new(intf: Arc<VlcIntf>) -> Arc<Self> {
        Arc::new(Self {
            intf,
            handlers: Mutex::new(VlcDialogHandlers::default()),
            login_spy: SignalSpy::new(),
            question_spy: SignalSpy::new(),
            progress_spy: SignalSpy::new(),
            progress_updated_spy: SignalSpy::new(),
            cancelled_spy: SignalSpy::new(),
        })
    }

    pub fn connect_login<F>(&self, handler: F)
    where
        F: Fn(&VlcDialog, &LoginSignal) + Send + Sync + 'static,
    {
        let mut guard = self.handlers.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_login = Some(Arc::new(handler));
    }

    pub fn connect_question<F>(&self, handler: F)
    where
        F: Fn(&VlcDialog, &QuestionSignal) + Send + Sync + 'static,
    {
        let mut guard = self.handlers.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_question = Some(Arc::new(handler));
    }

    pub fn connect_progress<F>(&self, handler: F)
    where
        F: Fn(&VlcDialog, &ProgressSignal) + Send + Sync + 'static,
    {
        let mut guard = self.handlers.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_progress = Some(Arc::new(handler));
    }

    pub fn connect_progress_updated<F>(&self, handler: F)
    where
        F: Fn(&VlcDialog, &ProgressUpdatedSignal) + Send + Sync + 'static,
    {
        let mut guard = self.handlers.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_progress_updated = Some(Arc::new(handler));
    }

    pub fn connect_cancelled<F>(&self, handler: F)
    where
        F: Fn(&VlcDialog, DialogId) + Send + Sync + 'static,
    {
        let mut guard = self.handlers.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_cancelled = Some(Arc::new(handler));
    }

    /// Posts login credentials (`VLCDialog::post_login` -> `vlc_dialog_id_post_login`).
    pub fn post_login(
        &self,
        dialog_id: DialogId,
        username: impl Into<String>,
        password: impl Into<String>,
        store: bool,
    ) {
        self.intf
            .post_login(dialog_id, username.into(), password.into(), store);
    }

    /// Posts question action 1 (`VLCDialog::post_action1` -> `vlc_dialog_id_post_action(id, 1)`).
    pub fn post_action1(&self, dialog_id: DialogId) {
        self.intf.post_action(dialog_id, 1);
    }

    /// Posts question action 2 (`VLCDialog::post_action2` -> `vlc_dialog_id_post_action(id, 2)`).
    pub fn post_action2(&self, dialog_id: DialogId) {
        self.intf.post_action(dialog_id, 2);
    }

    /// Dismisses an active dialog (`VLCDialog::dismiss` -> `vlc_dialog_id_dismiss`).
    pub fn dismiss(&self, dialog_id: DialogId) {
        self.intf.dismiss(dialog_id);
    }

    fn emit_login(&self, sig: LoginSignal) {
        self.login_spy.record(sig.clone());
        let handler = self
            .handlers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .on_login
            .clone();
        if let Some(cb) = handler {
            cb(self, &sig);
        }
    }

    fn emit_question(&self, sig: QuestionSignal) {
        self.question_spy.record(sig.clone());
        let handler = self
            .handlers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .on_question
            .clone();
        if let Some(cb) = handler {
            cb(self, &sig);
        }
    }

    fn emit_progress(&self, sig: ProgressSignal) {
        self.progress_spy.record(sig.clone());
        let handler = self
            .handlers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .on_progress
            .clone();
        if let Some(cb) = handler {
            cb(self, &sig);
        }
    }

    fn emit_progress_updated(&self, sig: ProgressUpdatedSignal) {
        self.progress_updated_spy.record(sig.clone());
        let handler = self
            .handlers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .on_progress_updated
            .clone();
        if let Some(cb) = handler {
            cb(self, &sig);
        }
    }

    fn emit_cancelled(&self, dialog_id: DialogId) {
        self.cancelled_spy.record(dialog_id);
        let handler = self
            .handlers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .on_cancelled
            .clone();
        if let Some(cb) = handler {
            cb(self, dialog_id);
        }
    }
}

struct DialogModelState {
    provider: Option<Arc<VlcDialog>>,
    pending_dialog: usize,
    waiting_for_provider: usize,
    shutting_down: bool,
}

/// Bridges `vlc_dialog` callbacks to a `VlcDialog` provider (`VLCDialogModel`).
pub struct VlcDialogModel {
    intf: Arc<VlcIntf>,
    owner_thread: ThreadId,
    state: Mutex<DialogModelState>,
    provider_wait: Condvar,
    pending_dialog_cond: Condvar,
    waiter_entered_cond: Condvar,
}

impl VlcDialogModel {
    /// Creates and registers the singleton `VLCDialogModel` on `intf`.
    pub fn create_instance(intf: &Arc<VlcIntf>) -> Arc<Self> {
        let model = Arc::new(Self {
            intf: Arc::clone(intf),
            owner_thread: thread::current().id(),
            state: Mutex::new(DialogModelState {
                provider: None,
                pending_dialog: 0,
                waiting_for_provider: 0,
                shutting_down: false,
            }),
            provider_wait: Condvar::new(),
            pending_dialog_cond: Condvar::new(),
            waiter_entered_cond: Condvar::new(),
        });
        intf.set_dialog_model(Some(Arc::clone(&model)));
        model
    }

    /// Returns the currently active `VLCDialogModel` on `intf`, if any.
    pub fn get_instance(intf: &Arc<VlcIntf>) -> Option<Arc<Self>> {
        intf.get_dialog_model()
    }

    /// Shuts down and unregisters the active `VLCDialogModel` (`VLCDialogModel::killInstance`).
    pub fn kill_instance(intf: &Arc<VlcIntf>) {
        let Some(model) = intf.take_dialog_model() else {
            return;
        };
        model.shutdown();
    }

    /// Returns the currently bound `VLCDialog` provider, if any.
    pub fn provider(&self) -> Option<Arc<VlcDialog>> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .provider
            .clone()
    }

    /// Sets or clears the `VLCDialog` provider (`VLCDialogModel::setProvider`).
    pub fn set_provider(&self, provider: Option<Arc<VlcDialog>>) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let same = match (&guard.provider, &provider) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        guard.provider = provider;
        self.provider_wait.notify_all();
    }

    /// Waits deterministically until at least `count` threads are waiting for a provider.
    pub fn wait_for_pending_provider_waiters(&self, count: usize, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while guard.waiting_for_provider < count && !guard.shutting_down {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (next_guard, wait_res) = self
                .waiter_entered_cond
                .wait_timeout(guard, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() && guard.waiting_for_provider < count {
                return false;
            }
        }
        guard.waiting_for_provider >= count
    }

    /// Executes `callback` once a provider is available, matching `VLCDialogModel::dialogCallback`.
    pub fn dialog_callback<F>(&self, dialog_id: DialogId, callback: F)
    where
        F: FnOnce(&VlcDialog),
    {
        let provider_opt: Option<Arc<VlcDialog>> = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.pending_dialog += 1;

            // Dialogs are synchronous calls; if spawned from the owner thread with no
            // provider, we cannot block waiting for set_provider without deadlocking.
            if thread::current().id() == self.owner_thread && guard.provider.is_none() {
                self.intf.dismiss(dialog_id);
                guard.pending_dialog -= 1;
                self.pending_dialog_cond.notify_one();
                return;
            }

            let deadline = Instant::now() + DEFAULT_WAIT_TIMEOUT;
            if guard.provider.is_none() && !guard.shutting_down {
                guard.waiting_for_provider += 1;
                self.waiter_entered_cond.notify_all();
                while guard.provider.is_none() && !guard.shutting_down {
                    let now = Instant::now();
                    if now >= deadline {
                        break;
                    }
                    let (next_guard, wait_res) = self
                        .provider_wait
                        .wait_timeout(guard, deadline - now)
                        .unwrap_or_else(|e| e.into_inner());
                    guard = next_guard;
                    if wait_res.timed_out() {
                        break;
                    }
                }
                guard.waiting_for_provider -= 1;
            }

            if guard.shutting_down || guard.provider.is_none() {
                self.intf.dismiss(dialog_id);
                guard.pending_dialog -= 1;
                self.pending_dialog_cond.notify_one();
                return;
            }

            guard.provider.clone()
        };

        if let Some(provider) = provider_opt {
            callback(&provider);
        }

        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.pending_dialog -= 1;
        self.pending_dialog_cond.notify_one();
    }

    fn shutdown(&self) {
        let deadline = Instant::now() + DEFAULT_WAIT_TIMEOUT;
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.shutting_down = true;
        self.provider_wait.notify_all();
        self.waiter_entered_cond.notify_all();

        while guard.pending_dialog > 0 {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let (next_guard, wait_res) = self
                .pending_dialog_cond
                .wait_timeout(guard, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() {
                break;
            }
        }
    }
}

/// Stubbed Qt/VLC interface context (`qt_intf_t`).
pub struct VlcIntf {
    next_dialog_id: AtomicU64,
    dialogs: Mutex<HashMap<DialogId, Arc<DialogEntry>>>,
    dialog_model: Mutex<Option<Arc<VlcDialogModel>>>,
}

impl Default for VlcIntf {
    fn default() -> Self {
        Self {
            next_dialog_id: AtomicU64::new(1),
            dialogs: Mutex::new(HashMap::new()),
            dialog_model: Mutex::new(None),
        }
    }
}

impl VlcIntf {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn allocate_dialog(&self, kind: DialogKind) -> (DialogId, Arc<DialogEntry>) {
        let id = DialogId(self.next_dialog_id.fetch_add(1, Ordering::Relaxed));
        let entry = Arc::new(DialogEntry::new(kind));
        self.dialogs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, Arc::clone(&entry));
        (id, entry)
    }

    fn get_dialog(&self, dialog_id: DialogId) -> Option<Arc<DialogEntry>> {
        self.dialogs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&dialog_id)
            .cloned()
    }

    fn remove_dialog(&self, dialog_id: DialogId) -> Option<Arc<DialogEntry>> {
        self.dialogs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&dialog_id)
    }

    fn set_dialog_model(&self, model: Option<Arc<VlcDialogModel>>) {
        *self.dialog_model.lock().unwrap_or_else(|e| e.into_inner()) = model;
    }

    fn get_dialog_model(&self) -> Option<Arc<VlcDialogModel>> {
        self.dialog_model
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn take_dialog_model(&self) -> Option<Arc<VlcDialogModel>> {
        self.dialog_model
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
    }

    fn post_login(&self, dialog_id: DialogId, username: String, password: String, store: bool) {
        if let Some(entry) = self.get_dialog(dialog_id) {
            if entry.kind == DialogKind::Login {
                entry.set_reply(DialogReplyPayload::Login {
                    username,
                    password,
                    store,
                });
            } else {
                entry.set_reply(DialogReplyPayload::InvalidReplyType);
            }
        }
    }

    fn post_action(&self, dialog_id: DialogId, action: i32) {
        if let Some(entry) = self.get_dialog(dialog_id) {
            if entry.kind == DialogKind::Question {
                entry.set_reply(DialogReplyPayload::Action(action));
            } else {
                entry.set_reply(DialogReplyPayload::InvalidReplyType);
            }
        }
    }

    fn dismiss(&self, dialog_id: DialogId) {
        if let Some(entry) = self.get_dialog(dialog_id) {
            entry.set_reply(DialogReplyPayload::Dismissed);
        }
    }
}

/// Port of `vlc_dialog_wait_login`.
pub fn vlc_dialog_wait_login(
    intf: &Arc<VlcIntf>,
    default_username: &str,
    title: &str,
    text: &str,
    ask_store: bool,
) -> LoginReply {
    let Some(model) = intf.get_dialog_model() else {
        return LoginReply {
            status: 0,
            username: None,
            password: None,
            store: false,
        };
    };

    let (dialog_id, entry) = intf.allocate_dialog(DialogKind::Login);
    let sig = LoginSignal {
        dialog_id,
        title: title.to_owned(),
        text: text.to_owned(),
        default_username: default_username.to_owned(),
        ask_store,
    };

    model.dialog_callback(dialog_id, |provider| {
        provider.emit_login(sig);
    });

    let outcome = entry.wait_reply(DEFAULT_WAIT_TIMEOUT);
    intf.remove_dialog(dialog_id);

    match outcome {
        Ok(DialogReplyPayload::Login {
            username,
            password,
            store,
        }) => LoginReply {
            status: 1,
            username: Some(username),
            password: Some(password),
            store,
        },
        Ok(DialogReplyPayload::Dismissed) => LoginReply {
            status: 0,
            username: None,
            password: None,
            store: false,
        },
        Ok(DialogReplyPayload::Action(_)) | Ok(DialogReplyPayload::InvalidReplyType) | Err(_) => {
            LoginReply {
                status: VLC_EGENERIC,
                username: None,
                password: None,
                store: false,
            }
        }
    }
}

/// Port of `vlc_dialog_wait_question`.
pub fn vlc_dialog_wait_question(
    intf: &Arc<VlcIntf>,
    question_type: QuestionType,
    cancel: &str,
    action1: &str,
    action2: &str,
    title: &str,
    text: &str,
) -> i32 {
    let Some(model) = intf.get_dialog_model() else {
        return 0;
    };

    let (dialog_id, entry) = intf.allocate_dialog(DialogKind::Question);
    let sig = QuestionSignal {
        dialog_id,
        title: title.to_owned(),
        text: text.to_owned(),
        question_type,
        cancel: cancel.to_owned(),
        action1: action1.to_owned(),
        action2: action2.to_owned(),
    };

    model.dialog_callback(dialog_id, |provider| {
        provider.emit_question(sig);
    });

    let outcome = entry.wait_reply(DEFAULT_WAIT_TIMEOUT);
    intf.remove_dialog(dialog_id);

    match outcome {
        Ok(DialogReplyPayload::Action(code)) => code,
        Ok(DialogReplyPayload::Dismissed) => 0,
        Ok(DialogReplyPayload::Login { .. })
        | Ok(DialogReplyPayload::InvalidReplyType)
        | Err(_) => VLC_EGENERIC,
    }
}

/// Port of `vlc_dialog_display_progress`.
pub fn vlc_dialog_display_progress(
    intf: &Arc<VlcIntf>,
    indeterminate: bool,
    position: f32,
    cancel: &str,
    title: &str,
    text: &str,
) -> Option<DialogId> {
    let model = intf.get_dialog_model()?;
    let (dialog_id, _entry) = intf.allocate_dialog(DialogKind::Progress);
    let sig = ProgressSignal {
        dialog_id,
        title: title.to_owned(),
        text: text.to_owned(),
        indeterminate,
        position,
        cancel: cancel.to_owned(),
    };

    let mut dispatched = false;
    model.dialog_callback(dialog_id, |provider| {
        provider.emit_progress(sig);
        dispatched = true;
    });

    if dispatched {
        Some(dialog_id)
    } else {
        intf.remove_dialog(dialog_id);
        None
    }
}

/// Port of `vlc_dialog_update_progress_text`.
pub fn vlc_dialog_update_progress_text(
    intf: &Arc<VlcIntf>,
    dialog_id: DialogId,
    position: f32,
    text: &str,
) -> i32 {
    if !dialog_id.is_valid() {
        return VLC_EGENERIC;
    }
    let Some(entry) = intf.get_dialog(dialog_id) else {
        return VLC_EGENERIC;
    };
    if entry.kind != DialogKind::Progress {
        return VLC_EGENERIC;
    }
    if *entry.cancelled.lock().unwrap_or_else(|e| e.into_inner()) {
        return VLC_EGENERIC;
    }
    let Some(model) = intf.get_dialog_model() else {
        return VLC_EGENERIC;
    };

    let sig = ProgressUpdatedSignal {
        dialog_id,
        value: position,
        text: text.to_owned(),
    };
    model.dialog_callback(dialog_id, |provider| {
        provider.emit_progress_updated(sig);
    });
    VLC_SUCCESS
}

/// Port of `vlc_dialog_release`.
pub fn vlc_dialog_release(intf: &Arc<VlcIntf>, dialog_id: DialogId) {
    if !dialog_id.is_valid() {
        return;
    }
    if let Some(entry) = intf.remove_dialog(dialog_id) {
        *entry.cancelled.lock().unwrap_or_else(|e| e.into_inner()) = true;
        if let Some(model) = intf.get_dialog_model() {
            model.dialog_callback(dialog_id, |provider| {
                provider.emit_cancelled(dialog_id);
            });
        }
    }
}

/// Stubbed VLC test environment (`VLCTestingEnv`).
pub struct VlcTestingEnv {
    pub intf: Option<Arc<VlcIntf>>,
    pub initialized: bool,
    pub init_tick: VlcTick,
}

impl Default for VlcTestingEnv {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcTestingEnv {
    pub fn new() -> Self {
        Self {
            intf: None,
            initialized: false,
            init_tick: VLC_TICK_INVALID,
        }
    }

    pub fn init(&mut self) -> VlcResult<()> {
        if self.initialized {
            return Ok(());
        }
        self.intf = Some(VlcIntf::new());
        self.initialized = true;
        self.init_tick = VLC_TICK_0;
        Ok(())
    }

    pub fn intf(&self) -> VlcResult<Arc<VlcIntf>> {
        self.intf.clone().ok_or(VlcError::NoObj)
    }
}

/// Row specification for `testLogin_data`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LoginTestCase {
    pub name: &'static str,
    pub user_reply: UserAnswer,
    pub expected_reply: i32,
}

/// Row specification for `testQuestion_data`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct QuestionTestCase {
    pub name: &'static str,
    pub user_reply: UserAnswer,
    pub expected_reply: i32,
}

/// Pure-Rust port of the `TestVLCDialogModel` Qt test fixture.
pub struct TestVlcDialogModel {
    env: Option<VlcTestingEnv>,
    intf: Option<Arc<VlcIntf>>,
    dialog: Option<Arc<VlcDialog>>,
}

impl Default for TestVlcDialogModel {
    fn default() -> Self {
        Self::new()
    }
}

impl TestVlcDialogModel {
    pub fn new() -> Self {
        Self {
            env: None,
            intf: None,
            dialog: None,
        }
    }

    pub fn init_test_case(&mut self) -> VlcResult<()> {
        let mut env = VlcTestingEnv::new();
        env.init()?;
        let intf = env.intf()?;
        self.intf = Some(intf);
        self.env = Some(env);
        Ok(())
    }

    pub fn cleanup_test_case(&mut self) {
        self.intf = None;
        self.env = None;
    }

    pub fn init(&mut self) -> VlcResult<()> {
        let intf = self.intf.as_ref().ok_or(VlcError::NoObj)?;
        VlcDialogModel::create_instance(intf);
        self.dialog = Some(VlcDialog::new(Arc::clone(intf)));
        Ok(())
    }

    pub fn cleanup(&mut self) {
        if let Some(intf) = &self.intf {
            if let Some(model) = VlcDialogModel::get_instance(intf) {
                model.set_provider(None);
                VlcDialogModel::kill_instance(intf);
            }
        }
        self.dialog = None;
    }

    /// Returns the parameterized test rows from `TestVLCDialogModel::testLogin_data`.
    pub fn login_data() -> [LoginTestCase; 3] {
        [
            LoginTestCase {
                name: "login",
                user_reply: UserAnswer::PostLogin,
                expected_reply: 1,
            },
            LoginTestCase {
                name: "dismiss",
                user_reply: UserAnswer::Dismiss,
                expected_reply: 0,
            },
            LoginTestCase {
                name: "wrongAnswer",
                user_reply: UserAnswer::PostAction1,
                expected_reply: VLC_EGENERIC,
            },
        ]
    }

    /// Returns the parameterized test rows from `TestVLCDialogModel::testQuestion_data`.
    pub fn question_data() -> [QuestionTestCase; 4] {
        [
            QuestionTestCase {
                name: "action1",
                user_reply: UserAnswer::PostAction1,
                expected_reply: 1,
            },
            QuestionTestCase {
                name: "action2",
                user_reply: UserAnswer::PostAction2,
                expected_reply: 2,
            },
            QuestionTestCase {
                name: "dismiss",
                user_reply: UserAnswer::Dismiss,
                expected_reply: 0,
            },
            QuestionTestCase {
                name: "wrongAnswer",
                user_reply: UserAnswer::PostLogin,
                expected_reply: VLC_EGENERIC,
            },
        ]
    }

    pub fn intf(&self) -> VlcResult<&Arc<VlcIntf>> {
        self.intf.as_ref().ok_or(VlcError::NoObj)
    }

    pub fn dialog(&self) -> VlcResult<&Arc<VlcDialog>> {
        self.dialog.as_ref().ok_or(VlcError::NoObj)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_login_cases() {
        let mut fixture = TestVlcDialogModel::new();
        fixture.init_test_case().expect("init_test_case");

        for row in TestVlcDialogModel::login_data() {
            fixture.init().expect("init");
            let intf = Arc::clone(fixture.intf().expect("intf"));
            let dialog = Arc::clone(fixture.dialog().expect("dialog"));

            let user_reply = row.user_reply;
            dialog.connect_login(move |dlg, sig| {
                assert_eq!(sig.default_username, "default username");
                assert_eq!(sig.title, "login title");
                assert_eq!(sig.text, "login message");

                match user_reply {
                    UserAnswer::Dismiss => dlg.dismiss(sig.dialog_id),
                    UserAnswer::PostLogin => {
                        dlg.post_login(sig.dialog_id, "username", "hunter2", false)
                    }
                    UserAnswer::PostAction1 | UserAnswer::PostAction2 => {
                        dlg.post_action1(sig.dialog_id)
                    }
                }
            });

            VlcDialogModel::get_instance(&intf)
                .expect("model instance")
                .set_provider(Some(Arc::clone(&dialog)));

            let intf_bg = Arc::clone(&intf);
            let handle = thread::spawn(move || {
                vlc_dialog_wait_login(
                    &intf_bg,
                    "default username",
                    "login title",
                    "login message",
                    true,
                )
            });

            let reply = handle.join().expect("login thread join");
            if row.expected_reply == VLC_EGENERIC {
                assert!(reply.status < 0, "row {}: expected < 0", row.name);
            } else {
                assert_eq!(reply.status, row.expected_reply, "row {}", row.name);
            }

            if reply.status == 1 {
                assert_eq!(reply.username.as_deref(), Some("username"));
                assert_eq!(reply.password.as_deref(), Some("hunter2"));
                assert!(!reply.store);
            }

            assert_eq!(dialog.question_spy.count(), 0);
            assert_eq!(dialog.progress_spy.count(), 0);
            assert_eq!(dialog.progress_updated_spy.count(), 0);
            assert_eq!(dialog.cancelled_spy.count(), 0);

            fixture.cleanup();
        }

        fixture.cleanup_test_case();
    }

    #[test]
    fn test_question_cases() {
        let mut fixture = TestVlcDialogModel::new();
        fixture.init_test_case().expect("init_test_case");

        for row in TestVlcDialogModel::question_data() {
            fixture.init().expect("init");
            let intf = Arc::clone(fixture.intf().expect("intf"));
            let dialog = Arc::clone(fixture.dialog().expect("dialog"));

            let user_reply = row.user_reply;
            dialog.connect_question(move |dlg, sig| {
                assert_eq!(sig.action1, "action1 txt");
                assert_eq!(sig.action2, "action2 txt");
                assert_eq!(sig.cancel, "cancel txt");
                assert_eq!(sig.title, "title");
                assert_eq!(sig.text, "message");
                assert_eq!(sig.question_type, QuestionType::Warning);

                match user_reply {
                    UserAnswer::PostAction1 => dlg.post_action1(sig.dialog_id),
                    UserAnswer::PostAction2 => dlg.post_action2(sig.dialog_id),
                    UserAnswer::Dismiss => dlg.dismiss(sig.dialog_id),
                    UserAnswer::PostLogin => {
                        dlg.post_login(sig.dialog_id, "not", "expected", false)
                    }
                }
            });

            VlcDialogModel::get_instance(&intf)
                .expect("model instance")
                .set_provider(Some(Arc::clone(&dialog)));

            let intf_bg = Arc::clone(&intf);
            let handle = thread::spawn(move || {
                vlc_dialog_wait_question(
                    &intf_bg,
                    QuestionType::Warning,
                    "cancel txt",
                    "action1 txt",
                    "action2 txt",
                    "title",
                    "message",
                )
            });

            let reply = handle.join().expect("question thread join");
            if row.expected_reply == VLC_EGENERIC {
                assert!(reply < 0, "row {}: expected < 0", row.name);
            } else {
                assert_eq!(reply, row.expected_reply, "row {}", row.name);
            }

            assert_eq!(dialog.login_spy.count(), 0);
            assert_eq!(dialog.progress_spy.count(), 0);
            assert_eq!(dialog.progress_updated_spy.count(), 0);
            assert_eq!(dialog.cancelled_spy.count(), 0);

            fixture.cleanup();
        }

        fixture.cleanup_test_case();
    }

    #[test]
    fn test_progress_lifecycle() {
        let mut fixture = TestVlcDialogModel::new();
        fixture.init_test_case().expect("init_test_case");
        fixture.init().expect("init");

        let intf = Arc::clone(fixture.intf().expect("intf"));
        let dialog = Arc::clone(fixture.dialog().expect("dialog"));

        dialog.connect_progress(|_dlg, sig| {
            assert!(!sig.indeterminate);
            assert!((sig.position - 0.0_f32).abs() < 1e-6);
            assert_eq!(sig.cancel, "cancel txt");
            assert_eq!(sig.title, "title");
            assert_eq!(sig.text, "message");
        });

        dialog.connect_progress_updated(|_dlg, sig| {
            assert!((sig.value - 0.3_f32).abs() < 1e-6);
            assert_eq!(sig.text, "updated text");
        });

        VlcDialogModel::get_instance(&intf)
            .expect("model instance")
            .set_provider(Some(Arc::clone(&dialog)));

        let intf_1 = Arc::clone(&intf);
        let dialog_id = thread::spawn(move || {
            vlc_dialog_display_progress(&intf_1, false, 0.0, "cancel txt", "title", "message")
        })
        .join()
        .expect("display_progress join")
        .expect("valid dialog_id");
        assert!(dialog_id.is_valid());

        let intf_2 = Arc::clone(&intf);
        let update_rc = thread::spawn(move || {
            vlc_dialog_update_progress_text(&intf_2, dialog_id, 0.3, "updated text")
        })
        .join()
        .expect("update_progress_text join");
        assert_eq!(update_rc, VLC_SUCCESS);
        assert_eq!(dialog.cancelled_spy.count(), 0);

        let intf_3 = Arc::clone(&intf);
        thread::spawn(move || vlc_dialog_release(&intf_3, dialog_id))
            .join()
            .expect("release join");
        assert_eq!(dialog.cancelled_spy.count(), 1);
        assert_eq!(dialog.login_spy.count(), 0);
        assert_eq!(dialog.question_spy.count(), 0);

        fixture.cleanup();
        fixture.cleanup_test_case();
    }

    #[test]
    fn test_late_binding_and_model_destruction() {
        let mut fixture = TestVlcDialogModel::new();
        fixture.init_test_case().expect("init_test_case");

        // Late binding: provider is set after background thread blocks.
        fixture.init().expect("init");
        let intf = Arc::clone(fixture.intf().expect("intf"));
        let dialog = Arc::clone(fixture.dialog().expect("dialog"));
        dialog.connect_question(|dlg, sig| {
            dlg.post_action1(sig.dialog_id);
        });

        let model = VlcDialogModel::get_instance(&intf).expect("model");
        let intf_bg = Arc::clone(&intf);
        let handle = thread::spawn(move || {
            vlc_dialog_wait_question(
                &intf_bg,
                QuestionType::Warning,
                "cancel txt",
                "action1 txt",
                "action2 txt",
                "title",
                "message",
            )
        });

        assert!(model.wait_for_pending_provider_waiters(1, Duration::from_millis(250)));
        model.set_provider(Some(Arc::clone(&dialog)));
        let reply = handle.join().expect("late binding join");
        assert_eq!(reply, 1);
        assert_eq!(dialog.login_spy.count(), 0);
        assert_eq!(dialog.progress_spy.count(), 0);
        assert_eq!(dialog.progress_updated_spy.count(), 0);
        assert_eq!(dialog.cancelled_spy.count(), 0);
        fixture.cleanup();

        // Model destruction: kill_instance wakes blocked background thread with 0.
        fixture.init().expect("init");
        let intf = Arc::clone(fixture.intf().expect("intf"));
        let model = VlcDialogModel::get_instance(&intf).expect("model");
        let intf_bg = Arc::clone(&intf);
        let handle = thread::spawn(move || {
            vlc_dialog_wait_question(
                &intf_bg,
                QuestionType::Warning,
                "cancel txt",
                "action1 txt",
                "action2 txt",
                "title",
                "message",
            )
        });

        assert!(model.wait_for_pending_provider_waiters(1, Duration::from_millis(250)));
        VlcDialogModel::kill_instance(&intf);
        let reply = handle.join().expect("destruction join");
        assert_eq!(reply, 0);
        fixture.cleanup();

        fixture.cleanup_test_case();
    }

    #[test]
    fn test_same_thread_with_and_without_dialog() {
        let mut fixture = TestVlcDialogModel::new();
        fixture.init_test_case().expect("init_test_case");

        // Same thread without provider: immediately returns 0 without deadlocking.
        fixture.init().expect("init");
        let intf = Arc::clone(fixture.intf().expect("intf"));
        let reply_without = vlc_dialog_wait_question(
            &intf,
            QuestionType::Warning,
            "cancel txt",
            "action1 txt",
            "action2 txt",
            "title",
            "message",
        );
        assert_eq!(reply_without, 0);
        fixture.cleanup();

        // Same thread with provider: invokes callback and returns Action1 (1).
        fixture.init().expect("init");
        let intf = Arc::clone(fixture.intf().expect("intf"));
        let dialog = Arc::clone(fixture.dialog().expect("dialog"));
        dialog.connect_question(|dlg, sig| {
            dlg.post_action1(sig.dialog_id);
        });
        VlcDialogModel::get_instance(&intf)
            .expect("model")
            .set_provider(Some(Arc::clone(&dialog)));

        let reply_with = vlc_dialog_wait_question(
            &intf,
            QuestionType::Warning,
            "cancel txt",
            "action1 txt",
            "action2 txt",
            "title",
            "message",
        );
        assert_eq!(reply_with, 1);
        fixture.cleanup();

        fixture.cleanup_test_case();
    }
}
