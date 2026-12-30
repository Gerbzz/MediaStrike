//! Pure-Rust port of `videolan/vlc` `modules/logger/syslog.c` (POSIX syslog logger plugin).
//!
//! Upstream provenance:
//! - Source: `modules/logger/syslog.c` (~167 LOC)
//! - Copyright (C) 2002-2008 the VideoLAN team
//! - Copyright (C) 2007-2015 Rémi Denis-Courmont
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)

use std::collections::HashMap;
use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Module metadata matching `vlc_module_begin()` in `modules/logger/syslog.c`.
pub const MODULE_SHORTNAME: &str = "syslog";
pub const MODULE_DESCRIPTION: &str = "System logger (syslog)";
pub const MODULE_CAPABILITY: &str = "logger";
pub const MODULE_SCORE: i32 = 20;

/// Default identity (`PACKAGE` in upstream VLC).
pub const DEFAULT_IDENT: &str = "vlc";
/// Fallback message when formatting fails (`default_msg` in upstream `Log()`).
pub const DEFAULT_LOST_MSG: &str = "message lost";

/// Option keys and UI text strings from `modules/logger/syslog.c`.
pub const OPT_SYSLOG: &str = "syslog";
pub const OPT_SYSLOG_DEBUG: &str = "syslog-debug";
pub const OPT_SYSLOG_IDENT: &str = "syslog-ident";
pub const OPT_SYSLOG_FACILITY: &str = "syslog-facility";

pub const SYSLOG_TEXT: &str = "System log (syslog)";
pub const SYSLOG_LONGTEXT: &str = "Emit log messages through the POSIX system log.";
pub const SYSLOG_DEBUG_TEXT: &str = "Debug messages";
pub const SYSLOG_DEBUG_LONGTEXT: &str = "Include debug messages in system log.";
pub const SYSLOG_IDENT_TEXT: &str = "Identity";
pub const SYSLOG_IDENT_LONGTEXT: &str = "Process identity in system log.";
pub const SYSLOG_FACILITY_TEXT: &str = "Facility";
pub const SYSLOG_FACILITY_LONGTEXT: &str = "System logging facility.";

/// Standard `openlog()` option flags used by `Open()`.
pub const LOG_PID: u32 = 0x01;
pub const LOG_NDELAY: u32 = 0x08;

/// VLC log message categories (`enum vlc_log_type` in `vlc_messages.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VlcLogType {
    /// `VLC_MSG_INFO = 0`
    Info = 0,
    /// `VLC_MSG_ERR = 1`
    Err = 1,
    /// `VLC_MSG_WARN = 2`
    Warn = 2,
    /// `VLC_MSG_DBG = 3`
    Dbg = 3,
}

impl VlcLogType {
    /// Converts a raw integer log type (`0..=3`) to `VlcLogType`.
    pub fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            0 => Some(Self::Info),
            1 => Some(Self::Err),
            2 => Some(Self::Warn),
            3 => Some(Self::Dbg),
            _ => None,
        }
    }

    /// Maps this VLC message type to its POSIX syslog priority via [`PRIORITIES`].
    pub const fn to_syslog_priority(self) -> SyslogPriority {
        PRIORITIES[self as usize]
    }
}

/// POSIX syslog priority levels used by `syslog.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum SyslogPriority {
    /// `LOG_ERR` (3)
    Err = 3,
    /// `LOG_WARNING` (4)
    Warning = 4,
    /// `LOG_INFO` (6)
    Info = 6,
    /// `LOG_DEBUG` (7)
    Debug = 7,
}

impl SyslogPriority {
    /// Returns the bitmask bit `LOG_MASK(priority)`.
    pub const fn mask_bit(self) -> u32 {
        log_mask(self as i32)
    }

    /// Returns the standard numeric syslog priority code.
    pub const fn code(self) -> i32 {
        self as i32
    }
}

/// Computes `LOG_MASK(pri)` (`1 << pri`) safely for valid priority values `0..32`.
pub const fn log_mask(priority: i32) -> u32 {
    if priority >= 0 && priority < 32 {
        1u32 << (priority as u32)
    } else {
        0
    }
}

