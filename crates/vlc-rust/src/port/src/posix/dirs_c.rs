//! Pure-Rust port of `videolan/vlc` `src/posix/dirs.c` (XDG directories configuration).
//!
//! Upstream provenance:
//! - Source file: `src/posix/dirs.c`
//! - Copyright (C) 2001-2007 VLC authors and VideoLAN
//! - Copyright (C) 2007-2009 Rémi Denis-Courmont
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Default POSIX installation library directory (`LIBDIR`).
pub const DEFAULT_LIBDIR: &str = "/usr/local/lib";
/// Default POSIX package data directory (`PKGDATADIR`).
pub const DEFAULT_PKGDATADIR: &str = "/usr/local/share/vlc";
/// Default POSIX package library directory (`PKGLIBDIR`).
pub const DEFAULT_PKGLIBDIR: &str = "/usr/local/lib/vlc";
/// Default POSIX package libexec directory (`PKGLIBEXECDIR`).
pub const DEFAULT_PKGLIBEXECDIR: &str = "/usr/local/libexec/vlc";
/// Default POSIX system data directory (`SYSDATADIR`).
pub const DEFAULT_SYSDATADIR: &str = "/usr/local/share";
/// Default POSIX libexec directory (`LIBEXECDIR`).
pub const DEFAULT_LIBEXECDIR: &str = "/usr/local/libexec";
/// Default POSIX locale directory (`LOCALEDIR`).
pub const DEFAULT_LOCALEDIR: &str = "/usr/local/share/locale";

/// System directory identifiers (`vlc_sysdir_t` from `include/vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcSysDir {
    /// Package-specific architecture-independent read-only data directory.
    PkgDataDir = 0,
    /// Package-specific architecture-dependent read-only data directory.
    PkgLibDir = 1,
    /// Package-specific executable read-only directory.
    PkgLibexecDir = 2,
    /// Reserved include directory slot.
    PkgIncludeDirReserved = 3,
    /// Global architecture-independent read-only data directory.
    SysDataDir = 4,
    /// Global architecture-dependent read-only directory.
    LibDir = 5,
    /// Global executable read-only directory.
    LibexecDir = 6,
    /// Reserved include directory slot.
    IncludeDirReserved = 7,
    /// Base directory for package read-only locale data.
    LocaleDir = 8,
}

impl VlcSysDir {
    /// Returns the optional environment variable name overriding this directory.
    pub const fn env_var_name(self) -> Option<&'static str> {
        match self {
            Self::PkgDataDir => Some("VLC_DATA_PATH"),
            Self::PkgLibDir => Some("VLC_LIB_PATH"),
            Self::PkgLibexecDir => Some("VLC_LIBEXEC_PATH"),
            _ => None,
        }
    }
}

/// C-compatible type alias for [`VlcSysDir`].
pub type vlc_sysdir_t = VlcSysDir;

/// User directory identifiers (`vlc_userdir_t` from `include/vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcUserDir {
    /// User's home directory.
    HomeDir = 0,
    /// VLC-specific configuration directory.
    ConfigDir = 1,
    /// VLC-specific user data directory.
    UserDataDir = 2,
    /// VLC-specific user cache directory.
    CacheDir = 3,
    /// XDG Desktop directory.
    DesktopDir = 0x80,
    /// XDG Download directory.
    DownloadDir = 0x81,
    /// XDG Templates directory.
    TemplatesDir = 0x82,
    /// XDG Publicshare directory.
    PublicShareDir = 0x83,
    /// XDG Documents directory.
    DocumentsDir = 0x84,
    /// XDG Music directory.
    MusicDir = 0x85,
    /// XDG Pictures directory.
    PicturesDir = 0x86,
    /// XDG Videos directory.
    VideosDir = 0x87,
    /// Snapshot output directory (maps to XDG Pictures).
    SnapshotsDir = 0x88,
}

/// C-compatible type alias for [`VlcUserDir`].
pub type vlc_userdir_t = VlcUserDir;

/// Compile-time system directory table matching VLC build configuration macros.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SysDirConfig<'a> {
    pub libdir: &'a str,
    pub pkgdatadir: &'a str,
    pub pkglibdir: &'a str,
    pub pkglibexecdir: &'a str,
    pub sysdatadir: &'a str,
    pub libexecdir: &'a str,
    pub localedir: &'a str,
}

