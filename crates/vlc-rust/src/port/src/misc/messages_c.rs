//! Pure-Rust port of `videolan/vlc` `src/misc/messages.c` (and `include/vlc_messages.h`
//! logging backend contracts).
//!
//! Upstream provenance:
//! - Source: `src/misc/messages.c` (~574 LOC)
//! - Authors: Vincent Seguin <seguin@via.ecp.fr>, Samuel Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the VLC logging subsystem:
//! - Message severity types (`VLC_MSG_INFO`, `VLC_MSG_ERR`, `VLC_MSG_WARN`, `VLC_MSG_DBG`)
//! - Log metadata construction (`VlcLogItem`, module basename/extension stripping, thread IDs)
//! - Win32 debug-line formatting (`format_win32_debug_output`)
//! - `DiscardLogger` (no-op sink)
//! - `EarlyLogger` (thread-safe latched FIFO queue draining on switch/close)
//! - `SwitchLogger` (live lock-free-read / synchronized-swap backend redirector)
//! - `ModuleLogger` (module-backed logger wrapper)
//! - `HeaderLogger` (prefixed/header-injecting logger wrapper)
//! - `ExternalLogger` (custom external callback logger wrapper)
//! - `VlcLogInstance` lifecycle (`vlc_log_preinit`, `vlc_log_init`, `vlc_log_set`, `vlc_log_destroy`)

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};

#[allow(unused_imports)]
use crate::prelude::*;

/// Important informational message (`VLC_MSG_INFO`).
pub const VLC_MSG_INFO: i32 = 0;
/// Error message (`VLC_MSG_ERR`).
pub const VLC_MSG_ERR: i32 = 1;
/// Warning message (`VLC_MSG_WARN`).
pub const VLC_MSG_WARN: i32 = 2;
/// Debug message (`VLC_MSG_DBG`).
pub const VLC_MSG_DBG: i32 = 3;

/// Suffix table matching `static const char msg_type[4][9]` in `messages.c`.
pub const MSG_TYPE_NAMES: [&str; 4] = ["", " error", " warning", " debug"];

/// Message severity classification (`enum vlc_log_type`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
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
    /// Converts a raw C `int` `VLC_MSG_*` value to `VlcLogType`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Info),
            1 => Some(Self::Err),
            2 => Some(Self::Warn),
            3 => Some(Self::Dbg),
            _ => None,
        }
    }

    /// Converts a raw C `int` `VLC_MSG_*` value or returns `VlcError::InvalidArg`.
    pub fn try_from_raw(raw: i32) -> VlcResult<Self> {
        Self::from_raw(raw).ok_or_else(|| VlcError::InvalidArg(format!("invalid vlc_log_type: {raw}")))
    }

    /// Returns the numeric `VLC_MSG_*` value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns the `msg_type` suffix string (`""`, `" error"`, `" warning"`, `" debug"`).
    pub const fn msg_type_suffix(self) -> &'static str {
        MSG_TYPE_NAMES[self as usize]
    }
}

impl fmt::Display for VlcLogType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Info => f.write_str("info"),
            Self::Err => f.write_str("error"),
            Self::Warn => f.write_str("warning"),
            Self::Dbg => f.write_str("debug"),
        }
    }
}

impl TryFrom<i32> for VlcLogType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::try_from_raw(value)
    }
}

/// Log message metadata (`vlc_log_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLogItem {
    /// Emitter unique object ID or `0`.
    pub object_id: usize,
    /// Emitter object type name (e.g. `"libvlc"`, `"generic"`, `"demux"`).
    pub object_type: String,
    /// Emitter module name (stripped of directory path and extension by `vlc_log`).
    pub module: String,
    /// Optional additional header (e.g. injected by `HeaderLogger` for VLM media).
    pub header: Option<String>,
    /// Source code file name, if known.
    pub file: Option<String>,
    /// Source code line number (`-1` or `0` if unknown).
    pub line: i32,
    /// Source code calling function name, if known.
    pub func: Option<String>,
    /// Emitter thread ID (`unsigned long tid`).
    pub tid: u64,
}