/// Mapping table `priorities[4]` from `modules/logger/syslog.c`.
/// Indexed by `[VLC_MSG_INFO, VLC_MSG_ERR, VLC_MSG_WARN, VLC_MSG_DBG]`.
pub const PRIORITIES: [SyslogPriority; 4] = [
    SyslogPriority::Info,    // [VLC_MSG_INFO] = LOG_INFO
    SyslogPriority::Err,     // [VLC_MSG_ERR]  = LOG_ERR
    SyslogPriority::Warning, // [VLC_MSG_WARN] = LOG_WARNING
    SyslogPriority::Debug,   // [VLC_MSG_DBG]  = LOG_DEBUG
];

/// Supported syslog facilities (`DEFINE_SYSLOG_FACILITY` in `modules/logger/syslog.c`).
/// First in list (`User`) is the default facility used.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SyslogFacility {
    #[default]
    User = 1 << 3, // LOG_USER (8)
    Daemon = 3 << 3,  // LOG_DAEMON (24)
    Local0 = 16 << 3, // LOG_LOCAL0 (128)
    Local1 = 17 << 3, // LOG_LOCAL1 (136)
    Local2 = 18 << 3, // LOG_LOCAL2 (144)
    Local3 = 19 << 3, // LOG_LOCAL3 (152)
    Local4 = 20 << 3, // LOG_LOCAL4 (160)
    Local5 = 21 << 3, // LOG_LOCAL5 (168)
    Local6 = 22 << 3, // LOG_LOCAL6 (176)
    Local7 = 23 << 3, // LOG_LOCAL7 (184)
}

impl SyslogFacility {
    /// Returns the canonical facility name from `fac_names[]`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Daemon => "daemon",
            Self::Local0 => "local0",
            Self::Local1 => "local1",
            Self::Local2 => "local2",
            Self::Local3 => "local3",
            Self::Local4 => "local4",
            Self::Local5 => "local5",
            Self::Local6 => "local6",
            Self::Local7 => "local7",
        }
    }

    /// Returns the numeric POSIX facility ID from `fac_ids[]`.
    pub const fn id(self) -> i32 {
        self as i32
    }

    /// Looks up a facility by exact name (case-sensitive, matching `strcmp` in `syslog.c`).
    pub fn from_name(name: &str) -> Option<Self> {
        FACILITY_TABLE
            .iter()
            .find(|&&(fac_name, _)| fac_name == name)
            .map(|&(_, fac)| fac)
    }
}

/// Ordered facility name table (`fac_names[]`).
pub const FAC_NAMES: [&str; 10] = [
    "user", "daemon", "local0", "local1", "local2", "local3", "local4", "local5", "local6",
    "local7",
];

/// Ordered facility ID table (`fac_ids[]`).
pub const FAC_IDS: [i32; 10] = [
    SyslogFacility::User as i32,
    SyslogFacility::Daemon as i32,
    SyslogFacility::Local0 as i32,
    SyslogFacility::Local1 as i32,
    SyslogFacility::Local2 as i32,
    SyslogFacility::Local3 as i32,
    SyslogFacility::Local4 as i32,
    SyslogFacility::Local5 as i32,
    SyslogFacility::Local6 as i32,
    SyslogFacility::Local7 as i32,
];

/// Paired `(name, SyslogFacility)` table corresponding to `DEFINE_SYSLOG_FACILITY`.
pub const FACILITY_TABLE: [(&str, SyslogFacility); 10] = [
    ("user", SyslogFacility::User),
    ("daemon", SyslogFacility::Daemon),
    ("local0", SyslogFacility::Local0),
    ("local1", SyslogFacility::Local1),
    ("local2", SyslogFacility::Local2),
    ("local3", SyslogFacility::Local3),
    ("local4", SyslogFacility::Local4),
    ("local5", SyslogFacility::Local5),
    ("local6", SyslogFacility::Local6),
    ("local7", SyslogFacility::Local7),
];

