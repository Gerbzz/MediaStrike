//! Pure-Rust port of `videolan/vlc` `lib/log.c` (`libvlc` logging API).
//!
//! Upstream provenance:
//! - Source: `lib/log.c` (VideoLAN / VLC)
//! - Copyright (C) 2005 VLC authors and VideoLAN
//! - Authors: Damien Fouilleul <damienf@videolan.org>
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::fmt;
use std::io::Write;
use std::sync::{Arc, Mutex, RwLock};

use crate::prelude::*;

/// LibVLC debug log level (`LIBVLC_DEBUG`).
pub const LIBVLC_DEBUG: i32 = 0;
/// LibVLC notice/informational log level (`LIBVLC_NOTICE`).
pub const LIBVLC_NOTICE: i32 = 2;
/// LibVLC warning log level (`LIBVLC_WARNING`).
pub const LIBVLC_WARNING: i32 = 3;
/// LibVLC error log level (`LIBVLC_ERROR`).
pub const LIBVLC_ERROR: i32 = 4;

/// Core VLC informational message type (`VLC_MSG_INFO`).
pub const VLC_MSG_INFO: i32 = 0;
/// Core VLC error message type (`VLC_MSG_ERR`).
pub const VLC_MSG_ERR: i32 = 1;
/// Core VLC warning message type (`VLC_MSG_WARN`).
pub const VLC_MSG_WARN: i32 = 2;
/// Core VLC debug message type (`VLC_MSG_DBG`).
pub const VLC_MSG_DBG: i32 = 3;

/// Logging message levels (`enum libvlc_log_level`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum LibvlcLogLevel {
    /// Debug message (`LIBVLC_DEBUG = 0`).
    Debug = LIBVLC_DEBUG,
    /// Important informational message (`LIBVLC_NOTICE = 2`).
    Notice = LIBVLC_NOTICE,
    /// Warning (potential error) message (`LIBVLC_WARNING = 3`).
    Warning = LIBVLC_WARNING,
    /// Error message (`LIBVLC_ERROR = 4`).
    Error = LIBVLC_ERROR,
}

impl From<LibvlcLogLevel> for i32 {
    fn from(level: LibvlcLogLevel) -> Self {
        level as i32
    }
}

impl TryFrom<i32> for LibvlcLogLevel {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, VlcError> {
        match value {
            LIBVLC_DEBUG => Ok(Self::Debug),
            LIBVLC_NOTICE => Ok(Self::Notice),
            LIBVLC_WARNING => Ok(Self::Warning),
            LIBVLC_ERROR => Ok(Self::Error),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown libvlc_log_level: {value}"
            ))),
        }
    }
}

/// Core VLC message types (`enum vlc_log_type`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VlcLogType {
    /// Important information (`VLC_MSG_INFO = 0`).
    Info = VLC_MSG_INFO,
    /// Error (`VLC_MSG_ERR = 1`).
    Err = VLC_MSG_ERR,
    /// Warning (`VLC_MSG_WARN = 2`).
    Warn = VLC_MSG_WARN,
    /// Debug (`VLC_MSG_DBG = 3`).
    Dbg = VLC_MSG_DBG,
}

impl From<VlcLogType> for i32 {
    fn from(msg_type: VlcLogType) -> Self {
        msg_type as i32
    }
}

impl TryFrom<i32> for VlcLogType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            VLC_MSG_INFO => Ok(Self::Info),
            VLC_MSG_ERR => Ok(Self::Err),
            VLC_MSG_WARN => Ok(Self::Warn),
            VLC_MSG_DBG => Ok(Self::Dbg),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_log_type: {value}"
            ))),
        }
    }
}

impl From<VlcLogType> for LibvlcLogLevel {
    fn from(msg_type: VlcLogType) -> Self {
        match msg_type {
            VlcLogType::Info => Self::Notice,
            VlcLogType::Err => Self::Error,
            VlcLogType::Warn => Self::Warning,
            VlcLogType::Dbg => Self::Debug,
        }
    }
}

