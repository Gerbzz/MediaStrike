//! Pure-Rust port of `videolan/vlc` `modules/audio_output/vlc_pipewire.h`.
//!
//! Original C header copyright (C) 2022 Rémi Denis-Courmont.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! Provides common PipeWire context management, thread-loop recursive locking
//! and condition-variable signaling, structured logging, registry event
//! listener registration, and stream creation primitives.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// VLC log priority: informational message (`VLC_MSG_INFO`).
pub const VLC_MSG_INFO: i32 = 0;
/// VLC log priority: error message (`VLC_MSG_ERR`).
pub const VLC_MSG_ERR: i32 = 1;
/// VLC log priority: warning message (`VLC_MSG_WARN`).
pub const VLC_MSG_WARN: i32 = 2;
/// VLC log priority: debug message (`VLC_MSG_DBG`).
pub const VLC_MSG_DBG: i32 = 3;

/// Minimum PipeWire runtime version required by VLC (`0.3.49`).
pub const VLC_PW_MIN_VERSION: &str = "0.3.49";

/// PipeWire / VLC message priority level.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VlcPwLogPrio {
    Info = 0,
    Err = 1,
    Warn = 2,
    Dbg = 3,
}

impl VlcPwLogPrio {
    /// Converts a raw VLC `int prio` constant into a `VlcPwLogPrio`.
    pub const fn from_raw(prio: i32) -> Self {
        match prio {
            VLC_MSG_ERR => Self::Err,
            VLC_MSG_WARN => Self::Warn,
            VLC_MSG_DBG => Self::Dbg,
            _ => Self::Info,
        }
    }

    /// Returns the raw integer priority matching VLC `VLC_MSG_*`.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns a human-readable priority label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Err => "error",
            Self::Warn => "warn",
            Self::Dbg => "debug",
        }
    }
}

impl fmt::Display for VlcPwLogPrio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Pure-Rust representation of `struct spa_dict`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SpaDict {
    pub items: Vec<(String, String)>,
}

impl SpaDict {
    /// Creates an empty SPA dictionary.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a SPA dictionary from key-value pairs.
    pub fn from_pairs<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        Self {
            items: pairs
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
        }
    }

    /// Returns the number of entries.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the dictionary contains no entries.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Looks up the first entry matching `key`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.items
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// Pure-Rust representation of `struct pw_properties`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PwProperties {
    entries: HashMap<String, String>,
}

impl PwProperties {
    /// Creates an empty PipeWire property set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a property set initialized from a `SpaDict`.
    pub fn from_dict(dict: &SpaDict) -> Self {
        let mut props = Self::new();
        for (k, v) in &dict.items {
            props.set(k.clone(), v.clone());
        }
        props
    }

    /// Sets or updates property `key` to `val`, returning `0` on success.
    pub fn set(&mut self, key: impl Into<String>, val: impl Into<String>) -> i32 {
        self.entries.insert(key.into(), val.into());
        0
    }

    /// Retrieves a property value by key.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(|s| s.as_str())
    }

    /// Removes a property by key.
    pub fn remove(&mut self, key: &str) -> Option<String> {
        self.entries.remove(key)
    }

    /// Returns the number of properties.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no properties are set.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates over `(key, value)` pairs.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Exports the properties as a sorted `SpaDict`.
    pub fn to_dict(&self) -> SpaDict {
        let mut items: Vec<(String, String)> = self
            .entries
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        SpaDict { items }
    }
}

/// Pure-Rust representation of `struct spa_hook`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SpaHook {
    pub id: u64,
    pub active: bool,
}

impl SpaHook {
    /// Creates an unregistered `SpaHook`.
    pub const fn new() -> Self {
        Self {
            id: 0,
            active: false,
        }
    }

    /// Returns `true` if this hook is currently attached to a listener list.
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Marks the hook as detached (`spa_hook_remove`).
    pub fn remove(&mut self) {
        self.active = false;
    }
}

/// Event payload delivered to a PipeWire registry `global` callback.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PwRegistryGlobalEvent {
    pub id: u32,
    pub permissions: u32,
    pub obj_type: String,
    pub version: u32,
    pub props: SpaDict,
}

/// Callback type for registry `global` events.
pub type PwRegistryGlobalCb = Arc<dyn Fn(&PwRegistryGlobalEvent) + Send + Sync>;
/// Callback type for registry `global_remove` events.
pub type PwRegistryGlobalRemoveCb = Arc<dyn Fn(u32) + Send + Sync>;