impl<'a> SysDirConfig<'a> {
    /// Default POSIX installation paths.
    pub const DEFAULT: SysDirConfig<'static> = SysDirConfig {
        libdir: DEFAULT_LIBDIR,
        pkgdatadir: DEFAULT_PKGDATADIR,
        pkglibdir: DEFAULT_PKGLIBDIR,
        pkglibexecdir: DEFAULT_PKGLIBEXECDIR,
        sysdatadir: DEFAULT_SYSDATADIR,
        libexecdir: DEFAULT_LIBEXECDIR,
        localedir: DEFAULT_LOCALEDIR,
    };

    /// Looks up the static directory template for a [`VlcSysDir`].
    pub const fn static_dir(&self, dir_type: VlcSysDir) -> Option<&'a str> {
        let dir = match dir_type {
            VlcSysDir::PkgDataDir => self.pkgdatadir,
            VlcSysDir::PkgLibDir => self.pkglibdir,
            VlcSysDir::PkgLibexecDir => self.pkglibexecdir,
            VlcSysDir::SysDataDir => self.sysdatadir,
            VlcSysDir::LibDir => self.libdir,
            VlcSysDir::LibexecDir => self.libexecdir,
            VlcSysDir::LocaleDir => self.localedir,
            VlcSysDir::PkgIncludeDirReserved | VlcSysDir::IncludeDirReserved => return None,
        };
        if dir.is_empty() { None } else { Some(dir) }
    }
}

impl Default for SysDirConfig<'static> {
    fn default() -> Self {
        Self::DEFAULT
    }
}

fn append_filename(base: &str, filename: Option<&str>) -> String {
    match filename {
        Some(name) => format!("{base}/{name}"),
        None => base.to_string(),
    }
}

/// Determines the architecture-dependent data directory (`config_GetLibDir`).
pub fn config_get_lib_dir() -> String {
    DEFAULT_LIBDIR.to_string()
}

/// C-named wrapper for [`config_get_lib_dir`].
pub fn config_GetLibDir() -> String {
    config_get_lib_dir()
}

/// Resolves a system installation directory path (`config_GetSysPath`) using
/// the process environment and default build-time directory table.
pub fn config_get_sys_path(dir_type: VlcSysDir, filename: Option<&str>) -> VlcResult<String> {
    let libdir = config_get_lib_dir();
    config_get_sys_path_with(dir_type, filename, &SysDirConfig::DEFAULT, &libdir, |name| {
        std::env::var(name).ok()
    })
}

/// C-named wrapper for [`config_get_sys_path`].
pub fn config_GetSysPath(dir_type: VlcSysDir, filename: Option<&str>) -> VlcResult<String> {
    config_get_sys_path(dir_type, filename)
}

/// Testable implementation of `config_GetSysPath` with explicit configuration,
/// dynamic `libdir`, and environment lookup callback.
pub fn config_get_sys_path_with<F>(
    dir_type: VlcSysDir,
    filename: Option<&str>,
    config: &SysDirConfig<'_>,
    dynamic_libdir: &str,
    get_env: F,
) -> VlcResult<String>
where
    F: Fn(&str) -> Option<String>,
{
    if let Some(env_name) = dir_type.env_var_name() {
        if let Some(value) = get_env(env_name) {
            return Ok(append_filename(&value, filename));
        }
    }

    let dir_static = config.static_dir(dir_type).ok_or_else(|| {
        VlcError::InvalidArg(format!("unsupported or reserved system directory: {dir_type:?}"))
    })?;

    let static_libdir_bytes = config.libdir.as_bytes();
    let dir_static_bytes = dir_static.as_bytes();
    let mut prefix_len = 0usize;
    while prefix_len < static_libdir_bytes.len()
        && prefix_len < dir_static_bytes.len()
        && static_libdir_bytes[prefix_len] == dir_static_bytes[prefix_len]
    {
        prefix_len += 1;
    }

    let libdir_bytes = dynamic_libdir.as_bytes();
    let libdir_len = libdir_bytes.len();
    let mut suffix_len = static_libdir_bytes.len() - prefix_len;

    if suffix_len > libdir_len
        || static_libdir_bytes[prefix_len..] != libdir_bytes[libdir_len - suffix_len..]
    {
        suffix_len = libdir_len;
        prefix_len = 0;
    }

    let mut out_bytes =
        Vec::with_capacity((libdir_len - suffix_len) + (dir_static_bytes.len() - prefix_len));
    out_bytes.extend_from_slice(&libdir_bytes[..libdir_len - suffix_len]);
    out_bytes.extend_from_slice(&dir_static_bytes[prefix_len..]);

    let base = String::from_utf8(out_bytes)
        .map_err(|e| VlcError::Generic(format!("non-UTF-8 relocated system path: {e}")))?;

    Ok(append_filename(&base, filename))
}

