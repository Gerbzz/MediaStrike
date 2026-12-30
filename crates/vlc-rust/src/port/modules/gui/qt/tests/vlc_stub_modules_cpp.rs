//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/vlc_stub_modules.cpp`
//! (and its companion header `modules/gui/qt/tests/vlc_stub_modules.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//!   within the broader VLC codebase (LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Provides stubbed VLC modules (`interface`, `renderer_discovery`,
//! `renderer probe`, and `medialibrary`) and the [`VlcTestingEnv`] harness
//! for deterministic headless testing of Qt UI models without a live display
//! server or dynamic plugin loader.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Name of the stub plugin module (`#define MODULE_NAME module_faker`).
pub const MODULE_NAME: &str = "module_faker";

/// Default QTest timeout in milliseconds when `VLC_TEST_TIMEOUT` is unset or invalid.
pub const DEFAULT_QTEST_TIMEOUT_MS: i64 = 5_000;

/// Probe return code stopping further probing (`VLC_PROBE_STOP`).
pub const VLC_PROBE_STOP: i32 = 1;

/// Fake renderer discovery shortcut and probe identifier.
pub const RD_PROBE_NAME: &str = "rd";

/// Fake renderer discovery human-readable description.
pub const RD_PROBE_LONGNAME: &str = "a fake renderer for testing purpose";

/// Default libvlc CLI arguments passed by [`VlcTestingEnv::init`].
pub const TEST_DEFAULTS_ARGS: [&str; 5] = [
    "-v",
    "--vout=vdummy",
    "--aout=adummy",
    "--text-renderer=tdummy",
    "--media-library",
];

/// Number of default libvlc arguments (`TEST_DEFAULTS_NARGS`).
pub const TEST_DEFAULTS_NARGS: usize = TEST_DEFAULTS_ARGS.len();

static NEXT_ENV_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static ACTIVE_TEST_ENV_ID: RefCell<Option<u64>> = const { RefCell::new(None) };
}

/// Placeholder mirroring `namespace vlc { class Compositor {}; }` in the upstream stub.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Compositor;

/// Probe completion status returned by probe callbacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VlcProbeStatus {
    Continue,
    Stop,
}

impl VlcProbeStatus {
    /// Converts the probe status to its upstream C integer code.
    pub const fn code(self) -> i32 {
        match self {
            Self::Continue => 0,
            Self::Stop => VLC_PROBE_STOP,
        }
    }
}

/// Single entry registered by a renderer discovery probe (`vlc_rd_probe_add`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcProbeItem {
    pub name: String,
    pub longname: String,
}

/// Probe collector passed to `vlc_rd_probe_open` (`struct vlc_probe_t`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VlcProbe {
    pub items: Vec<VlcProbeItem>,
}

impl VlcProbe {
    /// Creates an empty probe collector.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a discovered renderer probe entry (`vlc_rd_probe_add`).
    pub fn add(&mut self, name: impl Into<String>, longname: impl Into<String>) {
        self.items.push(VlcProbeItem {
            name: name.into(),
            longname: longname.into(),
        });
    }
}

/// Stub logger instance (`vlc_logger_t`) created via `vlc_LogHeaderCreate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLogger {
    pub header: Option<String>,
    pub active: bool,
}

impl VlcLogger {
    /// Creates a root logger for a `libvlc_int_t` instance.
    pub fn root() -> Self {
        Self {
            header: None,
            active: true,
        }
    }

    /// Creates a header-prefixed logger (`vlc_LogHeaderCreate(parent, header)`).
    pub fn with_header(parent: &Self, header: impl Into<String>) -> VlcResult<Self> {
        if !parent.active {
            return Err(VlcError::Generic("parent logger is inactive".into()));
        }
        let header = header.into();
        if header.is_empty() {
            return Err(VlcError::InvalidArg("logger header must not be empty".into()));
        }
        Ok(Self {
            header: Some(header),
            active: true,
        })
    }

    /// Destroys the logger (`vlc_LogDestroy`).
    pub fn destroy(&mut self) {
        self.active = false;
    }
}

/// Stub player state (`vlc_player_t`) associated with the main playlist.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VlcPlayer {
    pub started: bool,
    pub position_ticks: VlcTick,
}

/// Stub main playlist (`vlc_playlist_t`) associated with an interface thread.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VlcPlaylist {
    pub id: u64,
    pub player: VlcPlayer,
}

