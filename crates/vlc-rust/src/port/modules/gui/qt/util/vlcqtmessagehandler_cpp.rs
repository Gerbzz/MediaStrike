//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/vlcqtmessagehandler.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/util/vlcqtmessagehandler.cpp` (and companion `vlcqtmessagehandler.hpp`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! Installs and manages a Qt message handler that routes QML/JS/VLC Qt logs
//! into VLC's object logging subsystem while forwarding uncaptured Qt category
//! logs to the previously installed Qt default message handler.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, Mutex};

use crate::prelude::*;

/// Upstream VLC module name used by `vlc_object_Log` in `modules/gui/qt`.
pub const VLC_MODULE_NAME: &str = "qt";

/// Upstream `qSetMessagePattern` format configured by `setupVlcQtMessageHandler`.
pub const MESSAGE_PATTERN: &str = "[qt] (%{category}) %{message}";

/// Upstream `QLoggingCategory::setFilterRules` string when `qt-verbose` is enabled.
pub const FILTER_RULES_VERBOSE: &str =
    "*=true\nqt.*.debug=false\nqt.rhi.general=true\nqt.widgets.painting=false\n";

/// Upstream `QLoggingCategory::setFilterRules` string when `qt-verbose` is disabled.
pub const FILTER_RULES_DEFAULT: &str = "qt.rhi.general=true\n";

/// VLC variable name controlling verbose Qt message forwarding.
pub const VAR_QT_VERBOSE: &str = "qt-verbose";

/// Qt categories always routed to VLC logging regardless of `qt-verbose`.
pub const ALWAYS_LOGGED_CATEGORIES: [&str; 4] = ["default", "qml", "js", "qt.rhi.general"];

/// Upstream `VLC_MSG_INFO` constant.
pub const VLC_MSG_INFO: i32 = 0;
/// Upstream `VLC_MSG_ERR` constant.
pub const VLC_MSG_ERR: i32 = 1;
/// Upstream `VLC_MSG_WARN` constant.
pub const VLC_MSG_WARN: i32 = 2;
/// Upstream `VLC_MSG_DBG` constant.
pub const VLC_MSG_DBG: i32 = 3;

/// VLC log severity levels (`enum vlc_log_type` in `vlc_messages.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcLogLevel {
    Info = VLC_MSG_INFO,
    Err = VLC_MSG_ERR,
    Warn = VLC_MSG_WARN,
    #[default]
    Dbg = VLC_MSG_DBG,
}

impl VlcLogLevel {
    /// Returns the numeric `VLC_MSG_*` constant.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Qt message severity levels (`QtMsgType` in `<QtGlobal>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtMsgType {
    Debug,
    Warning,
    Critical,
    Fatal,
    Info,
    Other(i32),
}

/// Maps `QtMsgType` to VLC's `VLC_MSG_*` level matching `vlcQtMessageHandler`.
pub const fn qt_msg_type_to_vlc_log_level(msg_type: QtMsgType) -> VlcLogLevel {
    match msg_type {
        QtMsgType::Debug => VlcLogLevel::Dbg,
        QtMsgType::Warning => VlcLogLevel::Warn,
        QtMsgType::Critical | QtMsgType::Fatal => VlcLogLevel::Err,
        QtMsgType::Info => VlcLogLevel::Info,
        QtMsgType::Other(_) => VlcLogLevel::Dbg,
    }
}

/// Pure-Rust representation of Qt's `QMessageLogContext`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QMessageLogContext {
    pub version: i32,
    pub line: i32,
    pub file: Option<String>,
    pub function: Option<String>,
    pub category: Option<String>,
}

impl Default for QMessageLogContext {
    fn default() -> Self {
        Self {
            version: 2,
            line: 0,
            file: None,
            function: None,
            category: Some("default".to_owned()),
        }
    }
}

