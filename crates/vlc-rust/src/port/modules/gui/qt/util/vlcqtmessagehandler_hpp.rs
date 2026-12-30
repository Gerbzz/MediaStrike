//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/vlcqtmessagehandler.hpp`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU General Public License for more details.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Default Qt message pattern configured by `setupVlcQtMessageHandler`.
pub const QT_MESSAGE_PATTERN: &str = "[qt] (%{category}) %{message}";

/// Qt logging category filter rules when `"qt-verbose"` is enabled.
pub const FILTER_RULES_VERBOSE: &str = "*=true\n\
qt.*.debug=false\n\
qt.rhi.general=true\n\
qt.widgets.painting=false\n";

/// Qt logging category filter rules when `"qt-verbose"` is disabled.
pub const FILTER_RULES_DEFAULT: &str = "qt.rhi.general=true\n";

/// Categories always forwarded to the VLC logger regardless of `"qt-verbose"`.
pub const FORWARDED_CATEGORIES: [&str; 4] = ["default", "qml", "js", "qt.rhi.general"];

/// Minimal pure-Rust representation of `vlc_object_t` passed to the Qt message handler.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcObject {
    pub id: u64,
    pub name: String,
    pub vars: HashMap<String, VlcValue>,
}

impl VlcObject {
    /// Creates a new VLC interface object handle with an identifier and name.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            vars: HashMap::new(),
        }
    }

    /// Sets a typed configuration variable on the object.
    pub fn set_var(&mut self, key: impl Into<String>, value: VlcValue) {
        self.vars.insert(key.into(), value);
    }

    /// Mirrors `var_InheritBool(p_intf, key)` semantics for `Bool` and `Int` values.
    pub fn var_inherit_bool(&self, key: &str) -> bool {
        match self.vars.get(key) {
            Some(VlcValue::Bool(v)) => *v,
            Some(VlcValue::Int(v)) => *v != 0,
            _ => false,
        }
    }
}

/// Qt message severity (`QtMsgType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtMsgType {
    Debug,
    Warning,
    Critical,
    Fatal,
    Info,
}

/// VLC log severity levels (`VLC_MSG_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogLevel {
    Info,
    Err,
    Warn,
    Dbg,
}

impl VlcLogLevel {
    /// Maps a `QtMsgType` to the corresponding VLC log level.
    pub const fn from_qt_msg_type(msg_type: QtMsgType) -> Self {
        match msg_type {
            QtMsgType::Debug => Self::Dbg,
            QtMsgType::Warning => Self::Warn,
            QtMsgType::Critical | QtMsgType::Fatal => Self::Err,
            QtMsgType::Info => Self::Info,
        }
    }
}

/// Source context mirroring `QMessageLogContext`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MessageLogContext<'a> {
    pub category: &'a str,
    pub file: Option<&'a str>,
    pub function: Option<&'a str>,
    pub line: u32,
}

impl<'a> MessageLogContext<'a> {
    /// Creates a new message log context for the given category.
    pub const fn new(category: &'a str) -> Self {
        Self {
            category,
            file: None,
            function: None,
            line: 0,
        }
    }
}

/// Record emitted into the VLC logging pipeline from Qt/QML.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LoggedQtMessage {
    pub intf_id: u64,
    pub level: VlcLogLevel,
    pub category: String,
    pub file: String,
    pub function: String,
    pub line: u32,
    pub message: String,
    pub timestamp: VlcTick,
}

/// Internal state of the registered VLC Qt message handler.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VlcQtMessageHandlerState {
    active_intf_id: Option<u64>,
    log_qt_messages: bool,
    message_pattern: String,
    filter_rules: String,
    captured_logs: Vec<LoggedQtMessage>,
    forwarded_to_default: Vec<(QtMsgType, String, String)>,
}

impl VlcQtMessageHandlerState {
    /// Creates an inactive message handler state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers the handler for `p_intf`, mirroring `setupVlcQtMessageHandler`.
    pub fn setup(&mut self, p_intf: &VlcObject) -> VlcResult<()> {
        if self.active_intf_id.is_some() {
            return Err(VlcError::InvalidArg(
                "VlcQtMessageHandler is already registered".to_owned(),
            ));
        }

        let verbose = p_intf.var_inherit_bool("qt-verbose");
        self.active_intf_id = Some(p_intf.id);
        self.log_qt_messages = verbose;
        self.message_pattern = QT_MESSAGE_PATTERN.to_owned();
        self.filter_rules = if verbose {
            FILTER_RULES_VERBOSE.to_owned()
        } else {
            FILTER_RULES_DEFAULT.to_owned()
        };
        Ok(())
    }