/// Log message metadata (`vlc_log_t` in `vlc_messages.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLogMeta {
    pub object_id: usize,
    pub object_type: String,
    pub module: String,
    pub header: Option<String>,
    pub file: Option<String>,
    pub line: i32,
    pub func: Option<String>,
    pub tid: u64,
}

impl VlcLogMeta {
    pub fn new(module: impl Into<String>) -> Self {
        Self {
            module: module.into(),
            line: -1,
            ..Self::default()
        }
    }

    pub fn with_header(mut self, header: impl Into<String>) -> Self {
        self.header = Some(header.into());
        self
    }
}

/// Variable store representing `vlc_object_t` inherited variables (`var_Inherit*`).
#[derive(Debug, Clone, Default)]
pub struct VlcVarStore {
    vars: HashMap<String, VlcValue>,
    warnings: Vec<String>,
}

impl VlcVarStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    pub fn inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    /// Emits a `msg_Warn` equivalent onto the object's diagnostic log.
    pub fn warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

    /// Returns any warnings recorded while inheriting variables (e.g. unknown facility).
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
}

/// Resolves `"syslog-facility"` matching `var_InheritFacility()` in `modules/logger/syslog.c`.
///
/// Falls back to [`SyslogFacility::User`] (`LOG_USER`) if unset or unknown (recording a warning
/// for unknown facility names).
pub fn var_inherit_facility(obj: &mut VlcVarStore, varname: &str) -> SyslogFacility {
    let Some(str_val) = obj.inherit_string(varname) else {
        return SyslogFacility::User;
    };

    if let Some(fac) = SyslogFacility::from_name(&str_val) {
        return fac;
    }

    obj.warn(format!("unknown syslog facility \"{str_val}\""));
    SyslogFacility::User
}

/// Formats a log payload identically to `Log()` in `modules/logger/syslog.c`:
/// - `"[<header>] <module>: <msg>"` when `meta.header` is `Some`
/// - `"<module>: <msg>"` when `meta.header` is `None`
pub fn format_syslog_message(meta: &VlcLogMeta, message: &str) -> String {
    match meta.header.as_deref() {
        Some(header) => format!("[{header}] {}: {message}", meta.module),
        None => format!("{}: {message}", meta.module),
    }
}

/// A single recorded syslog entry emitted via [`SyslogSink::syslog`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SyslogRecord {
    pub ident: String,
    pub facility: SyslogFacility,
    pub priority: SyslogPriority,
    pub line: String,
}

/// Pure-Rust backend abstraction for POSIX `openlog` / `setlogmask` / `syslog` / `closelog`.
pub trait SyslogSink {
    fn openlog(&mut self, ident: &str, option: u32, facility: SyslogFacility);
    fn setlogmask(&mut self, mask: u32) -> u32;
    fn syslog(&mut self, priority: SyslogPriority, formatted: &str);
    fn closelog(&mut self);
}

/// Deterministic in-memory [`SyslogSink`] modeling POSIX syslog state and priority masking.
#[derive(Debug, Clone, Default)]
pub struct MemorySyslogSink {
    pub is_open: bool,
    pub ident: String,
    pub option: u32,
    pub facility: SyslogFacility,
    pub mask: u32,
    pub records: Vec<SyslogRecord>,
}

impl MemorySyslogSink {
    pub fn new() -> Self {
        Self {
            mask: u32::MAX,
            ..Self::default()
        }
    }
}

impl SyslogSink for MemorySyslogSink {
    fn openlog(&mut self, ident: &str, option: u32, facility: SyslogFacility) {
        self.is_open = true;
        self.ident = ident.to_string();
        self.option = option;
        self.facility = facility;
    }

    fn setlogmask(&mut self, mask: u32) -> u32 {
        let prev = self.mask;
        if mask != 0 {
            self.mask = mask;
        }
        prev
    }

