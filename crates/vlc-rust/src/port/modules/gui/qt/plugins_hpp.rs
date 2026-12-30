//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/plugins.hpp`.
//!
//! Qt static plugin integration descriptors, build-configuration validation,
//! and platform-specific plugin resolution for VLC's Qt interface.
//!
//! # Upstream Provenance
//! - File: `modules/gui/qt/plugins.hpp`
//! - Copyright © 2006-2009 the VideoLAN team
//! - Copyright © 2022 Videolabs
//! - Authors: Clément Stenac, Jean-Baptiste Kempf, Alexandre Janniaux
//! - License: GPL-2.0-or-later

use std::collections::HashSet;
use std::fmt;

use crate::prelude::*;

/// Qt build linkage mode corresponding to `QT_STATIC` vs `QT_SHARED`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtBuildLinkage {
    /// Static Qt build (`QT_STATIC`), requiring explicit plugin imports.
    Static,
    /// Shared Qt build (`QT_SHARED`), where plugins are loaded dynamically.
    Shared,
}

/// Kind of Qt plugin macro invocation in `plugins.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtPluginKind {
    /// Standard Qt plugin (`Q_IMPORT_PLUGIN`).
    Native,
    /// Qt QML extension plugin (`Q_IMPORT_QML_PLUGIN`).
    QmlExtension,
}

impl fmt::Display for QtPluginKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Native => write!(f, "Q_IMPORT_PLUGIN"),
            Self::QmlExtension => write!(f, "Q_IMPORT_QML_PLUGIN"),
        }
    }
}

/// Target operating system / platform branches handled in `plugins.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtTargetPlatform {
    /// Windows (`_WIN32`).
    Windows,
    /// macOS (`Q_OS_MACOS`).
    MacOs,
    /// Linux (`__linux__`).
    Linux,
    /// WebAssembly / Emscripten (`__EMSCRIPTEN__`).
    Emscripten,
    /// iOS (`Q_OS_IOS`).
    Ios,
    /// Any other target platform with no extra platform-specific static plugins.
    Other,
}

impl QtTargetPlatform {
    /// Detects the compile-time target platform matching the upstream `#ifdef` guards.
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

/// Descriptor for a single static Qt or QML plugin entry from `plugins.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QtPluginDescriptor {
    /// Exact C++ plugin symbol name passed to `Q_IMPORT_PLUGIN` or `Q_IMPORT_QML_PLUGIN`.
    pub name: &'static str,
    /// Macro kind (`Native` vs `QmlExtension`).
    pub kind: QtPluginKind,
    /// `None` for mandatory cross-platform plugins, or `Some(platform)` for OS-specific plugins.
    pub platform: Option<QtTargetPlatform>,
}

impl QtPluginDescriptor {
    const fn mandatory(name: &'static str, kind: QtPluginKind) -> Self {
        Self {
            name,
            kind,
            platform: None,
        }
    }

    const fn platform_native(name: &'static str, platform: QtTargetPlatform) -> Self {
        Self {
            name,
            kind: QtPluginKind::Native,
            platform: Some(platform),
        }
    }
}

impl fmt::Display for QtPluginDescriptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.kind, self.name)
    }
}

/// Mandatory cross-platform plugins imported when `QT_STATIC` is active.
///
/// Note: `QtQuickControls2Plugin` is intentionally omitted upstream because the
/// basic style is selected at build time (`QtQuickControls2BasicStylePlugin`).
pub const MANDATORY_QT_PLUGINS: &[QtPluginDescriptor] = &[
    QtPluginDescriptor::mandatory("QSvgIconPlugin", QtPluginKind::Native),
    QtPluginDescriptor::mandatory("QSvgPlugin", QtPluginKind::Native),
    QtPluginDescriptor::mandatory("QJpegPlugin", QtPluginKind::Native),
    QtPluginDescriptor::mandatory("QtQuick2Plugin", QtPluginKind::QmlExtension),
    QtPluginDescriptor::mandatory(
        "QtQuickControls2BasicStylePlugin",
        QtPluginKind::QmlExtension,
    ),
    QtPluginDescriptor::mandatory(
        "QtQuickControls2BasicStyleImplPlugin",
        QtPluginKind::QmlExtension,
    ),
    QtPluginDescriptor::mandatory("QtQuickControls2ImplPlugin", QtPluginKind::QmlExtension),
    QtPluginDescriptor::mandatory("QtQuickLayoutsPlugin", QtPluginKind::QmlExtension),
    QtPluginDescriptor::mandatory("QtQuick_WindowPlugin", QtPluginKind::QmlExtension),
    QtPluginDescriptor::mandatory("QtQuickTemplates2Plugin", QtPluginKind::QmlExtension),
    QtPluginDescriptor::mandatory("QtQmlModelsPlugin", QtPluginKind::QmlExtension),
    QtPluginDescriptor::mandatory("QtQmlPlugin", QtPluginKind::QmlExtension),
    QtPluginDescriptor::mandatory("QtQmlWorkerScriptPlugin", QtPluginKind::QmlExtension),
];

