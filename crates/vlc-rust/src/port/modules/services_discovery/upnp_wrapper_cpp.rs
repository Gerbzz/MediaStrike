//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/upnp-wrapper.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/services_discovery/upnp-wrapper.cpp` (paired with `upnp-wrapper.hpp`)
//! - Copyright © 2004-2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides a process-wide thread-safe singleton wrapper (`UpnpInstanceWrapper` /
//! `UpnpInstanceManager`) around the UPnP control-point runtime, managing reference
//! counting (`get` / `release`), interface selection (`miface` / preferred adapter),
//! parser/content-length initialization, listener registration (`add_listener` /
//! `remove_listener`), and event callback dispatch (`callback`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// Sentinel value representing an unregistered UPnP client handle (`-1` in `libupnp`).
pub const INVALID_UPNP_CLIENT_HANDLE: UpnpClientHandle = -1;

/// `libupnp` success status code (`UPNP_E_SUCCESS`).
pub const UPNP_E_SUCCESS: i32 = 0;

/// `libupnp` invalid handle error (`UPNP_E_INVALID_HANDLE`).
pub const UPNP_E_INVALID_HANDLE: i32 = -100;

/// `libupnp` invalid parameter error (`UPNP_E_INVALID_PARAM`).
pub const UPNP_E_INVALID_PARAM: i32 = -101;

/// `libupnp` out-of-memory error (`UPNP_E_OUTOF_MEMORY`).
pub const UPNP_E_OUTOF_MEMORY: i32 = -104;

/// `libupnp` already-initialized error (`UPNP_E_INIT`).
pub const UPNP_E_INIT: i32 = -105;

/// `libupnp` library already finished / not initialized (`UPNP_E_FINISH`).
pub const UPNP_E_FINISH: i32 = -116;

/// `libupnp` initialization failed error (`UPNP_E_INIT_FAILED`).
pub const UPNP_E_INIT_FAILED: i32 = -117;

/// `libupnp` internal error (`UPNP_E_INTERNAL_ERROR`).
pub const UPNP_E_INTERNAL_ERROR: i32 = -911;

/// Default maximum SOAP/HTTP content length passed to `UpnpSetMaxContentLength(INT_MAX)`.
pub const UPNP_DEFAULT_MAX_CONTENT_LENGTH: usize = i32::MAX as usize;

/// Default UPnP port (`0` lets `UpnpInit2` pick an ephemeral/default port).
pub const UPNP_DEFAULT_PORT: u16 = 0;

/// VLC config variable name for forcing the multicast network interface (`"miface"`).
pub const UPNP_MIFACE_VAR: &str = "miface";

/// Client handle type corresponding to `UpnpClient_Handle`.
pub type UpnpClientHandle = i32;

/// Returns a human-readable error message matching `UpnpGetErrorMessage(int)`.
pub fn upnp_get_error_message(err_code: i32) -> &'static str {
    match err_code {
        UPNP_E_SUCCESS => "UPNP_E_SUCCESS",
        UPNP_E_INVALID_HANDLE => "UPNP_E_INVALID_HANDLE",
        UPNP_E_INVALID_PARAM => "UPNP_E_INVALID_PARAM",
        UPNP_E_OUTOF_MEMORY => "UPNP_E_OUTOF_MEMORY",
        UPNP_E_INIT => "UPNP_E_INIT",
        UPNP_E_FINISH => "UPNP_E_FINISH",
        UPNP_E_INIT_FAILED => "UPNP_E_INIT_FAILED",
        UPNP_E_INTERNAL_ERROR => "UPNP_E_INTERNAL_ERROR",
        _ => "Unknown UPnP error",
    }
}

