//! Pure-Rust port of `videolan/vlc` `modules/audio_output/vlcpulse.c`.
//!
//! PulseAudio support library for LibVLC plugins.
//!
//! Upstream provenance:
//! - Original file: `modules/audio_output/vlcpulse.c` (~293 LOC) and `vlcpulse.h`
//! - Copyright (C) 2009-2011 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Module name (`vlc_module_name` in `vlcpulse.c`).
pub const VLC_MODULE_NAME: &str = "vlcpulse";

/// PulseAudio protocol version compiled against (`PA_PROTOCOL_VERSION`).
pub const PA_PROTOCOL_VERSION: u32 = 35;

/// Default PulseAudio library version string reported by `pa_get_library_version`.
pub const PA_LIBRARY_VERSION: &str = "17.0.0";

/// Default PulseAudio headers version string reported by `pa_get_headers_version`.
pub const PA_HEADERS_VERSION: &str = "17.0.0";

/// Maximum truncate length for `PA_PROP_APPLICATION_PROCESS_MACHINE_ID` (`"%.32s"`).
pub const PA_MACHINE_ID_MAX_LEN: usize = 32;

// PulseAudio property list keys (`pulse/proplist.h`).
pub const PA_PROP_APPLICATION_NAME: &str = "application.name";
pub const PA_PROP_APPLICATION_ID: &str = "application.id";
pub const PA_PROP_APPLICATION_VERSION: &str = "application.version";
pub const PA_PROP_APPLICATION_ICON_NAME: &str = "application.icon_name";
pub const PA_PROP_APPLICATION_LANGUAGE: &str = "application.language";
pub const PA_PROP_APPLICATION_PROCESS_ID: &str = "application.process.id";
pub const PA_PROP_APPLICATION_PROCESS_USER: &str = "application.process.user";
pub const PA_PROP_APPLICATION_PROCESS_HOST: &str = "application.process.host";
pub const PA_PROP_APPLICATION_PROCESS_MACHINE_ID: &str = "application.process.machine_id";
pub const PA_PROP_APPLICATION_PROCESS_SESSION_ID: &str = "application.process.session_id";

/// Log severity levels mirroring VLC's `msg_Dbg`, `msg_Warn`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogLevel {
    Debug,
    Warn,
    Err,
}

/// Recorded VLC diagnostic message.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogEntry {
    pub level: VlcLogLevel,
    pub message: String,
}

/// Minimal pure-Rust abstraction of `vlc_object_t` for logging and inheriting
/// string configuration variables (`var_InheritString`, `msg_*`).
pub trait VlcObject {
    /// Emits a diagnostic message (`msg_Dbg` / `msg_Warn` / `msg_Err`).
    fn msg(&mut self, level: VlcLogLevel, message: String);

    /// Inherits a string variable (`var_InheritString`).
    fn var_inherit_string(&self, name: &str) -> Option<String>;

    /// Convenience helper for `msg_Dbg`.
    fn msg_dbg(&mut self, message: &str) {
        self.msg(VlcLogLevel::Debug, message.to_owned());
    }

    /// Convenience helper for `msg_Warn`.
    fn msg_warn(&mut self, message: &str) {
        self.msg(VlcLogLevel::Warn, message.to_owned());
    }

    /// Convenience helper for `msg_Err`.
    fn msg_err(&mut self, message: &str) {
        self.msg(VlcLogLevel::Err, message.to_owned());
    }
}

/// Concrete in-memory `VlcObject` implementation holding inherited variables
/// and capturing emitted log messages.
#[derive(Debug, Default, Clone)]
pub struct VlcObjectContext {
    pub vars: HashMap<String, String>,
    pub logs: Vec<VlcLogEntry>,
}

impl VlcObjectContext {
    /// Creates an empty `VlcObjectContext`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets an inherited string variable on this object.
    pub fn set_var(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.vars.insert(name.into(), value.into());
    }

    /// Returns all captured log entries.
    pub fn logs(&self) -> &[VlcLogEntry] {
        &self.logs
    }
}

impl VlcObject for VlcObjectContext {
    fn msg(&mut self, level: VlcLogLevel, message: String) {
        self.logs.push(VlcLogEntry { level, message });
    }

    fn var_inherit_string(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }
}

/// PulseAudio error codes (`pa_error_code_t` from `pulse/def.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum PaErrorCode {
    #[default]
    Ok = 0,
    Access = 1,
    Command = 2,
    Invalid = 3,
    Exist = 4,
    NoEntity = 5,
    ConnectionRefused = 6,
    Protocol = 7,
    Timeout = 8,
    AuthKey = 9,
    Internal = 10,
    ConnectionTerminated = 11,
    Killed = 12,
    InvalidServer = 13,
    ModInitFailed = 14,
    BadState = 15,
    NoData = 16,
    Version = 17,
    TooLarge = 18,
    NotSupported = 19,
    Unknown = 20,
    NoExtension = 21,
    Obsolete = 22,
    NotImplemented = 23,
    Forked = 24,
    Io = 25,
    Busy = 26,
}

