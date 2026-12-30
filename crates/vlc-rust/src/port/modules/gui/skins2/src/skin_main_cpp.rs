//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/skin_main.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/skin_main.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)
//!
//! This module implements the VLC `skins2` interface plugin entrypoints (`Open`,
//! `Close`, `Run`, `RunInterface`), the `vout window` submodule (`WindowOpen`,
//! `WindowClose`, `WindowEnable`, `WindowDisable`, `WindowResize`,
//! `WindowSetState`, `WindowSetFullscreen`, `WindowUnsetFullscreen`), singleton
//! lifecycle orchestration, thread synchronization (`skin_load_lock` /
//! `skin_load_wait` / `skin_load_rc`), and the `vlc_module_begin` descriptor.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module & option descriptor constants (upstream lines 28, 177, 496-542)
// ---------------------------------------------------------------------------

pub const VLC_MODULE_LICENSE: &str = "GPL-2.0-or-later";
pub const SKINS2_THREAD_NAME: &str = "vlc-skins2";

pub const SUBCAT_INTERFACE_MAIN: &str = "interface/main";
pub const INTERFACE_CAPABILITY: &str = "interface";
pub const INTERFACE_SCORE: i32 = 30;
pub const VOUT_WINDOW_CAPABILITY: &str = "vout window";
pub const VOUT_WINDOW_SCORE: i32 = 51;

pub const MODULE_SHORTNAME: &str = "Skins";
pub const MODULE_DESCRIPTION: &str = "Skinnable Interface";
pub const MODULE_SHORTCUT: &str = "skins";

pub const SKINS2_LAST: &str = "Skin to use";
pub const SKINS2_LAST_LONG: &str = "Path to the skin to use.";
pub const SKINS2_CONFIG: &str = "Config of last used skin";
pub const SKINS2_CONFIG_LONG: &str = "Windows configuration of the last skin used. \
This option is updated automatically, do not touch it.";
pub const SKINS2_SYSTRAY: &str = "Systray icon";
pub const SKINS2_SYSTRAY_LONG: &str = "Show a systray icon for VLC";
pub const SKINS2_TASKBAR: &str = "Show VLC on the taskbar";
pub const SKINS2_TRANSPARENCY: &str = "Enable transparency effects";
pub const SKINS2_TRANSPARENCY_LONG: &str = "You can disable all transparency effects \
if you want. This is mainly useful when moving windows does not behave \
correctly.";
pub const SKINS2_PLAYLIST: &str = "Use a skinned playlist";
pub const SKINS2_VIDEO: &str = "Display video in a skinned window if any";
pub const SKINS2_VIDEO_LONG: &str = "When set to 'no', this parameter is intended to give old skins a chance \
to play back video even though no video tag is implemented";

/// Window state flag indicating keep-above / always-on-top (`VLC_WINDOW_STATE_ABOVE`).
pub const VLC_WINDOW_STATE_ABOVE: u32 = 1;

