//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/dialogs/dialogmodel.cpp`
//! (and its paired declarations in `modules/gui/qt/dialogs/dialogs/dialogmodel.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/dialogs/dialogmodel.cpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN (Benjamin Arnaud <bunjee@omega.gg>)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides:
//! - [`DialogId`]: Opaque dialog identifier matching `vlc_dialog_id *` / `DialogId`.
//! - [`DialogErrorModel`]: List model of error notifications with repeated-title coalescing
//!   and application badge-count synchronization.
//! - [`QuestionType`], [`VlcDialogProvider`], [`VlcDialog`], [`VlcDialogBackend`], and
//!   [`VlcDialogModel`]: Thread-safe bridge between VLC core dialog callbacks
//!   (`login`, `question`, `progress`, `progressUpdated`, `cancelled`) and a UI provider
//!   handling user responses (`post_login`, `post_action1`, `post_action2`, `dismiss`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Qt `Qt::UserRole` base value (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Default bounded wait timeout used by [`VlcDialogModel::dialog_callback`].
const DEFAULT_PROVIDER_WAIT_TIMEOUT: Duration = Duration::from_secs(5);

/// Bounded wait step used during [`VlcDialogModel`] drop cleanup.
const SHUTDOWN_WAIT_TIMEOUT: Duration = Duration::from_millis(50);

/// Opaque VLC dialog identifier mirroring `DialogId` (`vlc_dialog_id *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DialogId(pub u64);

impl DialogId {
    /// Sentinel representing a null `vlc_dialog_id *`.
    pub const NULL: Self = Self(0);

    /// Creates a new [`DialogId`] from a numeric handle.
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    /// Returns `true` when this identifier represents a null dialog pointer.
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Returns the underlying raw identifier value.
    pub const fn as_raw(self) -> u64 {
        self.0
    }
}

/// Question severity matching `VLCDialog::QuestionType` / `vlc_dialog_question_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum QuestionType {
    /// `VLC_DIALOG_QUESTION_NORMAL`
    #[default]
    Normal = 0,
    /// `VLC_DIALOG_QUESTION_WARNING`
    Warning = 1,
    /// `VLC_DIALOG_QUESTION_CRITICAL`
    Critical = 2,
}

impl From<QuestionType> for i32 {
    fn from(value: QuestionType) -> Self {
        value as i32
    }
}

impl TryFrom<i32> for QuestionType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Normal),
            1 => Ok(Self::Warning),
            2 => Ok(Self::Critical),
            other => Err(VlcError::InvalidArg(format!(
                "unknown vlc_dialog_question_type value: {other}"
            ))),
        }
    }
}

/// Item roles exposed by [`DialogErrorModel`] (`DialogErrorModel::DialogRoles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DialogRoles {
    /// Error dialog title (`DIALOG_TITLE = Qt::UserRole + 1`).
    DialogTitle = QT_USER_ROLE + 1,
    /// Error dialog body text (`DIALOG_TEXT = Qt::UserRole + 2`).
    DialogText = QT_USER_ROLE + 2,
}

impl From<DialogRoles> for i32 {
    fn from(role: DialogRoles) -> Self {
        role as i32
    }
}

impl TryFrom<i32> for DialogRoles {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        if value == DialogRoles::DialogTitle as i32 {
            Ok(DialogRoles::DialogTitle)
        } else if value == DialogRoles::DialogText as i32 {
            Ok(DialogRoles::DialogText)
        } else {
            Err(VlcError::InvalidArg(format!(
                "unknown DialogErrorModel role: {value}"
            )))
        }
    }
}

/// Single error entry stored by [`DialogErrorModel`] (`DialogErrorModel::DialogError`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DialogError {
    pub title: String,
    pub text: String,
}

impl DialogError {
    /// Constructs a new [`DialogError`] with the given title and message text.
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
        }
    }
}

/// Callback type invoked when VLC emits an error dialog (`vlc_dialog_error_cbs`).
pub type ErrorCallback = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// Registration interface for `vlc_dialog_provider_set_error_callback`.
pub trait ErrorCallbackRegistry: Send + Sync {
    /// Registers (`Some`) or unregisters (`None`) the error callback for `intf_id`.
    fn set_error_callback(&self, intf_id: u64, callback: Option<ErrorCallback>);
}

/// Abstraction for `qGuiApp->badgeNumber()` / `qGuiApp->setBadgeNumber(...)`.
pub trait BadgeHost: Send + Sync {
    /// Returns the current application badge count.
    fn badge_number(&self) -> i64;
    /// Sets the application badge count.
    fn set_badge_number(&self, count: i64);
}

/// Default in-memory [`BadgeHost`] backed by an atomic counter.
#[derive(Debug, Default)]
pub struct InMemoryBadgeHost {
    badge: AtomicI64,
}

impl InMemoryBadgeHost {
    /// Creates a new [`InMemoryBadgeHost`] initialized to zero.
    pub fn new() -> Self {
        Self {
            badge: AtomicI64::new(0),
        }
    }
}

