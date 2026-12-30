//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/vlc-qt-check.cpp`
//! ("run-time Qt availability test").
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/vlc-qt-check.cpp`
//! - Copyright © 2018 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! In upstream VLC, `vlc-qt-check` is a small standalone probe binary that:
//! 1. Registers a custom Qt message handler (`messageOutput`) which writes fatal
//!    Qt diagnostics (`QtFatalMsg`) to `stderr` and exits with status `1`.
//! 2. Pulls in static Qt / QML plugin descriptors from `plugins.hpp`.
//! 3. Instantiates `QApplication app(argc, argv)` to verify at runtime that a
//!    usable Qt platform plugin and GUI environment can be initialized.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::io::Write;

use crate::prelude::*;

/// Exit status returned by `vlc-qt-check` when Qt initializes cleanly.
pub const EXIT_SUCCESS_QT: i32 = 0;

/// Exit status passed to `exit(1)` by `messageOutput` on `QtFatalMsg`.
pub const EXIT_FAILURE_QT_FATAL: i32 = 1;

/// Mirror of Qt's `QtMsgType` enum used by `qInstallMessageHandler`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtMsgType {
    /// `QtDebugMsg`
    Debug,
    /// `QtWarningMsg`
    Warning,
    /// `QtCriticalMsg`
    Critical,
    /// `QtFatalMsg`
    Fatal,
    /// `QtInfoMsg`
    Info,
}

impl fmt::Display for QtMsgType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Debug => "QtDebugMsg",
            Self::Warning => "QtWarningMsg",
            Self::Critical => "QtCriticalMsg",
            Self::Fatal => "QtFatalMsg",
            Self::Info => "QtInfoMsg",
        };
        f.write_str(label)
    }
}

/// Mirror of `QMessageLogContext` passed to `messageOutput`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MessageLogContext {
    pub version: i32,
    pub line: i32,
    pub file: Option<String>,
    pub function: Option<String>,
    pub category: String,
}

impl MessageLogContext {
    /// Creates a default log context with category `"default"`.
    pub fn new() -> Self {
        Self {
            version: 2,
            line: 0,
            file: None,
            function: None,
            category: String::from("default"),
        }
    }
}

/// Outcome of handling a Qt log message in `message_output`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MessageAction {
    /// Message was ignored/non-fatal; execution continues.
    Continue,
    /// `QtFatalMsg` was emitted to stderr and the probe must terminate with `EXIT_FAILURE_QT_FATAL`.
    ExitFatal(i32),
}

/// Pure-Rust equivalent of upstream `static void messageOutput(QtMsgType, const QMessageLogContext &, const QString &)`.
///
/// Only `QtMsgType::Fatal` (`QtFatalMsg`) writes `msg` followed by a newline to
/// `stderr_sink` and signals `MessageAction::ExitFatal(EXIT_FAILURE_QT_FATAL)`;
/// all other message severities are suppressed, matching upstream behavior.
pub fn message_output(
    msg_type: QtMsgType,
    _context: &MessageLogContext,
    msg: &str,
    stderr_sink: &mut dyn Write,
) -> VlcResult<MessageAction> {
    if msg_type == QtMsgType::Fatal {
        writeln!(stderr_sink, "{msg}").map_err(|e| VlcError::Io(e.to_string()))?;
        stderr_sink.flush().map_err(|e| VlcError::Io(e.to_string()))?;
        return Ok(MessageAction::ExitFatal(EXIT_FAILURE_QT_FATAL));
    }
    Ok(MessageAction::Continue)
}

/// Qt linkage mode enforced by `plugins.hpp` (`QT_STATIC` vs `QT_SHARED`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtBuildMode {
    Static,
    Shared,
}

/// Kind of Qt plugin imported in `modules/gui/qt/plugins.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtPluginKind {
    /// `Q_IMPORT_PLUGIN(...)`
    Plugin,
    /// `Q_IMPORT_QML_PLUGIN(...)`
    QmlPlugin,
}

/// Target platform classification matching preprocessor guards in `plugins.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtTargetPlatform {
    Windows,
    MacOs,
    Linux,
    Emscripten,
    Ios,
    Other,
}

impl QtTargetPlatform {
    /// Detects the compiled host platform.
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(target_os = "emscripten") {
            Self::Emscripten
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else {
            Self::Other
        }
    }
}

/// Static plugin entry declared by `modules/gui/qt/plugins.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QtPluginDescriptor {
    pub name: &'static str,
    pub kind: QtPluginKind,
    pub platform: Option<QtTargetPlatform>,
}