    /// Unregisters the active handler, mirroring `cleanupVlcQtMessageHandler`.
    pub fn cleanup(&mut self) -> VlcResult<()> {
        if self.active_intf_id.is_none() {
            return Err(VlcError::NoObj);
        }

        self.active_intf_id = None;
        self.log_qt_messages = false;
        self.message_pattern.clear();
        self.filter_rules.clear();
        Ok(())
    }

    /// Returns whether a handler is currently installed.
    pub fn is_active(&self) -> bool {
        self.active_intf_id.is_some()
    }

    /// Returns the currently configured Qt logging category filter rules.
    pub fn filter_rules(&self) -> &str {
        &self.filter_rules
    }

    /// Returns the currently configured Qt message pattern.
    pub fn message_pattern(&self) -> &str {
        &self.message_pattern
    }

    /// Routes an incoming Qt message either to VLC logging or to the default handler.
    /// Returns `Ok(true)` if logged via VLC, or `Ok(false)` if forwarded to the default handler.
    pub fn dispatch(
        &mut self,
        msg_type: QtMsgType,
        ctx: &MessageLogContext<'_>,
        msg: &str,
        timestamp: VlcTick,
    ) -> VlcResult<bool> {
        let intf_id = self.active_intf_id.ok_or(VlcError::NoObj)?;
        let should_log_to_vlc =
            self.log_qt_messages || FORWARDED_CATEGORIES.contains(&ctx.category);

        if should_log_to_vlc {
            self.captured_logs.push(LoggedQtMessage {
                intf_id,
                level: VlcLogLevel::from_qt_msg_type(msg_type),
                category: ctx.category.to_owned(),
                file: ctx.file.unwrap_or("").to_owned(),
                function: ctx.function.unwrap_or("").to_owned(),
                line: ctx.line,
                message: msg.to_owned(),
                timestamp,
            });
            Ok(true)
        } else {
            self.forwarded_to_default
                .push((msg_type, ctx.category.to_owned(), msg.to_owned()));
            Ok(false)
        }
    }

    /// Drains all messages routed to the VLC logger.
    pub fn drain_captured_logs(&mut self) -> Vec<LoggedQtMessage> {
        std::mem::take(&mut self.captured_logs)
    }

    /// Drains all messages forwarded to the default Qt handler.
    pub fn drain_default_forwarded(&mut self) -> Vec<(QtMsgType, String, String)> {
        std::mem::take(&mut self.forwarded_to_default)
    }
}

static GLOBAL_MESSAGE_HANDLER: OnceLock<Mutex<VlcQtMessageHandlerState>> = OnceLock::new();

fn global_state() -> &'static Mutex<VlcQtMessageHandlerState> {
    GLOBAL_MESSAGE_HANDLER.get_or_init(|| Mutex::new(VlcQtMessageHandlerState::new()))
}

/// Installs the global VLC Qt message handler for `p_intf` (`setupVlcQtMessageHandler`).
pub fn setup_vlc_qt_message_handler(p_intf: &VlcObject) -> VlcResult<()> {
    let mut guard = global_state()
        .lock()
        .map_err(|_| VlcError::Generic("message handler mutex poisoned".to_owned()))?;
    guard.setup(p_intf)
}

/// Uninstalls the global VLC Qt message handler (`cleanupVlcQtMessageHandler`).
pub fn cleanup_vlc_qt_message_handler() -> VlcResult<()> {
    let mut guard = global_state()
        .lock()
        .map_err(|_| VlcError::Generic("message handler mutex poisoned".to_owned()))?;
    guard.cleanup()
}

/// Returns whether the global VLC Qt message handler is currently installed.
pub fn is_vlc_qt_message_handler_active() -> bool {
    global_state()
        .lock()
        .map(|guard| guard.is_active())
        .unwrap_or(false)
}

/// Dispatches a Qt log message through the global handler.
pub fn dispatch_vlc_qt_message(
    msg_type: QtMsgType,
    ctx: &MessageLogContext<'_>,
    msg: &str,
    timestamp: VlcTick,
) -> VlcResult<bool> {
    let mut guard = global_state()
        .lock()
        .map_err(|_| VlcError::Generic("message handler mutex poisoned".to_owned()))?;
    guard.dispatch(msg_type, ctx, msg, timestamp)
}

/// Drains captured VLC-routed Qt logs from the global handler.
pub fn drain_captured_vlc_qt_logs() -> VlcResult<Vec<LoggedQtMessage>> {
    let mut guard = global_state()
        .lock()
        .map_err(|_| VlcError::Generic("message handler mutex poisoned".to_owned()))?;
    Ok(guard.drain_captured_logs())
}

/// RAII guard that registers the VLC Qt message handler on creation and
/// unregisters it automatically on drop (`VlcQtMessageHandlerRegisterer`).
#[derive(Debug)]
pub struct VlcQtMessageHandlerRegisterer {
    active: bool,
}

