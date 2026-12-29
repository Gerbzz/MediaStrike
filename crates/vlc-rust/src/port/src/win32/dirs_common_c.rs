//! Pure-Rust port of `videolan/vlc` `src/win32/dirs-common.c`.
//!
//! Upstream provenance:
//! - File: `src/win32/dirs-common.c` (directories configuration for Win32)
//! - Copyright (C) 2001-2010 VLC authors and VideoLAN
//! - Copyright (C) 2007-2012 Rémi Denis-Courmont
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! In pure safe Rust (without Win32 FFI `VirtualQuery` / `GetModuleFileNameW`),
//! module and executable directories are resolved via `std::env::current_exe()`,
//! while environment overrides (`VLC_DATA_PATH`, `VLC_LIB_PATH`, `VLC_LIBEXEC_PATH`),
//! Win32 backslash path joining, and `VlcSysDir` dispatch preserve the exact
//! upstream semantics.

use std::env;

use crate::prelude::*;

/// Environment variable overriding the package data directory (`VLC_PKG_DATA_DIR`).
pub const ENV_VLC_DATA_PATH: &str = "VLC_DATA_PATH";

/// Environment variable overriding the package library directory (`VLC_PKG_LIB_DIR`).
pub const ENV_VLC_LIB_PATH: &str = "VLC_LIB_PATH";

/// Environment variable overriding the package libexec directory (`VLC_PKG_LIBEXEC_DIR`).
pub const ENV_VLC_LIBEXEC_PATH: &str = "VLC_LIBEXEC_PATH";

/// Win32 directory separator used by `config_GetSysPath` (`"%s\\%s"`).
pub const WIN32_DIR_SEPARATOR: char = '\\';

/// Subdirectory appended to `VLC_PKG_DATA_DIR` when resolving `VLC_LOCALE_DIR`.
pub const LOCALE_SUBDIR: &str = "locale";

/// System directory identifiers (`vlc_sysdir_t` / `enum vlc_system_dir` in `vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcSysDir {
    /// `VLC_PKG_DATA_DIR`: Package-specific architecture-independent read-only data directory.
    PkgDataDir,
    /// `VLC_PKG_LIB_DIR`: Package-specific architecture-dependent read-only library directory.
    PkgLibDir,
    /// `VLC_PKG_LIBEXEC_DIR`: Package-specific executable read-only directory.
    PkgLibexecDir,
    /// `VLC_PKG_INCLUDE_DIR_RESERVED`: Reserved package include directory.
    PkgIncludeDirReserved,
    /// `VLC_SYSDATA_DIR`: Global architecture-independent read-only data directory.
    SysDataDir,
    /// `VLC_LIB_DIR`: Global architecture-dependent read-only directory.
    LibDir,
    /// `VLC_LIBEXEC_DIR`: Global executable read-only directory.
    LibexecDir,
    /// `VLC_INCLUDE_DIR_RESERVED`: Reserved global include directory.
    IncludeDirReserved,
    /// `VLC_LOCALE_DIR`: Base directory for package read-only locale data.
    LocaleDir,
}

/// Alias matching upstream `vlc_system_dir` naming.
pub type VlcSystemDir = VlcSysDir;

/// Strips the trailing filename after the last Win32 backslash (`'\\'`).
///
/// Mirrors `wcsrchr(wpath, L'\\')` + `*file = L'\0'` in `dirs-common.c`.
pub fn strip_win32_filename(module_path: &str) -> VlcResult<&str> {
    let (dir, _) = module_path.rsplit_once(WIN32_DIR_SEPARATOR).ok_or_else(|| {
        VlcError::NotFound(format!(
            "module path has no '{WIN32_DIR_SEPARATOR}' separator: {module_path}"
        ))
    })?;
    Ok(dir)
}

fn current_exe_dir() -> VlcResult<String> {
    let exe = env::current_exe()
        .map_err(|e| VlcError::Io(format!("failed to query current executable path: {e}")))?;
    let parent = exe.parent().ok_or_else(|| {
        VlcError::NotFound("current executable path has no parent directory".to_owned())
    })?;
    let parent_str = parent.to_str().ok_or_else(|| {
        VlcError::InvalidArg("current executable directory is not valid UTF-8".to_owned())
    })?;
    Ok(parent_str.to_owned())
}

/// Pure-Rust equivalent of `config_GetLibDir()`.
///
/// Resolves the directory containing the running executable/library.
pub fn config_get_lib_dir() -> VlcResult<String> {
    current_exe_dir()
}

/// Pure-Rust equivalent of `config_GetLibexecDir()`.
///
/// Resolves the directory containing the running executable.
pub fn config_get_libexec_dir() -> VlcResult<String> {
    current_exe_dir()
}