/// Pure-Rust representation of `struct pw_registry_events`.
#[derive(Clone, Default)]
pub struct PwRegistryEvents {
    pub version: u32,
    pub global: Option<PwRegistryGlobalCb>,
    pub global_remove: Option<PwRegistryGlobalRemoveCb>,
}

impl fmt::Debug for PwRegistryEvents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PwRegistryEvents")
            .field("version", &self.version)
            .field("has_global", &self.global.is_some())
            .field("has_global_remove", &self.global_remove.is_some())
            .finish()
    }
}

/// PipeWire stream lifecycle states (`enum pw_stream_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PwStreamState {
    Error,
    #[default]
    Unconnected,
    Connecting,
    Paused,
    Streaming,
}

impl PwStreamState {
    /// Returns the canonical PipeWire state string (`pw_stream_state_as_string`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Unconnected => "unconnected",
            Self::Connecting => "connecting",
            Self::Paused => "paused",
            Self::Streaming => "streaming",
        }
    }
}

impl fmt::Display for PwStreamState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Pure-Rust representation of `struct pw_stream`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PwStream {
    pub id: u64,
    pub name: String,
    pub properties: PwProperties,
    pub state: PwStreamState,
}

/// Recorded log message emitted through `vlc_pw_log` / `vlc_pw_perror`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPwLogEntry {
    pub prio: VlcPwLogPrio,
    pub module_type: String,
    pub file: String,
    pub line: u32,
    pub func: String,
    pub message: String,
}

/// Thread-safe logger sink mirroring `struct vlc_logger`.
#[derive(Debug, Clone, Default)]
pub struct VlcPwLogger {
    entries: Arc<Mutex<Vec<VlcPwLogEntry>>>,
}

impl VlcPwLogger {
    /// Creates an empty PipeWire logger sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a log entry.
    pub fn record(&self, entry: VlcPwLogEntry) {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(entry);
    }

