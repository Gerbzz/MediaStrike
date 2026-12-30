//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/qt_wayland_plugin.c`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/qt_wayland_plugin.c`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (see upstream header for full terms).
//!
//! Declares the `QtWayland` VLC plugin module descriptor (`"qtwayland"`
//! compositor capability, score 10, callback `OpenCompositor`) and, when
//! `QT_HAS_WAYLAND_PROTOCOLS` is enabled, registers the `"qtcsdmenu"` submodule
//! (score 10, callbacks `WaylandCSDMenuOpen` / `WaylandCSDMenuClose`).

use crate::prelude::*;

/// Upstream `set_shortname(N_("QtWayland"))`.
pub const QT_WAYLAND_PLUGIN_SHORTNAME: &str = "QtWayland";

/// Upstream `set_description(N_(" calls for compositing with Qt"))`.
pub const QT_WAYLAND_PLUGIN_DESCRIPTION: &str = " calls for compositing with Qt";

/// Primary module capability name (`set_capability("qtwayland", 10)`).
pub const QT_WAYLAND_CAPABILITY: &str = "qtwayland";

/// Primary module capability score (`set_capability("qtwayland", 10)`).
pub const QT_WAYLAND_SCORE: i32 = 10;

/// Primary module open callback symbol (`set_callback(OpenCompositor)`).
pub const QT_WAYLAND_OPEN_CALLBACK: &str = "OpenCompositor";

/// Optional submodule capability name (`set_capability("qtcsdmenu", 10)`).
pub const QT_CSD_MENU_CAPABILITY: &str = "qtcsdmenu";

/// Optional submodule capability score (`set_capability("qtcsdmenu", 10)`).
pub const QT_CSD_MENU_SCORE: i32 = 10;

/// Optional submodule open callback symbol (`WaylandCSDMenuOpen`).
pub const QT_CSD_MENU_OPEN_CALLBACK: &str = "WaylandCSDMenuOpen";

/// Optional submodule close callback symbol (`WaylandCSDMenuClose`).
pub const QT_CSD_MENU_CLOSE_CALLBACK: &str = "WaylandCSDMenuClose";

/// Compile/runtime feature configuration corresponding to `#ifdef QT_HAS_WAYLAND_PROTOCOLS`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct QtWaylandPluginConfig {
    /// Mirrors `QT_HAS_WAYLAND_PROTOCOLS` in upstream `qt_wayland_plugin.c`.
    pub has_wayland_protocols: bool,
}

impl Default for QtWaylandPluginConfig {
    fn default() -> Self {
        Self {
            has_wayland_protocols: true,
        }
    }
}

/// Identifies one of the entrypoints registered by `qt_wayland_plugin.c`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum QtWaylandEntrypoint {
    /// `int OpenCompositor(vlc_object_t* p_this)`
    OpenCompositor,
    /// `int WaylandCSDMenuOpen(qt_csd_menu_t* obj, qt_csd_menu_info* info)`
    WaylandCsdMenuOpen,
    /// `void WaylandCSDMenuClose(vlc_object_t* obj)`
    WaylandCsdMenuClose,
}

impl QtWaylandEntrypoint {
    /// Returns the exact C symbol name from upstream `qt_wayland_plugin.c`.
    pub const fn symbol_name(self) -> &'static str {
        match self {
            Self::OpenCompositor => QT_WAYLAND_OPEN_CALLBACK,
            Self::WaylandCsdMenuOpen => QT_CSD_MENU_OPEN_CALLBACK,
            Self::WaylandCsdMenuClose => QT_CSD_MENU_CLOSE_CALLBACK,
        }
    }
}

/// Submodule descriptor emitted by `add_submodule()` inside `vlc_module_begin()..vlc_module_end()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtWaylandSubmoduleDescriptor {
    pub capability: &'static str,
    pub score: i32,
    pub open_callback: QtWaylandEntrypoint,
    pub close_callback: Option<QtWaylandEntrypoint>,
}

/// Top-level module descriptor emitted by `vlc_module_begin()..vlc_module_end()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtWaylandModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub open_callback: QtWaylandEntrypoint,
    pub close_callback: Option<QtWaylandEntrypoint>,
    pub submodules: Vec<QtWaylandSubmoduleDescriptor>,
}

impl QtWaylandModuleDescriptor {
    /// Looks up a capability across the root module and any registered submodules,
    /// returning `(score, open_callback, close_callback)` if present.
    pub fn find_capability(
        &self,
        capability: &str,
    ) -> Option<(i32, QtWaylandEntrypoint, Option<QtWaylandEntrypoint>)> {
        if self.capability == capability {
            return Some((self.score, self.open_callback, self.close_callback));
        }
        self.submodules
            .iter()
            .find(|sub| sub.capability == capability)
            .map(|sub| (sub.score, sub.open_callback, sub.close_callback))
    }

