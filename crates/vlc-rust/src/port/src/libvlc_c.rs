//! Pure-Rust port of `videolan/vlc` `src/libvlc.c` (and associated internal
//! lifecycle declarations from `src/libvlc.h` / `lib/libvlc_internal.h`).
//!
//! Original C source: `videolan/vlc` — `src/libvlc.c`
//! Copyright (C) 1998-2008 VLC authors and VideoLAN
//! Authors: Vincent Seguin, Samuel Hocevar, Gildas Bazin, Derk-Jan Hartman,
//!          Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Package metadata constants matching VLC build configuration.
pub const VLC_PACKAGE_NAME: &str = "vlc";
pub const VLC_PACKAGE_VERSION: &str = "4.0.0-dev";
pub const VLC_APP_ID: &str = "org.VideoLAN.VLC";
pub const VLC_CHANGESET: &str = "rust-port";

/// Variable flag bit matching `VLC_VAR_DOINHERIT`.
pub const VLC_VAR_DOINHERIT: u32 = 0x8000;

/// Input option trust flag matching `VLC_INPUT_OPTION_TRUSTED`.
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x0002;

/// Variable type tag matching `VLC_VAR_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVarType {
    Void,
    Bool,
    Integer,
    String,
    Float,
    Coords,
    Address,
}

/// Stored variable entry on a VLC object.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVarEntry {
    pub var_type: VlcVarType,
    pub value: VlcValue,
    pub do_inherit: bool,
}

/// Dynamic variable table for a VLC object (`var_Create` / `var_Set*` / `var_Inherit*`).
#[derive(Debug, Clone, Default)]
pub struct VlcObjectVars {
    entries: HashMap<String, VlcVarEntry>,
}

impl VlcObjectVars {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create(&mut self, name: &str, var_type: VlcVarType, do_inherit: bool) {
        let default_val = match var_type {
            VlcVarType::Void => VlcValue::Void,
            VlcVarType::Bool => VlcValue::Bool(false),
            VlcVarType::Integer | VlcVarType::Address => VlcValue::Int(0),
            VlcVarType::String => VlcValue::String(String::new()),
            VlcVarType::Float => VlcValue::Float(0.0),
            VlcVarType::Coords => VlcValue::Coords { x: 0, y: 0 },
        };
        self.entries
            .entry(name.to_string())
            .and_modify(|e| {
                e.var_type = var_type;
                e.do_inherit = do_inherit;
            })
            .or_insert(VlcVarEntry {
                var_type,
                value: default_val,
                do_inherit,
            });
    }

    pub fn set(&mut self, name: &str, value: VlcValue) {
        let var_type = match &value {
            VlcValue::Bool(_) => VlcVarType::Bool,
            VlcValue::Int(_) => VlcVarType::Integer,
            VlcValue::Float(_) => VlcVarType::Float,
            VlcValue::String(_) => VlcVarType::String,
            VlcValue::Coords { .. } => VlcVarType::Coords,
            VlcValue::Void => VlcVarType::Void,
        };
        self.entries
            .entry(name.to_string())
            .and_modify(|e| {
                e.value = value.clone();
            })
            .or_insert(VlcVarEntry {
                var_type,
                value,
                do_inherit: false,
            });
    }

    pub fn set_string(&mut self, name: &str, val: impl Into<String>) {
        self.set(name, VlcValue::String(val.into()));
    }

    pub fn set_bool(&mut self, name: &str, val: bool) {
        self.set(name, VlcValue::Bool(val));
    }

    pub fn set_integer(&mut self, name: &str, val: i64) {
        self.set(name, VlcValue::Int(val));
    }

    pub fn get(&self, name: &str) -> Option<&VlcVarEntry> {
        self.entries.get(name)
    }

    pub fn inherit_bool(&self, name: &str) -> bool {
        match self.entries.get(name).map(|e| &e.value) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn inherit_integer(&self, name: &str) -> i64 {
        match self.entries.get(name).map(|e| &e.value) {
            Some(VlcValue::Int(i)) => *i,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    pub fn inherit_string(&self, name: &str) -> Option<String> {
        match self.entries.get(name).map(|e| &e.value) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }
}

/// Log severity levels mirroring VLC's `msg_*` macros.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogLevel {
    Dbg,
    Info,
    Warn,
    Err,
}

/// Single log message emitted during LibVLC initialization or cleanup.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogRecord {
    pub level: VlcLogLevel,
    pub message: String,
}

/// In-memory logger state replacing C `vlc_LogPreinit` / `vlc_LogInit` / `vlc_LogDestroy`.
#[derive(Debug, Clone, Default)]
pub struct VlcLogger {
    pub preinitialized: bool,
    pub initialized: bool,
    pub destroyed: bool,
    pub records: Vec<VlcLogRecord>,
}

impl VlcLogger {
    pub fn log(&mut self, level: VlcLogLevel, message: impl Into<String>) {
        if !self.destroyed {
            self.records.push(VlcLogRecord {
                level,
                message: message.into(),
            });
        }
    }
}

/// Exit callback registration (`vlc_exit_t` / `libvlc_SetExitHandler`).
pub type ExitCallbackFn = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub struct VlcExit {
    inner: Mutex<VlcExitInner>,
}

#[derive(Default)]
struct VlcExitInner {
    handler: Option<ExitCallbackFn>,
    triggered_count: u64,
}

impl std::fmt::Debug for VlcExit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VlcExit")
            .field("has_handler", &guard.handler.is_some())
            .field("triggered_count", &guard.triggered_count)
            .finish()
    }
}

