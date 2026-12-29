//! Pure-Rust port of `videolan/vlc` `src/darwin/dirs.m` (Darwin directories configuration).
//!
//! Upstream provenance:
//! - Source: `src/darwin/dirs.m`
//! - Copyright (C) 2001-2016 VLC authors and VideoLAN
//! - Copyright (C) 2007-2012 Rémi Denis-Courmont
//! - Authors: Rémi Denis-Courmont, Felix Paul Kühne, Pierre d'Herbemont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::env;

use crate::prelude::*;

/// Default Apple bundle identifier used when no main bundle identifier is present.
pub const DEFAULT_BUNDLE_IDENTIFIER: &str = "org.videolan.vlc";

/// Default fallback home directory when `HOME` is unset, matching `config_GetHomeDir`.
pub const DEFAULT_HOME_DIR: &str = "/tmp";

/// Default POSIX-style installation directory fallbacks matching VLC build macros.
pub const DEFAULT_LIBDIR: &str = "/usr/local/lib";
pub const DEFAULT_PKGLIBDIR: &str = "/usr/local/lib/vlc";
pub const DEFAULT_PKGDATADIR: &str = "/usr/local/share/vlc";
pub const DEFAULT_PKGLIBEXECDIR: &str = "/usr/local/libexec/vlc";
pub const DEFAULT_LIBEXECDIR: &str = "/usr/local/libexec";
pub const DEFAULT_LOCALEDIR: &str = "/usr/local/share/locale";

/// System directory identifiers (`vlc_sysdir_t` from `include/vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcSysDir {
    PkgDataDir = 0,
    PkgLibDir = 1,
    PkgLibexecDir = 2,
    PkgIncludeDirReserved = 3,
    SysdataDir = 4,
    LibDir = 5,
    LibexecDir = 6,
    IncludeDirReserved = 7,
    LocaleDir = 8,
}

/// User directory identifiers (`vlc_userdir_t` from `include/vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcUserDir {
    HomeDir = 0,
    ConfigDir = 1,
    UserdataDir = 2,
    CacheDir = 3,
    DesktopDir = 0x80,
    DownloadDir = 0x81,
    TemplatesDir = 0x82,
    PublicshareDir = 0x83,
    DocumentsDir = 0x84,
    MusicDir = 0x85,
    PicturesDir = 0x86,
    VideosDir = 0x87,
    SnapshotsDir = 0x88,
}

/// Metadata modeled from Apple's `[NSBundle mainBundle]`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DarwinBundleInfo {
    /// `[NSBundle mainBundle].bundlePath`
    pub bundle_path: String,
    /// `[NSBundle mainBundle].privateFrameworksPath`
    pub private_frameworks_path: Option<String>,
    /// `[[NSBundle mainBundle] pathForAuxiliaryExecutable:@""]`
    pub auxiliary_executable_path: Option<String>,
    /// `[NSBundle mainBundle].resourcePath`
    pub resource_path: Option<String>,
    /// `[NSBundle mainBundle].bundleIdentifier`
    pub bundle_identifier: Option<String>,
}

impl DarwinBundleInfo {
    /// Returns `true` if `bundle_path` ends with `.app` or `.framework` (`config_isBundle`).
    pub fn is_bundle(&self) -> bool {
        self.bundle_path.ends_with(".app") || self.bundle_path.ends_with(".framework")
    }
}

/// Compile-time fallback system paths corresponding to Autotools/Meson macros in `dirs.m`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DarwinFallbackDirs {
    pub libdir: Option<String>,
    pub pkglibdir: Option<String>,
    pub pkgdatadir: Option<String>,
    pub pkglibexecdir: Option<String>,
    pub libexecdir: Option<String>,
    pub localedir: Option<String>,
}

impl Default for DarwinFallbackDirs {
    fn default() -> Self {
        Self {
            libdir: Some(DEFAULT_LIBDIR.to_string()),
            pkglibdir: Some(DEFAULT_PKGLIBDIR.to_string()),
            pkgdatadir: Some(DEFAULT_PKGDATADIR.to_string()),
            pkglibexecdir: Some(DEFAULT_PKGLIBEXECDIR.to_string()),
            libexecdir: Some(DEFAULT_LIBEXECDIR.to_string()),
            localedir: Some(DEFAULT_LOCALEDIR.to_string()),
        }
    }
}

/// Pure-Rust configuration context for Darwin directory resolution.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DarwinDirsConfig {
    /// Environment variables (`VLC_LIB_PATH`, `VLC_LIBEXEC_PATH`, `VLC_DATA_PATH`, `HOME`).
    pub env: HashMap<String, String>,
    /// Optional main bundle descriptor (`[NSBundle mainBundle]`).
    pub main_bundle: Option<DarwinBundleInfo>,
    /// Compile-time directory fallbacks (`LIBDIR`, `PKGLIBDIR`, etc.).
    pub fallbacks: DarwinFallbackDirs,
    /// Mirrors `#if TARGET_OS_IPHONE` (iOS/tvOS flattened frameworks/plugins behavior).
    pub target_os_iphone: bool,
}