impl BadgeHost for InMemoryBadgeHost {
    fn badge_number(&self) -> i64 {
        self.badge.load(Ordering::SeqCst)
    }

    fn set_badge_number(&self, count: i64) {
        self.badge.store(count, Ordering::SeqCst);
    }
}

/// List model tracking VLC error notifications (`DialogErrorModel`).
pub struct DialogErrorModel {
    intf_id: u64,
    data: Vec<DialogError>,
    last_notification_text: String,
    repeated_notification_count: i32,
    count_changed_emitted: u64,
    count_changed_listeners: Vec<Arc<dyn Fn(usize) + Send + Sync>>,
    badge_host: Arc<dyn BadgeHost>,
    error_registry: Option<Arc<dyn ErrorCallbackRegistry>>,
}

impl DialogErrorModel {
    /// Creates a [`DialogErrorModel`] with a default in-memory badge host.
    pub fn new(intf_id: u64) -> Self {
        Self::with_hosts(intf_id, None, Arc::new(InMemoryBadgeHost::new()))
    }

    /// Creates a [`DialogErrorModel`] bound to explicit error-callback and badge hosts.
    ///
    /// Mirrors `DialogErrorModel::DialogErrorModel(qt_intf_t *intf, QObject *parent)`.
    pub fn with_hosts(
        intf_id: u64,
        error_registry: Option<Arc<dyn ErrorCallbackRegistry>>,
        badge_host: Arc<dyn BadgeHost>,
    ) -> Self {
        Self {
            intf_id,
            data: Vec::new(),
            last_notification_text: String::new(),
            repeated_notification_count: 0,
            count_changed_emitted: 0,
            count_changed_listeners: Vec::new(),
            badge_host,
            error_registry,
        }
    }

    /// Registers a `countChanged` listener invoked whenever an error is pushed.
    pub fn on_count_changed(&mut self, listener: Arc<dyn Fn(usize) + Send + Sync>) {
        self.count_changed_listeners.push(listener);
    }

    /// Connects a shared [`DialogErrorModel`] instance to its [`ErrorCallbackRegistry`],
    /// matching `vlc_dialog_provider_set_error_callback(intf, &DialogErrorModel::onError, this)`.
    pub fn bind_shared_callback(model: &Arc<Mutex<Self>>) {
        let registry = {
            let guard = match model.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            guard
                .error_registry
                .as_ref()
                .map(|r| (guard.intf_id, Arc::clone(r)))
        };

        if let Some((intf_id, reg)) = registry {
            let weak = Arc::downgrade(model);
            reg.set_error_callback(
                intf_id,
                Some(Arc::new(move |title: &str, text: &str| {
                    if let Some(strong) = weak.upgrade() {
                        let _ = Self::on_error(&strong, title, text);
                    }
                })),
            );
        }
    }

    /// Returns the item value for `(row, role)`, matching `DialogErrorModel::data`.
    ///
    /// Returns [`VlcValue::Void`] when `row` is out of bounds or `role` is unrecognized.
    pub fn data(&self, row: usize, role: i32) -> VlcValue {
        let Some(entry) = self.data.get(row) else {
            return VlcValue::Void;
        };

        if role == DialogRoles::DialogTitle as i32 {
            VlcValue::String(entry.title.clone())
        } else if role == DialogRoles::DialogText as i32 {
            VlcValue::String(entry.text.clone())
        } else {
            VlcValue::Void
        }
    }

    /// Returns the number of error items, matching `DialogErrorModel::rowCount`.
    pub fn row_count(&self) -> usize {
        self.count()
    }

    /// Returns QML role mappings, matching `DialogErrorModel::roleNames`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::with_capacity(2);
        roles.insert(DialogRoles::DialogTitle as i32, "title");
        roles.insert(DialogRoles::DialogText as i32, "text");
        roles
    }

    /// Static callback entry point matching `DialogErrorModel::onError`.
    pub fn on_error(model: &Arc<Mutex<Self>>, title: &str, text: &str) -> VlcResult<()> {
        let mut guard = model
            .lock()
            .map_err(|_| VlcError::Generic("DialogErrorModel mutex poisoned".to_string()))?;
        guard.push_error(title, text);
        Ok(())
    }

    /// Pushes an error entry constructed from `title` and `message`.
    pub fn push_error(&mut self, title: impl Into<String>, message: impl Into<String>) {
        let error = DialogError::new(title, message);
        self.push_dialog_error(error);
    }

    /// Appends a [`DialogError`], updates repeat tracking and badge count, and emits `countChanged`.
    pub fn push_dialog_error(&mut self, error: DialogError) {
        if self.last_notification_text == error.title {
            self.repeated_notification_count += 1;
        } else {
            self.last_notification_text = error.title.clone();
            self.repeated_notification_count = 1;
        }

        self.data.push(error);

        let badge_number = self.badge_host.badge_number().saturating_add(1);
        self.badge_host.set_badge_number(badge_number);

        self.count_changed_emitted += 1;
        let new_count = self.data.len();
        for listener in &self.count_changed_listeners {
            listener(new_count);
        }
    }

    /// Returns the total number of stored errors (`DialogErrorModel::count`).
    pub fn count(&self) -> usize {
        self.data.len()
    }

    /// Returns the title of the most recent notification (`DialogErrorModel::notificationText`).
    pub fn notification_text(&self) -> &str {
        &self.last_notification_text
    }

    /// Returns the consecutive repeat count (`DialogErrorModel::repeatedMessageCount`).
    pub fn repeated_message_count(&self) -> i32 {
        self.repeated_notification_count
    }

    /// Resets the repeated-message counter and clears the application badge number.
    pub fn reset_repeated_message_count(&mut self) {
        self.repeated_notification_count = 0;
        self.badge_host.set_badge_number(0);
    }

    /// Returns the current badge number reported by the host.
    pub fn badge_number(&self) -> i64 {
        self.badge_host.badge_number()
    }

    /// Returns how many times `countChanged` has been emitted.
    pub fn count_changed_emissions(&self) -> u64 {
        self.count_changed_emitted
    }

    /// Returns an immutable slice of stored [`DialogError`] entries.
    pub fn entries(&self) -> &[DialogError] {
        &self.data
    }
}

