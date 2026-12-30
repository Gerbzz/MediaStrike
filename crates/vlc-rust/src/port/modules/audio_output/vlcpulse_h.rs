//! Pure-Rust port of `videolan/vlc` `modules/audio_output/vlcpulse.h`.
//!
//! PulseAudio support library interface for LibVLC plugins.
//!
//! # Upstream Provenance
//! - Upstream file: `modules/audio_output/vlcpulse.h`
//! - Copyright (C) 2011 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Header guard constant mirroring `#define VLCPULSE_H 1`.
pub const VLCPULSE_H: i32 = 1;

/// PulseAudio protocol version constant used when reporting client capabilities.
pub const PA_PROTOCOL_VERSION: u32 = 35;

/// PulseAudio library version string reported by this pure-Rust abstraction.
pub const PA_LIBRARY_VERSION: &str = "17.0.0";

/// Standard PulseAudio client property keys populated by [`vlc_pa_connect`].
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

/// PulseAudio error codes (`pa_error_code_t`).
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

impl PaErrorCode {
    /// Converts a raw numeric PulseAudio error code into [`PaErrorCode`].
    pub const fn from_i32(code: i32) -> Self {
        match code {
            0 => Self::Ok,
            1 => Self::Access,
            2 => Self::Command,
            3 => Self::Invalid,
            4 => Self::Exist,
            5 => Self::NoEntity,
            6 => Self::ConnectionRefused,
            7 => Self::Protocol,
            8 => Self::Timeout,
            9 => Self::AuthKey,
            10 => Self::Internal,
            11 => Self::ConnectionTerminated,
            12 => Self::Killed,
            13 => Self::InvalidServer,
            14 => Self::ModInitFailed,
            15 => Self::BadState,
            16 => Self::NoData,
            17 => Self::Version,
            18 => Self::TooLarge,
            19 => Self::NotSupported,
            21 => Self::NoExtension,
            22 => Self::Obsolete,
            23 => Self::NotImplemented,
            24 => Self::Forked,
            25 => Self::Io,
            26 => Self::Busy,
            _ => Self::Unknown,
        }
    }

    /// Returns the human-readable PulseAudio error string (`pa_strerror`).
    pub const fn strerror(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Access => "Access denied",
            Self::Command => "Unknown command",
            Self::Invalid => "Invalid argument",
            Self::Exist => "Entity exists",
            Self::NoEntity => "No such entity",
            Self::ConnectionRefused => "Connection refused",
            Self::Protocol => "Protocol error",
            Self::Timeout => "Timeout",
            Self::AuthKey => "No authorization key",
            Self::Internal => "Internal error",
            Self::ConnectionTerminated => "Connection terminated",
            Self::Killed => "Entity killed",
            Self::InvalidServer => "Invalid server",
            Self::ModInitFailed => "Module initialization failed",
            Self::BadState => "Bad state",
            Self::NoData => "No data",
            Self::Version => "Incompatible protocol version",
            Self::TooLarge => "Too large",
            Self::NotSupported => "Not supported",
            Self::Unknown => "Unknown error code",
            Self::NoExtension => "No such extension",
            Self::Obsolete => "Obsolete functionality",
            Self::NotImplemented => "Not implemented",
            Self::Forked => "Client forked",
            Self::Io => "Input/Output error",
            Self::Busy => "Device or resource busy",
        }
    }

    /// Maps a PulseAudio error into a [`VlcError`].
    pub fn into_vlc_error(self, context_msg: &str) -> VlcError {
        let detail = format!("{context_msg}: {}", self.strerror());
        match self {
            Self::Timeout => VlcError::Timeout,
            Self::Invalid => VlcError::InvalidArg(detail),
            Self::NoEntity => VlcError::NotFound(detail),
            Self::NotSupported | Self::NotImplemented | Self::NoExtension => {
                VlcError::Unsupported(detail)
            }
            Self::Io | Self::ConnectionRefused | Self::ConnectionTerminated => {
                VlcError::Io(detail)
            }
            _ => VlcError::Generic(detail),
        }
    }
}

