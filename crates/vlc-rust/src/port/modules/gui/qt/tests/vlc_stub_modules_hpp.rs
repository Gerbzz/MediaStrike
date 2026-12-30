//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/vlc_stub_modules.hpp`
//! (Qt testing environment with stubbed LibVLC modules).
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (`GPL-2.0-or-later`; compatible with VLC `LGPL-2.1-or-later` / `GPL-2.0-or-later`
//! module provenance).
//!
//! Allows instantiating a controlled LibVLC testing environment with stubbed
//! `interface`, `renderer_discovery`, `renderer probe`, and `medialibrary` modules
//! so Qt models depending on VLC can be exercised deterministically without
//! spawning real GUI compositors or hardware discovery backends.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Name of the built-in stub module bundle (`MODULE_NAME` in `vlc_stub_modules`).
pub const STUB_MODULE_NAME: &str = "module_faker";

/// Default QTest watchdog timeout in milliseconds (`5000`).
pub const DEFAULT_TEST_TIMEOUT_MS: u64 = 5_000;

/// Default LibVLC arguments passed during `VLCTestingEnv::init`.
pub const TEST_DEFAULT_ARGS: [&str; 5] = [
    "-v",
    "--vout=vdummy",
    "--aout=adummy",
    "--text-renderer=tdummy",
    "--media-library",
];

/// Capability identifiers registered by the stub module bundle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum StubCapability {
    Interface,
    RendererDiscovery,
    RendererProbe,
    MediaLibrary,
}

impl StubCapability {
    /// Returns the VLC module capability string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Interface => "interface",
            Self::RendererDiscovery => "renderer_discovery",
            Self::RendererProbe => "renderer probe",
            Self::MediaLibrary => "medialibrary",
        }
    }

    /// Returns the module priority score configured in `vlc_stub_modules`.
    pub const fn score(self) -> i32 {
        match self {
            Self::Interface | Self::RendererDiscovery => 0,
            Self::RendererProbe | Self::MediaLibrary => 10_000,
        }
    }
}

/// Descriptor for a stubbed VLC module registered in the testing environment.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StubModuleDescriptor {
    pub name: String,
    pub capability: StubCapability,
    pub shortcut: Option<String>,
    pub score: i32,
}

/// Probe result produced by the stubbed `"renderer probe"` module.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererProbeEntry {
    pub name: String,
    pub long_name: String,
}

/// Stubbed renderer item surfaced by a `VlcRendererDiscoveryStub`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StubRendererItem {
    pub name: String,
    pub item_type: String,
    pub sout: String,
    pub can_audio: bool,
    pub can_video: bool,
}

/// Stubbed `vlc_renderer_discovery_t` instance.
///
/// Valid once opened via [`VLCTestingEnv::open_renderer_discovery`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcRendererDiscoveryStub {
    pub name: String,
    pub long_name: String,
    pub opened: bool,
    pub items: Vec<StubRendererItem>,
}

impl VlcRendererDiscoveryStub {
    /// Creates a new opened stub renderer discovery instance.
    pub fn new(name: impl Into<String>, long_name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            long_name: long_name.into(),
            opened: true,
            items: Vec::new(),
        }
    }

    /// Adds a simulated renderer item to the discovery instance.
    pub fn add_item(&mut self, item: StubRendererItem) {
        self.items.push(item);
    }

    /// Removes a simulated renderer item by name, returning `true` if present.
    pub fn remove_item(&mut self, name: &str) -> bool {
        if let Some(pos) = self.items.iter().position(|item| item.name == name) {
            self.items.remove(pos);
            true
        } else {
            false
        }
    }
}

/// Upstream C type alias for [`VlcRendererDiscoveryStub`].
pub type vlc_renderer_discovery_t = VlcRendererDiscoveryStub;

/// Stubbed `vlc_medialibrary_module_t` callbacks returning deterministic
/// empty/generic responses in test environments.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct StubMediaLibrary {
    pub opened: bool,
}

