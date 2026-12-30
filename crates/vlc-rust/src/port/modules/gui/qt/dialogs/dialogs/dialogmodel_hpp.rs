//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/dialogs/dialogmodel.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/dialogs/dialogmodel.hpp` (~215 LOC)
//! - Copyright (C) 2021 VLC authors and VideoLAN (Author: Benjamin Arnaud)
//! - Upstream license: GPL-2.0-or-later (within VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase)
//!
//! Exposes pure-Rust equivalents of:
//! - `DialogId`: value wrapper around an opaque `vlc_dialog_id` handle.
//! - `DialogErrorModel` & `DialogRoles`: list model tracking VLC error notifications,
//!   repeated-notification counts, and application badge state.
//! - `VlcDialog` & `QuestionType`: dialog event signal emitter and user-reply interface.
//! - `VlcDialogModel`: thread-safe bridge mediating `vlc_dialog` callbacks and the active
//!   `VlcDialog` provider with wait-for-provider synchronization and orderly shutdown.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, ThreadId};
use std::time::Duration;

use crate::prelude::*;

/// Qt `Qt::UserRole` baseline (`0x0100` = 256) used by `DialogErrorModel::DialogRoles`.
pub const QT_USER_ROLE: i32 = 0x0100;

/// Opaque handle representing a `qt_intf_t*` interface context without raw pointers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtIntfHandle(pub u64);

/// Value type wrapping an opaque VLC dialog identifier (`vlc_dialog_id*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DialogId {
    pub m_id: u64,
}

impl DialogId {
    /// Null / invalid dialog identifier (`nullptr`).
    pub const NULL: Self = Self { m_id: 0 };

    /// Creates a new `DialogId` from a raw numeric handle (`0` represents null).
    pub const fn new(id: u64) -> Self {
        Self { m_id: id }
    }

    /// Returns `true` if this handle is null (`m_id == 0`).
    pub const fn is_null(self) -> bool {
        self.m_id == 0
    }
}

/// Model data roles exposed by `DialogErrorModel` (`DialogErrorModel::DialogRoles`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogRoles {
    DialogTitle = QT_USER_ROLE + 1,
    DialogText = QT_USER_ROLE + 2,
}

impl DialogRoles {
    /// Converts a raw integer role into `DialogRoles` if it matches a known role.
    pub const fn from_i32(role: i32) -> Option<Self> {
        const DIALOG_TITLE_ROLE: i32 = DialogRoles::DialogTitle as i32;
        const DIALOG_TEXT_ROLE: i32 = DialogRoles::DialogText as i32;
        match role {
            DIALOG_TITLE_ROLE => Some(Self::DialogTitle),
            DIALOG_TEXT_ROLE => Some(Self::DialogText),
            _ => None,
        }
    }

    /// Returns the QML role name associated with this role.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::DialogTitle => "title",
            Self::DialogText => "text",
        }
    }
}

/// Single error entry stored in `DialogErrorModel`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DialogError {
    pub title: String,
    pub text: String,
}

impl DialogError {
    /// Constructs a new `DialogError` with the given title and message text.
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
        }
    }
}

/// List model accumulating VLC error dialogs and tracking repeated notifications.
#[derive(Debug, Clone)]
pub struct DialogErrorModel {
    m_data: Vec<DialogError>,
    last_notification_text: String,
    repeated_notification_count: i32,
    badge_number: i64,
    m_intf: Option<QtIntfHandle>,
}

impl Default for DialogErrorModel {
    fn default() -> Self {
        Self::new(None)
    }
}

impl DialogErrorModel {
    /// Creates a new `DialogErrorModel` bound to an optional Qt interface handle.
    pub fn new(intf: Option<QtIntfHandle>) -> Self {
        Self {
            m_data: Vec::new(),
            last_notification_text: String::new(),
            repeated_notification_count: 0,
            badge_number: 0,
            m_intf: intf,
        }
    }

    /// Returns the associated interface handle, if any.
    pub const fn intf(&self) -> Option<QtIntfHandle> {
        self.m_intf
    }