/// Returns a human-readable description for a PulseAudio error (`pa_strerror`).
pub const fn pa_strerror(err: PaErrorCode) -> &'static str {
    match err {
        PaErrorCode::Ok => "OK",
        PaErrorCode::Access => "Access denied",
        PaErrorCode::Command => "Unknown command",
        PaErrorCode::Invalid => "Invalid argument",
        PaErrorCode::Exist => "Entity exists",
        PaErrorCode::NoEntity => "No such entity",
        PaErrorCode::ConnectionRefused => "Connection refused",
        PaErrorCode::Protocol => "Protocol error",
        PaErrorCode::Timeout => "Timeout",
        PaErrorCode::AuthKey => "No authentication key",
        PaErrorCode::Internal => "Internal error",
        PaErrorCode::ConnectionTerminated => "Connection terminated",
        PaErrorCode::Killed => "Entity killed",
        PaErrorCode::InvalidServer => "Invalid server",
        PaErrorCode::ModInitFailed => "Module initialization failed",
        PaErrorCode::BadState => "Bad state",
        PaErrorCode::NoData => "No data",
        PaErrorCode::Version => "Incompatible protocol version",
        PaErrorCode::TooLarge => "Too large",
        PaErrorCode::NotSupported => "Not supported",
        PaErrorCode::Unknown => "Unknown error code",
        PaErrorCode::NoExtension => "No such extension",
        PaErrorCode::Obsolete => "Obsolete functionality",
        PaErrorCode::NotImplemented => "Not implemented",
        PaErrorCode::Forked => "Client forked",
        PaErrorCode::Io => "Input/output error",
        PaErrorCode::Busy => "Device or resource busy",
    }
}

/// PulseAudio context connection state (`pa_context_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PaContextState {
    #[default]
    Unconnected,
    Connecting,
    Authorizing,
    SettingName,
    Ready,
    Failed,
    Terminated,
}

/// PulseAudio property list (`pa_proplist`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PaProplist {
    entries: BTreeMap<String, String>,
}

impl PaProplist {
    /// Creates an empty property list (`pa_proplist_new`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a string property (`pa_proplist_sets`).
    pub fn sets(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(key.into(), value.into());
    }

    /// Retrieves a string property (`pa_proplist_gets`).
    pub fn gets(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// Returns `true` if the property list contains `key`.
    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// Returns the number of properties stored.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the property list is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates over `(key, value)` pairs in sorted order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

/// Process and environment metadata gathered by `vlc_pa_connect`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcProcessInfo {
    pub locale: String,
    pub pid: u32,
    pub user: Option<String>,
    pub hostname: Option<String>,
    pub xdg_session_cookie: Option<String>,
}

impl Default for VlcProcessInfo {
    fn default() -> Self {
        Self::from_env()
    }
}

impl VlcProcessInfo {
    /// Collects locale, PID, username, hostname, and `XDG_SESSION_COOKIE`
    /// from the current process environment.
    pub fn from_env() -> Self {
        let locale = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LC_MESSAGES"))
            .or_else(|_| std::env::var("LANG"))
            .unwrap_or_else(|_| "C".to_owned());

        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .or_else(|_| std::env::var("USERNAME"))
            .ok()
            .filter(|s| !s.is_empty());

        let hostname = std::env::var("HOSTNAME")
            .or_else(|_| std::env::var("COMPUTERNAME"))
            .ok()
            .filter(|s| !s.is_empty());

        let xdg_session_cookie = std::env::var("XDG_SESSION_COOKIE")
            .ok()
            .filter(|s| !s.is_empty());

        Self {
            locale,
            pid: std::process::id(),
            user,
            hostname,
            xdg_session_cookie,
        }
    }
}

/// Timer event handle created via `pa_context_rttime_new` (`pa_time_event`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PaTimeEvent {
    pub id: u64,
    pub timestamp_us: u64,
    pub active: bool,
}

impl PaTimeEvent {
    /// Creates a new active timer event.
    pub const fn new(id: u64, timestamp_us: u64) -> Self {
        Self {
            id,
            timestamp_us,
            active: true,
        }
    }
}

/// Mainloop abstraction API (`pa_mainloop_api`), supporting `time_free`
/// used by `vlc_pa_rttime_free`.
#[derive(Debug, Default, Clone)]
pub struct PaMainloopApi {
    freed_events: Vec<u64>,
}

impl PaMainloopApi {
    /// Creates a new `PaMainloopApi`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Frees a timer event (`api->time_free(e)`).
    pub fn time_free(&mut self, event: &mut PaTimeEvent) {
        if event.active {
            event.active = false;
            self.freed_events.push(event.id);
        }
    }

    /// Returns the IDs of all timer events freed through this API.
    pub fn freed_events(&self) -> &[u64] {
        &self.freed_events
    }
}

#[derive(Debug)]
struct MainloopShared {
    running: bool,
    locked: bool,
    signal_seq: u64,
    wait_timeout: Duration,
    api: PaMainloopApi,
}

/// Pure-Rust representation of `pa_threaded_mainloop`.
#[derive(Debug, Clone)]
pub struct PaThreadedMainloop {
    shared: Arc<(Mutex<MainloopShared>, Condvar)>,
}

impl Default for PaThreadedMainloop {
    fn default() -> Self {
        Self::new()
    }
}

impl PaThreadedMainloop {
    /// Creates a new stopped threaded mainloop (`pa_threaded_mainloop_new`).
    pub fn new() -> Self {
        Self {
            shared: Arc::new((
                Mutex::new(MainloopShared {
                    running: false,
                    locked: false,
                    signal_seq: 0,
                    wait_timeout: Duration::from_millis(50),
                    api: PaMainloopApi::new(),
                }),
                Condvar::new(),
            )),
        }
    }

    /// Sets the bounded timeout used by `wait` so waiters never hang indefinitely.
    pub fn set_wait_timeout(&self, timeout: Duration) {
        if let Ok(mut guard) = self.shared.0.lock() {
            guard.wait_timeout = timeout;
        }
    }

