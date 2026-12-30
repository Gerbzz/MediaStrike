//! Pure-Rust port of `videolan/vlc` `modules/logger/journal.c` (SystemD journal logger plugin).
//!
//! Upstream provenance:
//! - File: `modules/logger/journal.c`
//! - Copyright © 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! This module preserves the message priority mapping, structured field emission
//! (`MESSAGE`, `PRIORITY`, `CODE_FILE`, `CODE_LINE`, `CODE_FUNC`, `VLC_TID`,
//! `VLC_OBJECT_ID`, `VLC_OBJECT_TYPE`, `VLC_MODULE`, `VLC_HEADER`), fallback to
//! `"message lost"` on formatting failure, and the `"syslog"` boolean guard in
//! `Open()` using 100% safe pure Rust.

use std::fmt;

use crate::prelude::*;

/// POSIX `<syslog.h>` priority level: error conditions.
pub const LOG_ERR: i32 = 3;
/// POSIX `<syslog.h>` priority level: warning conditions.
pub const LOG_WARNING: i32 = 4;
/// POSIX `<syslog.h>` priority level: informational.
pub const LOG_INFO: i32 = 6;
/// POSIX `<syslog.h>` priority level: debug-level messages.
pub const LOG_DEBUG: i32 = 7;

/// Fallback message emitted when formatting fails (`vasprintf` returns `-1` in C).
pub const DEFAULT_MSG: &str = "message lost";

/// Mapping from `enum vlc_log_type` (`0..=3`) to `<syslog.h>` priority values.
///
/// Matches upstream `static const int priorities[4]`:
/// - `[VLC_MSG_INFO (0)] = LOG_INFO`
/// - `[VLC_MSG_ERR  (1)] = LOG_ERR`
/// - `[VLC_MSG_WARN (2)] = LOG_WARNING`
/// - `[VLC_MSG_DBG  (3)] = LOG_DEBUG`
pub const PRIORITIES: [i32; 4] = [LOG_INFO, LOG_ERR, LOG_WARNING, LOG_DEBUG];

/// Upstream `vlc_module_begin()` metadata for the journal logger plugin.
pub const MODULE_SHORTNAME: &str = "Journal";
pub const MODULE_DESCRIPTION: &str = "SystemD journal logger";
pub const MODULE_CAPABILITY: &str = "logger";
pub const MODULE_SCORE: i32 = 30;
pub const MODULE_SHORTCUT: &str = "journal";
pub const CONFIG_KEY_SYSLOG: &str = "syslog";

/// VLC message severity (`enum vlc_log_type` from `include/vlc_messages.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum VlcLogType {
    /// Important information (`VLC_MSG_INFO = 0`).
    Info = 0,
    /// Error (`VLC_MSG_ERR = 1`).
    Err = 1,
    /// Warning (`VLC_MSG_WARN = 2`).
    Warn = 2,
    /// Debug (`VLC_MSG_DBG = 3`).
    Dbg = 3,
}

impl VlcLogType {
    /// Converts a raw integer `VLC_MSG_*` value into `VlcLogType`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Info),
            1 => Some(Self::Err),
            2 => Some(Self::Warn),
            3 => Some(Self::Dbg),
            _ => None,
        }
    }

    /// Returns the `<syslog.h>` priority corresponding to this message type.
    pub const fn syslog_priority(self) -> i32 {
        PRIORITIES[self as usize]
    }
}

/// Log message metadata (`vlc_log_t` from `include/vlc_messages.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLogMeta {
    /// Emitter (temporarily) unique object ID or `0` (`uintptr_t i_object_id`).
    pub i_object_id: usize,
    /// Emitter object type name (`psz_object_type`).
    pub psz_object_type: String,
    /// Emitter module name (`psz_module`).
    pub psz_module: String,
    /// Additional header used by VLM media (`psz_header`, nullable in C).
    pub psz_header: Option<String>,
    /// Source code file name (`file`, nullable in C).
    pub file: Option<String>,
    /// Source code line number (`line`, formatted with `%u` in `journal.c`).
    pub line: u32,
    /// Calling function name (`func`, nullable in C).
    pub func: Option<String>,
    /// Emitter thread ID (`unsigned long tid`).
    pub tid: u64,
}

/// Structured key/value fields emitted to the SystemD journal (`sd_journal_send`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct JournalRecord {
    pub message: String,
    pub priority: i32,
    pub code_file: String,
    pub code_line: u32,
    pub code_func: String,
    pub vlc_tid: u64,
    pub vlc_object_id: usize,
    pub vlc_object_type: String,
    pub vlc_module: String,
    pub vlc_header: String,
}

