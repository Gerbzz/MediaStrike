//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/logging/VLCLogMessage.m`
//! (and its companion interface `VLCLogMessage.h` / message constants from `include/vlc_messages.h`).
//!
//! Copyright (C) 2017 VLC authors and VideoLAN
//! Original author: Marvin Scholz <epirat07 at gmail dot com>
//!
//! Preserves upstream GPL-2.0-or-later / LGPL-2.1-or-later provenance.

use std::fmt;

use crate::prelude::*;

/// Important informational log message (`VLC_MSG_INFO`).
pub const VLC_MSG_INFO: i32 = 0;
/// Error log message (`VLC_MSG_ERR`).
pub const VLC_MSG_ERR: i32 = 1;
/// Warning log message (`VLC_MSG_WARN`).
pub const VLC_MSG_WARN: i32 = 2;
/// Debug log message (`VLC_MSG_DBG`).
pub const VLC_MSG_DBG: i32 = 3;

/// Log severity level corresponding to upstream `enum vlc_log_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogType {
    /// `VLC_MSG_INFO` (`"info"`)
    Info,
    /// `VLC_MSG_ERR` (`"error"`)
    Err,
    /// `VLC_MSG_WARN` (`"warning"`)
    Warn,
    /// `VLC_MSG_DBG` (`"debug"`)
    Dbg,
    /// Any unrecognized integer message type (`"unknown"`).
    Unknown(i32),
}

impl VlcLogType {
    /// Converts a raw `int` message type (`VLC_MSG_*`) into `VlcLogType`.
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            VLC_MSG_INFO => Self::Info,
            VLC_MSG_ERR => Self::Err,
            VLC_MSG_WARN => Self::Warn,
            VLC_MSG_DBG => Self::Dbg,
            other => Self::Unknown(other),
        }
    }

    /// Converts back to the raw `int` message type code.
    pub const fn to_raw(self) -> i32 {
        match self {
            Self::Info => VLC_MSG_INFO,
            Self::Err => VLC_MSG_ERR,
            Self::Warn => VLC_MSG_WARN,
            Self::Dbg => VLC_MSG_DBG,
            Self::Unknown(other) => other,
        }
    }

    /// Returns the human-readable level name matching `-[VLCLogMessage typeName]`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Err => "error",
            Self::Warn => "warning",
            Self::Dbg => "debug",
            Self::Unknown(_) => "unknown",
        }
    }
}

impl From<i32> for VlcLogType {
    fn from(value: i32) -> Self {
        Self::from_raw(value)
    }
}

impl fmt::Display for VlcLogType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Safe pure-Rust representation of upstream `vlc_log_t` metadata passed to `VLCLogMessage`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLogInfo<'a> {
    /// Emitter (temporarily) unique object ID or `0` (`i_object_id`).
    pub object_id: usize,
    /// Emitter object type name (`psz_object_type`).
    pub object_type: Option<&'a str>,
    /// Emitter module name (`psz_module`). Required for `VlcLogMessage` construction.
    pub module: Option<&'a str>,
    /// Additional header used by VLM media (`psz_header`).
    pub header: Option<&'a str>,
    /// Source code file name (`file`).
    pub file: Option<&'a str>,
    /// Source code file line number or `-1` (`line`).
    pub line: i32,
    /// Calling function name (`func`).
    pub func: Option<&'a str>,
    /// Emitter thread ID (`tid`).
    pub tid: u64,
}

impl<'a> VlcLogInfo<'a> {
    /// Creates a `VlcLogInfo` with the primary fields used by `VLCLogMessage`.
    pub const fn new(
        module: Option<&'a str>,
        file: Option<&'a str>,
        line: i32,
        func: Option<&'a str>,
    ) -> Self {
        Self {
            object_id: 0,
            object_type: None,
            module,
            header: None,
            file,
            line,
            func,
            tid: 0,
        }
    }
}

/// Pure-Rust equivalent of Objective-C `VLCLogMessage`.
///
/// Represents an immutable formatted VLC log entry containing severity type,
/// message body, emitting component (`psz_module`), source function, and
/// `file:line` location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLogMessage {
    msg_type: i32,
    message: String,
    component: String,
    function: String,
    location: String,
}

impl VlcLogMessage {
    /// Factory constructor mirroring `+[VLCLogMessage logMessage:type:info:]`.
    ///
    /// Returns `None` if `msg`, `info`, or `info.module` is missing, matching
    /// upstream `if (!message || !info || !info->psz_module) return nil;`.
    pub fn log_message(
        msg: Option<&str>,
        msg_type: i32,
        info: Option<&VlcLogInfo<'_>>,
    ) -> Option<Self> {
        Self::new(msg, msg_type, info)
    }

    /// Designated constructor mirroring `-[VLCLogMessage initWithMessage:type:info:]`.
    ///
    /// Returns `None` if `message`, `info`, or `info.module` is `None`.
    pub fn new(
        message: Option<&str>,
        msg_type: i32,
        info: Option<&VlcLogInfo<'_>>,
    ) -> Option<Self> {
        let message = message?;
        let info = info?;
        let module = info.module?;

        let file = info.file.unwrap_or("(null)");
        let location = format!("{file}:{}", info.line);
        let function = info.func.unwrap_or_default().to_string();

        Some(Self {
            msg_type,
            message: message.to_string(),
            component: module.to_string(),
            function,
            location,
        })
    }

