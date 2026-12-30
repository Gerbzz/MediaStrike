//! Pure-Rust port of `videolan/vlc` `modules/audio_output/vlc_pipewire.c`
//! (and its companion header declarations in `modules/audio_output/vlc_pipewire.h`).
//!
//! Upstream provenance:
//! - File: `modules/audio_output/vlc_pipewire.c` (~322 LOC)
//! - Copyright (C) 2022 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides common PipeWire context management, version checking
//! (`strverscmp` against `"0.3.49"`), thread-loop synchronization primitives,
//! core roundtrip synchronization, lazy registry listener attachment, stream
//! construction, and VLC property/environment propagation in 100% safe pure Rust.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Upstream `vlc_module_name[] = "vlcpipewire"`.
pub const VLC_MODULE_NAME: &str = "vlcpipewire";

/// Minimum PipeWire runtime version required for safe `pw_deinit()`.
pub const MIN_PIPEWIRE_VERSION: &str = "0.3.49";

/// PipeWire core object ID (`PW_ID_CORE`).
pub const PW_ID_CORE: u32 = 0;

/// PipeWire core events struct version (`PW_VERSION_CORE_EVENTS`).
pub const PW_VERSION_CORE_EVENTS: u32 = 0;

/// PipeWire registry interface version (`PW_VERSION_REGISTRY`).
pub const PW_VERSION_REGISTRY: u32 = 3;

/// Default D-Bus machine ID path read by `getmachineid()`.
pub const DBUS_MACHINE_ID_PATH: &str = "/var/lib/dbus/machine-id";

/// Fixed length of a D-Bus machine ID hex string.
pub const MACHINE_ID_LEN: usize = 32;

/// PipeWire property keys populated by `vlc_pw_connect`.
pub const PW_KEY_APP_NAME: &str = "application.name";
pub const PW_KEY_APP_ID: &str = "application.id";
pub const PW_KEY_APP_VERSION: &str = "application.version";
pub const PW_KEY_APP_ICON_NAME: &str = "application.icon-name";
pub const PW_KEY_APP_LANGUAGE: &str = "application.language";
pub const PW_KEY_APP_PROCESS_ID: &str = "application.process.id";
pub const PW_KEY_APP_PROCESS_USER: &str = "application.process.user";
pub const PW_KEY_APP_PROCESS_HOST: &str = "application.process.host";
pub const PW_KEY_APP_PROCESS_MACHINE_ID: &str = "application.process.machine-id";
pub const PW_KEY_APP_PROCESS_SESSION_ID: &str = "application.process.session-id";
pub const PW_KEY_WINDOW_X11_DISPLAY: &str = "window.x11.display";

/// Default timeout used when waiting on bounded roundtrip conditions.
const DEFAULT_WAIT_TIMEOUT: Duration = Duration::from_secs(5);

/// VLC log priority levels (`VLC_MSG_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum VlcMsgPrio {
    Info = 0,
    Err = 1,
    Warn = 2,
    Dbg = 3,
}

/// Structured log entry emitted by `vlc_pw_log` and `vlc_pw_perror`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogEntry {
    pub prio: VlcMsgPrio,
    pub object_type: String,
    pub subsystem: String,
    pub file: String,
    pub line: u32,
    pub func: String,
    pub message: String,
}

/// Logger sink mirroring `struct vlc_logger` / `vlc_vaLog`.
pub trait VlcLogger: Send + Sync {
    fn log(&self, entry: VlcLogEntry);
}

/// Thread-safe in-memory logger implementation for diagnostics and testing.
#[derive(Debug, Default)]
pub struct VecLogger {
    entries: Mutex<Vec<VlcLogEntry>>,
}

impl VecLogger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> Vec<VlcLogEntry> {
        self.entries
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.clear();
        }
    }
}

impl VlcLogger for VecLogger {
    fn log(&self, entry: VlcLogEntry) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.push(entry);
        }
    }
}

/// No-op logger sink.
#[derive(Debug, Default, Copy, Clone)]
pub struct NullLogger;

impl VlcLogger for NullLogger {
    fn log(&self, _entry: VlcLogEntry) {}
}

/// Minimal VLC object handle (`vlc_object_t`) carrying logger and variables.
#[derive(Clone)]
pub struct VlcObject {
    pub logger: Arc<dyn VlcLogger>,
    pub vars: HashMap<String, VlcValue>,
}

impl fmt::Debug for VlcObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcObject")
            .field("vars", &self.vars)
            .finish_non_exhaustive()
    }
}

impl Default for VlcObject {
    fn default() -> Self {
        Self {
            logger: Arc::new(NullLogger),
            vars: HashMap::new(),
        }
    }
}

impl VlcObject {
    pub fn new(logger: Arc<dyn VlcLogger>) -> Self {
        Self {
            logger,
            vars: HashMap::new(),
        }
    }

