//! Pure-Rust port of `videolan/vlc` `modules/logger/android.c` (Android logger using logcat).
//!
//! Upstream provenance:
//! - Source: `modules/logger/android.c` (~92 LOC)
//! - Copyright © 2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module preserves the verbosity threshold logic, log-type-to-Android-priority
//! mapping, pointer-width hex prefix formatting, and module metadata from upstream
//! `android.c` in 100% safe pure Rust.

use std::fmt;
use std::mem::size_of;

use crate::prelude::*;

/// Short name registered by `vlc_module_begin()` (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Android log";
/// Description registered by `vlc_module_begin()` (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Android log using logcat";
/// Capability registered by `set_capability("logger", 30)`.
pub const MODULE_CAPABILITY: &str = "logger";
/// Capability priority score registered by `set_capability("logger", 30)`.
pub const MODULE_SCORE: i32 = 30;
/// Android logcat tag passed to `__android_log_vprint`.
pub const ANDROID_LOG_TAG: &str = "VLC";

/// Number of hex digits for a pointer (`2 * sizeof(uintptr_t)`).
pub const PTR_WIDTH: usize = 2 * size_of::<usize>();

/// VLC log message types (`enum vlc_log_type` in `include/vlc_messages.h`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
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
    /// Converts a raw C `enum vlc_log_type` integer into `VlcLogType`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Info),
            1 => Some(Self::Err),
            2 => Some(Self::Warn),
            3 => Some(Self::Dbg),
            _ => None,
        }
    }

    /// Returns the underlying integer value matching C `enum vlc_log_type`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Android NDK `android_LogPriority` values (`<android/log.h>`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum AndroidLogPriority {
    Unknown = 0,
    Default = 1,
    Verbose = 2,
    Debug = 3,
    Info = 4,
    Warn = 5,
    Error = 6,
    Fatal = 7,
    Silent = 8,
}

impl AndroidLogPriority {
    /// Maps a typed `VlcLogType` to its corresponding Android logcat priority.
    pub const fn from_vlc_msg_type(msg_type: VlcLogType) -> Self {
        match msg_type {
            VlcLogType::Info => Self::Info,
            VlcLogType::Err => Self::Error,
            VlcLogType::Warn => Self::Warn,
            VlcLogType::Dbg => Self::Debug,
        }
    }

    /// Maps a raw C `int type` to `AndroidLogPriority`, matching the `switch (type)`
    /// in `AndroidPrintMsg` (unknown values fall back to `ANDROID_LOG_DEBUG`).
    pub const fn from_raw_type(raw_type: i32) -> Self {
        match VlcLogType::from_raw(raw_type) {
            Some(t) => Self::from_vlc_msg_type(t),
            None => Self::Debug,
        }
    }
}

/// Metadata attached to a VLC log event (`vlc_log_t` in `include/vlc_messages.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLogItem {
    /// Emitter unique object ID (`i_object_id`), or `0` if none.
    pub object_id: usize,
    /// Emitter object type name (`psz_object_type`).
    pub object_type: String,
    /// Emitter module name (`psz_module`).
    pub module: String,
    /// Optional VLM media header (`psz_header`).
    pub header: Option<String>,
    /// Source file name (`file`).
    pub file: Option<String>,
    /// Source line number (`line`).
    pub line: i32,
    /// Calling function name (`func`).
    pub func: Option<String>,
    /// Emitter thread ID (`tid`).
    pub tid: u64,
}

impl VlcLogItem {
    /// Constructs a `VlcLogItem` with the core fields used by the Android logger.
    pub fn new(
        object_id: usize,
        tid: u64,
        module: impl Into<String>,
        object_type: impl Into<String>,
    ) -> Self {
        Self {
            object_id,
            object_type: object_type.into(),
            module: module.into(),
            header: None,
            file: None,
            line: -1,
            func: None,
            tid,
        }
    }
}

/// Output sink abstraction replacing Android NDK `__android_log_vprint`.
pub trait AndroidLogSink {
    /// Emits a formatted log line to Android logcat (or a test/host sink).
    fn vprint(&mut self, priority: AndroidLogPriority, tag: &str, message: &str);
}