impl VlcExit {
    pub fn init(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.handler = None;
        guard.triggered_count = 0;
    }

    pub fn set_handler(&self, handler: Option<ExitCallbackFn>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.handler = handler;
    }

    pub fn trigger(&self) {
        let cb = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.triggered_count += 1;
            guard.handler.clone()
        };
        if let Some(f) = cb {
            f();
        }
    }

    pub fn triggered_count(&self) -> u64 {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .triggered_count
    }
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Action taken when media stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistMediaStoppedAction {
    #[default]
    Continue,
    Stop,
    Exit,
}

/// Playlist preparsing policy (`enum vlc_playlist_preparsing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPreparsing {
    #[default]
    Disabled,
    Enabled,
    Collapse,
    Recursive,
}

/// Player configuration synchronized with the main playlist (`vlc_player_t` subset).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerState {
    pub start_paused: bool,
    pub pause_on_cork: bool,
    pub play_and_pause: bool,
    pub repeat_count: u32,
}

/// Media item queued into an interface/playlist (`intf_InsertItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcQueuedItem {
    pub mrl: String,
    pub options: Vec<String>,
    pub flags: u32,
}

/// Mutable inner state of `VlcPlaylist` protected by its lock.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlaylistInner {
    pub preparsing: VlcPlaylistPreparsing,
    pub max_threads: i32,
    pub default_timeout: VlcTick,
    pub playback_order: VlcPlaylistPlaybackOrder,
    pub playback_repeat: VlcPlaylistPlaybackRepeat,
    pub media_stopped_action: VlcPlaylistMediaStoppedAction,
    pub player: VlcPlayerState,
}

/// Main VLC playlist (`vlc_playlist_t`).
#[derive(Debug)]
pub struct VlcPlaylist {
    inner: Mutex<VlcPlaylistInner>,
}

impl VlcPlaylist {
    pub fn new(
        preparsing: VlcPlaylistPreparsing,
        max_threads: i32,
        default_timeout: VlcTick,
    ) -> Self {
        Self {
            inner: Mutex::new(VlcPlaylistInner {
                preparsing,
                max_threads,
                default_timeout,
                playback_order: VlcPlaylistPlaybackOrder::Normal,
                playback_repeat: VlcPlaylistPlaybackRepeat::None,
                media_stopped_action: VlcPlaylistMediaStoppedAction::Continue,
                player: VlcPlayerState::default(),
            }),
        }
    }