impl DarwinDirsConfig {
    /// Builds a configuration populated from the current process environment.
    pub fn from_process_env() -> Self {
        let mut env_map = HashMap::new();
        for key in ["VLC_LIB_PATH", "VLC_LIBEXEC_PATH", "VLC_DATA_PATH", "HOME"] {
            if let Ok(val) = env::var(key) {
                env_map.insert(key.to_string(), val);
            }
        }
        Self {
            env: env_map,
            main_bundle: None,
            fallbacks: DarwinFallbackDirs::default(),
            target_os_iphone: cfg!(any(target_os = "ios", target_os = "tvos")),
        }
    }

    fn getenv(&self, name: &str) -> Option<&str> {
        self.env.get(name).map(String::as_str)
    }

    /// Mirrors `config_isBundle()`.
    pub fn is_bundle(&self) -> bool {
        self.main_bundle
            .as_ref()
            .is_some_and(DarwinBundleInfo::is_bundle)
    }

    /// Mirrors `config_getLibraryDirReal(const char *fallback)`.
    pub fn get_library_dir_real(&self, fallback: Option<&str>) -> Option<String> {
        if let Some(dir) = self.getenv("VLC_LIB_PATH") {
            return Some(dir.to_string());
        }

        if self.is_bundle() {
            return self
                .main_bundle
                .as_ref()
                .and_then(|b| b.private_frameworks_path.clone());
        }

        fallback.map(ToString::to_string)
    }

    /// Gets absolute path to auxiliary executable directory (`config_getLibExecDir`).
    pub fn get_lib_exec_dir(&self, fallback: Option<&str>) -> Option<String> {
        if let Some(dir) = self.getenv("VLC_LIBEXEC_PATH") {
            return Some(dir.to_string());
        }

        if self.is_bundle() {
            return self
                .main_bundle
                .as_ref()
                .and_then(|b| b.auxiliary_executable_path.clone());
        }

        fallback.map(ToString::to_string)
    }

    /// Mirrors `config_getDataDirReal(const char *fallback)`.
    pub fn get_data_dir_real(&self, fallback: Option<&str>) -> Option<String> {
        if let Some(dir) = self.getenv("VLC_DATA_PATH") {
            return Some(dir.to_string());
        }

        if self.is_bundle() {
            let resource_path = self
                .main_bundle
                .as_ref()
                .and_then(|b| b.resource_path.as_deref())?;
            return Some(append_path_component(resource_path, "share"));
        }

        fallback.map(ToString::to_string)
    }

    /// Mirrors `config_GetLibDir(void)`.
    pub fn get_lib_dir(&self) -> Option<String> {
        self.get_library_dir_real(self.fallbacks.libdir.as_deref())
    }

    /// Mirrors `config_GetSysPath(vlc_sysdir_t type, const char *filename)`.
    pub fn get_sys_path(
        &self,
        dir_type: VlcSysDir,
        filename: Option<&str>,
    ) -> VlcResult<Option<String>> {
        let dir = match dir_type {
            VlcSysDir::PkgDataDir => self.get_data_dir_real(self.fallbacks.pkgdatadir.as_deref()),
            VlcSysDir::PkgLibDir => {
                let dir = self.get_library_dir_real(self.fallbacks.pkglibdir.as_deref());
                // On iOS and tvOS, dylibs must be located in frameworks and frameworks
                // must be flattened in the frameworks/ directory; redirect plugins there.
                if self.target_os_iphone && filename == Some("plugins") {
                    return Ok(dir);
                }
                dir
            }
            VlcSysDir::LibDir => self.get_library_dir_real(self.fallbacks.libdir.as_deref()),
            VlcSysDir::PkgLibexecDir => {
                self.get_lib_exec_dir(self.fallbacks.pkglibexecdir.as_deref())
            }
            VlcSysDir::LibexecDir => self.get_lib_exec_dir(self.fallbacks.libexecdir.as_deref()),
            VlcSysDir::LocaleDir => {
                if let Some(data_dir) = self.get_data_dir_real(None) {
                    Some(format!("{data_dir}/locale"))
                } else {
                    self.fallbacks.localedir.clone()
                }
            }
            VlcSysDir::SysdataDir => None,
            VlcSysDir::PkgIncludeDirReserved | VlcSysDir::IncludeDirReserved => {
                return Err(VlcError::InvalidArg(format!(
                    "unreachable reserved VlcSysDir variant: {dir_type:?}"
                )));
            }
        };

        match (dir, filename) {
            (None, _) => Ok(None),
            (Some(d), None) => Ok(Some(d)),
            (Some(d), Some(name)) => Ok(Some(format!("{d}/{name}"))),
        }
    }