    /// Returns a snapshot of all recorded log entries.
    pub fn entries(&self) -> Vec<VlcPwLogEntry> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Clears all recorded log entries.
    pub fn clear(&self) {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Returns the number of recorded log entries.
    pub fn len(&self) -> usize {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Returns `true` if no entries have been logged.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Pure-Rust representation of `vlc_object_t` passed to `vlc_pw_connect`.
#[derive(Debug, Clone, Default)]
pub struct VlcPwObject {
    pub name: String,
    pub logger: VlcPwLogger,
    pub vars: VlcMeta,
}

impl VlcPwObject {
    /// Creates a new VLC object descriptor for PipeWire connection setup.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            logger: VlcPwLogger::new(),
            vars: VlcMeta::new(),
        }
    }

    /// Sets an inherited VLC configuration variable (e.g. `"user-agent"`, `"app-id"`).
    pub fn with_var(mut self, key: impl Into<String>, val: impl Into<String>) -> Self {
        self.vars.set(key, val);
        self
    }
}

#[derive(Debug, Default)]
struct PwLoopLockState {
    owner: Option<ThreadId>,
    depth: usize,
    signal_seq: u64,
}

#[derive(Debug)]
struct PwRegistryListener {
    hook_id: u64,
    events: PwRegistryEvents,
}

#[derive(Debug, Default)]
struct PwCoreState {
    connected: bool,
    has_registry: bool,
    sync_seq: i32,
    completed_roundtrips: u64,
    next_id: u64,
    streams: Vec<PwStream>,
    listeners: Vec<PwRegistryListener>,
}

/// Pure-Rust representation of `struct vlc_pw_context`.
///
/// Manages the PipeWire thread-loop recursive lock, condition variable
/// synchronization, core/registry listener lifecycle, stream allocation, and
/// contextual logging.
#[derive(Debug)]
pub struct VlcPwContext {
    obj_name: String,
    module_type: String,
    logger: VlcPwLogger,
    app_properties: PwProperties,
    lock_state: Mutex<PwLoopLockState>,
    lock_cv: Condvar,
    core: Mutex<PwCoreState>,
}

impl VlcPwContext {
    /// Connects a new PipeWire context (`vlc_pw_connect`).
    pub fn connect(obj: &VlcPwObject, name: &str) -> VlcResult<Self> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "PipeWire context name cannot be empty".into(),
            ));
        }

        let mut app_properties = PwProperties::new();
        let var_map = [
            ("user-agent", "application.name"),
            ("app-id", "application.id"),
            ("app-version", "application.version"),
            ("app-icon-name", "application.icon-name"),
        ];
        for (vlc_var, pw_key) in var_map {
            if let Some(val) = obj.vars.get(vlc_var) {
                app_properties.set(pw_key, val);
            }
        }
        app_properties.set("application.process.id", std::process::id().to_string());

        let ctx = Self {
            obj_name: obj.name.clone(),
            module_type: name.to_string(),
            logger: obj.logger.clone(),
            app_properties,
            lock_state: Mutex::new(PwLoopLockState::default()),
            lock_cv: Condvar::new(),
            core: Mutex::new(PwCoreState {
                connected: true,
                next_id: 1,
                ..PwCoreState::default()
            }),
        };

        ctx.log(
            VLC_MSG_DBG,
            file!(),
            line!(),
            "VlcPwContext::connect",
            &format!(
                "initialized PipeWire context '{}' (min runtime {})",
                name, VLC_PW_MIN_VERSION
            ),
        );

        Ok(ctx)
    }

    /// Disconnects the PipeWire context and releases streams/listeners (`vlc_pw_disconnect`).
    pub fn disconnect(&self) {
        {
            let mut core = self.core.lock().unwrap_or_else(|e| e.into_inner());
            core.connected = false;
            core.has_registry = false;
            core.streams.clear();
            core.listeners.clear();
        }
        self.signal();
    }

    /// Returns `true` if the context is currently connected.
    pub fn is_connected(&self) -> bool {
        self.core
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .connected
    }

    /// Returns the object name associated with this context.
    pub fn object_name(&self) -> &str {
        &self.obj_name
    }

    /// Returns the module type name passed to `vlc_pw_connect`.
    pub fn module_type(&self) -> &str {
        &self.module_type
    }

    /// Returns the application properties populated at connect time.
    pub fn app_properties(&self) -> &PwProperties {
        &self.app_properties
    }

    /// Returns a handle to the context logger.
    pub fn logger(&self) -> &VlcPwLogger {
        &self.logger
    }

    /// Emits a structured log message (`vlc_pw_log`).
    pub fn log(&self, prio: i32, file: &str, line: u32, func: &str, message: &str) {
        self.logger.record(VlcPwLogEntry {
            prio: VlcPwLogPrio::from_raw(prio),
            module_type: self.module_type.clone(),
            file: file.to_string(),
            line,
            func: func.to_string(),
            message: message.to_string(),
        });
    }

    /// Logs an OS error description at `VLC_MSG_ERR` and returns `errno_code` (`vlc_pw_perror`).
    pub fn perror(
        &self,
        file: &str,
        line: u32,
        func: &str,
        desc: &str,
        errno_code: i32,
    ) -> i32 {
        let os_err = std::io::Error::from_raw_os_error(errno_code);
        let msg = format!("PipeWire {desc} error: {os_err}");
        self.log(VLC_MSG_ERR, file, line, func, &msg);
        errno_code
    }

    /// Acquires the recursive PipeWire thread-loop lock (`vlc_pw_lock`).
    pub fn lock(&self) {
        let tid = thread::current().id();
        let mut state = self.lock_state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if state.owner == Some(tid) {
                state.depth += 1;
                return;
            }
            if state.owner.is_none() {
                state.owner = Some(tid);
                state.depth = 1;
                return;
            }
            state = self.lock_cv.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Releases one level of the recursive PipeWire thread-loop lock (`vlc_pw_unlock`).
    pub fn unlock(&self) -> VlcResult<()> {
        let tid = thread::current().id();
        let mut state = self.lock_state.lock().unwrap_or_else(|e| e.into_inner());
        if state.owner != Some(tid) || state.depth == 0 {
            return Err(VlcError::InvalidArg(
                "vlc_pw_unlock called without holding context lock".into(),
            ));
        }
        state.depth -= 1;
        if state.depth == 0 {
            state.owner = None;
            self.lock_cv.notify_all();
        }
        Ok(())
    }

    /// Returns the current recursion depth held by the calling thread (`0` if unlocked).
    pub fn lock_depth(&self) -> usize {
        let tid = thread::current().id();
        let state = self.lock_state.lock().unwrap_or_else(|e| e.into_inner());
        if state.owner == Some(tid) {
            state.depth
        } else {
            0
        }
    }

    /// Returns the monotonic signal generation counter.
    pub fn signal_seq(&self) -> u64 {
        self.lock_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .signal_seq
    }

    /// Signals waiting threads on the thread-loop condition variable (`vlc_pw_signal`).
    pub fn signal(&self) {
        let mut state = self.lock_state.lock().unwrap_or_else(|e| e.into_inner());
        state.signal_seq = state.signal_seq.wrapping_add(1);
        self.lock_cv.notify_all();
    }

    /// Releases the thread-loop lock, waits for `vlc_pw_signal`, and re-acquires the lock (`vlc_pw_wait`).
    pub fn wait(&self) -> VlcResult<()> {
        let tid = thread::current().id();
        let mut state = self.lock_state.lock().unwrap_or_else(|e| e.into_inner());
        if state.owner != Some(tid) || state.depth == 0 {
            return Err(VlcError::InvalidArg(
                "vlc_pw_wait called without holding context lock".into(),
            ));
        }

        let saved_depth = state.depth;
        let target_seq = state.signal_seq;
        state.owner = None;
        state.depth = 0;
        self.lock_cv.notify_all();

        while state.signal_seq == target_seq {
            state = self.lock_cv.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        while state.owner.is_some() {
            state = self.lock_cv.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        state.owner = Some(tid);
        state.depth = saved_depth;
        Ok(())
    }

    /// Bounded variant of `wait` returning `Ok(true)` if signaled or `Ok(false)` on timeout.
    pub fn wait_timeout(&self, timeout: Duration) -> VlcResult<bool> {
        let tid = thread::current().id();
        let mut state = self.lock_state.lock().unwrap_or_else(|e| e.into_inner());
        if state.owner != Some(tid) || state.depth == 0 {
            return Err(VlcError::InvalidArg(
                "vlc_pw_wait_timeout called without holding context lock".into(),
            ));
        }

        let saved_depth = state.depth;
        let target_seq = state.signal_seq;
        state.owner = None;
        state.depth = 0;
        self.lock_cv.notify_all();

        let deadline = Instant::now() + timeout;
        let mut signaled = false;
        while state.signal_seq == target_seq {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let rem = deadline.saturating_duration_since(now);
            let (next_state, wait_res) = self
                .lock_cv
                .wait_timeout(state, rem)
                .unwrap_or_else(|e| e.into_inner());
            state = next_state;
            if state.signal_seq != target_seq {
                signaled = true;
                break;
            }
            if wait_res.timed_out() {
                break;
            }
        }
        if state.signal_seq != target_seq {
            signaled = true;
        }

        while state.owner.is_some() {
            state = self.lock_cv.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        state.owner = Some(tid);
        state.depth = saved_depth;
        Ok(signaled)
    }

    /// Creates a new PipeWire stream bound to this context (`vlc_pw_stream_new`).
    pub fn stream_new(&self, name: &str, props: Option<PwProperties>) -> VlcResult<PwStream> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("stream name cannot be empty".into()));
        }
        let mut core = self.core.lock().unwrap_or_else(|e| e.into_inner());
        if !core.connected {
            return Err(VlcError::Io("PipeWire context is disconnected".into()));
        }
        let id = core.next_id;
        core.next_id = core.next_id.wrapping_add(1);
        let stream = PwStream {
            id,
            name: name.to_string(),
            properties: props.unwrap_or_default(),
            state: PwStreamState::Unconnected,
        };
        core.streams.push(stream.clone());
        Ok(stream)
    }

    /// Performs a synchronous PipeWire core roundtrip (`vlc_pw_roundtrip_unlocked`).
    ///
    /// Increments the core sync sequence, records the completed roundtrip, and
    /// signals the thread-loop condition variable.
    pub fn roundtrip_unlocked(&self) -> VlcResult<i32> {
        let seq = {
            let mut core = self.core.lock().unwrap_or_else(|e| e.into_inner());
            if !core.connected {
                return Err(VlcError::Io("PipeWire context is disconnected".into()));
            }
            core.sync_seq = core.sync_seq.wrapping_add(1);
            core.completed_roundtrips = core.completed_roundtrips.wrapping_add(1);
            core.sync_seq
        };
        self.signal();
        Ok(seq)
    }

    /// Returns the number of completed core roundtrips.
    pub fn completed_roundtrips(&self) -> u64 {
        self.core
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .completed_roundtrips
    }

    /// Registers a registry listener on the context's core registry (`vlc_pw_registry_listen`).
    pub fn registry_listen(
        &self,
        hook: &mut SpaHook,
        events: PwRegistryEvents,
    ) -> VlcResult<()> {
        let mut core = self.core.lock().unwrap_or_else(|e| e.into_inner());
        if !core.connected {
            return Err(VlcError::Io("PipeWire context is disconnected".into()));
        }
        core.has_registry = true;
        let id = core.next_id;
        core.next_id = core.next_id.wrapping_add(1);
        hook.id = id;
        hook.active = true;
        core.listeners.push(PwRegistryListener {
            hook_id: id,
            events,
        });
        Ok(())
    }

    /// Removes a previously registered registry listener (`spa_hook_remove`).
    pub fn remove_registry_listener(&self, hook: &mut SpaHook) {
        if !hook.active {
            return;
        }
        let mut core = self.core.lock().unwrap_or_else(|e| e.into_inner());
        core.listeners.retain(|l| l.hook_id != hook.id);
        hook.remove();
    }

    /// Dispatches a `global` event to all active registry listeners.
    pub fn emit_registry_global(&self, event: &PwRegistryGlobalEvent) {
        let callbacks: Vec<PwRegistryGlobalCb> = {
            let core = self.core.lock().unwrap_or_else(|e| e.into_inner());
            core.listeners
                .iter()
                .filter_map(|l| l.events.global.clone())
                .collect()
        };
        for cb in callbacks {
            cb(event);
        }
    }

    /// Dispatches a `global_remove` event to all active registry listeners.
    pub fn emit_registry_global_remove(&self, global_id: u32) {
        let callbacks: Vec<PwRegistryGlobalRemoveCb> = {
            let core = self.core.lock().unwrap_or_else(|e| e.into_inner());
            core.listeners
                .iter()
                .filter_map(|l| l.events.global_remove.clone())
                .collect()
        };
        for cb in callbacks {
            cb(global_id);
        }
    }

    /// Returns the number of active registry listeners.
    pub fn registry_listener_count(&self) -> usize {
        self.core
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .listeners
            .len()
    }

    /// Returns the number of streams created on this context.
    pub fn stream_count(&self) -> usize {
        self.core
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .streams
            .len()
    }
}