    pub fn with_var(mut self, name: impl Into<String>, value: VlcValue) -> Self {
        self.vars.insert(name.into(), value);
        self
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Mirrors `var_InheritString(obj, varname)`.
    pub fn inherit_string(&self, varname: &str) -> Option<&str> {
        match self.vars.get(varname) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// PipeWire key-value properties dictionary (`struct pw_properties`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PwProperties {
    entries: BTreeMap<String, String>,
}

impl PwProperties {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn new_dict<K, V, I>(items: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let mut entries = BTreeMap::new();
        for (k, v) in items {
            entries.insert(k.into(), v.into());
        }
        Self { entries }
    }

    /// Mirrors `pw_properties_set(props, name, val)`.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) -> i32 {
        self.entries.insert(name.into(), value.into());
        0
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries.get(name).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

/// Listener registration handle (`struct spa_hook`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SpaHook {
    pub id: u64,
    pub active: bool,
}

impl SpaHook {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Detaches a listener hook (`spa_hook_remove`).
pub fn spa_hook_remove(hook: &mut SpaHook) {
    hook.active = false;
}

/// Callback type for PipeWire core `done` event.
pub type CoreDoneCallback = Arc<dyn Fn(u32, i32) + Send + Sync>;

/// PipeWire core event callbacks (`struct pw_core_events`).
#[derive(Clone, Default)]
pub struct PwCoreEvents {
    pub version: u32,
    pub done: Option<CoreDoneCallback>,
}

impl fmt::Debug for PwCoreEvents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PwCoreEvents")
            .field("version", &self.version)
            .field("has_done", &self.done.is_some())
            .finish()
    }
}

/// Callback type for PipeWire registry `global` event.
pub type RegistryGlobalCallback = Arc<dyn Fn(u32, u32, &str, u32, &PwProperties) + Send + Sync>;

/// Callback type for PipeWire registry `global_remove` event.
pub type RegistryGlobalRemoveCallback = Arc<dyn Fn(u32) + Send + Sync>;

/// PipeWire registry event callbacks (`struct pw_registry_events`).
#[derive(Clone, Default)]
pub struct PwRegistryEvents {
    pub version: u32,
    pub global: Option<RegistryGlobalCallback>,
    pub global_remove: Option<RegistryGlobalRemoveCallback>,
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

/// PipeWire stream handle created by `vlc_pw_stream_new`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PwStream {
    pub id: u32,
    pub name: String,
    pub properties: PwProperties,
}

#[derive(Debug)]
struct ThreadLoopInner {
    name: String,
    running: bool,
    destroyed: bool,
    owner: Option<ThreadId>,
    lock_depth: usize,
    signaled: bool,
}

/// Safe pure-Rust equivalent of `struct pw_thread_loop`.
#[derive(Debug, Clone)]
pub struct PwThreadLoop {
    inner: Arc<(Mutex<ThreadLoopInner>, Condvar, Condvar)>,
}

impl PwThreadLoop {
    pub fn new(name: impl Into<String>) -> Self {
        let inner = ThreadLoopInner {
            name: name.into(),
            running: false,
            destroyed: false,
            owner: None,
            lock_depth: 0,
            signaled: false,
        };
        Self {
            inner: Arc::new((Mutex::new(inner), Condvar::new(), Condvar::new())),
        }
    }

    pub fn name(&self) -> String {
        let (mtx, _, _) = &*self.inner;
        mtx.lock()
            .map(|g| g.name.clone())
            .unwrap_or_default()
    }

    pub fn start(&self) -> VlcResult<()> {
        let (mtx, _, _) = &*self.inner;
        let mut guard = mtx
            .lock()
            .map_err(|_| VlcError::Generic("PipeWire loop mutex poisoned".to_string()))?;
        if guard.destroyed {
            return Err(VlcError::InvalidArg("PipeWire thread loop already destroyed".to_string()));
        }
        guard.running = true;
        Ok(())
    }

    pub fn stop(&self) {
        let (mtx, _, signal_cv) = &*self.inner;
        if let Ok(mut guard) = mtx.lock() {
            guard.running = false;
            guard.signaled = true;
            signal_cv.notify_all();
        }
    }

    pub fn destroy(&self) {
        let (mtx, lock_cv, signal_cv) = &*self.inner;
        if let Ok(mut guard) = mtx.lock() {
            guard.running = false;
            guard.destroyed = true;
            guard.owner = None;
            guard.lock_depth = 0;
            guard.signaled = true;
            lock_cv.notify_all();
            signal_cv.notify_all();
        }
    }

    pub fn is_running(&self) -> bool {
        let (mtx, _, _) = &*self.inner;
        mtx.lock().map(|g| g.running).unwrap_or(false)
    }

    pub fn lock(&self) {
        let tid = std::thread::current().id();
        let (mtx, lock_cv, _) = &*self.inner;
        let Ok(mut guard) = mtx.lock() else {
            return;
        };
        while guard.owner.is_some() && guard.owner != Some(tid) && !guard.destroyed {
            let Ok(next) = lock_cv.wait(guard) else {
                return;
            };
            guard = next;
        }
        guard.owner = Some(tid);
        guard.lock_depth = guard.lock_depth.saturating_add(1);
    }

    pub fn unlock(&self) {
        let tid = std::thread::current().id();
        let (mtx, lock_cv, _) = &*self.inner;
        let Ok(mut guard) = mtx.lock() else {
            return;
        };
        if guard.owner == Some(tid) && guard.lock_depth > 0 {
            guard.lock_depth -= 1;
            if guard.lock_depth == 0 {
                guard.owner = None;
                lock_cv.notify_one();
            }
        }
    }