/// Configuration option value type declared in `vlc_module_begin()`.
#[derive(Debug, Clone, PartialEq)]
pub enum SkinsOptionDefault {
    LoadFile(&'static str),
    String(&'static str),
    Bool(bool),
}

/// Static declaration of a `skins2` module configuration item.
#[derive(Debug, Clone, PartialEq)]
pub struct SkinsConfigOption {
    pub name: &'static str,
    pub default: SkinsOptionDefault,
    pub text: &'static str,
    pub longtext: Option<&'static str>,
    pub private: bool,
    pub win32_only: bool,
}

/// Submodule descriptor (`add_submodule()`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinsSubmoduleDescriptor {
    pub capability: &'static str,
    pub score: i32,
}

/// Full `skins2` plugin descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, PartialEq)]
pub struct SkinsModuleDescriptor {
    pub license: &'static str,
    pub subcategory: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub options: Vec<SkinsConfigOption>,
    pub submodules: Vec<SkinsSubmoduleDescriptor>,
}

/// Builds the module descriptor matching `vlc_module_begin()` in `skin_main.cpp`.
pub fn skins2_module_descriptor() -> SkinsModuleDescriptor {
    SkinsModuleDescriptor {
        license: VLC_MODULE_LICENSE,
        subcategory: SUBCAT_INTERFACE_MAIN,
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        capability: INTERFACE_CAPABILITY,
        score: INTERFACE_SCORE,
        shortcut: MODULE_SHORTCUT,
        options: vec![
            SkinsConfigOption {
                name: "skins2-last",
                default: SkinsOptionDefault::LoadFile(""),
                text: SKINS2_LAST,
                longtext: Some(SKINS2_LAST_LONG),
                private: false,
                win32_only: false,
            },
            SkinsConfigOption {
                name: "skins2-config",
                default: SkinsOptionDefault::String(""),
                text: SKINS2_CONFIG,
                longtext: Some(SKINS2_CONFIG_LONG),
                private: true,
                win32_only: false,
            },
            SkinsConfigOption {
                name: "skins2-systray",
                default: SkinsOptionDefault::Bool(true),
                text: SKINS2_SYSTRAY,
                longtext: Some(SKINS2_SYSTRAY_LONG),
                private: false,
                win32_only: true,
            },
            SkinsConfigOption {
                name: "skins2-taskbar",
                default: SkinsOptionDefault::Bool(true),
                text: SKINS2_TASKBAR,
                longtext: None,
                private: false,
                win32_only: true,
            },
            SkinsConfigOption {
                name: "skins2-transparency",
                default: SkinsOptionDefault::Bool(false),
                text: SKINS2_TRANSPARENCY,
                longtext: Some(SKINS2_TRANSPARENCY_LONG),
                private: false,
                win32_only: false,
            },
            SkinsConfigOption {
                name: "skinned-playlist",
                default: SkinsOptionDefault::Bool(true),
                text: SKINS2_PLAYLIST,
                longtext: None,
                private: false,
                win32_only: false,
            },
            SkinsConfigOption {
                name: "skinned-video",
                default: SkinsOptionDefault::Bool(true),
                text: SKINS2_VIDEO,
                longtext: Some(SKINS2_VIDEO_LONG),
                private: false,
                win32_only: false,
            },
        ],
        submodules: vec![SkinsSubmoduleDescriptor {
            capability: VOUT_WINDOW_CAPABILITY,
            score: VOUT_WINDOW_SCORE,
        }],
    }
}

// ---------------------------------------------------------------------------
// Logging, configuration, and playlist abstractions
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SkinsLogLevel {
    Debug,
    Error,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinsLogEntry {
    pub level: SkinsLogLevel,
    pub message: String,
}

/// Thread-safe diagnostic log sink modeling `msg_Dbg` / `msg_Err`.
#[derive(Debug, Default)]
pub struct SkinsLogger {
    entries: Mutex<Vec<SkinsLogEntry>>,
}

impl SkinsLogger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dbg(&self, msg: impl Into<String>) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.push(SkinsLogEntry {
                level: SkinsLogLevel::Debug,
                message: msg.into(),
            });
        }
    }

    pub fn err(&self, msg: impl Into<String>) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.push(SkinsLogEntry {
                level: SkinsLogLevel::Error,
                message: msg.into(),
            });
        }
    }

    pub fn entries(&self) -> Vec<SkinsLogEntry> {
        self.entries
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

/// Thread-safe configuration store modeling `config_GetPsz`, `var_InheritBool`,
/// and `config_SaveConfigFile`.
#[derive(Debug, Clone)]
pub struct SkinsConfig {
    values: HashMap<String, VlcValue>,
    pub saved_count: usize,
}

impl Default for SkinsConfig {
    fn default() -> Self {
        let mut values = HashMap::new();
        for opt in skins2_module_descriptor().options {
            let val = match opt.default {
                SkinsOptionDefault::LoadFile(s) | SkinsOptionDefault::String(s) => {
                    VlcValue::String(s.to_string())
                }
                SkinsOptionDefault::Bool(b) => VlcValue::Bool(b),
            };
            values.insert(opt.name.to_string(), val);
        }
        // Default VLC core vout variables checked by WindowOpen.
        values.insert("video-wallpaper".to_string(), VlcValue::Bool(false));
        values.insert("embedded-video".to_string(), VlcValue::Bool(true));
        Self {
            values,
            saved_count: 0,
        }
    }
}

impl SkinsConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_string(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.values.insert(key.into(), VlcValue::String(value.into()));
    }

    pub fn set_bool(&mut self, key: impl Into<String>, value: bool) {
        self.values.insert(key.into(), VlcValue::Bool(value));
    }

    /// Mirrors `config_GetPsz(name)`. Returns `None` if unset or empty when
    /// callers check `!skin_last`, or the raw string when present.
    pub fn get_psz(&self, key: &str) -> Option<&str> {
        match self.values.get(key) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Mirrors `var_InheritBool(obj, name)`.
    pub fn inherit_bool(&self, key: &str) -> bool {
        match self.values.get(key) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    /// Mirrors `config_SaveConfigFile(p_intf)`.
    pub fn save_config_file(&mut self) {
        self.saved_count += 1;
    }
}

/// Minimal thread-safe playlist representation for `vlc_playlist_Lock/Stop/Unlock`.
#[derive(Debug, Default)]
pub struct SkinsPlaylist {
    state: Mutex<PlaylistState>,
}

#[derive(Debug, Default)]
struct PlaylistState {
    playing: bool,
    stop_calls: usize,
}

impl SkinsPlaylist {
    pub fn new(playing: bool) -> Self {
        Self {
            state: Mutex::new(PlaylistState {
                playing,
                stop_calls: 0,
            }),
        }
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.playing = false;
            guard.stop_calls += 1;
        }
    }

    pub fn is_playing(&self) -> bool {
        self.state.lock().map(|g| g.playing).unwrap_or(false)
    }

    pub fn stop_calls(&self) -> usize {
        self.state.lock().map(|g| g.stop_calls).unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// Singletons, Theme, ThemeLoader, and VoutManager
// ---------------------------------------------------------------------------

/// The nine singletons initialized and torn down in `RunInterface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SingletonKind {
    OSFactory,
    AsyncQueue,
    Interpreter,
    VarManager,
    VlcProc,
    VoutManager,
    ArtManager,
    ThemeRepository,
    Dialogs,
}

/// Initialization order in `RunInterface` (lines 202-256).
pub const SINGLETON_INIT_ORDER: [SingletonKind; 9] = [
    SingletonKind::OSFactory,
    SingletonKind::AsyncQueue,
    SingletonKind::Interpreter,
    SingletonKind::VarManager,
    SingletonKind::VlcProc,
    SingletonKind::VoutManager,
    SingletonKind::ArtManager,
    SingletonKind::ThemeRepository,
    SingletonKind::Dialogs,
];

/// Reverse teardown order in `RunInterface` `end:` block (lines 300-308).
pub const SINGLETON_DESTROY_ORDER: [SingletonKind; 9] = [
    SingletonKind::Dialogs,
    SingletonKind::ThemeRepository,
    SingletonKind::ArtManager,
    SingletonKind::VoutManager,
    SingletonKind::VlcProc,
    SingletonKind::VarManager,
    SingletonKind::Interpreter,
    SingletonKind::AsyncQueue,
    SingletonKind::OSFactory,
];

impl SingletonKind {
    fn init_error_msg(self) -> &'static str {
        match self {
            Self::OSFactory => "cannot initialize OSFactory",
            Self::AsyncQueue => "cannot initialize AsyncQueue",
            Self::Interpreter => "cannot instantiate Interpreter",
            Self::VarManager => "cannot instantiate VarManager",
            Self::VlcProc => "cannot initialize VLCProc",
            Self::VoutManager => "cannot instantiate VoutManager",
            Self::ArtManager => "cannot instantiate ArtManager",
            Self::ThemeRepository => "cannot instantiate ThemeRepository",
            Self::Dialogs => "cannot instantiate dialogs provider",
        }
    }
}

/// Loaded skin theme instance (`Theme`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub path: String,
    pub config_saved: bool,
}

