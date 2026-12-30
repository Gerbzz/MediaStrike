//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/logger.hpp`
//! (and its inline singleton behavior from `modules/gui/skins2/src/logger.cpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/logger.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (within VLC's LGPL-2.1-or-later / GPL-2.0-or-later tree)

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

/// Severity level emitted by the skins2 [`Logger`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    /// Error message (`MSG_ERR` / `msg_Err`).
    Error,
    /// Warning message (`MSG_WARN` / `msg_Warn`).
    Warn,
}

impl LogLevel {
    /// Returns the lowercase textual label for this log level.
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

/// A structured log record emitted through [`Logger`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub intf_name: String,
    pub message: String,
}

impl fmt::Display for LogEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}:{}] {}", self.intf_name, self.level, self.message)
    }
}

/// Thread-safe callback invoked whenever a [`LogEntry`] is emitted.
pub type LogSink = Arc<dyn Fn(&LogEntry) + Send + Sync>;

struct IntfState {
    logger: Option<Arc<Logger>>,
    init_enabled: bool,
    entries: Vec<LogEntry>,
    sink: Option<LogSink>,
}

struct IntfInner {
    name: String,
    state: Mutex<IntfState>,
}

/// Pure-Rust representation of `intf_thread_t` / `intf_sys_t` logger state
/// used by the skins2 interface.
#[derive(Clone)]
pub struct IntfThread {
    inner: Arc<IntfInner>,
}

impl IntfThread {
    /// Creates a new interface handle with `p_logger` initialized to `None`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(IntfInner {
                name: name.into(),
                state: Mutex::new(IntfState {
                    logger: None,
                    init_enabled: true,
                    entries: Vec::new(),
                    sink: None,
                }),
            }),
        }
    }

    /// Creates a new interface handle with an attached [`LogSink`].
    pub fn with_sink(name: impl Into<String>, sink: LogSink) -> Self {
        let intf = Self::new(name);
        intf.set_sink(Some(sink));
        intf
    }

    /// Returns the interface name associated with this handle.
    pub fn name(&self) -> &str {
        &self.inner.name
    }

    /// Controls whether [`Logger::instance`] is permitted to initialize a new
    /// singleton when one does not already exist.
    pub fn set_init_enabled(&self, enabled: bool) {
        self.lock_state().init_enabled = enabled;
    }

    /// Installs or clears the optional [`LogSink`] callback.
    pub fn set_sink(&self, sink: Option<LogSink>) {
        self.lock_state().sink = sink;
    }

    /// Returns `true` if a [`Logger`] singleton is currently attached.
    pub fn has_logger(&self) -> bool {
        self.lock_state().logger.is_some()
    }

    /// Returns a snapshot of all log entries emitted on this interface.
    pub fn entries(&self) -> Vec<LogEntry> {
        self.lock_state().entries.clone()
    }

    /// Clears recorded log entries on this interface.
    pub fn clear_entries(&self) {
        self.lock_state().entries.clear();
    }

    /// Records a log entry and forwards it to the configured [`LogSink`], if any.
    pub fn emit(&self, level: LogLevel, msg: &str) {
        let entry = LogEntry {
            level,
            intf_name: self.inner.name.clone(),
            message: msg.to_owned(),
        };

        let sink = {
            let mut state = self.lock_state();
            state.entries.push(entry.clone());
            state.sink.clone()
        };

        if let Some(callback) = sink {
            callback(&entry);
        }
    }

    fn lock_state(&self) -> MutexGuard<'_, IntfState> {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Default for IntfThread {
    fn default() -> Self {
        Self::new("skins2")
    }
}

impl fmt::Debug for IntfThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.lock_state();
        f.debug_struct("IntfThread")
            .field("name", &self.inner.name)
            .field("has_logger", &state.logger.is_some())
            .field("init_enabled", &state.init_enabled)
            .field("entry_count", &state.entries.len())
            .finish()
    }
}

/// Base trait mirroring `SkinObject` from `skin_common.hpp`.
pub trait SkinObject {
    /// Returns the associated interface handle (`getIntf()`).
    fn get_intf(&self) -> &IntfThread;

    /// Convenience helper equivalent to `MSG_ERR(msg)`.
    fn msg_err(&self, msg: &str) {
        if let Some(logger) = Logger::instance(self.get_intf()) {
            logger.error(msg);
        }
    }

    /// Convenience helper equivalent to `MSG_WARN(msg)`.
    fn msg_warn(&self, msg: &str) {
        if let Some(logger) = Logger::instance(self.get_intf()) {
            logger.warn(msg);
        }
    }
}

impl SkinObject for IntfThread {
    fn get_intf(&self) -> &IntfThread {
        self
    }
}

/// Skins2 logger singleton bound to an [`IntfThread`].
///
/// Mirrors `class Logger: public SkinObject` in `modules/gui/skins2/src/logger.hpp`.
/// Construction is private to enforce per-interface singleton management via
/// [`Logger::instance`] and [`Logger::destroy`].
pub struct Logger {
    intf: IntfThread,
}

impl Logger {
    /// Private constructor mirroring `Logger::Logger( intf_thread_t *pIntf )`.
    fn new(intf: IntfThread) -> Self {
        Self { intf }
    }