    /// Fallible constructor returning a `VlcResult<Self>` with descriptive `VlcError::InvalidArg`.
    pub fn try_new(
        message: Option<&str>,
        msg_type: i32,
        info: Option<&VlcLogInfo<'_>>,
    ) -> VlcResult<Self> {
        if message.is_none() {
            return Err(VlcError::InvalidArg("log message cannot be null".to_string()));
        }
        let Some(info_ref) = info else {
            return Err(VlcError::InvalidArg("vlc_log_t info cannot be null".to_string()));
        };
        if info_ref.module.is_none() {
            return Err(VlcError::InvalidArg("vlc_log_t module cannot be null".to_string()));
        }
        Ok(Self::new(message, msg_type, info).expect("validated non-none log message fields"))
    }

    /// Raw integer message type (`_type` / `VLC_MSG_*`).
    pub const fn msg_type(&self) -> i32 {
        self.msg_type
    }

    /// Typed log severity level.
    pub const fn log_type(&self) -> VlcLogType {
        VlcLogType::from_raw(self.msg_type)
    }

    /// Human-readable message type name matching `-[VLCLogMessage typeName]`.
    pub const fn type_name(&self) -> &'static str {
        VlcLogType::from_raw(self.msg_type).as_str()
    }

    /// Log message text (`_message`).
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Emitting module/component name (`_component`, from `info->psz_module`).
    pub fn component(&self) -> &str {
        &self.component
    }

    /// Calling function name (`_function`, from `info->func`).
    pub fn function(&self) -> &str {
        &self.function
    }

    /// Formatted source location `"<file>:<line>"` (`_location`).
    pub fn location(&self) -> &str {
        &self.location
    }

    /// Formatted summary `"<component> <typeName>: <message>"` matching `-[VLCLogMessage fullMessage]`.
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
    fn constructs_and_formats_full_message() {
        let info = VlcLogInfo::new(
            Some("macosx"),
            Some("VLCMain.m"),
            142,
            Some("applicationDidFinishLaunching:"),
        );
        let msg = VlcLogMessage::log_message(Some("Initialized interface"), VLC_MSG_INFO, Some(&info))
            .expect("valid log message");

        assert_eq!(msg.msg_type(), VLC_MSG_INFO);
        assert_eq!(msg.log_type(), VlcLogType::Info);
        assert_eq!(msg.type_name(), "info");
        assert_eq!(msg.message(), "Initialized interface");
        assert_eq!(msg.component(), "macosx");
        assert_eq!(msg.function(), "applicationDidFinishLaunching:");
        assert_eq!(msg.location(), "VLCMain.m:142");
        assert_eq!(msg.full_message(), "macosx info: Initialized interface");
        assert_eq!(msg.to_string(), "macosx info: Initialized interface");
    }

    #[test]
    fn type_name_covers_all_variants_and_unknown() {
        let info = VlcLogInfo::new(Some("core"), Some("libvlc.c"), 10, Some("libvlc_InternalInit"));

        let cases = [
            (VLC_MSG_INFO, "info", VlcLogType::Info),
            (VLC_MSG_ERR, "error", VlcLogType::Err),
            (VLC_MSG_WARN, "warning", VlcLogType::Warn),
            (VLC_MSG_DBG, "debug", VlcLogType::Dbg),
            (99, "unknown", VlcLogType::Unknown(99)),
            (-1, "unknown", VlcLogType::Unknown(-1)),
        ];

        for (raw, expected_name, expected_enum) in cases {
            let entry = VlcLogMessage::new(Some("payload"), raw, Some(&info)).unwrap();
            assert_eq!(entry.type_name(), expected_name);
            assert_eq!(entry.log_type(), expected_enum);
            assert_eq!(entry.log_type().to_raw(), raw);
            assert_eq!(entry.full_message(), format!("core {expected_name}: payload"));
        }
    }

    #[test]
    fn rejects_missing_message_info_or_module() {
        let valid_info = VlcLogInfo::new(Some("demux"), Some("mp4.c"), 55, None);
        let missing_module = VlcLogInfo::new(None, Some("mp4.c"), 55, None);

        assert!(VlcLogMessage::log_message(None, VLC_MSG_ERR, Some(&valid_info)).is_none());
        assert!(VlcLogMessage::log_message(Some("fail"), VLC_MSG_ERR, None).is_none());
        assert!(VlcLogMessage::log_message(Some("fail"), VLC_MSG_ERR, Some(&missing_module)).is_none());

        assert!(matches!(
            VlcLogMessage::try_new(None, VLC_MSG_ERR, Some(&valid_info)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcLogMessage::try_new(Some("fail"), VLC_MSG_ERR, None),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcLogMessage::try_new(Some("fail"), VLC_MSG_ERR, Some(&missing_module)),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn handles_missing_optional_file_and_func() {
        let info = VlcLogInfo::new(Some("vout"), None, -1, None);
        let msg = VlcLogMessage::new(Some("frame dropped"), VLC_MSG_WARN, Some(&info)).unwrap();

        assert_eq!(msg.location(), "(null):-1");
        assert_eq!(msg.function(), "");
        assert_eq!(msg.full_message(), "vout warning: frame dropped");
    }
}