impl VlcPlaylist {
    /// Returns a clone/snapshot of the playlist player (`vlc_playlist_GetPlayer`).
    pub fn player(&self) -> &VlcPlayer {
        &self.player
    }
}

/// Stubbed Qt interface object (`qt_intf_t`) without UI compositor objects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtIntf {
    pub logger: VlcLogger,
    pub playlist: VlcPlaylist,
    pub player: VlcPlayer,
    pub intf_id: u64,
}

/// Interface thread object (`intf_thread_t`) passed to `OpenIntf` / `CloseIntf`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntfThread {
    pub id: u64,
    pub module_name: String,
    pub p_sys: Option<QtIntf>,
}

impl IntfThread {
    /// Creates a new interface thread descriptor for `module_name`.
    pub fn new(id: u64, module_name: impl Into<String>) -> Self {
        Self {
            id,
            module_name: module_name.into(),
            p_sys: None,
        }
    }
}

/// Stub renderer discovery object (`vlc_renderer_discovery_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRendererDiscovery {
    pub name: String,
    pub opened: bool,
}

impl VlcRendererDiscovery {
    /// Creates a renderer discovery handle with the given shortcut or name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            opened: false,
        }
    }
}

/// Media library query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VlcMlQueryParams {
    pub desc: bool,
    pub nb_items: u32,
    pub offset: u32,
    pub pattern: Option<String>,
}

/// Callback signature for `vlc_medialibrary_module_t::pf_get`.
pub type MlGetFn = fn(&VlcMediaLibraryModule, i32, &[VlcValue]) -> Option<VlcValue>;

/// Callback signature for `vlc_medialibrary_module_t::pf_list`.
pub type MlListFn =
    fn(&VlcMediaLibraryModule, i32, Option<&VlcMlQueryParams>, &[VlcValue]) -> VlcResult<Vec<VlcValue>>;

/// Callback signature for `vlc_medialibrary_module_t::pf_control`.
pub type MlControlFn = fn(&mut VlcMediaLibraryModule, i32, &[VlcValue]) -> VlcResult<()>;

/// Stub media library module (`vlc_medialibrary_module_t`).
#[derive(Debug, Clone)]
pub struct VlcMediaLibraryModule {
    pub pf_get: Option<MlGetFn>,
    pub pf_list: Option<MlListFn>,
    pub pf_control: Option<MlControlFn>,
}

impl Default for VlcMediaLibraryModule {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaLibraryModule {
    /// Creates an unbound media library module struct.
    pub const fn new() -> Self {
        Self {
            pf_get: None,
            pf_list: None,
            pf_control: None,
        }
    }

    /// Invokes `pf_get` if bound.
    pub fn get(&self, query: i32, args: &[VlcValue]) -> Option<VlcValue> {
        self.pf_get.and_then(|cb| cb(self, query, args))
    }

    /// Invokes `pf_list` if bound.
    pub fn list(
        &self,
        query: i32,
        params: Option<&VlcMlQueryParams>,
        args: &[VlcValue],
    ) -> VlcResult<Vec<VlcValue>> {
        match self.pf_list {
            Some(cb) => cb(self, query, params, args),
            None => Err(VlcError::Generic("medialibrary pf_list not bound".into())),
        }
    }

    /// Invokes `pf_control` if bound.
    pub fn control(&mut self, query: i32, args: &[VlcValue]) -> VlcResult<()> {
        match self.pf_control {
            Some(cb) => cb(self, query, args),
            None => Err(VlcError::Generic("medialibrary pf_control not bound".into())),
        }
    }
}

/// Stub `libvlc_instance_t` / `libvlc_int_t` state managed by [`VlcTestingEnv`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibVlcInstance {
    pub args: Vec<String>,
    pub logger: VlcLogger,
    pub main_playlist: VlcPlaylist,
    pub interfaces: Vec<IntfThread>,
    pub playing: bool,
    pub released: bool,
}

impl LibVlcInstance {
    /// Mirrors `libvlc_new(argc, argv)`.
    pub fn new<S: AsRef<str>>(args: &[S]) -> VlcResult<Self> {
        Ok(Self {
            args: args.iter().map(|s| s.as_ref().to_string()).collect(),
            logger: VlcLogger::root(),
            main_playlist: VlcPlaylist {
                id: 1,
                player: VlcPlayer::default(),
            },
            interfaces: Vec::new(),
            playing: false,
            released: false,
        })
    }