/// Static Qt plugins required on Windows (`#ifdef _WIN32`).
///
/// Note: `QWindowsDirect2DIntegrationPlugin` is commented out upstream.
pub const WINDOWS_QT_PLUGINS: &[QtPluginDescriptor] = &[
    QtPluginDescriptor::platform_native("QModernWindowsStylePlugin", QtTargetPlatform::Windows),
    QtPluginDescriptor::platform_native("QWindowsIntegrationPlugin", QtTargetPlatform::Windows),
];

/// Static Qt plugins required on macOS (`#elif defined(Q_OS_MACOS)`).
pub const MACOS_QT_PLUGINS: &[QtPluginDescriptor] = &[
    QtPluginDescriptor::platform_native("QMacStylePlugin", QtTargetPlatform::MacOs),
    QtPluginDescriptor::platform_native("QCocoaIntegrationPlugin", QtTargetPlatform::MacOs),
];

/// Static Qt plugins required on Linux (`#elif defined(__linux__)`).
pub const LINUX_QT_PLUGINS: &[QtPluginDescriptor] = &[
    QtPluginDescriptor::platform_native("QXcbIntegrationPlugin", QtTargetPlatform::Linux),
    QtPluginDescriptor::platform_native("QXcbGlxIntegrationPlugin", QtTargetPlatform::Linux),
    QtPluginDescriptor::platform_native("QXcbEglIntegrationPlugin", QtTargetPlatform::Linux),
    QtPluginDescriptor::platform_native(
        "QWaylandEglPlatformIntegrationPlugin",
        QtTargetPlatform::Linux,
    ),
    QtPluginDescriptor::platform_native("QWaylandIntegrationPlugin", QtTargetPlatform::Linux),
    QtPluginDescriptor::platform_native(
        "QWaylandXdgShellIntegrationPlugin",
        QtTargetPlatform::Linux,
    ),
    QtPluginDescriptor::platform_native("QGtk3ThemePlugin", QtTargetPlatform::Linux),
    QtPluginDescriptor::platform_native("QXdgDesktopPortalThemePlugin", QtTargetPlatform::Linux),
];

/// Static Qt plugins required on Emscripten (`#elif defined(__EMSCRIPTEN__)`).
pub const EMSCRIPTEN_QT_PLUGINS: &[QtPluginDescriptor] = &[
    QtPluginDescriptor::platform_native("QWasmIntegrationPlugin", QtTargetPlatform::Emscripten),
];

/// Static Qt plugins required on iOS (`#elif defined(Q_OS_IOS)`).
pub const IOS_QT_PLUGINS: &[QtPluginDescriptor] = &[
    QtPluginDescriptor::platform_native("QIOSIntegrationPlugin", QtTargetPlatform::Ios),
];

/// Optional plugins explicitly disabled/commented out in upstream `plugins.hpp`.
pub const DISABLED_OPTIONAL_QT_PLUGINS: &[&str] = &[
    "QtQuickControls2Plugin",
    "QWindowsDirect2DIntegrationPlugin",
];

/// Build-time precondition state matching the `#if !defined(...)` checks in `plugins.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QtBuildConfig {
    /// Whether `QT_STATIC` or `QT_SHARED` is defined (`None` triggers the `qconfig.h` error).
    pub linkage: Option<QtBuildLinkage>,
    /// Whether `Q_IMPORT_PLUGIN` is defined (`QtPlugin` included).
    pub has_import_plugin_macro: bool,
    /// Whether `Q_IMPORT_QML_PLUGIN` is defined (`QtPlugin` included).
    pub has_import_qml_plugin_macro: bool,
    /// Target platform for conditional platform plugin selection.
    pub platform: QtTargetPlatform,
}