    /// Returns the role value at `row` for `role` (`QAbstractListModel::data`).
    pub fn data(&self, row: usize, role: i32) -> Option<&str> {
        let entry = self.m_data.get(row)?;
        match DialogRoles::from_i32(role)? {
            DialogRoles::DialogTitle => Some(entry.title.as_str()),
            DialogRoles::DialogText => Some(entry.text.as_str()),
        }
    }

    /// Returns the role value at `row` using a typed `DialogRoles` key.
    pub fn data_by_role(&self, row: usize, role: DialogRoles) -> Option<&str> {
        self.data(row, role as i32)
    }

    /// Returns the number of error rows in the model (`QAbstractListModel::rowCount`).
    pub fn row_count(&self) -> usize {
        self.count()
    }

    /// Returns the QML role-name mapping (`QAbstractListModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::with_capacity(2);
        roles.insert(DialogRoles::DialogTitle as i32, DialogRoles::DialogTitle.role_name());
        roles.insert(DialogRoles::DialogText as i32, DialogRoles::DialogText.role_name());
        roles
    }

    /// Manually pushes an error title and message into the model (`pushError`).
    pub fn push_error(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.push_error_entry(DialogError::new(title, message));
    }

    /// Handles a VLC core error callback (`onError`), treating `None` strings as empty.
    pub fn on_error(&mut self, title: Option<&str>, text: Option<&str>) {
        self.push_error_entry(DialogError::new(
            title.unwrap_or_default(),
            text.unwrap_or_default(),
        ));
    }

    fn push_error_entry(&mut self, error: DialogError) {
        if self.last_notification_text == error.title {
            self.repeated_notification_count = self.repeated_notification_count.saturating_add(1);
        } else {
            self.last_notification_text = error.title.clone();
            self.repeated_notification_count = 1;
        }
        self.badge_number = self.badge_number.saturating_add(1);
        self.m_data.push(error);
    }

    /// Total number of recorded errors.
    pub fn count(&self) -> usize {
        self.m_data.len()
    }

    /// Title of the most recent notification (`notificationText`).
    pub fn notification_text(&self) -> &str {
        &self.last_notification_text
    }

    /// Count of consecutive notifications sharing the same title (`repeatedMessageCount`).
    pub const fn repeated_message_count(&self) -> i32 {
        self.repeated_notification_count
    }

    /// Resets the consecutive notification count and clears the badge counter.
    pub fn reset_repeated_message_count(&mut self) {
        self.repeated_notification_count = 0;
        self.badge_number = 0;
    }

    /// Returns the current application badge count associated with unread errors.
    pub const fn badge_number(&self) -> i64 {
        self.badge_number
    }

    /// Returns a slice of all recorded `DialogError` entries.
    pub fn errors(&self) -> &[DialogError] {
        &self.m_data
    }

    /// Clears all stored error entries and resets notification/badge state.
    pub fn clear(&mut self) {
        self.m_data.clear();
        self.last_notification_text.clear();
        self.reset_repeated_message_count();
    }
}

/// Severity of a question dialog (`VLCDialog::QuestionType` / `vlc_dialog_question_type`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QuestionType {
    #[default]
    Normal = 0,
    Warning = 1,
    Critical = 2,
}

impl QuestionType {
    /// Converts a raw `vlc_dialog_question_type` integer into `QuestionType`.
    pub fn from_raw(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Normal),
            1 => Ok(Self::Warning),
            2 => Ok(Self::Critical),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid vlc_dialog_question_type: {value}"
            ))),
        }
    }
}

impl TryFrom<i32> for QuestionType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_raw(value)
    }
}

/// Events emitted by `VlcDialog` to the UI layer (corresponding to `VLCDialog` signals).
#[derive(Debug, Clone, PartialEq)]
pub enum DialogRequest {
    Login {
        dialog_id: DialogId,
        title: String,
        text: String,
        default_username: String,
        ask_store: bool,
    },
    Question {
        dialog_id: DialogId,
        title: String,
        text: String,
        question_type: QuestionType,
        cancel: String,
        action1: String,
        action2: String,
    },
    Progress {
        dialog_id: DialogId,
        title: String,
        text: String,
        indeterminate: bool,
        position: f32,
        cancel: String,
    },
    ProgressUpdated {
        dialog_id: DialogId,
        value: f32,
        text: String,
    },
    Cancelled {
        dialog_id: DialogId,
    },
}