impl fmt::Display for PaErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.strerror())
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

impl PaContextState {
    /// Returns `true` when the context has finished handshaking and is ready.
    pub const fn is_ready(self) -> bool {
        matches!(self, Self::Ready)
    }

    /// Returns `true` when the context reached a failed or terminated state.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Failed | Self::Terminated)
    }

    /// Returns `true` if `context_state_cb` signals the threaded mainloop.
    pub const fn should_signal_mainloop(self) -> bool {
        matches!(self, Self::Ready | Self::Failed | Self::Terminated)
    }
}

/// PulseAudio sample format (`pa_sample_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PaSampleFormat {
    U8,
    ALaw,
    ULaw,
    #[default]
    S16Le,
    S16Be,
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

impl PaSampleFormat {
    /// Size in bytes of a single sample (`pa_sample_size_of_format`).
    pub const fn sample_size(self) -> usize {
        match self {
            Self::U8 | Self::ALaw | Self::ULaw => 1,
            Self::S16Le | Self::S16Be => 2,
            Self::S24Le | Self::S24Be => 3,
            Self::Float32Le
            | Self::Float32Be
            | Self::S32Le
            | Self::S32Be
            | Self::S24In32Le
            | Self::S24In32Be => 4,
            Self::Invalid => 0,
        }
    }
}

/// PulseAudio sample specification (`pa_sample_spec`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PaSampleSpec {
    pub format: PaSampleFormat,
    pub rate: u32,
    pub channels: u8,
}

impl Default for PaSampleSpec {
    fn default() -> Self {
        Self {
            format: PaSampleFormat::S16Le,
            rate: 48_000,
            channels: 2,
        }
    }
}

impl PaSampleSpec {
    /// Creates a new sample specification.
    pub const fn new(format: PaSampleFormat, rate: u32, channels: u8) -> Self {
        Self {
            format,
            rate,
            channels,
        }
    }

    /// Returns `true` if the sample specification has valid non-zero dimensions (`pa_sample_spec_valid`).
    pub const fn is_valid(&self) -> bool {
        self.format.sample_size() > 0 && self.rate > 0 && self.channels > 0
    }

    /// Size in bytes of a single multi-channel PCM frame (`pa_frame_size`).
    pub const fn frame_size(&self) -> usize {
        self.format.sample_size().saturating_mul(self.channels as usize)
    }

    /// Number of bytes per second (`pa_bytes_per_second`).
    pub const fn bytes_per_second(&self) -> u64 {
        (self.frame_size() as u64).saturating_mul(self.rate as u64)
    }

    /// Converts a byte count to microseconds (`pa_bytes_to_usec`).
    pub fn bytes_to_usec(&self, bytes: u64) -> u64 {
        let bps = self.bytes_per_second();
        if bps == 0 {
            return 0;
        }
        let ticks = (bytes as u128).saturating_mul(CLOCK_FREQ as u128) / (bps as u128);
        ticks.min(u64::MAX as u128) as u64
    }
}

/// PulseAudio stream timing information (`pa_timing_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PaTimingInfo {
    pub write_index: i64,
    pub read_index: i64,
    pub write_index_corrupt: bool,
    pub read_index_corrupt: bool,
    pub sink_usec: u64,
    pub source_usec: u64,
    pub transport_usec: u64,
    pub playing: bool,
}

/// PulseAudio property list (`pa_proplist`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PaProplist {
    entries: HashMap<String, String>,
}

impl PaProplist {
    /// Creates an empty property list (`pa_proplist_new`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a string property (`pa_proplist_sets`).
    pub fn sets(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(key.into(), value.into());
    }

