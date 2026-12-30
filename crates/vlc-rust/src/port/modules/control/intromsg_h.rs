//! Pure-Rust port of `videolan/vlc` `modules/control/intromsg.h`.
//!
//! Upstream provenance:
//! - File: `modules/control/intromsg.h`
//! - Copyright (C) 1999-2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides the console introduction banner (`intf_consoleIntroMsg`) and
//! Cygwin/Wine `PWD` console-allocation check used by Windows control
//! interface modules.

use std::fmt;
use std::io::{self, Write};

use crate::prelude::*;

/// Default version banner string passed as `VERSION_MESSAGE`.
pub const DEFAULT_VERSION_MESSAGE: &str = env!("CARGO_PKG_VERSION");

/// Default copyright notice passed as `COPYRIGHT_MESSAGE`.
pub const DEFAULT_COPYRIGHT_MESSAGE: &str =
    "Copyright (C) 1999-2015 VLC authors and VideoLAN";

/// Exact GUI fallback warning emitted by `intf_consoleIntroMsg`.
pub const GUI_FALLBACK_WARNING: &str =
    "\nWarning: if you cannot access the GUI anymore, open a command-line window, go to the directory where you installed VLC and run \"vlc -I qt\"\n";

/// Environment variable checked to detect Cygwin shells or Wine.
pub const SHELL_ENV_VAR: &str = "PWD";

/// Windows console output device path used for `stdout` / `stderr` rebinding.
pub const CONSOLE_OUT_DEVICE: &str = "CONOUT$";

/// Windows console input device path used for `stdin` rebinding.
pub const CONSOLE_IN_DEVICE: &str = "CONIN$";

/// Standard stream target to rebind after `AllocConsole()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StdStream {
    Stdout,
    Stderr,
    Stdin,
}

/// File open mode matching `freopen` in `intromsg.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamOpenMode {
    Read,
    Write,
}

/// Rebind specification matching the three `freopen(...)` calls in `intromsg.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConsoleStreamRebind {
    pub stream: StdStream,
    pub device: &'static str,
    pub mode: StreamOpenMode,
}

/// Exact sequence of `freopen` stream rebinds performed when `PWD` is unset.
pub const CONSOLE_REBINDS: [ConsoleStreamRebind; 3] = [
    ConsoleStreamRebind {
        stream: StdStream::Stdout,
        device: CONSOLE_OUT_DEVICE,
        mode: StreamOpenMode::Write,
    },
    ConsoleStreamRebind {
        stream: StdStream::Stderr,
        device: CONSOLE_OUT_DEVICE,
        mode: StreamOpenMode::Write,
    },
    ConsoleStreamRebind {
        stream: StdStream::Stdin,
        device: CONSOLE_IN_DEVICE,
        mode: StreamOpenMode::Read,
    },
];

/// Outcome of the `PWD` / console attachment step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConsoleAttachStatus {
    /// `PWD` was set (Cygwin shell or Wine); console allocation was skipped.
    SkippedShellDetected,
    /// `PWD` was unset and the console allocation + stream rebind succeeded.
    Attached,
}

/// Configuration for formatting the control-interface intro banner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntroMsgConfig {
    pub version_message: String,
    pub copyright_message: String,
    pub gui_warning_message: String,
}

impl Default for IntroMsgConfig {
    fn default() -> Self {
        Self {
            version_message: DEFAULT_VERSION_MESSAGE.to_owned(),
            copyright_message: DEFAULT_COPYRIGHT_MESSAGE.to_owned(),
            gui_warning_message: GUI_FALLBACK_WARNING.to_owned(),
        }
    }
}

impl IntroMsgConfig {
    /// Creates an intro banner configuration with explicit version and copyright strings.
    pub fn new(version_message: impl Into<String>, copyright_message: impl Into<String>) -> Self {
        Self {
            version_message: version_message.into(),
            copyright_message: copyright_message.into(),
            gui_warning_message: GUI_FALLBACK_WARNING.to_owned(),
        }
    }

    /// Formats the three `msg_rc` lines emitted by `intf_consoleIntroMsg`.
    pub fn format_messages(&self) -> [String; 3] {
        [
            format!("VLC media player - {}", self.version_message),
            self.copyright_message.clone(),
            self.gui_warning_message.clone(),
        ]
    }
}