impl Theme {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            config_saved: false,
        }
    }

    pub fn save_config(&mut self) {
        self.config_saved = true;
    }
}

/// Theme loader (`ThemeLoader`) validating and constructing a `Theme`.
#[derive(Debug, Default)]
pub struct ThemeLoader {
    valid_prefix_only: bool,
}

impl ThemeLoader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads a theme from `skin_last`. Empty strings or `"invalid"` fail to load,
    /// mirroring `!skin_last || !pLoader->load(skin_last)`.
    pub fn load(&self, skin_last: &str) -> Option<Theme> {
        let trimmed = skin_last.trim();
        if trimmed.is_empty() || trimmed == "invalid" {
            return None;
        }
        if self.valid_prefix_only && !trimmed.ends_with(".vlt") {
            return None;
        }
        Some(Theme::new(trimmed))
    }
}

/// Tracks active vout windows managed by `VoutManager` in the skins2 thread.
#[derive(Debug, Default)]
pub struct VoutManager {
    pub windows: HashMap<u64, VoutWindowState>,
    pub on_top: bool,
    pub force_reject_accept: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoutWindowState {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
}

impl VoutManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn accept_wnd(&mut self, window_id: u64, width: u32, height: u32) -> VlcWindowType {
        if self.force_reject_accept || width == 0 || height == 0 {
            return VlcWindowType::Dummy;
        }
        self.windows.insert(
            window_id,
            VoutWindowState {
                width,
                height,
                fullscreen: false,
            },
        );
        #[cfg(windows)]
        {
            VlcWindowType::Hwnd
        }
        #[cfg(not(windows))]
        {
            VlcWindowType::Xid
        }
    }

    pub fn release_wnd(&mut self, window_id: u64) {
        self.windows.remove(&window_id);
    }

    pub fn resize_wnd(&mut self, window_id: u64, width: i32, height: i32) {
        if width <= 0 || height <= 0 {
            return;
        }
        if let Some(st) = self.windows.get_mut(&window_id) {
            st.width = width as u32;
            st.height = height as u32;
        }
    }

    pub fn set_fullscreen(&mut self, window_id: u64, fullscreen: bool) {
        if let Some(st) = self.windows.get_mut(&window_id) {
            st.fullscreen = fullscreen;
        }
    }

    pub fn set_on_top(&mut self, on_top: bool) {
        self.on_top = on_top;
    }
}

/// Records singleton lifecycle transitions for diagnostics and verification.
#[derive(Debug, Default)]
pub struct SingletonTracker {
    pub initialized: Vec<SingletonKind>,
    pub destroyed: Vec<SingletonKind>,
    pub loop_entered: bool,
    pub loop_destroyed: bool,
}

// ---------------------------------------------------------------------------
// AsyncQueue & synchronous CmdExecuteBlock
// ---------------------------------------------------------------------------

/// Completion barrier for `CmdExecuteBlock::executeWait`.
#[derive(Debug)]
pub struct ExecuteBlockCompletion {
    done: Mutex<bool>,
    cvar: Condvar,
}

impl ExecuteBlockCompletion {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            done: Mutex::new(false),
            cvar: Condvar::new(),
        })
    }

    fn signal(&self) {
        if let Ok(mut done) = self.done.lock() {
            *done = true;
            self.cvar.notify_all();
        }
    }

    fn wait(&self) {
        if let Ok(mut done) = self.done.lock() {
            while !*done {
                done = match self.cvar.wait(done) {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
            }
        }
    }
}

/// Operation dispatched via `CmdExecuteBlock` onto the skins2 thread context.
#[derive(Debug, Clone)]
pub enum ExecuteBlockOp {
    WindowOpenLocal {
        window_id: u64,
        width: u32,
        height: u32,
        result_type: Arc<Mutex<VlcWindowType>>,
    },
    WindowCloseLocal {
        window_id: u64,
    },
}