/// UPnP callback event kind corresponding to `Upnp_EventType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UpnpEventType {
    ControlActionRequest,
    ControlActionComplete,
    ControlGetVarRequest,
    ControlGetVarComplete,
    DiscoveryAdvertisementAlive,
    DiscoveryAdvertisementByeBye,
    DiscoverySearchResult,
    DiscoverySearchTimeout,
    EventSubscriptionRequest,
    EventReceived,
    EventRenewalComplete,
    EventSubscriptionComplete,
    EventAutorizationRequest,
    Other(i32),
}

/// Safe pure-Rust representation of an event payload (`UpnpEventPtr` in `libupnp`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UpnpEvent {
    pub err_code: i32,
    pub device_id: Option<String>,
    pub service_id: Option<String>,
    pub location: Option<String>,
    pub sid: Option<String>,
    pub expires: Option<i32>,
    pub attributes: HashMap<String, VlcValue>,
}

impl UpnpEvent {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_device(device_id: impl Into<String>, location: impl Into<String>) -> Self {
        Self {
            device_id: Some(device_id.into()),
            location: Some(location.into()),
            ..Self::default()
        }
    }
}

/// Listener interface corresponding to `UpnpInstanceWrapper::Listener`.
pub trait UpnpListener: Send + Sync {
    /// Invoked when the UPnP control point receives an event (`Listener::onEvent`).
    fn on_event(
        &self,
        event_type: UpnpEventType,
        event: &UpnpEvent,
        user_data: Option<&VlcValue>,
    ) -> i32;
}

/// Shared listener handle corresponding to `UpnpInstanceWrapper::ListenerPtr`.
pub type ListenerPtr = Arc<dyn UpnpListener>;

/// Log severity emitted during UPnP initialization.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UpnpLogLevel {
    Info,
    Error,
    Debug,
}

/// Captured diagnostic log entry matching `msg_Info` / `msg_Err`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UpnpLogEntry {
    pub level: UpnpLogLevel,
    pub message: String,
}

/// Abstraction over `vlc_object_t *p_obj` used by `UpnpInstanceWrapper::get`.
pub trait UpnpObjectContext {
    /// Reads an inherited string variable (`var_InheritString(p_obj, name)`).
    fn inherit_string(&self, name: &str) -> Option<String>;

    /// Selects the platform's default multicast-capable interface (`getPreferedAdapter()`).
    fn preferred_adapter(&self) -> Option<String> {
        None
    }

    /// Emits a VLC diagnostic message (`msg_Info` / `msg_Err`).
    fn log(&self, _level: UpnpLogLevel, _message: &str) {}
}

/// Concrete `UpnpObjectContext` implementation for standalone and test usage.
#[derive(Debug, Default)]
pub struct SimpleUpnpObjectContext {
    vars: HashMap<String, String>,
    preferred: Option<String>,
    logs: Mutex<Vec<UpnpLogEntry>>,
}

impl SimpleUpnpObjectContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_var(mut self, key: impl Into<String>, val: impl Into<String>) -> Self {
        self.vars.insert(key.into(), val.into());
        self
    }

    pub fn with_preferred_adapter(mut self, adapter: impl Into<String>) -> Self {
        self.preferred = Some(adapter.into());
        self
    }

    pub fn logs(&self) -> Vec<UpnpLogEntry> {
        self.logs
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

impl UpnpObjectContext for SimpleUpnpObjectContext {
    fn inherit_string(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }

    fn preferred_adapter(&self) -> Option<String> {
        self.preferred.clone()
    }

    fn log(&self, level: UpnpLogLevel, message: &str) {
        if let Ok(mut guard) = self.logs.lock() {
            guard.push(UpnpLogEntry {
                level,
                message: message.to_string(),
            });
        }
    }
}

/// Backend operations mirroring the `libupnp` / `ixml` C calls in `upnp-wrapper.cpp`.
pub trait UpnpLibraryOps: Send + Sync {
    /// Initializes `libupnp` on the given interface and port (`UpnpInit2`).
    fn upnp_init2(&self, iface: Option<&str>, port: u16) -> i32;

    /// Configures relaxed XML parsing (`ixmlRelaxParser`).
    fn ixml_relax_parser(&self, error_char: i32);

    /// Registers a control point client and returns its handle (`UpnpRegisterClient`).
    fn upnp_register_client(&self, user_data: Option<VlcValue>) -> Result<UpnpClientHandle, i32>;

    /// Sets maximum SOAP/HTTP content length (`UpnpSetMaxContentLength`).
    fn upnp_set_max_content_length(&self, max_len: usize) -> i32;

    /// Unregisters a control point client (`UpnpUnRegisterClient`).
    fn upnp_unregister_client(&self, handle: UpnpClientHandle) -> i32;

    /// Shuts down `libupnp` (`UpnpFinish`).
    fn upnp_finish(&self) -> i32;
}

/// Snapshot of `InMemoryUpnpLibrary` internal state for diagnostics and verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InMemoryUpnpState {
    pub initialized: bool,
    pub active_interface: Option<String>,
    pub port: u16,
    pub relax_parser: i32,
    pub registered_handle: Option<UpnpClientHandle>,
    pub max_content_length: usize,
    pub init_calls: usize,
    pub register_calls: usize,
    pub unregister_calls: usize,
    pub finish_calls: usize,
}