    /// Mirrors `config_GetHomeDir(void)`.
    pub fn get_home_dir(&self) -> String {
        self.getenv("HOME")
            .unwrap_or(DEFAULT_HOME_DIR)
            .to_string()
    }

    /// Mirrors `getAppDependentDir(vlc_userdir_t type)`.
    pub fn get_app_dependent_dir(&self, dir_type: VlcUserDir) -> VlcResult<String> {
        let subdir = match dir_type {
            VlcUserDir::ConfigDir => "Library/Preferences",
            VlcUserDir::TemplatesDir | VlcUserDir::UserdataDir => "Library/Application Support",
            VlcUserDir::CacheDir => "Library/Caches",
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "non-app-dependent VlcUserDir variant: {dir_type:?}"
                )));
            }
        };

        let identifier = self
            .main_bundle
            .as_ref()
            .and_then(|b| b.bundle_identifier.as_deref())
            .unwrap_or(DEFAULT_BUNDLE_IDENTIFIER);

        let home_dir = self.get_home_dir();
        Ok(format!("{home_dir}/{subdir}/{identifier}"))
    }

    /// Mirrors `platform_GetUserDir(vlc_userdir_t type)`.
    pub fn platform_get_user_dir(&self, dir_type: VlcUserDir) -> VlcResult<String> {
        match dir_type {
            VlcUserDir::ConfigDir
            | VlcUserDir::TemplatesDir
            | VlcUserDir::UserdataDir
            | VlcUserDir::CacheDir => self.get_app_dependent_dir(dir_type),
            VlcUserDir::DesktopDir => Ok(format!("{}/Desktop", self.get_home_dir())),
            VlcUserDir::DownloadDir => Ok(format!("{}/Downloads", self.get_home_dir())),
            VlcUserDir::DocumentsDir => Ok(format!("{}/Documents", self.get_home_dir())),
            VlcUserDir::MusicDir => Ok(format!("{}/Music", self.get_home_dir())),
            VlcUserDir::SnapshotsDir | VlcUserDir::PicturesDir => {
                Ok(format!("{}/Pictures", self.get_home_dir()))
            }
            VlcUserDir::VideosDir => Ok(format!("{}/Movies", self.get_home_dir())),
            VlcUserDir::PublicshareDir => Ok(format!("{}/Public", self.get_home_dir())),
            VlcUserDir::HomeDir => Ok(self.get_home_dir()),
        }
    }
}

/// Joins a base path and single component like Cocoa's `stringByAppendingPathComponent:`.
fn append_path_component(base: &str, component: &str) -> String {
    if base.is_empty() {
        return component.to_string();
    }
    let trimmed = base.trim_end_matches('/');
    if trimmed.is_empty() {
        format!("/{component}")
    } else {
        format!("{trimmed}/{component}")
    }
}

/// Convenience wrapper for `config_GetLibDir()` using the current process environment.
pub fn config_get_lib_dir() -> Option<String> {
    DarwinDirsConfig::from_process_env().get_lib_dir()
}

/// Convenience wrapper for `config_GetSysPath()` using the current process environment.
pub fn config_get_sys_path(
    dir_type: VlcSysDir,
    filename: Option<&str>,
) -> VlcResult<Option<String>> {
    DarwinDirsConfig::from_process_env().get_sys_path(dir_type, filename)
}

