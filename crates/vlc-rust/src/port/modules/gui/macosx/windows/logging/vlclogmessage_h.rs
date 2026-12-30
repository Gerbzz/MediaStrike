//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/logging/VLCLogMessage.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/logging/VLCLogMessage.h`
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Authors: Marvin Scholz <epirat07 at gmail dot com>
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Defines the `VlcLogMessage` model (and associated `VlcLogType` / `VlcLogInfo` metadata)
//! representing a formatted VLC log entry for the macOS logging window.

use std::fmt;

use crate::prelude::*;

/// Upstream `enum vlc_log_type` integer constant for informational messages (`VLC_MSG_INFO`).
pub const VLC_MSG_INFO: i32 = 0;
/// Upstream `enum vlc_log_type` integer constant for error messages (`VLC_MSG_ERR`).
pub const VLC_MSG_ERR: i32 = 1;
/// Upstream `enum vlc_log_type` integer constant for warning messages (`VLC_MSG_WARN`).
pub const VLC_MSG_WARN: i32 = 2;
/// Upstream `enum vlc_log_type` integer constant for debug messages (`VLC_MSG_DBG`).
pub const VLC_MSG_DBG: i32 = 3;

/// Typed representation of upstream `enum vlc_log_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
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
    /// Converts a raw `int` log type into `VlcLogType`, returning `None` for unknown codes.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            VLC_MSG_INFO => Some(Self::Info),
            VLC_MSG_ERR => Some(Self::Err),
            VLC_MSG_WARN => Some(Self::Warn),
            VLC_MSG_DBG => Some(Self::Dbg),
            _ => None,
        }
    }

    /// Returns the raw `i32` value matching `VLC_MSG_*`.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns the human-readable type name used by `VLCLogMessage`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Err => "error",
            Self::Warn => "warning",
            Self::Dbg => "debug",
        }
    }
}

impl fmt::Display for VlcLogType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Maps any raw `int` log type code to its `VLCLogMessage` type name string.
pub const fn log_type_name(msg_type: i32) -> &'static str {
    match VlcLogType::from_raw(msg_type) {
        Some(t) => t.as_str(),
        None => "unknown",
    }
}

/// Pure-Rust representation of upstream `vlc_log_t` metadata passed to `VLCLogMessage`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLogInfo {
    /// Emitter object ID (`i_object_id`) or `0`.
    pub object_id: usize,
    /// Emitter object type name (`psz_object_type`).
    pub object_type: Option<String>,
    /// Emitter module name (`psz_module`). Required for constructing `VlcLogMessage`.
    pub module: Option<String>,
    /// Additional header, e.g. used by VLM media (`psz_header`).
    pub header: Option<String>,
    /// Source file name (`file`).
    pub file: Option<String>,
    /// Source line number (`line`), or `-1` if unavailable.
    pub line: i32,
    /// Calling function name (`func`).
    pub func: Option<String>,
    /// Emitter thread ID (`tid`).
    pub tid: u64,
}

impl VlcLogInfo {
    /// Creates a `VlcLogInfo` populated with module, file, line, and function fields.
    pub fn new(
        module: impl Into<String>,
        file: impl Into<String>,
        line: i32,
        func: impl Into<String>,
    ) -> Self {
        Self {
            module: Some(module.into()),
            file: Some(file.into()),
            line,
            func: Some(func.into()),
            ..Self::default()
        }
    }
}

/// Pure-Rust port of `@interface VLCLogMessage : NSObject`.
///
/// Stores an immutable log message along with its severity type, originating module
/// (`component`), calling `function`, and source `location` (`"<file>:<line>"`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogMessage {
    msg_type: i32,
    message: String,
    component: String,
    function: String,
    location: String,
}

impl VlcLogMessage {
    /// Equivalent to `+ (instancetype)logMessage:(char *)msg type:(int)type info:(const vlc_log_t *)info`.
    ///
    /// Returns `None` if `msg`, `info`, or `info.module` is missing.
    pub fn log_message(msg: Option<&str>, msg_type: i32, info: Option<&VlcLogInfo>) -> Option<Self> {
        Self::init_with_message(msg, msg_type, info)
    }

    /// Equivalent to `- (instancetype)initWithMessage:(char *)message type:(int)type info:(const vlc_log_t *)info`.
    ///
    /// Returns `None` if `message`, `info`, or `info.module` is `None`.
    pub fn init_with_message(
        message: Option<&str>,
        msg_type: i32,
        info: Option<&VlcLogInfo>,
    ) -> Option<Self> {
        let message = message?;
        let info = info?;
        let module = info.module.as_deref()?;
        let file = info.file.as_deref().unwrap_or("");
        let func = info.func.as_deref().unwrap_or("");

        Some(Self {
            msg_type,
            message: message.to_owned(),
            component: module.to_owned(),
            function: func.to_owned(),
            location: format!("{file}:{}", info.line),
        })
    }