/// Parses an `/etc/passwd`-formatted table to resolve `username`'s home directory.
pub fn parse_passwd_home(passwd_content: &str, username: &str) -> Option<String> {
    if username.is_empty() {
        return None;
    }
    for line in passwd_content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut fields = trimmed.split(':');
        let name = fields.next()?;
        if name != username {
            continue;
        }
        // Format: name:password:uid:gid:gecos:home:shell
        let Some(home) = fields.nth(4) else {
            continue;
        };
        if !home.is_empty() {
            return Some(home.to_string());
        }
    }
    None
}

/// Resolves the user's home directory (`config_GetHomeDir`) with injectable
/// environment and `/etc/passwd` lookups.
pub fn config_get_home_dir_with<F, P>(get_env: F, read_passwd: P) -> VlcResult<String>
where
    F: Fn(&str) -> Option<String>,
    P: FnOnce() -> Option<String>,
{
    if let Some(home) = get_env("HOME") {
        return Ok(home);
    }

    if let Some(user) = get_env("USER").or_else(|| get_env("LOGNAME")) {
        if let Some(passwd) = read_passwd() {
            if let Some(home) = parse_passwd_home(&passwd, &user) {
                return Ok(home);
            }
        }
    }

    Err(VlcError::NotFound(
        "user home directory could not be determined".into(),
    ))
}

/// Resolves a VLC application XDG directory (`config_GetAppDir`) with injectable
/// environment and `/etc/passwd` lookups.
pub fn config_get_app_dir_with<F, P>(
    xdg_name: &str,
    xdg_default: &str,
    get_env: F,
    read_passwd: P,
) -> VlcResult<String>
where
    F: Fn(&str) -> Option<String>,
    P: FnOnce() -> Option<String>,
{
    let var = format!("XDG_{xdg_name}_HOME");
    if let Some(dir) = get_env(&var) {
        return Ok(format!("{dir}/vlc"));
    }

    let home = config_get_home_dir_with(get_env, read_passwd)?;
    Ok(format!("{home}/{xdg_default}/vlc"))
}

/// Parses `user-dirs.dirs` content for `XDG_<xdg_name>_DIR="..."`, expanding
/// leading `$HOME` and backslash escapes in the same manner as `config_GetTypeDir`.
pub fn parse_user_dirs_content(content: &str, xdg_name: &str, home: &str) -> Option<String> {
    for line in content.lines() {
        let s = line.trim_start_matches([' ', '\t']);
        let Some(s) = s.strip_prefix("XDG_") else {
            continue;
        };
        let Some(s) = s.strip_prefix(xdg_name) else {
            continue;
        };
        let Some(s) = s.strip_prefix("_DIR") else {
            continue;
        };
        let s = s.trim_start_matches([' ', '\t']);
        let Some(s) = s.strip_prefix('=') else {
            continue;
        };
        let s = s.trim_start_matches([' ', '\t']);
        let Some(s) = s.strip_prefix('"') else {
            continue;
        };

        let (mut out, rest) = if let Some(after_home) = s.strip_prefix("$HOME") {
            (String::from(home), after_home)
        } else {
            (String::new(), s)
        };

        let mut chars = rest.chars();
        while let Some(ch) = chars.next() {
            if ch == '"' {
                return Some(out);
            }
            if ch == '\\' {
                match chars.next() {
                    Some(escaped) => out.push(escaped),
                    None => return None,
                }
            } else {
                out.push(ch);
            }
        }
        // Unterminated quote on the first matching XDG_<NAME>_DIR entry:
        // upstream stops scanning and falls back to the default directory.
        return None;
    }

    None
}