/// Convenience wrapper for `platform_GetUserDir()` using the current process environment.
pub fn platform_get_user_dir(dir_type: VlcUserDir) -> VlcResult<String> {
    DarwinDirsConfig::from_process_env().platform_get_user_dir(dir_type)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app_bundle() -> DarwinBundleInfo {
        DarwinBundleInfo {
            bundle_path: "/Applications/VLC.app".to_string(),
            private_frameworks_path: Some("/Applications/VLC.app/Contents/Frameworks".to_string()),
            auxiliary_executable_path: Some("/Applications/VLC.app/Contents/MacOS".to_string()),
            resource_path: Some("/Applications/VLC.app/Contents/Resources".to_string()),
            bundle_identifier: Some("org.videolan.vlc.custom".to_string()),
        }
    }

    #[test]
    fn bundle_detection_and_sys_paths() {
        let mut cfg = DarwinDirsConfig {
            main_bundle: Some(sample_app_bundle()),
            ..DarwinDirsConfig::default()
        };
        assert!(cfg.is_bundle());
        assert_eq!(
            cfg.get_lib_dir().as_deref(),
            Some("/Applications/VLC.app/Contents/Frameworks")
        );
        assert_eq!(
            cfg.get_sys_path(VlcSysDir::PkgDataDir, Some("lua"))
                .unwrap()
                .as_deref(),
            Some("/Applications/VLC.app/Contents/Resources/share/lua")
        );
        assert_eq!(
            cfg.get_sys_path(VlcSysDir::LocaleDir, None)
                .unwrap()
                .as_deref(),
            Some("/Applications/VLC.app/Contents/Resources/share/locale")
        );
        assert_eq!(
            cfg.get_sys_path(VlcSysDir::PkgLibexecDir, Some("vlc-cache-gen"))
                .unwrap()
                .as_deref(),
            Some("/Applications/VLC.app/Contents/MacOS/vlc-cache-gen")
        );

        // Non-bundle falls back to configured system paths.
        cfg.main_bundle = Some(DarwinBundleInfo {
            bundle_path: "/usr/local/bin".to_string(),
            ..DarwinBundleInfo::default()
        });
        assert!(!cfg.is_bundle());
        assert_eq!(cfg.get_lib_dir().as_deref(), Some(DEFAULT_LIBDIR));
        assert_eq!(
            cfg.get_sys_path(VlcSysDir::LocaleDir, None)
                .unwrap()
                .as_deref(),
            Some(DEFAULT_LOCALEDIR)
        );
    }

    #[test]
    fn env_overrides_and_iphone_plugins_flattening() {
        let mut cfg = DarwinDirsConfig {
            main_bundle: Some(sample_app_bundle()),
            target_os_iphone: true,
            ..DarwinDirsConfig::default()
        };
        cfg.env
            .insert("VLC_LIB_PATH".to_string(), "/custom/lib".to_string());
        cfg.env
            .insert("VLC_DATA_PATH".to_string(), "/custom/data".to_string());
        cfg.env
            .insert("VLC_LIBEXEC_PATH".to_string(), "/custom/libexec".to_string());

        // TARGET_OS_IPHONE flattens "plugins" inside PkgLibDir.
        assert_eq!(
            cfg.get_sys_path(VlcSysDir::PkgLibDir, Some("plugins"))
                .unwrap()
                .as_deref(),
            Some("/custom/lib")
        );
        assert_eq!(
            cfg.get_sys_path(VlcSysDir::PkgLibDir, Some("other"))
                .unwrap()
                .as_deref(),
            Some("/custom/lib/other")
        );
        assert_eq!(
            cfg.get_sys_path(VlcSysDir::LocaleDir, Some("fr"))
                .unwrap()
                .as_deref(),
            Some("/custom/data/locale/fr")
        );
        assert_eq!(
            cfg.get_sys_path(VlcSysDir::LibexecDir, None)
                .unwrap()
                .as_deref(),
            Some("/custom/libexec")
        );
    }

    #[test]
    fn user_dirs_and_app_dependent_paths() {
        let mut cfg = DarwinDirsConfig::default();
        // Without HOME, defaults to /tmp and org.videolan.vlc.
        assert_eq!(cfg.get_home_dir(), "/tmp");
        assert_eq!(
            cfg.platform_get_user_dir(VlcUserDir::ConfigDir).unwrap(),
            "/tmp/Library/Preferences/org.videolan.vlc"
        );
        assert_eq!(
            cfg.platform_get_user_dir(VlcUserDir::VideosDir).unwrap(),
            "/tmp/Movies"
        );
        assert_eq!(
            cfg.platform_get_user_dir(VlcUserDir::SnapshotsDir).unwrap(),
            "/tmp/Pictures"
        );

        // With HOME and bundle identifier override.
        cfg.env
            .insert("HOME".to_string(), "/Users/neil".to_string());
        cfg.main_bundle = Some(sample_app_bundle());
        assert_eq!(
            cfg.platform_get_user_dir(VlcUserDir::UserdataDir).unwrap(),
            "/Users/neil/Library/Application Support/org.videolan.vlc.custom"
        );
        assert_eq!(
            cfg.platform_get_user_dir(VlcUserDir::CacheDir).unwrap(),
            "/Users/neil/Library/Caches/org.videolan.vlc.custom"
        );
        assert_eq!(
            cfg.platform_get_user_dir(VlcUserDir::HomeDir).unwrap(),
            "/Users/neil"
        );
    }

    #[test]
    fn reserved_and_sysdata_edge_cases() {
        let cfg = DarwinDirsConfig::default();
        assert_eq!(
            cfg.get_sys_path(VlcSysDir::SysdataDir, Some("ignored"))
                .unwrap(),
            None
        );
        assert!(matches!(
            cfg.get_sys_path(VlcSysDir::PkgIncludeDirReserved, None),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            cfg.get_sys_path(VlcSysDir::IncludeDirReserved, Some("x")),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