    /// Starts the mainloop (`pa_threaded_mainloop_start`).
    pub fn start(&self) -> VlcResult<()> {
        let mut guard = self
            .shared
            .0
            .lock()
            .map_err(|_| VlcError::Generic("mainloop mutex poisoned".to_owned()))?;
        guard.running = true;
        Ok(())
    }

    /// Stops the mainloop and wakes any waiting threads (`pa_threaded_mainloop_stop`).
    pub fn stop(&self) {
        if let Ok(mut guard) = self.shared.0.lock() {
            guard.running = false;
            guard.signal_seq = guard.signal_seq.wrapping_add(1);
            self.shared.1.notify_all();
        }
    }

    /// Frees the mainloop handle (`pa_threaded_mainloop_free`).
    pub fn free(self) {
        self.stop();
    }

    /// Returns `true` if the mainloop has been started and not yet stopped.
    pub fn is_running(&self) -> bool {
        self.shared.0.lock().map(|g| g.running).unwrap_or(false)
    }

    /// Acquires the mainloop logical lock (`pa_threaded_mainloop_lock`).
    pub fn lock(&self) {
        if let Ok(mut guard) = self.shared.0.lock() {
            guard.locked = true;
        }
    }

    /// Releases the mainloop logical lock (`pa_threaded_mainloop_unlock`).
    pub fn unlock(&self) {
        if let Ok(mut guard) = self.shared.0.lock() {
            guard.locked = false;
        }
    }

    /// Returns `true` while the mainloop lock flag is held.
    pub fn is_locked(&self) -> bool {
        self.shared.0.lock().map(|g| g.locked).unwrap_or(false)
    }

    /// Signals waiting threads (`pa_threaded_mainloop_signal`).
    pub fn signal(&self, _wait_for_accept: i32) {
        if let Ok(mut guard) = self.shared.0.lock() {
            guard.signal_seq = guard.signal_seq.wrapping_add(1);
            self.shared.1.notify_all();
        }
    }

    /// Returns the number of `signal()` calls observed so far.
    pub fn signal_count(&self) -> u64 {
        self.shared.0.lock().map(|g| g.signal_seq).unwrap_or(0)
    }

    /// Waits for a signal on the mainloop (`pa_threaded_mainloop_wait`).
    ///
    /// Uses a bounded `wait_timeout` and returns `Err(VlcError::Timeout)` if no
    /// signal arrives within the configured timeout or if the mainloop stops.
    pub fn wait(&self) -> VlcResult<()> {
        let mut guard = self
            .shared
            .0
            .lock()
            .map_err(|_| VlcError::Generic("mainloop mutex poisoned".to_owned()))?;
        if !guard.running {
            return Err(VlcError::BadVar);
        }
        let start_seq = guard.signal_seq;
        let timeout = guard.wait_timeout;
        let was_locked = guard.locked;
        guard.locked = false;

        let (mut next_guard, wait_res) = self
            .shared
            .1
            .wait_timeout_while(guard, timeout, |st| st.running && st.signal_seq == start_seq)
            .map_err(|_| VlcError::Generic("mainloop condvar poisoned".to_owned()))?;

        next_guard.locked = was_locked;
        if wait_res.timed_out() && next_guard.signal_seq == start_seq {
            return Err(VlcError::Timeout);
        }
        Ok(())
    }

    /// Provides mutable access to the associated `PaMainloopApi`
    /// (`pa_threaded_mainloop_get_api`).
    pub fn with_api<R>(&self, f: impl FnOnce(&mut PaMainloopApi) -> R) -> VlcResult<R> {
        let mut guard = self
            .shared
            .0
            .lock()
            .map_err(|_| VlcError::Generic("mainloop mutex poisoned".to_owned()))?;
        Ok(f(&mut guard.api))
    }
}

/// Callback invoked when a PulseAudio context changes state.
pub type ContextStateCallback = Box<dyn FnMut(&PaContext, &PaThreadedMainloop) + Send>;

/// Callback invoked when an unhandled PulseAudio context event arrives.
pub type ContextEventCallback =
    Box<dyn FnMut(&PaContext, &str, &PaProplist, &mut dyn VlcObject) + Send>;

/// Metadata describing an established PulseAudio server connection.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PaServerConnection {
    pub is_local: bool,
    pub server: String,
    pub client_index: u32,
    pub protocol_version: u32,
    pub server_protocol_version: u32,
}

impl Default for PaServerConnection {
    fn default() -> Self {
        Self {
            is_local: true,
            server: "unix:/run/user/1000/pulse/native".to_owned(),
            client_index: 1,
            protocol_version: PA_PROTOCOL_VERSION,
            server_protocol_version: PA_PROTOCOL_VERSION,
        }
    }
}

/// Backend connector used by `vlc_pa_connect_with` to drive server connection
/// state transitions in pure Rust without FFI.
pub trait PaBackend {
    /// Attempts to connect `ctx` to a PulseAudio server.
    ///
    /// Implementations should update `ctx` state (typically `Ready` or `Failed`)
    /// and populate server metadata on success.
    fn connect(&self, ctx: &mut PaContext, mainloop: &PaThreadedMainloop) -> Result<(), ()>;
}

/// Default backend used when no PulseAudio daemon is attached (`ConnectionRefused`).
#[derive(Debug, Default, Copy, Clone)]
pub struct UnavailablePaBackend;

impl PaBackend for UnavailablePaBackend {
    fn connect(&self, ctx: &mut PaContext, mainloop: &PaThreadedMainloop) -> Result<(), ()> {
        ctx.errno = PaErrorCode::ConnectionRefused;
        ctx.set_state(PaContextState::Failed, mainloop);
        Err(())
    }
}