    /// Executes `f` while holding the playlist/player shared lock.
    pub fn with_lock<R>(&self, f: impl FnOnce(&mut VlcPlaylistInner) -> R) -> R {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    pub fn snapshot(&self) -> VlcPlaylistInner {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Lifecycle state of a `LibvlcInt` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcLifecycleState {
    Created,
    Initialized,
    CleanedUp,
    Destroyed,
}

/// Result of `libvlc_InternalInit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcInitOutcome {
    Initialized,
    HelpPrinted,
}

/// Subsystem initialization and resource-tracking flags for `LibvlcInt`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibvlcSubsystemState {
    pub system_initialized: bool,
    pub module_bank_refcount: usize,
    pub threads_setup: bool,
    pub plugins_loaded: bool,
    pub config_loaded: bool,
    pub config_auto_saved: bool,
    pub dialog_initialized: bool,
    pub keystore_initialized: bool,
    pub cpu_dumped: bool,
    pub actions_initialized: bool,
    pub media_source_provider_active: bool,
    pub media_library_active: bool,
    pub vlm_active: bool,
    pub vlm_conf_path: Option<String>,
    pub tracer_name: Option<String>,
    pub system_configured_args: Vec<String>,
    pub gettext_domain_bound: bool,
}

/// Private LibVLC instance data (`libvlc_priv_t`).
#[derive(Debug, Default)]
pub struct LibvlcPriv {
    pub lock: Mutex<()>,
    pub interfaces: Vec<String>,
    pub main_playlist: Mutex<Option<Arc<VlcPlaylist>>>,
    pub p_vlm: Option<String>,
    pub media_source_provider: bool,
    pub p_media_library: bool,
    pub tracer: Option<String>,
    pub exit: VlcExit,
}

/// Internal LibVLC instance (`libvlc_int_t`).
#[derive(Debug)]
pub struct LibvlcInt {
    pub object_type: &'static str,
    pub state: LibvlcLifecycleState,
    pub vars: VlcObjectVars,
    pub saved_config: VlcObjectVars,
    pub priv_data: LibvlcPriv,
    pub logger: VlcLogger,
    pub subsystems: LibvlcSubsystemState,
    pub inserted_items: Vec<VlcQueuedItem>,
    pub help_text: Option<String>,
}

/// Allocates a blank LibVLC instance and initializes its exit handler.
///
/// Mirrors `libvlc_InternalCreate(void)` in `src/libvlc.c`.
pub fn libvlc_InternalCreate() -> LibvlcInt {
    let instance = LibvlcInt {
        object_type: "libvlc",
        state: LibvlcLifecycleState::Created,
        vars: VlcObjectVars::new(),
        saved_config: VlcObjectVars::new(),
        priv_data: LibvlcPriv::default(),
        logger: VlcLogger::default(),
        subsystems: LibvlcSubsystemState::default(),
        inserted_items: Vec::new(),
        help_text: None,
    };
    instance.priv_data.exit.init();
    instance
}

/// Registers default VLC core module-bank options (`module_InitBank` subset).
fn module_init_bank(libvlc: &mut LibvlcInt) {
    libvlc.subsystems.module_bank_refcount += 1;

    let defaults: &[(&str, VlcValue)] = &[
        ("ignore-config", VlcValue::Bool(false)),
        ("reset-config", VlcValue::Bool(false)),
        ("auto-preparse", VlcValue::Bool(true)),
        ("preparse-threads", VlcValue::Int(1)),
        ("preparse-timeout", VlcValue::Int(5000)),
        ("recursive", VlcValue::String("collapse".to_string())),
        ("random", VlcValue::Bool(false)),
        ("repeat", VlcValue::Bool(false)),
        ("loop", VlcValue::Bool(false)),
        ("play-and-exit", VlcValue::Bool(false)),
        ("play-and-stop", VlcValue::Bool(false)),
        ("start-paused", VlcValue::Bool(false)),
        ("playlist-cork", VlcValue::Bool(true)),
        ("play-and-pause", VlcValue::Bool(false)),
        ("input-repeat", VlcValue::Int(0)),
        ("media-library", VlcValue::Bool(false)),
    ];

    for (name, val) in defaults {
        if !libvlc.vars.contains(name) {
            libvlc.vars.set(name, val.clone());
        }
    }
}

/// Early scan for CLI flags affecting module loading or thread setup.
fn config_cmd_line_early_scan(libvlc: &mut LibvlcInt, argv: &[&str]) {
    for &arg in argv {
        if arg == "--" {
            break;
        }
        match arg {
            "--ignore-config" => libvlc.vars.set_bool("ignore-config", true),
            "--no-ignore-config" => libvlc.vars.set_bool("ignore-config", false),
            "--reset-config" => libvlc.vars.set_bool("reset-config", true),
            "--no-reset-config" => libvlc.vars.set_bool("reset-config", false),
            _ => {}
        }
    }
}

/// Parses a single `--key=value` or `--key` / `--no-key` option into `libvlc.vars`.
fn apply_cli_option(
    libvlc: &mut LibvlcInt,
    key: &str,
    inline_val: Option<&str>,
    next_arg: Option<&str>,
) -> VlcResult<bool> {
    // Boolean flags that never consume a following positional argument.
    const BOOL_FLAGS: &[&str] = &[
        "ignore-config",
        "reset-config",
        "help",
        "full-help",
        "version",
        "media-library",
        "random",
        "repeat",
        "loop",
        "play-and-exit",
        "play-and-stop",
        "start-paused",
        "playlist-cork",
        "play-and-pause",
        "auto-preparse",
        "quiet",
        "advanced",
    ];

    // String/integer options that expect an argument when not negated.
    const VALUE_OPTIONS: &[&str] = &[
        "tracer",
        "vlm-conf",
        "extraintf",
        "control",
        "open",
        "pidfile",
        "mouse-pause-policy",
        "recursive",
        "preparse-threads",
        "preparse-timeout",
        "input-repeat",
        "config",
        "verbose",
    ];

    if let Some(stripped) = key.strip_prefix("no-") {
        if BOOL_FLAGS.contains(&stripped) {
            if inline_val.is_some() {
                return Err(VlcError::InvalidArg(format!(
                    "flag --{key} does not accept a value"
                )));
            }
            libvlc.vars.set_bool(stripped, false);
            return Ok(false);
        }
    }

    if BOOL_FLAGS.contains(&key) {
        let b = match inline_val {
            None => true,
            Some("1" | "true" | "yes") => true,
            Some("0" | "false" | "no") => false,
            Some(other) => {
                return Err(VlcError::InvalidArg(format!(
                    "invalid boolean value '{other}' for --{key}"
                )));
            }
        };
        libvlc.vars.set_bool(key, b);
        return Ok(false);
    }

    if VALUE_OPTIONS.contains(&key) {
        let (val, consumed_next) = if let Some(v) = inline_val {
            (v, false)
        } else if let Some(v) = next_arg {
            (v, true)
        } else {
            return Err(VlcError::InvalidArg(format!(
                "option --{key} requires an argument"
            )));
        };

        if matches!(
            key,
            "preparse-threads" | "preparse-timeout" | "input-repeat" | "verbose"
        ) {
            let parsed = val.parse::<i64>().map_err(|_| {
                VlcError::InvalidArg(format!("invalid integer '{val}' for --{key}"))
            })?;
            libvlc.vars.set_integer(key, parsed);
        } else {
            libvlc.vars.set_string(key, val);
        }
        return Ok(consumed_next);
    }

    Err(VlcError::InvalidArg(format!("unknown option --{key}")))
}

/// Full CLI option parser (`config_LoadCmdLine`), returning the index (`vlc_optind`)
/// of the first positional media/input argument.
pub fn config_load_cmd_line(libvlc: &mut LibvlcInt, argv: &[&str]) -> VlcResult<usize> {
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i];
        if arg == "--" {
            return Ok(i + 1);
        }
        if !arg.starts_with('-') || arg == "-" || arg.starts_with(':') {
            return Ok(i);
        }