/// Pure-Rust equivalent of `config_GetDataDir()` using custom environment/lib-dir providers.
pub fn config_get_data_dir_with<E, L>(env_get: &E, get_lib_dir: &L) -> VlcResult<String>
where
    E: Fn(&str) -> Option<String>,
    L: Fn() -> VlcResult<String>,
{
    match env_get(ENV_VLC_DATA_PATH) {
        Some(path) => Ok(path),
        None => get_lib_dir(),
    }
}

/// Pure-Rust equivalent of `config_GetDataDir()`.
///
/// Returns `$VLC_DATA_PATH` if set, otherwise falls back to [`config_get_lib_dir`].
pub fn config_get_data_dir() -> VlcResult<String> {
    let env_get = |key: &str| env::var(key).ok();
    config_get_data_dir_with(&env_get, &config_get_lib_dir)
}

/// Resolves a system directory path (`config_GetSysPath`) using explicit providers.
///
/// Preserves the exact upstream `src/win32/dirs-common.c` control flow:
/// - `PkgDataDir`: uses `VLC_DATA_PATH` or `get_lib_dir`, then appends `filename` if `Some`.
/// - `PkgLibDir`: if `VLC_LIB_PATH` is set, returns it directly (without appending `filename`,
///   matching upstream `return strdup(dir);`); otherwise uses `get_lib_dir` and appends `filename`.
/// - `PkgLibexecDir`: if `VLC_LIBEXEC_PATH` is set, returns it directly (without appending
///   `filename`, matching upstream `return strdup(dir);`); otherwise uses `get_libexec_dir` and
///   appends `filename`.
/// - `SysDataDir`: returns `Ok(None)` (upstream leaves `dir = NULL`).
/// - `LocaleDir`: resolves `PkgDataDir` with `"locale"`, then appends `filename` if `Some`.
/// - Other variants: returns `Err(VlcError::Unsupported(_))` (upstream `vlc_assert_unreachable()`).
pub fn config_get_sys_path_with<E, L, X>(
    dir_type: VlcSysDir,
    filename: Option<&str>,
    env_get: &E,
    get_lib_dir: &L,
    get_libexec_dir: &X,
) -> VlcResult<Option<String>>
where
    E: Fn(&str) -> Option<String>,
    L: Fn() -> VlcResult<String>,
    X: Fn() -> VlcResult<String>,
{
    let dir = match dir_type {
        VlcSysDir::PkgDataDir => Some(config_get_data_dir_with(env_get, get_lib_dir)?),
        VlcSysDir::PkgLibDir => {
            if let Some(dir) = env_get(ENV_VLC_LIB_PATH) {
                return Ok(Some(dir));
            }
            Some(get_lib_dir()?)
        }
        VlcSysDir::PkgLibexecDir => {
            if let Some(dir) = env_get(ENV_VLC_LIBEXEC_PATH) {
                return Ok(Some(dir));
            }
            Some(get_libexec_dir()?)
        }
        VlcSysDir::SysDataDir => None,
        VlcSysDir::LocaleDir => config_get_sys_path_with(
            VlcSysDir::PkgDataDir,
            Some(LOCALE_SUBDIR),
            env_get,
            get_lib_dir,
            get_libexec_dir,
        )?,
        VlcSysDir::PkgIncludeDirReserved
        | VlcSysDir::LibDir
        | VlcSysDir::LibexecDir
        | VlcSysDir::IncludeDirReserved => {
            return Err(VlcError::Unsupported(format!(
                "unsupported win32 system directory identifier: {dir_type:?}"
            )));
        }
    };

    let Some(dir) = dir else {
        return Ok(None);
    };

    match filename {
        None => Ok(Some(dir)),
        Some(file) => Ok(Some(format!("{dir}{WIN32_DIR_SEPARATOR}{file}"))),
    }
}

