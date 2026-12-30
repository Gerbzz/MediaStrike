//! Pure-Rust port of `videolan/vlc` `modules/logger/console.c` (console logger).
//!
//! Upstream provenance:
//! - Source: `modules/logger/console.c` (~178 LOC)
//! - Copyright (C) 1998-2005 VLC authors and VideoLAN
//! - Copyright (C) 2006-2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashMap;
use std::fmt;
use std::io::{self, IsTerminal, Write};
use std::mem;

/// Hexadecimal display width of a pointer (`2 * sizeof(uintptr_t)`).
pub const PTR_WIDTH: usize = 2 * mem::size_of::<usize>();

/// Upstream VLC message severity levels (`vlc_log_type` in `vlc_messages.h`).
pub const VLC_MSG_INFO: i32 = 0;
pub const VLC_MSG_ERR: i32 = 1;
pub const VLC_MSG_WARN: i32 = 2;
pub const VLC_MSG_DBG: i32 = 3;

/// ANSI escape sequences matching upstream `COL(x, y)` / `RED` / `GREEN` / `YELLOW` / `WHITE` / `GRAY`.
pub const ANSI_RED: &str = "\x1b[31;1m";
pub const ANSI_GREEN: &str = "\x1b[32;1m";
pub const ANSI_YELLOW: &str = "\x1b[0;33m";
pub const ANSI_WHITE: &str = "\x1b[0;1m";
pub const ANSI_GRAY: &str = "\x1b[0m";

/// Suffix strings indexed by message severity (`msg_type[4]`).
pub const MSG_TYPE: [&str; 4] = ["", " error", " warning", " debug"];

/// ANSI color prefixes indexed by message severity (`msg_color[4]`).
pub const MSG_COLOR: [&str; 4] = [ANSI_WHITE, ANSI_RED, ANSI_YELLOW, ANSI_GRAY];

/// Module descriptor constants (`vlc_module_begin` .. `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "Console log";
pub const MODULE_DESCRIPTION: &str = "Console logger";
pub const MODULE_CAPABILITY: &str = "logger";
pub const MODULE_SCORE: i32 = 10;
pub const QUIET_OPTION_NAME: &str = "quiet";
pub const QUIET_OPTION_SHORT: char = 'q';
pub const QUIET_TEXT: &str = "Be quiet";
pub const QUIET_LONGTEXT: &str = "Turn off all messages on the console.";

/// Typed representation of VLC log message severity (`0..=3`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum VlcLogType {
    Info = 0,
    Error = 1,
    Warning = 2,
    Debug = 3,
}

impl VlcLogType {
    /// Convert a raw C `int` message type (`VLC_MSG_*`) into `VlcLogType`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            VLC_MSG_INFO => Some(Self::Info),
            VLC_MSG_ERR => Some(Self::Error),
            VLC_MSG_WARN => Some(Self::Warning),
            VLC_MSG_DBG => Some(Self::Debug),
            _ => None,
        }
    }

    /// Raw integer value (`VLC_MSG_*`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Index into [`MSG_TYPE`] and [`MSG_COLOR`].
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Suffix label from [`MSG_TYPE`].
    pub const fn type_suffix(self) -> &'static str {
        MSG_TYPE[self.as_index()]
    }

    /// ANSI color prefix from [`MSG_COLOR`].
    pub const fn ansi_color(self) -> &'static str {
        MSG_COLOR[self.as_index()]
    }
}

/// Log metadata (`vlc_log_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogMeta<'a> {
    pub object_id: usize,
    pub object_type: &'a str,
    pub module: &'a str,
    pub header: Option<&'a str>,
}

impl<'a> VlcLogMeta<'a> {
    pub const fn new(
        object_id: usize,
        object_type: &'a str,
        module: &'a str,
        header: Option<&'a str>,
    ) -> Self {
        Self {
            object_id,
            object_type,
            module,
            header,
        }
    }
}

/// Rendering mode selected by [`open_console_logger`] (`color_ops` vs `gray_ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ConsoleColorMode {
    Color,
    Gray,
}

/// Inherited configuration options read during `Open()`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ConsoleLoggerConfig {
    pub quiet: bool,
    pub verbose: i32,
    pub color: bool,
}

impl ConsoleLoggerConfig {
    /// Extract `"quiet"`, `"verbose"`, and `"color"` from a VLC variable map.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let quiet = match vars.get("quiet") {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        };
        let verbose = match vars.get("verbose") {
            Some(VlcValue::Int(i)) => (*i).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            _ => 0,
        };
        let color = match vars.get("color") {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        };
        Self {
            quiet,
            verbose,
            color,
        }
    }
}