/// Commands queued onto `AsyncQueue` in `skin_main.cpp`.
#[derive(Debug, Clone)]
pub enum SkinsCommand {
    ExitLoop,
    Quit,
    ResizeVout {
        window_id: u64,
        width: i32,
        height: i32,
    },
    SetOnTop {
        on_top: bool,
    },
    SetFullscreen {
        window_id: u64,
        fullscreen: bool,
    },
    ExecuteBlock {
        op: ExecuteBlockOp,
        completion: Arc<ExecuteBlockCompletion>,
    },
}

#[derive(Debug, Default)]
struct AsyncQueueInner {
    items: VecDeque<SkinsCommand>,
    closed: bool,
    history: Vec<String>,
}

/// Thread-safe command queue (`AsyncQueue`) feeding `OSLoop::run()`.
#[derive(Debug, Default)]
pub struct AsyncQueue {
    inner: Mutex<AsyncQueueInner>,
    cvar: Condvar,
}

impl AsyncQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, cmd: SkinsCommand) {
        if let Ok(mut guard) = self.inner.lock() {
            let label = match &cmd {
                SkinsCommand::ExitLoop => "CmdExitLoop",
                SkinsCommand::Quit => "CmdQuit",
                SkinsCommand::ResizeVout { .. } => "CmdResizeVout",
                SkinsCommand::SetOnTop { .. } => "CmdSetOnTop",
                SkinsCommand::SetFullscreen { .. } => "CmdSetFullscreen",
                SkinsCommand::ExecuteBlock { .. } => "CmdExecuteBlock",
            };
            guard.history.push(label.to_string());
            if guard.closed {
                if let SkinsCommand::ExecuteBlock { completion, .. } = cmd {
                    completion.signal();
                }
                return;
            }
            guard.items.push_back(cmd);
            self.cvar.notify_one();
        }
    }

    /// Pushes a `CmdExecuteBlock` and blocks until the skins2 loop runs or closes it.
    pub fn execute_wait(&self, op: ExecuteBlockOp) {
        let completion = ExecuteBlockCompletion::new();
        self.push(SkinsCommand::ExecuteBlock {
            op,
            completion: Arc::clone(&completion),
        });
        completion.wait();
    }

    pub fn pop_wait(&self) -> Option<SkinsCommand> {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        loop {
            if let Some(cmd) = guard.items.pop_front() {
                return Some(cmd);
            }
            if guard.closed {
                return None;
            }
            guard = match self.cvar.wait(guard) {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
        }
    }

    pub fn close(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.closed = true;
            while let Some(cmd) = guard.items.pop_front() {
                if let SkinsCommand::ExecuteBlock { completion, .. } = cmd {
                    completion.signal();
                }
            }
            self.cvar.notify_all();
        }
    }

    pub fn command_history(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|g| g.history.clone())
            .unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// Interface state (`intf_thread_t` / `intf_sys_t`) & SkinLoadRegistry
// ---------------------------------------------------------------------------

/// Semaphore equivalent for `vlc_sem_t init_wait`.
#[derive(Debug, Default)]
struct InitSemaphore {
    signaled: Mutex<bool>,
    cvar: Condvar,
}

impl InitSemaphore {
    fn new() -> Self {
        Self::default()
    }

    fn post(&self) {
        if let Ok(mut guard) = self.signaled.lock() {
            *guard = true;
            self.cvar.notify_all();
        }
    }

    fn wait(&self) {
        if let Ok(mut guard) = self.signaled.lock() {
            while !*guard {
                guard = match self.cvar.wait(guard) {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
            }
        }
    }
}

/// Optional launch configuration for `open_interface` (including deterministic fault injection).
#[derive(Debug, Clone, Default)]
pub struct SkinsLaunchOptions {
    pub fail_singleton: Option<SingletonKind>,
    pub force_reject_vout: bool,
    pub exit_on_cmd_quit: bool,
}

/// Interface runtime state (`intf_sys_t`).
pub struct SkinsIntfSys {
    pub logger: Arc<SkinsLogger>,
    pub queue: Mutex<Option<Arc<AsyncQueue>>>,
    pub config: Mutex<SkinsConfig>,
    pub playlist: Arc<SkinsPlaylist>,
    pub theme: Mutex<Option<Theme>>,
    pub vout_manager: Mutex<VoutManager>,
    pub tracker: Mutex<SingletonTracker>,
    init_wait: InitSemaphore,
    pub b_error: AtomicBool,
    thread: Mutex<Option<JoinHandle<()>>>,
}

/// Interface handle (`intf_thread_t`).
pub struct SkinsIntf {
    pub sys: SkinsIntfSys,
}

impl SkinsIntf {
    pub fn queue(&self) -> Option<Arc<AsyncQueue>> {
        self.sys.queue.lock().ok().and_then(|g| g.clone())
    }

    pub fn logger(&self) -> &SkinsLogger {
        &self.sys.logger
    }
}

#[derive(Default)]
struct SkinLoadState {
    intf: Option<Arc<SkinsIntf>>,
    rc: usize,
}

/// Synchronization registry mirroring `skin_load_intf`, `skin_load_lock`,
/// `skin_load_wait`, and `skin_load_rc`.
#[derive(Default)]
pub struct SkinLoadRegistry {
    state: Mutex<SkinLoadState>,
    wait: Condvar,
}

impl SkinLoadRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_refcount(&self) -> usize {
        self.state.lock().map(|g| g.rc).unwrap_or(0)
    }