/// Summary returned by [`intf_console_intro_msg`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntroMsgReport {
    pub attach_status: ConsoleAttachStatus,
    pub emitted_messages: [String; 3],
}

/// Receiver for `msg_rc(...)` lines emitted by the control interface.
pub trait RcMessageSink {
    /// Emits a single RC console message line.
    fn msg_rc(&mut self, msg: &str) -> VlcResult<()>;
}

/// Collects emitted `msg_rc` lines in memory.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VecRcSink {
    pub messages: Vec<String>,
}

impl VecRcSink {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RcMessageSink for VecRcSink {
    fn msg_rc(&mut self, msg: &str) -> VlcResult<()> {
        self.messages.push(msg.to_owned());
        Ok(())
    }
}

/// Writes emitted `msg_rc` lines to any `std::io::Write` stream.
pub struct WriterRcSink<W: Write> {
    writer: W,
}

impl<W: Write> WriterRcSink<W> {
    pub fn new(writer: W) -> Self {
        Self { writer }
    }

    pub fn into_inner(self) -> W {
        self.writer
    }
}

impl<W: Write> fmt::Debug for WriterRcSink<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WriterRcSink").finish_non_exhaustive()
    }
}

impl<W: Write> RcMessageSink for WriterRcSink<W> {
    fn msg_rc(&mut self, msg: &str) -> VlcResult<()> {
        writeln!(self.writer, "{msg}").map_err(|e| VlcError::Io(e.to_string()))
    }
}

/// Abstraction over environment probing and console attachment (`AllocConsole` + `freopen`).
pub trait ConsoleHost {
    /// Returns `true` if the named environment variable is present (mirrors `getenv(name) != NULL`).
    fn has_env(&self, name: &str) -> bool;

    /// Allocates a console and applies [`CONSOLE_REBINDS`] to stdio streams.
    fn alloc_and_reopen_console(&mut self, rebinds: &[ConsoleStreamRebind]) -> VlcResult<()>;
}

/// Process-environment implementation backed by `std::env::var_os`.
///
/// Because `AllocConsole` and `freopen` are Win32 C-runtime operations without a
/// safe pure-Rust standard library equivalent, `alloc_and_reopen_console` validates
/// the rebind specification and returns `Ok(())` when `stdout`/`stderr` are used
/// via Rust's standard streams, or an error if the rebind table is empty.
#[derive(Debug, Default, Clone, Copy)]
pub struct StdConsoleHost;

impl ConsoleHost for StdConsoleHost {
    fn has_env(&self, name: &str) -> bool {
        std::env::var_os(name).is_some()
    }

    fn alloc_and_reopen_console(&mut self, rebinds: &[ConsoleStreamRebind]) -> VlcResult<()> {
        if rebinds.is_empty() {
            return Err(VlcError::InvalidArg(
                "console rebind list must not be empty".to_owned(),
            ));
        }
        // Standard Rust stdio handles are already initialized by the runtime;
        // explicit Win32 AllocConsole/freopen is intentionally omitted in pure safe Rust.
        let _ = io::stdout().flush();
        Ok(())
    }
}

/// Returns `true` when `PWD` is unset, matching `getenv("PWD") == NULL` in `intromsg.h`.
pub fn should_alloc_console(host: &dyn ConsoleHost) -> bool {
    !host.has_env(SHELL_ENV_VAR)
}