impl StubMediaLibrary {
    /// Stub `MLGet`: returns `None` (`nullptr` in upstream C++).
    pub fn get(&self, _query: i32) -> Option<VlcValue> {
        None
    }

    /// Stub `MLList`: returns `VlcError::Generic` (`VLC_EGENERIC` in upstream C++).
    pub fn list(&self, _query: i32) -> VlcResult<Vec<VlcValue>> {
        Err(VlcError::Generic("stub medialibrary list not implemented".to_owned()))
    }

    /// Stub `MLControl`: returns `VlcError::Generic` (`VLC_EGENERIC` in upstream C++).
    pub fn control(&self, _command: i32) -> VlcResult<()> {
        Err(VlcError::Generic(
            "stub medialibrary control not implemented".to_owned(),
        ))
    }
}

/// Minimal stubbed `qt_intf_t` instance created by `OpenIntf`.
///
/// Mirrors upstream contract: no Qt UI objects (`MainCtx`, `Compositor`, etc.)
/// are instantiated in this test fixture.
#[derive(Debug, Clone, PartialEq)]
pub struct QtIntfStub {
    pub logger_header: String,
    pub module_name: String,
    pub has_main_ctx: bool,
    pub has_compositor: bool,
    pub playlist_id: u64,
    pub player_id: u64,
    pub vars: BTreeMap<String, VlcValue>,
}

impl QtIntfStub {
    /// Constructs a new minimal `qt_intf_t` stub bound to a playlist and player ID.
    pub fn new(playlist_id: u64, player_id: u64) -> Self {
        Self {
            logger_header: "qt".to_owned(),
            module_name: STUB_MODULE_NAME.to_owned(),
            has_main_ctx: false,
            has_compositor: false,
            playlist_id,
            player_id,
            vars: BTreeMap::new(),
        }
    }
}

/// Upstream C++ type alias for [`QtIntfStub`].
pub type qt_intf_t = QtIntfStub;

/// Stubbed `libvlc_instance_t` representing an initialized LibVLC core in tests.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibVlcInstanceStub {
    pub args: Vec<String>,
    pub modules: Vec<StubModuleDescriptor>,
    pub active_interfaces: Vec<String>,
    pub playing: bool,
    pub media_library: StubMediaLibrary,
    pub meta: VlcMeta,
}

impl LibVlcInstanceStub {
    /// Creates a new stubbed LibVLC instance with the provided CLI arguments
    /// and registers the default `module_faker` capabilities.
    pub fn new<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let modules = vec![
            StubModuleDescriptor {
                name: STUB_MODULE_NAME.to_owned(),
                capability: StubCapability::Interface,
                shortcut: None,
                score: StubCapability::Interface.score(),
            },
            StubModuleDescriptor {
                name: STUB_MODULE_NAME.to_owned(),
                capability: StubCapability::RendererDiscovery,
                shortcut: Some("rd".to_owned()),
                score: StubCapability::RendererDiscovery.score(),
            },
            StubModuleDescriptor {
                name: STUB_MODULE_NAME.to_owned(),
                capability: StubCapability::RendererProbe,
                shortcut: None,
                score: StubCapability::RendererProbe.score(),
            },
            StubModuleDescriptor {
                name: STUB_MODULE_NAME.to_owned(),
                capability: StubCapability::MediaLibrary,
                shortcut: None,
                score: StubCapability::MediaLibrary.score(),
            },
        ];

        Self {
            args: args.into_iter().map(Into::into).collect(),
            modules,
            active_interfaces: Vec::new(),
            playing: false,
            media_library: StubMediaLibrary { opened: true },
            meta: VlcMeta::new(),
        }
    }

    /// Registers an interface module name (`libvlc_InternalAddIntf`).
    pub fn add_interface(&mut self, name: impl Into<String>) {
        self.active_interfaces.push(name.into());
    }

    /// Starts internal playlist playback (`libvlc_InternalPlay`).
    pub fn internal_play(&mut self) {
        self.playing = true;
    }
}