/// Logs a message to the PipeWire context (`vlc_pw_log`).
pub fn vlc_pw_log(
    ctx: &VlcPwContext,
    prio: i32,
    file: &str,
    line: u32,
    func: &str,
    message: &str,
) {
    ctx.log(prio, file, line, func, message);
}

/// Logs an error message to the PipeWire context (`vlc_pw_error`).
pub fn vlc_pw_error(ctx: &VlcPwContext, file: &str, line: u32, func: &str, message: &str) {
    ctx.log(VLC_MSG_ERR, file, line, func, message);
}

/// Logs a warning message to the PipeWire context (`vlc_pw_warn`).
pub fn vlc_pw_warn(ctx: &VlcPwContext, file: &str, line: u32, func: &str, message: &str) {
    ctx.log(VLC_MSG_WARN, file, line, func, message);
}

/// Logs a debug message to the PipeWire context (`vlc_pw_debug`).
pub fn vlc_pw_debug(ctx: &VlcPwContext, file: &str, line: u32, func: &str, message: &str) {
    ctx.log(VLC_MSG_DBG, file, line, func, message);
}

/// Logs a formatted OS errno description to the PipeWire context (`vlc_pw_perror`).
pub fn vlc_pw_perror(
    ctx: &VlcPwContext,
    file: &str,
    line: u32,
    func: &str,
    desc: &str,
    errno_code: i32,
) -> i32 {
    ctx.perror(file, line, func, desc, errno_code)
}