impl VlcLogItem {
    /// Creates a new `VlcLogItem` with the given metadata and the current thread ID.
    pub fn new(
        object_id: usize,
        object_type: impl Into<String>,
        module: impl Into<String>,
        file: Option<&str>,
        line: u32,
        func: Option<&str>,
    ) -> Self {
        Self {
            object_id,
            object_type: object_type.into(),
            module: extract_module_name(module.into().as_str()).to_string(),
            header: None,
            file: file.map(str::to_string),
            line: line as i32,
            func: func.map(str::to_string),
            tid: current_vlc_thread_id(),
        }
    }

    /// Returns a cloned item with `header` replaced (used by `HeaderLogger`).
    pub fn with_header(&self, header: impl Into<String>) -> Self {
        let mut cloned = self.clone();
        cloned.header = Some(header.into());
        cloned
    }
}

/// Build/banner information emitted by `vlc_LogSpam`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcBuildInfo {
    pub version_message: String,
    pub copyright_message: String,
    pub changeset: String,
    pub configure_line: String,
}

impl Default for VlcBuildInfo {
    fn default() -> Self {
        Self {
            version_message: "4.0.0-dev".to_string(),
            copyright_message: "Copyright © 1996-2025 the VideoLAN team".to_string(),
            changeset: "unknown".to_string(),
            configure_line: "pure-rust".to_string(),
        }
    }
}

/// Logger backend operations trait (`struct vlc_logger_operations` + `struct vlc_logger`).
pub trait VlcLogger: Send + Sync {
    /// Emits a formatted message with severity and metadata.
    fn log(&self, log_type: VlcLogType, item: &VlcLogItem, message: &str);

    /// Tears down logger resources and flushes any buffered entries (`ops->destroy`).
    fn destroy(&self) {}

    /// Diagnostic backend kind name (used for introspection and tests).
    fn kind(&self) -> &'static str {
        "custom"
    }
}

/// Returns a deterministic numeric ID for the current OS thread (`vlc_thread_id()`).
pub fn current_vlc_thread_id() -> u64 {
    static NEXT_TID: AtomicU64 = AtomicU64::new(1);
    std::thread_local! {
        static LOCAL_TID: u64 = NEXT_TID.fetch_add(1, Ordering::Relaxed);
    }
    LOCAL_TID.with(|&id| id)
}

/// Extracts the module basename without directory path or extension, matching
/// the `strrchr(module, '/')` + `strchr(module, '.')` logic in `vlc_vaLog`.
pub fn extract_module_name(module: &str) -> &str {
    let base = match module.rfind('/') {
        Some(pos) => &module[pos + 1..],
        None => module,
    };
    match base.find('.') {
        Some(dot) => &base[..dot],
        None => base,
    }
}

/// Formats a debug output line matching `Win32DebugOutputMsg` in `messages.c`:
/// `"%s %s%s: %s%s"` where trailing `"\n"` is omitted only when `msg.len() > 1`
/// and `msg` already ends with `'\n'`.
pub fn format_win32_debug_output(log_type: VlcLogType, item: &VlcLogItem, msg: &str) -> String {
    let ending = if msg.len() > 1 && msg.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    format!(
        "{} {}{}: {}{}",
        item.module,
        item.object_type,
        log_type.msg_type_suffix(),
        msg,
        ending
    )
}

/// Emits the startup identity banner (`vlc_LogSpam`).
pub fn vlc_log_spam(logger: &dyn VlcLogger, object_id: usize, info: &VlcBuildInfo) {
    let mut item = VlcLogItem {
        object_id,
        object_type: "libvlc".to_string(),
        module: "messages".to_string(),
        header: None,
        file: Some("src/misc/messages.c".to_string()),
        line: 81,
        func: Some("vlc_LogSpam".to_string()),
        tid: current_vlc_thread_id(),
    };

    let lines = [
        format!("VLC media player - {}", info.version_message),
        info.copyright_message.clone(),
        format!("revision {}", info.changeset),
        format!("configured with {}", info.configure_line),
    ];

    for (idx, line_msg) in lines.iter().enumerate() {
        item.line = 84 + idx as i32;
        vlc_log_callback(Some(logger), VlcLogType::Dbg, &item, line_msg);
    }
}