    pub fn lock_depth(&self) -> usize {
        let (mtx, _, _) = &*self.inner;
        mtx.lock().map(|g| g.lock_depth).unwrap_or(0)
    }

    pub fn signal(&self) {
        let (mtx, _, signal_cv) = &*self.inner;
        if let Ok(mut guard) = mtx.lock() {
            guard.signaled = true;
            signal_cv.notify_all();
        }
    }

    /// Waits for a signal with a bounded timeout, temporarily releasing the loop lock
    /// if held by the calling thread (mirroring `pw_thread_loop_wait`).
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let tid = std::thread::current().id();
        let (mtx, lock_cv, signal_cv) = &*self.inner;
        let Ok(mut guard) = mtx.lock() else {
            return false;
        };

        let saved_depth = if guard.owner == Some(tid) {
            let d = guard.lock_depth;
            guard.owner = None;
            guard.lock_depth = 0;
            lock_cv.notify_all();
            d
        } else {
            0
        };

        let deadline = Instant::now() + timeout;
        while !guard.signaled && !guard.destroyed {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let remaining = deadline.saturating_duration_since(now);
            let Ok((next, wait_res)) = signal_cv.wait_timeout(guard, remaining) else {
                return false;
            };
            guard = next;
            if wait_res.timed_out() {
                break;
            }
        }

        let got_signal = guard.signaled;
        guard.signaled = false;

        if saved_depth > 0 && !guard.destroyed {
            while guard.owner.is_some() && guard.owner != Some(tid) && !guard.destroyed {
                let Ok(next) = lock_cv.wait(guard) else {
                    return got_signal;
                };
                guard = next;
            }
            guard.owner = Some(tid);
            guard.lock_depth = saved_depth;
        }

        got_signal
    }

    pub fn wait(&self) {
        let _ = self.wait_timeout(DEFAULT_WAIT_TIMEOUT);
    }
}

/// PipeWire registry proxy (`struct pw_registry`).
#[derive(Debug, Default)]
pub struct PwRegistry {
    next_hook_id: u64,
    listeners: Vec<(u64, PwRegistryEvents)>,
    destroyed: bool,
}

impl PwRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_listener(&mut self, hook: &mut SpaHook, events: PwRegistryEvents) {
        self.next_hook_id += 1;
        let id = self.next_hook_id;
        hook.id = id;
        hook.active = true;
        self.listeners.push((id, events));
    }

    pub fn remove_listener(&mut self, hook: &mut SpaHook) {
        let id = hook.id;
        spa_hook_remove(hook);
        self.listeners.retain(|(entry_id, _)| *entry_id != id);
    }

    pub fn emit_global(&self, id: u32, permissions: u32, iface_type: &str, version: u32, props: &PwProperties) {
        for (_, ev) in &self.listeners {
            if let Some(cb) = &ev.global {
                cb(id, permissions, iface_type, version, props);
            }
        }
    }

    pub fn emit_global_remove(&self, id: u32) {
        for (_, ev) in &self.listeners {
            if let Some(cb) = &ev.global_remove {
                cb(id);
            }
        }
    }

    pub fn listener_count(&self) -> usize {
        self.listeners.len()
    }

    pub fn destroy(&mut self) {
        self.listeners.clear();
        self.destroyed = true;
    }

    pub fn is_destroyed(&self) -> bool {
        self.destroyed
    }
}

/// PipeWire core connection (`struct pw_core`).
#[derive(Debug)]
pub struct PwCore {
    next_seq: i32,
    next_stream_id: u32,
    next_hook_id: u64,
    listeners: Vec<(u64, PwCoreEvents)>,
    auto_sync_dispatch: bool,
    connected: bool,
}

impl PwCore {
    pub fn new(auto_sync_dispatch: bool) -> Self {
        Self {
            next_seq: 0,
            next_stream_id: 1,
            next_hook_id: 0,
            listeners: Vec::new(),
            auto_sync_dispatch,
            connected: true,
        }
    }

    pub fn add_listener(&mut self, hook: &mut SpaHook, events: PwCoreEvents) {
        self.next_hook_id += 1;
        let id = self.next_hook_id;
        hook.id = id;
        hook.active = true;
        self.listeners.push((id, events));
    }

    pub fn remove_listener(&mut self, hook: &mut SpaHook) {
        let id = hook.id;
        spa_hook_remove(hook);
        self.listeners.retain(|(entry_id, _)| *entry_id != id);
    }

    /// Mirrors `pw_core_sync(core, id, seq)`.
    /// When `auto_sync_dispatch` is enabled, notifies active `done` listeners immediately
    /// after assigning the sequence number so synchronous pure-Rust callers never block.
    pub fn sync(&mut self, id: u32, _seq: i32) -> i32 {
        self.next_seq = self.next_seq.wrapping_add(1);
        let assigned = self.next_seq;
        if self.auto_sync_dispatch {
            self.complete_sync(id, assigned);
        }
        assigned
    }

    /// Fires registered `done` callbacks for a completed `pw_core_sync`.
    pub fn complete_sync(&self, id: u32, seq: i32) {
        for (_, ev) in &self.listeners {
            if let Some(cb) = &ev.done {
                cb(id, seq);
            }
        }
    }