/// In-memory simulated PulseAudio backend for deterministic testing and offline verification.
#[derive(Debug, Clone)]
pub struct SimulatedPaBackend {
    pub outcome: Result<PaServerConnection, PaErrorCode>,
}

impl Default for SimulatedPaBackend {
    fn default() -> Self {
        Self {
            outcome: Ok(PaServerConnection::default()),
        }
    }
}

impl PaBackend for SimulatedPaBackend {
    fn connect(&self, ctx: &mut PaContext, mainloop: &PaThreadedMainloop) -> Result<(), ()> {
        match &self.outcome {
            Ok(info) => {
                ctx.set_state(PaContextState::Connecting, mainloop);
                ctx.set_state(PaContextState::Authorizing, mainloop);
                ctx.set_state(PaContextState::SettingName, mainloop);
                ctx.is_local = info.is_local;
                ctx.server = Some(info.server.clone());
                ctx.index = info.client_index;
                ctx.protocol_version = info.protocol_version;
                ctx.server_protocol_version = info.server_protocol_version;
                ctx.errno = PaErrorCode::Ok;
                ctx.set_state(PaContextState::Ready, mainloop);
                Ok(())
            }
            Err(err) => {
                ctx.errno = *err;
                ctx.set_state(PaContextState::Failed, mainloop);
                Err(())
            }
        }
    }
}

/// Pure-Rust representation of `pa_context`.
pub struct PaContext {
    state: PaContextState,
    errno: PaErrorCode,
    name: Option<String>,
    proplist: PaProplist,
    is_local: bool,
    server: Option<String>,
    index: u32,
    protocol_version: u32,
    server_protocol_version: u32,
    state_callback: Option<ContextStateCallback>,
    event_callback: Option<ContextEventCallback>,
}

impl std::fmt::Debug for PaContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaContext")
            .field("state", &self.state)
            .field("errno", &self.errno)
            .field("name", &self.name)
            .field("proplist", &self.proplist)
            .field("is_local", &self.is_local)
            .field("server", &self.server)
            .field("index", &self.index)
            .field("protocol_version", &self.protocol_version)
            .field("server_protocol_version", &self.server_protocol_version)
            .finish()
    }
}

impl PaContext {
    /// Creates a new PulseAudio context (`pa_context_new_with_proplist`).
    pub fn new_with_proplist(name: Option<&str>, proplist: PaProplist) -> Self {
        Self {
            state: PaContextState::Unconnected,
            errno: PaErrorCode::Ok,
            name: name.map(str::to_owned),
            proplist,
            is_local: false,
            server: None,
            index: 0,
            protocol_version: PA_PROTOCOL_VERSION,
            server_protocol_version: 0,
            state_callback: None,
            event_callback: None,
        }
    }

    /// Returns the context client name.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the context property list.
    pub const fn proplist(&self) -> &PaProplist {
        &self.proplist
    }

    /// Returns the current connection state (`pa_context_get_state`).
    pub const fn get_state(&self) -> PaContextState {
        self.state
    }

    /// Transitions the context state and fires the state callback if registered.
    pub fn set_state(&mut self, state: PaContextState, mainloop: &PaThreadedMainloop) {
        self.state = state;
        if let Some(mut cb) = self.state_callback.take() {
            cb(self, mainloop);
            self.state_callback = Some(cb);
        }
    }

    /// Sets or clears the state callback (`pa_context_set_state_callback`).
    pub fn set_state_callback(&mut self, cb: Option<ContextStateCallback>) {
        self.state_callback = cb;
    }

    /// Sets or clears the event callback (`pa_context_set_event_callback`).
    pub fn set_event_callback(&mut self, cb: Option<ContextEventCallback>) {
        self.event_callback = cb;
    }

    /// Dispatches a server context event to the registered `event_callback`.
    pub fn emit_event(&mut self, name: &str, pl: &PaProplist, obj: &mut dyn VlcObject) {
        if let Some(mut cb) = self.event_callback.take() {
            cb(self, name, pl, obj);
            self.event_callback = Some(cb);
        }
    }

    /// Returns the last error code on the context (`pa_context_errno`).
    pub const fn errno(&self) -> PaErrorCode {
        self.errno
    }

    /// Sets the context error code.
    pub fn set_errno(&mut self, errno: PaErrorCode) {
        self.errno = errno;
    }

    /// Returns `true` if connected to a local server (`pa_context_is_local`).
    pub const fn is_local(&self) -> bool {
        self.is_local
    }

    /// Returns the connected server name (`pa_context_get_server`).
    pub fn get_server(&self) -> &str {
        self.server.as_deref().unwrap_or("")
    }

    /// Returns the client index assigned by the server (`pa_context_get_index`).
    pub const fn get_index(&self) -> u32 {
        self.index
    }

    /// Returns the client protocol version (`pa_context_get_protocol_version`).
    pub const fn get_protocol_version(&self) -> u32 {
        self.protocol_version
    }

    /// Returns the server protocol version (`pa_context_get_server_protocol_version`).
    pub const fn get_server_protocol_version(&self) -> u32 {
        self.server_protocol_version
    }

    /// Disconnects the context (`pa_context_disconnect`).
    pub fn disconnect(&mut self) {
        self.state = PaContextState::Terminated;
    }
}

/// PulseAudio sample formats (`pa_sample_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PaSampleFormat {
    U8,
    Alaw,
    Ulaw,
    S16Le,
    S16Be,
    #[default]
    Float32Le,
    Float32Be,
    S32Le,
    S32Be,
    S24Le,
    S24Be,
    S24In32Le,
    S24In32Be,
    Invalid,
}

