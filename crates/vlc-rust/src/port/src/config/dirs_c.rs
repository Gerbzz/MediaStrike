//! Platform directories configuration.
//!
//! Pure-Rust port of `videolan/vlc` `src/config/dirs.c` (together with the
//! `vlc_userdir_t` definition from `include/vlc_configuration.h` and
//! `platform_GetUserDir` contract from `src/config/configuration.h`).
//!
//! # Provenance & License
//! - Upstream file: `src/config/dirs.c` (Copyright (C) 2023 Videolabs,
//!   Author: Alexandre Janniaux)
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later as distributed with `videolan/vlc`.

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::prelude::*;

/// User directory identifiers (`vlc_userdir_t` / `enum vlc_user_dir` in
/// `include/vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcUserDir {
    /// User's home directory (`VLC_HOME_DIR`).
    Home = 0,
    /// VLC-specific configuration directory (`VLC_CONFIG_DIR`).
    Config = 1,
    /// VLC-specific data directory (`VLC_USERDATA_DIR`).
    UserData = 2,
    /// VLC-specific user cached data directory (`VLC_CACHE_DIR`).
    Cache = 3,
    /// User's desktop directory (`VLC_DESKTOP_DIR`).
    Desktop = 0x80,
    /// User's downloads directory (`VLC_DOWNLOAD_DIR`).
    Download = 0x81,
    /// User's templates directory (`VLC_TEMPLATES_DIR`).
    Templates = 0x82,
    /// User's public share directory (`VLC_PUBLICSHARE_DIR`).
    PublicShare = 0x83,
    /// User's documents directory (`VLC_DOCUMENTS_DIR`).
    Documents = 0x84,
    /// User's music directory (`VLC_MUSIC_DIR`).
    Music = 0x85,
    /// User's pictures directory (`VLC_PICTURES_DIR`).
    Pictures = 0x86,
    /// User's videos directory (`VLC_VIDEOS_DIR`).
    Videos = 0x87,
    /// User's snapshots directory (`VLC_SNAPSHOTS_DIR`).
    Snapshots = 0x88,
}

impl TryFrom<u32> for VlcUserDir {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Home),
            1 => Ok(Self::Config),
            2 => Ok(Self::UserData),
            3 => Ok(Self::Cache),
            0x80 => Ok(Self::Desktop),
            0x81 => Ok(Self::Download),
            0x82 => Ok(Self::Templates),
            0x83 => Ok(Self::PublicShare),
            0x84 => Ok(Self::Documents),
            0x85 => Ok(Self::Music),
            0x86 => Ok(Self::Pictures),
            0x87 => Ok(Self::Videos),
            0x88 => Ok(Self::Snapshots),
            other => Err(VlcError::InvalidArg(format!(
                "unknown vlc_userdir_t value: {other:#x}"
            ))),
        }
    }
}

/// Environment variable overrides indexed by `vlc_userdir_t`
/// (`userdir_to_env` in `src/config/dirs.c`).
pub const USERDIR_TO_ENV: [Option<&'static str>; 3] = [
    None,                      // VLC_HOME_DIR (0)
    None,                      // VLC_CONFIG_DIR (1)
    Some("VLC_USERDATA_PATH"), // VLC_USERDATA_DIR (2)
];

/// Returns the environment variable override name for `dir`, if any.
pub const fn userdir_env_var(dir: VlcUserDir) -> Option<&'static str> {
    let idx = dir as u32 as usize;
    if idx < USERDIR_TO_ENV.len() {
        USERDIR_TO_ENV[idx]
    } else {
        None
    }
}

/// Resolves a user directory (`config_GetUserDir` in `src/config/dirs.c`).
///
/// Checks `userdir_to_env` first (currently `VLC_USERDATA_PATH` for
/// [`VlcUserDir::UserData`]); if unset, falls back to [`platform_get_user_dir`].
pub fn config_get_user_dir(dir: VlcUserDir) -> Option<PathBuf> {
    config_get_user_dir_with(dir, |name| env::var_os(name))
}

/// Resolves a user directory as a UTF-8 `String`, returning [`VlcError`] if
/// unavailable or not valid UTF-8.
pub fn config_get_user_dir_str(dir: VlcUserDir) -> VlcResult<String> {
    let path = config_get_user_dir(dir)
        .ok_or_else(|| VlcError::NotFound(format!("user directory {dir:?} is not configured")))?;
    path.into_os_string().into_string().map_err(|os| {
        VlcError::InvalidArg(format!(
            "user directory {dir:?} is not valid UTF-8: {}",
            os.to_string_lossy()
        ))
    })
}