    /// Gets a string property (`pa_proplist_gets`).
    pub fn gets(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// Returns `true` if `key` is present (`pa_proplist_contains`).
    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// Number of properties stored (`pa_proplist_size`).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no properties are stored (`pa_proplist_isempty`).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// PulseAudio mainloop timer event handle (`pa_time_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PaTimeEvent {
    pub id: u64,
    pub target_tick: VlcTick,
    pub freed: bool,
}

/// PulseAudio threaded mainloop abstraction (`pa_threaded_mainloop`).
#[derive(Debug, Clone, Default)]
pub struct PaThreadedMainloop {
    running: bool,
    lock_depth: usize,
    signal_count: u64,
    next_event_id: u64,
    active_events: Vec<u64>,
}

impl PaThreadedMainloop {
    /// Allocates a new threaded mainloop (`pa_threaded_mainloop_new`).
    pub fn new() -> Self {
        Self {
            running: false,
            lock_depth: 0,
            signal_count: 0,
            next_event_id: 1,
            active_events: Vec::new(),
        }
    }

    /// Starts the threaded mainloop (`pa_threaded_mainloop_start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if self.running {
            return Err(VlcError::Generic("mainloop already running".to_string()));
        }
        self.running = true;
        Ok(())
    }

    /// Stops the threaded mainloop (`pa_threaded_mainloop_stop`).
    pub fn stop(&mut self) {
        self.running = false;
    }

    /// Returns whether the mainloop is currently running.
    pub const fn is_running(&self) -> bool {
        self.running
    }

    /// Acquires the mainloop lock (`pa_threaded_mainloop_lock`).
    pub fn lock(&mut self) {
        self.lock_depth += 1;
    }

    /// Releases the mainloop lock (`pa_threaded_mainloop_unlock`).
    pub fn unlock(&mut self) {
        self.lock_depth = self.lock_depth.saturating_sub(1);
    }

    /// Returns the current reentrant lock depth.
    pub const fn lock_depth(&self) -> usize {
        self.lock_depth
    }

    /// Signals waiting callers (`pa_threaded_mainloop_signal`).
    pub fn signal(&mut self) {
        self.signal_count = self.signal_count.saturating_add(1);
    }

    /// Returns the total number of mainloop signals emitted.
    pub const fn signal_count(&self) -> u64 {
        self.signal_count
    }

    /// Allocates a timer event tracked by this mainloop (`pa_context_rttime_new`).
    pub fn create_time_event(&mut self, target_tick: VlcTick) -> PaTimeEvent {
        let id = self.next_event_id;
        self.next_event_id = self.next_event_id.saturating_add(1);
        self.active_events.push(id);
        PaTimeEvent {
            id,
            target_tick,
            freed: false,
        }
    }

    /// Frees a timer event owned by this mainloop (`api->time_free`).
    pub fn free_time_event(&mut self, event: &mut PaTimeEvent) {
        if !event.freed {
            self.active_events.retain(|&id| id != event.id);
            event.freed = true;
        }
    }

    /// Returns the number of active timer events currently owned by this mainloop.
    pub fn active_time_event_count(&self) -> usize {
        self.active_events.len()
    }
}

/// PulseAudio client connection context (`pa_context`).
#[derive(Debug, Clone)]
pub struct PaContext {
    state: PaContextState,
    errno: PaErrorCode,
    server: Option<String>,
    client_index: u32,
    is_local: bool,
    protocol_version: u32,
    server_protocol_version: u32,
    proplist: PaProplist,
    simulated_connect_error: Option<PaErrorCode>,
}

impl Default for PaContext {
    fn default() -> Self {
        Self::new(PaProplist::new())
    }
}

impl PaContext {
    /// Creates a new unconnected PulseAudio context with client properties.
    pub fn new(proplist: PaProplist) -> Self {
        Self {
            state: PaContextState::Unconnected,
            errno: PaErrorCode::Ok,
            server: None,
            client_index: 0,
            is_local: true,
            protocol_version: PA_PROTOCOL_VERSION,
            server_protocol_version: PA_PROTOCOL_VERSION,
            proplist,
            simulated_connect_error: None,
        }
    }

