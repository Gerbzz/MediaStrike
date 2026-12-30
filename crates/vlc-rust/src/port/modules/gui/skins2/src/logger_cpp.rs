//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/logger.cpp`
//! (with interface declarations from `modules/gui/skins2/src/logger.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! Licensed under GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later /
//! LGPL-2.1-or-later dual-context module provenance).

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Severity level corresponding to VLC's `msg_Err` and `msg_Warn` macros.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    /// Error message (`msg_Err`).
    Error,
    /// Warning message (`msg_Warn`).
    Warn,
}

impl LogLevel {
    /// Returns the short VLC-style tag for this log level.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warning",
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A single log record emitted by [`Logger`] for an interface instance.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub intf_id: u64,
    pub message: String,
}

/// Thread-safe log buffer attached to a skins2 interface (`intf_thread_t`).
#[derive(Debug, Clone, Default)]
pub struct IntfLogBuffer {
    inner: Arc<Mutex<Vec<LogEntry>>>,
}

impl IntfLogBuffer {
    /// Creates an empty interface log buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a log entry to the buffer.
    pub fn push(&self, entry: LogEntry) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("skins2 logger mutex poisoned".to_owned()))?;
        guard.push(entry);
        Ok(())
    }

    /// Returns a snapshot of all recorded log entries.
    pub fn entries(&self) -> VlcResult<Vec<LogEntry>> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("skins2 logger mutex poisoned".to_owned()))?;
        Ok(guard.clone())
    }

    /// Clears all recorded log entries.
    pub fn clear(&self) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("skins2 logger mutex poisoned".to_owned()))?;
        guard.clear();
        Ok(())
    }

    /// Returns the number of buffered log entries.
    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// Returns `true` if no log entries are buffered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Base object mirroring `SkinObject` (`skin_common.hpp`), holding the
/// associated interface identifier and message sink (`getIntf()`).
#[derive(Debug, Clone)]
pub struct SkinObject {
    intf_id: u64,
    log_buffer: IntfLogBuffer,
}

impl SkinObject {
    /// Constructs a `SkinObject` bound to `p_intf`.
    pub fn new(p_intf: &IntfThread) -> Self {
        Self {
            intf_id: p_intf.id,
            log_buffer: p_intf.log_buffer.clone(),
        }
    }

    fn from_parts(intf_id: u64, log_buffer: IntfLogBuffer) -> Self {
        Self {
            intf_id,
            log_buffer,
        }
    }

    /// Returns the owning interface identifier (equivalent to `getIntf()`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns the interface message buffer used by `msg_Err` / `msg_Warn`.
    pub fn log_buffer(&self) -> &IntfLogBuffer {
        &self.log_buffer
    }
}

/// Private interface state (`intf_sys_t`) owning the per-interface [`Logger`] singleton.
#[derive(Debug, Default)]
pub struct IntfSys {
    pub p_logger: Option<Box<Logger>>,
}

/// Interface thread context (`intf_thread_t`) for the skins2 module.
#[derive(Debug)]
pub struct IntfThread {
    pub id: u64,
    pub p_sys: IntfSys,
    log_buffer: IntfLogBuffer,
}

impl IntfThread {
    /// Creates a new interface thread context with an uninitialized logger.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            p_sys: IntfSys::default(),
            log_buffer: IntfLogBuffer::new(),
        }
    }

    /// Returns `true` if the `Logger` singleton has been instantiated.
    pub fn has_logger(&self) -> bool {
        self.p_sys.p_logger.is_some()
    }

    /// Returns the log buffer capturing `msg_Err` and `msg_Warn` output.
    pub fn log_buffer(&self) -> &IntfLogBuffer {
        &self.log_buffer
    }
}

/// Dispatches an error message to the interface log buffer (`msg_Err(getIntf(), "%s", ...)`).
pub fn msg_err(intf_id: u64, log_buffer: &IntfLogBuffer, msg: &str) {
    let _ = log_buffer.push(LogEntry {
        level: LogLevel::Error,
        intf_id,
        message: msg.to_owned(),
    });
}

/// Dispatches a warning message to the interface log buffer (`msg_Warn(getIntf(), "%s", ...)`).
pub fn msg_warn(intf_id: u64, log_buffer: &IntfLogBuffer, msg: &str) {
    let _ = log_buffer.push(LogEntry {
        level: LogLevel::Warn,
        intf_id,
        message: msg.to_owned(),
    });
}

/// Per-interface singleton logger for the VLC skins2 GUI (`Logger` in `logger.cpp`).
#[derive(Debug)]
pub struct Logger {
    base: SkinObject,
}

impl Logger {
    /// Private constructor mirroring `Logger::Logger( intf_thread_t *pIntf )`.
    fn new(intf_id: u64, log_buffer: IntfLogBuffer) -> Self {
        Self {
            base: SkinObject::from_parts(intf_id, log_buffer),
        }
    }