    /// Get the singleton instance of [`Logger`] for `intf`.
    ///
    /// Returns `None` if initialization failed or was disabled.
    pub fn instance(intf: &IntfThread) -> Option<Arc<Self>> {
        let mut state = intf.lock_state();
        if let Some(existing) = state.logger.as_ref() {
            return Some(Arc::clone(existing));
        }
        if !state.init_enabled {
            return None;
        }
        let logger = Arc::new(Self::new(intf.clone()));
        state.logger = Some(Arc::clone(&logger));
        Some(logger)
    }

    /// Fallible variant of [`Logger::instance`] returning a [`VlcResult`].
    pub fn try_instance(intf: &IntfThread) -> VlcResult<Arc<Self>> {
        Self::instance(intf).ok_or(VlcError::NoObj)
    }

    /// Delete the singleton instance of [`Logger`] attached to `intf`.
    pub fn destroy(intf: &IntfThread) {
        let mut state = intf.lock_state();
        state.logger = None;
    }

    /// Print an error message (`msg_Err`).
    pub fn error(&self, msg: &str) {
        self.intf.emit(LogLevel::Error, msg);
    }

    /// Print a warning message (`msg_Warn`).
    pub fn warn(&self, msg: &str) {
        self.intf.emit(LogLevel::Warn, msg);
    }
}

impl SkinObject for Logger {
    fn get_intf(&self) -> &IntfThread {
        &self.intf
    }
}

impl fmt::Debug for Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Logger")
            .field("intf", &self.intf.name())
            .finish()
    }
}

/// Helper macro mirroring `#define MSG_ERR( msg ) Logger::instance( getIntf() )->error( msg )`.
#[allow(unused_macros)]
macro_rules! msg_err {
    ($obj:expr, $msg:expr) => {{
        if let Some(logger) = Logger::instance(($obj).get_intf()) {
            logger.error($msg);
        }
    }};
}

/// Helper macro mirroring `#define MSG_WARN( msg ) Logger::instance( getIntf() )->warn( msg )`.
#[allow(unused_macros)]
macro_rules! msg_warn {
    ($obj:expr, $msg:expr) => {{
        if let Some(logger) = Logger::instance(($obj).get_intf()) {
            logger.warn($msg);
        }
    }};
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn singleton_instance_and_destroy_lifecycle() {
        let intf = IntfThread::new("skins2-test");
        assert!(!intf.has_logger());

        let first = Logger::instance(&intf).expect("logger should initialize");
        assert!(intf.has_logger());

        let second = Logger::instance(&intf).expect("logger should return existing singleton");
        assert!(Arc::ptr_eq(&first, &second));

        drop(first);
        drop(second);
        Logger::destroy(&intf);
        assert!(!intf.has_logger());

        let recreated = Logger::instance(&intf).expect("logger should re-initialize after destroy");
        assert!(intf.has_logger());
        assert_eq!(recreated.get_intf().name(), "skins2-test");
    }

    #[test]
    fn instance_returns_none_when_initialization_is_disabled() {
        let intf = IntfThread::new("disabled-intf");
        intf.set_init_enabled(false);

        assert!(Logger::instance(&intf).is_none());
        assert_eq!(Logger::try_instance(&intf).unwrap_err(), VlcError::NoObj);
        assert!(!intf.has_logger());
    }

    #[test]
    fn error_and_warn_record_entries_and_invoke_sink() {
        let sink_calls = Arc::new(AtomicUsize::new(0));
        let sink_calls_cb = Arc::clone(&sink_calls);
        let intf = IntfThread::with_sink(
            "main",
            Arc::new(move |_entry| {
                sink_calls_cb.fetch_add(1, Ordering::SeqCst);
            }),
        );

        let logger = Logger::instance(&intf).expect("logger initialized");
        logger.error("theme parse failed");
        logger.warn("deprecated skin attribute");
        msg_err!(intf, "macro error");
        msg_warn!(*logger, "macro warning");

        assert_eq!(sink_calls.load(Ordering::SeqCst), 4);
        assert_eq!(
            intf.entries(),
            vec![
                LogEntry {
                    level: LogLevel::Error,
                    intf_name: "main".to_owned(),
                    message: "theme parse failed".to_owned(),
                },
                LogEntry {
                    level: LogLevel::Warn,
                    intf_name: "main".to_owned(),
                    message: "deprecated skin attribute".to_owned(),
                },
                LogEntry {
                    level: LogLevel::Error,
                    intf_name: "main".to_owned(),
                    message: "macro error".to_owned(),
                },
                LogEntry {
                    level: LogLevel::Warn,
                    intf_name: "main".to_owned(),
                    message: "macro warning".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn independent_interfaces_maintain_separate_singletons() {
        let intf_a = IntfThread::new("intf-a");
        let intf_b = IntfThread::new("intf-b");

        let logger_a = Logger::instance(&intf_a).expect("logger A");
        let logger_b = Logger::instance(&intf_b).expect("logger B");
        assert!(!Arc::ptr_eq(&logger_a, &logger_b));

        logger_a.error("error on A");
        Logger::destroy(&intf_a);

        assert!(!intf_a.has_logger());
        assert!(intf_b.has_logger());
        assert_eq!(intf_a.entries().len(), 1);
        assert!(intf_b.entries().is_empty());
    }
}
