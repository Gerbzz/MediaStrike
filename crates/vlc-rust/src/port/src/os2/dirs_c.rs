//! Pure-Rust port of `videolan/vlc` `src/os2/dirs.c` — OS/2 directories configuration.
//!
//! Upstream provenance:
//! - Source: `src/os2/dirs.c` (Copyright (C) 2010 VLC authors and VideoLAN; Author: KO Myung-Hun)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Provides OS/2-style directory resolution relative to the runtime module base directory
//! (`VLC_LIB_PATH`, `VLC_DATA_PATH`, `HOME` overrides, system asset paths, and user directories).

use crate::prelude::*;

/// OS/2 maximum path length (`CCHMAXPATH`).
pub const OS2_CCHMAXPATH: usize = 260;

/// Internal buffer capacity used by upstream `dirs.c` (`CCHMAXPATH + 4`).
pub const OS2_PATH_BUF_CAP: usize = OS2_CCHMAXPATH + 4;

/// Default compile-time `LIBDIR` prefix used when computing relative subdirectories.
pub const DEFAULT_LIBDIR: &str = "/usr/local/lib";

/// Default compile-time `SYSDATADIR` prefix used when computing relative subdirectories.
pub const DEFAULT_SYSDATADIR: &str = "/usr/local/share";

/// Default compile-time `PKGLIBDIR`.
pub const DEFAULT_PKGLIBDIR: &str = "/usr/local/lib/vlc";

/// Default compile-time `PKGLIBEXECDIR`.
pub const DEFAULT_PKGLIBEXECDIR: &str = "/usr/local/libexec/vlc";

/// Default compile-time `PKGDATADIR`.
pub const DEFAULT_PKGDATADIR: &str = "/usr/local/share/vlc";

/// Default compile-time `LOCALEDIR`.
pub const DEFAULT_LOCALEDIR: &str = "/usr/local/share/locale";

/// System directory identifiers (`vlc_sysdir_t` from `include/vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcSysDir {
    PkgDataDir = 0,
    PkgLibDir = 1,
    PkgLibexecDir = 2,
    PkgIncludeDirReserved = 3,
    SysDataDir = 4,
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
    UserDataDir = 2,
    CacheDir = 3,
    DesktopDir = 0x80,
    DownloadDir = 0x81,
    TemplatesDir = 0x82,
    PublicShareDir = 0x83,
    DocumentsDir = 0x84,
    MusicDir = 0x85,
    PicturesDir = 0x86,
    VideosDir = 0x87,
    SnapshotsDir = 0x88,
}

/// Compile-time installation layout constants for OS/2 directory resolution.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2BuildPaths {
    pub libdir: String,
    pub sysdatadir: String,
    pub pkglibdir: String,
    pub pkglibexecdir: String,
    pub pkgdatadir: String,
    pub localedir: String,
}

impl Default for Os2BuildPaths {
    fn default() -> Self {
        Self {
            libdir: DEFAULT_LIBDIR.to_owned(),
            sysdatadir: DEFAULT_SYSDATADIR.to_owned(),
            pkglibdir: DEFAULT_PKGLIBDIR.to_owned(),
            pkglibexecdir: DEFAULT_PKGLIBEXECDIR.to_owned(),
            pkgdatadir: DEFAULT_PKGDATADIR.to_owned(),
            localedir: DEFAULT_LOCALEDIR.to_owned(),
        }
    }
}

/// Snapshot of environment overrides and base module path used by OS/2 directory resolution.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Os2EnvSnapshot {
    pub base_dir: Option<String>,
    pub vlc_lib_path: Option<String>,
    pub vlc_data_path: Option<String>,
    pub home: Option<String>,
}

impl Os2EnvSnapshot {
    /// Captures the current process environment and derives a fallback base directory
    /// from `std::env::current_exe()` when available.
    pub fn from_process_env() -> Self {
        let base_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| {
                let s = exe.to_string_lossy().replace('/', "\\");
                derive_base_dir_from_module_path(&s).ok()
            });