/// Acquires the PipeWire thread-loop lock (`vlc_pw_lock`).
pub fn vlc_pw_lock(ctx: &VlcPwContext) {
    ctx.lock();
}

/// Releases the PipeWire thread-loop lock (`vlc_pw_unlock`).
pub fn vlc_pw_unlock(ctx: &VlcPwContext) -> VlcResult<()> {
    ctx.unlock()
}

/// Signals the PipeWire thread-loop condition variable (`vlc_pw_signal`).
pub fn vlc_pw_signal(ctx: &VlcPwContext) {
    ctx.signal();
}

/// Waits on the PipeWire thread-loop condition variable (`vlc_pw_wait`).
pub fn vlc_pw_wait(ctx: &VlcPwContext) -> VlcResult<()> {
    ctx.wait()
}

/// Creates a new PipeWire stream (`vlc_pw_stream_new`).
pub fn vlc_pw_stream_new(
    ctx: &VlcPwContext,
    name: &str,
    props: Option<PwProperties>,
) -> VlcResult<PwStream> {
    ctx.stream_new(name, props)
}

/// Performs a PipeWire core roundtrip (`vlc_pw_roundtrip_unlocked`).
pub fn vlc_pw_roundtrip_unlocked(ctx: &VlcPwContext) -> VlcResult<i32> {
    ctx.roundtrip_unlocked()
}