    pub fn has_active_intf(&self) -> bool {
        self.state
            .lock()
            .map(|g| g.intf.is_some())
            .unwrap_or(false)
    }
}

/// `Open`: initializes the `skins2` interface and spawns `"vlc-skins2"`.
pub fn open_interface(
    registry: &SkinLoadRegistry,
    config: SkinsConfig,
    playlist: Arc<SkinsPlaylist>,
    options: SkinsLaunchOptions,
) -> VlcResult<Arc<SkinsIntf>> {
    let mut vout_mgr = VoutManager::new();
    vout_mgr.force_reject_accept = options.force_reject_vout;

    let intf = Arc::new(SkinsIntf {
        sys: SkinsIntfSys {
            logger: Arc::new(SkinsLogger::new()),
            queue: Mutex::new(None),
            config: Mutex::new(config),
            playlist,
            theme: Mutex::new(None),
            vout_manager: Mutex::new(vout_mgr),
            tracker: Mutex::new(SingletonTracker::default()),
            init_wait: InitSemaphore::new(),
            b_error: AtomicBool::new(false),
            thread: Mutex::new(None),
        },
    });

    let thread_intf = Arc::clone(&intf);
    let handle = thread::Builder::new()
        .name(SKINS2_THREAD_NAME.to_string())
        .spawn(move || {
            run_interface(&thread_intf, options);
        })
        .map_err(|_| VlcError::Generic("failed to spawn skins2 thread".to_string()))?;

    if let Ok(mut guard) = intf.sys.thread.lock() {
        *guard = Some(handle);
    }

    intf.sys.init_wait.wait();

    if intf.sys.b_error.load(Ordering::Acquire) {
        if let Ok(mut guard) = intf.sys.thread.lock()
            && let Some(h) = guard.take()
        {
            let _ = h.join();
        }
        return Err(VlcError::Generic(
            "skins2 interface initialization failed".to_string(),
        ));
    }

    {
        let mut guard = registry
            .state
            .lock()
            .map_err(|_| VlcError::Generic("skin_load_lock poisoned".to_string()))?;
        guard.intf = Some(Arc::clone(&intf));
    }

    Ok(intf)
}

/// `Close`: stops playlist, waits for all active vout windows to disable
/// (`skin_load_rc == 0`), clears `skin_load_intf`, posts `CmdExitLoop`, and joins.
pub fn close_interface(registry: &SkinLoadRegistry, intf: &Arc<SkinsIntf>) {
    intf.sys.logger.dbg("closing skins2 module");

    // Ensure the playlist is stopped.
    intf.sys.playlist.stop();

    {
        let mut guard = match registry.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        while guard.rc != 0 {
            guard = match registry.wait.wait(guard) {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
        }
        guard.intf = None;
    }

    if let Some(queue) = intf.queue() {
        queue.push(SkinsCommand::ExitLoop);
    } else {
        intf.sys
            .logger
            .err("thread found already stopped (weird!)");
    }

    if let Ok(mut guard) = intf.sys.thread.lock()
        && let Some(handle) = guard.take()
    {
        let _ = handle.join();
    }
}

/// `RunInterface`: initializes singletons, loads `"skins2-last"`, signals `init_wait`,
/// runs the event loop, saves theme & config, and destroys singletons in reverse order.
fn run_interface(intf: &SkinsIntf, options: SkinsLaunchOptions) {
    let mut b_error = false;
    let queue = Arc::new(AsyncQueue::new());

    // Initialize singletons in exact upstream order.
    for kind in SINGLETON_INIT_ORDER {
        if options.fail_singleton == Some(kind) {
            intf.sys.logger.err(kind.init_error_msg());
            b_error = true;
            break;
        }
        if kind == SingletonKind::AsyncQueue
            && let Ok(mut q) = intf.sys.queue.lock()
        {
            *q = Some(Arc::clone(&queue));
        }
        if let Ok(mut tracker) = intf.sys.tracker.lock() {
            tracker.initialized.push(kind);
        }
    }

    if !b_error {
        // Load a theme from "skins2-last".
        let skin_last = intf
            .sys
            .config
            .lock()
            .ok()
            .and_then(|c| c.get_psz("skins2-last").map(ToString::to_string));

        let loader = ThemeLoader::new();
        let loaded = skin_last.as_deref().and_then(|path| loader.load(path));

        match loaded {
            Some(theme) => {
                if let Ok(mut t) = intf.sys.theme.lock() {
                    *t = Some(theme);
                }
            }
            None => {
                queue.push(SkinsCommand::Quit);
                intf.sys.logger.err("no skins found : exiting");
            }
        }

        // Signal the main thread this thread is now ready.
        intf.sys.b_error.store(false, Ordering::Release);
        intf.sys.init_wait.post();

        if let Ok(mut tracker) = intf.sys.tracker.lock() {
            tracker.loop_entered = true;
        }

        // Enter the main event loop (`OSLoop::run()`).
        while let Some(cmd) = queue.pop_wait() {
            match cmd {
                SkinsCommand::ExitLoop => break,
                SkinsCommand::Quit => {
                    if options.exit_on_cmd_quit {
                        break;
                    }
                }
                SkinsCommand::ResizeVout {
                    window_id,
                    width,
                    height,
                } => {
                    if let Ok(mut vm) = intf.sys.vout_manager.lock() {
                        vm.resize_wnd(window_id, width, height);
                    }
                }
                SkinsCommand::SetOnTop { on_top } => {
                    if let Ok(mut vm) = intf.sys.vout_manager.lock() {
                        vm.set_on_top(on_top);
                    }
                }
                SkinsCommand::SetFullscreen {
                    window_id,
                    fullscreen,
                } => {
                    if let Ok(mut vm) = intf.sys.vout_manager.lock() {
                        vm.set_fullscreen(window_id, fullscreen);
                    }
                }
                SkinsCommand::ExecuteBlock { op, completion } => {
                    match op {
                        ExecuteBlockOp::WindowOpenLocal {
                            window_id,
                            width,
                            height,
                            result_type,
                        } => {
                            let wtype = intf
                                .sys
                                .vout_manager
                                .lock()
                                .map(|mut vm| vm.accept_wnd(window_id, width, height))
                                .unwrap_or(VlcWindowType::Dummy);
                            if let Ok(mut rt) = result_type.lock() {
                                *rt = wtype;
                            }
                        }
                        ExecuteBlockOp::WindowCloseLocal { window_id } => {
                            if let Ok(mut vm) = intf.sys.vout_manager.lock() {
                                vm.release_wnd(window_id);
                            }
                        }
                    }
                    completion.signal();
                }
            }
        }

        // Destroy OSLoop.
        if let Ok(mut tracker) = intf.sys.tracker.lock() {
            tracker.loop_destroyed = true;
        }
        queue.close();

        // Save and delete the theme.
        if let Ok(mut theme_guard) = intf.sys.theme.lock()
            && let Some(mut theme) = theme_guard.take()
        {
            theme.save_config();
            intf.sys.logger.dbg("current theme deleted");
        }

        // Save config file.
        if let Ok(mut cfg) = intf.sys.config.lock() {
            cfg.save_config_file();
        }
    }

    // `end:` Destroy singleton objects in reverse order of initialization.
    if let Ok(mut q) = intf.sys.queue.lock() {
        *q = None;
    }
    if let Ok(mut tracker) = intf.sys.tracker.lock() {
        let init_snapshot = tracker.initialized.clone();
        for kind in SINGLETON_DESTROY_ORDER {
            if init_snapshot.contains(&kind) {
                tracker.destroyed.push(kind);
            }
        }
    }

    if b_error {
        intf.sys.b_error.store(true, Ordering::Release);
        intf.sys.init_wait.post();
    }
}

// ---------------------------------------------------------------------------
// Vout window integration (`vlc_window_t` & `vout_window_skins_t`)
// ---------------------------------------------------------------------------

static NEXT_WINDOW_ID: AtomicU64 = AtomicU64::new(1);

/// Window handle type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowType {
    #[default]
    Dummy,
    Xid,
    Hwnd,
    NsObject,
    Wayland,
}