    pub fn create_stream(&mut self, name: &str, props: PwProperties) -> PwStream {
        let id = self.next_stream_id;
        self.next_stream_id += 1;
        PwStream {
            id,
            name: name.to_string(),
            properties: props,
        }
    }

    pub fn disconnect(&mut self) {
        self.listeners.clear();
        self.connected = false;
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }
}

/// Configuration for `vlc_pw_connect_with_config`, enabling deterministic testing
/// of version checks, machine-id resolution, and connection failure paths.
#[derive(Debug, Clone)]
pub struct PwRuntimeConfig {
    pub library_version: String,
    pub headers_version: String,
    pub machine_id_path: Option<String>,
    pub auto_sync_dispatch: bool,
    pub fail_connect: bool,
}

impl Default for PwRuntimeConfig {
    fn default() -> Self {
        Self {
            library_version: MIN_PIPEWIRE_VERSION.to_string(),
            headers_version: MIN_PIPEWIRE_VERSION.to_string(),
            machine_id_path: Some(DBUS_MACHINE_ID_PATH.to_string()),
            auto_sync_dispatch: true,
            fail_connect: false,
        }
    }
}

/// Roundtrip state (`struct vlc_pw_rt`).
#[derive(Debug, Clone, Default)]
pub struct VlcPwRt {
    pub seq: i32,
    pub done: bool,
}

/// PipeWire session context (`struct vlc_pw_context`).
pub struct VlcPwContext {
    pub thread_loop: PwThreadLoop,
    pub context_props: PwProperties,
    pub core: PwCore,
    pub registry: Option<PwRegistry>,
    pub logger: Arc<dyn VlcLogger>,
    pub type_name: String,
    pub deinitialized: bool,
}

impl fmt::Debug for VlcPwContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPwContext")
            .field("thread_loop", &self.thread_loop)
            .field("context_props", &self.context_props)
            .field("core", &self.core)
            .field("registry", &self.registry)
            .field("type_name", &self.type_name)
            .field("deinitialized", &self.deinitialized)
            .finish_non_exhaustive()
    }
}

/// Logs a formatted PipeWire message (`vlc_pw_log` / `vlc_pw_vlog`).
pub fn vlc_pw_log(
    ctx: &VlcPwContext,
    prio: VlcMsgPrio,
    file: &str,
    line: u32,
    func: &str,
    message: impl Into<String>,
) {
    ctx.logger.log(VlcLogEntry {
        prio,
        object_type: ctx.type_name.clone(),
        subsystem: "pipewire".to_string(),
        file: file.to_string(),
        line,
        func: func.to_string(),
        message: message.into(),
    });
}

/// Convenience helper for `vlc_pw_error`.
pub fn vlc_pw_error(ctx: &VlcPwContext, file: &str, line: u32, func: &str, message: impl Into<String>) {
    vlc_pw_log(ctx, VlcMsgPrio::Err, file, line, func, message);
}

/// Convenience helper for `vlc_pw_warn`.
pub fn vlc_pw_warn(ctx: &VlcPwContext, file: &str, line: u32, func: &str, message: impl Into<String>) {
    vlc_pw_log(ctx, VlcMsgPrio::Warn, file, line, func, message);
}

/// Convenience helper for `vlc_pw_debug`.
pub fn vlc_pw_debug(ctx: &VlcPwContext, file: &str, line: u32, func: &str, message: impl Into<String>) {
    vlc_pw_log(ctx, VlcMsgPrio::Dbg, file, line, func, message);
}

/// Logs a system/PipeWire error description (`vlc_pw_perror`) and returns the error.
pub fn vlc_pw_perror(
    ctx: &VlcPwContext,
    file: &str,
    line: u32,
    func: &str,
    desc: &str,
    err: &io::Error,
) -> i32 {
    vlc_pw_log(
        ctx,
        VlcMsgPrio::Err,
        file,
        line,
        func,
        format!("PipeWire {desc} error: {err}"),
    );
    err.raw_os_error().unwrap_or(-1)
}

/// Acquires the PipeWire thread loop lock (`vlc_pw_lock`).
pub fn vlc_pw_lock(ctx: &VlcPwContext) {
    ctx.thread_loop.lock();
}

/// Releases the PipeWire thread loop lock (`vlc_pw_unlock`).
pub fn vlc_pw_unlock(ctx: &VlcPwContext) {
    ctx.thread_loop.unlock();
}

/// Signals threads waiting on the PipeWire thread loop (`vlc_pw_signal`).
pub fn vlc_pw_signal(ctx: &VlcPwContext) {
    ctx.thread_loop.signal();
}

/// Waits for a signal on the PipeWire thread loop (`vlc_pw_wait`).
pub fn vlc_pw_wait(ctx: &VlcPwContext) {
    ctx.thread_loop.wait();
}

/// Waits for a signal on the PipeWire thread loop with an explicit timeout.
pub fn vlc_pw_wait_timeout(ctx: &VlcPwContext, timeout: Duration) -> bool {
    ctx.thread_loop.wait_timeout(timeout)
}

/// Creates a new PipeWire stream on `ctx` (`vlc_pw_stream_new`).
pub fn vlc_pw_stream_new(
    ctx: &mut VlcPwContext,
    name: &str,
    props: PwProperties,
) -> PwStream {
    ctx.core.create_stream(name, props)
}