/// Low-level callback dispatch (`vlc_vaLogCallback` / `vlc_LogCallback`).
pub fn vlc_log_callback(
    logger: Option<&dyn VlcLogger>,
    log_type: VlcLogType,
    item: &VlcLogItem,
    message: &str,
) {
    if let Some(target) = logger {
        target.log(log_type, item, message);
    }
}

/// Low-level callback dispatch with `fmt::Arguments` formatting.
pub fn vlc_log_callback_fmt(
    logger: Option<&dyn VlcLogger>,
    log_type: VlcLogType,
    item: &VlcLogItem,
    args: fmt::Arguments<'_>,
) {
    if let Some(target) = logger {
        let msg = fmt::format(args);
        target.log(log_type, item, &msg);
    }
}

/// Emits a log message through `logger` (`vlc_Log` / `vlc_vaLog`).
///
/// Strips any directory prefix and extension from `module`, constructs a
/// `VlcLogItem` populated with `object_id`, `typename`, `file`, `line`, `func`,
/// and current thread ID, and forwards it to `vlc_log_callback`.
#[allow(clippy::too_many_arguments)]
pub fn vlc_log(
    logger: Option<&dyn VlcLogger>,
    object_id: usize,
    log_type: VlcLogType,
    typename: &str,
    module: &str,
    file: Option<&str>,
    line: u32,
    func: Option<&str>,
    message: &str,
) {
    let Some(target) = logger else {
        return;
    };

    let item = VlcLogItem {
        object_id,
        object_type: typename.to_string(),
        module: extract_module_name(module).to_string(),
        header: None,
        file: file.map(str::to_string),
        line: line as i32,
        func: func.map(str::to_string),
        tid: current_vlc_thread_id(),
    };

    vlc_log_callback(Some(target), log_type, &item, message);
}

/// Formatting-arguments variant of `vlc_log`.
#[allow(clippy::too_many_arguments)]
pub fn vlc_log_fmt(
    logger: Option<&dyn VlcLogger>,
    object_id: usize,
    log_type: VlcLogType,
    typename: &str,
    module: &str,
    file: Option<&str>,
    line: u32,
    func: Option<&str>,
    args: fmt::Arguments<'_>,
) {
    let Some(target) = logger else {
        return;
    };
    let message = fmt::format(args);
    vlc_log(
        Some(target),
        object_id,
        log_type,
        typename,
        module,
        file,
        line,
        func,
        &message,
    );
}

/// No-op discard logger (`discard_log` / `discard_ops`).
#[derive(Debug, Default, Copy, Clone)]
pub struct DiscardLogger;

impl DiscardLogger {
    /// Creates a shared `DiscardLogger` instance.
    pub fn shared() -> Arc<Self> {
        Arc::new(Self)
    }
}

impl VlcLogger for DiscardLogger {
    fn log(&self, _log_type: VlcLogType, _item: &VlcLogItem, _message: &str) {}

    fn destroy(&self) {}

    fn kind(&self) -> &'static str {
        "discard"
    }
}

/// Single latched entry in `EarlyLogger` (`vlc_log_early_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarlyLogEntry {
    pub log_type: VlcLogType,
    pub meta: VlcLogItem,
    /// `None` represents a lost message (`"message lost"` fallback on drain).
    pub msg: Option<String>,
}

enum EarlySink {
    Strong(Arc<dyn VlcLogger>),
    Weak(Weak<dyn VlcLogger>),
}

impl EarlySink {
    fn upgrade(&self) -> Option<Arc<dyn VlcLogger>> {
        match self {
            Self::Strong(arc) => Some(Arc::clone(arc)),
            Self::Weak(weak) => weak.upgrade(),
        }
    }
}