/// Minimal C-compatible `atoi` parser used for `VLC_VERBOSE`.
fn c_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut sign: i32 = 1;
    if i < bytes.len() {
        if bytes[i] == b'-' {
            sign = -1;
            i += 1;
        } else if bytes[i] == b'+' {
            i += 1;
        }
    }
    let mut acc: i32 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        let digit = (bytes[i] - b'0') as i32;
        acc = acc.saturating_mul(10).saturating_add(digit);
        i += 1;
    }
    acc.saturating_mul(sign)
}

/// Active console logger instance mirroring `color_ops` / `gray_ops` + `sysp` verbosity.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConsoleLogger {
    verbosity: i32,
    mode: ConsoleColorMode,
}

impl ConsoleLogger {
    /// Open a console logger using the process environment (`VLC_VERBOSE`) and `stderr` TTY check.
    ///
    /// Returns `None` when quiet mode is enabled or computed verbosity is `< 0`, matching `Open()`.
    pub fn open(config: &ConsoleLoggerConfig) -> Option<Self> {
        let env_verbose = std::env::var("VLC_VERBOSE").ok();
        let is_tty = io::stderr().is_terminal();
        Self::open_with_context(config, env_verbose.as_deref(), is_tty)
    }

    /// Deterministic counterpart to [`Self::open`] with explicit `VLC_VERBOSE` and `isatty` inputs.
    pub fn open_with_context(
        config: &ConsoleLoggerConfig,
        env_vlc_verbose: Option<&str>,
        stderr_is_tty: bool,
    ) -> Option<Self> {
        let mut verbosity: i32 = -1;

        if !config.quiet {
            verbosity = match env_vlc_verbose {
                Some(raw) => c_atoi(raw),
                None => config.verbose,
            };
        }

        if verbosity < 0 {
            return None;
        }

        verbosity = verbosity.saturating_add(VLC_MSG_ERR).min(VLC_MSG_DBG);

        let mode = if stderr_is_tty && config.color {
            ConsoleColorMode::Color
        } else {
            ConsoleColorMode::Gray
        };

        Some(Self { verbosity, mode })
    }

    /// Effective verbosity threshold (`VLC_MSG_ERR..=VLC_MSG_DBG`).
    pub const fn verbosity(&self) -> i32 {
        self.verbosity
    }

    /// Selected output mode (`Color` or `Gray`).
    pub const fn mode(&self) -> ConsoleColorMode {
        self.mode
    }

    /// Returns `true` if a message of `msg_type` will be emitted at the configured verbosity.
    pub const fn accepts(&self, msg_type: VlcLogType) -> bool {
        self.verbosity >= msg_type.as_i32()
    }

    /// Format a single log line (including trailing `\n`) into `out`.
    ///
    /// Does nothing if `self.verbosity < msg_type`.
    pub fn format_into(
        &self,
        out: &mut impl fmt::Write,
        msg_type: VlcLogType,
        meta: &VlcLogMeta<'_>,
        message: fmt::Arguments<'_>,
    ) -> fmt::Result {
        if !self.accepts(msg_type) {
            return Ok(());
        }

        let idx = msg_type.as_index();
        match self.mode {
            ConsoleColorMode::Color => {
                write!(
                    out,
                    "[{}{:0width$x}{}] ",
                    ANSI_GREEN,
                    meta.object_id,
                    ANSI_GRAY,
                    width = PTR_WIDTH
                )?;
                if let Some(header) = meta.header {
                    write!(out, "[{header}] ")?;
                }
                writeln!(
                    out,
                    "{} {}{}: {}{}{}",
                    meta.module,
                    meta.object_type,
                    MSG_TYPE[idx],
                    MSG_COLOR[idx],
                    message,
                    ANSI_GRAY
                )
            }
            ConsoleColorMode::Gray => {
                write!(out, "[{:0width$x}] ", meta.object_id, width = PTR_WIDTH)?;
                if let Some(header) = meta.header {
                    write!(out, "[{header}] ")?;
                }
                writeln!(
                    out,
                    "{} {}{}: {}",
                    meta.module, meta.object_type, MSG_TYPE[idx], message
                )
            }
        }
    }

    /// Write a log line to an arbitrary [`Write`] sink (`LogConsoleColor` / `LogConsoleGray`).
    pub fn write_to<W: Write>(
        &self,
        writer: &mut W,
        msg_type: VlcLogType,
        meta: &VlcLogMeta<'_>,
        message: fmt::Arguments<'_>,
    ) -> VlcResult<()> {
        if !self.accepts(msg_type) {
            return Ok(());
        }

        let mut line = String::new();
        self.format_into(&mut line, msg_type, meta, message)
            .map_err(|e| VlcError::Generic(e.to_string()))?;
        writer
            .write_all(line.as_bytes())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    /// Write a log line to `stderr` while holding `stderr().lock()` (replacing `flockfile`/`funlockfile`).
    pub fn log_stderr(
        &self,
        msg_type: VlcLogType,
        meta: &VlcLogMeta<'_>,
        message: fmt::Arguments<'_>,
    ) -> VlcResult<()> {
        if !self.accepts(msg_type) {
            return Ok(());
        }

        let mut line = String::new();
        self.format_into(&mut line, msg_type, meta, message)
            .map_err(|e| VlcError::Generic(e.to_string()))?;
        let stderr = io::stderr();
        let mut lock = stderr.lock();
        lock.write_all(line.as_bytes())
            .map_err(|e| VlcError::Io(e.to_string()))
    }
}

/// Functional alias matching upstream `Open()` signature semantics.
pub fn open_console_logger(
    config: &ConsoleLoggerConfig,
    env_vlc_verbose: Option<&str>,
    stderr_is_tty: bool,
) -> Option<ConsoleLogger> {
    ConsoleLogger::open_with_context(config, env_vlc_verbose, stderr_is_tty)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_meta() -> VlcLogMeta<'static> {
        VlcLogMeta::new(0x12ab, "decoder", "avcodec", Some("main"))
    }