impl JournalRecord {
    /// Builds a [`JournalRecord`] from message type, metadata, and formatted text.
    ///
    /// If `message` is `None`, substitutes [`DEFAULT_MSG`] (`"message lost"`),
    /// matching `vasprintf(&msg, format, ap) == -1` in `journal.c`.
    pub fn from_log(msg_type: VlcLogType, meta: &VlcLogMeta, message: Option<&str>) -> Self {
        Self {
            message: message.unwrap_or(DEFAULT_MSG).to_string(),
            priority: msg_type.syslog_priority(),
            code_file: meta.file.as_deref().unwrap_or("").to_string(),
            code_line: meta.line,
            code_func: meta.func.as_deref().unwrap_or("").to_string(),
            vlc_tid: meta.tid,
            vlc_object_id: meta.i_object_id,
            vlc_object_type: meta.psz_object_type.clone(),
            vlc_module: meta.psz_module.clone(),
            vlc_header: meta.psz_header.as_deref().unwrap_or("").to_string(),
        }
    }

    /// Formats all 10 `KEY=VALUE` entries in the exact order sent to `sd_journal_send`.
    pub fn to_key_value_pairs(&self) -> Vec<(String, String)> {
        vec![
            ("MESSAGE".to_string(), self.message.clone()),
            ("PRIORITY".to_string(), self.priority.to_string()),
            ("CODE_FILE".to_string(), self.code_file.clone()),
            ("CODE_LINE".to_string(), self.code_line.to_string()),
            ("CODE_FUNC".to_string(), self.code_func.clone()),
            ("VLC_TID".to_string(), self.vlc_tid.to_string()),
            (
                "VLC_OBJECT_ID".to_string(),
                format!("{:x}", self.vlc_object_id),
            ),
            ("VLC_OBJECT_TYPE".to_string(), self.vlc_object_type.clone()),
            ("VLC_MODULE".to_string(), self.vlc_module.clone()),
            ("VLC_HEADER".to_string(), self.vlc_header.clone()),
        ]
    }

    /// Encodes the record in the SystemD journal native wire format.
    ///
    /// Single-line values use `KEY=VALUE\n`; values containing `\n` use the
    /// length-prefixed binary framing `KEY\n<u64_le_len><bytes>\n`.
    pub fn encode_native_datagram(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (key, value) in self.to_key_value_pairs() {
            out.extend_from_slice(key.as_bytes());
            if value.contains('\n') {
                out.push(b'\n');
                out.extend_from_slice(&(value.len() as u64).to_le_bytes());
                out.extend_from_slice(value.as_bytes());
                out.push(b'\n');
            } else {
                out.push(b'=');
                out.extend_from_slice(value.as_bytes());
                out.push(b'\n');
            }
        }
        out
    }
}

/// Sink abstraction replacing C `sd_journal_send(...)`.
pub trait JournalSink {
    /// Delivers a structured journal record to the underlying destination.
    fn send(&mut self, record: &JournalRecord) -> VlcResult<()>;
}

/// In-memory [`JournalSink`] for pure-Rust testing and log capture.
#[derive(Debug, Default, Clone)]
pub struct MemoryJournalSink {
    records: Vec<JournalRecord>,
}

impl MemoryJournalSink {
    /// Creates an empty in-memory journal sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all captured journal records in emission order.
    pub fn records(&self) -> &[JournalRecord] {
        &self.records
    }
}

impl JournalSink for MemoryJournalSink {
    fn send(&mut self, record: &JournalRecord) -> VlcResult<()> {
        self.records.push(record.clone());
        Ok(())
    }
}

/// Operations trait mirroring `struct vlc_logger_operations`.
pub trait VlcLoggerOperations {
    /// Emits a structured log message (`ops.log`).
    fn log(
        &mut self,
        msg_type: VlcLogType,
        meta: &VlcLogMeta,
        message: Option<&str>,
    ) -> VlcResult<()>;
}

/// Pure-Rust SystemD journal logger instance returned by [`JournalLogger::open`] / [`JournalLogger::open_from_var`].
#[derive(Debug)]
pub struct JournalLogger<S: JournalSink> {
    sink: S,
}

impl<S: JournalSink> JournalLogger<S> {
    /// Opens the journal logger when `"syslog"` is enabled, matching `Open()` in `journal.c`.
    ///
    /// Returns `None` if `syslog_enabled` is `false`.
    pub fn open(syslog_enabled: bool, sink: S) -> Option<Self> {
        if !syslog_enabled {
            return None;
        }
        Some(Self { sink })
    }

    /// Opens the journal logger from a dynamic `VlcValue` for `"syslog"`.
    ///
    /// Mirrors `var_InheritBool(obj, "syslog")`: accepts `VlcValue::Bool` and
    /// non-zero `VlcValue::Int`; returns `Err(VlcError::BadVar)` for incompatible
    /// variable variants.
    pub fn open_from_var(syslog_var: Option<&VlcValue>, sink: S) -> VlcResult<Option<Self>> {
        let enabled = match syslog_var {
            None => false,
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            Some(_) => return Err(VlcError::BadVar),
        };
        Ok(Self::open(enabled, sink))
    }