    fn syslog(&mut self, priority: SyslogPriority, formatted: &str) {
        if !self.is_open {
            return;
        }
        if (self.mask & priority.mask_bit()) == 0 {
            return;
        }
        self.records.push(SyslogRecord {
            ident: self.ident.clone(),
            facility: self.facility,
            priority,
            line: formatted.to_string(),
        });
    }

    fn closelog(&mut self) {
        self.is_open = false;
    }
}

/// Active VLC syslog logger instance (`Open()` / `Log()` / `Close()`).
#[derive(Debug)]
pub struct SyslogLogger<S: SyslogSink = MemorySyslogSink> {
    ident: String,
    facility: SyslogFacility,
    mask: u32,
    closed: bool,
    sink: S,
}

impl<S: SyslogSink> SyslogLogger<S> {
    /// Opens the syslog logger (`Open()` in `modules/logger/syslog.c`).
    ///
    /// Returns `Ok(None)` when `"syslog"` is `false` or unset (matching `Open()` returning `NULL`).
    pub fn open(obj: &mut VlcVarStore, mut sink: S) -> VlcResult<Option<Self>> {
        if !obj.inherit_bool(OPT_SYSLOG) {
            return Ok(None);
        }

        let ident = obj
            .inherit_string(OPT_SYSLOG_IDENT)
            .unwrap_or_else(|| DEFAULT_IDENT.to_string());

        let facility = var_inherit_facility(obj, OPT_SYSLOG_FACILITY);
        sink.openlog(&ident, LOG_PID | LOG_NDELAY, facility);

        let mut mask = SyslogPriority::Err.mask_bit()
            | SyslogPriority::Warning.mask_bit()
            | SyslogPriority::Info.mask_bit();
        if obj.inherit_bool(OPT_SYSLOG_DEBUG) {
            mask |= SyslogPriority::Debug.mask_bit();
        }
        sink.setlogmask(mask);

        Ok(Some(Self {
            ident,
            facility,
            mask,
            closed: false,
            sink,
        }))
    }

    /// Emits a log entry (`Log()` in `modules/logger/syslog.c`).
    pub fn log(&mut self, msg_type: VlcLogType, meta: &VlcLogMeta, message: &str) {
        if self.closed {
            return;
        }
        let priority = msg_type.to_syslog_priority();
        let line = format_syslog_message(meta, message);
        self.sink.syslog(priority, &line);
    }

    /// Emits a `fmt::Arguments` log entry; falls back to [`DEFAULT_LOST_MSG`] if formatting fails.
    pub fn log_fmt(&mut self, msg_type: VlcLogType, meta: &VlcLogMeta, args: fmt::Arguments<'_>) {
        let mut buf = String::new();
        let msg = if fmt::write(&mut buf, args).is_ok() {
            buf.as_str()
        } else {
            DEFAULT_LOST_MSG
        };
        self.log(msg_type, meta, msg);
    }

    /// Emits a log entry from a fallible string result, substituting [`DEFAULT_LOST_MSG`] on `Err`.
    pub fn log_result(
        &mut self,
        msg_type: VlcLogType,
        meta: &VlcLogMeta,
        message: VlcResult<&str>,
    ) {
        let payload = message.unwrap_or(DEFAULT_LOST_MSG);
        self.log(msg_type, meta, payload);
    }

    /// Closes the syslog session (`Close()` in `modules/logger/syslog.c`).
    pub fn close(&mut self) {
        if !self.closed {
            self.sink.closelog();
            self.closed = true;
        }
    }

    pub fn ident(&self) -> &str {
        &self.ident
    }

    pub fn facility(&self) -> SyslogFacility {
        self.facility
    }

    pub fn mask(&self) -> u32 {
        self.mask
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn sink(&self) -> &S {
        &self.sink
    }

    pub fn sink_mut(&mut self) -> &mut S {
        &mut self.sink
    }
}

impl<S: SyslogSink> Drop for SyslogLogger<S> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_priorities_and_facilities_tables() {
        assert_eq!(PRIORITIES[VlcLogType::Info as usize], SyslogPriority::Info);
        assert_eq!(PRIORITIES[VlcLogType::Err as usize], SyslogPriority::Err);
        assert_eq!(PRIORITIES[VlcLogType::Warn as usize], SyslogPriority::Warning);
        assert_eq!(PRIORITIES[VlcLogType::Dbg as usize], SyslogPriority::Debug);