    /// Returns the singleton [`Logger`] instance for `p_intf`, lazily creating
    /// and storing it in `p_intf.p_sys.p_logger` on first access.
    ///
    /// Mirrors `Logger *Logger::instance( intf_thread_t *pIntf )`.
    pub fn instance(p_intf: &mut IntfThread) -> &mut Logger {
        let intf_id = p_intf.id;
        let log_buffer = p_intf.log_buffer.clone();
        p_intf
            .p_sys
            .p_logger
            .get_or_insert_with(|| Box::new(Self::new(intf_id, log_buffer)))
    }

    /// Fallible accessor returning the singleton [`Logger`] wrapped in [`VlcResult`].
    pub fn try_instance(p_intf: &mut IntfThread) -> VlcResult<&mut Logger> {
        Ok(Self::instance(p_intf))
    }

    /// Destroys the singleton [`Logger`] stored in `p_intf.p_sys.p_logger`.
    ///
    /// Mirrors `void Logger::destroy( intf_thread_t *pIntf )`.
    pub fn destroy(p_intf: &mut IntfThread) {
        p_intf.p_sys.p_logger = None;
    }

    /// Prints an error message via VLC's error channel (`msg_Err`).
    ///
    /// Mirrors `void Logger::error( const std::string &rMsg )`.
    pub fn error(&self, msg: impl AsRef<str>) {
        msg_err(self.base.intf_id(), self.base.log_buffer(), msg.as_ref());
    }

    /// Prints a warning message via VLC's warning channel (`msg_Warn`).
    ///
    /// Mirrors `void Logger::warn( const std::string &rMsg )`.
    pub fn warn(&self, msg: impl AsRef<str>) {
        msg_warn(self.base.intf_id(), self.base.log_buffer(), msg.as_ref());
    }

    /// Returns the underlying [`SkinObject`] base.
    pub fn skin_object(&self) -> &SkinObject {
        &self.base
    }
}

/// Helper equivalent to `MSG_ERR( msg )` in `logger.hpp`.
pub fn log_err(p_intf: &mut IntfThread, msg: impl AsRef<str>) {
    Logger::instance(p_intf).error(msg);
}

/// Helper equivalent to `MSG_WARN( msg )` in `logger.hpp`.
pub fn log_warn(p_intf: &mut IntfThread, msg: impl AsRef<str>) {
    Logger::instance(p_intf).warn(msg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn singleton_instance_and_destroy_lifecycle() {
        let mut intf = IntfThread::new(42);
        assert!(!intf.has_logger());

        {
            let logger = Logger::instance(&mut intf);
            assert_eq!(logger.skin_object().intf_id(), 42);
        }
        assert!(intf.has_logger());

        // Subsequent call reuses existing singleton without resetting state.
        let logger_again = Logger::try_instance(&mut intf).expect("logger instance");
        assert_eq!(logger_again.skin_object().intf_id(), 42);

        Logger::destroy(&mut intf);
        assert!(!intf.has_logger());

        // Re-instantiation after destroy works cleanly.
        let _recreated = Logger::instance(&mut intf);
        assert!(intf.has_logger());
    }

    #[test]
    fn error_and_warn_dispatch_to_intf_buffer() {
        let mut intf = IntfThread::new(7);
        {
            let logger = Logger::instance(&mut intf);
            logger.error("failed to load skin XML");
            logger.warn("deprecated attribute ignored");
        }

        let entries = intf.log_buffer().entries().expect("entries");
        assert_eq!(
            entries,
            vec![
                LogEntry {
                    level: LogLevel::Error,
                    intf_id: 7,
                    message: "failed to load skin XML".to_owned(),
                },
                LogEntry {
                    level: LogLevel::Warn,
                    intf_id: 7,
                    message: "deprecated attribute ignored".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn helper_functions_lazily_initialize_and_log() {
        let mut intf = IntfThread::new(99);
        assert!(!intf.has_logger());

        log_err(&mut intf, String::from("missing bitmap"));
        assert!(intf.has_logger());
        log_warn(&mut intf, "");

        let entries = intf.log_buffer().entries().expect("entries");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].level, LogLevel::Error);
        assert_eq!(entries[0].message, "missing bitmap");
        assert_eq!(entries[1].level, LogLevel::Warn);
        assert_eq!(entries[1].message, "");
        assert_eq!(LogLevel::Error.to_string(), "error");
        assert_eq!(LogLevel::Warn.to_string(), "warning");
    }

    #[test]
    fn isolated_interfaces_maintain_separate_loggers() {
        let mut intf_a = IntfThread::new(1);
        let mut intf_b = IntfThread::new(2);

        log_err(&mut intf_a, "err-a");
        log_warn(&mut intf_b, "warn-b");

        Logger::destroy(&mut intf_a);
        assert!(!intf_a.has_logger());
        assert!(intf_b.has_logger());

        let entries_a = intf_a.log_buffer().entries().expect("entries_a");
        let entries_b = intf_b.log_buffer().entries().expect("entries_b");
        assert_eq!(entries_a.len(), 1);
        assert_eq!(entries_a[0].intf_id, 1);
        assert_eq!(entries_b.len(), 1);
        assert_eq!(entries_b[0].intf_id, 2);

        intf_a.log_buffer().clear().expect("clear");
        assert!(intf_a.log_buffer().is_empty());
        assert_eq!(intf_b.log_buffer().len(), 1);
    }
}