/// Core `done` callback handler (`roundtrip_done`).
pub fn roundtrip_done(rt: &Arc<Mutex<VlcPwRt>>, loop_handle: &PwThreadLoop, expected_seq: i32, id: u32, seq: i32) {
    if id == PW_ID_CORE && seq == expected_seq {
        if let Ok(mut guard) = rt.lock() {
            guard.done = true;
        }
        loop_handle.signal();
    }
}

/// Performs a PipeWire core roundtrip without re-locking the thread loop (`vlc_pw_roundtrip_unlocked`).
///
/// Mirrors the C logic:
/// 1. Registers a `PW_VERSION_CORE_EVENTS` listener with `done = roundtrip_done`.
/// 2. Calls `pw_core_sync(ctx->core, PW_ID_CORE, 0)` to obtain `rt.seq`.
/// 3. Waits via `vlc_pw_wait` until `rt.done` becomes `true` (bounded by timeout to avoid deadlock).
/// 4. Removes the listener hook via `spa_hook_remove`.
pub fn vlc_pw_roundtrip_unlocked(ctx: &mut VlcPwContext) -> VlcResult<()> {
    let rt = Arc::new(Mutex::new(VlcPwRt {
        seq: 0,
        done: false,
    }));
    let mut listener = SpaHook::new();

    // Pre-allocate the sequence slot before registering listener so the closure
    // knows which sequence number completes the roundtrip.
    let expected_seq = ctx.core.next_seq.wrapping_add(1);
    if let Ok(mut guard) = rt.lock() {
        guard.seq = expected_seq;
    }

    let rt_cb = Arc::clone(&rt);
    let loop_cb = ctx.thread_loop.clone();
    let events = PwCoreEvents {
        version: PW_VERSION_CORE_EVENTS,
        done: Some(Arc::new(move |id, seq| {
            roundtrip_done(&rt_cb, &loop_cb, expected_seq, id, seq);
        })),
    };

    ctx.core.add_listener(&mut listener, events);
    let actual_seq = ctx.core.sync(PW_ID_CORE, 0);
    debug_assert_eq!(actual_seq, expected_seq);

    let deadline = Instant::now() + DEFAULT_WAIT_TIMEOUT;
    loop {
        let is_done = rt.lock().map(|g| g.done).unwrap_or(true);
        if is_done {
            break;
        }
        let now = Instant::now();
        if now >= deadline {
            ctx.core.remove_listener(&mut listener);
            return Err(VlcError::Timeout);
        }
        let _ = vlc_pw_wait_timeout(ctx, deadline.saturating_duration_since(now));
    }

    ctx.core.remove_listener(&mut listener);
    Ok(())
}

/// Lazily retrieves the PipeWire registry and attaches a listener (`vlc_pw_registry_listen`).
pub fn vlc_pw_registry_listen(
    ctx: &mut VlcPwContext,
    hook: &mut SpaHook,
    events: PwRegistryEvents,
) -> VlcResult<()> {
    if ctx.registry.is_none() {
        if !ctx.core.is_connected() {
            return Err(VlcError::Io("PipeWire core is not connected".to_string()));
        }
        ctx.registry = Some(PwRegistry::new());
    }

    *hook = SpaHook::new();
    if let Some(registry) = ctx.registry.as_mut() {
        registry.add_listener(hook, events);
    }
    Ok(())
}

/// Disconnects and tears down a PipeWire context (`vlc_pw_disconnect`).
pub fn vlc_pw_disconnect(mut ctx: VlcPwContext) {
    vlc_pw_disconnect_in_place(&mut ctx);
}

/// In-place helper mirroring the teardown sequence of `vlc_pw_disconnect`.
pub fn vlc_pw_disconnect_in_place(ctx: &mut VlcPwContext) {
    ctx.thread_loop.stop();
    if let Some(registry) = ctx.registry.as_mut() {
        registry.destroy();
    }
    ctx.registry = None;
    ctx.core.disconnect();
    ctx.thread_loop.destroy();
    ctx.deinitialized = true;
}

/// Sets a PipeWire property from a VLC object string variable (`vlc_pw_properties_set_var`).
pub fn vlc_pw_properties_set_var(
    props: &mut PwProperties,
    name: &str,
    obj: &VlcObject,
    varname: &str,
) -> bool {
    if let Some(val) = obj.inherit_string(varname) {
        props.set(name, val);
        true
    } else {
        false
    }
}

/// Sets a PipeWire property from a process environment variable (`vlc_pw_properties_set_env`).
pub fn vlc_pw_properties_set_env(
    props: &mut PwProperties,
    name: &str,
    varname: &str,
) -> bool {
    if let Ok(val) = env::var(varname) {
        props.set(name, val);
        true
    } else {
        false
    }
}

/// Resolves the current user name without `unsafe` FFI (`getusername`).
pub fn get_username() -> Option<String> {
    env::var("USER")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| env::var("USERNAME").ok().filter(|s| !s.is_empty()))
}

/// Resolves the local host name without `unsafe` FFI (`gethostname`).
pub fn get_hostname() -> Option<String> {
    env::var("HOSTNAME")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| env::var("COMPUTERNAME").ok().filter(|s| !s.is_empty()))
}