    /// Mirrors `libvlc_InternalPlay(p_libvlc_int)`.
    pub fn internal_play(&mut self) {
        self.playing = true;
        self.main_playlist.player.started = true;
        self.main_playlist.player.position_ticks = VLC_TICK_0;
        for intf_thread in &mut self.interfaces {
            if let Some(qt_intf) = intf_thread.p_sys.as_mut() {
                qt_intf.playlist = self.main_playlist.clone();
                qt_intf.player = self.main_playlist.player.clone();
            }
        }
    }

    /// Mirrors `libvlc_release(libvlc)`.
    pub fn release(&mut self) {
        self.playing = false;
        self.main_playlist.player.started = false;
        for intf_thread in &mut self.interfaces {
            if let Some(qt_intf) = intf_thread.p_sys.as_mut() {
                qt_intf.playlist = self.main_playlist.clone();
                qt_intf.player = self.main_playlist.player.clone();
            }
        }
        self.logger.destroy();
        self.released = true;
    }
}

/// Capability and metadata descriptor entry matching `vlc_module_begin()` / `add_submodule()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcModuleDescriptor {
    pub name: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcuts: &'static [&'static str],
    pub has_open: bool,
    pub has_close: bool,
}

/// Returns the static module descriptor list declared by `vlc_stub_modules.cpp`.
///
/// Mirrors the primary `"interface"` module plus the three submodules:
/// `"renderer_discovery"` (`"rd"`), `"renderer probe"` (score 10000), and
/// `"medialibrary"` (score 10000).
pub fn vlc_static_modules() -> [VlcModuleDescriptor; 4] {
    [
        VlcModuleDescriptor {
            name: MODULE_NAME,
            capability: "interface",
            score: 0,
            shortcuts: &[],
            has_open: true,
            has_close: true,
        },
        VlcModuleDescriptor {
            name: MODULE_NAME,
            capability: "renderer_discovery",
            score: 0,
            shortcuts: &[RD_PROBE_NAME],
            has_open: true,
            has_close: true,
        },
        VlcModuleDescriptor {
            name: MODULE_NAME,
            capability: "renderer probe",
            score: 10_000,
            shortcuts: &[],
            has_open: true,
            has_close: false,
        },
        VlcModuleDescriptor {
            name: MODULE_NAME,
            capability: "medialibrary",
            score: 10_000,
            shortcuts: &[],
            has_open: true,
            has_close: true,
        },
    ]
}

/// Computed test environment variables mirroring `SetupTestEnvironment()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestEnvironmentVars {
    pub qtest_function_timeout_ms: i64,
    pub vars: BTreeMap<String, String>,
}

/// Computes the deterministic test environment variables from an optional
/// `VLC_TEST_TIMEOUT` value (in seconds) and `top_builddir`.
///
/// Mirrors `SetupTestEnvironment()` without mutating process-wide `env` state
/// (which requires `unsafe` in Rust 2024).
pub fn compute_test_environment(
    vlc_test_timeout: Option<&str>,
    top_builddir: &str,
) -> TestEnvironmentVars {
    let timeout_ms = match vlc_test_timeout.and_then(|s| s.trim().parse::<i64>().ok()) {
        Some(secs) => secs.saturating_mul(1_000),
        None => DEFAULT_QTEST_TIMEOUT_MS,
    };

    let modules_path = if top_builddir.is_empty() {
        "modules".to_string()
    } else {
        format!("{}/modules", top_builddir.trim_end_matches('/'))
    };

    let mut vars = BTreeMap::new();
    vars.insert("QTEST_FUNCTION_TIMEOUT".into(), timeout_ms.to_string());
    vars.insert("VLC_PLUGIN_PATH".into(), modules_path.clone());
    vars.insert("VLC_LIB_PATH".into(), modules_path);

    TestEnvironmentVars {
        qtest_function_timeout_ms: timeout_ms,
        vars,
    }
}

/// Reads `VLC_TEST_TIMEOUT` from the current environment and builds the
/// expected test environment configuration (`SetupTestEnvironment()`).
pub fn setup_test_environment(top_builddir: &str) -> TestEnvironmentVars {
    let raw_timeout = std::env::var("VLC_TEST_TIMEOUT").ok();
    compute_test_environment(raw_timeout.as_deref(), top_builddir)
}