/// Early (latched) message log (`vlc_logger_early_t`).
///
/// Stores messages in an in-memory FIFO queue until closed/destroyed, at which
/// point all buffered messages are drained in order into `sink`.
pub struct EarlyLogger {
    queue: Mutex<VecDeque<EarlyLogEntry>>,
    sink: EarlySink,
    destroyed: AtomicBool,
}

impl EarlyLogger {
    /// Opens an `EarlyLogger` draining into a strong `sink` reference (`vlc_LogEarlyOpen`).
    pub fn open(sink: Arc<dyn VlcLogger>) -> Arc<Self> {
        Arc::new(Self {
            queue: Mutex::new(VecDeque::new()),
            sink: EarlySink::Strong(sink),
            destroyed: AtomicBool::new(false),
        })
    }

    /// Opens an `EarlyLogger` draining into a weak `sink` reference to avoid
    /// reference cycles when `sink` is the enclosing `SwitchLogger`.
    pub fn open_weak(sink: Weak<dyn VlcLogger>) -> Arc<Self> {
        Arc::new(Self {
            queue: Mutex::new(VecDeque::new()),
            sink: EarlySink::Weak(sink),
            destroyed: AtomicBool::new(false),
        })
    }

    /// Appends a pre-built entry (including `None` for lost-message simulation).
    pub fn push_entry(&self, entry: EarlyLogEntry) {
        if let Ok(mut guard) = self.queue.lock() {
            guard.push_back(entry);
        }
    }

    /// Returns the number of currently latched messages awaiting drain.
    pub fn pending_count(&self) -> usize {
        self.queue.lock().map(|q| q.len()).unwrap_or(0)
    }

    /// Drains all queued messages into `sink` without holding the queue lock during callbacks.
    fn drain_to_sink(&self) {
        let entries = {
            let Ok(mut guard) = self.queue.lock() else {
                return;
            };
            std::mem::take(&mut *guard)
        };

        let Some(sink) = self.sink.upgrade() else {
            return;
        };

        for entry in entries {
            let text = entry.msg.as_deref().unwrap_or("message lost");
            vlc_log_callback(Some(sink.as_ref()), entry.log_type, &entry.meta, text);
        }
    }
}

impl VlcLogger for EarlyLogger {
    fn log(&self, log_type: VlcLogType, item: &VlcLogItem, message: &str) {
        self.push_entry(EarlyLogEntry {
            log_type,
            meta: item.clone(),
            msg: Some(message.to_string()),
        });
    }

    fn destroy(&self) {
        if !self.destroyed.swap(true, Ordering::AcqRel) {
            self.drain_to_sink();
        }
    }

    fn kind(&self) -> &'static str {
        "early"
    }
}

impl Drop for EarlyLogger {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// Switchable message log (`struct vlc_logger_switch`).
///
/// Allows live redirection of log output; replacing the backend waits for any
/// concurrent readers (via `RwLock` synchronization) and then destroys the old
/// backend outside the lock so `EarlyLogger` drains cleanly into the new backend.
pub struct SwitchLogger {
    backend: RwLock<Arc<dyn VlcLogger>>,
    closed: AtomicBool,
}

impl SwitchLogger {
    /// Creates a new `SwitchLogger` initially backed by `DiscardLogger` (`vlc_LogSwitchCreate`).
    pub fn create() -> Arc<Self> {
        Arc::new(Self {
            backend: RwLock::new(DiscardLogger::shared()),
            closed: AtomicBool::new(false),
        })
    }

    /// Atomically swaps the backend to `new_logger` (or `DiscardLogger` if `None`),
    /// synchronizes with active readers, and destroys the previous backend (`vlc_LogSwitch`).
    pub fn switch_to(&self, new_logger: Option<Arc<dyn VlcLogger>>) {
        let replacement: Arc<dyn VlcLogger> =
            new_logger.unwrap_or_else(|| DiscardLogger::shared() as Arc<dyn VlcLogger>);
        let old_logger = {
            let mut guard = match self.backend.write() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            std::mem::replace(&mut *guard, replacement)
        };
        // Write lock released here (equivalent to RCU synchronize + unlock before destroy),
        // allowing `EarlyLogger::destroy` to log back through `self` without deadlock.
        old_logger.destroy();
    }