        Self {
            base_dir,
            vlc_lib_path: std::env::var("VLC_LIB_PATH").ok().filter(|v| !v.is_empty()),
            vlc_data_path: std::env::var("VLC_DATA_PATH").ok().filter(|v| !v.is_empty()),
            home: std::env::var("HOME").ok().filter(|v| !v.is_empty()),
        }
    }
}

/// Pure-Rust resolver equivalent to the static state and functions in `src/os2/dirs.c`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Os2Dirs {
    pub build_paths: Os2BuildPaths,
    pub env: Os2EnvSnapshot,
}

impl Os2Dirs {
    /// Creates a resolver using default compile-time paths and the current process environment.
    pub fn from_process_env() -> Self {
        Self {
            build_paths: Os2BuildPaths::default(),
            env: Os2EnvSnapshot::from_process_env(),
        }
    }

    /// Creates a resolver with explicit build paths and environment snapshot.
    pub fn with_config(build_paths: Os2BuildPaths, env: Os2EnvSnapshot) -> Self {
        Self { build_paths, env }
    }

    /// Computes the shared prefix length between `libdir` and `sysdatadir`, matching
    /// `config_GetRelDir` in `src/os2/dirs.c`.
    pub fn common_prefix_len(&self) -> usize {
        common_prefix_len(&self.build_paths.libdir, &self.build_paths.sysdatadir)
    }

    /// Strips the common `libdir`/`sysdatadir` prefix from `dir` (`config_GetRelDir`).
    pub fn get_rel_dir<'a>(&self, dir: &'a str) -> &'a str {
        get_rel_dir_with_prefix(dir, self.common_prefix_len())
    }

    /// Returns the resolved OS/2 installation base directory (`config_GetBaseDir`).
    pub fn get_base_dir(&self) -> VlcResult<&str> {
        self.env
            .base_dir
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::NotFound("OS/2 base directory not initialized".to_owned()))
    }

    /// Resolves a compile-time directory relative to the runtime base directory (`config_GetRealDir`).
    pub fn get_real_dir(&self, dir: &str) -> VlcResult<String> {
        let base = self.get_base_dir()?;
        let rel = self.get_rel_dir(dir);
        Ok(format!("{base}{rel}"))
    }

    /// Determines the architecture-specific library directory (`config_GetLibDir`).
    pub fn get_lib_dir(&self) -> VlcResult<String> {
        if let Some(path) = self.env.vlc_lib_path.as_deref() {
            return Ok(path.to_owned());
        }
        self.get_real_dir(&self.build_paths.pkglibdir)
    }

    /// Determines the architecture-specific executable directory (`config_GetLibExecDir`).
    pub fn get_libexec_dir(&self) -> VlcResult<String> {
        if let Some(path) = self.env.vlc_lib_path.as_deref() {
            return Ok(path.to_owned());
        }
        self.get_real_dir(&self.build_paths.pkglibexecdir)
    }

    /// Determines the shared data directory (`config_GetDataDir`).
    pub fn get_data_dir(&self) -> VlcResult<String> {
        if let Some(path) = self.env.vlc_data_path.as_deref() {
            return Ok(path.to_owned());
        }
        self.get_real_dir(&self.build_paths.pkgdatadir)
    }

    /// Resolves a VLC system directory and optionally joins `filename` (`config_GetSysPath`).
    pub fn get_sys_path(&self, dir_type: VlcSysDir, filename: Option<&str>) -> VlcResult<String> {
        let dir = match dir_type {
            VlcSysDir::PkgDataDir => self.get_data_dir()?,
            VlcSysDir::PkgLibDir => self.get_lib_dir()?,
            VlcSysDir::PkgLibexecDir => self.get_libexec_dir()?,
            VlcSysDir::SysDataDir => self.get_real_dir(&self.build_paths.sysdatadir)?,
            VlcSysDir::LocaleDir => self.get_real_dir(&self.build_paths.localedir)?,
            VlcSysDir::PkgIncludeDirReserved
            | VlcSysDir::LibDir
            | VlcSysDir::LibexecDir
            | VlcSysDir::IncludeDirReserved => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported OS/2 system directory type: {dir_type:?}"
                )));
            }
        };

        match filename {
            Some(name) => Ok(format!("{dir}/{name}")),
            None => Ok(dir),
        }
    }

    /// Determines the user home directory, falling back to `get_lib_dir()` (`config_GetHomeDir`).
    pub fn get_home_dir(&self) -> VlcResult<String> {
        if let Some(home) = self.env.home.as_deref() {
            return Ok(home.to_owned());
        }
        self.get_lib_dir()
    }

    /// Resolves a user directory (`platform_GetUserDir`). On OS/2, all `VlcUserDir`
    /// categories map to `config_GetHomeDir()`.
    pub fn get_user_dir(&self, _dir_type: VlcUserDir) -> VlcResult<String> {
        self.get_home_dir()
    }
}