/// Window enable configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Per-window private state (`vout_window_skins_t`).
#[derive(Clone)]
pub struct VoutWindowSkins {
    pub intf: Arc<SkinsIntf>,
    pub cfg: VlcWindowCfg,
}

/// Pure-Rust representation of `vlc_window_t` for the `skins2` vout window plugin.
pub struct VlcWindow {
    pub id: u64,
    pub window_type: VlcWindowType,
    pub sys: Option<VoutWindowSkins>,
    vars: HashMap<String, VlcValue>,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcWindow {
    pub fn new() -> Self {
        Self {
            id: NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed),
            window_type: VlcWindowType::Dummy,
            sys: None,
            vars: HashMap::new(),
        }
    }

    pub fn set_var_bool(&mut self, name: impl Into<String>, value: bool) {
        self.vars.insert(name.into(), VlcValue::Bool(value));
    }

    pub fn inherit_bool(&self, name: &str, default_val: bool) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => default_val,
        }
    }
}

/// `WindowOpen`: probes `video-wallpaper`, `embedded-video`, `skin_load_intf`,
/// and `skinned-video`, attaching `VoutWindowSkins` to `wnd`.
pub fn window_open(registry: &SkinLoadRegistry, wnd: &mut VlcWindow) -> VlcResult<()> {
    if wnd.inherit_bool("video-wallpaper", false) || !wnd.inherit_bool("embedded-video", true) {
        return Err(VlcError::Generic(
            "video-wallpaper or non-embedded video disables skinned window".to_string(),
        ));
    }

    let guard = registry
        .state
        .lock()
        .map_err(|_| VlcError::Generic("skin_load_lock poisoned".to_string()))?;
    let intf = guard
        .intf
        .as_ref()
        .ok_or_else(|| VlcError::Generic("skins2 interface is not open".to_string()))?
        .clone();

    let skinned_video = intf
        .sys
        .config
        .lock()
        .map(|c| c.inherit_bool("skinned-video"))
        .unwrap_or(false);
    if !skinned_video {
        return Err(VlcError::Generic("skinned-video is disabled".to_string()));
    }

    wnd.sys = Some(VoutWindowSkins {
        intf,
        cfg: VlcWindowCfg::default(),
    });
    wnd.window_type = VlcWindowType::Dummy;
    Ok(())
}

/// `WindowClose` (`ops.destroy`): releases `vout_window_skins_t`.
pub fn window_close(wnd: &mut VlcWindow) {
    wnd.sys = None;
}