/// Mandatory cross-platform static plugins imported in `plugins.hpp`.
pub const MANDATORY_STATIC_PLUGINS: &[QtPluginDescriptor] = &[
    QtPluginDescriptor {
        name: "QSvgIconPlugin",
        kind: QtPluginKind::Plugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QSvgPlugin",
        kind: QtPluginKind::Plugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QJpegPlugin",
        kind: QtPluginKind::Plugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QtQuick2Plugin",
        kind: QtPluginKind::QmlPlugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QtQuickControls2BasicStylePlugin",
        kind: QtPluginKind::QmlPlugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QtQuickControls2BasicStyleImplPlugin",
        kind: QtPluginKind::QmlPlugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QtQuickControls2ImplPlugin",
        kind: QtPluginKind::QmlPlugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QtQuickLayoutsPlugin",
        kind: QtPluginKind::QmlPlugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QtQuick_WindowPlugin",
        kind: QtPluginKind::QmlPlugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QtQuickTemplates2Plugin",
        kind: QtPluginKind::QmlPlugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QtQmlModelsPlugin",
        kind: QtPluginKind::QmlPlugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QtQmlPlugin",
        kind: QtPluginKind::QmlPlugin,
        platform: None,
    },
    QtPluginDescriptor {
        name: "QtQmlWorkerScriptPlugin",
        kind: QtPluginKind::QmlPlugin,
        platform: None,
    },
];

/// Platform-specific static plugins imported in `plugins.hpp`.
pub const PLATFORM_STATIC_PLUGINS: &[QtPluginDescriptor] = &[
    // _WIN32
    QtPluginDescriptor {
        name: "QModernWindowsStylePlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Windows),
    },
    QtPluginDescriptor {
        name: "QWindowsIntegrationPlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Windows),
    },
    // Q_OS_MACOS
    QtPluginDescriptor {
        name: "QMacStylePlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::MacOs),
    },
    QtPluginDescriptor {
        name: "QCocoaIntegrationPlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::MacOs),
    },
    // __linux__
    QtPluginDescriptor {
        name: "QXcbIntegrationPlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Linux),
    },
    QtPluginDescriptor {
        name: "QXcbGlxIntegrationPlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Linux),
    },
    QtPluginDescriptor {
        name: "QXcbEglIntegrationPlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Linux),
    },
    QtPluginDescriptor {
        name: "QWaylandEglPlatformIntegrationPlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Linux),
    },
    QtPluginDescriptor {
        name: "QWaylandIntegrationPlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Linux),
    },
    QtPluginDescriptor {
        name: "QWaylandXdgShellIntegrationPlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Linux),
    },
    QtPluginDescriptor {
        name: "QGtk3ThemePlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Linux),
    },
    QtPluginDescriptor {
        name: "QXdgDesktopPortalThemePlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Linux),
    },
    // __EMSCRIPTEN__
    QtPluginDescriptor {
        name: "QWasmIntegrationPlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Emscripten),
    },
    // Q_OS_IOS
    QtPluginDescriptor {
        name: "QIOSIntegrationPlugin",
        kind: QtPluginKind::Plugin,
        platform: Some(QtTargetPlatform::Ios),
    },
];

/// Collects the static Qt plugins active for `platform` when built with `QtBuildMode::Static`.
pub fn active_static_plugins(
    build_mode: QtBuildMode,
    platform: QtTargetPlatform,
) -> Vec<&'static QtPluginDescriptor> {
    if build_mode != QtBuildMode::Static {
        return Vec::new();
    }
    MANDATORY_STATIC_PLUGINS
        .iter()
        .chain(
            PLATFORM_STATIC_PLUGINS
                .iter()
                .filter(move |desc| desc.platform == Some(platform)),
        )
        .collect()
}

/// Environment snapshot used to evaluate Qt QPA availability without mutating process globals.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtCheckEnv {
    pub platform: QtTargetPlatform,
    pub build_mode: QtBuildMode,
    pub vars: BTreeMap<String, String>,
    pub available_qpa_plugins: Vec<String>,
}

impl Default for QtCheckEnv {
    fn default() -> Self {
        let platform = QtTargetPlatform::current();
        let available_qpa_plugins = match platform {
            QtTargetPlatform::Windows => vec!["windows".into(), "offscreen".into(), "minimal".into()],
            QtTargetPlatform::MacOs => vec!["cocoa".into(), "offscreen".into(), "minimal".into()],
            QtTargetPlatform::Linux => {
                vec!["wayland".into(), "xcb".into(), "offscreen".into(), "minimal".into()]
            }
            QtTargetPlatform::Emscripten => vec!["wasm".into(), "offscreen".into(), "minimal".into()],
            QtTargetPlatform::Ios => vec!["ios".into(), "offscreen".into(), "minimal".into()],
            QtTargetPlatform::Other => vec!["offscreen".into(), "minimal".into()],
        };
        Self {
            platform,
            build_mode: QtBuildMode::Shared,
            vars: BTreeMap::new(),
            available_qpa_plugins,
        }
    }
}