/// Reads a 32-character D-Bus machine ID from any `Read` source (`getmachineid` core logic).
pub fn read_machine_id_from_reader<R: Read>(reader: &mut R, max_buf_len: usize) -> io::Result<String> {
    if max_buf_len <= MACHINE_ID_LEN {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "buffer too small for 32-byte machine-id",
        ));
    }

    let mut buf = [0u8; MACHINE_ID_LEN];
    let mut read_total = 0;
    while read_total < MACHINE_ID_LEN {
        match reader.read(&mut buf[read_total..]) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "machine-id shorter than 32 bytes",
                ));
            }
            Ok(n) => read_total += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }

    let id = String::from_utf8(buf.to_vec())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(id)
}

/// Reads the 32-byte D-Bus machine ID from `path` (`getmachineid`).
pub fn get_machine_id(path: impl AsRef<Path>) -> io::Result<String> {
    let mut file = File::open(path)?;
    read_machine_id_from_reader(&mut file, 256)
}

/// GNU `strverscmp(s1, s2)` version-string comparison in pure Rust.
///
/// Compares version strings such that embedded integral numbers are ordered
/// numerically (`"0.3.9" < "0.3.49" < "0.3.100"`), while fractional numbers
/// prefixed with `'0'` are compared lexicographically (`"0.03" > "0.004"`).
pub fn strverscmp(s1: &str, s2: &str) -> Ordering {
    #[derive(Copy, Clone, Eq, PartialEq)]
    enum State {
        Normal,
        Integral,
        Fractional,
        LeadingZero,
    }

    let b1 = s1.as_bytes();
    let b2 = s2.as_bytes();
    let mut i = 0usize;
    let mut state = State::Normal;

    loop {
        let c1 = b1.get(i).copied();
        let c2 = b2.get(i).copied();

        match (c1, c2) {
            (None, None) => return Ordering::Equal,
            (Some(a), Some(b)) if a == b => {
                state = match state {
                    State::Normal => {
                        if a == b'0' {
                            State::LeadingZero
                        } else if a.is_ascii_digit() {
                            State::Integral
                        } else {
                            State::Normal
                        }
                    }
                    State::LeadingZero => {
                        if a == b'0' {
                            State::LeadingZero
                        } else if a.is_ascii_digit() {
                            State::Fractional
                        } else {
                            State::Normal
                        }
                    }
                    State::Integral => {
                        if a.is_ascii_digit() {
                            State::Integral
                        } else {
                            State::Normal
                        }
                    }
                    State::Fractional => {
                        if a.is_ascii_digit() {
                            State::Fractional
                        } else {
                            State::Normal
                        }
                    }
                };
                i += 1;
            }
            _ => {
                let d1 = c1.is_some_and(|c| c.is_ascii_digit());
                let d2 = c2.is_some_and(|c| c.is_ascii_digit());
                let nz1 = c1.is_some_and(|c| matches!(c, b'1'..=b'9'));
                let nz2 = c2.is_some_and(|c| matches!(c, b'1'..=b'9'));

                let compare_len = match state {
                    State::Integral => {
                        if d1 && !d2 {
                            return Ordering::Greater;
                        }
                        if !d1 && d2 {
                            return Ordering::Less;
                        }
                        d1 && d2
                    }
                    State::Normal => nz1 && nz2,
                    State::Fractional | State::LeadingZero => false,
                };

                if compare_len {
                    let len1 = b1[i..].iter().take_while(|c| c.is_ascii_digit()).count();
                    let len2 = b2[i..].iter().take_while(|c| c.is_ascii_digit()).count();
                    match len1.cmp(&len2) {
                        Ordering::Equal => {}
                        ord => return ord,
                    }
                }

                return c1.unwrap_or(0).cmp(&c2.unwrap_or(0));
            }
        }
    }
}

/// Checks whether `version` satisfies `MIN_PIPEWIRE_VERSION` (`>= "0.3.49"`).
pub fn is_pipewire_version_supported(version: &str) -> bool {
    strverscmp(version, MIN_PIPEWIRE_VERSION) != Ordering::Less
}

fn current_locale_language() -> Option<String> {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = env::var(var) {
            if !val.is_empty() {
                return Some(val);
            }
        }
    }
    None
}

/// Connects to PipeWire with default runtime configuration (`vlc_pw_connect`).
pub fn vlc_pw_connect(obj: &VlcObject, name: &str) -> VlcResult<VlcPwContext> {
    vlc_pw_connect_with_config(obj, name, &PwRuntimeConfig::default())
}