/// `WindowEnable`: synchronizes with `skin_load_lock`, runs `WindowOpenLocal`
/// synchronously in the skins2 thread, checks `VLC_WINDOW_TYPE_DUMMY`, applies
/// fullscreen if requested, and increments `skin_load_rc`.
pub fn window_enable(
    registry: &SkinLoadRegistry,
    wnd: &mut VlcWindow,
    cfg: VlcWindowCfg,
) -> VlcResult<()> {
    let mut guard = registry
        .state
        .lock()
        .map_err(|_| VlcError::Generic("skin_load_lock poisoned".to_string()))?;

    let intf = guard
        .intf
        .as_ref()
        .ok_or_else(|| VlcError::Generic("skins2 interface already closed".to_string()))?
        .clone();

    {
        let sys = wnd
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("window not opened".to_string()))?;
        sys.cfg = cfg;
    }

    let result_type = Arc::new(Mutex::new(VlcWindowType::Dummy));
    if let Some(queue) = intf.queue() {
        queue.execute_wait(ExecuteBlockOp::WindowOpenLocal {
            window_id: wnd.id,
            width: cfg.width,
            height: cfg.height,
            result_type: Arc::clone(&result_type),
        });
    }

    wnd.window_type = result_type
        .lock()
        .map(|g| *g)
        .unwrap_or(VlcWindowType::Dummy);

    if wnd.window_type == VlcWindowType::Dummy {
        intf.sys.logger.dbg("Vout window creation failed");
        return Err(VlcError::Generic("Vout window creation failed".to_string()));
    }

    if cfg.is_fullscreen {
        window_set_fullscreen(wnd, None);
    }

    guard.rc += 1;
    Ok(())
}

/// `WindowDisable`: runs `WindowCloseLocal` in the skins2 thread, resets
/// `window_type` to `Dummy`, decrements `skin_load_rc`, and signals `skin_load_wait`.
pub fn window_disable(registry: &SkinLoadRegistry, wnd: &mut VlcWindow) {
    let mut guard = match registry.state.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };

    if let Some(intf) = guard.intf.as_ref()
        && let Some(queue) = intf.queue()
    {
        queue.execute_wait(ExecuteBlockOp::WindowCloseLocal { window_id: wnd.id });
    }

    wnd.window_type = VlcWindowType::Dummy;
    guard.rc = guard.rc.saturating_sub(1);
    registry.wait.notify_all();
}

/// `WindowResize`: posts `CmdResizeVout` unless either dimension is zero.
pub fn window_resize(wnd: &VlcWindow, width: u32, height: u32) {
    if width == 0 || height == 0 {
        return;
    }
    if let Some(sys) = wnd.sys.as_ref()
        && let Some(queue) = sys.intf.queue()
    {
        queue.push(SkinsCommand::ResizeVout {
            window_id: wnd.id,
            width: width as i32,
            height: height as i32,
        });
    }
}

/// `WindowSetState`: posts `CmdSetOnTop` based on `VLC_WINDOW_STATE_ABOVE`.
pub fn window_set_state(wnd: &VlcWindow, state: u32) {
    if let Some(sys) = wnd.sys.as_ref()
        && let Some(queue) = sys.intf.queue()
    {
        let on_top = (state & VLC_WINDOW_STATE_ABOVE) != 0;
        queue.push(SkinsCommand::SetOnTop { on_top });
    }
}

/// `WindowUnsetFullscreen`: posts `CmdSetFullscreen(..., false)`.
pub fn window_unset_fullscreen(wnd: &VlcWindow) {
    if let Some(sys) = wnd.sys.as_ref()
        && let Some(queue) = sys.intf.queue()
    {
        queue.push(SkinsCommand::SetFullscreen {
            window_id: wnd.id,
            fullscreen: false,
        });
    }
}