impl QtBuildConfig {
    /// Constructs a valid build configuration for the current host platform.
    pub const fn new(linkage: QtBuildLinkage) -> Self {
        Self {
            linkage: Some(linkage),
            has_import_plugin_macro: true,
            has_import_qml_plugin_macro: true,
            platform: QtTargetPlatform::current(),
        }
    }

    /// Validates the preprocessor preconditions from `plugins.hpp`.
    pub fn validate(&self) -> VlcResult<()> {
        if self.linkage.is_none() {
            return Err(VlcError::InvalidArg(
                "Make sure qconfig.h was included before (neither QT_STATIC nor QT_SHARED defined)"
                    .to_owned(),
            ));
        }
        if !self.has_import_plugin_macro {
            return Err(VlcError::InvalidArg(
                "Make sure QtPlugin was included before (Q_IMPORT_PLUGIN missing)".to_owned(),
            ));
        }
        if !self.has_import_qml_plugin_macro {
            return Err(VlcError::InvalidArg(
                "Make sure QtPlugin was included before (Q_IMPORT_QML_PLUGIN missing)".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Returns the platform-specific static Qt plugins for `platform`.
pub const fn platform_qt_plugins(platform: QtTargetPlatform) -> &'static [QtPluginDescriptor] {
    match platform {
        QtTargetPlatform::Windows => WINDOWS_QT_PLUGINS,
        QtTargetPlatform::MacOs => MACOS_QT_PLUGINS,
        QtTargetPlatform::Linux => LINUX_QT_PLUGINS,
        QtTargetPlatform::Emscripten => EMSCRIPTEN_QT_PLUGINS,
        QtTargetPlatform::Ios => IOS_QT_PLUGINS,
        QtTargetPlatform::Other => &[],
    }
}

/// Returns all static Qt plugins (mandatory + platform-specific) for `platform`.
pub fn static_qt_plugins_for(platform: QtTargetPlatform) -> Vec<QtPluginDescriptor> {
    let platform_specific = platform_qt_plugins(platform);
    let mut plugins = Vec::with_capacity(MANDATORY_QT_PLUGINS.len() + platform_specific.len());
    plugins.extend_from_slice(MANDATORY_QT_PLUGINS);
    plugins.extend_from_slice(platform_specific);
    plugins
}

/// Validates `config` and resolves the plugins that must be statically imported.
///
/// For `QtBuildLinkage::Shared`, returns an empty list (matching the `#ifdef QT_STATIC` guard).
pub fn resolve_static_plugins(config: &QtBuildConfig) -> VlcResult<Vec<QtPluginDescriptor>> {
    config.validate()?;
    match config.linkage {
        Some(QtBuildLinkage::Static) => Ok(static_qt_plugins_for(config.platform)),
        Some(QtBuildLinkage::Shared) => Ok(Vec::new()),
        None => unreachable!("validated above"),
    }
}

/// Checks whether `name` is one of the mandatory cross-platform static plugins.
pub fn is_mandatory_plugin(name: &str) -> bool {
    MANDATORY_QT_PLUGINS.iter().any(|p| p.name == name)
}

/// Deduplicated registry of imported Qt static plugins for a VLC Qt instance.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct QtPluginRegistry {
    plugins: Vec<QtPluginDescriptor>,
    seen: HashSet<&'static str>,
}

impl QtPluginRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates `config` and populates a registry with the resolved static plugins.
    pub fn from_config(config: &QtBuildConfig) -> VlcResult<Self> {
        let resolved = resolve_static_plugins(config)?;
        let mut registry = Self::new();
        for plugin in resolved {
            registry.register(plugin);
        }
        Ok(registry)
    }

    /// Inserts a plugin descriptor if its name has not yet been registered.
    pub fn register(&mut self, plugin: QtPluginDescriptor) -> bool {
        if self.seen.insert(plugin.name) {
            self.plugins.push(plugin);
            true
        } else {
            false
        }
    }

    /// Returns `true` if `name` is registered.
    pub fn contains(&self, name: &str) -> bool {
        self.seen.contains(name)
    }

    /// Returns all registered plugins in declaration order.
    pub fn as_slice(&self) -> &[QtPluginDescriptor] {
        &self.plugins
    }

    /// Returns the number of registered plugins.
    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    /// Returns `true` if no plugins are registered (e.g. shared build).
    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    /// Iterates over registered native (`Q_IMPORT_PLUGIN`) plugins.
    pub fn native_plugins(&self) -> impl Iterator<Item = &QtPluginDescriptor> {
        self.plugins
            .iter()
            .filter(|p| p.kind == QtPluginKind::Native)
    }

    /// Iterates over registered QML extension (`Q_IMPORT_QML_PLUGIN`) plugins.
    pub fn qml_plugins(&self) -> impl Iterator<Item = &QtPluginDescriptor> {
        self.plugins
            .iter()
            .filter(|p| p.kind == QtPluginKind::QmlExtension)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_preprocessor_guards() {
        let mut cfg = QtBuildConfig::new(QtBuildLinkage::Static);
        assert!(cfg.validate().is_ok());

        cfg.linkage = None;
        assert!(matches!(cfg.validate(), Err(VlcError::InvalidArg(_))));

        cfg.linkage = Some(QtBuildLinkage::Shared);
        cfg.has_import_plugin_macro = false;
        assert!(matches!(cfg.validate(), Err(VlcError::InvalidArg(_))));

        cfg.has_import_plugin_macro = true;
        cfg.has_import_qml_plugin_macro = false;
        assert!(matches!(cfg.validate(), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn shared_build_imports_no_static_plugins() {
        let cfg = QtBuildConfig {
            linkage: Some(QtBuildLinkage::Shared),
            has_import_plugin_macro: true,
            has_import_qml_plugin_macro: true,
            platform: QtTargetPlatform::Linux,
        };
        let reg = QtPluginRegistry::from_config(&cfg).expect("valid shared config");
        assert!(reg.is_empty());
    }

    #[test]
    fn static_build_resolves_mandatory_and_platform_plugins() {
        let cases = [
            (QtTargetPlatform::Windows, 2usize),
            (QtTargetPlatform::MacOs, 2),
            (QtTargetPlatform::Linux, 8),
            (QtTargetPlatform::Emscripten, 1),
            (QtTargetPlatform::Ios, 1),
            (QtTargetPlatform::Other, 0),
        ];

        for (platform, expected_platform_count) in cases {
            let cfg = QtBuildConfig {
                linkage: Some(QtBuildLinkage::Static),
                has_import_plugin_macro: true,
                has_import_qml_plugin_macro: true,
                platform,
            };
            let reg = QtPluginRegistry::from_config(&cfg).expect("valid static config");
            assert_eq!(
                reg.len(),
                MANDATORY_QT_PLUGINS.len() + expected_platform_count
            );
            assert_eq!(reg.qml_plugins().count(), 10);
            assert_eq!(reg.native_plugins().count(), 3 + expected_platform_count);
            assert!(reg.contains("QSvgIconPlugin"));
            assert!(reg.contains("QtQuickControls2BasicStylePlugin"));
            assert!(!reg.contains("QtQuickControls2Plugin"));
        }
    }

    #[test]
    fn linux_and_windows_platform_entries_match_upstream() {
        let win_reg = QtPluginRegistry::from_config(&QtBuildConfig {
            linkage: Some(QtBuildLinkage::Static),
            has_import_plugin_macro: true,
            has_import_qml_plugin_macro: true,
            platform: QtTargetPlatform::Windows,
        })
        .unwrap();
        assert!(win_reg.contains("QModernWindowsStylePlugin"));
        assert!(win_reg.contains("QWindowsIntegrationPlugin"));
        assert!(!win_reg.contains("QWindowsDirect2DIntegrationPlugin"));
        assert!(!win_reg.contains("QXcbIntegrationPlugin"));

        let linux_reg = QtPluginRegistry::from_config(&QtBuildConfig {
            linkage: Some(QtBuildLinkage::Static),
            has_import_plugin_macro: true,
            has_import_qml_plugin_macro: true,
            platform: QtTargetPlatform::Linux,
        })
        .unwrap();
        assert!(linux_reg.contains("QWaylandXdgShellIntegrationPlugin"));
        assert!(linux_reg.contains("QXdgDesktopPortalThemePlugin"));
        assert!(is_mandatory_plugin("QtQmlWorkerScriptPlugin"));
        assert!(!is_mandatory_plugin("QGtk3ThemePlugin"));
    }
}