impl VlcQtMessageHandlerRegisterer {
    /// Registers the VLC Qt message handler for `p_intf`.
    pub fn new(p_intf: &VlcObject) -> VlcResult<Self> {
        setup_vlc_qt_message_handler(p_intf)?;
        Ok(Self { active: true })
    }

    /// Returns whether this guard currently owns an active registration.
    pub fn is_active(&self) -> bool {
        self.active
    }
}

impl Drop for VlcQtMessageHandlerRegisterer {
    fn drop(&mut self) {
        if self.active {
            let _ = cleanup_vlc_qt_message_handler();
            self.active = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_SERIAL: OnceLock<Mutex<()>> = OnceLock::new();

    fn lock_global_for_test() -> std::sync::MutexGuard<'static, ()> {
        TEST_SERIAL
            .get_or_init(|| Mutex::new(()))
            .lock()
            .expect("test lock poisoned")
    }

    #[test]
    fn raii_registerer_sets_up_and_cleans_up_on_drop() {
        let _serial = lock_global_for_test();
        let _ = cleanup_vlc_qt_message_handler();

        let intf = VlcObject::new(42, "qt");
        assert!(!is_vlc_qt_message_handler_active());

        {
            let guard = VlcQtMessageHandlerRegisterer::new(&intf).expect("registerer should succeed");
            assert!(guard.is_active());
            assert!(is_vlc_qt_message_handler_active());

            // Double registration must fail rather than overwriting the active handler.
            let second = VlcQtMessageHandlerRegisterer::new(&intf);
            assert!(matches!(second, Err(VlcError::InvalidArg(_))));
        }

        assert!(!is_vlc_qt_message_handler_active());
        assert_eq!(cleanup_vlc_qt_message_handler(), Err(VlcError::NoObj));
    }

    #[test]
    fn verbose_flag_selects_filter_rules_and_routing() {
        let mut state = VlcQtMessageHandlerState::new();
        let mut intf = VlcObject::new(7, "qt");
        intf.set_var("qt-verbose", VlcValue::Bool(false));

        state.setup(&intf).expect("setup should succeed");
        assert_eq!(state.filter_rules(), FILTER_RULES_DEFAULT);
        assert_eq!(state.message_pattern(), QT_MESSAGE_PATTERN);

        let qml_ctx = MessageLogContext::new("qml");
        assert_eq!(
            state.dispatch(QtMsgType::Warning, &qml_ctx, "binding loop", VLC_TICK_0),
            Ok(true)
        );

        let other_ctx = MessageLogContext::new("qt.gui.input");
        assert_eq!(
            state.dispatch(QtMsgType::Debug, &other_ctx, "mouse move", VLC_TICK_0),
            Ok(false)
        );

        let logs = state.drain_captured_logs();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].level, VlcLogLevel::Warn);
        assert_eq!(logs[0].category, "qml");

        let forwarded = state.drain_default_forwarded();
        assert_eq!(forwarded.len(), 1);
        assert_eq!(forwarded[0].1, "qt.gui.input");

        state.cleanup().expect("cleanup should succeed");
        intf.set_var("qt-verbose", VlcValue::Bool(true));
        state.setup(&intf).expect("verbose setup should succeed");
        assert_eq!(state.filter_rules(), FILTER_RULES_VERBOSE);
        assert_eq!(
            state.dispatch(QtMsgType::Critical, &other_ctx, "fatal input", VLC_TICK_0),
            Ok(true)
        );
        let verbose_logs = state.drain_captured_logs();
        assert_eq!(verbose_logs[0].level, VlcLogLevel::Err);
    }

    #[test]
    fn global_dispatch_requires_active_registration() {
        let _serial = lock_global_for_test();
        let _ = cleanup_vlc_qt_message_handler();

        let ctx = MessageLogContext {
            category: "js",
            file: Some("Main.qml"),
            function: Some("onCompleted"),
            line: 12,
        };
        assert_eq!(
            dispatch_vlc_qt_message(QtMsgType::Info, &ctx, "ready", VLC_TICK_0),
            Err(VlcError::NoObj)
        );

        let intf = VlcObject::new(99, "qt");
        let _guard = VlcQtMessageHandlerRegisterer::new(&intf).expect("registerer should succeed");
        let tick = vlc_tick_from_ms(250);
        assert_eq!(
            dispatch_vlc_qt_message(QtMsgType::Info, &ctx, "ready", tick),
            Ok(true)
        );
        let logs = drain_captured_vlc_qt_logs().expect("drain should succeed");
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].intf_id, 99);
        assert_eq!(logs[0].file, "Main.qml");
        assert_eq!(logs[0].line, 12);
        assert_eq!(logs[0].timestamp, tick);
    }
}