    /// Returns the kind name of the currently active backend.
    pub fn backend_kind(&self) -> &'static str {
        let guard = match self.backend.read() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.kind()
    }

    /// Closes the switch logger by redirecting to `DiscardLogger` (`vlc_LogSwitchClose`).
    pub fn close(&self) {
        if !self.closed.swap(true, Ordering::AcqRel) {
            self.switch_to(None);
        }
    }
}

impl VlcLogger for SwitchLogger {
    fn log(&self, log_type: VlcLogType, item: &VlcLogItem, message: &str) {
        let guard = match self.backend.read() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.log(log_type, item, message);
    }

    fn destroy(&self) {
        self.close();
    }

    fn kind(&self) -> &'static str {
        "switch"
    }
}

impl Drop for SwitchLogger {
    fn drop(&mut self) {
        self.close();
    }
}

/// Module-based message log (`struct vlc_logger_module`).
pub struct ModuleLogger {
    module_name: String,
    inner: Arc<dyn VlcLogger>,
    destroyed: AtomicBool,
}

impl ModuleLogger {
    /// Creates a `ModuleLogger` wrapping a loaded module logger backend (`vlc_LogModuleCreate`).
    pub fn create(module_name: impl Into<String>, inner: Arc<dyn VlcLogger>) -> Arc<Self> {
        Arc::new(Self {
            module_name: module_name.into(),
            inner,
            destroyed: AtomicBool::new(false),
        })
    }

    /// Returns the name of the backing logger module.
    pub fn module_name(&self) -> &str {
        &self.module_name
    }
}

impl VlcLogger for ModuleLogger {
    fn log(&self, log_type: VlcLogType, item: &VlcLogItem, message: &str) {
        self.inner.log(log_type, item, message);
    }

    fn destroy(&self) {
        if !self.destroyed.swap(true, Ordering::AcqRel) {
            self.inner.destroy();
        }
    }

    fn kind(&self) -> &'static str {
        "module"
    }
}

impl Drop for ModuleLogger {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// Message log with an injected `"header"` (`struct vlc_logger_header`).
pub struct HeaderLogger {
    parent: Arc<dyn VlcLogger>,
    header: String,
}

impl HeaderLogger {
    /// Creates a prefixed message log (`vlc_LogHeaderCreate`).
    /// Returns `None` if `parent` is `None`.
    pub fn create(parent: Option<Arc<dyn VlcLogger>>, header: impl Into<String>) -> Option<Arc<Self>> {
        let parent = parent?;
        Some(Arc::new(Self {
            parent,
            header: header.into(),
        }))
    }

    /// Returns the configured header prefix string.
    pub fn header(&self) -> &str {
        &self.header
    }
}

impl VlcLogger for HeaderLogger {
    fn log(&self, log_type: VlcLogType, item: &VlcLogItem, message: &str) {
        let hitem = item.with_header(self.header.as_str());
        self.parent.log(log_type, &hitem, message);
    }

    fn destroy(&self) {
        // Matches upstream `header_ops = { vlc_vaLogHeader, free }`: frees header only,
        // never destroys `parent`.
    }

    fn kind(&self) -> &'static str {
        "header"
    }
}

/// Convenience function matching `vlc_LogHeaderCreate`.
pub fn vlc_log_header_create(
    parent: Option<Arc<dyn VlcLogger>>,
    header: &str,
) -> Option<Arc<dyn VlcLogger>> {
    HeaderLogger::create(parent, header).map(|h| h as Arc<dyn VlcLogger>)
}

/// External custom log callback wrapper (`struct vlc_logger_external`).
pub struct ExternalLogger<F, D>
where
    F: Fn(VlcLogType, &VlcLogItem, &str) + Send + Sync,
    D: Fn() + Send + Sync,
{
    log_fn: F,
    destroy_fn: Option<D>,
    destroyed: AtomicBool,
}