impl QMessageLogContext {
    /// Creates a new `QMessageLogContext` with the given metadata.
    pub fn new(
        file: Option<impl Into<String>>,
        line: i32,
        function: Option<impl Into<String>>,
        category: Option<impl Into<String>>,
    ) -> Self {
        Self {
            version: 2,
            line,
            file: file.map(Into::into),
            function: function.map(Into::into),
            category: category.map(Into::into),
        }
    }
}

/// Recorded VLC log entry emitted via `vlc_object_Log`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogEntry {
    pub level: VlcLogLevel,
    pub module: String,
    pub file: String,
    pub line: i32,
    pub function: String,
    pub message: String,
}

/// Minimal pure-Rust representation of `vlc_object_t` for variable lookup and logging.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcObject {
    pub name: String,
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<VlcLogEntry>,
}

impl VlcObject {
    /// Creates a named `VlcObject`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            vars: HashMap::new(),
            logs: Vec::new(),
        }
    }

    /// Sets a typed VLC variable on this object.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Mirrors `var_InheritBool(p_intf, name)`.
    pub fn var_inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => *v,
            Some(VlcValue::Int(v)) => *v != 0,
            _ => false,
        }
    }

    /// Mirrors `vlc_object_Log(...)`.
    pub fn log(
        &mut self,
        level: VlcLogLevel,
        module: impl Into<String>,
        file: impl Into<String>,
        line: i32,
        function: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.logs.push(VlcLogEntry {
            level,
            module: module.into(),
            file: file.into(),
            line,
            function: function.into(),
            message: message.into(),
        });
    }
}

/// Callback type mirroring Qt's `QtMessageHandler`.
pub type QtMessageHandler = Arc<dyn Fn(QtMsgType, &QMessageLogContext, &str) + Send + Sync>;

/// Indicates where `vlcQtMessageHandler` routed a message.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DispatchTarget {
    VlcLog(VlcLogLevel),
    DefaultHandler,
    DroppedNoDefaultHandler,
}

/// Single parsed entry from `QLoggingCategory::setFilterRules`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FilterRule {
    pub category_pattern: String,
    pub msg_type: Option<QtMsgType>,
    pub enabled: bool,
}

/// Parses Qt's newline/semicolon-separated `QLoggingCategory` filter rules.
pub fn parse_filter_rules(rules: &str) -> Vec<FilterRule> {
    let mut parsed = Vec::new();
    for raw_line in rules.split(['\n', ';']) {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((lhs, rhs)) = line.split_once('=') else {
            continue;
        };
        let lhs = lhs.trim();
        let enabled = match rhs.trim() {
            "true" => true,
            "false" => false,
            _ => continue,
        };
        let (category_pattern, msg_type) = if let Some(prefix) = lhs.strip_suffix(".debug") {
            (prefix.to_owned(), Some(QtMsgType::Debug))
        } else if let Some(prefix) = lhs.strip_suffix(".info") {
            (prefix.to_owned(), Some(QtMsgType::Info))
        } else if let Some(prefix) = lhs.strip_suffix(".warning") {
            (prefix.to_owned(), Some(QtMsgType::Warning))
        } else if let Some(prefix) = lhs.strip_suffix(".critical") {
            (prefix.to_owned(), Some(QtMsgType::Critical))
        } else {
            (lhs.to_owned(), None)
        };
        parsed.push(FilterRule {
            category_pattern,
            msg_type,
            enabled,
        });
    }
    parsed
}