impl QtCheckEnv {
    /// Reads the current process environment into a `QtCheckEnv`.
    pub fn from_process() -> Self {
        let mut env = Self::default();
        for key in ["QT_QPA_PLATFORM", "DISPLAY", "WAYLAND_DISPLAY", "XDG_SESSION_TYPE"] {
            if let Ok(val) = std::env::var(key) {
                env.vars.insert(key.to_string(), val);
            }
        }
        env
    }

    /// Sets an environment variable in this snapshot.
    pub fn with_var(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.vars.insert(key.into(), value.into());
        self
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(|s| s.as_str()).filter(|s| !s.is_empty())
    }
}

/// Result of constructing `QApplication app(argc, argv)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtCheckReport {
    pub selected_qpa: String,
    pub build_mode: QtBuildMode,
    pub loaded_static_plugins: Vec<&'static str>,
    pub checked_at_tick: VlcTick,
}

/// Extracts `-platform <name>` or `-platform=<name>` from `argv`, matching `QGuiApplication` CLI parsing.
fn parse_cli_platform(args: &[&str]) -> VlcResult<Option<String>> {
    let mut iter = args.iter().skip(1);
    while let Some(&arg) = iter.next() {
        if arg == "-platform" || arg == "--platform" {
            let val = iter.next().ok_or_else(|| {
                VlcError::InvalidArg("qt.qpa.plugin: Missing argument for -platform".to_string())
            })?;
            return Ok(Some((*val).to_string()));
        }
        if let Some(rest) = arg
            .strip_prefix("-platform=")
            .or_else(|| arg.strip_prefix("--platform="))
        {
            if rest.is_empty() {
                return Err(VlcError::InvalidArg(
                    "qt.qpa.plugin: Empty argument for -platform=".to_string(),
                ));
            }
            return Ok(Some(rest.to_string()));
        }
    }
    Ok(None)
}