/// Computes the length (in bytes) of the longest common UTF-8 character prefix of two paths.
pub fn common_prefix_len(a: &str, b: &str) -> usize {
    let mut len = 0;
    for (ca, cb) in a.chars().zip(b.chars()) {
        if ca != cb {
            break;
        }
        len += ca.len_utf8();
    }
    len
}

/// Returns `dir` with the first `prefix_len` bytes stripped when on a valid boundary.
pub fn get_rel_dir_with_prefix(dir: &str, prefix_len: usize) -> &str {
    if prefix_len <= dir.len() && dir.is_char_boundary(prefix_len) {
        &dir[prefix_len..]
    } else {
        dir
    }
}

/// Derives the OS/2 base directory from a full module path by stripping the trailing
/// `\DLL` filename and its parent library directory name, keeping the trailing `\`.
///
/// Mirrors `config_GetBaseDir` in `src/os2/dirs.c`:
/// e.g. `"C:\\Apps\\VLC\\lib\\vlccore.dll"` -> `Ok("C:\\Apps\\VLC\\")`.
pub fn derive_base_dir_from_module_path(module_path: &str) -> VlcResult<String> {
    let Some(dll_sep) = module_path.rfind('\\') else {
        return Err(VlcError::InvalidArg(
            "OS/2 module path missing DLL backslash separator".to_owned(),
        ));
    };
    let without_dll = &module_path[..dll_sep];

    let Some(lib_sep) = without_dll.rfind('\\') else {
        return Err(VlcError::InvalidArg(
            "OS/2 module path missing parent lib directory separator".to_owned(),
        ));
    };

    Ok(without_dll[..=lib_sep].to_owned())
}

/// Process-environment wrapper for `config_GetLibDir()`.
pub fn config_get_lib_dir() -> VlcResult<String> {
    Os2Dirs::from_process_env().get_lib_dir()
}

/// Process-environment wrapper for `config_GetSysPath(type, filename)`.
pub fn config_get_sys_path(dir_type: VlcSysDir, filename: Option<&str>) -> VlcResult<String> {
    Os2Dirs::from_process_env().get_sys_path(dir_type, filename)
}