impl Drop for DialogErrorModel {
    fn drop(&mut self) {
        if let Some(reg) = &self.error_registry {
            reg.set_error_callback(self.intf_id, None);
        }
        self.badge_host.set_badge_number(0);
    }
}

/// User actions emitted by `VLCDialog` and forwarded to VLC core (`vlc_dialog_id_*`).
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

/// Dialog requests forwarded from VLC core to [`VlcDialogProvider`].
#[derive(Debug, Clone, PartialEq)]
pub enum DialogEvent {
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
        action1: Option<String>,
        action2: Option<String>,
    },
    Progress {
        dialog_id: DialogId,
        title: String,
        text: String,
        indeterminate: bool,
        position: f32,
        cancel: Option<String>,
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

/// Action dispatcher connected to a [`VlcDialogProvider`] by [`VlcDialogModel::set_provider`].
pub trait DialogActionDispatcher: Send + Sync {
    fn post_login(
        &self,
        dialog_id: DialogId,
        username: &str,
        password: &str,
        store: bool,
    ) -> VlcResult<()>;
    fn post_action1(&self, dialog_id: DialogId) -> VlcResult<()>;
    fn post_action2(&self, dialog_id: DialogId) -> VlcResult<()>;
    fn dismiss(&self, dialog_id: DialogId) -> VlcResult<()>;
}

/// Receiver interface for VLC dialog requests, mirroring `VLCDialog` signals.
pub trait VlcDialogProvider: Send + Sync {
    fn on_login(
        &self,
        dialog_id: DialogId,
        title: &str,
        text: &str,
        default_username: &str,
        ask_store: bool,
    );

    fn on_question(
        &self,
        dialog_id: DialogId,
        title: &str,
        text: &str,
        question_type: QuestionType,
        cancel: &str,
        action1: Option<&str>,
        action2: Option<&str>,
    );

    fn on_progress(
        &self,
        dialog_id: DialogId,
        title: &str,
        text: &str,
        indeterminate: bool,
        position: f32,
        cancel: Option<&str>,
    );

    fn on_progress_updated(&self, dialog_id: DialogId, value: f32, text: &str);

    fn on_cancelled(&self, dialog_id: DialogId);

    /// Called when [`VlcDialogModel::set_provider`] connects user-action slots.
    fn connect_actions(&self, _dispatcher: Arc<dyn DialogActionDispatcher>) {}

    /// Called when [`VlcDialogModel::set_provider`] disconnects user-action slots.
    fn disconnect_actions(&self) {}
}

/// Backend interface abstracting `vlc_dialog_*` C functions in pure Rust.
pub trait VlcDialogBackend: Send + Sync {
    /// Registers (`enabled = true`) or clears (`enabled = false`) `vlc_dialog_cbs` for `intf_id`.
    fn set_callbacks(&self, intf_id: u64, enabled: bool);
    /// Mirrors `vlc_dialog_id_post_login`.
    fn post_login(
        &self,
        dialog_id: DialogId,
        username: &str,
        password: &str,
        store: bool,
    ) -> VlcResult<()>;
    /// Mirrors `vlc_dialog_id_post_action`.
    fn post_action(&self, dialog_id: DialogId, action: i32) -> VlcResult<()>;
    /// Mirrors `vlc_dialog_id_dismiss`.
    fn dismiss(&self, dialog_id: DialogId) -> VlcResult<()>;
}

/// In-memory [`VlcDialogBackend`] recording callback registration and posted dialog actions.
#[derive(Debug, Default)]
pub struct InMemoryDialogBackend {
    callbacks_registered: AtomicBool,
    actions: Mutex<Vec<DialogAction>>,
}

impl InMemoryDialogBackend {
    /// Creates an empty [`InMemoryDialogBackend`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether callbacks are currently registered.
    pub fn callbacks_registered(&self) -> bool {
        self.callbacks_registered.load(Ordering::SeqCst)
    }

    /// Returns a snapshot of all recorded [`DialogAction`] items.
    pub fn actions(&self) -> Vec<DialogAction> {
        match self.actions.lock() {
            Ok(g) => g.clone(),
            Err(p) => p.into_inner().clone(),
        }
    }

    /// Drains and returns all recorded [`DialogAction`] items.
    pub fn take_actions(&self) -> Vec<DialogAction> {
        let mut guard = match self.actions.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        std::mem::take(&mut *guard)
    }
}

impl VlcDialogBackend for InMemoryDialogBackend {
    fn set_callbacks(&self, _intf_id: u64, enabled: bool) {
        self.callbacks_registered.store(enabled, Ordering::SeqCst);
    }

    fn post_login(
        &self,
        dialog_id: DialogId,
        username: &str,
        password: &str,
        store: bool,
    ) -> VlcResult<()> {
        if dialog_id.is_null() {
            return Err(VlcError::InvalidArg("null dialog_id".to_string()));
        }
        let mut guard = self
            .actions
            .lock()
            .map_err(|_| VlcError::Generic("backend actions mutex poisoned".to_string()))?;
        guard.push(DialogAction::PostLogin {
            dialog_id,
            username: username.to_string(),
            password: password.to_string(),
            store,
        });
        Ok(())
    }

    fn post_action(&self, dialog_id: DialogId, action: i32) -> VlcResult<()> {
        if dialog_id.is_null() {
            return Err(VlcError::InvalidArg("null dialog_id".to_string()));
        }
        let action_ev = match action {
            1 => DialogAction::PostAction1 { dialog_id },
            2 => DialogAction::PostAction2 { dialog_id },
            other => {
                return Err(VlcError::InvalidArg(format!(
                    "invalid dialog question action: {other}"
                )));
            }
        };
        let mut guard = self
            .actions
            .lock()
            .map_err(|_| VlcError::Generic("backend actions mutex poisoned".to_string()))?;
        guard.push(action_ev);
        Ok(())
    }

    fn dismiss(&self, dialog_id: DialogId) -> VlcResult<()> {
        if dialog_id.is_null() {
            return Err(VlcError::InvalidArg("null dialog_id".to_string()));
        }
        let mut guard = self
            .actions
            .lock()
            .map_err(|_| VlcError::Generic("backend actions mutex poisoned".to_string()))?;
        guard.push(DialogAction::Dismiss { dialog_id });
        Ok(())
    }
}

/// Concrete [`VlcDialogProvider`] implementation mirroring `VLCDialog`.
///
/// Records incoming dialog events and forwards user replies (`post_login`,
/// `post_action1`, `post_action2`, `dismiss`) to the connected [`VlcDialogModel`].
#[derive(Default)]
pub struct VlcDialog {
    events: Mutex<Vec<DialogEvent>>,
    dispatcher: Mutex<Option<Arc<dyn DialogActionDispatcher>>>,
}

impl VlcDialog {
    /// Creates a new [`VlcDialog`] instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Invokes `VLCDialog::post_login` via the connected dispatcher.
    pub fn post_login(
        &self,
        dialog_id: DialogId,
        username: &str,
        password: &str,
        store: bool,
    ) -> VlcResult<()> {
        let disp = self.require_dispatcher()?;
        disp.post_login(dialog_id, username, password, store)
    }

    /// Invokes `VLCDialog::post_action1` via the connected dispatcher.
    pub fn post_action1(&self, dialog_id: DialogId) -> VlcResult<()> {
        let disp = self.require_dispatcher()?;
        disp.post_action1(dialog_id)
    }

    /// Invokes `VLCDialog::post_action2` via the connected dispatcher.
    pub fn post_action2(&self, dialog_id: DialogId) -> VlcResult<()> {
        let disp = self.require_dispatcher()?;
        disp.post_action2(dialog_id)
    }

    /// Invokes `VLCDialog::dismiss` via the connected dispatcher.
    pub fn dismiss(&self, dialog_id: DialogId) -> VlcResult<()> {
        let disp = self.require_dispatcher()?;
        disp.dismiss(dialog_id)
    }

    /// Returns a snapshot of received [`DialogEvent`] items.
    pub fn events(&self) -> Vec<DialogEvent> {
        match self.events.lock() {
            Ok(g) => g.clone(),
            Err(p) => p.into_inner().clone(),
        }
    }

    /// Drains and returns all received [`DialogEvent`] items.
    pub fn take_events(&self) -> Vec<DialogEvent> {
        let mut guard = match self.events.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        std::mem::take(&mut *guard)
    }

    fn require_dispatcher(&self) -> VlcResult<Arc<dyn DialogActionDispatcher>> {
        let guard = self
            .dispatcher
            .lock()
            .map_err(|_| VlcError::Generic("VlcDialog dispatcher mutex poisoned".to_string()))?;
        guard.clone().ok_or(VlcError::NoObj)
    }

    fn push_event(&self, event: DialogEvent) {
        let mut guard = match self.events.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.push(event);
    }
}

impl VlcDialogProvider for VlcDialog {
    fn on_login(
        &self,
        dialog_id: DialogId,
        title: &str,
        text: &str,
        default_username: &str,
        ask_store: bool,
    ) {
        self.push_event(DialogEvent::Login {
            dialog_id,
            title: title.to_string(),
            text: text.to_string(),
            default_username: default_username.to_string(),
            ask_store,
        });
    }

    fn on_question(
        &self,
        dialog_id: DialogId,
        title: &str,
        text: &str,
        question_type: QuestionType,
        cancel: &str,
        action1: Option<&str>,
        action2: Option<&str>,
    ) {
        self.push_event(DialogEvent::Question {
            dialog_id,
            title: title.to_string(),
            text: text.to_string(),
            question_type,
            cancel: cancel.to_string(),
            action1: action1.map(str::to_string),
            action2: action2.map(str::to_string),
        });
    }

    fn on_progress(
        &self,
        dialog_id: DialogId,
        title: &str,
        text: &str,
        indeterminate: bool,
        position: f32,
        cancel: Option<&str>,
    ) {
        self.push_event(DialogEvent::Progress {
            dialog_id,
            title: title.to_string(),
            text: text.to_string(),
            indeterminate,
            position,
            cancel: cancel.map(str::to_string),
        });
    }

    fn on_progress_updated(&self, dialog_id: DialogId, value: f32, text: &str) {
        self.push_event(DialogEvent::ProgressUpdated {
            dialog_id,
            value,
            text: text.to_string(),
        });
    }

    fn on_cancelled(&self, dialog_id: DialogId) {
        self.push_event(DialogEvent::Cancelled { dialog_id });
    }

    fn connect_actions(&self, dispatcher: Arc<dyn DialogActionDispatcher>) {
        let mut guard = match self.dispatcher.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        *guard = Some(dispatcher);
    }

    fn disconnect_actions(&self) {
        let mut guard = match self.dispatcher.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        *guard = None;
    }
}

/// Internal adapter forwarding `VLCDialog` signals to [`VlcDialogBackend`].
struct BackendActionDispatcher {
    backend: Arc<dyn VlcDialogBackend>,
}

impl DialogActionDispatcher for BackendActionDispatcher {
    fn post_login(
        &self,
        dialog_id: DialogId,
        username: &str,
        password: &str,
        store: bool,
    ) -> VlcResult<()> {
        self.backend.post_login(dialog_id, username, password, store)
    }

    fn post_action1(&self, dialog_id: DialogId) -> VlcResult<()> {
        self.backend.post_action(dialog_id, 1)
    }

    fn post_action2(&self, dialog_id: DialogId) -> VlcResult<()> {
        self.backend.post_action(dialog_id, 2)
    }

    fn dismiss(&self, dialog_id: DialogId) -> VlcResult<()> {
        self.backend.dismiss(dialog_id)
    }
}

struct DialogModelState {
    pending_dialog: u32,
    provider: Option<Arc<dyn VlcDialogProvider>>,
    shutting_down: bool,
    provider_changed_count: u64,
}

/// RAII guard ensuring `pending_dialog` is decremented and `pending_dialog_cond`
/// notified on every exit path of [`VlcDialogModel::dialog_callback_timeout`].
struct PendingDialogGuard<'a> {
    model: &'a VlcDialogModel,
}

