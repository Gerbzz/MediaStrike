//! Pure-Rust port of `modules/gui/macosx/tests/VLCLogMessageTest.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/tests/VLCLogMessageTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with crate LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! This module provides a self-contained pure-Rust implementation of the
//! `VLCLogMessageTest` XCTest suite along with the `vlc_log_t` / `VLCLogMessage`
//! contracts exercised by its tests.

use std::fmt;

use crate::prelude::*;

/// Important information log message type (`enum vlc_log_type::VLC_MSG_INFO`).
pub const VLC_MSG_INFO: i32 = 0;
/// Error log message type (`enum vlc_log_type::VLC_MSG_ERR`).
pub const VLC_MSG_ERR: i32 = 1;
/// Warning log message type (`enum vlc_log_type::VLC_MSG_WARN`).
pub const VLC_MSG_WARN: i32 = 2;
/// Debug log message type (`enum vlc_log_type::VLC_MSG_DBG`).
pub const VLC_MSG_DBG: i32 = 3;

/// Pure-Rust counterpart of `vlc_log_t` from `include/vlc_messages.h`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLogT {
    /// Emitter (temporarily) unique object ID or `0`.
    pub i_object_id: usize,
    /// Emitter object type name.
    pub psz_object_type: Option<String>,
    /// Emitter module (source code).
    pub psz_module: Option<String>,
    /// Additional header (used by VLM media).
    pub psz_header: Option<String>,
    /// Source code file name, if available.
    pub file: Option<String>,
    /// Source code file line number, or `-1`.
    pub line: i32,
    /// Source code calling function name, if available.
    pub func: Option<String>,
    /// Emitter thread ID.
    pub tid: u64,
}

/// Pure-Rust counterpart of `VLCLogMessage` (`modules/gui/macosx/windows/logging/VLCLogMessage.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogMessage {
    msg_type: i32,
    message: String,
    component: String,
    function: String,
    location: String,
}

impl VlcLogMessage {
    /// Factory method matching `+[VLCLogMessage logMessage:type:info:]`.
    pub fn log_message(msg: Option<&str>, msg_type: i32, info: Option<&VlcLogT>) -> Option<Self> {
        Self::init_with_message(msg, msg_type, info)
    }

    /// Designated initializer matching `-[VLCLogMessage initWithMessage:type:info:]`.
    ///
    /// Returns `None` when `message`, `info`, or `info.psz_module` is missing.
    pub fn init_with_message(
        message: Option<&str>,
        msg_type: i32,
        info: Option<&VlcLogT>,
    ) -> Option<Self> {
        let message = message?;
        let info = info?;
        let component = info.psz_module.as_deref()?;

        let file = info.file.as_deref().unwrap_or("(null)");
        let function = info.func.as_deref().unwrap_or("");

        Some(Self {
            msg_type,
            message: message.to_owned(),
            component: component.to_owned(),
            function: function.to_owned(),
            location: format!("{file}:{}", info.line),
        })
    }

    /// Idiomatic Rust constructor returning a [`VlcResult`] when inputs are missing.
    pub fn try_new(
        message: Option<&str>,
        msg_type: i32,
        info: Option<&VlcLogT>,
    ) -> VlcResult<Self> {
        Self::init_with_message(message, msg_type, info).ok_or_else(|| {
            VlcError::InvalidArg(
                "log message requires message text, log info, and module name".to_owned(),
            )
        })
    }

    /// Numeric message severity (`VLC_MSG_*`), matching `VLCLogMessage.type`.
    pub const fn log_type(&self) -> i32 {
        self.msg_type
    }

    /// Message payload string, matching `VLCLogMessage.message`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Emitter module/component name, matching `VLCLogMessage.component`.
    pub fn component(&self) -> &str {
        &self.component
    }

    /// Emitter function name, matching `VLCLogMessage.function`.
    pub fn function(&self) -> &str {
        &self.function
    }

    /// Formatted source file and line (`"<file>:<line>"`), matching `VLCLogMessage.location`.
    pub fn location(&self) -> &str {
        &self.location
    }

    /// Human-readable severity label, matching `VLCLogMessage.typeName`.
    pub const fn type_name(&self) -> &'static str {
        match self.msg_type {
            VLC_MSG_INFO => "info",
            VLC_MSG_ERR => "error",
            VLC_MSG_WARN => "warning",
            VLC_MSG_DBG => "debug",
            _ => "unknown",
        }
    }

    /// Formatted log line (`"<component> <typeName>: <message>"`), matching
    /// `VLCLogMessage.fullMessage`.
    pub fn full_message(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for VlcLogMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.component, self.type_name(), self.message)
    }
}