/// User actions posted back through `VlcDialog` (corresponding to `Q_INVOKABLE` signals).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DialogAction {
    PostLogin {
        dialog_id: DialogId,
        username: String,
        password: String,
        store: bool,
    },
    PostAction1 {
        dialog_id: DialogId,
    },
    PostAction2 {
        dialog_id: DialogId,
    },
    Dismiss {
        dialog_id: DialogId,
    },
}

type RequestListener = Arc<dyn Fn(&DialogRequest) + Send + Sync>;
type ActionSink = Arc<dyn Fn(DialogAction) + Send + Sync>;

#[derive(Default)]
struct VlcDialogInner {
    requests: Vec<DialogRequest>,
    actions: Vec<DialogAction>,
    request_listener: Option<RequestListener>,
    action_sink: Option<ActionSink>,
}

/// Pure-Rust representation of `VLCDialog`, exposing `vlc_dialog` events and user replies.
#[derive(Default)]
pub struct VlcDialog {
    inner: Mutex<VlcDialogInner>,
}

impl std::fmt::Debug for VlcDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.lock_inner();
        f.debug_struct("VlcDialog")
            .field("requests_len", &guard.requests.len())
            .field("actions_len", &guard.actions.len())
            .field("has_request_listener", &guard.request_listener.is_some())
            .field("has_action_sink", &guard.action_sink.is_some())
            .finish()
    }
}

impl VlcDialog {
    /// Creates a new `VlcDialog` instance.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock_inner(&self) -> MutexGuard<'_, VlcDialogInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Registers an optional listener invoked whenever a dialog request signal is emitted.
    pub fn set_request_listener<F>(&self, listener: Option<F>)
    where
        F: Fn(&DialogRequest) + Send + Sync + 'static,
    {
        self.lock_inner().request_listener =
            listener.map(|cb| Arc::new(cb) as RequestListener);
    }

    fn set_action_sink(&self, sink: Option<ActionSink>) {
        self.lock_inner().action_sink = sink;
    }

    fn emit_request(&self, req: DialogRequest) {
        let listener = {
            let mut guard = self.lock_inner();
            guard.requests.push(req.clone());
            guard.request_listener.clone()
        };
        if let Some(cb) = listener {
            cb(&req);
        }
    }

    fn emit_action(&self, action: DialogAction) {
        let sink = {
            let mut guard = self.lock_inner();
            guard.actions.push(action.clone());
            guard.action_sink.clone()
        };
        if let Some(cb) = sink {
            cb(action);
        }
    }

    /// Posts login credentials for `dialog_id` (`VLCDialog::post_login`).
    pub fn post_login(
        &self,
        dialog_id: DialogId,
        username: impl Into<String>,
        password: impl Into<String>,
        store: bool,
    ) {
        self.emit_action(DialogAction::PostLogin {
            dialog_id,
            username: username.into(),
            password: password.into(),
            store,
        });
    }

    /// Triggers the primary action button (`VLCDialog::post_action1`).
    pub fn post_action1(&self, dialog_id: DialogId) {
        self.emit_action(DialogAction::PostAction1 { dialog_id });
    }

    /// Triggers the secondary action button (`VLCDialog::post_action2`).
    pub fn post_action2(&self, dialog_id: DialogId) {
        self.emit_action(DialogAction::PostAction2 { dialog_id });
    }

    /// Dismisses/cancels `dialog_id` (`VLCDialog::dismiss`).
    pub fn dismiss(&self, dialog_id: DialogId) {
        self.emit_action(DialogAction::Dismiss { dialog_id });
    }

    /// Emits a login dialog request (`VLCDialog::login`).
    pub fn login(
        &self,
        dialog_id: DialogId,
        title: impl Into<String>,
        text: impl Into<String>,
        default_username: impl Into<String>,
        ask_store: bool,
    ) {
        self.emit_request(DialogRequest::Login {
            dialog_id,
            title: title.into(),
            text: text.into(),
            default_username: default_username.into(),
            ask_store,
        });
    }