/// Attaches a registry event listener (`vlc_pw_registry_listen`).
pub fn vlc_pw_registry_listen(
    ctx: &VlcPwContext,
    hook: &mut SpaHook,
    events: PwRegistryEvents,
) -> VlcResult<()> {
    ctx.registry_listen(hook, events)
}

/// Disconnects and consumes a PipeWire context (`vlc_pw_disconnect`).
pub fn vlc_pw_disconnect(ctx: VlcPwContext) {
    ctx.disconnect();
}

/// Connects a new PipeWire context (`vlc_pw_connect`).
pub fn vlc_pw_connect(obj: &VlcPwObject, name: &str) -> VlcResult<VlcPwContext> {
    VlcPwContext::connect(obj, name)
}

#[allow(unused_macros)]
macro_rules! vlc_pw_log {
    ($ctx:expr, $prio:expr, $($arg:tt)+) => {
        vlc_pw_log(
            $ctx,
            $prio,
            file!(),
            line!(),
            module_path!(),
            &format!($($arg)+),
        )
    };
}

#[allow(unused_macros)]
macro_rules! vlc_pw_error {
    ($ctx:expr, $($arg:tt)+) => {
        vlc_pw_log!($ctx, VLC_MSG_ERR, $($arg)+)
    };
}

#[allow(unused_macros)]
macro_rules! vlc_pw_warn {
    ($ctx:expr, $($arg:tt)+) => {
        vlc_pw_log!($ctx, VLC_MSG_WARN, $($arg)+)
    };
}

#[allow(unused_macros)]
macro_rules! vlc_pw_debug {
    ($ctx:expr, $($arg:tt)+) => {
        vlc_pw_log!($ctx, VLC_MSG_DBG, $($arg)+)
    };
}