    /// Returns all capabilities advertised by this plugin descriptor.
    pub fn capabilities(&self) -> Vec<&'static str> {
        let mut caps = Vec::with_capacity(1 + self.submodules.len());
        caps.push(self.capability);
        for sub in &self.submodules {
            caps.push(sub.capability);
        }
        caps
    }
}

/// Builds the VLC module descriptor matching `qt_wayland_plugin.c`.
pub fn build_module_descriptor(config: QtWaylandPluginConfig) -> QtWaylandModuleDescriptor {
    let mut submodules = Vec::new();
    if config.has_wayland_protocols {
        submodules.push(QtWaylandSubmoduleDescriptor {
            capability: QT_CSD_MENU_CAPABILITY,
            score: QT_CSD_MENU_SCORE,
            open_callback: QtWaylandEntrypoint::WaylandCsdMenuOpen,
            close_callback: Some(QtWaylandEntrypoint::WaylandCsdMenuClose),
        });
    }

    QtWaylandModuleDescriptor {
        shortname: QT_WAYLAND_PLUGIN_SHORTNAME,
        description: QT_WAYLAND_PLUGIN_DESCRIPTION,
        capability: QT_WAYLAND_CAPABILITY,
        score: QT_WAYLAND_SCORE,
        open_callback: QtWaylandEntrypoint::OpenCompositor,
        close_callback: None,
        submodules,
    }
}

/// Safe Rust representation of the QtWayland compositor backend bound by `OpenCompositor`.
pub trait QtWaylandCompositorBackend {
    /// Initializes the Wayland compositor backend (`OpenCompositor`).
    fn open_compositor(&mut self, object_name: &str) -> VlcResult<()>;
}

/// Safe Rust representation of the Wayland CSD menu backend bound by
/// `WaylandCSDMenuOpen` / `WaylandCSDMenuClose`.
pub trait QtWaylandCsdMenuBackend {
    /// Opens the Wayland client-side decoration menu (`WaylandCSDMenuOpen`).
    fn open_csd_menu(&mut self, object_name: &str, info_label: &str) -> VlcResult<()>;

    /// Closes the Wayland client-side decoration menu (`WaylandCSDMenuClose`).
    fn close_csd_menu(&mut self, object_name: &str);
}

/// Lifecycle state tracked for an instantiated `qt_wayland_plugin` module/submodule.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub enum QtWaylandPluginState {
    #[default]
    Unloaded,
    CompositorOpen,
    CsdMenuOpen,
}

/// Dispatches `OpenCompositor` against a `QtWaylandCompositorBackend` if the descriptor
/// advertises `"qtwayland"`.
pub fn dispatch_open_compositor<B: QtWaylandCompositorBackend>(
    descriptor: &QtWaylandModuleDescriptor,
    backend: &mut B,
    object_name: &str,
) -> VlcResult<QtWaylandPluginState> {
    let Some((_, entrypoint, _)) = descriptor.find_capability(QT_WAYLAND_CAPABILITY) else {
        return Err(VlcError::NotFound(QT_WAYLAND_CAPABILITY.to_string()));
    };
    if entrypoint != QtWaylandEntrypoint::OpenCompositor {
        return Err(VlcError::Unsupported(entrypoint.symbol_name().to_string()));
    }
    backend.open_compositor(object_name)?;
    Ok(QtWaylandPluginState::CompositorOpen)
}

/// Dispatches `WaylandCSDMenuOpen` against a `QtWaylandCsdMenuBackend` when the
/// `"qtcsdmenu"` submodule is registered (`QT_HAS_WAYLAND_PROTOCOLS`).
pub fn dispatch_csd_menu_open<B: QtWaylandCsdMenuBackend>(
    descriptor: &QtWaylandModuleDescriptor,
    backend: &mut B,
    object_name: &str,
    info_label: &str,
) -> VlcResult<QtWaylandPluginState> {
    let Some((_, entrypoint, _)) = descriptor.find_capability(QT_CSD_MENU_CAPABILITY) else {
        return Err(VlcError::Unsupported(
            "qtcsdmenu requires QT_HAS_WAYLAND_PROTOCOLS".to_string(),
        ));
    };
    if entrypoint != QtWaylandEntrypoint::WaylandCsdMenuOpen {
        return Err(VlcError::Unsupported(entrypoint.symbol_name().to_string()));
    }
    backend.open_csd_menu(object_name, info_label)?;
    Ok(QtWaylandPluginState::CsdMenuOpen)
}