/// Maps a core `VLC_MSG_*` priority into a `LIBVLC_*` log level,
/// preserving unknown values verbatim just like `libvlc_logf`.
pub const fn vlc_msg_to_libvlc_level(level: i32) -> i32 {
    match level {
        VLC_MSG_INFO => LIBVLC_NOTICE,
        VLC_MSG_ERR => LIBVLC_ERROR,
        VLC_MSG_WARN => LIBVLC_WARNING,
        VLC_MSG_DBG => LIBVLC_DEBUG,
        other => other,
    }
}

/// Log message metadata (`vlc_log_t` / `libvlc_log_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLog {
    /// Emitter (temporarily) unique object ID or `0`.
    pub i_object_id: usize,
    /// Emitter object type name.
    pub psz_object_type: Option<String>,
    /// Emitter module (source code).
    pub psz_module: Option<String>,
    /// Additional header (used by VLM media).
    pub psz_header: Option<String>,
    /// Source code file name or `None`.
    pub file: Option<String>,
    /// Source code file line number or `0` if unknown.
    pub line: u32,
    /// Source code calling function name or `None`.
    pub func: Option<String>,
    /// Emitter thread ID.
    pub tid: u64,
}

/// Public LibVLC alias for `VlcLog` (`typedef struct vlc_log_t libvlc_log_t`).
pub type LibvlcLog = VlcLog;

/// Borrowed debug context extracted from a `LibvlcLog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LibvlcLogContext<'a> {
    pub module: Option<&'a str>,
    pub file: Option<&'a str>,
    pub line: u32,
}

/// Borrowed object metadata extracted from a `LibvlcLog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LibvlcLogObject<'a> {
    pub name: &'a str,
    pub header: Option<&'a str>,
    pub id: usize,
}

impl VlcLog {
    /// Returns the borrowed debug context `(module, file, line)`.
    pub fn context(&self) -> LibvlcLogContext<'_> {
        LibvlcLogContext {
            module: self.psz_module.as_deref(),
            file: self.file.as_deref(),
            line: self.line,
        }
    }

    /// Returns the borrowed object metadata `(name, header, id)`.
    pub fn object(&self) -> LibvlcLogObject<'_> {
        LibvlcLogObject {
            name: self.psz_object_type.as_deref().unwrap_or("generic"),
            header: self.psz_header.as_deref(),
            id: self.i_object_id,
        }
    }
}

/// Gets log message debug infos (`libvlc_log_get_context`).
///
/// Retrieves the emitting module name, source file name, and source line number
/// into any non-`None` output parameter.
pub fn libvlc_log_get_context<'a>(
    ctx: &'a LibvlcLog,
    module: Option<&mut Option<&'a str>>,
    file: Option<&mut Option<&'a str>>,
    line: Option<&mut u32>,
) {
    if let Some(m) = module {
        *m = ctx.psz_module.as_deref();
    }
    if let Some(f) = file {
        *f = ctx.file.as_deref();
    }
    if let Some(l) = line {
        *l = ctx.line;
    }
}

/// Gets log message object info (`libvlc_log_get_object`).
///
/// Retrieves the emitting VLC object type name (defaulting to `"generic"`
/// when unset), optional header, and temporarily-unique object ID.
pub fn libvlc_log_get_object<'a>(
    ctx: &'a LibvlcLog,
    name: Option<&mut &'a str>,
    header: Option<&mut Option<&'a str>>,
    id: Option<&mut usize>,
) {
    if let Some(n) = name {
        *n = ctx.psz_object_type.as_deref().unwrap_or("generic");
    }
    if let Some(h) = header {
        *h = ctx.psz_header.as_deref();
    }
    if let Some(i) = id {
        *i = ctx.i_object_id;
    }
}

/// Callback signature for LibVLC log message handlers (`libvlc_log_cb`).
pub type LibvlcLogCb = Arc<dyn Fn(i32, &LibvlcLog, &str) + Send + Sync>;