/// Recorded log entry captured by [`BufferedLogSink`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidLogEntry {
    pub priority: AndroidLogPriority,
    pub tag: String,
    pub message: String,
}

/// In-memory [`AndroidLogSink`] that records emitted entries in order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BufferedLogSink {
    pub entries: Vec<AndroidLogEntry>,
}

impl BufferedLogSink {
    /// Creates an empty buffered sink.
    pub fn new() -> Self {
        Self::default()
    }
}

impl AndroidLogSink for BufferedLogSink {
    fn vprint(&mut self, priority: AndroidLogPriority, tag: &str, message: &str) {
        self.entries.push(AndroidLogEntry {
            priority,
            tag: tag.to_owned(),
            message: message.to_owned(),
        });
    }
}

/// Android logcat logger instance holding the effective verbosity threshold.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AndroidLogger {
    verbose: i32,
}

impl AndroidLogger {
    /// Opens the Android logger from a `"verbose"` integer setting (`Open` in `android.c`).
    ///
    /// Returns `None` when `verbosity < 0`, matching `if (verbosity < 0) return NULL;`.
    /// Otherwise stores `verbosity.saturating_add(VLC_MSG_ERR)`.
    pub const fn open(verbosity: i32) -> Option<Self> {
        if verbosity < 0 {
            return None;
        }
        Some(Self {
            verbose: verbosity.saturating_add(VlcLogType::Err.as_i32()),
        })
    }

    /// Opens the Android logger from a [`VlcValue`] inherited from the `"verbose"` variable.
    ///
    /// Defaults to `0` when absent, returning `Err(VlcError::BadVar)` if present with a
    /// non-integer variant.
    pub fn open_from_var(verbose_var: Option<&VlcValue>) -> VlcResult<Option<Self>> {
        let verbosity = match verbose_var {
            None => 0,
            Some(VlcValue::Int(v)) => i32::try_from(*v).unwrap_or_else(|_| {
                if *v < 0 { i32::MIN } else { i32::MAX }
            }),
            Some(_) => return Err(VlcError::BadVar),
        };
        Ok(Self::open(verbosity))
    }

    /// Returns the effective threshold (`verbosity + VLC_MSG_ERR`) compared against `type`.
    pub const fn effective_verbose(self) -> i32 {
        self.verbose
    }

    /// Formats a log message identically to `asprintf` in `AndroidPrintMsg`:
    /// `"[%0*"PRIxPTR"/%lx] %s %s: %s"`.
    pub fn format_message(item: &VlcLogItem, message: &str) -> String {
        format!(
            "[{:0width$x}/{:x}] {} {}: {}",
            item.object_id,
            item.tid,
            item.module,
            item.object_type,
            message,
            width = PTR_WIDTH
        )
    }

    /// Logs a typed [`VlcLogType`] message if permitted by the verbosity threshold.
    ///
    /// Returns `true` if the message was emitted to `sink`, or `false` if filtered out.
    pub fn print_msg(
        &self,
        msg_type: VlcLogType,
        item: &VlcLogItem,
        message: &str,
        sink: &mut dyn AndroidLogSink,
    ) -> bool {
        self.print_raw_msg(msg_type.as_i32(), item, message, sink)
    }

    /// Logs a `fmt::Arguments` message if permitted by the verbosity threshold.
    pub fn print_fmt(
        &self,
        msg_type: VlcLogType,
        item: &VlcLogItem,
        args: fmt::Arguments<'_>,
        sink: &mut dyn AndroidLogSink,
    ) -> bool {
        if self.verbose < msg_type.as_i32() {
            return false;
        }
        let rendered = fmt::format(args);
        self.print_raw_msg(msg_type.as_i32(), item, &rendered, sink)
    }