    /// Formats `fmt::Arguments` and emits the log entry, falling back to
    /// [`DEFAULT_MSG`] if formatting fails.
    pub fn log_args(
        &mut self,
        msg_type: VlcLogType,
        meta: &VlcLogMeta,
        args: fmt::Arguments<'_>,
    ) -> VlcResult<()> {
        let mut buf = String::new();
        let formatted = if fmt::write(&mut buf, args).is_ok() {
            Some(buf.as_str())
        } else {
            None
        };
        self.log(msg_type, meta, formatted)
    }

    /// Returns a shared reference to the underlying [`JournalSink`].
    pub fn sink(&self) -> &S {
        &self.sink
    }

    /// Consumes the logger and returns the underlying [`JournalSink`].
    pub fn into_sink(self) -> S {
        self.sink
    }
}

impl<S: JournalSink> VlcLoggerOperations for JournalLogger<S> {
    fn log(
        &mut self,
        msg_type: VlcLogType,
        meta: &VlcLogMeta,
        message: Option<&str>,
    ) -> VlcResult<()> {
        let record = JournalRecord::from_log(msg_type, meta, message);
        self.sink.send(&record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_mapping_matches_upstream() {
        assert_eq!(VlcLogType::Info.syslog_priority(), LOG_INFO);
        assert_eq!(VlcLogType::Err.syslog_priority(), LOG_ERR);
        assert_eq!(VlcLogType::Warn.syslog_priority(), LOG_WARNING);
        assert_eq!(VlcLogType::Dbg.syslog_priority(), LOG_DEBUG);
        assert_eq!(PRIORITIES, [6, 3, 4, 7]);
        assert_eq!(VlcLogType::from_raw(0), Some(VlcLogType::Info));
        assert_eq!(VlcLogType::from_raw(4), None);
    }

    #[test]
    fn open_respects_syslog_flag_and_var() {
        assert!(JournalLogger::open(false, MemoryJournalSink::new()).is_none());
        assert!(JournalLogger::open(true, MemoryJournalSink::new()).is_some());

        let none_res =
            JournalLogger::open_from_var(None, MemoryJournalSink::new()).unwrap();
        assert!(none_res.is_none());

        let true_res = JournalLogger::open_from_var(
            Some(&VlcValue::Bool(true)),
            MemoryJournalSink::new(),
        )
        .unwrap();
        assert!(true_res.is_some());

        let bad_res = JournalLogger::open_from_var(
            Some(&VlcValue::String("yes".to_string())),
            MemoryJournalSink::new(),
        );
        assert_eq!(bad_res.unwrap_err(), VlcError::BadVar);
    }

    #[test]
    fn log_formats_all_fields_and_null_fallbacks() {
        let mut logger = JournalLogger::open(true, MemoryJournalSink::new()).unwrap();
        let meta = VlcLogMeta {
            i_object_id: 0x2a,
            psz_object_type: "input".to_string(),
            psz_module: "demux".to_string(),
            psz_header: None,
            file: None,
            line: 142,
            func: Some("Open".to_string()),
            tid: 99,
        };

        logger
            .log_args(VlcLogType::Warn, &meta, format_args!("stream {}", 7))
            .unwrap();

        let rec = &logger.sink().records()[0];
        let pairs = rec.to_key_value_pairs();
        assert_eq!(
            pairs,
            vec![
                ("MESSAGE".to_string(), "stream 7".to_string()),
                ("PRIORITY".to_string(), LOG_WARNING.to_string()),
                ("CODE_FILE".to_string(), "".to_string()),
                ("CODE_LINE".to_string(), "142".to_string()),
                ("CODE_FUNC".to_string(), "Open".to_string()),
                ("VLC_TID".to_string(), "99".to_string()),
                ("VLC_OBJECT_ID".to_string(), "2a".to_string()),
                ("VLC_OBJECT_TYPE".to_string(), "input".to_string()),
                ("VLC_MODULE".to_string(), "demux".to_string()),
                ("VLC_HEADER".to_string(), "".to_string()),
            ]
        );
    }

    #[test]
    fn log_uses_default_msg_when_message_is_none_and_encodes_multiline() {
        let mut logger = JournalLogger::open(true, MemoryJournalSink::new()).unwrap();
        let meta = VlcLogMeta {
            i_object_id: 1,
            psz_object_type: "libvlc".to_string(),
            psz_module: "journal".to_string(),
            psz_header: Some("hdr".to_string()),
            file: Some("journal.c".to_string()),
            line: 46,
            func: Some("Log".to_string()),
            tid: 1,
        };

        logger.log(VlcLogType::Err, &meta, None).unwrap();
        assert_eq!(logger.sink().records()[0].message, DEFAULT_MSG);

        let multiline = JournalRecord::from_log(VlcLogType::Info, &meta, Some("a\nb"));
        let wire = multiline.encode_native_datagram();
        assert!(wire.starts_with(b"MESSAGE\n\x03\x00\x00\x00\x00\x00\x00\x00a\nb\n"));
    }
}