impl Drop for PendingDialogGuard<'_> {
    fn drop(&mut self) {
        let mut state = match self.model.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        state.pending_dialog = state.pending_dialog.saturating_sub(1);
        drop(state);
        self.model.pending_dialog_cond.notify_one();
    }
}

/// Bridges VLC core dialog callbacks to a [`VlcDialogProvider`] (`VLCDialogModel`).
pub struct VlcDialogModel {
    intf_id: u64,
    owner_thread: ThreadId,
    backend: Arc<dyn VlcDialogBackend>,
    state: Mutex<DialogModelState>,
    provider_wait: Condvar,
    pending_dialog_cond: Condvar,
    provider_changed_cb: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl VlcDialogModel {
    /// Creates a new [`VlcDialogModel`] and registers dialog callbacks on `backend`.
    ///
    /// Mirrors `VLCDialogModel::VLCDialogModel(qt_intf_t *intf, QObject *parent)`.
    pub fn new(intf_id: u64, backend: Arc<dyn VlcDialogBackend>) -> Self {
        backend.set_callbacks(intf_id, true);
        Self {
            intf_id,
            owner_thread: thread::current().id(),
            backend,
            state: Mutex::new(DialogModelState {
                pending_dialog: 0,
                provider: None,
                shutting_down: false,
                provider_changed_count: 0,
            }),
            provider_wait: Condvar::new(),
            pending_dialog_cond: Condvar::new(),
            provider_changed_cb: Mutex::new(None),
        }
    }

    /// Registers a callback invoked when `providerChanged` is emitted.
    pub fn on_provider_changed(&self, callback: Option<Arc<dyn Fn() + Send + Sync>>) {
        let mut guard = match self.provider_changed_cb.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        *guard = callback;
    }

    /// Returns the currently installed provider (`VLCDialogModel::getProvider`).
    pub fn get_provider(&self) -> Option<Arc<dyn VlcDialogProvider>> {
        let guard = match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.provider.clone()
    }

    /// Replaces the active provider, rewiring user-action slots and waking waiting callbacks.
    ///
    /// Mirrors `VLCDialogModel::setProvider(VLCDialog *provider)`.
    pub fn set_provider(&self, provider: Option<Arc<dyn VlcDialogProvider>>) {
        let old_provider = {
            let mut state = match self.state.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            let unchanged = match (&state.provider, &provider) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            };
            if unchanged {
                return;
            }
            let old = state.provider.take();
            state.provider = provider.clone();
            state.provider_changed_count += 1;
            old
        };

        if let Some(old) = old_provider {
            old.disconnect_actions();
        }

        if let Some(new_provider) = provider {
            let dispatcher: Arc<dyn DialogActionDispatcher> = Arc::new(BackendActionDispatcher {
                backend: Arc::clone(&self.backend),
            });
            new_provider.connect_actions(dispatcher);
        }

        self.provider_wait.notify_all();

        let cb = match self.provider_changed_cb.lock() {
            Ok(g) => g.clone(),
            Err(p) => p.into_inner().clone(),
        };
        if let Some(cb) = cb {
            cb();
        }
    }

