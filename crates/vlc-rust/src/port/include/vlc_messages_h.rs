//! Pure-Rust port of `videolan/vlc` `include/vlc_messages.h`.
//!
//! Provides the core VLC logging types, structured log items (`VlcLog`),
//! object/generic log emitters, prefixed header loggers, and `errno` error
//! string helpers.
//!
//! # Upstream Provenance
//! - Source: `include/vlc_messages.h` from `videolan/vlc`
//! - Copyright (C) 1999, 2000, 2001, 2002 VLC authors and VideoLAN
//! - Authors: Vincent Seguin, Samuel Hocevar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use crate::prelude::{VlcError, VlcResult};

/// Important information (`VLC_MSG_INFO`).
pub const VLC_MSG_INFO: i32 = 0;
/// Error (`VLC_MSG_ERR`).
pub const VLC_MSG_ERR: i32 = 1;
/// Warning (`VLC_MSG_WARN`).
pub const VLC_MSG_WARN: i32 = 2;
/// Debug (`VLC_MSG_DBG`).
pub const VLC_MSG_DBG: i32 = 3;

/// Message types (`enum vlc_log_type`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum VlcLogType {
    /// Important information (`VLC_MSG_INFO`).
    #[default]
    Info = VLC_MSG_INFO,
    /// Error (`VLC_MSG_ERR`).
    Err = VLC_MSG_ERR,
    /// Warning (`VLC_MSG_WARN`).
    Warn = VLC_MSG_WARN,
    /// Debug (`VLC_MSG_DBG`).
    Dbg = VLC_MSG_DBG,
}

impl VlcLogType {
    /// Converts a raw `VLC_MSG_*` integer value into a [`VlcLogType`].
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            VLC_MSG_INFO => Some(Self::Info),
            VLC_MSG_ERR => Some(Self::Err),
            VLC_MSG_WARN => Some(Self::Warn),
            VLC_MSG_DBG => Some(Self::Dbg),
            _ => None,
        }
    }

    /// Returns the raw `VLC_MSG_*` integer value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns a short lowercase label describing the message severity.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Err => "error",
            Self::Warn => "warning",
            Self::Dbg => "debug",
        }
    }
}

impl TryFrom<i32> for VlcLogType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid vlc_log_type value: {value}"))
        })
    }
}