/// Returns the byte size of one sample for `format` (`pa_sample_size_of_format`).
pub const fn pa_sample_size_of_format(format: PaSampleFormat) -> usize {
    match format {
        PaSampleFormat::U8 | PaSampleFormat::Alaw | PaSampleFormat::Ulaw => 1,
        PaSampleFormat::S16Le | PaSampleFormat::S16Be => 2,
        PaSampleFormat::S24Le | PaSampleFormat::S24Be => 3,
        PaSampleFormat::Float32Le
        | PaSampleFormat::Float32Be
        | PaSampleFormat::S32Le
        | PaSampleFormat::S32Be
        | PaSampleFormat::S24In32Le
        | PaSampleFormat::S24In32Be => 4,
        PaSampleFormat::Invalid => 0,
    }
}

/// PulseAudio sample specification (`pa_sample_spec`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PaSampleSpec {
    pub format: PaSampleFormat,
    pub rate: u32,
    pub channels: u8,
}

impl Default for PaSampleSpec {
    fn default() -> Self {
        Self {
            format: PaSampleFormat::Float32Le,
            rate: 48_000,
            channels: 2,
        }
    }
}

impl PaSampleSpec {
    /// Returns the byte size of one multi-channel PCM frame (`pa_frame_size`).
    pub const fn frame_size(&self) -> usize {
        pa_sample_size_of_format(self.format).saturating_mul(self.channels as usize)
    }

    /// Returns `true` if `format`, `rate`, and `channels` are valid (`pa_sample_spec_valid`).
    pub const fn is_valid(&self) -> bool {
        self.frame_size() > 0 && self.rate > 0 && self.channels > 0
    }
}

/// Converts a byte offset/length to microseconds for `ss` (`pa_bytes_to_usec`).
pub const fn pa_bytes_to_usec(length: u64, ss: &PaSampleSpec) -> u64 {
    let frame_size = ss.frame_size() as u64;
    if frame_size == 0 || ss.rate == 0 {
        return 0;
    }
    let frames = (length / frame_size) as u128;
    ((frames * 1_000_000) / (ss.rate as u128)) as u64
}

/// PulseAudio stream timing snapshot (`pa_timing_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PaTimingInfo {
    pub write_index: i64,
    pub write_index_corrupt: bool,
    pub read_index: i64,
    pub read_index_corrupt: bool,
}

/// Pure-Rust representation of `pa_stream` for timing and latency inspection.
#[derive(Debug, Clone)]
pub struct PaStream {
    sample_spec: PaSampleSpec,
    timing_info: Option<PaTimingInfo>,
    stream_time_us: Result<u64, PaErrorCode>,
}

impl PaStream {
    /// Creates a new stream with the given sample specification.
    pub fn new(sample_spec: PaSampleSpec) -> Self {
        Self {
            sample_spec,
            timing_info: None,
            stream_time_us: Err(PaErrorCode::NoData),
        }
    }

    /// Sets the current timing info (`pa_stream_get_timing_info`).
    pub fn set_timing_info(&mut self, info: Option<PaTimingInfo>) {
        self.timing_info = info;
    }

    /// Sets the interpolated stream read time in microseconds (`pa_stream_get_time`).
    pub fn set_stream_time(&mut self, time: Result<u64, PaErrorCode>) {
        self.stream_time_us = time;
    }

    /// Returns the stream sample specification (`pa_stream_get_sample_spec`).
    pub const fn get_sample_spec(&self) -> &PaSampleSpec {
        &self.sample_spec
    }

    /// Returns the stream timing info if available (`pa_stream_get_timing_info`).
    pub const fn get_timing_info(&self) -> Option<&PaTimingInfo> {
        self.timing_info.as_ref()
    }

    /// Returns the interpolated stream read time in microseconds (`pa_stream_get_time`).
    pub fn get_time(&self, ctx: &mut PaContext) -> Result<u64, ()> {
        match self.stream_time_us {
            Ok(rt) => Ok(rt),
            Err(err) => {
                ctx.set_errno(err);
                Err(())
            }
        }
    }
}

/// Returns the PulseAudio library version string (`pa_get_library_version`).
pub const fn pa_get_library_version() -> &'static str {
    PA_LIBRARY_VERSION
}

/// Returns the PulseAudio header version string (`pa_get_headers_version`).
pub const fn pa_get_headers_version() -> &'static str {
    PA_HEADERS_VERSION
}

/// Logs a PulseAudio context error using `msg_Err` (`vlc_pa_error` in `vlcpulse.c`).
pub fn vlc_pa_error(obj: &mut dyn VlcObject, msg: &str, ctx: &PaContext) {
    obj.msg_err(&format!("{msg}: {}", pa_strerror(ctx.errno())));
}

/// Context state callback (`context_state_cb` in `vlcpulse.c`).
///
/// Signals the threaded mainloop when the context reaches `Ready`, `Failed`,
/// or `Terminated`.
pub fn context_state_cb(ctx: &PaContext, mainloop: &PaThreadedMainloop) {
    match ctx.get_state() {
        PaContextState::Ready | PaContextState::Failed | PaContextState::Terminated => {
            mainloop.signal(0);
        }
        _ => {}
    }
}