/// Pure-Rust equivalent of `config_GetSysPath(vlc_sysdir_t type, const char *filename)`.
pub fn config_get_sys_path(
    dir_type: VlcSysDir,
    filename: Option<&str>,
) -> VlcResult<Option<String>> {
    let env_get = |key: &str| env::var(key).ok();
    config_get_sys_path_with(
        dir_type,
        filename,
        &env_get,
        &config_get_lib_dir,
        &config_get_libexec_dir,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn mock_env<'a>(
        vars: &'a HashMap<&'static str, &'static str>,
    ) -> impl Fn(&str) -> Option<String> + 'a {
        move |key: &str| vars.get(key).map(|v| (*v).to_owned())
    }

    #[test]
    fn test_strip_win32_filename() {
        assert_eq!(
            strip_win32_filename(r"C:\Program Files\VideoLAN\VLC\vlc.exe").unwrap(),
            r"C:\Program Files\VideoLAN\VLC"
        );
        assert_eq!(strip_win32_filename(r"C:\vlc.exe").unwrap(), "C:");
        assert!(matches!(
            strip_win32_filename("vlc.exe"),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            strip_win32_filename(""),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn test_pkg_data_and_locale_dirs() {
        let lib_dir = || Ok(r"C:\VLC".to_owned());
        let libexec_dir = || Ok(r"C:\VLC\bin".to_owned());

        let empty: HashMap<&str, &str> = HashMap::new();
        let env_empty = mock_env(&empty);

        assert_eq!(
            config_get_sys_path_with(VlcSysDir::PkgDataDir, None, &env_empty, &lib_dir, &libexec_dir)
                .unwrap(),
            Some(r"C:\VLC".to_owned())
        );
        assert_eq!(
            config_get_sys_path_with(
                VlcSysDir::LocaleDir,
                Some("fr"),
                &env_empty,
                &lib_dir,
                &libexec_dir
            )
            .unwrap(),
            Some(r"C:\VLC\locale\fr".to_owned())
        );

        let mut overrides = HashMap::new();
        overrides.insert(ENV_VLC_DATA_PATH, r"D:\CustomData");
        let env_override = mock_env(&overrides);

        assert_eq!(
            config_get_sys_path_with(
                VlcSysDir::PkgDataDir,
                Some("lua"),
                &env_override,
                &lib_dir,
                &libexec_dir
            )
            .unwrap(),
            Some(r"D:\CustomData\lua".to_owned())
        );
        assert_eq!(
            config_get_sys_path_with(
                VlcSysDir::LocaleDir,
                None,
                &env_override,
                &lib_dir,
                &libexec_dir
            )
            .unwrap(),
            Some(r"D:\CustomData\locale".to_owned())
        );
    }

    #[test]
    fn test_pkg_lib_and_libexec_paths() {
        let lib_dir = || Ok(r"C:\VLC\lib".to_owned());
        let libexec_dir = || Ok(r"C:\VLC\libexec".to_owned());

        let empty: HashMap<&str, &str> = HashMap::new();
        let env_empty = mock_env(&empty);

        assert_eq!(
            config_get_sys_path_with(
                VlcSysDir::PkgLibDir,
                Some("plugins"),
                &env_empty,
                &lib_dir,
                &libexec_dir
            )
            .unwrap(),
            Some(r"C:\VLC\lib\plugins".to_owned())
        );
        assert_eq!(
            config_get_sys_path_with(
                VlcSysDir::PkgLibexecDir,
                Some("vlc-cache-gen.exe"),
                &env_empty,
                &lib_dir,
                &libexec_dir
            )
            .unwrap(),
            Some(r"C:\VLC\libexec\vlc-cache-gen.exe".to_owned())
        );

        let mut overrides = HashMap::new();
        overrides.insert(ENV_VLC_LIB_PATH, r"E:\OverrideLib");
        overrides.insert(ENV_VLC_LIBEXEC_PATH, r"E:\OverrideExec");
        let env_override = mock_env(&overrides);

        // Upstream dirs-common.c returns strdup(getenv(...)) directly without joining filename.
        assert_eq!(
            config_get_sys_path_with(
                VlcSysDir::PkgLibDir,
                Some("plugins"),
                &env_override,
                &lib_dir,
                &libexec_dir
            )
            .unwrap(),
            Some(r"E:\OverrideLib".to_owned())
        );
        assert_eq!(
            config_get_sys_path_with(
                VlcSysDir::PkgLibexecDir,
                Some("helper.exe"),
                &env_override,
                &lib_dir,
                &libexec_dir
            )
            .unwrap(),
            Some(r"E:\OverrideExec".to_owned())
        );
    }

    #[test]
    fn test_sysdata_and_unsupported_variants() {
        let lib_dir = || Ok(r"C:\VLC".to_owned());
        let libexec_dir = || Ok(r"C:\VLC".to_owned());
        let empty: HashMap<&str, &str> = HashMap::new();
        let env_empty = mock_env(&empty);

        assert_eq!(
            config_get_sys_path_with(
                VlcSysDir::SysDataDir,
                Some("anything"),
                &env_empty,
                &lib_dir,
                &libexec_dir
            )
            .unwrap(),
            None
        );

        for unsupported in [
            VlcSysDir::PkgIncludeDirReserved,
            VlcSysDir::LibDir,
            VlcSysDir::LibexecDir,
            VlcSysDir::IncludeDirReserved,
        ] {
            let res = config_get_sys_path_with(
                unsupported,
                None,
                &env_empty,
                &lib_dir,
                &libexec_dir,
            );
            assert!(matches!(res, Err(VlcError::Unsupported(_))));
        }
    }

    #[test]
    fn test_runtime_current_exe_dirs() {
        let lib_dir = config_get_lib_dir().unwrap();
        let libexec_dir = config_get_libexec_dir().unwrap();
        assert!(!lib_dir.is_empty());
        assert_eq!(lib_dir, libexec_dir);
        assert_eq!(config_get_sys_path(VlcSysDir::SysDataDir, None).unwrap(), None);
    }
}