        assert_eq!(FAC_NAMES.len(), FAC_IDS.len());
        assert_eq!(FAC_NAMES[0], "user");
        assert_eq!(SyslogFacility::from_name("daemon"), Some(SyslogFacility::Daemon));
        assert_eq!(SyslogFacility::from_name("local7"), Some(SyslogFacility::Local7));
        assert_eq!(SyslogFacility::from_name("USER"), None);
    }

    #[test]
    fn test_open_disabled_returns_none() {
        let mut vars = VlcVarStore::new();
        let res = SyslogLogger::open(&mut vars, MemorySyslogSink::new()).unwrap();
        assert!(res.is_none());

        vars.set(OPT_SYSLOG, VlcValue::Bool(false));
        let res2 = SyslogLogger::open(&mut vars, MemorySyslogSink::new()).unwrap();
        assert!(res2.is_none());
    }

    #[test]
    fn test_open_facility_fallback_and_debug_mask() {
        let mut vars = VlcVarStore::new();
        vars.set(OPT_SYSLOG, VlcValue::Bool(true));
        vars.set(OPT_SYSLOG_FACILITY, VlcValue::String("bogus".to_string()));
        vars.set(OPT_SYSLOG_DEBUG, VlcValue::Bool(false));

        let mut logger = SyslogLogger::open(&mut vars, MemorySyslogSink::new())
            .unwrap()
            .expect("logger should open");

        assert_eq!(logger.ident(), DEFAULT_IDENT);
        assert_eq!(logger.facility(), SyslogFacility::User);
        assert_eq!(vars.warnings(), &["unknown syslog facility \"bogus\""]);
        assert_eq!(logger.sink().option, LOG_PID | LOG_NDELAY);

        let meta = VlcLogMeta::new("core");
        logger.log(VlcLogType::Dbg, &meta, "hidden debug");
        logger.log(VlcLogType::Info, &meta, "visible info");
        assert_eq!(logger.sink().records.len(), 1);
        assert_eq!(logger.sink().records[0].line, "core: visible info");
    }

    #[test]
    fn test_log_formatting_with_header_debug_enabled_and_close() {
        let mut vars = VlcVarStore::new();
        vars.set(OPT_SYSLOG, VlcValue::Bool(true));
        vars.set(OPT_SYSLOG_DEBUG, VlcValue::Bool(true));
        vars.set(OPT_SYSLOG_IDENT, VlcValue::String("mediastrike".to_string()));
        vars.set(OPT_SYSLOG_FACILITY, VlcValue::String("local3".to_string()));

        let mut logger = SyslogLogger::open(&mut vars, MemorySyslogSink::new())
            .unwrap()
            .expect("logger should open");

        let meta_hdr = VlcLogMeta::new("demux").with_header("stream0");
        logger.log(VlcLogType::Dbg, &meta_hdr, "packet parsed");
        logger.log_result(VlcLogType::Err, &VlcLogMeta::new("dec"), Err(VlcError::NoMem));

        assert_eq!(logger.sink().records.len(), 2);
        assert_eq!(logger.sink().records[0].ident, "mediastrike");
        assert_eq!(logger.sink().records[0].facility, SyslogFacility::Local3);
        assert_eq!(logger.sink().records[0].priority, SyslogPriority::Debug);
        assert_eq!(logger.sink().records[0].line, "[stream0] demux: packet parsed");
        assert_eq!(logger.sink().records[1].priority, SyslogPriority::Err);
        assert_eq!(logger.sink().records[1].line, "dec: message lost");

        logger.close();
        assert!(logger.is_closed());
        assert!(!logger.sink().is_open);
        logger.log(VlcLogType::Warn, &meta_hdr, "after close");
        assert_eq!(logger.sink().records.len(), 2);
    }
}