impl<F, D> ExternalLogger<F, D>
where
    F: Fn(VlcLogType, &VlcLogItem, &str) + Send + Sync,
    D: Fn() + Send + Sync,
{
    /// Creates an external callback logger (`vlc_LogExternalCreate`).
    pub fn create(log_fn: F, destroy_fn: Option<D>) -> Arc<Self> {
        Arc::new(Self {
            log_fn,
            destroy_fn,
            destroyed: AtomicBool::new(false),
        })
    }
}

impl<F, D> VlcLogger for ExternalLogger<F, D>
where
    F: Fn(VlcLogType, &VlcLogItem, &str) + Send + Sync,
    D: Fn() + Send + Sync,
{
    fn log(&self, log_type: VlcLogType, item: &VlcLogItem, message: &str) {
        (self.log_fn)(log_type, item, message);
    }

    fn destroy(&self) {
        if !self.destroyed.swap(true, Ordering::AcqRel) {
            if let Some(ref d) = self.destroy_fn {
                d();
            }
        }
    }

    fn kind(&self) -> &'static str {
        "external"
    }
}

impl<F, D> Drop for ExternalLogger<F, D>
where
    F: Fn(VlcLogType, &VlcLogItem, &str) + Send + Sync,
    D: Fn() + Send + Sync,
{
    fn drop(&mut self) {
        self.destroy();
    }
}

/// Per-instance logging controller representing `libvlc_int_t`'s logger handle.
pub struct VlcLogInstance {
    object_id: usize,
    logger: Arc<SwitchLogger>,
    build_info: VlcBuildInfo,
}

impl VlcLogInstance {
    /// Returns a shared handle to the instance's `SwitchLogger`.
    pub fn logger(&self) -> Arc<SwitchLogger> {
        Arc::clone(&self.logger)
    }

    /// Returns a trait-object reference to the instance's logger.
    pub fn as_logger(&self) -> &dyn VlcLogger {
        self.logger.as_ref()
    }

    /// Returns the instance's object identifier.
    pub const fn object_id(&self) -> usize {
        self.object_id
    }

    /// Returns the currently active backend kind on the underlying `SwitchLogger`.
    pub fn backend_kind(&self) -> &'static str {
        self.logger.backend_kind()
    }
}

impl Drop for VlcLogInstance {
    fn drop(&mut self) {
        self.logger.close();
    }
}

/// Performs preinitialization of the messages logging subsystem (`vlc_LogPreinit`).
///
/// Early log messages are latched in memory until `vlc_log_init()` or
/// `vlc_log_set()` switches to a real backend.
pub fn vlc_log_preinit(object_id: usize, build_info: Option<VlcBuildInfo>) -> VlcLogInstance {
    let info = build_info.unwrap_or_default();
    let switch = SwitchLogger::create();
    let weak_switch: Weak<dyn VlcLogger> = Arc::downgrade(&switch) as Weak<dyn VlcLogger>;
    let early: Arc<dyn VlcLogger> = EarlyLogger::open_weak(weak_switch);
    switch.switch_to(Some(early));
    vlc_log_spam(switch.as_ref(), object_id, &info);

    VlcLogInstance {
        object_id,
        logger: switch,
        build_info: info,
    }
}

/// Initializes the messages logging subsystem and drains early messages to the
/// configured module logger (`vlc_LogInit`).
pub fn vlc_log_init(
    instance: &VlcLogInstance,
    module_logger: Option<Arc<ModuleLogger>>,
) {
    let target: Arc<dyn VlcLogger> = match module_logger {
        Some(m) => m,
        None => DiscardLogger::shared(),
    };
    instance.logger.switch_to(Some(target));
}