fn wildcard_matches(pattern: &str, text: &str) -> bool {
    if pattern == "*" {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        if !prefix.contains('*') {
            return text.starts_with(prefix);
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti = 0usize;

    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            pi += 1;
            star_ti = ti;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Evaluates whether `category` at `msg_type` is enabled under Qt filter rules.
///
/// Matches Qt's semantics: rules are checked in order and the last matching rule wins;
/// if no rule matches, `default_enabled` is returned.
pub fn is_category_enabled(
    rules: &[FilterRule],
    category: &str,
    msg_type: QtMsgType,
    default_enabled: bool,
) -> bool {
    let mut enabled = default_enabled;
    for rule in rules {
        if let Some(rule_type) = rule.msg_type {
            if rule_type != msg_type {
                continue;
            }
        }
        if wildcard_matches(&rule.category_pattern, category) {
            enabled = rule.enabled;
        }
    }
    enabled
}

/// Formats a message using Qt's message pattern tokens (e.g. `MESSAGE_PATTERN`).
pub fn format_with_message_pattern(
    pattern: &str,
    msg_type: QtMsgType,
    context: &QMessageLogContext,
    msg: &str,
) -> String {
    let type_str = match msg_type {
        QtMsgType::Debug => "debug",
        QtMsgType::Warning => "warning",
        QtMsgType::Critical => "critical",
        QtMsgType::Fatal => "fatal",
        QtMsgType::Info => "info",
        QtMsgType::Other(_) => "unknown",
    };
    let category = context.category.as_deref().unwrap_or("default");
    let file = context.file.as_deref().unwrap_or("");
    let function = context.function.as_deref().unwrap_or("");
    let line_str = context.line.to_string();

    pattern
        .replace("%{type}", type_str)
        .replace("%{category}", category)
        .replace("%{message}", msg)
        .replace("%{file}", file)
        .replace("%{line}", &line_str)
        .replace("%{function}", function)
}

/// Evaluates the upstream category routing predicate in `vlcQtMessageHandler`.
pub fn should_route_to_vlc(log_qt_messages: bool, category: Option<&str>) -> bool {
    log_qt_messages
        || matches!(
            category,
            Some(cat) if ALWAYS_LOGGED_CATEGORIES.contains(&cat)
        )
}

/// Encapsulates the state of `g_intf`, `g_logQtMessages`, and `g_defaultMessageHandler`.
#[derive(Clone)]
pub struct VlcQtMessageHandlerRuntime {
    intf: Option<Arc<Mutex<VlcObject>>>,
    log_qt_messages: bool,
    default_message_handler: Option<QtMessageHandler>,
    installed_handler: Option<QtMessageHandler>,
    message_pattern: String,
    filter_rules: String,
    module_name: String,
}

impl Default for VlcQtMessageHandlerRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcQtMessageHandlerRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcQtMessageHandlerRuntime")
            .field("has_intf", &self.intf.is_some())
            .field("log_qt_messages", &self.log_qt_messages)
            .field(
                "has_default_message_handler",
                &self.default_message_handler.is_some(),
            )
            .field("has_installed_handler", &self.installed_handler.is_some())
            .field("message_pattern", &self.message_pattern)
            .field("filter_rules", &self.filter_rules)
            .field("module_name", &self.module_name)
            .finish()
    }
}

impl VlcQtMessageHandlerRuntime {
    /// Creates an uninitialized runtime with no active interface or installed handler.
    pub fn new() -> Self {
        Self {
            intf: None,
            log_qt_messages: false,
            default_message_handler: None,
            installed_handler: None,
            message_pattern: String::new(),
            filter_rules: String::new(),
            module_name: VLC_MODULE_NAME.to_owned(),
        }
    }

    /// Creates a runtime pre-seeded with a fallback Qt default message handler.
    pub fn with_default_handler(handler: QtMessageHandler) -> Self {
        let mut rt = Self::new();
        rt.installed_handler = Some(handler);
        rt
    }

    /// Returns whether a VLC interface object is currently registered.
    pub fn is_active(&self) -> bool {
        self.intf.is_some()
    }

    /// Returns whether `qt-verbose` forwarding is active.
    pub fn log_qt_messages(&self) -> bool {
        self.log_qt_messages
    }

    /// Returns the currently configured Qt message pattern.
    pub fn message_pattern(&self) -> &str {
        &self.message_pattern
    }

    /// Returns the currently configured `QLoggingCategory` filter rules string.
    pub fn filter_rules(&self) -> &str {
        &self.filter_rules
    }

    /// Mirrors `qInstallMessageHandler`: installs `handler` and returns the previous one.
    pub fn install_message_handler(
        &mut self,
        handler: Option<QtMessageHandler>,
    ) -> Option<QtMessageHandler> {
        std::mem::replace(&mut self.installed_handler, handler)
    }

    /// Mirrors `qSetMessagePattern`.
    pub fn set_message_pattern(&mut self, pattern: impl Into<String>) {
        self.message_pattern = pattern.into();
    }

    /// Mirrors `QLoggingCategory::setFilterRules`.
    pub fn set_filter_rules(&mut self, rules: impl Into<String>) {
        self.filter_rules = rules.into();
    }

    /// Mirrors `setupVlcQtMessageHandler(vlc_object_t* p_intf)` with fallible error reporting.
    pub fn try_setup(&mut self, intf: Arc<Mutex<VlcObject>>) -> VlcResult<()> {
        if self.intf.is_some() {
            return Err(VlcError::InvalidArg(
                "VlcQtMessageHandler is already initialized".to_owned(),
            ));
        }

        let log_qt_messages = {
            let guard = intf
                .lock()
                .map_err(|_| VlcError::Generic("intf mutex poisoned".to_owned()))?;
            guard.var_inherit_bool(VAR_QT_VERBOSE)
        };

        self.intf = Some(intf);
        self.log_qt_messages = log_qt_messages;
        self.default_message_handler = self.installed_handler.take();
        self.set_message_pattern(MESSAGE_PATTERN);

        let filter_rules = if self.log_qt_messages {
            FILTER_RULES_VERBOSE
        } else {
            FILTER_RULES_DEFAULT
        };
        self.set_filter_rules(filter_rules);

        Ok(())
    }

    /// Mirrors `cleanupVlcQtMessageHandler()` with fallible error reporting.
    pub fn try_cleanup(&mut self) -> VlcResult<()> {
        if self.intf.is_none() {
            return Err(VlcError::NoObj);
        }

        self.installed_handler = None;
        self.default_message_handler = None;
        self.intf = None;
        self.log_qt_messages = false;
        Ok(())
    }

    /// Mirrors `vlcQtMessageHandler(QtMsgType, const QMessageLogContext&, const QString&)`.
    pub fn handle_message(
        &self,
        msg_type: QtMsgType,
        context: &QMessageLogContext,
        msg: &str,
    ) -> DispatchTarget {
        if should_route_to_vlc(self.log_qt_messages, context.category.as_deref()) {
            let vlc_log_level = qt_msg_type_to_vlc_log_level(msg_type);
            let file = context.file.as_deref().unwrap_or("");
            let function = context.function.as_deref().unwrap_or("");
            let category = context.category.as_deref().unwrap_or("");
            let formatted = format!("({category}) {msg}");

            if let Some(intf) = &self.intf {
                if let Ok(mut guard) = intf.lock() {
                    guard.log(
                        vlc_log_level,
                        self.module_name.as_str(),
                        file,
                        context.line,
                        function,
                        formatted,
                    );
                }
            }
            DispatchTarget::VlcLog(vlc_log_level)
        } else if let Some(default_handler) = &self.default_message_handler {
            default_handler(msg_type, context, msg);
            DispatchTarget::DefaultHandler
        } else {
            DispatchTarget::DroppedNoDefaultHandler
        }
    }
}

static GLOBAL_RUNTIME: LazyLock<Mutex<VlcQtMessageHandlerRuntime>> =
    LazyLock::new(|| Mutex::new(VlcQtMessageHandlerRuntime::new()));

/// Installs a fallback Qt message handler on the global runtime (mirrors `qInstallMessageHandler`).
pub fn q_install_message_handler(handler: Option<QtMessageHandler>) -> Option<QtMessageHandler> {
    let mut guard = GLOBAL_RUNTIME
        .lock()
        .expect("global Qt message handler mutex poisoned");
    guard.install_message_handler(handler)
}

/// Fallible version of `setup_vlc_qt_message_handler`.
pub fn try_setup_vlc_qt_message_handler(p_intf: Arc<Mutex<VlcObject>>) -> VlcResult<()> {
    let mut guard = GLOBAL_RUNTIME
        .lock()
        .map_err(|_| VlcError::Generic("global Qt message handler mutex poisoned".to_owned()))?;
    guard.try_setup(p_intf)?;

    let handler: QtMessageHandler = Arc::new(|msg_type, context, msg| {
        let _ = vlc_qt_message_handler(msg_type, context, msg);
    });
    guard.installed_handler = Some(handler);
    Ok(())
}

/// Fallible version of `cleanup_vlc_qt_message_handler`.
pub fn try_cleanup_vlc_qt_message_handler() -> VlcResult<()> {
    let mut guard = GLOBAL_RUNTIME
        .lock()
        .map_err(|_| VlcError::Generic("global Qt message handler mutex poisoned".to_owned()))?;
    guard.try_cleanup()
}

/// Exact port of `setupVlcQtMessageHandler(vlc_object_t* p_intf)`.
///
/// Panics if already initialized, matching upstream `assert(g_intf == nullptr)`.
pub fn setup_vlc_qt_message_handler(p_intf: Arc<Mutex<VlcObject>>) {
    try_setup_vlc_qt_message_handler(p_intf)
        .expect("setupVlcQtMessageHandler called while already initialized");
}

/// Exact port of `cleanupVlcQtMessageHandler()`.
///
/// Panics if not initialized, matching upstream `assert(g_intf != nullptr)`.
pub fn cleanup_vlc_qt_message_handler() {
    try_cleanup_vlc_qt_message_handler()
        .expect("cleanupVlcQtMessageHandler called when not initialized");
}

/// Exact port of `vlcQtMessageHandler(QtMsgType, const QMessageLogContext&, const QString&)`.
pub fn vlc_qt_message_handler(
    msg_type: QtMsgType,
    context: &QMessageLogContext,
    msg: &str,
) -> DispatchTarget {
    let (intf, log_qt_messages, default_handler, module_name) = {
        let guard = GLOBAL_RUNTIME
            .lock()
            .expect("global Qt message handler mutex poisoned");
        (
            guard.intf.clone(),
            guard.log_qt_messages,
            guard.default_message_handler.clone(),
            guard.module_name.clone(),
        )
    };

    if should_route_to_vlc(log_qt_messages, context.category.as_deref()) {
        let vlc_log_level = qt_msg_type_to_vlc_log_level(msg_type);
        let file = context.file.as_deref().unwrap_or("");
        let function = context.function.as_deref().unwrap_or("");
        let category = context.category.as_deref().unwrap_or("");
        let formatted = format!("({category}) {msg}");

        if let Some(intf_arc) = intf {
            if let Ok(mut guard) = intf_arc.lock() {
                guard.log(
                    vlc_log_level,
                    module_name,
                    file,
                    context.line,
                    function,
                    formatted,
                );
            }
        }
        DispatchTarget::VlcLog(vlc_log_level)
    } else if let Some(handler) = default_handler {
        handler(msg_type, context, msg);
        DispatchTarget::DefaultHandler
    } else {
        DispatchTarget::DroppedNoDefaultHandler
    }
}

/// Returns a snapshot of `(is_active, log_qt_messages, message_pattern, filter_rules)`
/// from the global runtime.
pub fn global_handler_snapshot() -> (bool, bool, String, String) {
    let guard = GLOBAL_RUNTIME
        .lock()
        .expect("global Qt message handler mutex poisoned");
    (
        guard.is_active(),
        guard.log_qt_messages(),
        guard.message_pattern().to_owned(),
        guard.filter_rules().to_owned(),
    )
}

/// RAII guard mirroring `VlcQtMessageHandlerRegisterer` from `vlcqtmessagehandler.hpp`.
#[derive(Debug, Default)]
pub struct VlcQtMessageHandlerRegisterer;

impl VlcQtMessageHandlerRegisterer {
    /// Registers the global Qt message handler for `p_intf`.
    pub fn new(p_intf: Arc<Mutex<VlcObject>>) -> Self {
        setup_vlc_qt_message_handler(p_intf);
        Self
    }
}

impl Drop for VlcQtMessageHandlerRegisterer {
    fn drop(&mut self) {
        let _ = try_cleanup_vlc_qt_message_handler();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_qt_msg_type_to_vlc_log_level_mapping() {
        assert_eq!(
            qt_msg_type_to_vlc_log_level(QtMsgType::Debug),
            VlcLogLevel::Dbg
        );
        assert_eq!(
            qt_msg_type_to_vlc_log_level(QtMsgType::Warning),
            VlcLogLevel::Warn
        );
        assert_eq!(
            qt_msg_type_to_vlc_log_level(QtMsgType::Critical),
            VlcLogLevel::Err
        );
        assert_eq!(
            qt_msg_type_to_vlc_log_level(QtMsgType::Fatal),
            VlcLogLevel::Err
        );
        assert_eq!(
            qt_msg_type_to_vlc_log_level(QtMsgType::Info),
            VlcLogLevel::Info
        );
        assert_eq!(
            qt_msg_type_to_vlc_log_level(QtMsgType::Other(99)),
            VlcLogLevel::Dbg
        );
    }

    #[test]
    fn test_non_verbose_setup_and_category_routing() {
        let forwarded: Arc<Mutex<Vec<(QtMsgType, Option<String>, String)>>> =
            Arc::new(Mutex::new(Vec::new()));
        let forwarded_clone = Arc::clone(&forwarded);
        let default_handler: QtMessageHandler = Arc::new(move |msg_type, ctx, msg| {
            forwarded_clone
                .lock()
                .expect("forwarded mutex poisoned")
                .push((msg_type, ctx.category.clone(), msg.to_owned()));
        });

        let mut rt = VlcQtMessageHandlerRuntime::with_default_handler(default_handler);
        let intf = Arc::new(Mutex::new(VlcObject::new("qt-intf")));
        rt.try_setup(Arc::clone(&intf)).expect("setup should succeed");

        assert!(rt.is_active());
        assert!(!rt.log_qt_messages());
        assert_eq!(rt.message_pattern(), MESSAGE_PATTERN);
        assert_eq!(rt.filter_rules(), FILTER_RULES_DEFAULT);

        let qml_ctx = QMessageLogContext::new(Some("Main.qml"), 42, Some("onClicked"), Some("qml"));
        let target = rt.handle_message(QtMsgType::Warning, &qml_ctx, "button warning");
        assert_eq!(target, DispatchTarget::VlcLog(VlcLogLevel::Warn));

        let rhi_ctx = QMessageLogContext::new(None::<&str>, 0, None::<&str>, Some("qt.rhi.general"));
        let target = rt.handle_message(QtMsgType::Info, &rhi_ctx, "rhi backend");
        assert_eq!(target, DispatchTarget::VlcLog(VlcLogLevel::Info));

        let qt_ctx =
            QMessageLogContext::new(Some("qwidget.cpp"), 10, Some("paint"), Some("qt.widgets.painting"));
        let target = rt.handle_message(QtMsgType::Debug, &qt_ctx, "paint frame");
        assert_eq!(target, DispatchTarget::DefaultHandler);

        let intf_guard = intf.lock().expect("intf mutex poisoned");
        assert_eq!(intf_guard.logs.len(), 2);
        assert_eq!(intf_guard.logs[0].module, "qt");
        assert_eq!(intf_guard.logs[0].file, "Main.qml");
        assert_eq!(intf_guard.logs[0].line, 42);
        assert_eq!(intf_guard.logs[0].function, "onClicked");
        assert_eq!(intf_guard.logs[0].message, "(qml) button warning");
        assert_eq!(intf_guard.logs[1].file, "");
        assert_eq!(intf_guard.logs[1].function, "");
        assert_eq!(intf_guard.logs[1].message, "(qt.rhi.general) rhi backend");

        let fwd_guard = forwarded.lock().expect("forwarded mutex poisoned");
        assert_eq!(fwd_guard.len(), 1);
        assert_eq!(fwd_guard[0].1.as_deref(), Some("qt.widgets.painting"));
        assert_eq!(fwd_guard[0].2, "paint frame");
    }

    #[test]
    fn test_verbose_setup_filter_rules_and_all_categories() {
        let mut obj = VlcObject::new("qt-intf");
        obj.set_var(VAR_QT_VERBOSE, VlcValue::Bool(true));
        let intf = Arc::new(Mutex::new(obj));

        let mut rt = VlcQtMessageHandlerRuntime::new();
        rt.try_setup(Arc::clone(&intf)).expect("setup should succeed");

        assert!(rt.log_qt_messages());
        assert_eq!(rt.filter_rules(), FILTER_RULES_VERBOSE);

        let parsed_rules = parse_filter_rules(rt.filter_rules());
        assert!(!is_category_enabled(&parsed_rules, "qt.core.io", QtMsgType::Debug, false));
        assert!(is_category_enabled(&parsed_rules, "qt.core.io", QtMsgType::Warning, false));
        assert!(is_category_enabled(&parsed_rules, "qt.rhi.general", QtMsgType::Debug, false));
        assert!(!is_category_enabled(&parsed_rules, "qt.widgets.painting", QtMsgType::Info, false));

        let custom_ctx = QMessageLogContext::new(Some("foo.cpp"), 7, Some("fn"), Some("qt.core.io"));
        let target = rt.handle_message(QtMsgType::Critical, &custom_ctx, "io failure");
        assert_eq!(target, DispatchTarget::VlcLog(VlcLogLevel::Err));

        let intf_guard = intf.lock().expect("intf mutex poisoned");
        assert_eq!(intf_guard.logs.len(), 1);
        assert_eq!(intf_guard.logs[0].message, "(qt.core.io) io failure");
    }

    #[test]
    fn test_lifecycle_guards_and_pattern_formatting() {
        let mut rt = VlcQtMessageHandlerRuntime::new();
        assert_eq!(rt.try_cleanup(), Err(VlcError::NoObj));

        let intf = Arc::new(Mutex::new(VlcObject::new("qt-intf")));
        rt.try_setup(Arc::clone(&intf)).expect("first setup succeeds");
        assert!(matches!(
            rt.try_setup(Arc::clone(&intf)),
            Err(VlcError::InvalidArg(_))
        ));

        rt.try_cleanup().expect("cleanup succeeds");
        assert!(!rt.is_active());
        rt.try_setup(intf).expect("re-setup after cleanup succeeds");

        let ctx = QMessageLogContext::new(None::<&str>, 1, None::<&str>, Some("js"));
        let formatted = format_with_message_pattern(MESSAGE_PATTERN, QtMsgType::Info, &ctx, "hello");
        assert_eq!(formatted, "[qt] (js) hello");
    }

    #[test]
    fn test_global_raii_registerer_lifecycle() {
        let intf = Arc::new(Mutex::new(VlcObject::new("global-qt")));
        {
            let _reg = VlcQtMessageHandlerRegisterer::new(Arc::clone(&intf));
            let (active, verbose, pattern, rules) = global_handler_snapshot();
            assert!(active);
            assert!(!verbose);
            assert_eq!(pattern, MESSAGE_PATTERN);
            assert_eq!(rules, FILTER_RULES_DEFAULT);

            let ctx = QMessageLogContext::new(Some("App.qml"), 9, Some("init"), Some("qml"));
            let target = vlc_qt_message_handler(QtMsgType::Debug, &ctx, "ready");
            assert_eq!(target, DispatchTarget::VlcLog(VlcLogLevel::Dbg));
        }

        let (active, _, _, _) = global_handler_snapshot();
        assert!(!active);
        let guard = intf.lock().expect("intf mutex poisoned");
        assert_eq!(guard.logs.len(), 1);
        assert_eq!(guard.logs[0].message, "(qml) ready");
    }
}