/// Resolves a user directory using a caller-supplied environment lookup
/// function, mirroring `config_GetUserDir` without touching process-global
/// environment state.
pub fn config_get_user_dir_with<F>(dir: VlcUserDir, mut getenv: F) -> Option<PathBuf>
where
    F: FnMut(&str) -> Option<OsString>,
{
    if let Some(env_name) = userdir_env_var(dir) {
        if let Some(path) = getenv(env_name) {
            return Some(PathBuf::from(path));
        }
    }
    platform_get_user_dir_with(dir, getenv)
}

/// Resolves the platform default for a user directory (`platform_GetUserDir`).
pub fn platform_get_user_dir(dir: VlcUserDir) -> Option<PathBuf> {
    platform_get_user_dir_with(dir, |name| env::var_os(name))
}

/// Resolves the platform default for a user directory using a caller-supplied
/// environment lookup function.
pub fn platform_get_user_dir_with<F>(dir: VlcUserDir, getenv: F) -> Option<PathBuf>
where
    F: FnMut(&str) -> Option<OsString>,
{
    platform_get_user_dir_for_os(dir, cfg!(windows), getenv)
}

fn win_home<F: FnMut(&str) -> Option<OsString>>(getenv: &mut F) -> Option<PathBuf> {
    if let Some(profile) = getenv("USERPROFILE") {
        return Some(PathBuf::from(profile));
    }
    match (getenv("HOMEDRIVE"), getenv("HOMEPATH")) {
        (Some(mut drive), Some(path)) => {
            drive.push(path);
            Some(PathBuf::from(drive))
        }
        _ => None,
    }
}

fn win_app_dir<F: FnMut(&str) -> Option<OsString>>(getenv: &mut F) -> Option<PathBuf> {
    if let Some(appdata) = getenv("APPDATA") {
        return Some(PathBuf::from(appdata).join("vlc"));
    }
    win_home(getenv).map(|h| h.join("AppData").join("Roaming").join("vlc"))
}

fn posix_app_dir<F: FnMut(&str) -> Option<OsString>>(
    getenv: &mut F,
    xdg_var: &str,
    fallback_rel: &[&str],
) -> Option<PathBuf> {
    if let Some(val) = getenv(xdg_var) {
        return Some(PathBuf::from(val).join("vlc"));
    }
    let mut base = getenv("HOME").map(PathBuf::from)?;
    for seg in fallback_rel {
        base.push(seg);
    }
    base.push("vlc");
    Some(base)
}

fn posix_xdg_or_home<F: FnMut(&str) -> Option<OsString>>(
    getenv: &mut F,
    xdg_var: &str,
    suffix: Option<&str>,
) -> Option<PathBuf> {
    if let Some(val) = getenv(xdg_var) {
        return Some(PathBuf::from(val));
    }
    getenv("HOME").map(PathBuf::from).map(|h| match suffix {
        Some(s) => h.join(s),
        None => h,
    })
}