impl fmt::Display for VlcLogType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Log message metadata (`vlc_log_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLog {
    /// Emitter (temporarily) unique object ID or `0` (`i_object_id`).
    pub i_object_id: usize,
    /// Emitter object type name (`psz_object_type`).
    pub psz_object_type: String,
    /// Emitter module name (`psz_module`).
    pub psz_module: String,
    /// Additional header, e.g. used by VLM media or prefixed loggers (`psz_header`).
    pub psz_header: Option<String>,
    /// Source code file name, or `None` (`file`).
    pub file: Option<String>,
    /// Source code file line number, or `-1` (`line`).
    pub line: i32,
    /// Source code calling function name, or `None` (`func`).
    pub func: Option<String>,
    /// Emitter thread ID (`tid`).
    pub tid: u64,
}

impl Default for VlcLog {
    fn default() -> Self {
        Self {
            i_object_id: 0,
            psz_object_type: "generic".to_owned(),
            psz_module: String::new(),
            psz_header: None,
            file: None,
            line: -1,
            func: None,
            tid: current_thread_id_u64(),
        }
    }
}

impl VlcLog {
    /// Constructs a log metadata item for the calling thread.
    pub fn new(
        object_id: usize,
        object_type: impl Into<String>,
        module: impl Into<String>,
        header: Option<String>,
        file: Option<String>,
        line: i32,
        func: Option<String>,
    ) -> Self {
        Self {
            i_object_id: object_id,
            psz_object_type: object_type.into(),
            psz_module: module.into(),
            psz_header: header,
            file,
            line,
            func,
            tid: current_thread_id_u64(),
        }
    }
}

/// Returns a stable `u64` identifier for the current OS thread without `unsafe`.
fn current_thread_id_u64() -> u64 {
    let mut hasher = DefaultHasher::new();
    std::thread::current().id().hash(&mut hasher);
    hasher.finish()
}

/// Minimal object metadata required by [`vlc_object_log`] and `msg_*` helpers.
///
/// Mirrors the logging fields of `vlc_object_t` without coupling to
/// `vlc_objects.h`.
pub struct VlcLogObject<'a> {
    pub object_id: usize,
    pub object_type: &'a str,
    pub header: Option<&'a str>,
    pub logger: Option<&'a VlcLogger>,
}

/// Message logging callback signature (`vlc_log_cb`).
pub type VlcLogCb = Box<dyn Fn(VlcLogType, &VlcLog, fmt::Arguments<'_>) + Send + Sync>;

/// Optional destructor callback signature matching `vlc_logger_operations::destroy`.
pub type VlcLogDestroyCb = Box<dyn FnMut() + Send>;

/// Message log back-end operations (`struct vlc_logger_operations`).
pub trait VlcLoggerOperations: Send + Sync {
    /// Emits a formatted log entry.
    fn log(&self, msg_type: VlcLogType, item: &VlcLog, msg: fmt::Arguments<'_>);

    /// Cleans up back-end state when the logger is destroyed.
    fn destroy(&mut self) {}
}

/// Callback-backed [`VlcLoggerOperations`] adapter matching `struct vlc_logger_operations`.
pub struct VlcCallbackLogger {
    log_cb: VlcLogCb,
    destroy_cb: Mutex<Option<VlcLogDestroyCb>>,
}

impl VlcCallbackLogger {
    /// Creates a callback logger with an optional `destroy` hook.
    pub fn new(log_cb: VlcLogCb, destroy_cb: Option<VlcLogDestroyCb>) -> Self {
        Self {
            log_cb,
            destroy_cb: Mutex::new(destroy_cb),
        }
    }
}

impl VlcLoggerOperations for VlcCallbackLogger {
    fn log(&self, msg_type: VlcLogType, item: &VlcLog, msg: fmt::Arguments<'_>) {
        (self.log_cb)(msg_type, item, msg);
    }

    fn destroy(&mut self) {
        let cb = self
            .destroy_cb
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(mut cb) = cb {
            cb();
        }
    }
}

/// Message log back-end handle (`struct vlc_logger`).
pub struct VlcLogger {
    ops: Option<Box<dyn VlcLoggerOperations>>,
}

impl VlcLogger {
    /// Creates a new [`VlcLogger`] from a [`VlcLoggerOperations`] implementation.
    pub fn new<O: VlcLoggerOperations + 'static>(ops: O) -> Self {
        Self {
            ops: Some(Box::new(ops)),
        }
    }

    /// Creates a [`VlcLogger`] from a closure callback (`vlc_log_cb`).
    pub fn from_callback<F>(cb: F) -> Self
    where
        F: Fn(VlcLogType, &VlcLog, fmt::Arguments<'_>) + Send + Sync + 'static,
    {
        Self::new(VlcCallbackLogger::new(Box::new(cb), None))
    }

    /// Creates a [`VlcLogger`] from log and destroy callbacks.
    pub fn from_callbacks<F, D>(log_cb: F, destroy_cb: D) -> Self
    where
        F: Fn(VlcLogType, &VlcLog, fmt::Arguments<'_>) + Send + Sync + 'static,
        D: FnMut() + Send + 'static,
    {
        Self::new(VlcCallbackLogger::new(
            Box::new(log_cb),
            Some(Box::new(destroy_cb)),
        ))
    }

    /// Forwards a fully populated [`VlcLog`] item and message to the backend.
    pub fn emit(&self, msg_type: VlcLogType, item: &VlcLog, msg: fmt::Arguments<'_>) {
        if let Some(ops) = &self.ops {
            ops.log(msg_type, item, msg);
        }
    }

    /// Emits a log message with `"generic"` object type (`vlc_log_gen`).
    pub fn log_gen(
        &self,
        prio: VlcLogType,
        module: &str,
        file: Option<&str>,
        line: i32,
        func: Option<&str>,
        msg: fmt::Arguments<'_>,
    ) {
        vlc_log(Some(self), prio, "generic", module, file, line, func, msg);
    }

    /// Emits an informational message (`vlc_info`).
    pub fn info(
        &self,
        module: &str,
        file: Option<&str>,
        line: i32,
        func: Option<&str>,
        msg: fmt::Arguments<'_>,
    ) {
        self.log_gen(VlcLogType::Info, module, file, line, func, msg);
    }

    /// Emits an error message (`vlc_error`).
    pub fn error(
        &self,
        module: &str,
        file: Option<&str>,
        line: i32,
        func: Option<&str>,
        msg: fmt::Arguments<'_>,
    ) {
        self.log_gen(VlcLogType::Err, module, file, line, func, msg);
    }

    /// Emits a warning message (`vlc_warning`).
    pub fn warning(
        &self,
        module: &str,
        file: Option<&str>,
        line: i32,
        func: Option<&str>,
        msg: fmt::Arguments<'_>,
    ) {
        self.log_gen(VlcLogType::Warn, module, file, line, func, msg);
    }

    /// Emits a debug message (`vlc_debug`).
    pub fn debug(
        &self,
        module: &str,
        file: Option<&str>,
        line: i32,
        func: Option<&str>,
        msg: fmt::Arguments<'_>,
    ) {
        self.log_gen(VlcLogType::Dbg, module, file, line, func, msg);
    }
}

impl Drop for VlcLogger {
    fn drop(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            ops.destroy();
        }
    }
}

impl fmt::Debug for VlcLogger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLogger")
            .field("active", &self.ops.is_some())
            .finish()
    }
}

struct VlcHeaderLogger {
    parent: Arc<VlcLogger>,
    header: String,
}

impl VlcLoggerOperations for VlcHeaderLogger {
    fn log(&self, msg_type: VlcLogType, item: &VlcLog, msg: fmt::Arguments<'_>) {
        let combined_header = match item.psz_header.as_deref() {
            Some(existing) if !existing.is_empty() => format!("{}: {existing}", self.header),
            _ => self.header.clone(),
        };
        let forwarded = VlcLog {
            i_object_id: item.i_object_id,
            psz_object_type: item.psz_object_type.clone(),
            psz_module: item.psz_module.clone(),
            psz_header: Some(combined_header),
            file: item.file.clone(),
            line: item.line,
            func: item.func.clone(),
            tid: item.tid,
        };
        self.parent.emit(msg_type, &forwarded, msg);
    }
}

/// Creates a prefixed message log (`vlc_LogHeaderCreate`).
///
/// All messages logged to the returned [`VlcLogger`] have `header` attached (or
/// prepended to any existing header) and are forwarded to `parent`. Destroying
/// the returned logger does not destroy `parent`.
pub fn vlc_log_header_create(
    parent: Arc<VlcLogger>,
    header: impl Into<String>,
) -> VlcResult<VlcLogger> {
    let header = header.into();
    if header.contains('\0') {
        return Err(VlcError::InvalidArg(
            "log header must not contain NUL bytes".to_owned(),
        ));
    }
    Ok(VlcLogger::new(VlcHeaderLogger { parent, header }))
}

/// Destroys a message log (`vlc_LogDestroy`).
pub fn vlc_log_destroy(logger: VlcLogger) {
    drop(logger);
}

/// Emits a log message directly to a [`VlcLogger`] (`vlc_Log` / `vlc_vaLog`).
#[allow(clippy::too_many_arguments)]
pub fn vlc_log(
    logger: Option<&VlcLogger>,
    prio: VlcLogType,
    obj_type: &str,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    let Some(logger) = logger else {
        return;
    };
    let item = VlcLog::new(
        0,
        obj_type,
        module,
        None,
        file.map(str::to_owned),
        line,
        func.map(str::to_owned),
    );
    logger.emit(prio, &item, msg);
}

/// Emits a log message from an optional VLC object (`vlc_object_Log` / `vlc_object_vaLog`).
#[allow(clippy::too_many_arguments)]
pub fn vlc_object_log(
    obj: Option<&VlcLogObject<'_>>,
    msg_type: VlcLogType,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    let Some(obj) = obj else {
        return;
    };
    let Some(logger) = obj.logger else {
        return;
    };
    let item = VlcLog::new(
        obj.object_id,
        obj.object_type,
        module,
        obj.header.map(str::to_owned),
        file.map(str::to_owned),
        line,
        func.map(str::to_owned),
    );
    logger.emit(msg_type, &item, msg);
}

/// Generic object log helper (`msg_Generic` / `msg_GenericVa`).
pub fn msg_generic(
    obj: Option<&VlcLogObject<'_>>,
    prio: VlcLogType,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    vlc_object_log(obj, prio, module, file, line, func, msg);
}

/// Informational object log helper (`msg_Info`).
pub fn msg_info(
    obj: Option<&VlcLogObject<'_>>,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    msg_generic(obj, VlcLogType::Info, module, file, line, func, msg);
}

/// Error object log helper (`msg_Err`).
pub fn msg_err(
    obj: Option<&VlcLogObject<'_>>,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    msg_generic(obj, VlcLogType::Err, module, file, line, func, msg);
}

/// Warning object log helper (`msg_Warn`).
pub fn msg_warn(
    obj: Option<&VlcLogObject<'_>>,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    msg_generic(obj, VlcLogType::Warn, module, file, line, func, msg);
}

/// Debug object log helper (`msg_Dbg`).
pub fn msg_dbg(
    obj: Option<&VlcLogObject<'_>>,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    msg_generic(obj, VlcLogType::Dbg, module, file, line, func, msg);
}

/// Generic logger helper (`vlc_log_gen`).
pub fn vlc_log_gen(
    logger: Option<&VlcLogger>,
    prio: VlcLogType,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    vlc_log(logger, prio, "generic", module, file, line, func, msg);
}

/// Informational logger helper (`vlc_info`).
pub fn vlc_info(
    logger: Option<&VlcLogger>,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    vlc_log_gen(logger, VlcLogType::Info, module, file, line, func, msg);
}

/// Error logger helper (`vlc_error`).
pub fn vlc_error(
    logger: Option<&VlcLogger>,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    vlc_log_gen(logger, VlcLogType::Err, module, file, line, func, msg);
}

/// Warning logger helper (`vlc_warning`).
pub fn vlc_warning(
    logger: Option<&VlcLogger>,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    vlc_log_gen(logger, VlcLogType::Warn, module, file, line, func, msg);
}

/// Debug logger helper (`vlc_debug`).
pub fn vlc_debug(
    logger: Option<&VlcLogger>,
    module: &str,
    file: Option<&str>,
    line: i32,
    func: Option<&str>,
    msg: fmt::Arguments<'_>,
) {
    vlc_log_gen(logger, VlcLogType::Dbg, module, file, line, func, msg);
}

/// Returns the English ("C" locale) description for a POSIX `errno` code (`vlc_strerror_c`).
pub const fn vlc_strerror_c(errnum: i32) -> &'static str {
    match errnum {
        0 => "Success",
        1 => "Operation not permitted",
        2 => "No such file or directory",
        3 => "No such process",
        4 => "Interrupted system call",
        5 => "Input/output error",
        6 => "No such device or address",
        7 => "Argument list too long",
        8 => "Exec format error",
        9 => "Bad file descriptor",
        10 => "No child processes",
        11 => "Resource temporarily unavailable",
        12 => "Cannot allocate memory",
        13 => "Permission denied",
        14 => "Bad address",
        16 => "Device or resource busy",
        17 => "File exists",
        18 => "Invalid cross-device link",
        19 => "No such device",
        20 => "Not a directory",
        21 => "Is a directory",
        22 => "Invalid argument",
        23 => "Too many open files in system",
        24 => "Too many open files",
        25 => "Inappropriate ioctl for device",
        27 => "File too large",
        28 => "No space left on device",
        29 => "Illegal seek",
        30 => "Read-only file system",
        31 => "Too many links",
        32 => "Broken pipe",
        33 => "Numerical argument out of domain",
        34 => "Numerical result out of range",
        36 => "File name too long",
        38 => "Function not implemented",
        39 => "Directory not empty",
        40 => "Too many levels of symbolic links",
        104 => "Connection reset by peer",
        110 => "Connection timed out",
        111 => "Connection refused",
        _ => "Unknown error",
    }
}

/// Returns a human-readable description for a POSIX `errno` code (`vlc_strerror`).
pub fn vlc_strerror(errnum: i32) -> String {
    let known = vlc_strerror_c(errnum);
    if known == "Unknown error" && errnum != 0 {
        format!("Unknown error {errnum}")
    } else {
        known.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn log_type_constants_and_conversions() {
        assert_eq!(VLC_MSG_INFO, 0);
        assert_eq!(VLC_MSG_ERR, 1);
        assert_eq!(VLC_MSG_WARN, 2);
        assert_eq!(VLC_MSG_DBG, 3);

        assert_eq!(VlcLogType::from_raw(VLC_MSG_INFO), Some(VlcLogType::Info));
        assert_eq!(VlcLogType::from_raw(VLC_MSG_ERR), Some(VlcLogType::Err));
        assert_eq!(VlcLogType::from_raw(VLC_MSG_WARN), Some(VlcLogType::Warn));
        assert_eq!(VlcLogType::from_raw(VLC_MSG_DBG), Some(VlcLogType::Dbg));
        assert_eq!(VlcLogType::from_raw(99), None);

        assert_eq!(VlcLogType::try_from(2), Ok(VlcLogType::Warn));
        assert!(matches!(VlcLogType::try_from(-1), Err(VlcError::InvalidArg(_))));
        assert_eq!(VlcLogType::Err.to_string(), "error");
    }

    #[test]
    fn object_and_generic_logging_dispatch() {
        let recorded: Arc<Mutex<Vec<(VlcLogType, VlcLog, String)>>> =
            Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&recorded);
        let destroyed = Arc::new(AtomicBool::new(false));
        let destroyed_flag = Arc::clone(&destroyed);

        let logger = VlcLogger::from_callbacks(
            move |ty, item, msg| {
                sink.lock().unwrap().push((ty, item.clone(), msg.to_string()));
            },
            move || {
                destroyed_flag.store(true, Ordering::SeqCst);
            },
        );

        let obj = VlcLogObject {
            object_id: 42,
            object_type: "demux",
            header: Some("stream-0"),
            logger: Some(&logger),
        };

        msg_warn(
            Some(&obj),
            "mp4",
            Some("mp4.c"),
            120,
            Some("Open"),
            format_args!("track {} missing", 3),
        );
        vlc_info(
            Some(&logger),
            "core",
            Some("core.c"),
            10,
            Some("Init"),
            format_args!("ready"),
        );
        // Null object and null logger must safely no-op.
        msg_err(None, "mp4", None, -1, None, format_args!("ignored"));
        vlc_debug(None, "core", None, -1, None, format_args!("ignored"));

        let items = recorded.lock().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].0, VlcLogType::Warn);
        assert_eq!(items[0].1.i_object_id, 42);
        assert_eq!(items[0].1.psz_object_type, "demux");
        assert_eq!(items[0].1.psz_module, "mp4");
        assert_eq!(items[0].1.psz_header.as_deref(), Some("stream-0"));
        assert_eq!(items[0].1.line, 120);
        assert_eq!(items[0].2, "track 3 missing");

        assert_eq!(items[1].0, VlcLogType::Info);
        assert_eq!(items[1].1.i_object_id, 0);
        assert_eq!(items[1].1.psz_object_type, "generic");
        assert_eq!(items[1].2, "ready");
        drop(items);

        assert!(!destroyed.load(Ordering::SeqCst));
        vlc_log_destroy(logger);
        assert!(destroyed.load(Ordering::SeqCst));
    }

    #[test]
    fn header_logger_prefixes_and_preserves_parent() {
        let recorded: Arc<Mutex<Vec<(Option<String>, String)>>> =
            Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&recorded);
        let parent_destroyed = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&parent_destroyed);

        let parent = Arc::new(VlcLogger::from_callbacks(
            move |_ty, item, msg| {
                sink.lock()
                    .unwrap()
                    .push((item.psz_header.clone(), msg.to_string()));
            },
            move || {
                flag.store(true, Ordering::SeqCst);
            },
        ));

        let err = vlc_log_header_create(Arc::clone(&parent), "bad\0header");
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));

        let child = Arc::new(vlc_log_header_create(Arc::clone(&parent), "VLM").unwrap());
        let grandchild = vlc_log_header_create(Arc::clone(&child), "ch1").unwrap();

        child.info("vlm", None, -1, None, format_args!("started"));
        grandchild.error("vlm", None, -1, None, format_args!("stopped"));

        vlc_log_destroy(grandchild);
        drop(child);
        assert!(!parent_destroyed.load(Ordering::SeqCst));

        let entries = recorded.lock().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0], (Some("VLM".to_owned()), "started".to_owned()));
        assert_eq!(
            entries[1],
            (Some("VLM: ch1".to_owned()), "stopped".to_owned())
        );
    }

    #[test]
    fn strerror_maps_known_and_unknown_errno() {
        assert_eq!(vlc_strerror_c(0), "Success");
        assert_eq!(vlc_strerror_c(2), "No such file or directory");
        assert_eq!(vlc_strerror_c(22), "Invalid argument");
        assert_eq!(vlc_strerror_c(9999), "Unknown error");

        assert_eq!(vlc_strerror(13), "Permission denied");
        assert_eq!(vlc_strerror(9999), "Unknown error 9999");
    }

    #[test]
    fn logger_is_send_and_sync_with_non_sync_destroy_cb() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<VlcCallbackLogger>();
        assert_send_sync::<VlcLogger>();

        let (tx, rx) = std::sync::mpsc::channel();
        let logger = VlcLogger::from_callbacks(
            |_ty, _item, _msg| {},
            move || {
                let _ = tx.send(42u32);
            },
        );
        vlc_log_destroy(logger);
        assert_eq!(rx.recv().unwrap(), 42);
    }
}