/// Pure-Rust port of the `VLCLogMessageTest` (`XCTestCase`) test suite.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct VlcLogMessageTest;

impl VlcLogMessageTest {
    /// Creates a new `VlcLogMessageTest` runner instance.
    pub const fn new() -> Self {
        Self
    }

    /// Helper returning the fixture `vlc_log_t` metadata (`-[VLCLogMessageTest logInfo]`).
    pub fn log_info(&self) -> VlcLogT {
        VlcLogT {
            psz_module: Some("core".to_owned()),
            file: Some("input.c".to_owned()),
            line: 42,
            func: Some("OpenInput".to_owned()),
            ..VlcLogT::default()
        }
    }

    /// Port of `-[VLCLogMessageTest testMessageProperties]`.
    pub fn test_message_properties(&self) {
        let info = self.log_info();
        let message = "Could not open media";

        let log_message =
            VlcLogMessage::init_with_message(Some(message), VLC_MSG_ERR, Some(&info))
                .expect("expected valid VlcLogMessage");

        assert_eq!(log_message.log_type(), VLC_MSG_ERR);
        assert_eq!(log_message.message(), "Could not open media");
        assert_eq!(log_message.component(), "core");
        assert_eq!(log_message.function(), "OpenInput");
        assert_eq!(log_message.location(), "input.c:42");
        assert_eq!(log_message.type_name(), "error");
        assert_eq!(
            log_message.full_message(),
            "core error: Could not open media"
        );
    }

    /// Port of `-[VLCLogMessageTest testFactoryMethod]`.
    pub fn test_factory_method(&self) {
        let info = self.log_info();
        let message = "Started";

        let log_message = VlcLogMessage::log_message(Some(message), VLC_MSG_INFO, Some(&info))
            .expect("expected valid VlcLogMessage from factory method");

        assert_eq!(log_message.full_message(), "core info: Started");
    }

    /// Port of `-[VLCLogMessageTest testTypeNames]`.
    pub fn test_type_names(&self) {
        let cases = [
            (VLC_MSG_INFO, "info"),
            (VLC_MSG_ERR, "error"),
            (VLC_MSG_WARN, "warning"),
            (VLC_MSG_DBG, "debug"),
            (99, "unknown"),
        ];

        for (msg_type, expected_name) in cases {
            let info = self.log_info();
            let log_message =
                VlcLogMessage::init_with_message(Some("Message"), msg_type, Some(&info))
                    .expect("expected valid VlcLogMessage");
            assert_eq!(log_message.type_name(), expected_name);
        }
    }

    /// Port of `-[VLCLogMessageTest testEmptyMessage]`.
    pub fn test_empty_message(&self) {
        let info = self.log_info();

        let log_message = VlcLogMessage::init_with_message(Some(""), VLC_MSG_INFO, Some(&info))
            .expect("expected valid VlcLogMessage for empty message");

        assert_eq!(log_message.message(), "");
        assert_eq!(log_message.full_message(), "core info: ");
    }

    /// Port of `-[VLCLogMessageTest testRejectsMissingMessageOrLogInfo]`.
    pub fn test_rejects_missing_message_or_log_info(&self) {
        let mut info = self.log_info();

        assert!(VlcLogMessage::init_with_message(None, VLC_MSG_INFO, Some(&info)).is_none());
        assert!(VlcLogMessage::init_with_message(Some("Message"), VLC_MSG_INFO, None).is_none());

        info.psz_module = None;
        assert!(
            VlcLogMessage::init_with_message(Some("Message"), VLC_MSG_INFO, Some(&info)).is_none()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message_properties() {
        VlcLogMessageTest::new().test_message_properties();
    }

    #[test]
    fn test_factory_method() {
        VlcLogMessageTest::new().test_factory_method();
    }

    #[test]
    fn test_type_names() {
        VlcLogMessageTest::new().test_type_names();
    }

    #[test]
    fn test_empty_message() {
        VlcLogMessageTest::new().test_empty_message();
    }

    #[test]
    fn test_rejects_missing_message_or_log_info_and_try_new() {
        let suite = VlcLogMessageTest::new();
        suite.test_rejects_missing_message_or_log_info();

        let mut info = suite.log_info();
        let ok = VlcLogMessage::try_new(Some("Ready"), VLC_MSG_WARN, Some(&info))
            .expect("valid log message");
        assert_eq!(ok.to_string(), "core warning: Ready");

        info.psz_module = None;
        assert!(matches!(
            VlcLogMessage::try_new(Some("Missing module"), VLC_MSG_ERR, Some(&info)),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