/// Ports `intf_consoleIntroMsg(intf_thread_t *p_intf)` from `modules/control/intromsg.h`.
///
/// 1. Checks whether `PWD` is unset (detecting non-Cygwin / non-Wine Windows launches).
///    If unset, invokes [`ConsoleHost::alloc_and_reopen_console`] with [`CONSOLE_REBINDS`].
/// 2. Emits the three `msg_rc` introduction messages via `sink`:
///    - `"VLC media player - <VERSION_MESSAGE>"`
///    - `"<COPYRIGHT_MESSAGE>"`
///    - [`GUI_FALLBACK_WARNING`]
pub fn intf_console_intro_msg(
    host: &mut dyn ConsoleHost,
    sink: &mut dyn RcMessageSink,
    config: &IntroMsgConfig,
) -> VlcResult<IntroMsgReport> {
    let attach_status = if should_alloc_console(host) {
        host.alloc_and_reopen_console(&CONSOLE_REBINDS)?;
        ConsoleAttachStatus::Attached
    } else {
        ConsoleAttachStatus::SkippedShellDetected
    };

    let emitted_messages = config.format_messages();
    for msg in &emitted_messages {
        sink.msg_rc(msg)?;
    }

    Ok(IntroMsgReport {
        attach_status,
        emitted_messages,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockConsoleHost {
        has_pwd: bool,
        alloc_calls: usize,
        recorded_rebinds: Vec<ConsoleStreamRebind>,
        fail_alloc: bool,
    }

    impl ConsoleHost for MockConsoleHost {
        fn has_env(&self, name: &str) -> bool {
            name == SHELL_ENV_VAR && self.has_pwd
        }

        fn alloc_and_reopen_console(&mut self, rebinds: &[ConsoleStreamRebind]) -> VlcResult<()> {
            self.alloc_calls += 1;
            if self.fail_alloc {
                return Err(VlcError::Io("AllocConsole failed".to_owned()));
            }
            self.recorded_rebinds.extend_from_slice(rebinds);
            Ok(())
        }
    }

    #[test]
    fn allocates_console_and_emits_banner_when_pwd_unset() {
        let mut host = MockConsoleHost {
            has_pwd: false,
            ..Default::default()
        };
        let mut sink = VecRcSink::new();
        let cfg = IntroMsgConfig::new("4.0.0-dev", "Copyright (C) 1999-2015 VLC authors");

        let report = intf_console_intro_msg(&mut host, &mut sink, &cfg)
            .expect("intro message should succeed");

        assert_eq!(report.attach_status, ConsoleAttachStatus::Attached);
        assert_eq!(host.alloc_calls, 1);
        assert_eq!(host.recorded_rebinds.as_slice(), &CONSOLE_REBINDS);
        assert_eq!(
            sink.messages,
            vec![
                "VLC media player - 4.0.0-dev",
                "Copyright (C) 1999-2015 VLC authors",
                GUI_FALLBACK_WARNING,
            ]
        );
    }

    #[test]
    fn skips_console_alloc_when_pwd_present() {
        let mut host = MockConsoleHost {
            has_pwd: true,
            ..Default::default()
        };
        let mut sink = VecRcSink::new();
        let cfg = IntroMsgConfig::default();

        let report = intf_console_intro_msg(&mut host, &mut sink, &cfg)
            .expect("intro message should succeed with PWD set");

        assert_eq!(
            report.attach_status,
            ConsoleAttachStatus::SkippedShellDetected
        );
        assert_eq!(host.alloc_calls, 0);
        assert!(host.recorded_rebinds.is_empty());
        assert_eq!(sink.messages.len(), 3);
        assert!(sink.messages[2].contains("vlc -I qt"));
    }

    #[test]
    fn propagates_console_alloc_failure_without_emitting_messages() {
        let mut host = MockConsoleHost {
            has_pwd: false,
            fail_alloc: true,
            ..Default::default()
        };
        let mut sink = VecRcSink::new();
        let cfg = IntroMsgConfig::default();

        let err = intf_console_intro_msg(&mut host, &mut sink, &cfg)
            .expect_err("failed AllocConsole should return error");

        assert!(matches!(err, VlcError::Io(_)));
        assert_eq!(host.alloc_calls, 1);
        assert!(sink.messages.is_empty());
    }

    #[test]
    fn writer_sink_writes_all_three_lines() {
        let mut host = MockConsoleHost {
            has_pwd: true,
            ..Default::default()
        };
        let mut sink = WriterRcSink::new(Vec::<u8>::new());
        let cfg = IntroMsgConfig::new("3.0.21", "Copyright VideoLAN");

        intf_console_intro_msg(&mut host, &mut sink, &cfg).expect("writer sink should succeed");
        let output = String::from_utf8(sink.into_inner()).expect("valid UTF-8");

        assert!(output.starts_with("VLC media player - 3.0.21\nCopyright VideoLAN\n"));
        assert!(output.contains("\"vlc -I qt\""));
    }
}