/// `WindowSetFullscreen`: posts `CmdSetFullscreen(..., true)`.
pub fn window_set_fullscreen(wnd: &VlcWindow, _output: Option<&str>) {
    if let Some(sys) = wnd.sys.as_ref()
        && let Some(queue) = sys.intf.queue()
    {
        queue.push(SkinsCommand::SetFullscreen {
            window_id: wnd.id,
            fullscreen: true,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_descriptor_and_constants() {
        let desc = skins2_module_descriptor();
        assert_eq!(desc.license, VLC_MODULE_LICENSE);
        assert_eq!(desc.shortname, "Skins");
        assert_eq!(desc.description, "Skinnable Interface");
        assert_eq!(desc.capability, "interface");
        assert_eq!(desc.score, 30);
        assert_eq!(desc.shortcut, "skins");
        assert_eq!(desc.submodules.len(), 1);
        assert_eq!(desc.submodules[0].capability, "vout window");
        assert_eq!(desc.submodules[0].score, 51);
        assert_eq!(desc.options.len(), 7);

        let cfg_opt = desc
            .options
            .iter()
            .find(|o| o.name == "skins2-config")
            .expect("skins2-config option");
        assert!(cfg_opt.private);
        assert!(!cfg_opt.win32_only);

        let systray_opt = desc
            .options
            .iter()
            .find(|o| o.name == "skins2-systray")
            .expect("skins2-systray option");
        assert!(systray_opt.win32_only);
        assert_eq!(systray_opt.default, SkinsOptionDefault::Bool(true));
    }

    #[test]
    fn test_singleton_failure_triggers_reverse_teardown() {
        let registry = SkinLoadRegistry::new();
        let playlist = Arc::new(SkinsPlaylist::new(true));
        let config = SkinsConfig::new();
        let opts = SkinsLaunchOptions {
            fail_singleton: Some(SingletonKind::VarManager),
            ..Default::default()
        };

        let err = open_interface(&registry, config, playlist, opts)
            .err()
            .expect("expected failure");
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(!registry.has_active_intf());
    }

    #[test]
    fn test_no_skins_found_logs_error_and_saves_config() {
        let registry = SkinLoadRegistry::new();
        let playlist = Arc::new(SkinsPlaylist::new(true));
        let config = SkinsConfig::new(); // skins2-last is ""
        let intf = open_interface(
            &registry,
            config,
            Arc::clone(&playlist),
            SkinsLaunchOptions::default(),
        )
        .expect("open_interface succeeds even when no skin is loaded");

        assert!(registry.has_active_intf());
        assert!(
            intf.logger()
                .entries()
                .iter()
                .any(|e| e.level == SkinsLogLevel::Error && e.message == "no skins found : exiting")
        );

        close_interface(&registry, &intf);

        assert!(!registry.has_active_intf());
        assert!(!playlist.is_playing());
        assert_eq!(playlist.stop_calls(), 1);
        assert_eq!(intf.sys.config.lock().unwrap().saved_count, 1);

        let tracker = intf.sys.tracker.lock().unwrap();
        assert_eq!(tracker.initialized, SINGLETON_INIT_ORDER);
        assert_eq!(tracker.destroyed, SINGLETON_DESTROY_ORDER);
        assert!(tracker.loop_entered && tracker.loop_destroyed);
    }

    #[test]
    fn test_window_open_preconditions_and_commands() {
        let registry = SkinLoadRegistry::new();
        let mut wnd = VlcWindow::new();

        // Fails before interface is opened.
        assert!(window_open(&registry, &mut wnd).is_err());

        let mut cfg = SkinsConfig::new();
        cfg.set_string("skins2-last", "default.vlt");
        let playlist = Arc::new(SkinsPlaylist::new(false));
        let intf = open_interface(&registry, cfg, playlist, SkinsLaunchOptions::default())
            .expect("open_interface");

        // Rejects video-wallpaper = true.
        wnd.set_var_bool("video-wallpaper", true);
        assert!(window_open(&registry, &mut wnd).is_err());
        wnd.set_var_bool("video-wallpaper", false);

        // Rejects embedded-video = false.
        wnd.set_var_bool("embedded-video", false);
        assert!(window_open(&registry, &mut wnd).is_err());
        wnd.set_var_bool("embedded-video", true);

        // Succeeds when embedded-video=true, video-wallpaper=false, skinned-video=true.
        window_open(&registry, &mut wnd).expect("window_open");
        assert_eq!(wnd.window_type, VlcWindowType::Dummy);

        // Zero-dimension resize is ignored.
        window_resize(&wnd, 0, 480);
        window_resize(&wnd, 640, 0);
        window_resize(&wnd, 1280, 720);
        window_set_state(&wnd, VLC_WINDOW_STATE_ABOVE);
        window_set_fullscreen(&wnd, None);
        window_unset_fullscreen(&wnd);

        let history = intf.queue().unwrap().command_history();
        assert_eq!(
            history,
            vec![
                "CmdResizeVout",
                "CmdSetOnTop",
                "CmdSetFullscreen",
                "CmdSetFullscreen",
            ]
        );

        window_close(&mut wnd);
        assert!(wnd.sys.is_none());
        close_interface(&registry, &intf);
    }

    #[test]
    fn test_window_enable_disable_refcount_and_rejection() {
        let registry = SkinLoadRegistry::new();
        let mut cfg = SkinsConfig::new();
        cfg.set_string("skins2-last", "my_skin.vlt");
        let playlist = Arc::new(SkinsPlaylist::new(true));
        let intf = open_interface(&registry, cfg, playlist, SkinsLaunchOptions::default())
            .expect("open_interface");

        let mut wnd = VlcWindow::new();
        window_open(&registry, &mut wnd).expect("window_open");

        let win_cfg = VlcWindowCfg {
            is_fullscreen: true,
            is_decorated: false,
            width: 800,
            height: 600,
        };
        window_enable(&registry, &mut wnd, win_cfg).expect("window_enable");
        assert_ne!(wnd.window_type, VlcWindowType::Dummy);
        assert_eq!(registry.active_refcount(), 1);

        // Force rejection -> returns error and does not increment rc.
        let mut rejected_wnd = VlcWindow::new();
        window_open(&registry, &mut rejected_wnd).expect("window_open");
        let zero_cfg = VlcWindowCfg {
            is_fullscreen: false,
            is_decorated: false,
            width: 0,
            height: 0,
        };
        assert!(window_enable(&registry, &mut rejected_wnd, zero_cfg).is_err());
        assert_eq!(rejected_wnd.window_type, VlcWindowType::Dummy);
        assert_eq!(registry.active_refcount(), 1);

        window_disable(&registry, &mut wnd);
        assert_eq!(wnd.window_type, VlcWindowType::Dummy);
        assert_eq!(registry.active_refcount(), 0);

        window_close(&mut rejected_wnd);
        window_close(&mut wnd);
        close_interface(&registry, &intf);
        assert!(
            intf.logger()
                .entries()
                .iter()
                .any(|e| e.message == "current theme deleted")
        );
    }
}