    /// Returns how many times `providerChanged` has fired.
    pub fn provider_changed_count(&self) -> u64 {
        let state = match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        state.provider_changed_count
    }

    /// Returns the number of currently active/waiting dialog callbacks.
    pub fn pending_dialog_count(&self) -> u32 {
        let state = match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        state.pending_dialog
    }

    /// Blocks until a provider is available (or shutdown occurs) and runs `callback`.
    ///
    /// Mirrors `VLCDialogModel::dialogCallback`, bounded by [`DEFAULT_PROVIDER_WAIT_TIMEOUT`].
    pub fn dialog_callback<F>(&self, dialog_id: DialogId, callback: F) -> VlcResult<()>
    where
        F: FnOnce(&dyn VlcDialogProvider),
    {
        self.dialog_callback_timeout(dialog_id, DEFAULT_PROVIDER_WAIT_TIMEOUT, callback)
    }

    /// Bounded variant of [`Self::dialog_callback`] waiting at most `timeout` for a provider.
    pub fn dialog_callback_timeout<F>(
        &self,
        dialog_id: DialogId,
        timeout: Duration,
        callback: F,
    ) -> VlcResult<()>
    where
        F: FnOnce(&dyn VlcDialogProvider),
    {
        // Declare guard before locking `state` so `state` is never held when `_pending` drops.
        let _pending = PendingDialogGuard { model: self };

        let mut state = match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        state.pending_dialog += 1;

        // Dialogs are synchronous calls; if spawned on the owner/UI thread with no provider,
        // waiting would deadlock, so dismiss immediately.
        if thread::current().id() == self.owner_thread && state.provider.is_none() {
            drop(state);
            let _ = self.backend.dismiss(dialog_id);
            return Ok(());
        }

        let deadline = Instant::now() + timeout;
        while state.provider.is_none() && !state.shutting_down {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                drop(state);
                let _ = self.backend.dismiss(dialog_id);
                return Err(VlcError::Timeout);
            }
            let (guard, wait_res) = match self.provider_wait.wait_timeout(state, remaining) {
                Ok(res) => res,
                Err(p) => p.into_inner(),
            };
            state = guard;
            if wait_res.timed_out() && state.provider.is_none() && !state.shutting_down {
                drop(state);
                let _ = self.backend.dismiss(dialog_id);
                return Err(VlcError::Timeout);
            }
        }