/// Resolves an XDG user directory type (`config_GetTypeDir`) with injectable
/// environment lookup and file reader.
pub fn config_get_type_dir_with<F, R>(
    xdg_name: &str,
    get_env: F,
    read_file: R,
) -> VlcResult<String>
where
    F: Fn(&str) -> Option<String>,
    R: FnOnce(&str) -> Option<String>,
{
    let home = get_env("HOME")
        .ok_or_else(|| VlcError::NotFound("HOME environment variable is not set".into()))?;

    let user_dirs_path = match get_env("XDG_CONFIG_HOME") {
        Some(dir) => format!("{dir}/user-dirs.dirs"),
        None => format!("{home}/.config/user-dirs.dirs"),
    };

    if let Some(content) = read_file(&user_dirs_path) {
        if let Some(parsed) = parse_user_dirs_content(&content, xdg_name, &home) {
            return Ok(parsed);
        }
    }

    if xdg_name == "DESKTOP" {
        Ok(format!("{home}/Desktop"))
    } else {
        Ok(home)
    }
}

/// Resolves a platform user directory (`platform_GetUserDir`) using the live
/// process environment and filesystem.
pub fn platform_get_user_dir(dir_type: VlcUserDir) -> VlcResult<String> {
    platform_get_user_dir_with(
        dir_type,
        |name| std::env::var(name).ok(),
        |path| std::fs::read_to_string(path).ok(),
        || std::fs::read_to_string("/etc/passwd").ok(),
    )
}

/// C-named wrapper for [`platform_get_user_dir`].
pub fn platform_GetUserDir(dir_type: VlcUserDir) -> VlcResult<String> {
    platform_get_user_dir(dir_type)
}