/// Resolves the QPA platform plugin candidates and verifies display connectivity,
/// mirroring `QApplication app(argc, argv)` startup checks.
fn resolve_qpa_plugin(args: &[&str], env: &QtCheckEnv) -> VlcResult<String> {
    let requested = if let Some(cli) = parse_cli_platform(args)? {
        Some(cli)
    } else {
        env.get("QT_QPA_PLATFORM").map(str::to_string)
    };

    let candidates: Vec<String> = match requested {
        Some(spec) => spec
            .split([';', ':'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        None => match env.platform {
            QtTargetPlatform::Windows => vec!["windows".into()],
            QtTargetPlatform::MacOs => vec!["cocoa".into()],
            QtTargetPlatform::Linux => {
                let mut list = Vec::new();
                if env.get("WAYLAND_DISPLAY").is_some() {
                    list.push("wayland".into());
                }
                if env.get("DISPLAY").is_some() {
                    list.push("xcb".into());
                }
                if list.is_empty() {
                    list.push("xcb".into());
                }
                list
            }
            QtTargetPlatform::Emscripten => vec!["wasm".into()],
            QtTargetPlatform::Ios => vec!["ios".into()],
            QtTargetPlatform::Other => vec!["offscreen".into()],
        },
    };

    if candidates.is_empty() {
        return Err(VlcError::Unsupported(
            "qt.qpa.plugin: Could not find the Qt platform plugin \"\" in \"\"".to_string(),
        ));
    }

    for candidate in &candidates {
        if !env.available_qpa_plugins.iter().any(|p| p == candidate) {
            continue;
        }
        match candidate.as_str() {
            "xcb" => {
                if env.get("DISPLAY").is_none() {
                    continue;
                }
                return Ok(candidate.clone());
            }
            "wayland" | "wayland-egl" => {
                if env.get("WAYLAND_DISPLAY").is_none() {
                    continue;
                }
                return Ok(candidate.clone());
            }
            _ => return Ok(candidate.clone()),
        }
    }

    let joined = candidates.join(", ");
    let available = env.available_qpa_plugins.join(", ");
    Err(VlcError::Generic(format!(
        "qt.qpa.plugin: Could not load the Qt platform plugin \"{joined}\" in \"\" even though it was found.\n\
         This application failed to start because no Qt platform plugin could be initialized. Reinstalling the application may fix this problem.\n\
         Available platform plugins are: {available}."
    )))
}

/// Runs the equivalent of `main(int argc, char *argv[])` in `vlc-qt-check.cpp`.
///
/// Installs `message_output`, initializes `QApplication` semantics against `args`
/// and `env`, routes any fatal initialization diagnostic through `message_output`
/// to `stderr_sink`, and returns `EXIT_SUCCESS_QT` (`0`) or `EXIT_FAILURE_QT_FATAL` (`1`).
pub fn run_qt_check(
    args: &[&str],
    env: &QtCheckEnv,
    stderr_sink: &mut dyn Write,
) -> i32 {
    let ctx = MessageLogContext::new();
    match check_qt_availability(args, env) {
        Ok(_) => EXIT_SUCCESS_QT,
        Err(err) => {
            let msg = err.to_string();
            match message_output(QtMsgType::Fatal, &ctx, &msg, stderr_sink) {
                Ok(MessageAction::ExitFatal(code)) => code,
                Ok(MessageAction::Continue) => EXIT_SUCCESS_QT,
                Err(_) => EXIT_FAILURE_QT_FATAL,
            }
        }
    }
}

/// Structured pure-Rust probe returning `QtCheckReport` on success or `VlcError`
/// on fatal initialization failure.
pub fn check_qt_availability(args: &[&str], env: &QtCheckEnv) -> VlcResult<QtCheckReport> {
    let selected_qpa = resolve_qpa_plugin(args, env)?;
    let loaded_static_plugins = active_static_plugins(env.build_mode, env.platform)
        .into_iter()
        .map(|d| d.name)
        .collect();
    Ok(QtCheckReport {
        selected_qpa,
        build_mode: env.build_mode,
        loaded_static_plugins,
        checked_at_tick: VLC_TICK_0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_output_only_aborts_on_fatal() {
        let ctx = MessageLogContext::new();
        let mut err_buf = Vec::new();

        for non_fatal in [
            QtMsgType::Debug,
            QtMsgType::Info,
            QtMsgType::Warning,
            QtMsgType::Critical,
        ] {
            let action = message_output(non_fatal, &ctx, "non-fatal notice", &mut err_buf)
                .expect("write succeeds");
            assert_eq!(action, MessageAction::Continue);
        }
        assert!(err_buf.is_empty(), "non-fatal messages must not emit to stderr");

        let fatal_action =
            message_output(QtMsgType::Fatal, &ctx, "could not connect to display", &mut err_buf)
                .expect("write succeeds");
        assert_eq!(fatal_action, MessageAction::ExitFatal(EXIT_FAILURE_QT_FATAL));
        assert_eq!(
            String::from_utf8_lossy(&err_buf),
            "could not connect to display\n"
        );
    }

    #[test]
    fn linux_probe_fails_without_display_and_succeeds_with_display() {
        let env_no_display = QtCheckEnv {
            platform: QtTargetPlatform::Linux,
            build_mode: QtBuildMode::Shared,
            vars: BTreeMap::new(),
            available_qpa_plugins: vec!["xcb".into(), "wayland".into(), "offscreen".into()],
        };
        let mut stderr = Vec::new();
        let code = run_qt_check(&["vlc-qt-check"], &env_no_display, &mut stderr);
        assert_eq!(code, EXIT_FAILURE_QT_FATAL);
        assert!(!stderr.is_empty());

        let env_x11 = env_no_display.clone().with_var("DISPLAY", ":0");
        stderr.clear();
        let code_ok = run_qt_check(&["vlc-qt-check"], &env_x11, &mut stderr);
        assert_eq!(code_ok, EXIT_SUCCESS_QT);
        assert!(stderr.is_empty());

        let report = check_qt_availability(&["vlc-qt-check"], &env_x11).expect("probe succeeds");
        assert_eq!(report.selected_qpa, "xcb");
        assert!(report.loaded_static_plugins.is_empty());
    }

    #[test]
    fn cli_platform_override_and_static_plugins_match_plugins_hpp() {
        let env = QtCheckEnv {
            platform: QtTargetPlatform::Windows,
            build_mode: QtBuildMode::Static,
            vars: BTreeMap::new(),
            available_qpa_plugins: vec!["windows".into(), "offscreen".into()],
        };

        let report = check_qt_availability(&["vlc-qt-check", "-platform", "offscreen"], &env)
            .expect("offscreen plugin is available");
        assert_eq!(report.selected_qpa, "offscreen");
        assert!(report.loaded_static_plugins.contains(&"QSvgIconPlugin"));
        assert!(report.loaded_static_plugins.contains(&"QWindowsIntegrationPlugin"));
        assert!(!report.loaded_static_plugins.contains(&"QXcbIntegrationPlugin"));

        let missing_arg = check_qt_availability(&["vlc-qt-check", "-platform"], &env);
        assert!(matches!(missing_arg, Err(VlcError::InvalidArg(_))));
    }
}
