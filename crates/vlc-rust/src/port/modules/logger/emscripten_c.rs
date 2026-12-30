//! Pure-Rust port of `videolan/vlc` `modules/logger/emscripten.c` (Emscripten logger).
//!
//! Upstream provenance:
//! - Source: `modules/logger/emscripten.c`
//! - Copyright © 2022 VLC authors, VideoLAN and Videolabs
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later
//!
//! Formats VLC log records with object ID, thread ID, module, and object type
//! (`[vlc.js: 0x<obj>/0x<tid>] <module> <object_type>: <message>`) and maps
//! `VLC_MSG_*` severities to Emscripten `EM_LOG_*` console flags.

use std::fmt;

use crate::prelude::*;

/// Module metadata matching `vlc_module_begin()` in `modules/logger/emscripten.c`.
pub const MODULE_SHORTNAME: &str = "emlog";
pub const MODULE_DESCRIPTION: &str = "Emscripten logger";
pub const MODULE_CAPABILITY: &str = "logger";
pub const MODULE_PRIORITY: i32 = 30;

/// VLC message types (`enum vlc_log_type` in `include/vlc_messages.h`).
pub const VLC_MSG_INFO: i32 = 0;
pub const VLC_MSG_ERR: i32 = 1;
pub const VLC_MSG_WARN: i32 = 2;
pub const VLC_MSG_DBG: i32 = 3;

/// Emscripten `emscripten_log` priority flags (`<emscripten/emscripten.h>`).
pub const EM_LOG_CONSOLE: u32 = 1;
pub const EM_LOG_WARN: u32 = 2;
pub const EM_LOG_ERROR: u32 = 4;
pub const EM_LOG_DEBUG: u32 = 256;
pub const EM_LOG_INFO: u32 = 512;

/// Typed representation of `enum vlc_log_type`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum VlcLogType {
    /// Important information (`VLC_MSG_INFO`).
    Info = VLC_MSG_INFO,
    /// Error (`VLC_MSG_ERR`).
    Err = VLC_MSG_ERR,
    /// Warning (`VLC_MSG_WARN`).
    Warn = VLC_MSG_WARN,
    /// Debug (`VLC_MSG_DBG`).
    Dbg = VLC_MSG_DBG,
}

impl VlcLogType {
    /// Converts a raw `VLC_MSG_*` integer into `VlcLogType`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            VLC_MSG_INFO => Some(Self::Info),
            VLC_MSG_ERR => Some(Self::Err),
            VLC_MSG_WARN => Some(Self::Warn),
            VLC_MSG_DBG => Some(Self::Dbg),
            _ => None,
        }
    }

    /// Returns the underlying `VLC_MSG_*` integer value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Log record metadata (`vlc_log_t` in `include/vlc_messages.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLogItem {
    /// Emitter object ID (`i_object_id`), or `0`.
    pub object_id: usize,
    /// Emitter object type name (`psz_object_type`).
    pub object_type: String,
    /// Emitter module name (`psz_module`).
    pub module: String,
    /// Optional additional header (`psz_header`).
    pub header: Option<String>,
    /// Optional source file name (`file`).
    pub file: Option<String>,
    /// Source line number (`line`), or `-1`.
    pub line: i32,
    /// Optional calling function name (`func`).
    pub func: Option<String>,
    /// Emitter thread ID (`tid`).
    pub tid: usize,
}

impl VlcLogItem {
    /// Creates a log item with the fields formatted by `EmscriptenPrintMsg`.
    pub fn new(
        object_id: usize,
        tid: usize,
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

/// A rendered Emscripten log event containing `EM_LOG_*` flags and formatted text.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EmscriptenLogEntry {
    pub priority: u32,
    pub message: String,
}

/// Output sink receiving `emscripten_log(prio, "%s", formatted)` calls.
pub trait EmscriptenLogSink {
    fn emscripten_log(&mut self, priority: u32, message: &str);
}

/// In-memory sink capturing emitted log entries (useful for verification and buffering).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BufferedEmscriptenSink {
    pub entries: Vec<EmscriptenLogEntry>,
}

impl BufferedEmscriptenSink {
    pub fn new() -> Self {
        Self::default()
    }
}

impl EmscriptenLogSink for BufferedEmscriptenSink {
    fn emscripten_log(&mut self, priority: u32, message: &str) {
        self.entries.push(EmscriptenLogEntry {
            priority,
            message: message.to_owned(),
        });
    }
}