    /// Emits a question dialog request (`VLCDialog::question`).
    #[allow(clippy::too_many_arguments)]
    pub fn question(
        &self,
        dialog_id: DialogId,
        title: impl Into<String>,
        text: impl Into<String>,
        question_type: QuestionType,
        cancel: impl Into<String>,
        action1: impl Into<String>,
        action2: impl Into<String>,
    ) {
        self.emit_request(DialogRequest::Question {
            dialog_id,
            title: title.into(),
            text: text.into(),
            question_type,
            cancel: cancel.into(),
            action1: action1.into(),
            action2: action2.into(),
        });
    }

    /// Emits a progress dialog request (`VLCDialog::progress`).
    pub fn progress(
        &self,
        dialog_id: DialogId,
        title: impl Into<String>,
        text: impl Into<String>,
        indeterminate: bool,
        position: f32,
        cancel: impl Into<String>,
    ) {
        self.emit_request(DialogRequest::Progress {
            dialog_id,
            title: title.into(),
            text: text.into(),
            indeterminate,
            position: position.clamp(0.0, 1.0),
            cancel: cancel.into(),
        });
    }

    /// Emits a progress update (`VLCDialog::progressUpdated`).
    pub fn progress_updated(&self, dialog_id: DialogId, value: f32, text: impl Into<String>) {
        self.emit_request(DialogRequest::ProgressUpdated {
            dialog_id,
            value: value.clamp(0.0, 1.0),
            text: text.into(),
        });
    }

    /// Emits a dialog cancellation notification (`VLCDialog::cancelled`).
    pub fn cancelled(&self, dialog_id: DialogId) {
        self.emit_request(DialogRequest::Cancelled { dialog_id });
    }

    /// Returns a snapshot of all emitted `DialogRequest` signals.
    pub fn recorded_requests(&self) -> Vec<DialogRequest> {
        self.lock_inner().requests.clone()
    }

    /// Returns a snapshot of all posted `DialogAction` replies.
    pub fn recorded_actions(&self) -> Vec<DialogAction> {
        self.lock_inner().actions.clone()
    }
}

/// Sink notified whenever `VlcDialogModel` needs to forward a reply or dismiss a dialog.
pub trait DialogReplyDispatcher: Send + Sync {
    /// Forwards a user action (`post_login`, `post_action1`, `post_action2`, `dismiss`).
    fn dispatch(&self, action: DialogAction);
}

#[derive(Default)]
struct RecordingDispatcher {
    dispatched: Mutex<Vec<DialogAction>>,
}

impl RecordingDispatcher {
    fn snapshot(&self) -> Vec<DialogAction> {
        self.dispatched
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl DialogReplyDispatcher for RecordingDispatcher {
    fn dispatch(&self, action: DialogAction) {
        self.dispatched
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(action);
    }
}

struct DialogModelState {
    provider: Option<Arc<VlcDialog>>,
    pending_dialog: usize,
    shutting_down: bool,
}

/// Thread-safe coordinator listening to `vlc_dialog` events and forwarding them to `VlcDialog`.
pub struct VlcDialogModel {
    m_intf: Option<QtIntfHandle>,
    owner_thread: ThreadId,
    state: Mutex<DialogModelState>,
    provider_wait: Condvar,
    pending_dialog_cond: Condvar,
    dispatcher: Arc<dyn DialogReplyDispatcher>,
    default_recorder: Option<Arc<RecordingDispatcher>>,
    provider_change_count: Mutex<usize>,
}

impl std::fmt::Debug for VlcDialogModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.lock_state();
        f.debug_struct("VlcDialogModel")
            .field("m_intf", &self.m_intf)
            .field("has_provider", &guard.provider.is_some())
            .field("pending_dialog", &guard.pending_dialog)
            .field("shutting_down", &guard.shutting_down)
            .finish()
    }
}

impl Default for VlcDialogModel {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VlcDialogModel {
    /// Creates a new `VlcDialogModel` bound to the calling thread as its owner/UI thread.
    pub fn new(intf: Option<QtIntfHandle>) -> Self {
        let recorder = Arc::new(RecordingDispatcher::default());
        Self {
            m_intf: intf,
            owner_thread: thread::current().id(),
            state: Mutex::new(DialogModelState {
                provider: None,
                pending_dialog: 0,
                shutting_down: false,
            }),
            provider_wait: Condvar::new(),
            pending_dialog_cond: Condvar::new(),
            dispatcher: recorder.clone(),
            default_recorder: Some(recorder),
            provider_change_count: Mutex::new(0),
        }
    }