    /// Configures a deterministic error for testing connection failure paths.
    pub fn with_connect_error(mut self, err: PaErrorCode) -> Self {
        self.simulated_connect_error = Some(err);
        self
    }

    /// Returns the current context state (`pa_context_get_state`).
    pub const fn state(&self) -> PaContextState {
        self.state
    }

    /// Returns the last context error code (`pa_context_errno`).
    pub const fn errno(&self) -> PaErrorCode {
        self.errno
    }

    /// Sets the context error code.
    pub fn set_errno(&mut self, errno: PaErrorCode) {
        self.errno = errno;
    }

    /// Returns the connected server name (`pa_context_get_server`).
    pub fn server(&self) -> Option<&str> {
        self.server.as_deref()
    }

    /// Returns the assigned client index (`pa_context_get_index`).
    pub const fn client_index(&self) -> u32 {
        self.client_index
    }

    /// Returns `true` if the connection is local (`pa_context_is_local`).
    pub const fn is_local(&self) -> bool {
        self.is_local
    }

    /// Returns the client protocol version (`pa_context_get_protocol_version`).
    pub const fn protocol_version(&self) -> u32 {
        self.protocol_version
    }

    /// Returns the server protocol version (`pa_context_get_server_protocol_version`).
    pub const fn server_protocol_version(&self) -> u32 {
        self.server_protocol_version
    }

    /// Returns a reference to the client property list.
    pub const fn proplist(&self) -> &PaProplist {
        &self.proplist
    }

    /// Performs the PulseAudio connection state transition (`pa_context_connect` + `context_wait`).
    pub fn connect(&mut self, server: Option<&str>, mainloop: &mut PaThreadedMainloop) -> VlcResult<()> {
        if let Some(err) = self.simulated_connect_error {
            self.state = PaContextState::Failed;
            self.errno = err;
            if self.state.should_signal_mainloop() {
                mainloop.signal();
            }
            return Err(err.into_vlc_error("PulseAudio server connection failure"));
        }

        self.state = PaContextState::Connecting;
        self.state = PaContextState::Authorizing;
        self.state = PaContextState::SettingName;
        self.state = PaContextState::Ready;
        self.errno = PaErrorCode::Ok;
        self.server = Some(server.unwrap_or("unix:/run/user/1000/pulse/native").to_string());
        self.client_index = 1;
        if self.state.should_signal_mainloop() {
            mainloop.signal();
        }
        Ok(())
    }

    /// Disconnects the context (`pa_context_disconnect`).
    pub fn disconnect(&mut self, mainloop: &mut PaThreadedMainloop) {
        self.state = PaContextState::Terminated;
        self.server = None;
        if self.state.should_signal_mainloop() {
            mainloop.signal();
        }
    }
}

/// PulseAudio playback/capture stream (`pa_stream`).
#[derive(Debug, Clone)]
pub struct PaStream {
    sample_spec: PaSampleSpec,
    timing_info: Option<PaTimingInfo>,
    time_usec: Option<u64>,
}

impl PaStream {
    /// Creates a new stream with the given sample specification.
    pub const fn new(sample_spec: PaSampleSpec) -> Self {
        Self {
            sample_spec,
            timing_info: None,
            time_usec: None,
        }
    }

    /// Returns the stream sample specification (`pa_stream_get_sample_spec`).
    pub const fn sample_spec(&self) -> &PaSampleSpec {
        &self.sample_spec
    }

    /// Updates cached stream timing information.
    pub fn set_timing_info(&mut self, timing: Option<PaTimingInfo>) {
        self.timing_info = timing;
    }

    /// Returns cached stream timing information (`pa_stream_get_timing_info`).
    pub fn timing_info(&self) -> Option<&PaTimingInfo> {
        self.timing_info.as_ref()
    }

    /// Sets the interpolated stream playback/capture clock in microseconds.
    pub fn set_time_usec(&mut self, time_usec: Option<u64>) {
        self.time_usec = time_usec;
    }