impl Default for InMemoryUpnpState {
    fn default() -> Self {
        Self {
            initialized: false,
            active_interface: None,
            port: 0,
            relax_parser: 0,
            registered_handle: None,
            max_content_length: 0,
            init_calls: 0,
            register_calls: 0,
            unregister_calls: 0,
            finish_calls: 0,
        }
    }
}

/// Optional fault-injection hooks for `InMemoryUpnpLibrary`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UpnpFaultPlan {
    pub init_error: Option<i32>,
    pub register_error: Option<i32>,
    pub max_content_length_error: Option<i32>,
}

/// Pure-Rust in-memory simulation of the `libupnp` / `ixml` runtime state machine.
#[derive(Debug)]
pub struct InMemoryUpnpLibrary {
    inner: Mutex<InMemoryLibraryInner>,
}

#[derive(Debug)]
struct InMemoryLibraryInner {
    state: InMemoryUpnpState,
    next_handle: UpnpClientHandle,
    faults: UpnpFaultPlan,
}

impl Default for InMemoryUpnpLibrary {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryUpnpLibrary {
    pub fn new() -> Self {
        Self::with_faults(UpnpFaultPlan::default())
    }

    pub fn with_faults(faults: UpnpFaultPlan) -> Self {
        Self {
            inner: Mutex::new(InMemoryLibraryInner {
                state: InMemoryUpnpState::default(),
                next_handle: 1,
                faults,
            }),
        }
    }

    pub fn set_faults(&self, faults: UpnpFaultPlan) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.faults = faults;
        }
    }

    pub fn snapshot(&self) -> InMemoryUpnpState {
        self.inner
            .lock()
            .map(|guard| guard.state.clone())
            .unwrap_or_default()
    }
}

impl UpnpLibraryOps for InMemoryUpnpLibrary {
    fn upnp_init2(&self, iface: Option<&str>, port: u16) -> i32 {
        let Ok(mut guard) = self.inner.lock() else {
            return UPNP_E_INTERNAL_ERROR;
        };
        guard.state.init_calls += 1;
        if let Some(err) = guard.faults.init_error {
            return err;
        }
        if guard.state.initialized {
            return UPNP_E_INIT;
        }
        guard.state.initialized = true;
        guard.state.active_interface = iface.map(str::to_string);
        guard.state.port = port;
        UPNP_E_SUCCESS
    }