/// Installed LibVLC log callback state (`inst->log` in `struct libvlc_instance_t`).
#[derive(Clone, Default)]
pub struct LibvlcLogState {
    pub cb: Option<LibvlcLogCb>,
}

impl fmt::Debug for LibvlcLogState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcLogState")
            .field("has_cb", &self.cb.is_some())
            .finish()
    }
}

/// Logger operations vtable (`struct vlc_logger_operations`).
#[derive(Copy, Clone)]
pub struct VlcLoggerOperations {
    pub log: fn(&LibvlcLogState, i32, &VlcLog, &str),
    pub destroy: Option<fn(&mut LibvlcLogState)>,
}

/// Core dispatcher translating `VLC_MSG_*` to `LIBVLC_*` and invoking `inst->log.cb`
/// (`libvlc_logf` in `lib/log.c`).
pub fn libvlc_logf(state: &LibvlcLogState, level: i32, item: &VlcLog, msg: &str) {
    let mapped_level = vlc_msg_to_libvlc_level(level);
    if let Some(cb) = &state.cb {
        cb(mapped_level, item, msg);
    }
}

/// Static logger operations table registered via `vlc_LogSet` (`libvlc_log_ops`).
pub const LIBVLC_LOG_OPS: VlcLoggerOperations = VlcLoggerOperations {
    log: libvlc_logf,
    destroy: None,
};

struct InstalledLogger {
    ops: VlcLoggerOperations,
    state: LibvlcLogState,
}

impl Drop for InstalledLogger {
    fn drop(&mut self) {
        if let Some(destroy) = self.ops.destroy {
            destroy(&mut self.state);
        }
    }
}

/// Thread-safe core logger slot (`struct vlc_logger` / `libvlc_int_t` logger).
///
/// Uses an `RwLock` so concurrent log emissions take shared read locks while
/// `vlc_log_set` acquires an exclusive write lock, acting as a barrier that
/// waits for all in-flight callbacks to complete before updating or unsetting.
#[derive(Default)]
pub struct VlcLogger {
    inner: RwLock<Option<InstalledLogger>>,
}

impl fmt::Debug for VlcLogger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLogger")
            .field("active", &self.is_active())
            .finish()
    }
}

impl VlcLogger {
    /// Creates an empty logger with no backend registered.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if a logger backend is currently installed.
    pub fn is_active(&self) -> bool {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        guard.is_some()
    }

    /// Emits a log message through the currently installed logger operations.
    pub fn log(&self, level: i32, item: &VlcLog, msg: &str) {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        if let Some(installed) = guard.as_ref() {
            (installed.ops.log)(&installed.state, level, item, msg);
        }
    }

    /// Emits a formatted `fmt::Arguments` log message.
    pub fn log_args(&self, level: i32, item: &VlcLog, args: fmt::Arguments<'_>) {
        let formatted = fmt::format(args);
        self.log(level, item, &formatted);
    }
}

/// Installs or clears the logger backend on `VlcLogger` (`vlc_LogSet`).
pub fn vlc_log_set(logger: &VlcLogger, ops: Option<(VlcLoggerOperations, LibvlcLogState)>) {
    let mut guard = logger.inner.write().unwrap_or_else(|e| e.into_inner());
    *guard = ops.map(|(ops, state)| InstalledLogger { ops, state });
}

/// LibVLC instance state needed for logging (`struct libvlc_instance_t`).
#[derive(Debug, Default)]
pub struct LibvlcInstance {
    pub p_libvlc_int: VlcLogger,
    pub log: LibvlcLogState,
}