        if state.shutting_down {
            drop(state);
            let _ = self.backend.dismiss(dialog_id);
            return Ok(());
        }

        let provider = state.provider.clone();
        drop(state);

        if let Some(provider) = provider {
            callback(provider.as_ref());
        }
        Ok(())
    }
}

impl Drop for VlcDialogModel {
    fn drop(&mut self) {
        let old_provider = {
            let mut state = match self.state.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.shutting_down = true;
            state.provider.take()
        };

        if let Some(provider) = old_provider {
            provider.disconnect_actions();
        }

        self.provider_wait.notify_all();
        self.backend.set_callbacks(self.intf_id, false);

        let mut state = match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        while state.pending_dialog > 0 {
            let (guard, timeout_res) = match self
                .pending_dialog_cond
                .wait_timeout(state, SHUTDOWN_WAIT_TIMEOUT)
            {
                Ok(res) => res,
                Err(p) => p.into_inner(),
            };
            state = guard;
            if timeout_res.timed_out() && state.pending_dialog > 0 {
                break;
            }
        }
    }
}

/// Callback entry point matching `onDialogLogin` in `dialogmodel.cpp`.
pub fn on_dialog_login(
    model: &VlcDialogModel,
    dialog_id: DialogId,
    title: &str,
    text: &str,
    default_username: &str,
    ask_store: bool,
) -> VlcResult<()> {
    model.dialog_callback(dialog_id, |provider| {
        provider.on_login(dialog_id, title, text, default_username, ask_store);
    })
}