/// Stub `OpenRD`: registers the renderer discovery instance on `env`.
pub fn open_rd(env: &mut VlcTestingEnv, rd: VlcRendererDiscovery) -> VlcResult<()> {
    let mut rd = rd;
    rd.opened = true;
    env.render_discovery = Some(rd);
    Ok(())
}

/// Stub `CloseRD`: clears the renderer discovery instance on `env`.
pub fn close_rd(env: &mut VlcTestingEnv) {
    if let Some(mut rd) = env.render_discovery.take() {
        rd.opened = false;
    }
}

/// Stub `vlc_rd_probe_open`: adds `"rd"` when `env.render_discovery_probe_enabled` is true.
pub fn vlc_rd_probe_open(env: &VlcTestingEnv, probe: &mut VlcProbe) -> VlcProbeStatus {
    if env.render_discovery_probe_enabled {
        probe.add(RD_PROBE_NAME, RD_PROBE_LONGNAME);
    }
    VlcProbeStatus::Stop
}

/// Stub `OpenIntf`: initializes [`QtIntf`] and binds it to `intf_thread` and `env.intf`.
pub fn open_intf(
    env: &mut VlcTestingEnv,
    intf_thread: &mut IntfThread,
    libvlc: &LibVlcInstance,
) -> VlcResult<()> {
    let logger = VlcLogger::with_header(&libvlc.logger, "qt")?;
    let playlist = libvlc.main_playlist.clone();
    let player = playlist.player().clone();

    let qt_intf = QtIntf {
        logger,
        playlist,
        player,
        intf_id: intf_thread.id,
    };

    intf_thread.p_sys = Some(qt_intf.clone());
    env.intf = Some(qt_intf);
    Ok(())
}

/// Stub `CloseIntf`: destroys the logger and clears `intf_thread.p_sys` and `env.intf`.
pub fn close_intf(env: &mut VlcTestingEnv, intf_thread: &mut IntfThread) {
    let Some(mut qt_intf) = intf_thread.p_sys.take() else {
        return;
    };
    qt_intf.logger.destroy();
    env.intf = None;
}

/// Stub `MLGet`: always returns `None` (matching upstream `nullptr`).
pub fn ml_get(_ml: &VlcMediaLibraryModule, _query: i32, _args: &[VlcValue]) -> Option<VlcValue> {
    None
}

/// Stub `MLList`: always returns `Err(VlcError::Generic)` (matching upstream `VLC_EGENERIC`).
pub fn ml_list(
    _ml: &VlcMediaLibraryModule,
    _query: i32,
    _params: Option<&VlcMlQueryParams>,
    _args: &[VlcValue],
) -> VlcResult<Vec<VlcValue>> {
    Err(VlcError::Generic(
        "stub medialibrary list is unimplemented".into(),
    ))
}

/// Stub `MLControl`: always returns `Err(VlcError::Generic)` (matching upstream `VLC_EGENERIC`).
pub fn ml_control(
    _ml: &mut VlcMediaLibraryModule,
    _query: i32,
    _args: &[VlcValue],
) -> VlcResult<()> {
    Err(VlcError::Generic(
        "stub medialibrary control is unimplemented".into(),
    ))
}

/// Stub `MLOpen`: binds `pf_control`, `pf_get`, and `pf_list` on `p_ml`.
pub fn ml_open(p_ml: &mut VlcMediaLibraryModule) -> VlcResult<()> {
    p_ml.pf_control = Some(ml_control);
    p_ml.pf_get = Some(ml_get);
    p_ml.pf_list = Some(ml_list);
    Ok(())
}

/// Stub `MLClose`: no-op cleanup matching `VLC_UNUSED(obj)`.
pub fn ml_close(_p_ml: &mut VlcMediaLibraryModule) {}