    #[test]
    fn open_respects_quiet_env_and_clamping() {
        let quiet_cfg = ConsoleLoggerConfig {
            quiet: true,
            verbose: 2,
            color: true,
        };
        assert!(open_console_logger(&quiet_cfg, Some("2"), true).is_none());

        let neg_cfg = ConsoleLoggerConfig {
            quiet: false,
            verbose: -1,
            color: true,
        };
        assert!(open_console_logger(&neg_cfg, None, true).is_none());

        let env_override = open_console_logger(&neg_cfg, Some("1"), true).unwrap();
        assert_eq!(env_override.verbosity(), VLC_MSG_WARN);
        assert_eq!(env_override.mode(), ConsoleColorMode::Color);

        let clamped = open_console_logger(&neg_cfg, Some("99"), false).unwrap();
        assert_eq!(clamped.verbosity(), VLC_MSG_DBG);
        assert_eq!(clamped.mode(), ConsoleColorMode::Gray);
    }

    #[test]
    fn verbosity_filtering_suppresses_higher_levels() {
        let cfg = ConsoleLoggerConfig {
            quiet: false,
            verbose: 0,
            color: false,
        };
        let logger = open_console_logger(&cfg, None, false).unwrap();
        assert_eq!(logger.verbosity(), VLC_MSG_ERR);
        assert!(logger.accepts(VlcLogType::Info));
        assert!(logger.accepts(VlcLogType::Error));
        assert!(!logger.accepts(VlcLogType::Warning));
        assert!(!logger.accepts(VlcLogType::Debug));

        let mut buf = Vec::new();
        logger
            .write_to(
                &mut buf,
                VlcLogType::Warning,
                &sample_meta(),
                format_args!("should be filtered"),
            )
            .unwrap();
        assert!(buf.is_empty());
    }

    #[test]
    fn gray_and_color_formatting_match_upstream() {
        let meta = sample_meta();
        let cfg = ConsoleLoggerConfig {
            quiet: false,
            verbose: 2,
            color: true,
        };

        let gray = open_console_logger(&cfg, None, false).unwrap();
        let mut gray_out = Vec::new();
        gray.write_to(
            &mut gray_out,
            VlcLogType::Error,
            &meta,
            format_args!("failed {}", 42),
        )
        .unwrap();
        let expected_id = format!("{:0width$x}", 0x12ab_usize, width = PTR_WIDTH);
        assert_eq!(
            String::from_utf8(gray_out).unwrap(),
            format!("[{expected_id}] [main] avcodec decoder error: failed 42\n")
        );

        let color = open_console_logger(&cfg, None, true).unwrap();
        let mut color_out = Vec::new();
        color
            .write_to(
                &mut color_out,
                VlcLogType::Warning,
                &VlcLogMeta::new(0x12ab, "demux", "mp4", None),
                format_args!("truncated box"),
            )
            .unwrap();
        assert_eq!(
            String::from_utf8(color_out).unwrap(),
            format!(
                "[{ANSI_GREEN}{expected_id}{ANSI_GRAY}] mp4 demux warning: {ANSI_YELLOW}truncated box{ANSI_GRAY}\n",
                ANSI_GREEN = ANSI_GREEN,
                ANSI_GRAY = ANSI_GRAY,
                ANSI_YELLOW = ANSI_YELLOW,
            )
        );
    }

    #[test]
    fn config_from_vars_and_c_atoi_work() {
        let mut vars = HashMap::new();
        vars.insert("quiet".to_string(), VlcValue::Bool(false));
        vars.insert("verbose".to_string(), VlcValue::Int(2));
        vars.insert("color".to_string(), VlcValue::Bool(true));

        let cfg = ConsoleLoggerConfig::from_vars(&vars);
        assert!(!cfg.quiet);
        assert_eq!(cfg.verbose, 2);
        assert!(cfg.color);

        assert_eq!(c_atoi("  +2abc"), 2);
        assert_eq!(c_atoi(" -1"), -1);
        assert_eq!(c_atoi("invalid"), 0);
    }
}