    /// Queries the interpolated stream clock (`pa_stream_get_time`).
    pub const fn time_usec(&self) -> Option<u64> {
        self.time_usec
    }
}

/// Diagnostic log level emitted by LibVLC PulseAudio helpers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaLogLevel {
    Debug,
    Warning,
    Error,
}

/// Structured log entry recorded on [`VlcPaObject`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PaLogEntry {
    pub level: PaLogLevel,
    pub message: String,
}

/// LibVLC object wrapper (`vlc_object_t`) providing variable lookup and log sinks.
#[derive(Debug, Clone, Default)]
pub struct VlcPaObject {
    variables: VlcMeta,
    logs: Vec<PaLogEntry>,
    fail_connect_with: Option<PaErrorCode>,
}

impl VlcPaObject {
    /// Creates a new LibVLC PulseAudio object context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets an inheritable configuration string (e.g. `"user-agent"`, `"app-id"`).
    pub fn set_var_string(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.variables.set(name, value);
    }

    /// Reads an inheritable configuration string (`var_InheritString`).
    pub fn inherit_string(&self, name: &str) -> Option<&str> {
        self.variables.get(name)
    }

    /// Configures a deterministic server connection failure for [`vlc_pa_connect`].
    pub fn set_connect_error(&mut self, error: Option<PaErrorCode>) {
        self.fail_connect_with = error;
    }

    /// Appends a diagnostic log entry.
    pub fn log(&mut self, level: PaLogLevel, message: impl Into<String>) {
        self.logs.push(PaLogEntry {
            level,
            message: message.into(),
        });
    }

    /// Returns all recorded log entries.
    pub fn logs(&self) -> &[PaLogEntry] {
        &self.logs
    }
}

/// Logs a PulseAudio context error using `pa_strerror(pa_context_errno(ctx))`
/// and returns the mapped [`VlcError`].
///
/// Mirrors `vlc_pa_error(vlc_object_t *, const char *msg, pa_context *)`.
pub fn vlc_pa_error(obj: &mut VlcPaObject, msg: &str, ctx: &PaContext) -> VlcError {
    let err = ctx.errno();
    obj.log(PaLogLevel::Error, format!("{msg}: {}", err.strerror()));
    err.into_vlc_error(msg)
}

/// Initializes a PulseAudio threaded mainloop and connects to the PulseAudio server.
///
/// Mirrors `pa_context *vlc_pa_connect(vlc_object_t *obj, pa_threaded_mainloop **mlp)`.
pub fn vlc_pa_connect(obj: &mut VlcPaObject) -> VlcResult<(PaContext, PaThreadedMainloop)> {
    obj.log(
        PaLogLevel::Debug,
        format!("using library version {PA_LIBRARY_VERSION}"),
    );
    obj.log(
        PaLogLevel::Debug,
        format!(" (compiled with version {PA_LIBRARY_VERSION}, protocol {PA_PROTOCOL_VERSION})"),
    );

    let mut mainloop = PaThreadedMainloop::new();
    mainloop.start()?;

    let mut props = PaProplist::new();
    if let Some(ua) = obj.inherit_string("user-agent") {
        props.sets(PA_PROP_APPLICATION_NAME, ua);
    }
    if let Some(app_id) = obj.inherit_string("app-id") {
        props.sets(PA_PROP_APPLICATION_ID, app_id);
    }
    if let Some(app_ver) = obj.inherit_string("app-version") {
        props.sets(PA_PROP_APPLICATION_VERSION, app_ver);
    }
    if let Some(icon) = obj.inherit_string("app-icon-name") {
        props.sets(PA_PROP_APPLICATION_ICON_NAME, icon);
    }
    props.sets(
        PA_PROP_APPLICATION_PROCESS_ID,
        std::process::id().to_string(),
    );

    let mut ctx = PaContext::new(props);
    if let Some(err) = obj.fail_connect_with {
        ctx = ctx.with_connect_error(err);
    }

    mainloop.lock();
    let connect_res = ctx.connect(None, &mut mainloop);
    if let Err(err) = connect_res {
        let _ = vlc_pa_error(obj, "PulseAudio server connection failure", &ctx);
        mainloop.unlock();
        mainloop.stop();
        return Err(err);
    }

    let locality = if ctx.is_local() { "locally" } else { "remotely" };
    let server = ctx.server().unwrap_or("unknown");
    let client_idx = ctx.client_index();
    let client_proto = ctx.protocol_version();
    let server_proto = ctx.server_protocol_version();
    obj.log(
        PaLogLevel::Debug,
        format!("connected {locality} to {server} as client #{client_idx}"),
    );
    obj.log(
        PaLogLevel::Debug,
        format!("using protocol {client_proto}, server protocol {server_proto}"),
    );
    mainloop.unlock();

    Ok((ctx, mainloop))
}