/// Dispatches `WaylandCSDMenuClose` against a `QtWaylandCsdMenuBackend` when the
/// `"qtcsdmenu"` submodule is registered.
pub fn dispatch_csd_menu_close<B: QtWaylandCsdMenuBackend>(
    descriptor: &QtWaylandModuleDescriptor,
    backend: &mut B,
    object_name: &str,
) -> VlcResult<QtWaylandPluginState> {
    let Some((_, _, close_cb)) = descriptor.find_capability(QT_CSD_MENU_CAPABILITY) else {
        return Err(VlcError::Unsupported(
            "qtcsdmenu requires QT_HAS_WAYLAND_PROTOCOLS".to_string(),
        ));
    };
    if close_cb != Some(QtWaylandEntrypoint::WaylandCsdMenuClose) {
        return Err(VlcError::Unsupported(QT_CSD_MENU_CLOSE_CALLBACK.to_string()));
    }
    backend.close_csd_menu(object_name);
    Ok(QtWaylandPluginState::Unloaded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockWaylandBackend {
        compositor_opened: Vec<String>,
        csd_opened: Vec<(String, String)>,
        csd_closed: Vec<String>,
    }

    impl QtWaylandCompositorBackend for MockWaylandBackend {
        fn open_compositor(&mut self, object_name: &str) -> VlcResult<()> {
            if object_name.is_empty() {
                return Err(VlcError::InvalidArg("empty object_name".to_string()));
            }
            self.compositor_opened.push(object_name.to_string());
            Ok(())
        }
    }

    impl QtWaylandCsdMenuBackend for MockWaylandBackend {
        fn open_csd_menu(&mut self, object_name: &str, info_label: &str) -> VlcResult<()> {
            self.csd_opened
                .push((object_name.to_string(), info_label.to_string()));
            Ok(())
        }

        fn close_csd_menu(&mut self, object_name: &str) {
            self.csd_closed.push(object_name.to_string());
        }
    }

    #[test]
    fn descriptor_without_wayland_protocols_omits_csdmenu_submodule() {
        let desc = build_module_descriptor(QtWaylandPluginConfig {
            has_wayland_protocols: false,
        });
        assert_eq!(desc.shortname, "QtWayland");
        assert_eq!(desc.description, " calls for compositing with Qt");
        assert_eq!(desc.capability, "qtwayland");
        assert_eq!(desc.score, 10);
        assert_eq!(desc.open_callback.symbol_name(), "OpenCompositor");
        assert_eq!(desc.close_callback, None);
        assert!(desc.submodules.is_empty());
        assert_eq!(desc.capabilities(), vec!["qtwayland"]);
        assert!(desc.find_capability("qtcsdmenu").is_none());
    }

    #[test]
    fn descriptor_with_wayland_protocols_registers_csdmenu_submodule() {
        let desc = build_module_descriptor(QtWaylandPluginConfig::default());
        assert_eq!(desc.capabilities(), vec!["qtwayland", "qtcsdmenu"]);

        let (score, open_cb, close_cb) = desc
            .find_capability("qtcsdmenu")
            .expect("qtcsdmenu capability must be registered");
        assert_eq!(score, 10);
        assert_eq!(open_cb.symbol_name(), "WaylandCSDMenuOpen");
        assert_eq!(
            close_cb.map(QtWaylandEntrypoint::symbol_name),
            Some("WaylandCSDMenuClose")
        );
    }

    #[test]
    fn dispatch_lifecycle_and_protocol_gate() {
        let mut backend = MockWaylandBackend::default();

        let no_proto = build_module_descriptor(QtWaylandPluginConfig {
            has_wayland_protocols: false,
        });
        assert_eq!(
            dispatch_open_compositor(&no_proto, &mut backend, "qt-compositor"),
            Ok(QtWaylandPluginState::CompositorOpen)
        );
        assert!(matches!(
            dispatch_csd_menu_open(&no_proto, &mut backend, "menu", "main"),
            Err(VlcError::Unsupported(_))
        ));

        let with_proto = build_module_descriptor(QtWaylandPluginConfig {
            has_wayland_protocols: true,
        });
        assert_eq!(
            dispatch_csd_menu_open(&with_proto, &mut backend, "menu", "main"),
            Ok(QtWaylandPluginState::CsdMenuOpen)
        );
        assert_eq!(
            dispatch_csd_menu_close(&with_proto, &mut backend, "menu"),
            Ok(QtWaylandPluginState::Unloaded)
        );
        assert_eq!(backend.compositor_opened, vec!["qt-compositor"]);
        assert_eq!(
            backend.csd_opened,
            vec![("menu".to_string(), "main".to_string())]
        );
        assert_eq!(backend.csd_closed, vec!["menu"]);
    }
}