    fn ixml_relax_parser(&self, error_char: i32) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.state.relax_parser = error_char;
        }
    }

    fn upnp_register_client(&self, _user_data: Option<VlcValue>) -> Result<UpnpClientHandle, i32> {
        let Ok(mut guard) = self.inner.lock() else {
            return Err(UPNP_E_INTERNAL_ERROR);
        };
        guard.state.register_calls += 1;
        if let Some(err) = guard.faults.register_error {
            return Err(err);
        }
        if !guard.state.initialized {
            return Err(UPNP_E_FINISH);
        }
        let handle = guard.next_handle;
        guard.next_handle = guard.next_handle.saturating_add(1);
        guard.state.registered_handle = Some(handle);
        Ok(handle)
    }

    fn upnp_set_max_content_length(&self, max_len: usize) -> i32 {
        let Ok(mut guard) = self.inner.lock() else {
            return UPNP_E_INTERNAL_ERROR;
        };
        if let Some(err) = guard.faults.max_content_length_error {
            return err;
        }
        if !guard.state.initialized {
            return UPNP_E_FINISH;
        }
        guard.state.max_content_length = max_len;
        UPNP_E_SUCCESS
    }

    fn upnp_unregister_client(&self, handle: UpnpClientHandle) -> i32 {
        let Ok(mut guard) = self.inner.lock() else {
            return UPNP_E_INTERNAL_ERROR;
        };
        guard.state.unregister_calls += 1;
        if handle == INVALID_UPNP_CLIENT_HANDLE {
            return UPNP_E_INVALID_HANDLE;
        }
        if guard.state.registered_handle == Some(handle) {
            guard.state.registered_handle = None;
            UPNP_E_SUCCESS
        } else {
            UPNP_E_INVALID_HANDLE
        }
    }

    fn upnp_finish(&self) -> i32 {
        let Ok(mut guard) = self.inner.lock() else {
            return UPNP_E_INTERNAL_ERROR;
        };
        guard.state.finish_calls += 1;
        if !guard.state.initialized {
            return UPNP_E_FINISH;
        }
        guard.state.initialized = false;
        guard.state.active_interface = None;
        guard.state.registered_handle = None;
        guard.state.max_content_length = 0;
        UPNP_E_SUCCESS
    }
}

struct ActiveInstance {
    handle: UpnpClientHandle,
    refcount: usize,
    library: Arc<dyn UpnpLibraryOps>,
}

impl ActiveInstance {
    fn new(library: Arc<dyn UpnpLibraryOps>) -> Self {
        Self {
            handle: INVALID_UPNP_CLIENT_HANDLE,
            refcount: 0,
            library,
        }
    }
}

impl Drop for ActiveInstance {
    fn drop(&mut self) {
        let _ = self.library.upnp_unregister_client(self.handle);
        let _ = self.library.upnp_finish();
    }
}

struct ManagerState {
    instance: Option<ActiveInstance>,
    listeners: Vec<ListenerPtr>,
}

/// Thread-safe singleton manager implementing the logic of `UpnpInstanceWrapper`.
pub struct UpnpInstanceManager<L: UpnpLibraryOps = InMemoryUpnpLibrary> {
    library: Arc<L>,
    state: Mutex<ManagerState>,
}