impl LibvlcInstance {
    /// Creates a new `LibvlcInstance` with no log callback installed.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Unsets the logging callback (`libvlc_log_unset`).
///
/// Clears the core logger backend and waits for any pending callback
/// invocations to complete before returning.
pub fn libvlc_log_unset(inst: &mut LibvlcInstance) {
    vlc_log_set(&inst.p_libvlc_int, None);
}

/// Sets the logging callback for a LibVLC instance (`libvlc_log_set`).
///
/// First invokes `libvlc_log_unset` as a barrier before modifying the callback,
/// then registers `LIBVLC_LOG_OPS` on `p_libvlc_int`.
pub fn libvlc_log_set(inst: &mut LibvlcInstance, cb: LibvlcLogCb) {
    libvlc_log_unset(inst);
    inst.log.cb = Some(cb.clone());
    vlc_log_set(
        &inst.p_libvlc_int,
        Some((LIBVLC_LOG_OPS, LibvlcLogState { cb: Some(cb) })),
    );
}

/// Sets a logging callback paired with an explicit shared data context,
/// mirroring the C `(cb, void *data)` calling convention.
pub fn libvlc_log_set_with_data<T: Send + Sync + 'static>(
    inst: &mut LibvlcInstance,
    cb: fn(&T, i32, &LibvlcLog, &str),
    data: Arc<T>,
) {
    let wrapped: LibvlcLogCb = Arc::new(move |level, log, msg| {
        cb(&data, level, log, msg);
    });
    libvlc_log_set(inst, wrapped);
}

/// Writes a single log line followed by `'\n'` to a mutex-guarded stream
/// (`libvlc_log_file` in `lib/log.c`, using mutex locking in place of `flockfile`/`funlockfile`).
pub fn libvlc_log_file<W: Write>(
    stream: &Mutex<W>,
    _level: i32,
    _log: &LibvlcLog,
    msg: &str,
) -> VlcResult<()> {
    let mut guard = stream
        .lock()
        .map_err(|_| VlcError::Io("log stream mutex poisoned".to_string()))?;
    guard
        .write_all(msg.as_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))?;
    guard
        .write_all(b"\n")
        .map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(())
}