/// Callback entry point matching `onDialogQuestion` in `dialogmodel.cpp`.
#[allow(clippy::too_many_arguments)]
pub fn on_dialog_question(
    model: &VlcDialogModel,
    dialog_id: DialogId,
    title: &str,
    text: &str,
    question_type: QuestionType,
    cancel: &str,
    action1: Option<&str>,
    action2: Option<&str>,
) -> VlcResult<()> {
    model.dialog_callback(dialog_id, |provider| {
        provider.on_question(
            dialog_id,
            title,
            text,
            question_type,
            cancel,
            action1,
            action2,
        );
    })
}

/// Callback entry point matching `onDialogProgress` in `dialogmodel.cpp`.
pub fn on_dialog_progress(
    model: &VlcDialogModel,
    dialog_id: DialogId,
    title: &str,
    text: &str,
    indeterminate: bool,
    position: f32,
    cancel: Option<&str>,
) -> VlcResult<()> {
    model.dialog_callback(dialog_id, |provider| {
        provider.on_progress(dialog_id, title, text, indeterminate, position, cancel);
    })
}

/// Callback entry point matching `onDialogProgressUpdated` in `dialogmodel.cpp`.
pub fn on_dialog_progress_updated(
    model: &VlcDialogModel,
    dialog_id: DialogId,
    value: f32,
    text: &str,
) -> VlcResult<()> {
    model.dialog_callback(dialog_id, |provider| {
        provider.on_progress_updated(dialog_id, value, text);
    })
}