impl<L: UpnpLibraryOps + 'static> UpnpInstanceManager<L> {
    /// Creates a new `UpnpInstanceManager` backed by `library`.
    pub fn new(library: L) -> Self {
        Self {
            library: Arc::new(library),
            state: Mutex::new(ManagerState {
                instance: None,
                listeners: Vec::new(),
            }),
        }
    }

    /// Returns a reference to the underlying `UpnpLibraryOps` backend.
    pub fn library(&self) -> &L {
        &self.library
    }

    /// Mirrors `UpnpInstanceWrapper::get(vlc_object_t *p_obj)`.
    ///
    /// Lazily initializes `libupnp` on the first reference, resolves `"miface"` or
    /// falls back to `preferred_adapter()`, relaxes the IXML parser, registers the
    /// client callback handle, sets `UpnpSetMaxContentLength(INT_MAX)`, and
    /// increments the singleton reference count.
    pub fn get(&self, obj: &dyn UpnpObjectContext) -> VlcResult<UpnpClientHandle> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("UPnP mutex poisoned".to_string()))?;

        if guard.instance.is_none() {
            let mut instance = ActiveInstance::new(Arc::clone(&self.library) as Arc<dyn UpnpLibraryOps>);

            let net_iface = obj
                .inherit_string(UPNP_MIFACE_VAR)
                .or_else(|| obj.preferred_adapter());

            obj.log(
                UpnpLogLevel::Info,
                &format!(
                    "Initializing libupnp on '{}' interface",
                    net_iface.as_deref().unwrap_or("default")
                ),
            );

            let res = self.library.upnp_init2(net_iface.as_deref(), UPNP_DEFAULT_PORT);
            if res != UPNP_E_SUCCESS {
                obj.log(
                    UpnpLogLevel::Error,
                    &format!("Initialization failed: {}", upnp_get_error_message(res)),
                );
                return Err(VlcError::Generic(format!(
                    "Initialization failed: {}",
                    upnp_get_error_message(res)
                )));
            }

            self.library.ixml_relax_parser(1);

            // Register a control point
            match self.library.upnp_register_client(None) {
                Ok(handle) => {
                    instance.handle = handle;
                }
                Err(err) => {
                    obj.log(
                        UpnpLogLevel::Error,
                        &format!(
                            "Client registration failed: {}",
                            upnp_get_error_message(err)
                        ),
                    );
                    return Err(VlcError::Generic(format!(
                        "Client registration failed: {}",
                        upnp_get_error_message(err)
                    )));
                }
            }

            // libupnp does not treat a maximum content length of 0 as unlimited
            // until 64dedf (~ pupnp v1.6.7) and provides no sane way to discriminate
            // between versions.
            let res = self
                .library
                .upnp_set_max_content_length(UPNP_DEFAULT_MAX_CONTENT_LENGTH);
            if res != UPNP_E_SUCCESS {
                obj.log(
                    UpnpLogLevel::Error,
                    &format!(
                        "Failed to set maximum content length: {}",
                        upnp_get_error_message(res)
                    ),
                );
                return Err(VlcError::Generic(format!(
                    "Failed to set maximum content length: {}",
                    upnp_get_error_message(res)
                )));
            }

            guard.instance = Some(instance);
        }

        let active = guard
            .instance
            .as_mut()
            .ok_or(VlcError::NoObj)?;
        active.refcount = active.refcount.saturating_add(1);
        Ok(active.handle)
    }

    /// Mirrors `UpnpInstanceWrapper::release()`.
    ///
    /// Decrements the reference count and tears down the singleton instance
    /// (`UpnpUnRegisterClient` + `UpnpFinish`) when it reaches zero.
    /// Returns `Ok(true)` if the singleton was torn down, `Ok(false)` if references remain.
    pub fn release(&self) -> VlcResult<bool> {
        let mut to_drop: Option<ActiveInstance> = None;
        {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("UPnP mutex poisoned".to_string()))?;

            let active = guard.instance.as_mut().ok_or(VlcError::NoObj)?;
            if active.refcount > 0 {
                active.refcount -= 1;
            }
            if active.refcount == 0 {
                to_drop = guard.instance.take();
            }
        }
        let destroyed = to_drop.is_some();
        drop(to_drop);
        Ok(destroyed)
    }

    /// Mirrors `UpnpInstanceWrapper::handle() const`.
    pub fn handle(&self) -> UpnpClientHandle {
        self.state
            .lock()
            .ok()
            .and_then(|guard| guard.instance.as_ref().map(|inst| inst.handle))
            .unwrap_or(INVALID_UPNP_CLIENT_HANDLE)
    }

    /// Returns the current singleton reference count (`0` when uninitialized).
    pub fn refcount(&self) -> usize {
        self.state
            .lock()
            .ok()
            .and_then(|guard| guard.instance.as_ref().map(|inst| inst.refcount))
            .unwrap_or(0)
    }

    /// Mirrors `UpnpInstanceWrapper::Callback(...)`.
    ///
    /// Snapshots registered listeners under `s_lock` and invokes each listener's
    /// `on_event` method in registration order, returning `UPNP_E_SUCCESS` (`0`).
    pub fn callback(
        &self,
        event_type: UpnpEventType,
        event: &UpnpEvent,
        user_data: Option<&VlcValue>,
    ) -> i32 {
        let snapshot: Vec<ListenerPtr> = {
            let Ok(guard) = self.state.lock() else {
                return UPNP_E_INTERNAL_ERROR;
            };
            guard.listeners.clone()
        };

        for listener in snapshot {
            let _ = listener.on_event(event_type, event, user_data);
        }
        UPNP_E_SUCCESS
    }

    /// Mirrors `UpnpInstanceWrapper::addListener(ListenerPtr)`.
    ///
    /// Adds `listener` if an identical `Arc` pointer is not already registered.
    pub fn add_listener(&self, listener: ListenerPtr) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("UPnP mutex poisoned".to_string()))?;

        let already_present = guard
            .listeners
            .iter()
            .any(|existing| Arc::ptr_eq(existing, &listener));
        if !already_present {
            guard.listeners.push(listener);
        }
        Ok(())
    }

    /// Mirrors `UpnpInstanceWrapper::removeListener(ListenerPtr)`.
    ///
    /// Removes `listener` if present (matched by `Arc::ptr_eq`).
    pub fn remove_listener(&self, listener: &ListenerPtr) -> VlcResult<bool> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("UPnP mutex poisoned".to_string()))?;

        if let Some(pos) = guard
            .listeners
            .iter()
            .position(|existing| Arc::ptr_eq(existing, listener))
        {
            guard.listeners.remove(pos);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Returns the number of currently registered listeners.
    pub fn listener_count(&self) -> usize {
        self.state
            .lock()
            .map(|guard| guard.listeners.len())
            .unwrap_or(0)
    }
}