/// Maps a `VLC_MSG_*` integer level to Emscripten `EM_LOG_*` priority flags.
///
/// Note: Upstream `emscripten.c` omits `break;` after `case VLC_MSG_DBG:` before
/// `default:`. Here `VLC_MSG_DBG` maps cleanly to `EM_LOG_CONSOLE | EM_LOG_DEBUG`
/// as intended by that branch, while unrecognized types fall back to `EM_LOG_CONSOLE`.
pub const fn priority_for_msg_type(msg_type: i32) -> u32 {
    match msg_type {
        VLC_MSG_ERR => EM_LOG_CONSOLE | EM_LOG_ERROR,
        VLC_MSG_WARN => EM_LOG_CONSOLE | EM_LOG_WARN,
        VLC_MSG_INFO => EM_LOG_CONSOLE | EM_LOG_INFO,
        VLC_MSG_DBG => EM_LOG_CONSOLE | EM_LOG_DEBUG,
        _ => EM_LOG_CONSOLE,
    }
}

/// Formats a single log line exactly as `EmscriptenPrintMsg` passes it to `emscripten_log`.
pub fn format_emscripten_message(item: &VlcLogItem, message: &str) -> String {
    format!(
        "[vlc.js: 0x{:x}/0x{:x}] {} {}: {}",
        item.object_id, item.tid, item.module, item.object_type, message
    )
}

/// Emscripten logger instance holding the effective verbosity threshold (`*sysp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EmscriptenLogger {
    verbosity: i32,
}

impl EmscriptenLogger {
    /// Opens the Emscripten logger from the inherited `"verbose"` integer setting.
    ///
    /// Mirrors `Open()` in `modules/logger/emscripten.c`:
    /// returns `None` if `verbose < 0`, otherwise stores `verbose + VLC_MSG_ERR`.
    pub const fn open(verbose: i32) -> Option<Self> {
        if verbose < 0 {
            return None;
        }
        Some(Self {
            verbosity: verbose.saturating_add(VLC_MSG_ERR),
        })
    }

    /// Fallible variant of [`EmscriptenLogger::open`] returning [`VlcResult`].
    pub fn try_open(verbose: i32) -> VlcResult<Self> {
        Self::open(verbose).ok_or_else(|| {
            VlcError::InvalidArg(format!("negative verbose level ({verbose}) disables logger"))
        })
    }

    /// Opens the logger from a dynamic [`VlcValue`] `"verbose"` variable (defaults to `0` if `None`).
    pub fn open_from_value(verbose: Option<&VlcValue>) -> VlcResult<Self> {
        let level = match verbose {
            None => 0,
            Some(VlcValue::Int(v)) => i32::try_from(*v)
                .map_err(|_| VlcError::InvalidArg(format!("verbose out of i32 range: {v}")))?,
            Some(_) => return Err(VlcError::BadVar),
        };
        Self::try_open(level)
    }

    /// Returns the effective maximum `VLC_MSG_*` threshold (`verbose + VLC_MSG_ERR`).
    pub const fn verbosity(&self) -> i32 {
        self.verbosity
    }

    /// Returns `true` when a message of `msg_type` passes `verbosity >= msg_type`.
    pub const fn should_log(&self, msg_type: i32) -> bool {
        self.verbosity >= msg_type
    }

    /// Filters and builds an [`EmscriptenLogEntry`] without emitting it.
    pub fn format_entry(
        &self,
        msg_type: i32,
        item: &VlcLogItem,
        message: &str,
    ) -> Option<EmscriptenLogEntry> {
        if !self.should_log(msg_type) {
            return None;
        }
        Some(EmscriptenLogEntry {
            priority: priority_for_msg_type(msg_type),
            message: format_emscripten_message(item, message),
        })
    }

    /// Ports `EmscriptenPrintMsg` for a pre-formatted message string.
    ///
    /// Returns `true` if the message passed the verbosity filter and was written to `sink`.
    pub fn print_msg<S: EmscriptenLogSink + ?Sized>(
        &self,
        sink: &mut S,
        msg_type: i32,
        item: &VlcLogItem,
        message: &str,
    ) -> bool {
        let Some(entry) = self.format_entry(msg_type, item, message) else {
            return false;
        };
        sink.emscripten_log(entry.priority, &entry.message);
        true
    }