/// Waits for `ctx` to reach `PaContextState::Ready` (`context_wait` in `vlcpulse.c`).
///
/// Returns `Err(())` if the context transitions to `Failed` or `Terminated`,
/// or if waiting on the mainloop fails/times out.
pub fn context_wait(ctx: &PaContext, mainloop: &PaThreadedMainloop) -> Result<(), ()> {
    loop {
        let state = ctx.get_state();
        if state == PaContextState::Ready {
            return Ok(());
        }
        if state == PaContextState::Failed || state == PaContextState::Terminated {
            return Err(());
        }
        if mainloop.wait().is_err() {
            return Err(());
        }
    }
}

/// Context event callback (`context_event_cb` in `vlcpulse.c`).
pub fn context_event_cb(
    _c: &PaContext,
    name: &str,
    _pl: &PaProplist,
    obj: &mut dyn VlcObject,
) {
    obj.msg_warn(&format!("unhandled context event \"{name}\""));
}

/// Truncates `s` to at most `max_bytes` bytes on a valid UTF-8 boundary
/// (faithful to `%.32s` in `pa_proplist_setf`).
fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Builds the client `PaProplist` from `obj` variables and `env` metadata,
/// mirroring the property-filling block in `vlc_pa_connect`.
pub fn build_client_proplist(
    obj: &dyn VlcObject,
    ua: Option<&str>,
    env: &VlcProcessInfo,
) -> PaProplist {
    let mut props = PaProplist::new();

    if let Some(ua) = ua {
        props.sets(PA_PROP_APPLICATION_NAME, ua);
    }
    if let Some(app_id) = obj.var_inherit_string("app-id") {
        props.sets(PA_PROP_APPLICATION_ID, app_id);
    }
    if let Some(app_ver) = obj.var_inherit_string("app-version") {
        props.sets(PA_PROP_APPLICATION_VERSION, app_ver);
    }
    if let Some(app_icon) = obj.var_inherit_string("app-icon-name") {
        props.sets(PA_PROP_APPLICATION_ICON_NAME, app_icon);
    }

    props.sets(PA_PROP_APPLICATION_LANGUAGE, &env.locale);
    props.sets(PA_PROP_APPLICATION_PROCESS_ID, env.pid.to_string());

    if let Some(user) = &env.user {
        props.sets(PA_PROP_APPLICATION_PROCESS_USER, user);
    }
    if let Some(host) = &env.hostname {
        props.sets(PA_PROP_APPLICATION_PROCESS_HOST, host);
    }
    if let Some(session) = &env.xdg_session_cookie {
        props.sets(
            PA_PROP_APPLICATION_PROCESS_MACHINE_ID,
            truncate_utf8_bytes(session, PA_MACHINE_ID_MAX_LEN),
        );
        props.sets(PA_PROP_APPLICATION_PROCESS_SESSION_ID, session);
    }

    props
}

/// Initializes the PulseAudio main loop and connects to the PulseAudio server
/// using explicit process info and backend (`vlc_pa_connect` in `vlcpulse.c`).
///
/// Returns `Some(PaContext)` and stores the started `PaThreadedMainloop` in
/// `mlp` on success; returns `None` and cleans up on error.
pub fn vlc_pa_connect_with(
    obj: &mut dyn VlcObject,
    mlp: &mut Option<PaThreadedMainloop>,
    env: &VlcProcessInfo,
    backend: &dyn PaBackend,
) -> Option<PaContext> {
    obj.msg_dbg(&format!("using library version {}", pa_get_library_version()));
    obj.msg_dbg(&format!(
        " (compiled with version {}, protocol {})",
        pa_get_headers_version(),
        PA_PROTOCOL_VERSION
    ));

    // Initialize main loop
    let mainloop = PaThreadedMainloop::new();
    if mainloop.start().is_err() {
        mainloop.free();
        return None;
    }

    // Fill in context (client) properties
    let ua = obj.var_inherit_string("user-agent");
    let props = build_client_proplist(obj, ua.as_deref(), env);

    // Connect to PulseAudio daemon
    mainloop.lock();
    let mut ctx = PaContext::new_with_proplist(ua.as_deref(), props);

    ctx.set_state_callback(Some(Box::new(context_state_cb)));
    ctx.set_event_callback(Some(Box::new(context_event_cb)));

    if backend.connect(&mut ctx, &mainloop).is_err() || context_wait(&ctx, &mainloop).is_err() {
        vlc_pa_error(obj, "PulseAudio server connection failure", &ctx);
        drop(ctx);
        mainloop.unlock();
        mainloop.stop();
        mainloop.free();
        return None;
    }

    obj.msg_dbg(&format!(
        "connected {} to {} as client #{}",
        if ctx.is_local() { "locally" } else { "remotely" },
        ctx.get_server(),
        ctx.get_index()
    ));
    obj.msg_dbg(&format!(
        "using protocol {}, server protocol {}",
        ctx.get_protocol_version(),
        ctx.get_server_protocol_version()
    ));

    mainloop.unlock();
    *mlp = Some(mainloop);
    Some(ctx)
}

/// Initializes the PulseAudio main loop and connects using the current process
/// environment and `UnavailablePaBackend` (`vlc_pa_connect` in `vlcpulse.c`).
pub fn vlc_pa_connect(
    obj: &mut dyn VlcObject,
    mlp: &mut Option<PaThreadedMainloop>,
) -> Option<PaContext> {
    let env = VlcProcessInfo::from_env();
    let backend = UnavailablePaBackend;
    vlc_pa_connect_with(obj, mlp, &env, &backend)
}