/// Testing environment mirroring `struct VLCTestingEnv`.
///
/// Instantiates a stubbed `libvlc` instance with `module_faker` modules so
/// Qt models can be exercised deterministically without real media backends.
#[derive(Debug)]
pub struct VlcTestingEnv {
    id: u64,
    /// Valid after [`VlcTestingEnv::init`] succeeds.
    pub libvlc: Option<LibVlcInstance>,
    /// Pointer/handle to the stubbed Qt interface (no `MainCtx` or `Compositor`).
    pub intf: Option<QtIntf>,
    /// Active renderer discovery instance, if opened.
    pub render_discovery: Option<VlcRendererDiscovery>,
    /// When `false`, [`vlc_rd_probe_open`] reports no renderers.
    pub render_discovery_probe_enabled: bool,
    /// Precomputed test environment variables from `SetupTestEnvironment()`.
    pub test_env_vars: TestEnvironmentVars,
    /// Optional stub medialibrary module opened during testing.
    pub medialibrary: Option<VlcMediaLibraryModule>,
}

impl Default for VlcTestingEnv {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcTestingEnv {
    /// Creates a new `VlcTestingEnv`, enforcing at most one active instance
    /// per thread (mirroring `assert(testenv == nullptr)` in C++).
    ///
    /// # Panics
    /// Panics if another [`VlcTestingEnv`] is already active on the current thread.
    pub fn new() -> Self {
        Self::try_new().expect("another VlcTestingEnv is already active on this thread")
    }

    /// Fallible constructor returning an error if a `VlcTestingEnv` is already
    /// active on the current thread.
    pub fn try_new() -> VlcResult<Self> {
        let id = NEXT_ENV_ID.fetch_add(1, Ordering::Relaxed);
        ACTIVE_TEST_ENV_ID.with(|slot| {
            let mut guard = slot.borrow_mut();
            if guard.is_some() {
                return Err(VlcError::Generic(
                    "VlcTestingEnv is already active on this thread".into(),
                ));
            }
            *guard = Some(id);
            Ok(())
        })?;

        Ok(Self {
            id,
            libvlc: None,
            intf: None,
            render_discovery: None,
            render_discovery_probe_enabled: true,
            test_env_vars: setup_test_environment("."),
            medialibrary: None,
        })
    }

    /// Returns the active `VlcTestingEnv` ID on the current thread, if any.
    pub fn active_thread_env_id() -> Option<u64> {
        ACTIVE_TEST_ENV_ID.with(|slot| *slot.borrow())
    }

    /// Initializes `libvlc`, adds the `module_faker` interface, starts internal
    /// playback, and verifies `self.intf` is populated.
    pub fn init(&mut self) -> bool {
        self.try_init().is_ok()
    }

    /// Fallible initialization mirroring `VLCTestingEnv::init()`.
    pub fn try_init(&mut self) -> VlcResult<()> {
        let mut libvlc = LibVlcInstance::new(&TEST_DEFAULTS_ARGS)?;
        let mut intf_thread = IntfThread::new(1, MODULE_NAME);
        open_intf(self, &mut intf_thread, &libvlc)?;
        libvlc.interfaces.push(intf_thread);
        libvlc.internal_play();
        if let Some(qt_intf) = self.intf.as_mut() {
            qt_intf.playlist = libvlc.main_playlist.clone();
            qt_intf.player = libvlc.main_playlist.player.clone();
        }
        self.libvlc = Some(libvlc);

        if self.intf.is_none() {
            return Err(VlcError::Generic("failed to initialize qt stub interface".into()));
        }
        Ok(())
    }

    /// Runs the stubbed `renderer probe` module against this environment.
    pub fn probe_renderers(&self) -> (VlcProbeStatus, VlcProbe) {
        let mut probe = VlcProbe::new();
        let status = vlc_rd_probe_open(self, &mut probe);
        (status, probe)
    }

    /// Opens the stubbed `renderer_discovery` module on this environment.
    pub fn open_renderer_discovery(&mut self, name: &str) -> VlcResult<()> {
        open_rd(self, VlcRendererDiscovery::new(name))
    }

    /// Closes the stubbed `renderer_discovery` module on this environment.
    pub fn close_renderer_discovery(&mut self) {
        close_rd(self);
    }