    /// Ports `EmscriptenPrintMsg` using `core::fmt::Arguments` (Rust counterpart of `va_list`).
    pub fn print_fmt<S: EmscriptenLogSink + ?Sized>(
        &self,
        sink: &mut S,
        msg_type: i32,
        item: &VlcLogItem,
        args: fmt::Arguments<'_>,
    ) -> bool {
        if !self.should_log(msg_type) {
            return false;
        }
        let message = fmt::format(args);
        self.print_msg(sink, msg_type, item, &message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_respects_verbose_threshold() {
        assert!(EmscriptenLogger::open(-1).is_none());
        assert!(matches!(
            EmscriptenLogger::try_open(-2),
            Err(VlcError::InvalidArg(_))
        ));

        let quiet = EmscriptenLogger::open(0).expect("verbose=0 enables info+err");
        assert_eq!(quiet.verbosity(), VLC_MSG_ERR);
        assert!(quiet.should_log(VLC_MSG_INFO));
        assert!(quiet.should_log(VLC_MSG_ERR));
        assert!(!quiet.should_log(VLC_MSG_WARN));
        assert!(!quiet.should_log(VLC_MSG_DBG));

        let debug = EmscriptenLogger::open(2).expect("verbose=2 enables debug");
        assert_eq!(debug.verbosity(), VLC_MSG_DBG);
        assert!(debug.should_log(VLC_MSG_DBG));
    }

    #[test]
    fn open_from_value_validates_type_and_range() {
        let default_logger = EmscriptenLogger::open_from_value(None).unwrap();
        assert_eq!(default_logger.verbosity(), VLC_MSG_ERR);

        let warn_logger = EmscriptenLogger::open_from_value(Some(&VlcValue::Int(1))).unwrap();
        assert_eq!(warn_logger.verbosity(), VLC_MSG_WARN);

        assert_eq!(
            EmscriptenLogger::open_from_value(Some(&VlcValue::Bool(true))),
            Err(VlcError::BadVar)
        );
    }

    #[test]
    fn print_msg_formats_and_maps_priorities() {
        let logger = EmscriptenLogger::open(2).unwrap();
        let item = VlcLogItem::new(0x12ab, 0x7f00, "avcodec", "decoder");
        let mut sink = BufferedEmscriptenSink::new();

        assert!(logger.print_msg(&mut sink, VLC_MSG_INFO, &item, "initialized"));
        assert!(logger.print_msg(&mut sink, VLC_MSG_ERR, &item, "decode failed"));
        assert!(logger.print_msg(&mut sink, VLC_MSG_WARN, &item, "late frame"));
        assert!(logger.print_fmt(&mut sink, VLC_MSG_DBG, &item, format_args!("pts={}", 42)));

        assert_eq!(sink.entries.len(), 4);
        assert_eq!(sink.entries[0].priority, EM_LOG_CONSOLE | EM_LOG_INFO);
        assert_eq!(
            sink.entries[0].message,
            "[vlc.js: 0x12ab/0x7f00] avcodec decoder: initialized"
        );
        assert_eq!(sink.entries[1].priority, EM_LOG_CONSOLE | EM_LOG_ERROR);
        assert_eq!(sink.entries[2].priority, EM_LOG_CONSOLE | EM_LOG_WARN);
        assert_eq!(sink.entries[3].priority, EM_LOG_CONSOLE | EM_LOG_DEBUG);
        assert_eq!(
            sink.entries[3].message,
            "[vlc.js: 0x12ab/0x7f00] avcodec decoder: pts=42"
        );
    }

    #[test]
    fn verbosity_filters_out_higher_detail_messages() {
        let logger = EmscriptenLogger::open(0).unwrap();
        let item = VlcLogItem::new(1, 2, "core", "libvlc");
        let mut sink = BufferedEmscriptenSink::new();

        assert!(!logger.print_msg(&mut sink, VLC_MSG_WARN, &item, "ignored warning"));
        assert!(!logger.print_msg(&mut sink, VLC_MSG_DBG, &item, "ignored debug"));
        assert!(sink.entries.is_empty());
        assert_eq!(priority_for_msg_type(99), EM_LOG_CONSOLE);
        assert_eq!(VlcLogType::from_raw(VLC_MSG_WARN), Some(VlcLogType::Warn));
        assert_eq!(VlcLogType::from_raw(-1), None);
    }
}