        if let Some(long) = arg.strip_prefix("--") {
            let (key, inline_val) = match long.split_once('=') {
                Some((k, v)) => (k, Some(v)),
                None => (long, None),
            };
            let next = argv.get(i + 1).copied();
            let consumed_next = apply_cli_option(libvlc, key, inline_val, next)?;
            i += if consumed_next { 2 } else { 1 };
        } else {
            // Short option handling (`-h`, `-v`, `-q`, `-L`, `-Z`, `-R`).
            let shorts = &arg[1..];
            for ch in shorts.chars() {
                match ch {
                    'h' => libvlc.vars.set_bool("help", true),
                    'v' => libvlc.vars.set_bool("version", true),
                    'q' => libvlc.vars.set_bool("quiet", true),
                    'L' => libvlc.vars.set_bool("loop", true),
                    'R' => libvlc.vars.set_bool("repeat", true),
                    'Z' => libvlc.vars.set_bool("random", true),
                    other => {
                        return Err(VlcError::InvalidArg(format!(
                            "unknown short option -{other}"
                        )));
                    }
                }
            }
            i += 1;
        }
    }
    Ok(argv.len())
}

fn config_save_config_file(libvlc: &mut LibvlcInt) {
    libvlc.saved_config = libvlc.vars.clone();
    libvlc.subsystems.config_auto_saved = true;
}

fn config_load_config_file(libvlc: &mut LibvlcInt) {
    for (k, entry) in &libvlc.saved_config.entries {
        if !libvlc.vars.contains(k) {
            libvlc.vars.set(k, entry.value.clone());
        }
    }
    libvlc.subsystems.config_loaded = true;
}

fn config_print_help(libvlc: &mut LibvlcInt) -> bool {
    if libvlc.vars.inherit_bool("version") {
        let msg = format!("{VLC_PACKAGE_NAME} {VLC_PACKAGE_VERSION} ({VLC_CHANGESET})");
        libvlc.help_text = Some(msg.clone());
        libvlc.logger.log(VlcLogLevel::Info, msg);
        return true;
    }
    if libvlc.vars.inherit_bool("help") || libvlc.vars.inherit_bool("full-help") {
        let msg = format!(
            "Usage: {VLC_PACKAGE_NAME} [options] [stream] ...\n\
             LibVLC {VLC_PACKAGE_VERSION}"
        );
        libvlc.help_text = Some(msg.clone());
        libvlc.logger.log(VlcLogLevel::Info, msg);
        return true;
    }
    false
}

/// Inserts an input item with associated options (`intf_InsertItem`).
pub fn intf_InsertItem(
    libvlc: &mut LibvlcInt,
    mrl: &str,
    options: &[String],
    flags: u32,
) -> VlcResult<()> {
    if mrl.is_empty() {
        return Err(VlcError::InvalidArg("empty MRL".to_string()));
    }
    libvlc.inserted_items.push(VlcQueuedItem {
        mrl: mrl.to_string(),
        options: options.to_vec(),
        flags,
    });
    Ok(())
}

/// Starts a named background interface (`libvlc_InternalAddIntf`).
pub fn libvlc_InternalAddIntf(libvlc: &mut LibvlcInt, name: Option<&str>) -> VlcResult<()> {
    let intf_name = name.unwrap_or("default");
    if intf_name.is_empty() {
        return Err(VlcError::InvalidArg("empty interface name".to_string()));
    }
    libvlc.priv_data.interfaces.push(intf_name.to_string());
    Ok(())
}

/// Stops and destroys all active interfaces (`intf_DestroyAll`).
pub fn intf_DestroyAll(libvlc: &mut LibvlcInt) {
    libvlc.priv_data.interfaces.clear();
}

/// Registers or clears the LibVLC exit callback (`libvlc_SetExitHandler`).
pub fn libvlc_SetExitHandler(libvlc: &LibvlcInt, handler: Option<ExitCallbackFn>) {
    libvlc.priv_data.exit.set_handler(handler);
}

/// Splits a colon-separated variable string and starts each interface
/// (`libvlc_AddInterfaces`).
fn libvlc_add_interfaces(libvlc: &mut LibvlcInt, varname: &str) {
    let Some(list) = libvlc.vars.inherit_string(varname) else {
        return;
    };
    for intf in list.split(':').filter(|s| !s.is_empty()) {
        let _ = libvlc_InternalAddIntf(libvlc, Some(intf));
    }
}