/// Replaces the instance's message logging callback (`vlc_LogSet`).
///
/// Passing `None` clears the logger back to `DiscardLogger`. Emits `vlc_log_spam`
/// after switching, matching upstream `messages.c`.
pub fn vlc_log_set(instance: &VlcLogInstance, external: Option<Arc<dyn VlcLogger>>) {
    let target: Arc<dyn VlcLogger> =
        external.unwrap_or_else(|| DiscardLogger::shared() as Arc<dyn VlcLogger>);
    instance.logger.switch_to(Some(target));
    vlc_log_spam(instance.logger.as_ref(), instance.object_id, &instance.build_info);
}

/// Destroys a message log (`vlc_LogDestroy`).
pub fn vlc_log_destroy(logger: &dyn VlcLogger) {
    logger.destroy();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[derive(Default)]
    struct RecordingLogger {
        records: Mutex<Vec<(VlcLogType, VlcLogItem, String)>>,
        destroy_count: AtomicUsize,
    }

    impl RecordingLogger {
        fn snapshot(&self) -> Vec<(VlcLogType, VlcLogItem, String)> {
            self.records.lock().expect("lock").clone()
        }
    }

    impl VlcLogger for RecordingLogger {
        fn log(&self, log_type: VlcLogType, item: &VlcLogItem, message: &str) {
            self.records
                .lock()
                .expect("lock")
                .push((log_type, item.clone(), message.to_string()));
        }

        fn destroy(&self) {
            self.destroy_count.fetch_add(1, Ordering::SeqCst);
        }

        fn kind(&self) -> &'static str {
            "recording"
        }
    }

    #[test]
    fn log_types_and_win32_debug_formatting() {
        assert_eq!(VlcLogType::from_raw(VLC_MSG_INFO), Some(VlcLogType::Info));
        assert_eq!(VlcLogType::from_raw(VLC_MSG_ERR), Some(VlcLogType::Err));
        assert_eq!(VlcLogType::from_raw(VLC_MSG_WARN), Some(VlcLogType::Warn));
        assert_eq!(VlcLogType::from_raw(VLC_MSG_DBG), Some(VlcLogType::Dbg));
        assert_eq!(VlcLogType::from_raw(99), None);
        assert!(VlcLogType::try_from_raw(-1).is_err());

        let item = VlcLogItem::new(7, "decoder", "modules/codec/avcodec/video.c", None, 10, None);
        assert_eq!(item.module, "video");
        assert_eq!(
            format_win32_debug_output(VlcLogType::Warn, &item, "pts jump"),
            "video decoder warning: pts jump\n"
        );
        assert_eq!(
            format_win32_debug_output(VlcLogType::Err, &item, "boom\n"),
            "video decoder error: boom\n"
        );
        // Upstream checks `msg_len > 1 && msg[msg_len - 1] == '\n'`.
        assert_eq!(
            format_win32_debug_output(VlcLogType::Info, &item, "\n"),
            "video decoder: \n\n"
        );
    }

    #[test]
    fn module_basename_extraction_and_vlc_log_fields() {
        assert_eq!(extract_module_name("src/misc/messages.c"), "messages");
        assert_eq!(extract_module_name("mp4.c"), "mp4");
        assert_eq!(extract_module_name("dir/no_ext"), "no_ext");
        assert_eq!(extract_module_name("plain"), "plain");

        let rec = Arc::new(RecordingLogger::default());
        vlc_log(
            Some(rec.as_ref()),
            42,
            VlcLogType::Info,
            "demux",
            "modules/demux/mkv/mkv.cpp",
            Some("mkv.cpp"),
            128,
            Some("Open"),
            "matroska ready",
        );

        let entries = rec.snapshot();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, VlcLogType::Info);
        assert_eq!(entries[0].1.object_id, 42);
        assert_eq!(entries[0].1.object_type, "demux");
        assert_eq!(entries[0].1.module, "mkv");
        assert_eq!(entries[0].1.file.as_deref(), Some("mkv.cpp"));
        assert_eq!(entries[0].1.line, 128);
        assert_eq!(entries[0].1.func.as_deref(), Some("Open"));
        assert!(entries[0].1.tid > 0);
        assert_eq!(entries[0].2, "matroska ready");
    }

    #[test]
    fn preinit_latches_and_init_drains_in_fifo_order() {
        let info = VlcBuildInfo {
            version_message: "4.0-test".into(),
            copyright_message: "Copyright VideoLAN".into(),
            changeset: "abc123".into(),
            configure_line: "--enable-rust".into(),
        };
        let instance = vlc_log_preinit(100, Some(info));
        assert_eq!(instance.backend_kind(), "early");

        vlc_log(
            Some(instance.as_logger()),
            100,
            VlcLogType::Warn,
            "libvlc",
            "core.c",
            None,
            1,
            None,
            "early warning",
        );

        let rec = Arc::new(RecordingLogger::default());
        assert_eq!(rec.snapshot().len(), 0);

        let module_logger = ModuleLogger::create("console", rec.clone());
        vlc_log_init(&instance, Some(module_logger));
        assert_eq!(instance.backend_kind(), "module");

        let drained = rec.snapshot();
        // 4 vlc_LogSpam lines + 1 early warning.
        assert_eq!(drained.len(), 5);
        assert_eq!(drained[0].2, "VLC media player - 4.0-test");
        assert_eq!(drained[1].2, "Copyright VideoLAN");
        assert_eq!(drained[2].2, "revision abc123");
        assert_eq!(drained[3].2, "configured with --enable-rust");
        assert_eq!(drained[4].0, VlcLogType::Warn);
        assert_eq!(drained[4].2, "early warning");

        // Clearing via vlc_log_set(..., None) destroys old module logger and discards future logs.
        vlc_log_set(&instance, None);
        assert_eq!(instance.backend_kind(), "discard");
        assert_eq!(rec.destroy_count.load(Ordering::SeqCst), 1);

        vlc_log(
            Some(instance.as_logger()),
            100,
            VlcLogType::Err,
            "libvlc",
            "core.c",
            None,
            2,
            None,
            "ignored",
        );
        assert_eq!(rec.snapshot().len(), 5);
    }

    #[test]
    fn header_and_external_loggers_and_lost_early_message() {
        let rec = Arc::new(RecordingLogger::default());
        let header_logger = vlc_log_header_create(Some(rec.clone()), "[vlm-ch1]")
            .expect("header logger created");
        assert!(vlc_log_header_create(None, "[none]").is_none());

        let base_item = VlcLogItem::new(9, "vlm", "vlm.c", None, 55, Some("Run"));
        vlc_log_callback(Some(header_logger.as_ref()), VlcLogType::Info, &base_item, "started");
        vlc_log_destroy(header_logger.as_ref());

        // HeaderLogger::destroy must NOT destroy its parent.
        assert_eq!(rec.destroy_count.load(Ordering::SeqCst), 0);
        let items = rec.snapshot();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].1.header.as_deref(), Some("[vlm-ch1]"));
        assert_eq!(items[0].2, "started");

        // Test lost-message fallback in EarlyLogger + ExternalLogger destroy hook.
        let destroyed = Arc::new(AtomicBool::new(false));
        let destroyed_flag = Arc::clone(&destroyed);
        let captured = Arc::new(Mutex::new(Vec::<String>::new()));
        let captured_ref = Arc::clone(&captured);

        let ext = ExternalLogger::create(
            move |_ty, _item, msg| {
                captured_ref.lock().expect("lock").push(msg.to_string());
            },
            Some(move || {
                destroyed_flag.store(true, Ordering::SeqCst);
            }),
        );

        let early = EarlyLogger::open(ext.clone());
        early.push_entry(EarlyLogEntry {
            log_type: VlcLogType::Err,
            meta: base_item,
            msg: None,
        });
        assert_eq!(early.pending_count(), 1);
        early.destroy();
        assert_eq!(early.pending_count(), 0);
        assert_eq!(captured.lock().expect("lock").as_slice(), &["message lost"]);

        vlc_log_destroy(ext.as_ref());
        assert!(destroyed.load(Ordering::SeqCst));
    }
}