    /// Creates a new `VlcDialogModel` with a custom `DialogReplyDispatcher`.
    pub fn with_dispatcher(
        intf: Option<QtIntfHandle>,
        dispatcher: Arc<dyn DialogReplyDispatcher>,
    ) -> Self {
        Self {
            m_intf: intf,
            owner_thread: thread::current().id(),
            state: Mutex::new(DialogModelState {
                provider: None,
                pending_dialog: 0,
                shutting_down: false,
            }),
            provider_wait: Condvar::new(),
            pending_dialog_cond: Condvar::new(),
            dispatcher,
            default_recorder: None,
            provider_change_count: Mutex::new(0),
        }
    }

    fn lock_state(&self) -> MutexGuard<'_, DialogModelState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Returns the associated interface handle, if any.
    pub const fn intf(&self) -> Option<QtIntfHandle> {
        self.m_intf
    }

    /// Returns the currently registered `VlcDialog` provider (`getProvider`).
    pub fn get_provider(&self) -> Option<Arc<VlcDialog>> {
        self.lock_state().provider.clone()
    }

    /// Sets or clears the active `VlcDialog` provider (`setProvider`) and wakes waiters.
    pub fn set_provider(&self, provider: Option<Arc<VlcDialog>>) {
        let prev = {
            let mut guard = self.lock_state();
            let same = match (&guard.provider, &provider) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            };
            if same {
                return;
            }
            let prev = guard.provider.take();
            if let Some(ref p) = provider {
                let dispatcher = Arc::clone(&self.dispatcher);
                p.set_action_sink(Some(Arc::new(move |action| {
                    dispatcher.dispatch(action);
                })));
            }
            guard.provider = provider;
            self.provider_wait.notify_all();
            prev
        };

        if let Some(old_provider) = prev {
            old_provider.set_action_sink(None);
        }

        let mut changes = self
            .provider_change_count
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *changes = changes.saturating_add(1);
    }