/// Closes a connection to PulseAudio (`vlc_pa_disconnect` in `vlcpulse.c`).
pub fn vlc_pa_disconnect(
    _obj: &mut dyn VlcObject,
    mut ctx: PaContext,
    mainloop: PaThreadedMainloop,
) {
    mainloop.lock();
    ctx.disconnect();
    ctx.set_event_callback(None);
    ctx.set_state_callback(None);
    drop(ctx);
    mainloop.unlock();

    mainloop.stop();
    mainloop.free();
}

/// Frees a timer event (`vlc_pa_rttime_free` in `vlcpulse.c`).
///
/// Must be called from the mainloop or with the mainloop lock held.
pub fn vlc_pa_rttime_free(mainloop: &mut PaThreadedMainloop, event: &mut PaTimeEvent) {
    let _ = mainloop.with_api(|api| api.time_free(event));
}

/// Gets latency of a PulseAudio stream (`vlc_pa_get_latency` in `vlcpulse.c`).
///
/// Returns the signed latency in `VlcTick`, or `VLC_TICK_INVALID` on error.
/// Negative values indicate that the playback write index is behind the read index.
pub fn vlc_pa_get_latency(
    obj: &mut dyn VlcObject,
    ctx: &mut PaContext,
    stream: &PaStream,
) -> VlcTick {
    let ss = stream.get_sample_spec();
    let Some(ti) = stream.get_timing_info() else {
        obj.msg_dbg("no timing infos");
        return VLC_TICK_INVALID;
    };

    if ti.write_index_corrupt {
        obj.msg_dbg("write index corrupt");
        return VLC_TICK_INVALID;
    }

    let wt = pa_bytes_to_usec(ti.write_index as u64, ss);
    let Ok(rt) = stream.get_time(ctx) else {
        if ctx.errno() != PaErrorCode::NoData {
            vlc_pa_error(obj, "unknown time", ctx);
        }
        return VLC_TICK_INVALID;
    };

    // Non-overflowing unsigned to signed conversion matching `union { uint64_t u; int64_t s; }`.
    wt.wrapping_sub(rt) as VlcTick
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_populates_proplist_logs_and_disconnects() {
        let mut obj = VlcObjectContext::new();
        obj.set_var("user-agent", "MediaStrike Player");
        obj.set_var("app-id", "org.videolan.VLC");
        obj.set_var("app-version", "4.0.0");
        obj.set_var("app-icon-name", "vlc");

        let env = VlcProcessInfo {
            locale: "en_US.UTF-8".to_owned(),
            pid: 4242,
            user: Some("alice".to_owned()),
            hostname: Some("workstation".to_owned()),
            xdg_session_cookie: Some(
                "0123456789abcdef0123456789abcdef-1700000000.12345".to_owned(),
            ),
        };
        let backend = SimulatedPaBackend {
            outcome: Ok(PaServerConnection {
                is_local: false,
                server: "tcp:audio.lan:4713".to_owned(),
                client_index: 17,
                protocol_version: 35,
                server_protocol_version: 34,
            }),
        };

        let mut mlp = None;
        let mut ctx = vlc_pa_connect_with(&mut obj, &mut mlp, &env, &backend)
            .expect("simulated backend should connect");
        let mainloop = mlp.take().expect("mainloop should be returned");

        assert_eq!(ctx.get_state(), PaContextState::Ready);
        assert_eq!(ctx.name(), Some("MediaStrike Player"));
        assert!(!mainloop.is_locked());
        assert!(mainloop.is_running());

        let props = ctx.proplist();
        assert_eq!(props.gets(PA_PROP_APPLICATION_NAME), Some("MediaStrike Player"));
        assert_eq!(props.gets(PA_PROP_APPLICATION_ID), Some("org.videolan.VLC"));
        assert_eq!(props.gets(PA_PROP_APPLICATION_VERSION), Some("4.0.0"));
        assert_eq!(props.gets(PA_PROP_APPLICATION_ICON_NAME), Some("vlc"));
        assert_eq!(props.gets(PA_PROP_APPLICATION_LANGUAGE), Some("en_US.UTF-8"));
        assert_eq!(props.gets(PA_PROP_APPLICATION_PROCESS_ID), Some("4242"));
        assert_eq!(props.gets(PA_PROP_APPLICATION_PROCESS_USER), Some("alice"));
        assert_eq!(props.gets(PA_PROP_APPLICATION_PROCESS_HOST), Some("workstation"));
        assert_eq!(
            props.gets(PA_PROP_APPLICATION_PROCESS_MACHINE_ID),
            Some("0123456789abcdef0123456789abcdef")
        );
        assert_eq!(
            props.gets(PA_PROP_APPLICATION_PROCESS_SESSION_ID),
            Some("0123456789abcdef0123456789abcdef-1700000000.12345")
        );

        let pl_snapshot = props.clone();
        ctx.emit_event("sink-changed", &pl_snapshot, &mut obj);

        assert!(obj.logs().iter().any(|l| {
            l.level == VlcLogLevel::Debug
                && l.message == "connected remotely to tcp:audio.lan:4713 as client #17"
        }));
        assert!(obj.logs().iter().any(|l| {
            l.level == VlcLogLevel::Debug
                && l.message == "using protocol 35, server protocol 34"
        }));
        assert!(obj.logs().iter().any(|l| {
            l.level == VlcLogLevel::Warn
                && l.message == "unhandled context event \"sink-changed\""
        }));

        vlc_pa_disconnect(&mut obj, ctx, mainloop);
    }

    #[test]
    fn connect_failure_logs_error_and_leaves_mainloop_none() {
        let mut obj = VlcObjectContext::new();
        let env = VlcProcessInfo {
            locale: "C".to_owned(),
            pid: 99,
            user: None,
            hostname: None,
            xdg_session_cookie: None,
        };
        let backend = SimulatedPaBackend {
            outcome: Err(PaErrorCode::ConnectionRefused),
        };

        let mut mlp = None;
        let res = vlc_pa_connect_with(&mut obj, &mut mlp, &env, &backend);
        assert!(res.is_none());
        assert!(mlp.is_none());
        assert!(obj.logs().iter().any(|l| {
            l.level == VlcLogLevel::Err
                && l.message == "PulseAudio server connection failure: Connection refused"
        }));
    }

    #[test]
    fn get_latency_handles_errors_and_signed_wrap() {
        let mut obj = VlcObjectContext::new();
        let mut ctx = PaContext::new_with_proplist(None, PaProplist::new());
        let ss = PaSampleSpec {
            format: PaSampleFormat::S16Le,
            rate: 48_000,
            channels: 2,
        };
        let mut stream = PaStream::new(ss);

        // Missing timing info -> VLC_TICK_INVALID + debug log
        assert_eq!(vlc_pa_get_latency(&mut obj, &mut ctx, &stream), VLC_TICK_INVALID);
        assert_eq!(obj.logs().last().unwrap().message, "no timing infos");

        // Corrupt write index -> VLC_TICK_INVALID + debug log
        stream.set_timing_info(Some(PaTimingInfo {
            write_index: 192_000,
            write_index_corrupt: true,
            ..Default::default()
        }));
        assert_eq!(vlc_pa_get_latency(&mut obj, &mut ctx, &stream), VLC_TICK_INVALID);
        assert_eq!(obj.logs().last().unwrap().message, "write index corrupt");

        // PA_ERR_NODATA -> silent VLC_TICK_INVALID (no error log)
        let log_count_before = obj.logs().len();
        stream.set_timing_info(Some(PaTimingInfo {
            write_index: 192_000, // 48,000 frames @ 48kHz = 1,000,000 us
            write_index_corrupt: false,
            ..Default::default()
        }));
        stream.set_stream_time(Err(PaErrorCode::NoData));
        assert_eq!(vlc_pa_get_latency(&mut obj, &mut ctx, &stream), VLC_TICK_INVALID);
        assert_eq!(obj.logs().len(), log_count_before);

        // Non-NODATA error -> logs "unknown time: ..."
        stream.set_stream_time(Err(PaErrorCode::BadState));
        assert_eq!(vlc_pa_get_latency(&mut obj, &mut ctx, &stream), VLC_TICK_INVALID);
        assert_eq!(obj.logs().last().unwrap().level, VlcLogLevel::Err);
        assert_eq!(obj.logs().last().unwrap().message, "unknown time: Bad state");

        // Positive latency: wt = 1,000,000 us, rt = 750,000 us -> +250,000 us
        stream.set_stream_time(Ok(750_000));
        assert_eq!(vlc_pa_get_latency(&mut obj, &mut ctx, &stream), 250_000);

        // Negative latency (write index behind read index): wt = 1,000,000, rt = 1,200,000 -> -200,000
        stream.set_stream_time(Ok(1_200_000));
        assert_eq!(vlc_pa_get_latency(&mut obj, &mut ctx, &stream), -200_000);
    }

    #[test]
    fn context_state_cb_signals_only_terminal_or_ready_states() {
        let mainloop = PaThreadedMainloop::new();
        mainloop.start().unwrap();
        let ctx = PaContext::new_with_proplist(None, PaProplist::new());
        let mut ctx = ctx;

        ctx.set_state(PaContextState::Connecting, &mainloop);
        context_state_cb(&ctx, &mainloop);
        assert_eq!(mainloop.signal_count(), 0);

        ctx.set_state(PaContextState::Authorizing, &mainloop);
        context_state_cb(&ctx, &mainloop);
        assert_eq!(mainloop.signal_count(), 0);

        ctx.set_state(PaContextState::Ready, &mainloop);
        context_state_cb(&ctx, &mainloop);
        assert_eq!(mainloop.signal_count(), 1);
        assert!(context_wait(&ctx, &mainloop).is_ok());

        ctx.set_state(PaContextState::Terminated, &mainloop);
        context_state_cb(&ctx, &mainloop);
        assert_eq!(mainloop.signal_count(), 2);
        assert!(context_wait(&ctx, &mainloop).is_err());

        mainloop.stop();
        mainloop.free();
    }

    #[test]
    fn bytes_to_usec_and_rttime_free_work_correctly() {
        let spec_f32 = PaSampleSpec {
            format: PaSampleFormat::Float32Le,
            rate: 48_000,
            channels: 2,
        };
        assert_eq!(spec_f32.frame_size(), 8);
        assert!(spec_f32.is_valid());
        // 8 bytes/frame * 48,000 frames = 384,000 bytes => 1 second = 1_000_000 us
        assert_eq!(pa_bytes_to_usec(384_000, &spec_f32), 1_000_000);

        let spec_s24 = PaSampleSpec {
            format: PaSampleFormat::S24Le,
            rate: 44_100,
            channels: 2,
        };
        assert_eq!(spec_s24.frame_size(), 6);
        assert_eq!(pa_bytes_to_usec(6 * 44_100, &spec_s24), 1_000_000);

        let mut mainloop = PaThreadedMainloop::new();
        let mut ev = PaTimeEvent::new(77, 500_000);
        assert!(ev.active);
        vlc_pa_rttime_free(&mut mainloop, &mut ev);
        assert!(!ev.active);
        let freed = mainloop.with_api(|api| api.freed_events().to_vec()).unwrap();
        assert_eq!(freed, vec![77]);
    }
}