/// Callback entry point matching `onDialogCancelled` in `dialogmodel.cpp`.
pub fn on_dialog_cancelled(model: &VlcDialogModel, dialog_id: DialogId) -> VlcResult<()> {
    model.dialog_callback(dialog_id, |provider| {
        provider.on_cancelled(dialog_id);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[derive(Default)]
    struct TrackingErrorRegistry {
        active_callback: Mutex<Option<ErrorCallback>>,
        register_calls: AtomicUsize,
        unregister_calls: AtomicUsize,
    }

    impl ErrorCallbackRegistry for TrackingErrorRegistry {
        fn set_error_callback(&self, _intf_id: u64, callback: Option<ErrorCallback>) {
            let mut guard = self.active_callback.lock().unwrap();
            if callback.is_some() {
                self.register_calls.fetch_add(1, Ordering::SeqCst);
            } else {
                self.unregister_calls.fetch_add(1, Ordering::SeqCst);
            }
            *guard = callback;
        }
    }

    #[test]
    fn dialog_error_model_roles_repeat_count_and_reset() {
        let mut model = DialogErrorModel::new(1);
        let roles = model.role_names();
        assert_eq!(roles.get(&(DialogRoles::DialogTitle as i32)), Some(&"title"));
        assert_eq!(roles.get(&(DialogRoles::DialogText as i32)), Some(&"text"));
        assert_eq!(model.row_count(), 0);

        model.push_error("Network error", "Connection refused");
        assert_eq!(model.count(), 1);
        assert_eq!(model.notification_text(), "Network error");
        assert_eq!(model.repeated_message_count(), 1);
        assert_eq!(model.badge_number(), 1);

        model.push_error("Network error", "Timed out");
        assert_eq!(model.count(), 2);
        assert_eq!(model.repeated_message_count(), 2);
        assert_eq!(model.badge_number(), 2);

        model.push_error("Codec error", "Unsupported stream");
        assert_eq!(model.count(), 3);
        assert_eq!(model.notification_text(), "Codec error");
        assert_eq!(model.repeated_message_count(), 1);
        assert_eq!(model.badge_number(), 3);

        assert_eq!(
            model.data(1, DialogRoles::DialogText as i32),
            VlcValue::String("Timed out".to_string())
        );
        assert_eq!(model.data(99, DialogRoles::DialogTitle as i32), VlcValue::Void);
        assert_eq!(model.data(0, 999), VlcValue::Void);

        model.reset_repeated_message_count();
        assert_eq!(model.repeated_message_count(), 0);
        assert_eq!(model.badge_number(), 0);
    }

    #[test]
    fn dialog_error_model_bind_and_drop_clears_callback_and_badge() {
        let registry = Arc::new(TrackingErrorRegistry::default());
        let badge_host = Arc::new(InMemoryBadgeHost::new());

        {
            let model = Arc::new(Mutex::new(DialogErrorModel::with_hosts(
                42,
                Some(Arc::clone(&registry) as Arc<dyn ErrorCallbackRegistry>),
                Arc::clone(&badge_host) as Arc<dyn BadgeHost>,
            )));
            DialogErrorModel::bind_shared_callback(&model);
            assert_eq!(registry.register_calls.load(Ordering::SeqCst), 1);

            let cb = registry.active_callback.lock().unwrap().clone().unwrap();
            cb("Audio error", "Device lost");
            assert_eq!(badge_host.badge_number(), 1);
            assert_eq!(model.lock().unwrap().count(), 1);
        }

        assert_eq!(registry.unregister_calls.load(Ordering::SeqCst), 1);
        assert_eq!(badge_host.badge_number(), 0);
    }

    #[test]
    fn dialog_model_owner_thread_without_provider_dismisses_immediately() {
        let backend = Arc::new(InMemoryDialogBackend::new());
        let model = VlcDialogModel::new(7, Arc::clone(&backend) as Arc<dyn VlcDialogBackend>);
        assert!(backend.callbacks_registered());

        let id = DialogId::new(101);
        on_dialog_login(&model, id, "Auth", "Enter credentials", "vlc", true).unwrap();

        assert_eq!(model.pending_dialog_count(), 0);
        assert_eq!(backend.actions(), vec![DialogAction::Dismiss { dialog_id: id }]);

        drop(model);
        assert!(!backend.callbacks_registered());
    }

    #[test]
    fn dialog_model_dispatches_all_events_and_user_actions() {
        let backend = Arc::new(InMemoryDialogBackend::new());
        let model = VlcDialogModel::new(9, Arc::clone(&backend) as Arc<dyn VlcDialogBackend>);
        let provider = Arc::new(VlcDialog::new());

        model.set_provider(Some(Arc::clone(&provider) as Arc<dyn VlcDialogProvider>));
        // Re-setting identical provider is a no-op.
        model.set_provider(Some(Arc::clone(&provider) as Arc<dyn VlcDialogProvider>));
        assert_eq!(model.provider_changed_count(), 1);

        let d1 = DialogId::new(1);
        let d2 = DialogId::new(2);
        let d3 = DialogId::new(3);

        on_dialog_login(&model, d1, "Login", "Who?", "alice", false).unwrap();
        on_dialog_question(
            &model,
            d2,
            "Confirm",
            "Proceed?",
            QuestionType::Warning,
            "Cancel",
            Some("Yes"),
            Some("No"),
        )
        .unwrap();
        on_dialog_progress(&model, d3, "Indexing", "Working", false, 0.25, Some("Stop")).unwrap();
        on_dialog_progress_updated(&model, d3, 0.75, "Almost done").unwrap();
        on_dialog_cancelled(&model, d3).unwrap();

        let events = provider.take_events();
        assert_eq!(events.len(), 5);
        assert!(matches!(
            &events[1],
            DialogEvent::Question {
                question_type: QuestionType::Warning,
                action1: Some(a1),
                action2: Some(a2),
                ..
            } if a1 == "Yes" && a2 == "No"
        ));

        provider.post_login(d1, "alice", "secret", true).unwrap();
        provider.post_action1(d2).unwrap();
        provider.post_action2(d2).unwrap();
        provider.dismiss(d3).unwrap();

        assert_eq!(
            backend.take_actions(),
            vec![
                DialogAction::PostLogin {
                    dialog_id: d1,
                    username: "alice".to_string(),
                    password: "secret".to_string(),
                    store: true,
                },
                DialogAction::PostAction1 { dialog_id: d2 },
                DialogAction::PostAction2 { dialog_id: d2 },
                DialogAction::Dismiss { dialog_id: d3 },
            ]
        );

        model.set_provider(None);
        assert_eq!(model.provider_changed_count(), 2);
        assert_eq!(provider.dismiss(d3), Err(VlcError::NoObj));
    }

    #[test]
    fn dialog_model_worker_waits_for_provider_and_handles_timeout() {
        let backend = Arc::new(InMemoryDialogBackend::new());
        let model = Arc::new(VlcDialogModel::new(
            12,
            Arc::clone(&backend) as Arc<dyn VlcDialogBackend>,
        ));

        // Short timeout from a worker thread with no provider must dismiss and return Timeout.
        let timeout_model = Arc::clone(&model);
        let timeout_id = DialogId::new(55);
        let handle_timeout = thread::spawn(move || {
            timeout_model.dialog_callback_timeout(
                timeout_id,
                Duration::from_millis(2),
                |_| {},
            )
        });
        assert_eq!(handle_timeout.join().unwrap(), Err(VlcError::Timeout));
        assert_eq!(
            backend.take_actions(),
            vec![DialogAction::Dismiss {
                dialog_id: timeout_id
            }]
        );

        // Worker thread waits for provider and wakes immediately upon `set_provider`.
        let worker_model = Arc::clone(&model);
        let dialog_id = DialogId::new(77);
        let handle = thread::spawn(move || {
            on_dialog_cancelled(&worker_model, dialog_id)
        });

        let provider = Arc::new(VlcDialog::new());
        model.set_provider(Some(Arc::clone(&provider) as Arc<dyn VlcDialogProvider>));
        handle.join().unwrap().unwrap();

        assert_eq!(
            provider.take_events(),
            vec![DialogEvent::Cancelled { dialog_id }]
        );
    }
}