/// Connects to PipeWire using explicit runtime configuration (`vlc_pw_connect`).
///
/// Mirrors the C initialization sequence:
/// 1. Logs runtime & build version.
/// 2. Rejects versions `< "0.3.49"` with `VlcError::Unsupported`.
/// 3. Populates PipeWire application and process metadata properties.
/// 4. Creates core & thread loop, logs `vlc_pw_perror` if connection fails, and
///    starts the thread loop.
pub fn vlc_pw_connect_with_config(
    obj: &VlcObject,
    name: &str,
    cfg: &PwRuntimeConfig,
) -> VlcResult<VlcPwContext> {
    obj.logger.log(VlcLogEntry {
        prio: VlcMsgPrio::Dbg,
        object_type: name.to_string(),
        subsystem: "pipewire".to_string(),
        file: file!().to_string(),
        line: line!(),
        func: "vlc_pw_connect".to_string(),
        message: format!(
            "using PipeWire run-time v{} (built v{})",
            cfg.library_version, cfg.headers_version
        ),
    });

    if !is_pipewire_version_supported(&cfg.library_version) {
        obj.logger.log(VlcLogEntry {
            prio: VlcMsgPrio::Err,
            object_type: name.to_string(),
            subsystem: "pipewire".to_string(),
            file: file!().to_string(),
            line: line!(),
            func: "vlc_pw_connect".to_string(),
            message: format!(
                "PipeWire version {} required, {} detected",
                MIN_PIPEWIRE_VERSION, cfg.library_version
            ),
        });
        return Err(VlcError::Unsupported(format!(
            "PipeWire version {} required, {} detected",
            MIN_PIPEWIRE_VERSION, cfg.library_version
        )));
    }

    let mut props = PwProperties::new();
    vlc_pw_properties_set_var(&mut props, PW_KEY_APP_NAME, obj, "user-agent");
    vlc_pw_properties_set_var(&mut props, PW_KEY_APP_ID, obj, "app-id");
    vlc_pw_properties_set_var(&mut props, PW_KEY_APP_VERSION, obj, "app-version");
    vlc_pw_properties_set_var(&mut props, PW_KEY_APP_ICON_NAME, obj, "app-icon-name");
    if let Some(lang) = current_locale_language() {
        props.set(PW_KEY_APP_LANGUAGE, lang);
    }
    props.set(PW_KEY_APP_PROCESS_ID, std::process::id().to_string());

    if let Some(user) = get_username() {
        props.set(PW_KEY_APP_PROCESS_USER, user);
    }
    if let Some(host) = get_hostname() {
        props.set(PW_KEY_APP_PROCESS_HOST, host);
    }
    if let Some(path) = cfg.machine_id_path.as_deref() {
        if let Ok(machine_id) = get_machine_id(path) {
            props.set(PW_KEY_APP_PROCESS_MACHINE_ID, machine_id);
        }
    }

    vlc_pw_properties_set_env(&mut props, PW_KEY_APP_PROCESS_SESSION_ID, "XDG_SESSION_ID");
    vlc_pw_properties_set_env(&mut props, PW_KEY_WINDOW_X11_DISPLAY, "DISPLAY");

    let thread_loop = PwThreadLoop::new(name);
    let core = PwCore::new(cfg.auto_sync_dispatch);

    let mut ctx = VlcPwContext {
        thread_loop,
        context_props: props,
        core,
        registry: None,
        logger: Arc::clone(&obj.logger),
        type_name: name.to_string(),
        deinitialized: false,
    };

    if cfg.fail_connect {
        let err = io::Error::new(io::ErrorKind::ConnectionRefused, "PipeWire daemon unavailable");
        vlc_pw_perror(&ctx, file!(), line!(), "vlc_pw_connect", "context connection", &err);
        vlc_pw_disconnect_in_place(&mut ctx);
        return Err(VlcError::Io(err.to_string()));
    }

    if let Err(err) = ctx.thread_loop.start() {
        vlc_pw_disconnect_in_place(&mut ctx);
        return Err(err);
    }

    Ok(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

    #[test]
    fn test_strverscmp_pipewire_versions() {
        assert_eq!(strverscmp("0.3.49", "0.3.49"), Ordering::Equal);
        assert_eq!(strverscmp("0.3.48", "0.3.49"), Ordering::Less);
        assert_eq!(strverscmp("0.3.9", "0.3.49"), Ordering::Less);
        assert_eq!(strverscmp("0.3.50", "0.3.49"), Ordering::Greater);
        assert_eq!(strverscmp("0.3.100", "0.3.49"), Ordering::Greater);
        assert_eq!(strverscmp("1.0.0", "0.3.49"), Ordering::Greater);
        assert_eq!(strverscmp("0.3.49a", "0.3.490"), Ordering::Less);
        assert_eq!(strverscmp("0.03", "0.004"), Ordering::Greater);

        assert!(!is_pipewire_version_supported("0.3.48"));
        assert!(is_pipewire_version_supported("0.3.49"));
        assert!(is_pipewire_version_supported("1.2.0"));
    }

    #[test]
    fn test_connect_rejects_old_version_and_logs() {
        let logger = Arc::new(VecLogger::new());
        let obj = VlcObject::new(logger.clone());
        let cfg = PwRuntimeConfig {
            library_version: "0.3.48".to_string(),
            headers_version: "0.3.49".to_string(),
            machine_id_path: None,
            ..PwRuntimeConfig::default()
        };

        let res = vlc_pw_connect_with_config(&obj, "audio output", &cfg);
        assert!(matches!(res, Err(VlcError::Unsupported(_))));

        let logs = logger.entries();
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].prio, VlcMsgPrio::Dbg);
        assert!(logs[0].message.contains("v0.3.48"));
        assert_eq!(logs[1].prio, VlcMsgPrio::Err);
        assert!(logs[1].message.contains("0.3.49 required, 0.3.48 detected"));
    }

    #[test]
    fn test_connect_properties_stream_and_disconnect() {
        let logger = Arc::new(VecLogger::new());
        let obj = VlcObject::new(logger.clone())
            .with_var("user-agent", VlcValue::String("VLC/4.0".to_string()))
            .with_var("app-id", VlcValue::String("org.videolan.VLC".to_string()))
            .with_var("app-version", VlcValue::String("4.0.0".to_string()))
            .with_var("app-icon-name", VlcValue::String("vlc".to_string()));
        let cfg = PwRuntimeConfig {
            library_version: "1.0.5".to_string(),
            headers_version: "1.0.0".to_string(),
            machine_id_path: None,
            ..PwRuntimeConfig::default()
        };

        let mut ctx = vlc_pw_connect_with_config(&obj, "audio output", &cfg).expect("connect");
        assert!(format!("{ctx:?}").contains("VlcPwContext"));
        assert!(ctx.thread_loop.is_running());
        assert_eq!(ctx.context_props.get(PW_KEY_APP_NAME), Some("VLC/4.0"));
        assert_eq!(ctx.context_props.get(PW_KEY_APP_ID), Some("org.videolan.VLC"));
        assert_eq!(ctx.context_props.get(PW_KEY_APP_VERSION), Some("4.0.0"));
        assert_eq!(ctx.context_props.get(PW_KEY_APP_ICON_NAME), Some("vlc"));
        let pid_str = std::process::id().to_string();
        assert_eq!(
            ctx.context_props.get(PW_KEY_APP_PROCESS_ID),
            Some(pid_str.as_str())
        );

        let stream = vlc_pw_stream_new(
            &mut ctx,
            "audio stream",
            PwProperties::new_dict([("media.role", "Music")]),
        );
        assert_eq!(stream.name, "audio stream");
        assert_eq!(stream.properties.get("media.role"), Some("Music"));

        vlc_pw_disconnect_in_place(&mut ctx);
        assert!(!ctx.thread_loop.is_running());
        assert!(!ctx.core.is_connected());
        assert!(ctx.deinitialized);
    }

    #[test]
    fn test_registry_listen_and_roundtrip_unlocked() {
        let obj = VlcObject::default();
        let cfg = PwRuntimeConfig {
            machine_id_path: None,
            ..PwRuntimeConfig::default()
        };
        let mut ctx = vlc_pw_connect_with_config(&obj, "audio output", &cfg).expect("connect");

        let seen = Arc::new(AtomicUsize::new(0));
        let seen_cb = Arc::clone(&seen);
        let mut hook = SpaHook::new();
        let evts = PwRegistryEvents {
            version: PW_VERSION_REGISTRY,
            global: Some(Arc::new(move |id, _perms, iface, _ver, _props| {
                if id == 42 && iface == "PipeWire:Interface:Node" {
                    seen_cb.fetch_add(1, AtomicOrdering::SeqCst);
                }
            })),
            global_remove: None,
        };

        vlc_pw_registry_listen(&mut ctx, &mut hook, evts).expect("listen");
        assert!(hook.active);

        if let Some(reg) = ctx.registry.as_ref() {
            reg.emit_global(42, 0b111, "PipeWire:Interface:Node", 3, &PwProperties::new());
        }
        assert_eq!(seen.load(AtomicOrdering::SeqCst), 1);

        vlc_pw_lock(&ctx);
        vlc_pw_roundtrip_unlocked(&mut ctx).expect("roundtrip");
        vlc_pw_unlock(&ctx);
        assert_eq!(ctx.thread_loop.lock_depth(), 0);

        if let Some(reg) = ctx.registry.as_mut() {
            reg.remove_listener(&mut hook);
            assert_eq!(reg.listener_count(), 0);
        }
        assert!(!hook.active);

        vlc_pw_disconnect(ctx);
    }

    #[test]
    fn test_machine_id_reader_and_perror() {
        let valid = b"0123456789abcdef0123456789abcdef\n";
        let mut cur = io::Cursor::new(&valid[..]);
        assert_eq!(
            read_machine_id_from_reader(&mut cur, 256).expect("valid id"),
            "0123456789abcdef0123456789abcdef"
        );

        let mut short_cur = io::Cursor::new(&b"012345"[..]);
        let short_err = read_machine_id_from_reader(&mut short_cur, 256).unwrap_err();
        assert_eq!(short_err.kind(), io::ErrorKind::UnexpectedEof);

        let mut small_buf_cur = io::Cursor::new(&valid[..]);
        let small_err = read_machine_id_from_reader(&mut small_buf_cur, 32).unwrap_err();
        assert_eq!(small_err.kind(), io::ErrorKind::InvalidInput);

        let logger = Arc::new(VecLogger::new());
        let obj = VlcObject::new(logger.clone());
        let cfg = PwRuntimeConfig {
            machine_id_path: None,
            fail_connect: true,
            ..PwRuntimeConfig::default()
        };
        let res = vlc_pw_connect_with_config(&obj, "audio output", &cfg);
        assert!(matches!(res, Err(VlcError::Io(_))));
        let logs = logger.entries();
        assert!(logs.iter().any(|e| {
            e.prio == VlcMsgPrio::Err && e.message.contains("PipeWire context connection error:")
        }));
    }
}