#[allow(unused_macros)]
macro_rules! vlc_pw_perror {
    ($ctx:expr, $desc:expr, $errno:expr) => {
        vlc_pw_perror($ctx, file!(), line!(), module_path!(), $desc, $errno)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_populates_properties_creates_stream_and_disconnects() {
        let obj = VlcPwObject::new("aout")
            .with_var("user-agent", "MediaStrike")
            .with_var("app-id", "org.mediastrike.Player")
            .with_var("app-version", "1.0.0")
            .with_var("app-icon-name", "mediastrike");

        assert!(vlc_pw_connect(&obj, "").is_err());

        let ctx = vlc_pw_connect(&obj, "audio").expect("connect should succeed");
        assert!(ctx.is_connected());
        assert_eq!(ctx.object_name(), "aout");
        assert_eq!(ctx.module_type(), "audio");
        assert_eq!(
            ctx.app_properties().get("application.name"),
            Some("MediaStrike")
        );
        assert_eq!(
            ctx.app_properties().get("application.id"),
            Some("org.mediastrike.Player")
        );
        assert_eq!(
            ctx.app_properties().get("application.version"),
            Some("1.0.0")
        );
        assert_eq!(
            ctx.app_properties().get("application.icon-name"),
            Some("mediastrike")
        );

        let mut stream_props = PwProperties::new();
        stream_props.set("media.type", "Audio");
        let stream = vlc_pw_stream_new(&ctx, "VLC audio", Some(stream_props))
            .expect("stream creation should succeed");
        assert_eq!(stream.name, "VLC audio");
        assert_eq!(stream.state, PwStreamState::Unconnected);
        assert_eq!(stream.properties.get("media.type"), Some("Audio"));
        assert_eq!(ctx.stream_count(), 1);

        vlc_pw_disconnect(ctx);
    }

    #[test]
    fn logging_macros_and_perror_record_structured_entries() {
        let obj = VlcPwObject::new("aout");
        let ctx = vlc_pw_connect(&obj, "audio").unwrap();
        ctx.logger().clear();

        vlc_pw_error!(&ctx, "stream error: {}", "fatal");
        vlc_pw_warn!(&ctx, "starting late");
        vlc_pw_debug!(&ctx, "control {}", 42);
        let code = vlc_pw_perror!(&ctx, "connect", 22);
        assert_eq!(code, 22);

        let entries = ctx.logger().entries();
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].prio, VlcPwLogPrio::Err);
        assert_eq!(entries[0].message, "stream error: fatal");
        assert_eq!(entries[1].prio, VlcPwLogPrio::Warn);
        assert_eq!(entries[1].message, "starting late");
        assert_eq!(entries[2].prio, VlcPwLogPrio::Dbg);
        assert_eq!(entries[2].message, "control 42");
        assert_eq!(entries[3].prio, VlcPwLogPrio::Err);
        assert!(entries[3].message.starts_with("PipeWire connect error:"));
    }

    #[test]
    fn recursive_lock_signal_wait_timeout_and_roundtrip() {
        let obj = VlcPwObject::new("aout");
        let ctx = vlc_pw_connect(&obj, "audio").unwrap();

        assert!(vlc_pw_unlock(&ctx).is_err());
        assert_eq!(ctx.lock_depth(), 0);

        vlc_pw_lock(&ctx);
        vlc_pw_lock(&ctx);
        assert_eq!(ctx.lock_depth(), 2);

        let signaled = ctx
            .wait_timeout(Duration::from_millis(1))
            .expect("wait_timeout while locked should succeed");
        assert!(!signaled);
        assert_eq!(ctx.lock_depth(), 2);

        let seq_before = ctx.signal_seq();
        let rt_seq = vlc_pw_roundtrip_unlocked(&ctx).expect("roundtrip should succeed");
        assert_eq!(rt_seq, 1);
        assert_eq!(ctx.completed_roundtrips(), 1);
        assert_eq!(ctx.signal_seq(), seq_before.wrapping_add(1));

        vlc_pw_unlock(&ctx).unwrap();
        assert_eq!(ctx.lock_depth(), 1);
        vlc_pw_unlock(&ctx).unwrap();
        assert_eq!(ctx.lock_depth(), 0);
    }

    #[test]
    fn registry_listen_dispatches_and_detaches_events() {
        let obj = VlcPwObject::new("aout");
        let ctx = vlc_pw_connect(&obj, "audio").unwrap();

        let globals = Arc::new(Mutex::new(Vec::new()));
        let removals = Arc::new(Mutex::new(Vec::new()));
        let globals_ref = Arc::clone(&globals);
        let removals_ref = Arc::clone(&removals);

        let mut hook = SpaHook::new();
        let events = PwRegistryEvents {
            version: 0,
            global: Some(Arc::new(move |ev| {
                globals_ref.lock().unwrap().push(ev.id);
            })),
            global_remove: Some(Arc::new(move |id| {
                removals_ref.lock().unwrap().push(id);
            })),
        };

        vlc_pw_registry_listen(&ctx, &mut hook, events).expect("listen should succeed");
        assert!(hook.is_active());
        assert_eq!(ctx.registry_listener_count(), 1);

        let dict = SpaDict::from_pairs([("node.name", "alsa_output.pci")]);
        assert_eq!(dict.get("node.name"), Some("alsa_output.pci"));

        ctx.emit_registry_global(&PwRegistryGlobalEvent {
            id: 7,
            permissions: 0o777,
            obj_type: "PipeWire:Interface:Node".into(),
            version: 3,
            props: dict,
        });
        ctx.emit_registry_global_remove(7);

        assert_eq!(*globals.lock().unwrap(), vec![7]);
        assert_eq!(*removals.lock().unwrap(), vec![7]);

        ctx.remove_registry_listener(&mut hook);
        assert!(!hook.is_active());
        assert_eq!(ctx.registry_listener_count(), 0);

        ctx.emit_registry_global_remove(99);
        assert_eq!(*removals.lock().unwrap(), vec![7]);
    }
}