/// Testable implementation of `platform_GetUserDir` with injectable environment,
/// `user-dirs.dirs` reader, and `/etc/passwd` reader.
pub fn platform_get_user_dir_with<F, R, P>(
    dir_type: VlcUserDir,
    get_env: F,
    read_file: R,
    read_passwd: P,
) -> VlcResult<String>
where
    F: Fn(&str) -> Option<String>,
    R: FnOnce(&str) -> Option<String>,
    P: FnOnce() -> Option<String>,
{
    match dir_type {
        VlcUserDir::HomeDir => config_get_home_dir_with(get_env, read_passwd),
        VlcUserDir::ConfigDir => config_get_app_dir_with("CONFIG", ".config", get_env, read_passwd),
        VlcUserDir::UserDataDir => {
            config_get_app_dir_with("DATA", ".local/share", get_env, read_passwd)
        }
        VlcUserDir::CacheDir => config_get_app_dir_with("CACHE", ".cache", get_env, read_passwd),
        VlcUserDir::DesktopDir => config_get_type_dir_with("DESKTOP", get_env, read_file),
        VlcUserDir::DownloadDir => config_get_type_dir_with("DOWNLOAD", get_env, read_file),
        VlcUserDir::TemplatesDir => config_get_type_dir_with("TEMPLATES", get_env, read_file),
        VlcUserDir::PublicShareDir => config_get_type_dir_with("PUBLICSHARE", get_env, read_file),
        VlcUserDir::DocumentsDir => config_get_type_dir_with("DOCUMENTS", get_env, read_file),
        VlcUserDir::MusicDir => config_get_type_dir_with("MUSIC", get_env, read_file),
        VlcUserDir::SnapshotsDir | VlcUserDir::PicturesDir => {
            config_get_type_dir_with("PICTURES", get_env, read_file)
        }
        VlcUserDir::VideosDir => config_get_type_dir_with("VIDEOS", get_env, read_file),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env_from(pairs: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<&'static str, &'static str> = pairs.iter().copied().collect();
        move |key| map.get(key).map(|v| (*v).to_string())
    }

    #[test]
    fn sys_path_env_override_and_filename() {
        let env = env_from(&[("VLC_DATA_PATH", "/custom/share/vlc")]);
        let path = config_get_sys_path_with(
            VlcSysDir::PkgDataDir,
            Some("lua/playlist"),
            &SysDirConfig::DEFAULT,
            DEFAULT_LIBDIR,
            &env,
        )
        .unwrap();
        assert_eq!(path, "/custom/share/vlc/lua/playlist");

        let plain = config_get_sys_path_with(
            VlcSysDir::PkgDataDir,
            None,
            &SysDirConfig::DEFAULT,
            DEFAULT_LIBDIR,
            &env,
        )
        .unwrap();
        assert_eq!(plain, "/custom/share/vlc");

        let sysdata = config_get_sys_path_with(
            VlcSysDir::SysDataDir,
            None,
            &SysDirConfig::DEFAULT,
            DEFAULT_LIBDIR,
            &env,
        )
        .unwrap();
        assert_eq!(sysdata, DEFAULT_SYSDATADIR);
    }

    #[test]
    fn sys_path_relocation_grafting_and_fallback() {
        let env = env_from(&[]);
        // Dynamic libdir shares the trailing "lib" suffix with "/usr/local/lib"
        let relocated = config_get_sys_path_with(
            VlcSysDir::PkgDataDir,
            Some("skins2"),
            &SysDirConfig::DEFAULT,
            "/opt/vlc/lib",
            &env,
        )
        .unwrap();
        assert_eq!(relocated, "/opt/vlc/share/vlc/skins2");

        // Mismatched dynamic libdir falls back to static PKGDATADIR
        let fallback = config_get_sys_path_with(
            VlcSysDir::PkgDataDir,
            None,
            &SysDirConfig::DEFAULT,
            "/custom/dir",
            &env,
        )
        .unwrap();
        assert_eq!(fallback, DEFAULT_PKGDATADIR);

        let err = config_get_sys_path_with(
            VlcSysDir::IncludeDirReserved,
            None,
            &SysDirConfig::DEFAULT,
            DEFAULT_LIBDIR,
            &env,
        );
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn app_dirs_xdg_and_home_fallback() {
        let env = env_from(&[
            ("HOME", "/home/alice"),
            ("XDG_CONFIG_HOME", "/home/alice/.xdg-cfg"),
        ]);
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::ConfigDir, &env, |_| None, || None).unwrap(),
            "/home/alice/.xdg-cfg/vlc"
        );
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::UserDataDir, &env, |_| None, || None).unwrap(),
            "/home/alice/.local/share/vlc"
        );
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::CacheDir, &env, |_| None, || None).unwrap(),
            "/home/alice/.cache/vlc"
        );

        let no_home_env = env_from(&[("USER", "bob")]);
        let passwd = "root:x:0:0:root:/root:/bin/sh\nbob:x:1000:1000:Bob:/home/bob:/bin/bash\n";
        assert_eq!(
            platform_get_user_dir_with(
                VlcUserDir::HomeDir,
                &no_home_env,
                |_| None,
                || Some(passwd.to_string()),
            )
            .unwrap(),
            "/home/bob"
        );
    }

    #[test]
    fn user_dirs_parser_handles_home_escapes_and_malformed_lines() {
        let content = "\
# Comment
  XDG_DOWNLOAD_DIR = \"$HOME/My \\\"Downloads\\\"\\\\tmp\"
XDG_MUSIC_DIR=\"/mnt/media/music\"
XDG_VIDEOS_DIR=\"$HOME/unterminated
";
        assert_eq!(
            parse_user_dirs_content(content, "DOWNLOAD", "/home/alice").as_deref(),
            Some("/home/alice/My \"Downloads\"\\tmp")
        );
        assert_eq!(
            parse_user_dirs_content(content, "MUSIC", "/home/alice").as_deref(),
            Some("/mnt/media/music")
        );
        assert_eq!(
            parse_user_dirs_content(content, "VIDEOS", "/home/alice"),
            None
        );
    }

    #[test]
    fn user_dirs_defaults_and_snapshots_alias() {
        let env = env_from(&[("HOME", "/home/alice")]);
        let user_dirs = "XDG_PICTURES_DIR=\"$HOME/Photos\"\n";

        assert_eq!(
            platform_get_user_dir_with(
                VlcUserDir::DesktopDir,
                &env,
                |path| {
                    assert_eq!(path, "/home/alice/.config/user-dirs.dirs");
                    Some(user_dirs.to_string())
                },
                || None,
            )
            .unwrap(),
            "/home/alice/Desktop"
        );

        assert_eq!(
            platform_get_user_dir_with(
                VlcUserDir::DownloadDir,
                &env,
                |_| Some(user_dirs.to_string()),
                || None,
            )
            .unwrap(),
            "/home/alice"
        );

        assert_eq!(
            platform_get_user_dir_with(
                VlcUserDir::SnapshotsDir,
                &env,
                |_| Some(user_dirs.to_string()),
                || None,
            )
            .unwrap(),
            "/home/alice/Photos"
        );
        assert_eq!(
            platform_get_user_dir_with(
                VlcUserDir::PicturesDir,
                &env,
                |_| Some(user_dirs.to_string()),
                || None,
            )
            .unwrap(),
            "/home/alice/Photos"
        );
    }
}