/// Converts a local filesystem path to a `file://` URI (`vlc_path2uri` equivalent).
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let scheme = scheme.unwrap_or("file");

    // Normalize separators to forward slashes and resolve relative paths if possible.
    let bytes = path.as_bytes();
    let is_windows_drive = bytes.len() >= 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':';
    let is_unc = path.starts_with(r"\\") || path.starts_with("//");
    let is_posix_abs = path.starts_with('/');

    let normalized = if is_unc {
        let trimmed = path.trim_start_matches(['\\', '/']);
        return Some(format!("{scheme}://{}", percent_encode_uri_path(&trimmed.replace('\\', "/"))));
    } else if is_windows_drive {
        format!("/{}", path.replace('\\', "/"))
    } else if is_posix_abs {
        path.to_string()
    } else {
        match std::env::current_dir() {
            Ok(cwd) => {
                let joined = cwd.join(Path::new(path));
                let s = joined.to_string_lossy().replace('\\', "/");
                if s.starts_with('/') {
                    s
                } else {
                    format!("/{s}")
                }
            }
            Err(_) => format!("/{}", path.replace('\\', "/")),
        }
    };

    Some(format!(
        "{scheme}://{}",
        percent_encode_uri_path(&normalized)
    ))
}

fn percent_encode_uri_path(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        let keep = b.is_ascii_alphanumeric()
            || matches!(b, b'/' | b'-' | b'.' | b'_' | b'~' | b':');
        if keep {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = (b >> 4) & 0x0F;
            let lo = b & 0x0F;
            out.push(char::from_digit(hi as u32, 16).unwrap_or('0').to_ascii_uppercase());
            out.push(char::from_digit(lo as u32, 16).unwrap_or('0').to_ascii_uppercase());
        }
    }
    out
}

/// Parses trailing non-flag command-line arguments into input items and their
/// associated `:option` flags (`GetFilenames` in `src/libvlc.c`).
///
/// Mirrors VLC's reverse-scan algorithm: options starting with `':'` attach to
/// the immediately preceding non-option MRL/path argument.
pub fn get_filenames(libvlc: &mut LibvlcInt, args: &[&str]) {
    let mut n = args.len();
    while n > 0 {
        let mut i_options = 0usize;

        loop {
            n -= 1;
            if args[n].starts_with(':') {
                i_options += 1;
                if n == 0 {
                    libvlc.logger.log(
                        VlcLogLevel::Warn,
                        format!("options {} without item", args[n]),
                    );
                    return;
                }
            } else {
                break;
            }
        }

        let target = args[n];
        let mrl = if target.contains("://") {
            target.to_string()
        } else {
            match vlc_path2uri(target, None) {
                Some(uri) => uri,
                None => continue,
            }
        };

        let opts: Vec<String> = if i_options > 0 {
            args[n + 1..n + 1 + i_options]
                .iter()
                .map(|s| (*s).to_string())
                .collect()
        } else {
            Vec::new()
        };

        let _ = intf_InsertItem(libvlc, &mrl, &opts, VLC_INPUT_OPTION_TRUSTED);
    }
}