fn global_manager() -> &'static UpnpInstanceManager<InMemoryUpnpLibrary> {
    static INSTANCE: OnceLock<UpnpInstanceManager<InMemoryUpnpLibrary>> = OnceLock::new();
    INSTANCE.get_or_init(|| UpnpInstanceManager::new(InMemoryUpnpLibrary::new()))
}

/// Process-wide UPnP singleton facade matching C++ `UpnpInstanceWrapper`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct UpnpInstanceWrapper {
    handle: UpnpClientHandle,
}

impl UpnpInstanceWrapper {
    /// Acquires the global `UpnpInstanceWrapper` singleton, incrementing its reference count.
    pub fn get(obj: &dyn UpnpObjectContext) -> VlcResult<Self> {
        let handle = global_manager().get(obj)?;
        Ok(Self { handle })
    }

    /// Releases a reference to the global `UpnpInstanceWrapper` singleton.
    pub fn release(self) -> VlcResult<bool> {
        global_manager().release()
    }

    /// Returns the `UpnpClientHandle` associated with this wrapper (`m_handle`).
    pub const fn handle(&self) -> UpnpClientHandle {
        self.handle
    }

    /// Registers a listener on the global listener list (`UpnpInstanceWrapper::addListener`).
    pub fn add_listener(&self, listener: ListenerPtr) -> VlcResult<()> {
        global_manager().add_listener(listener)
    }

    /// Unregisters a listener from the global listener list (`UpnpInstanceWrapper::removeListener`).
    pub fn remove_listener(&self, listener: &ListenerPtr) -> VlcResult<bool> {
        global_manager().remove_listener(listener)
    }