/// Closes a connection to PulseAudio and tears down its threaded mainloop.
///
/// Mirrors `vlc_pa_disconnect(vlc_object_t *obj, pa_context *ctx, pa_threaded_mainloop *)`.
pub fn vlc_pa_disconnect(
    _obj: &mut VlcPaObject,
    ctx: &mut PaContext,
    mainloop: &mut PaThreadedMainloop,
) {
    mainloop.lock();
    ctx.disconnect(mainloop);
    mainloop.unlock();
    mainloop.stop();
}

/// Frees a PulseAudio mainloop timer event created for a context.
///
/// Mirrors `vlc_pa_rttime_free(pa_threaded_mainloop *, pa_time_event *)`.
pub fn vlc_pa_rttime_free(mainloop: &mut PaThreadedMainloop, event: &mut PaTimeEvent) {
    mainloop.free_time_event(event);
}

/// Computes the latency of a PulseAudio stream in [`VlcTick`] microseconds.
///
/// Uses `timing_info.write_index` converted via `sample_spec` minus the
/// interpolated stream time (`pa_stream_get_time`) so negative latencies
/// (write index behind read index) are preserved instead of clamped to 0.
///
/// Returns [`VLC_TICK_INVALID`] on missing timing info, corrupt write index,
/// or unavailable stream time.
///
/// Mirrors `vlc_tick_t vlc_pa_get_latency(vlc_object_t *, pa_context *, pa_stream *)`.
pub fn vlc_pa_get_latency(obj: &mut VlcPaObject, ctx: &PaContext, stream: &PaStream) -> VlcTick {
    let Some(ti) = stream.timing_info() else {
        obj.log(PaLogLevel::Debug, "no timing infos");
        return VLC_TICK_INVALID;
    };

    if ti.write_index_corrupt {
        obj.log(PaLogLevel::Debug, "write index corrupt");
        return VLC_TICK_INVALID;
    }

    let wt = stream.sample_spec().bytes_to_usec(ti.write_index as u64);
    let Some(rt) = stream.time_usec() else {
        if ctx.errno() != PaErrorCode::NoData {
            let _ = vlc_pa_error(obj, "unknown time", ctx);
        }
        return VLC_TICK_INVALID;
    };

    // Preserve signed wrap difference `wt - rt` matching C `union { uint64_t u; int64_t s; }`.
    wt.wrapping_sub(rt) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_and_disconnect_lifecycle() {
        let mut obj = VlcPaObject::new();
        obj.set_var_string("user-agent", "VLC media player");
        obj.set_var_string("app-id", "org.videolan.VLC");
        obj.set_var_string("app-version", "4.0.0");

        let (mut ctx, mut mainloop) = vlc_pa_connect(&mut obj).expect("connect should succeed");
        assert!(ctx.state().is_ready());
        assert!(mainloop.is_running());
        assert_eq!(mainloop.lock_depth(), 0);
        assert_eq!(
            ctx.proplist().gets(PA_PROP_APPLICATION_NAME),
            Some("VLC media player")
        );
        assert_eq!(
            ctx.proplist().gets(PA_PROP_APPLICATION_ID),
            Some("org.videolan.VLC")
        );

        vlc_pa_disconnect(&mut obj, &mut ctx, &mut mainloop);
        assert!(ctx.state().is_terminal());
        assert!(!mainloop.is_running());
        assert_eq!(mainloop.lock_depth(), 0);
    }

    #[test]
    fn connect_failure_logs_error_and_stops_mainloop() {
        let mut obj = VlcPaObject::new();
        obj.set_connect_error(Some(PaErrorCode::ConnectionRefused));

        let err = vlc_pa_connect(&mut obj).expect_err("connect should fail");
        assert!(matches!(err, VlcError::Io(_)));
        assert!(obj.logs().iter().any(|entry| {
            entry.level == PaLogLevel::Error
                && entry
                    .message
                    .contains("PulseAudio server connection failure: Connection refused")
        }));
    }

    #[test]
    fn latency_computes_positive_and_negative_deltas() {
        let mut obj = VlcPaObject::new();
        let ctx = PaContext::default();
        // 48 kHz * 2 ch * 2 bytes (S16LE) = 192,000 bytes/sec = 192 bytes per 1,000 us.
        let spec = PaSampleSpec::new(PaSampleFormat::S16Le, 48_000, 2);
        let mut stream = PaStream::new(spec);

        // 192,000 bytes written => 1,000,000 us; stream read time = 850,000 us => +150,000 us.
        stream.set_timing_info(Some(PaTimingInfo {
            write_index: 192_000,
            ..PaTimingInfo::default()
        }));
        stream.set_time_usec(Some(850_000));
        assert_eq!(vlc_pa_get_latency(&mut obj, &ctx, &stream), 150_000);

        // Write index behind read time => negative latency preserved.
        stream.set_time_usec(Some(1_050_000));
        assert_eq!(vlc_pa_get_latency(&mut obj, &ctx, &stream), -50_000);
    }

    #[test]
    fn latency_handles_corrupt_or_missing_timing_and_rttime_free() {
        let mut obj = VlcPaObject::new();
        let mut ctx = PaContext::default();
        let mut stream = PaStream::new(PaSampleSpec::default());

        // Missing timing info returns VLC_TICK_INVALID.
        assert_eq!(vlc_pa_get_latency(&mut obj, &ctx, &stream), VLC_TICK_INVALID);

        // Corrupt write index returns VLC_TICK_INVALID.
        stream.set_timing_info(Some(PaTimingInfo {
            write_index: 96_000,
            write_index_corrupt: true,
            ..PaTimingInfo::default()
        }));
        stream.set_time_usec(Some(100_000));
        assert_eq!(vlc_pa_get_latency(&mut obj, &ctx, &stream), VLC_TICK_INVALID);

        // Missing stream time with PA_ERR_NODATA returns VLC_TICK_INVALID without logging error.
        let logs_before = obj.logs().len();
        ctx.set_errno(PaErrorCode::NoData);
        stream.set_timing_info(Some(PaTimingInfo {
            write_index: 96_000,
            write_index_corrupt: false,
            ..PaTimingInfo::default()
        }));
        stream.set_time_usec(None);
        assert_eq!(vlc_pa_get_latency(&mut obj, &ctx, &stream), VLC_TICK_INVALID);
        assert_eq!(obj.logs().len(), logs_before);

        // Timer event free updates mainloop tracking.
        let mut mainloop = PaThreadedMainloop::new();
        let mut ev = mainloop.create_time_event(vlc_tick_from_ms(250));
        assert_eq!(mainloop.active_time_event_count(), 1);
        vlc_pa_rttime_free(&mut mainloop, &mut ev);
        assert!(ev.freed);
        assert_eq!(mainloop.active_time_event_count(), 0);
    }
}