/// Initializes a `LibvlcInt` instance (`libvlc_InternalInit` in `src/libvlc.c`).
pub fn libvlc_InternalInit(
    libvlc: &mut LibvlcInt,
    argv: &[&str],
) -> VlcResult<LibvlcInitOutcome> {
    libvlc.logger.preinitialized = true;
    libvlc.subsystems.system_initialized = true;

    module_init_bank(libvlc);
    config_cmd_line_early_scan(libvlc, argv);
    libvlc.subsystems.threads_setup = true;
    libvlc.subsystems.plugins_loaded = true;

    let vlc_optind = match config_load_cmd_line(libvlc, argv) {
        Ok(idx) => idx,
        Err(err) => {
            libvlc_InternalCleanup(libvlc);
            return Err(err);
        }
    };

    if !libvlc.vars.inherit_bool("ignore-config") {
        if libvlc.vars.inherit_bool("reset-config") {
            config_save_config_file(libvlc);
        } else {
            config_load_config_file(libvlc);
        }
    }

    libvlc.logger.initialized = true;

    let tracer_name = libvlc.vars.inherit_string("tracer");
    libvlc.priv_data.tracer = tracer_name.clone();
    libvlc.subsystems.tracer_name = tracer_name;

    libvlc.subsystems.gettext_domain_bound = true;
    libvlc
        .logger
        .log(VlcLogLevel::Dbg, "translation test: code is \"C\"");

    if config_print_help(libvlc) {
        libvlc_InternalCleanup(libvlc);
        return Ok(LibvlcInitOutcome::HelpPrinted);
    }

    libvlc.subsystems.dialog_initialized = true;
    libvlc.subsystems.keystore_initialized = true;
    libvlc.subsystems.cpu_dumped = true;

    if libvlc.vars.inherit_bool("media-library") {
        libvlc.priv_data.p_media_library = true;
        libvlc.subsystems.media_library_active = true;
    }

    libvlc.subsystems.actions_initialized = true;
    libvlc.priv_data.media_source_provider = true;
    libvlc.subsystems.media_source_provider_active = true;

    // Variables for signalling creation of new files
    libvlc.vars.create("snapshot-file", VlcVarType::String, false);
    libvlc.vars.create("record-file", VlcVarType::String, false);

    // Some default internal settings
    libvlc.vars.create("window", VlcVarType::String, false);
    libvlc.vars.create("vout-cb-type", VlcVarType::Integer, false);

    libvlc.vars.create("user-agent", VlcVarType::String, false);
    libvlc.vars.set_string(
        "user-agent",
        format!("VLC media player (LibVLC {VLC_PACKAGE_VERSION})"),
    );

    libvlc.vars.create("http-user-agent", VlcVarType::String, false);
    libvlc.vars.set_string(
        "http-user-agent",
        format!("VLC/{VLC_PACKAGE_VERSION} LibVLC/{VLC_PACKAGE_VERSION}"),
    );

    libvlc.vars.create("app-icon-name", VlcVarType::String, false);
    libvlc.vars.set_string("app-icon-name", VLC_PACKAGE_NAME);

    libvlc.vars.create("app-id", VlcVarType::String, false);
    libvlc.vars.set_string("app-id", VLC_APP_ID);

    libvlc.vars.create("app-version", VlcVarType::String, false);
    libvlc.vars.set_string("app-version", VLC_PACKAGE_VERSION);

    let remaining = &argv[vlc_optind..];
    libvlc.subsystems.system_configured_args =
        remaining.iter().map(|s| (*s).to_string()).collect();

    if let Some(vlm_conf) = libvlc.vars.inherit_string("vlm-conf") {
        libvlc.priv_data.p_vlm = Some(vlm_conf.clone());
        libvlc.subsystems.vlm_active = true;
        libvlc.subsystems.vlm_conf_path = Some(vlm_conf);
    }

    // Load background interfaces
    libvlc_add_interfaces(libvlc, "extraintf");
    libvlc_add_interfaces(libvlc, "control");

    if cfg!(target_os = "macos") {
        for var in [
            "drawable-view-top",
            "drawable-view-left",
            "drawable-view-bottom",
            "drawable-view-right",
            "drawable-clip-top",
            "drawable-clip-left",
            "drawable-clip-bottom",
            "drawable-clip-right",
        ] {
            libvlc.vars.create(var, VlcVarType::Integer, false);
        }
        libvlc
            .vars
            .create("drawable-nsobject", VlcVarType::Address, false);
    }

    libvlc
        .vars
        .create("mouse-pause-policy", VlcVarType::String, true);

    get_filenames(libvlc, remaining);

    if let Some(open_mrl) = libvlc.vars.inherit_string("open") {
        let _ = intf_InsertItem(libvlc, &open_mrl, &[], 0);
    }

    // Callbacks between interfaces
    libvlc.vars.create("intf-popupmenu", VlcVarType::Bool, false);
    libvlc
        .vars
        .create("intf-toggle-fscontrol", VlcVarType::Void, false);
    libvlc.vars.create("intf-boss", VlcVarType::Void, false);
    libvlc.vars.create("intf-show", VlcVarType::Void, false);

    libvlc.state = LibvlcLifecycleState::Initialized;
    Ok(LibvlcInitOutcome::Initialized)
}

/// Cleans up a `LibvlcInt` instance without deallocating it
/// (`libvlc_InternalCleanup` in `src/libvlc.c`).
pub fn libvlc_InternalCleanup(libvlc: &mut LibvlcInt) {
    libvlc
        .logger
        .log(VlcLogLevel::Dbg, "removing all interfaces");
    intf_DestroyAll(libvlc);

    if libvlc.priv_data.p_vlm.take().is_some() {
        libvlc.subsystems.vlm_active = false;
    }

    // Upstream C checks `#if !defined(_WIN32) && !defined(__OS2__)`.
    #[cfg(not(target_os = "windows"))]
    if let Some(pidfile) = libvlc.vars.inherit_string("pidfile") {
        libvlc
            .logger
            .log(VlcLogLevel::Dbg, format!("removing PID file {pidfile}"));
        if let Err(err) = std::fs::remove_file(&pidfile) {
            libvlc.logger.log(
                VlcLogLevel::Warn,
                format!("cannot remove PID file {pidfile}: {err}"),
            );
        }
    }

    {
        let mut playlist_guard = libvlc
            .priv_data
            .main_playlist
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *playlist_guard = None;
    }

    if libvlc.priv_data.p_media_library {
        libvlc.priv_data.p_media_library = false;
        libvlc.subsystems.media_library_active = false;
    }

    if libvlc.priv_data.media_source_provider {
        libvlc.priv_data.media_source_provider = false;
        libvlc.subsystems.media_source_provider_active = false;
    }

    libvlc.subsystems.dialog_initialized = false;
    libvlc.subsystems.keystore_initialized = false;
    libvlc.subsystems.actions_initialized = false;

    if !libvlc.vars.inherit_bool("ignore-config") {
        config_save_config_file(libvlc);
    }

    libvlc.logger.destroyed = true;
    libvlc.priv_data.tracer = None;
    libvlc.subsystems.tracer_name = None;

    libvlc.subsystems.module_bank_refcount =
        libvlc.subsystems.module_bank_refcount.saturating_sub(1);

    // Upstream C checks `#if defined(_WIN32) || defined(__OS2__)`.
    if cfg!(target_os = "windows") {
        libvlc.subsystems.system_initialized = false;
    }

    libvlc.state = LibvlcLifecycleState::CleanedUp;
}