    /// Mirrors `AndroidPrintMsg(void *opaque, int type, const vlc_log_t *p_item, ...)`.
    ///
    /// Checks `if (verbose < type) return;`, formats the header + message, maps `type` to
    /// `AndroidLogPriority`, and emits to `sink` with tag `"VLC"`.
    pub fn print_raw_msg(
        &self,
        raw_type: i32,
        item: &VlcLogItem,
        message: &str,
        sink: &mut dyn AndroidLogSink,
    ) -> bool {
        if self.verbose < raw_type {
            return false;
        }
        let formatted = Self::format_message(item, message);
        let priority = AndroidLogPriority::from_raw_type(raw_type);
        sink.vprint(priority, ANDROID_LOG_TAG, &formatted);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_verbosity_thresholds() {
        assert_eq!(AndroidLogger::open(-1), None);
        assert_eq!(AndroidLogger::open(-42), None);

        let default_logger = AndroidLogger::open(0).expect("verbosity 0 should open");
        assert_eq!(default_logger.effective_verbose(), VlcLogType::Err.as_i32());

        let warn_logger = AndroidLogger::open(1).expect("verbosity 1 should open");
        assert_eq!(warn_logger.effective_verbose(), VlcLogType::Warn.as_i32());

        let dbg_logger = AndroidLogger::open(2).expect("verbosity 2 should open");
        assert_eq!(dbg_logger.effective_verbose(), VlcLogType::Dbg.as_i32());

        assert_eq!(AndroidLogger::open_from_var(None).unwrap(), Some(default_logger));
        assert_eq!(
            AndroidLogger::open_from_var(Some(&VlcValue::Int(-1))).unwrap(),
            None
        );
        assert_eq!(
            AndroidLogger::open_from_var(Some(&VlcValue::Bool(true))),
            Err(VlcError::BadVar)
        );
    }

    #[test]
    fn filtering_and_priority_mapping() {
        let logger = AndroidLogger::open(0).unwrap();
        let item = VlcLogItem::new(0x12ab, 0x7f, "avcodec", "decoder");
        let mut sink = BufferedLogSink::new();

        assert!(logger.print_msg(VlcLogType::Info, &item, "opened", &mut sink));
        assert!(logger.print_msg(VlcLogType::Err, &item, "failed", &mut sink));
        assert!(!logger.print_msg(VlcLogType::Warn, &item, "slow", &mut sink));
        assert!(!logger.print_msg(VlcLogType::Dbg, &item, "trace", &mut sink));

        assert_eq!(sink.entries.len(), 2);
        assert_eq!(sink.entries[0].priority, AndroidLogPriority::Info);
        assert_eq!(sink.entries[0].tag, "VLC");
        assert_eq!(sink.entries[1].priority, AndroidLogPriority::Error);

        let verbose_logger = AndroidLogger::open(2).unwrap();
        assert!(verbose_logger.print_msg(VlcLogType::Warn, &item, "warn msg", &mut sink));
        assert!(verbose_logger.print_msg(VlcLogType::Dbg, &item, "dbg msg", &mut sink));
        assert_eq!(sink.entries[2].priority, AndroidLogPriority::Warn);
        assert_eq!(sink.entries[3].priority, AndroidLogPriority::Debug);
    }

    #[test]
    fn format_matches_ptr_width_and_unknown_type_falls_back_to_debug() {
        let item = VlcLogItem::new(0xdead_beef, 0x42, "vout", "video output");
        let formatted = AndroidLogger::format_message(&item, "frame ready");
        let expected_id = format!("{:0width$x}", 0xdead_beefusize, width = PTR_WIDTH);
        assert_eq!(
            formatted,
            format!("[{expected_id}/42] vout video output: frame ready")
        );

        let logger = AndroidLogger::open(10).unwrap();
        let mut sink = BufferedLogSink::new();
        assert!(!logger.print_raw_msg(99, &item, "filtered", &mut sink));
        assert!(sink.entries.is_empty());

        let high_verbosity = AndroidLogger::open(100).unwrap();
        assert!(high_verbosity.print_raw_msg(99, &item, "custom", &mut sink));
        assert_eq!(sink.entries[0].priority, AndroidLogPriority::Debug);
    }

    #[test]
    fn module_metadata_constants_match_upstream() {
        assert_eq!(MODULE_SHORTNAME, "Android log");
        assert_eq!(MODULE_DESCRIPTION, "Android log using logcat");
        assert_eq!(MODULE_CAPABILITY, "logger");
        assert_eq!(MODULE_SCORE, 30);
        assert_eq!(PTR_WIDTH, 2 * std::mem::size_of::<usize>());
    }
}