    /// Fallible constructor returning a `VlcResult<Self>` with descriptive `VlcError` diagnostics.
    pub fn try_new(message: &str, msg_type: i32, info: &VlcLogInfo) -> VlcResult<Self> {
        let module = info
            .module
            .as_deref()
            .ok_or_else(|| VlcError::InvalidArg("vlc_log_t.psz_module must not be None".into()))?;
        let file = info.file.as_deref().unwrap_or("");
        let func = info.func.as_deref().unwrap_or("");

        Ok(Self {
            msg_type,
            message: message.to_owned(),
            component: module.to_owned(),
            function: func.to_owned(),
            location: format!("{file}:{}", info.line),
        })
    }

    /// Equivalent to `@property (readonly, getter=typeName) NSString *typeName`.
    pub fn type_name(&self) -> &'static str {
        log_type_name(self.msg_type)
    }

    /// Equivalent to `@property (readonly) int type`.
    pub fn msg_type(&self) -> i32 {
        self.msg_type
    }

    /// Typed convenience accessor for `msg_type`.
    pub fn log_type(&self) -> Option<VlcLogType> {
        VlcLogType::from_raw(self.msg_type)
    }

    /// Equivalent to `@property (readonly) NSString *message`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Equivalent to `@property (readonly) NSString *component`.
    pub fn component(&self) -> &str {
        &self.component
    }

    /// Equivalent to `@property (readonly) NSString *function`.
    pub fn function(&self) -> &str {
        &self.function
    }

    /// Equivalent to `@property (readonly) NSString *location`.
    pub fn location(&self) -> &str {
        &self.location
    }

    /// Equivalent to `@property (readonly, getter=fullMessage) NSString *fullMessage`.
    ///
    /// Formats as `"<component> <typeName>: <message>"`.
    pub fn full_message(&self) -> String {
        format!("{} {}: {}", self.component, self.type_name(), self.message)
    }
}

impl fmt::Display for VlcLogMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.component, self.type_name(), self.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_log_message_and_formats_properties() {
        let info = VlcLogInfo::new("avcodec", "modules/codec/avcodec/video.c", 420, "DecodeBlock");
        let msg = VlcLogMessage::log_message(Some("hardware acceleration enabled"), VLC_MSG_INFO, Some(&info))
            .expect("valid log message");

        assert_eq!(msg.msg_type(), VLC_MSG_INFO);
        assert_eq!(msg.log_type(), Some(VlcLogType::Info));
        assert_eq!(msg.type_name(), "info");
        assert_eq!(msg.message(), "hardware acceleration enabled");
        assert_eq!(msg.component(), "avcodec");
        assert_eq!(msg.function(), "DecodeBlock");
        assert_eq!(msg.location(), "modules/codec/avcodec/video.c:420");
        assert_eq!(msg.full_message(), "avcodec info: hardware acceleration enabled");
        assert_eq!(msg.to_string(), "avcodec info: hardware acceleration enabled");
    }

    #[test]
    fn rejects_missing_message_info_or_module() {
        let valid_info = VlcLogInfo::new("core", "src/libvlc.c", 10, "libvlc_InternalInit");
        assert!(VlcLogMessage::log_message(None, VLC_MSG_ERR, Some(&valid_info)).is_none());
        assert!(VlcLogMessage::init_with_message(Some("boom"), VLC_MSG_ERR, None).is_none());

        let missing_module = VlcLogInfo {
            file: Some("src/libvlc.c".into()),
            line: 10,
            func: Some("libvlc_InternalInit".into()),
            ..VlcLogInfo::default()
        };
        assert!(VlcLogMessage::init_with_message(Some("boom"), VLC_MSG_ERR, Some(&missing_module)).is_none());
        assert!(matches!(
            VlcLogMessage::try_new("boom", VLC_MSG_ERR, &missing_module),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn maps_all_log_type_names_including_unknown() {
        let info = VlcLogInfo::new("macosx", "VLCMain.m", 1, "init");

        let err = VlcLogMessage::try_new("e", VLC_MSG_ERR, &info).unwrap();
        let warn = VlcLogMessage::try_new("w", VLC_MSG_WARN, &info).unwrap();
        let dbg = VlcLogMessage::try_new("d", VLC_MSG_DBG, &info).unwrap();
        let unk = VlcLogMessage::try_new("u", 99, &info).unwrap();

        assert_eq!(err.type_name(), "error");
        assert_eq!(warn.type_name(), "warning");
        assert_eq!(dbg.type_name(), "debug");
        assert_eq!(unk.type_name(), "unknown");
        assert_eq!(unk.log_type(), None);
        assert_eq!(unk.full_message(), "macosx unknown: u");
    }

    #[test]
    fn defaults_optional_file_and_func_when_omitted() {
        let info = VlcLogInfo {
            module: Some("qt".into()),
            line: -1,
            ..VlcLogInfo::default()
        };
        let msg = VlcLogMessage::try_new("ready", VLC_MSG_DBG, &info).unwrap();
        assert_eq!(msg.location(), ":-1");
        assert_eq!(msg.function(), "");
        assert_eq!(msg.full_message(), "qt debug: ready");
    }
}