/// Destroys a `LibvlcInt` instance (`libvlc_InternalDestroy` in `src/libvlc.c`).
pub fn libvlc_InternalDestroy(mut libvlc: LibvlcInt) {
    if libvlc.state != LibvlcLifecycleState::CleanedUp {
        libvlc_InternalCleanup(&mut libvlc);
    }
    libvlc.state = LibvlcLifecycleState::Destroyed;
    drop(libvlc);
}

/// Configures a playlist and its player from `LibvlcInt` variables
/// (`PlaylistConfigureFromVariables` in `src/libvlc.c`).
fn playlist_configure_from_variables(playlist: &VlcPlaylist, vars: &VlcObjectVars) {
    let order = if vars.inherit_bool("random") {
        VlcPlaylistPlaybackOrder::Random
    } else {
        VlcPlaylistPlaybackOrder::Normal
    };

    // repeat = repeat current; loop = repeat all
    let repeat = if vars.inherit_bool("repeat") {
        VlcPlaylistPlaybackRepeat::Current
    } else if vars.inherit_bool("loop") {
        VlcPlaylistPlaybackRepeat::All
    } else {
        VlcPlaylistPlaybackRepeat::None
    };

    let media_stopped_action = if vars.inherit_bool("play-and-exit") {
        VlcPlaylistMediaStoppedAction::Exit
    } else if vars.inherit_bool("play-and-stop") {
        VlcPlaylistMediaStoppedAction::Stop
    } else {
        VlcPlaylistMediaStoppedAction::Continue
    };

    let start_paused = vars.inherit_bool("start-paused");
    let playlist_cork = vars.inherit_bool("playlist-cork");
    let play_and_pause = vars.inherit_bool("play-and-pause");
    let repeat_count = vars.inherit_integer("input-repeat").max(0) as u32;

    playlist.with_lock(|inner| {
        inner.playback_order = order;
        inner.playback_repeat = repeat;
        inner.media_stopped_action = media_stopped_action;
        inner.player.start_paused = start_paused;
        inner.player.pause_on_cork = playlist_cork;
        inner.player.play_and_pause = play_and_pause;
        inner.player.repeat_count = repeat_count;
    });
}