    /// Returns the number of times `providerChanged` has fired.
    pub fn provider_change_count(&self) -> usize {
        *self
            .provider_change_count
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// Returns the number of currently in-flight `dialog_callback` invocations.
    pub fn pending_dialog_count(&self) -> usize {
        self.lock_state().pending_dialog
    }

    /// Returns whether shutdown has been initiated.
    pub fn is_shutting_down(&self) -> bool {
        self.lock_state().shutting_down
    }

    /// Blocks until `provider` is available (or shutdown occurs), then invokes `callback`.
    ///
    /// Matches upstream `VLCDialogModel::dialogCallback`:
    /// - If called on the owner/UI thread while no provider is set, dismisses `dialog_id`
    ///   immediately instead of deadlocking.
    /// - If shutting down, dismisses `dialog_id` and returns without calling `callback`.
    pub fn dialog_callback<F>(&self, dialog_id: DialogId, callback: F)
    where
        F: FnOnce(&VlcDialog),
    {
        let _ = self.dialog_callback_internal(dialog_id, None, callback);
    }

    /// Bounded variant of `dialog_callback` returning `Err(VlcError::Timeout)` if no provider
    /// becomes available before `timeout` elapses (dismissing `dialog_id` on timeout).
    pub fn dialog_callback_with_timeout<F>(
        &self,
        dialog_id: DialogId,
        timeout: Duration,
        callback: F,
    ) -> VlcResult<()>
    where
        F: FnOnce(&VlcDialog),
    {
        self.dialog_callback_internal(dialog_id, Some(timeout), callback)
    }

    fn dialog_callback_internal<F>(
        &self,
        dialog_id: DialogId,
        timeout: Option<Duration>,
        callback: F,
    ) -> VlcResult<()>
    where
        F: FnOnce(&VlcDialog),
    {
        let mut guard = self.lock_state();
        guard.pending_dialog = guard.pending_dialog.saturating_add(1);
        let _pending_guard = PendingDialogGuard { model: self };

        // Synchronous dialog spawned on the owner thread cannot wait for a provider.
        if thread::current().id() == self.owner_thread && guard.provider.is_none() {
            drop(guard);
            self.dispatcher.dispatch(DialogAction::Dismiss { dialog_id });
            return Ok(());
        }

        if let Some(limit) = timeout {
            let (next_guard, wait_res) = self
                .provider_wait
                .wait_timeout_while(guard, limit, |s| s.provider.is_none() && !s.shutting_down)
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() && guard.provider.is_none() && !guard.shutting_down {
                drop(guard);
                self.dispatcher.dispatch(DialogAction::Dismiss { dialog_id });
                return Err(VlcError::Timeout);
            }
        } else {
            guard = self
                .provider_wait
                .wait_while(guard, |s| s.provider.is_none() && !s.shutting_down)
                .unwrap_or_else(|e| e.into_inner());
        }

        if guard.shutting_down {
            drop(guard);
            self.dispatcher.dispatch(DialogAction::Dismiss { dialog_id });
            return Ok(());
        }

        let provider = guard.provider.clone();
        drop(guard);

        if let Some(provider) = provider {
            callback(&provider);
        }
        Ok(())
    }

    /// Initiates shutdown, wakes waiting callbacks, and drains in-flight `dialog_callback` calls.
    pub fn shutdown(&self) {
        let mut guard = self.lock_state();
        guard.shutting_down = true;
        self.provider_wait.notify_all();
        let _guard = self
            .pending_dialog_cond
            .wait_while(guard, |s| s.pending_dialog > 0)
            .unwrap_or_else(|e| e.into_inner());
    }

    /// Returns actions recorded by the default internal dispatcher (when no custom dispatcher was supplied).
    pub fn dispatched_actions(&self) -> Vec<DialogAction> {
        self.default_recorder
            .as_ref()
            .map(|r| r.snapshot())
            .unwrap_or_default()
    }
}

impl Drop for VlcDialogModel {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct PendingDialogGuard<'a> {
    model: &'a VlcDialogModel,
}

impl Drop for PendingDialogGuard<'_> {
    fn drop(&mut self) {
        let mut guard = self.model.lock_state();
        guard.pending_dialog = guard.pending_dialog.saturating_sub(1);
        self.model.pending_dialog_cond.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_id_and_question_type_conversions() {
        let null_id = DialogId::default();
        assert!(null_id.is_null());
        assert_eq!(null_id, DialogId::NULL);

        let id_a = DialogId::new(42);
        let id_b = DialogId::new(42);
        let id_c = DialogId::new(99);
        assert!(!id_a.is_null());
        assert_eq!(id_a, id_b);
        assert_ne!(id_a, id_c);

        assert_eq!(QuestionType::try_from(0).unwrap(), QuestionType::Normal);
        assert_eq!(QuestionType::try_from(1).unwrap(), QuestionType::Warning);
        assert_eq!(QuestionType::try_from(2).unwrap(), QuestionType::Critical);
        assert!(matches!(
            QuestionType::try_from(7),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn dialog_error_model_tracks_repeats_roles_and_reset() {
        let mut model = DialogErrorModel::new(Some(QtIntfHandle(1)));
        assert_eq!(model.intf(), Some(QtIntfHandle(1)));
        assert_eq!(model.row_count(), 0);
        assert_eq!(model.repeated_message_count(), 0);
        assert_eq!(model.badge_number(), 0);

        let roles = model.role_names();
        assert_eq!(roles.get(&(DialogRoles::DialogTitle as i32)), Some(&"title"));
        assert_eq!(roles.get(&(DialogRoles::DialogText as i32)), Some(&"text"));

        model.push_error("Decoder error", "Unsupported codec");
        model.on_error(Some("Decoder error"), Some("Missing plugin"));
        assert_eq!(model.count(), 2);
        assert_eq!(model.notification_text(), "Decoder error");
        assert_eq!(model.repeated_message_count(), 2);
        assert_eq!(model.badge_number(), 2);
        assert_eq!(
            model.data_by_role(1, DialogRoles::DialogText),
            Some("Missing plugin")
        );

        model.push_error("Network error", "Connection timed out");
        assert_eq!(model.notification_text(), "Network error");
        assert_eq!(model.repeated_message_count(), 1);
        assert_eq!(model.badge_number(), 3);

        model.reset_repeated_message_count();
        assert_eq!(model.repeated_message_count(), 0);
        assert_eq!(model.badge_number(), 0);
        assert_eq!(model.data(99, DialogRoles::DialogTitle as i32), None);
    }

    #[test]
    fn dialog_model_same_thread_dismisses_and_provider_forwards_actions() {
        let model = VlcDialogModel::new(Some(QtIntfHandle(7)));
        let orphan_id = DialogId::new(100);

        // On owner thread with no provider set, callback must dismiss immediately without blocking.
        let mut invoked = false;
        model.dialog_callback(orphan_id, |_| {
            invoked = true;
        });
        assert!(!invoked);
        assert_eq!(model.pending_dialog_count(), 0);
        assert_eq!(
            model.dispatched_actions(),
            vec![DialogAction::Dismiss {
                dialog_id: orphan_id
            }]
        );

        // Register provider and verify signal & reply wiring.
        let dialog = Arc::new(VlcDialog::new());
        model.set_provider(Some(Arc::clone(&dialog)));
        assert_eq!(model.provider_change_count(), 1);
        // Setting the exact same provider is a no-op.
        model.set_provider(Some(Arc::clone(&dialog)));
        assert_eq!(model.provider_change_count(), 1);

        let login_id = DialogId::new(200);
        model.dialog_callback(login_id, |provider| {
            provider.login(login_id, "Auth", "Enter credentials", "alice", true);
        });
        dialog.post_login(login_id, "alice", "secret", true);
        dialog.post_action1(DialogId::new(201));
        dialog.post_action2(DialogId::new(202));

        let reqs = dialog.recorded_requests();
        assert_eq!(reqs.len(), 1);
        assert!(matches!(
            &reqs[0],
            DialogRequest::Login {
                dialog_id,
                ask_store: true,
                ..
            } if *dialog_id == login_id
        ));

        let dispatched = model.dispatched_actions();
        assert_eq!(dispatched.len(), 4);
        assert!(matches!(
            &dispatched[1],
            DialogAction::PostLogin {
                dialog_id,
                username,
                store: true,
                ..
            } if *dialog_id == login_id && username == "alice"
        ));
        assert_eq!(
            dispatched[2],
            DialogAction::PostAction1 {
                dialog_id: DialogId::new(201)
            }
        );
        assert_eq!(
            dispatched[3],
            DialogAction::PostAction2 {
                dialog_id: DialogId::new(202)
            }
        );
    }

    #[test]
    fn dialog_model_timeout_and_cross_thread_wakeup() {
        let model = Arc::new(VlcDialogModel::new(None));
        let model_worker = Arc::clone(&model);
        let timeout_id = DialogId::new(300);

        // Cross-thread wait with no provider times out cleanly and dismisses the dialog.
        let handle = thread::spawn(move || {
            model_worker.dialog_callback_with_timeout(timeout_id, Duration::from_millis(1), |_| {})
        });
        let res = handle.join().unwrap();
        assert_eq!(res, Err(VlcError::Timeout));
        assert_eq!(
            model.dispatched_actions(),
            vec![DialogAction::Dismiss {
                dialog_id: timeout_id
            }]
        );

        // Cross-thread callback wakes up when shutdown is called.
        let model_shutdown = Arc::clone(&model);
        let shutdown_id = DialogId::new(301);
        let started = Arc::new((Mutex::new(false), Condvar::new()));
        let started_worker = Arc::clone(&started);
        let waiter = thread::spawn(move || {
            {
                let (lock, cv) = &*started_worker;
                *lock.lock().unwrap() = true;
                cv.notify_one();
            }
            let mut ran = false;
            model_shutdown.dialog_callback(shutdown_id, |_| {
                ran = true;
            });
            ran
        });

        {
            let (lock, cv) = &*started;
            let _g = cv.wait_while(lock.lock().unwrap(), |&mut s| !s).unwrap();
        }
        model.shutdown();
        let ran = waiter.join().unwrap();
        assert!(!ran);
        assert!(model.is_shutting_down());
        assert_eq!(model.pending_dialog_count(), 0);
    }
}