    /// Dispatches a UPnP event to all globally registered listeners (`UpnpInstanceWrapper::Callback`).
    pub fn callback(
        event_type: UpnpEventType,
        event: &UpnpEvent,
        user_data: Option<&VlcValue>,
    ) -> i32 {
        global_manager().callback(event_type, event, user_data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingListener {
        events: Mutex<Vec<(UpnpEventType, UpnpEvent, Option<VlcValue>)>>,
    }

    impl RecordingListener {
        fn new() -> Self {
            Self {
                events: Mutex::new(Vec::new()),
            }
        }

        fn recorded(&self) -> Vec<(UpnpEventType, UpnpEvent, Option<VlcValue>)> {
            self.events.lock().map(|g| g.clone()).unwrap_or_default()
        }
    }

    impl UpnpListener for RecordingListener {
        fn on_event(
            &self,
            event_type: UpnpEventType,
            event: &UpnpEvent,
            user_data: Option<&VlcValue>,
        ) -> i32 {
            if let Ok(mut guard) = self.events.lock() {
                guard.push((event_type, event.clone(), user_data.cloned()));
            }
            UPNP_E_SUCCESS
        }
    }

    #[test]
    fn singleton_refcount_and_interface_selection() {
        let mgr = UpnpInstanceManager::new(InMemoryUpnpLibrary::new());
        assert_eq!(mgr.handle(), INVALID_UPNP_CLIENT_HANDLE);
        assert_eq!(mgr.refcount(), 0);

        let ctx1 = SimpleUpnpObjectContext::new().with_preferred_adapter("en0");
        let h1 = mgr.get(&ctx1).expect("first get should succeed");
        assert!(h1 > 0);
        assert_eq!(mgr.handle(), h1);
        assert_eq!(mgr.refcount(), 1);

        let snap = mgr.library().snapshot();
        assert!(snap.initialized);
        assert_eq!(snap.active_interface.as_deref(), Some("en0"));
        assert_eq!(snap.relax_parser, 1);
        assert_eq!(snap.max_content_length, UPNP_DEFAULT_MAX_CONTENT_LENGTH);
        assert!(ctx1
            .logs()
            .iter()
            .any(|e| e.level == UpnpLogLevel::Info && e.message.contains("'en0'")));

        // Second get reuses singleton and increments refcount without reinitializing.
        let ctx2 = SimpleUpnpObjectContext::new().with_var(UPNP_MIFACE_VAR, "wlan0");
        let h2 = mgr.get(&ctx2).expect("second get should reuse singleton");
        assert_eq!(h1, h2);
        assert_eq!(mgr.refcount(), 2);
        assert_eq!(mgr.library().snapshot().init_calls, 1);

        // First release decrements refcount but keeps instance alive.
        assert_eq!(mgr.release().expect("first release"), false);
        assert_eq!(mgr.refcount(), 1);
        assert!(mgr.library().snapshot().initialized);

        // Second release tears down singleton.
        assert_eq!(mgr.release().expect("second release"), true);
        assert_eq!(mgr.refcount(), 0);
        assert_eq!(mgr.handle(), INVALID_UPNP_CLIENT_HANDLE);
        let after = mgr.library().snapshot();
        assert!(!after.initialized);
        assert_eq!(after.unregister_calls, 1);
        assert_eq!(after.finish_calls, 1);

        // Next get honors explicit miface override on fresh initialization.
        let h3 = mgr.get(&ctx2).expect("re-init with miface");
        assert_ne!(h3, h1);
        assert_eq!(
            mgr.library().snapshot().active_interface.as_deref(),
            Some("wlan0")
        );
        assert_eq!(mgr.release().expect("final release"), true);
    }

    #[test]
    fn initialization_and_registration_failures_clean_up() {
        // 1. UpnpInit2 failure
        let mgr = UpnpInstanceManager::new(InMemoryUpnpLibrary::with_faults(UpnpFaultPlan {
            init_error: Some(UPNP_E_INIT_FAILED),
            ..Default::default()
        }));
        let ctx = SimpleUpnpObjectContext::new();
        assert!(mgr.get(&ctx).is_err());
        assert_eq!(mgr.refcount(), 0);
        assert_eq!(mgr.handle(), INVALID_UPNP_CLIENT_HANDLE);
        assert!(ctx
            .logs()
            .iter()
            .any(|e| e.level == UpnpLogLevel::Error && e.message.contains("Initialization failed")));
        assert_eq!(mgr.library().snapshot().finish_calls, 1);

        // 2. UpnpRegisterClient failure
        let mgr = UpnpInstanceManager::new(InMemoryUpnpLibrary::with_faults(UpnpFaultPlan {
            register_error: Some(UPNP_E_OUTOF_MEMORY),
            ..Default::default()
        }));
        assert!(mgr.get(&ctx).is_err());
        assert_eq!(mgr.refcount(), 0);
        let snap = mgr.library().snapshot();
        assert!(!snap.initialized);
        assert_eq!(snap.unregister_calls, 1);
        assert_eq!(snap.finish_calls, 1);

        // 3. UpnpSetMaxContentLength failure
        let mgr = UpnpInstanceManager::new(InMemoryUpnpLibrary::with_faults(UpnpFaultPlan {
            max_content_length_error: Some(UPNP_E_INVALID_PARAM),
            ..Default::default()
        }));
        assert!(mgr.get(&ctx).is_err());
        assert_eq!(mgr.refcount(), 0);
        let snap = mgr.library().snapshot();
        assert!(!snap.initialized);
        assert_eq!(snap.registered_handle, None);
        assert_eq!(snap.unregister_calls, 1);
        assert_eq!(snap.finish_calls, 1);
    }

    #[test]
    fn listener_deduplication_dispatch_and_removal() {
        let mgr = UpnpInstanceManager::new(InMemoryUpnpLibrary::new());
        let l1_concrete = Arc::new(RecordingListener::new());
        let l2_concrete = Arc::new(RecordingListener::new());
        let l1: ListenerPtr = l1_concrete.clone();
        let l2: ListenerPtr = l2_concrete.clone();

        mgr.add_listener(l1.clone()).unwrap();
        mgr.add_listener(l1.clone()).unwrap(); // duplicate ignored
        mgr.add_listener(l2.clone()).unwrap();
        assert_eq!(mgr.listener_count(), 2);

        let ev = UpnpEvent::with_device("uuid:1234", "http://192.168.1.10:8080/desc.xml");
        let ud = VlcValue::String("ctx".to_string());
        let rc = mgr.callback(UpnpEventType::DiscoverySearchResult, &ev, Some(&ud));
        assert_eq!(rc, UPNP_E_SUCCESS);
        assert_eq!(l1_concrete.recorded().len(), 1);
        assert_eq!(l2_concrete.recorded().len(), 1);

        assert!(mgr.remove_listener(&l1).unwrap());
        assert!(!mgr.remove_listener(&l1).unwrap());
        assert_eq!(mgr.listener_count(), 1);

        let rc2 = mgr.callback(UpnpEventType::DiscoveryAdvertisementByeBye, &ev, None);
        assert_eq!(rc2, UPNP_E_SUCCESS);
        assert_eq!(l1_concrete.recorded().len(), 1);
        assert_eq!(l2_concrete.recorded().len(), 2);
    }

    #[test]
    fn global_wrapper_roundtrip() {
        let ctx = SimpleUpnpObjectContext::new();
        let wrapper = UpnpInstanceWrapper::get(&ctx).expect("global get");
        assert!(wrapper.handle() > 0);

        let listener_concrete = Arc::new(RecordingListener::new());
        let listener: ListenerPtr = listener_concrete.clone();
        wrapper.add_listener(listener.clone()).unwrap();

        let ev = UpnpEvent::new();
        assert_eq!(
            UpnpInstanceWrapper::callback(UpnpEventType::DiscoverySearchTimeout, &ev, None),
            UPNP_E_SUCCESS
        );
        assert_eq!(listener_concrete.recorded().len(), 1);

        assert!(wrapper.remove_listener(&listener).unwrap());
        assert!(wrapper.release().unwrap());
    }
}