/// Returns (lazily creating and configuring) the main playlist singleton
/// (`libvlc_GetMainPlaylist` in `src/libvlc.c`).
pub fn libvlc_GetMainPlaylist(libvlc: &LibvlcInt) -> Arc<VlcPlaylist> {
    let _guard = libvlc
        .priv_data
        .lock
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut playlist_slot = libvlc
        .priv_data
        .main_playlist
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    if let Some(existing) = playlist_slot.as_ref() {
        return Arc::clone(existing);
    }

    let auto_preparse = libvlc.vars.inherit_bool("auto-preparse");
    let mut rec = VlcPlaylistPreparsing::Disabled;
    let mut max_threads: i32 = 1;
    let mut default_timeout: VlcTick = 0;

    if auto_preparse {
        rec = VlcPlaylistPreparsing::Collapse;

        if let Some(rec_str) = libvlc.vars.inherit_string("recursive") {
            if rec_str.eq_ignore_ascii_case("none") {
                rec = VlcPlaylistPreparsing::Enabled;
            } else if rec_str.eq_ignore_ascii_case("expand") {
                rec = VlcPlaylistPreparsing::Recursive;
            }
        }

        max_threads = libvlc.vars.inherit_integer("preparse-threads") as i32;
        if max_threads < 1 {
            max_threads = 1;
        }

        default_timeout = vlc_tick_from_ms(libvlc.vars.inherit_integer("preparse-timeout"));
        if default_timeout < 0 {
            default_timeout = 0;
        }
    }

    let playlist = Arc::new(VlcPlaylist::new(rec, max_threads, default_timeout));
    playlist_configure_from_variables(&playlist, &libvlc.vars);
    *playlist_slot = Some(Arc::clone(&playlist));
    playlist
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn create_init_cleanup_lifecycle() {
        let mut inst = libvlc_InternalCreate();
        assert_eq!(inst.object_type, "libvlc");
        assert_eq!(inst.state, LibvlcLifecycleState::Created);

        let args = [
            "--ignore-config",
            "--extraintf=cli:http",
            "--control=dbus",
            "--open=https://example.org/stream.mp4",
            "--",
            "https://example.org/a.mkv",
            ":no-audio",
            ":sub-file=sub.srt",
        ];
        let outcome = libvlc_InternalInit(&mut inst, &args).expect("init should succeed");
        assert_eq!(outcome, LibvlcInitOutcome::Initialized);
        assert_eq!(inst.state, LibvlcLifecycleState::Initialized);
        assert_eq!(inst.priv_data.interfaces, vec!["cli", "http", "dbus"]);
        assert_eq!(
            inst.vars.inherit_string("app-id").as_deref(),
            Some(VLC_APP_ID)
        );
        assert!(inst.vars.contains("intf-popupmenu"));
        assert!(inst.vars.contains("intf-boss"));

        // `get_filenames` attaches `:no-audio` and `:sub-file=sub.srt` to `a.mkv`,
        // followed by `--open`.
        assert_eq!(inst.inserted_items.len(), 2);
        assert_eq!(inst.inserted_items[0].mrl, "https://example.org/a.mkv");
        assert_eq!(
            inst.inserted_items[0].options,
            vec![":no-audio", ":sub-file=sub.srt"]
        );
        assert_eq!(inst.inserted_items[0].flags, VLC_INPUT_OPTION_TRUSTED);
        assert_eq!(
            inst.inserted_items[1].mrl,
            "https://example.org/stream.mp4"
        );
        assert_eq!(inst.inserted_items[1].flags, 0);

        libvlc_InternalCleanup(&mut inst);
        assert_eq!(inst.state, LibvlcLifecycleState::CleanedUp);
        assert!(inst.priv_data.interfaces.is_empty());
        assert_eq!(inst.subsystems.module_bank_refcount, 0);

        libvlc_InternalDestroy(inst);
    }

    #[test]
    fn get_filenames_handles_orphan_option_and_local_paths() {
        let mut inst = libvlc_InternalCreate();
        // Orphan leading option warns and aborts early without inserting.
        get_filenames(&mut inst, &[":orphan-only"]);
        assert!(inst.inserted_items.is_empty());
        assert!(inst
            .logger
            .records
            .iter()
            .any(|r| r.level == VlcLogLevel::Warn && r.message.contains("without item")));

        // Reverse scan converts local paths to `file://` URIs and preserves trailing options.
        get_filenames(
            &mut inst,
            &["/tmp/my video.mp4", ":start-time=10", "rtsp://cam/live"],
        );
        assert_eq!(inst.inserted_items.len(), 2);
        assert_eq!(inst.inserted_items[0].mrl, "rtsp://cam/live");
        assert!(inst.inserted_items[0].options.is_empty());
        assert_eq!(inst.inserted_items[1].mrl, "file:///tmp/my%20video.mp4");
        assert_eq!(inst.inserted_items[1].options, vec![":start-time=10"]);
    }

    #[test]
    fn main_playlist_singleton_and_variable_precedence() {
        let mut inst = libvlc_InternalCreate();
        let args = [
            "--ignore-config",
            "--random",
            "--repeat",
            "--loop",
            "--play-and-exit",
            "--play-and-stop",
            "--start-paused",
            "--no-playlist-cork",
            "--play-and-pause",
            "--input-repeat=3",
            "--recursive=EXPAND",
            "--preparse-threads=0",
            "--preparse-timeout=-50",
        ];
        libvlc_InternalInit(&mut inst, &args).expect("init should succeed");

        let pl1 = libvlc_GetMainPlaylist(&inst);
        let pl2 = libvlc_GetMainPlaylist(&inst);
        assert!(Arc::ptr_eq(&pl1, &pl2));

        let snap = pl1.snapshot();
        assert_eq!(snap.preparsing, VlcPlaylistPreparsing::Recursive);
        assert_eq!(snap.max_threads, 1);
        assert_eq!(snap.default_timeout, 0);
        assert_eq!(snap.playback_order, VlcPlaylistPlaybackOrder::Random);
        // `--repeat` takes precedence over `--loop`
        assert_eq!(snap.playback_repeat, VlcPlaylistPlaybackRepeat::Current);
        // `--play-and-exit` takes precedence over `--play-and-stop`
        assert_eq!(
            snap.media_stopped_action,
            VlcPlaylistMediaStoppedAction::Exit
        );
        assert!(snap.player.start_paused);
        assert!(!snap.player.pause_on_cork);
        assert!(snap.player.play_and_pause);
        assert_eq!(snap.player.repeat_count, 3);
    }

    #[test]
    fn help_outcome_and_exit_handler_work() {
        let mut inst = libvlc_InternalCreate();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&hits);
        libvlc_SetExitHandler(
            &inst,
            Some(Arc::new(move || {
                hits_clone.fetch_add(1, Ordering::SeqCst);
            })),
        );
        inst.priv_data.exit.trigger();
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(inst.priv_data.exit.triggered_count(), 1);

        let outcome =
            libvlc_InternalInit(&mut inst, &["--version"]).expect("version should succeed");
        assert_eq!(outcome, LibvlcInitOutcome::HelpPrinted);
        assert_eq!(inst.state, LibvlcLifecycleState::CleanedUp);
        assert!(inst
            .help_text
            .as_deref()
            .unwrap_or_default()
            .contains(VLC_PACKAGE_NAME));
    }
}