/// Sets up logging to a writable stream (`libvlc_log_set_file`).
pub fn libvlc_log_set_file<W: Write + Send + 'static>(
    inst: &mut LibvlcInstance,
    stream: Arc<Mutex<W>>,
) {
    let cb: LibvlcLogCb = Arc::new(move |level, log, msg| {
        let _ = libvlc_log_file(&stream, level, log, msg);
    });
    libvlc_log_set(inst, cb);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_get_context_and_object_defaults() {
        let empty = VlcLog::default();
        let mut module = Some("old");
        let mut file = Some("old.c");
        let mut line = 99;
        libvlc_log_get_context(&empty, Some(&mut module), Some(&mut file), Some(&mut line));
        assert_eq!(module, None);
        assert_eq!(file, None);
        assert_eq!(line, 0);

        let mut name = "";
        let mut header = Some("old_hdr");
        let mut id = 42;
        libvlc_log_get_object(&empty, Some(&mut name), Some(&mut header), Some(&mut id));
        assert_eq!(name, "generic");
        assert_eq!(header, None);
        assert_eq!(id, 0);

        let populated = VlcLog {
            i_object_id: 0x1234,
            psz_object_type: Some("decoder".to_string()),
            psz_module: Some("avcodec".to_string()),
            psz_header: Some("vlm-1".to_string()),
            file: Some("video.c".to_string()),
            line: 256,
            func: Some("DecodeVideo".to_string()),
            tid: 7,
        };
        libvlc_log_get_context(&populated, Some(&mut module), Some(&mut file), Some(&mut line));
        assert_eq!(module, Some("avcodec"));
        assert_eq!(file, Some("video.c"));
        assert_eq!(line, 256);

        libvlc_log_get_object(&populated, Some(&mut name), Some(&mut header), Some(&mut id));
        assert_eq!(name, "decoder");
        assert_eq!(header, Some("vlm-1"));
        assert_eq!(id, 0x1234);

        // Passing None for unused outputs must leave them untouched and not panic.
        libvlc_log_get_context(&populated, None, None, None);
        libvlc_log_get_object(&populated, None, None, None);
    }

    #[test]
    fn test_level_mapping_and_enum_conversions() {
        assert_eq!(vlc_msg_to_libvlc_level(VLC_MSG_INFO), LIBVLC_NOTICE);
        assert_eq!(vlc_msg_to_libvlc_level(VLC_MSG_ERR), LIBVLC_ERROR);
        assert_eq!(vlc_msg_to_libvlc_level(VLC_MSG_WARN), LIBVLC_WARNING);
        assert_eq!(vlc_msg_to_libvlc_level(VLC_MSG_DBG), LIBVLC_DEBUG);
        assert_eq!(vlc_msg_to_libvlc_level(99), 99);

        assert_eq!(
            LibvlcLogLevel::from(VlcLogType::Info),
            LibvlcLogLevel::Notice
        );
        assert_eq!(LibvlcLogLevel::from(VlcLogType::Err), LibvlcLogLevel::Error);
        assert_eq!(
            LibvlcLogLevel::from(VlcLogType::Warn),
            LibvlcLogLevel::Warning
        );
        assert_eq!(LibvlcLogLevel::from(VlcLogType::Dbg), LibvlcLogLevel::Debug);

        assert!(LibvlcLogLevel::try_from(1).is_err());
        assert!(VlcLogType::try_from(4).is_err());
    }

    #[test]
    fn test_log_set_dispatch_and_unset() {
        let mut inst = LibvlcInstance::new();
        assert!(!inst.p_libvlc_int.is_active());

        let captured = Arc::new(Mutex::new(Vec::<(i32, String, String)>::new()));
        let captured_clone = Arc::clone(&captured);

        libvlc_log_set(
            &mut inst,
            Arc::new(move |level, log, msg| {
                let mut out = captured_clone.lock().unwrap();
                out.push((
                    level,
                    log.object().name.to_string(),
                    msg.to_string(),
                ));
            }),
        );
        assert!(inst.p_libvlc_int.is_active());

        let meta = VlcLog {
            psz_object_type: Some("input".to_string()),
            ..VlcLog::default()
        };
        inst.p_libvlc_int.log(VLC_MSG_WARN, &meta, "buffering slow");
        inst.p_libvlc_int
            .log_args(VLC_MSG_ERR, &VlcLog::default(), format_args!("code {}", 5));

        libvlc_log_unset(&mut inst);
        assert!(!inst.p_libvlc_int.is_active());
        inst.p_libvlc_int.log(VLC_MSG_INFO, &meta, "ignored");

        let rows = captured.lock().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            (
                LIBVLC_WARNING,
                "input".to_string(),
                "buffering slow".to_string()
            )
        );
        assert_eq!(
            rows[1],
            (
                LIBVLC_ERROR,
                "generic".to_string(),
                "code 5".to_string()
            )
        );
    }

    #[test]
    fn test_log_set_with_data_and_file() {
        fn record_msg(sink: &Mutex<Vec<i32>>, level: i32, _log: &LibvlcLog, _msg: &str) {
            sink.lock().unwrap().push(level);
        }

        let mut inst = LibvlcInstance::new();
        let levels = Arc::new(Mutex::new(Vec::new()));
        libvlc_log_set_with_data(&mut inst, record_msg, Arc::clone(&levels));
        inst.p_libvlc_int.log(VLC_MSG_DBG, &VlcLog::default(), "dbg");
        assert_eq!(*levels.lock().unwrap(), vec![LIBVLC_DEBUG]);

        // Switching to file logger replaces the previous callback cleanly.
        let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
        libvlc_log_set_file(&mut inst, Arc::clone(&buf));
        inst.p_libvlc_int
            .log(VLC_MSG_INFO, &VlcLog::default(), "first line");
        inst.p_libvlc_int
            .log(VLC_MSG_ERR, &VlcLog::default(), "second line");
        libvlc_log_unset(&mut inst);
        inst.p_libvlc_int
            .log(VLC_MSG_INFO, &VlcLog::default(), "after unset");

        assert_eq!(*levels.lock().unwrap(), vec![LIBVLC_DEBUG]);
        let output = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
        assert_eq!(output, "first line\nsecond line\n");
    }
}