fn platform_get_user_dir_for_os<F>(
    dir: VlcUserDir,
    is_windows: bool,
    mut getenv: F,
) -> Option<PathBuf>
where
    F: FnMut(&str) -> Option<OsString>,
{
    if is_windows {
        match dir {
            VlcUserDir::Home
            | VlcUserDir::Templates
            | VlcUserDir::PublicShare
            | VlcUserDir::Documents => win_home(&mut getenv).map(|h| h.join("Documents")),
            VlcUserDir::Config | VlcUserDir::UserData | VlcUserDir::Cache => {
                win_app_dir(&mut getenv)
            }
            VlcUserDir::Desktop => win_home(&mut getenv).map(|h| h.join("Desktop")),
            VlcUserDir::Download => win_home(&mut getenv).map(|h| h.join("Downloads")),
            VlcUserDir::Music => win_home(&mut getenv).map(|h| h.join("Music")),
            VlcUserDir::Pictures | VlcUserDir::Snapshots => {
                win_home(&mut getenv).map(|h| h.join("Pictures"))
            }
            VlcUserDir::Videos => win_home(&mut getenv).map(|h| h.join("Videos")),
        }
    } else {
        match dir {
            VlcUserDir::Home => getenv("HOME").map(PathBuf::from),
            VlcUserDir::Config => posix_app_dir(&mut getenv, "XDG_CONFIG_HOME", &[".config"]),
            VlcUserDir::UserData => posix_app_dir(&mut getenv, "XDG_DATA_HOME", &[".local", "share"]),
            VlcUserDir::Cache => posix_app_dir(&mut getenv, "XDG_CACHE_HOME", &[".cache"]),
            VlcUserDir::Desktop => posix_xdg_or_home(&mut getenv, "XDG_DESKTOP_DIR", Some("Desktop")),
            VlcUserDir::Download => posix_xdg_or_home(&mut getenv, "XDG_DOWNLOAD_DIR", None),
            VlcUserDir::Templates => posix_xdg_or_home(&mut getenv, "XDG_TEMPLATES_DIR", None),
            VlcUserDir::PublicShare => posix_xdg_or_home(&mut getenv, "XDG_PUBLICSHARE_DIR", None),
            VlcUserDir::Documents => posix_xdg_or_home(&mut getenv, "XDG_DOCUMENTS_DIR", None),
            VlcUserDir::Music => posix_xdg_or_home(&mut getenv, "XDG_MUSIC_DIR", None),
            VlcUserDir::Pictures | VlcUserDir::Snapshots => {
                posix_xdg_or_home(&mut getenv, "XDG_PICTURES_DIR", None)
            }
            VlcUserDir::Videos => posix_xdg_or_home(&mut getenv, "XDG_VIDEOS_DIR", None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn mock_env(pairs: &[(&'static str, &'static str)]) -> impl FnMut(&str) -> Option<OsString> {
        let map: HashMap<&'static str, &'static str> = pairs.iter().copied().collect();
        move |key| map.get(key).map(OsString::from)
    }

    #[test]
    fn userdir_env_mapping_matches_upstream() {
        assert_eq!(userdir_env_var(VlcUserDir::Home), None);
        assert_eq!(userdir_env_var(VlcUserDir::Config), None);
        assert_eq!(userdir_env_var(VlcUserDir::UserData), Some("VLC_USERDATA_PATH"));
        assert_eq!(userdir_env_var(VlcUserDir::Cache), None);
        assert_eq!(userdir_env_var(VlcUserDir::Desktop), None);
        assert_eq!(userdir_env_var(VlcUserDir::Snapshots), None);
    }

    #[test]
    fn userdata_env_override_short_circuits_platform_fallback() {
        let got = config_get_user_dir_with(
            VlcUserDir::UserData,
            mock_env(&[("VLC_USERDATA_PATH", "/custom/vlc/data")]),
        );
        assert_eq!(got, Some(PathBuf::from("/custom/vlc/data")));

        // Other directory types must not be affected by VLC_USERDATA_PATH.
        let config_dir = config_get_user_dir_with(
            VlcUserDir::Config,
            mock_env(&[("VLC_USERDATA_PATH", "/custom/vlc/data")]),
        );
        assert_eq!(config_dir, None);
    }

    #[test]
    fn platform_fallback_resolves_posix_and_windows_defaults() {
        let posix_env = &[("HOME", "/home/alice"), ("XDG_CONFIG_HOME", "/etc/xdg-alice")];
        assert_eq!(
            platform_get_user_dir_for_os(VlcUserDir::Config, false, mock_env(posix_env)),
            Some(PathBuf::from("/etc/xdg-alice").join("vlc"))
        );
        assert_eq!(
            platform_get_user_dir_for_os(VlcUserDir::UserData, false, mock_env(posix_env)),
            Some(PathBuf::from("/home/alice").join(".local").join("share").join("vlc"))
        );
        assert_eq!(
            platform_get_user_dir_for_os(VlcUserDir::Desktop, false, mock_env(posix_env)),
            Some(PathBuf::from("/home/alice").join("Desktop"))
        );

        let win_env = &[
            ("USERPROFILE", "C:\\Users\\Alice"),
            ("APPDATA", "C:\\Users\\Alice\\AppData\\Roaming"),
        ];
        assert_eq!(
            platform_get_user_dir_for_os(VlcUserDir::UserData, true, mock_env(win_env)),
            Some(PathBuf::from("C:\\Users\\Alice\\AppData\\Roaming").join("vlc"))
        );
        assert_eq!(
            platform_get_user_dir_for_os(VlcUserDir::Snapshots, true, mock_env(win_env)),
            Some(PathBuf::from("C:\\Users\\Alice\\Pictures"))
        );
    }

    #[test]
    fn try_from_validates_enum_discriminants() {
        assert_eq!(VlcUserDir::try_from(0), Ok(VlcUserDir::Home));
        assert_eq!(VlcUserDir::try_from(2), Ok(VlcUserDir::UserData));
        assert_eq!(VlcUserDir::try_from(0x80), Ok(VlcUserDir::Desktop));
        assert_eq!(VlcUserDir::try_from(0x88), Ok(VlcUserDir::Snapshots));
        assert!(matches!(
            VlcUserDir::try_from(0x7f),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