/// Upstream C type alias for [`LibVlcInstanceStub`].
pub type libvlc_instance_t = LibVlcInstanceStub;

/// Controlled LibVLC test environment with stubbed modules (`VLCTestingEnv`).
///
/// Instantiates a `libvlc_instance_t` stub and a minimal `qt_intf_t` stub
/// without Qt UI objects (`MainCtx`, `Compositor`, etc.), and provides
/// configurable renderer discovery probing for unit tests.
///
/// Unlike upstream C++ where module callbacks relied on a global `testenv`
/// singleton pointer, this pure-Rust implementation encapsulates all state
/// per instance so multiple tests can execute concurrently without interference.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCTestingEnv {
    /// LibVLC instance handle; `Some(...)` after a successful `init()`.
    pub libvlc: Option<LibVlcInstanceStub>,
    /// Minimal Qt interface handle (no `MainCtx` or `Compositor`); `Some(...)` after `init()`.
    pub intf: Option<QtIntfStub>,
    /// Active renderer discovery instance; `Some(...)` once opened.
    pub renderDiscovery: Option<VlcRendererDiscoveryStub>,
    /// When `false`, renderer probing yields no stub renderer discovery modules.
    pub renderDiscoveryProbeEnabled: bool,
}

impl Default for VLCTestingEnv {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCTestingEnv {
    /// Constructs an uninitialized `VLCTestingEnv` with
    /// `renderDiscoveryProbeEnabled = true`.
    pub fn new() -> Self {
        Self {
            libvlc: None,
            intf: None,
            renderDiscovery: None,
            renderDiscoveryProbeEnabled: true,
        }
    }

    /// Initializes the stubbed LibVLC instance, starts internal playback, and
    /// attaches the minimal `qt_intf_t` interface stub.
    ///
    /// Returns `true` on success, matching `bool VLCTestingEnv::init()`.
    pub fn init(&mut self) -> bool {
        self.init_with_result().is_ok()
    }

    /// Initializes the testing environment, returning a [`VlcResult`] for callers
    /// that prefer structured error handling.
    pub fn init_with_result(&mut self) -> VlcResult<()> {
        if self.is_initialized() {
            return Ok(());
        }

        let mut instance = LibVlcInstanceStub::new(TEST_DEFAULT_ARGS);
        instance.add_interface(STUB_MODULE_NAME);
        instance.internal_play();

        let intf = QtIntfStub::new(1, 1);

        self.libvlc = Some(instance);
        self.intf = Some(intf);
        Ok(())
    }

    /// Returns `true` if both `libvlc` and `intf` have been initialized.
    pub fn is_initialized(&self) -> bool {
        self.libvlc.is_some() && self.intf.is_some()
    }

    /// Runs the stubbed `"renderer probe"` module (`vlc_rd_probe_open`).
    ///
    /// Yields the `"rd"` stub renderer when `renderDiscoveryProbeEnabled` is
    /// `true`, or an empty list when `false`.
    pub fn probe_renderers(&self) -> Vec<RendererProbeEntry> {
        if !self.is_initialized() || !self.renderDiscoveryProbeEnabled {
            return Vec::new();
        }
        vec![RendererProbeEntry {
            name: "rd".to_owned(),
            long_name: "a fake renderer for testing purpose".to_owned(),
        }]
    }

    /// Opens the stubbed renderer discovery module matching `shortcut` (`"rd"`),
    /// populating `self.renderDiscovery` (`OpenRD`).
    pub fn open_renderer_discovery(
        &mut self,
        shortcut: &str,
    ) -> VlcResult<&mut VlcRendererDiscoveryStub> {
        if !self.is_initialized() {
            return Err(VlcError::NoObj);
        }
        if shortcut != "rd" {
            return Err(VlcError::NotFound(format!(
                "renderer discovery module '{shortcut}' not found"
            )));
        }
        self.renderDiscovery = Some(VlcRendererDiscoveryStub::new(
            "rd",
            "a fake renderer for testing purpose",
        ));
        self.renderDiscovery.as_mut().ok_or(VlcError::NoObj)
    }