/// Process-environment wrapper for `platform_GetUserDir(type)`.
pub fn platform_get_user_dir(dir_type: VlcUserDir) -> VlcResult<String> {
    Os2Dirs::from_process_env().get_user_dir(dir_type)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_resolver() -> Os2Dirs {
        Os2Dirs::with_config(
            Os2BuildPaths::default(),
            Os2EnvSnapshot {
                base_dir: Some("C:\\Apps\\VLC\\".to_owned()),
                vlc_lib_path: None,
                vlc_data_path: None,
                home: None,
            },
        )
    }

    #[test]
    fn derive_base_dir_strips_dll_and_libdir() {
        let base = derive_base_dir_from_module_path("C:\\Apps\\VLC\\lib\\vlccore.dll")
            .expect("valid OS/2 module path");
        assert_eq!(base, "C:\\Apps\\VLC\\");

        assert!(derive_base_dir_from_module_path("vlccore.dll").is_err());
        assert!(derive_base_dir_from_module_path("lib\\vlccore.dll").is_err());
    }

    #[test]
    fn rel_dir_and_real_dir_strip_common_prefix() {
        let dirs = sample_resolver();
        // Common prefix of "/usr/local/lib" and "/usr/local/share" is "/usr/local/" (11 bytes).
        assert_eq!(dirs.common_prefix_len(), 11);
        assert_eq!(dirs.get_rel_dir("/usr/local/lib/vlc"), "lib/vlc");
        assert_eq!(dirs.get_rel_dir("/usr/local/share/locale"), "share/locale");
        assert_eq!(
            dirs.get_real_dir("/usr/local/share/locale").unwrap(),
            "C:\\Apps\\VLC\\share/locale"
        );
    }

    #[test]
    fn sys_path_resolution_and_env_overrides() {
        let mut dirs = sample_resolver();
        assert_eq!(
            dirs.get_sys_path(VlcSysDir::PkgDataDir, Some("lua/playlist"))
                .unwrap(),
            "C:\\Apps\\VLC\\share/vlc/lua/playlist"
        );
        assert_eq!(
            dirs.get_sys_path(VlcSysDir::PkgLibDir, None).unwrap(),
            "C:\\Apps\\VLC\\lib/vlc"
        );
        assert_eq!(
            dirs.get_sys_path(VlcSysDir::PkgLibexecDir, Some("vlc-cache-gen.exe"))
                .unwrap(),
            "C:\\Apps\\VLC\\libexec/vlc/vlc-cache-gen.exe"
        );
        assert_eq!(
            dirs.get_sys_path(VlcSysDir::SysDataDir, None).unwrap(),
            "C:\\Apps\\VLC\\share"
        );
        assert_eq!(
            dirs.get_sys_path(VlcSysDir::LocaleDir, None).unwrap(),
            "C:\\Apps\\VLC\\share/locale"
        );
        assert!(matches!(
            dirs.get_sys_path(VlcSysDir::LibDir, None),
            Err(VlcError::Unsupported(_))
        ));

        dirs.env.vlc_lib_path = Some("D:\\CustomLib".to_owned());
        dirs.env.vlc_data_path = Some("D:\\CustomData".to_owned());
        assert_eq!(
            dirs.get_sys_path(VlcSysDir::PkgLibDir, Some("plugins"))
                .unwrap(),
            "D:\\CustomLib/plugins"
        );
        assert_eq!(
            dirs.get_sys_path(VlcSysDir::PkgLibexecDir, None).unwrap(),
            "D:\\CustomLib"
        );
        assert_eq!(
            dirs.get_sys_path(VlcSysDir::PkgDataDir, None).unwrap(),
            "D:\\CustomData"
        );
    }

    #[test]
    fn user_dir_uses_home_or_falls_back_to_lib_dir() {
        let mut dirs = sample_resolver();
        // Without HOME, falls back to config_GetLibDir()
        assert_eq!(
            dirs.get_user_dir(VlcUserDir::ConfigDir).unwrap(),
            "C:\\Apps\\VLC\\lib/vlc"
        );

        // With HOME set, all VlcUserDir variants return HOME
        dirs.env.home = Some("C:\\Home\\komh".to_owned());
        assert_eq!(
            dirs.get_user_dir(VlcUserDir::HomeDir).unwrap(),
            "C:\\Home\\komh"
        );
        assert_eq!(
            dirs.get_user_dir(VlcUserDir::VideosDir).unwrap(),
            "C:\\Home\\komh"
        );
        assert_eq!(
            dirs.get_user_dir(VlcUserDir::SnapshotsDir).unwrap(),
            "C:\\Home\\komh"
        );
    }
}