    /// Opens and attaches the stubbed `medialibrary` module.
    pub fn open_medialibrary(&mut self) -> VlcResult<&mut VlcMediaLibraryModule> {
        let mut ml = VlcMediaLibraryModule::new();
        ml_open(&mut ml)?;
        self.medialibrary = Some(ml);
        self.medialibrary
            .as_mut()
            .ok_or_else(|| VlcError::Generic("medialibrary missing after open".into()))
    }
}

impl Drop for VlcTestingEnv {
    fn drop(&mut self) {
        if let Some(mut libvlc) = self.libvlc.take() {
            let mut interfaces = std::mem::take(&mut libvlc.interfaces);
            for intf_thread in &mut interfaces {
                close_intf(self, intf_thread);
            }
            libvlc.release();
        }
        close_rd(self);
        if let Some(mut ml) = self.medialibrary.take() {
            ml_close(&mut ml);
        }
        self.intf = None;

        ACTIVE_TEST_ENV_ID.with(|slot| {
            let mut guard = slot.borrow_mut();
            if *guard == Some(self.id) {
                *guard = None;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_static_modules_and_environment_defaults() {
        let mods = vlc_static_modules();
        assert_eq!(mods.len(), 4);
        assert_eq!(mods[0].capability, "interface");
        assert_eq!(mods[1].capability, "renderer_discovery");
        assert_eq!(mods[1].shortcuts, &[RD_PROBE_NAME]);
        assert_eq!(mods[2].capability, "renderer probe");
        assert_eq!(mods[2].score, 10_000);
        assert_eq!(mods[3].capability, "medialibrary");
        assert_eq!(mods[3].score, 10_000);

        let default_env = compute_test_environment(None, "/build");
        assert_eq!(default_env.qtest_function_timeout_ms, 5_000);
        assert_eq!(
            default_env.vars.get("QTEST_FUNCTION_TIMEOUT").map(String::as_str),
            Some("5000")
        );
        assert_eq!(
            default_env.vars.get("VLC_PLUGIN_PATH").map(String::as_str),
            Some("/build/modules")
        );

        let custom_env = compute_test_environment(Some("12"), "/build/");
        assert_eq!(custom_env.qtest_function_timeout_ms, 12_000);
        assert_eq!(
            custom_env.vars.get("QTEST_FUNCTION_TIMEOUT").map(String::as_str),
            Some("12000")
        );
        assert_eq!(
            custom_env.vars.get("VLC_LIB_PATH").map(String::as_str),
            Some("/build/modules")
        );
    }

    #[test]
    fn test_testing_env_init_and_single_active_guard() {
        assert_eq!(VlcTestingEnv::active_thread_env_id(), None);
        {
            let mut env = VlcTestingEnv::new();
            assert!(VlcTestingEnv::active_thread_env_id().is_some());
            assert!(VlcTestingEnv::try_new().is_err());

            assert!(env.init());
            let libvlc = env.libvlc.as_ref().expect("libvlc should be initialized");
            assert!(libvlc.playing);
            assert_eq!(libvlc.args.len(), TEST_DEFAULTS_NARGS);
            assert_eq!(libvlc.args[0], "-v");

            let intf = env.intf.as_ref().expect("qt_intf should be initialized");
            assert_eq!(intf.logger.header.as_deref(), Some("qt"));
            assert!(intf.logger.active);
            assert!(intf.player.started);
        }
        assert_eq!(VlcTestingEnv::active_thread_env_id(), None);
    }

    #[test]
    fn test_renderer_probe_and_discovery_lifecycle() {
        let mut env = VlcTestingEnv::new();
        let (status, probe) = env.probe_renderers();
        assert_eq!(status, VlcProbeStatus::Stop);
        assert_eq!(status.code(), VLC_PROBE_STOP);
        assert_eq!(probe.items.len(), 1);
        assert_eq!(probe.items[0].name, RD_PROBE_NAME);
        assert_eq!(probe.items[0].longname, RD_PROBE_LONGNAME);

        env.render_discovery_probe_enabled = false;
        let (status_disabled, probe_disabled) = env.probe_renderers();
        assert_eq!(status_disabled, VlcProbeStatus::Stop);
        assert!(probe_disabled.items.is_empty());

        env.open_renderer_discovery(RD_PROBE_NAME).unwrap();
        assert!(env.render_discovery.as_ref().is_some_and(|rd| rd.opened));
        env.close_renderer_discovery();
        assert!(env.render_discovery.is_none());
    }

    #[test]
    fn test_stub_medialibrary_callbacks() {
        let mut env = VlcTestingEnv::new();
        let ml = env.open_medialibrary().unwrap();
        assert!(ml.get(1, &[]).is_none());
        assert!(matches!(ml.list(1, None, &[]), Err(VlcError::Generic(_))));
        assert!(matches!(ml.control(1, &[]), Err(VlcError::Generic(_))));
    }
}