    /// Closes the active renderer discovery stub (`CloseRD`), clearing `renderDiscovery`.
    pub fn close_renderer_discovery(&mut self) {
        self.renderDiscovery = None;
    }

    /// Releases all stub handles (`~VLCTestingEnv`).
    pub fn shutdown(&mut self) {
        self.renderDiscovery = None;
        self.intf = None;
        self.libvlc = None;
    }
}

impl Drop for VLCTestingEnv {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_defaults_and_init_populate_libvlc_and_intf() {
        let mut env = VLCTestingEnv::new();
        assert!(env.libvlc.is_none());
        assert!(env.intf.is_none());
        assert!(env.renderDiscovery.is_none());
        assert!(env.renderDiscoveryProbeEnabled);

        assert!(env.init());
        assert!(env.is_initialized());

        let libvlc = env.libvlc.as_ref().expect("libvlc initialized");
        assert!(libvlc.playing);
        assert_eq!(libvlc.args, TEST_DEFAULT_ARGS.map(str::to_owned));
        assert_eq!(libvlc.active_interfaces, vec![STUB_MODULE_NAME.to_owned()]);
        assert!(libvlc.media_library.opened);
        assert_eq!(libvlc.media_library.get(0), None);
        assert!(libvlc.media_library.list(0).is_err());
        assert!(libvlc.media_library.control(0).is_err());

        let intf = env.intf.as_ref().expect("intf initialized");
        assert_eq!(intf.logger_header, "qt");
        assert!(!intf.has_main_ctx);
        assert!(!intf.has_compositor);
    }

    #[test]
    fn renderer_probe_respects_enabled_flag_and_init_state() {
        let mut env = VLCTestingEnv::new();
        assert!(env.probe_renderers().is_empty());

        assert!(env.init());
        let probed = env.probe_renderers();
        assert_eq!(probed.len(), 1);
        assert_eq!(probed[0].name, "rd");
        assert_eq!(probed[0].long_name, "a fake renderer for testing purpose");

        env.renderDiscoveryProbeEnabled = false;
        assert!(env.probe_renderers().is_empty());
    }

    #[test]
    fn renderer_discovery_lifecycle_and_shutdown() {
        let mut env = VLCTestingEnv::new();
        assert_eq!(
            env.open_renderer_discovery("rd"),
            Err(VlcError::NoObj)
        );

        assert!(env.init());
        assert!(matches!(
            env.open_renderer_discovery("unknown"),
            Err(VlcError::NotFound(_))
        ));

        let rd = env
            .open_renderer_discovery("rd")
            .expect("stub rd module opens");
        rd.add_item(StubRendererItem {
            name: "StubCast".to_owned(),
            item_type: "chromecast".to_owned(),
            sout: "dummy".to_owned(),
            can_audio: true,
            can_video: true,
        });
        assert_eq!(rd.items.len(), 1);
        assert!(rd.remove_item("StubCast"));
        assert!(!rd.remove_item("StubCast"));

        env.close_renderer_discovery();
        assert!(env.renderDiscovery.is_none());

        env.shutdown();
        assert!(!env.is_initialized());
    }

    #[test]
    fn stub_capabilities_match_upstream_scores() {
        assert_eq!(StubCapability::Interface.as_str(), "interface");
        assert_eq!(StubCapability::Interface.score(), 0);
        assert_eq!(
            StubCapability::RendererDiscovery.as_str(),
            "renderer_discovery"
        );
        assert_eq!(StubCapability::RendererProbe.as_str(), "renderer probe");
        assert_eq!(StubCapability::RendererProbe.score(), 10_000);
        assert_eq!(StubCapability::MediaLibrary.as_str(), "medialibrary");
        assert_eq!(StubCapability::MediaLibrary.score(), 10_000);
    }
}
