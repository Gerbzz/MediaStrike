//! Pure-Rust port of `videolan/vlc` `src/win32/dirs.c` (Windows directories configuration).
//!
//! Upstream provenance: `src/win32/dirs.c`
//! Copyright (C) 2001-2010 VLC authors and VideoLAN
//! Copyright © 2007-2012 Rémi Denis-Courmont
//! Authors: Gildas Bazin <gbazin@videolan.org>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::env;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Windows/XDG user directory kind (`vlc_userdir_t` from `include/vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcUserDir {
    Home = 0,
    Config = 1,
    UserData = 2,
    Cache = 3,
    Desktop = 0x80,
    Download = 0x81,
    Templates = 0x82,
    PublicShare = 0x83,
    Documents = 0x84,
    Music = 0x85,
    Pictures = 0x86,
    Videos = 0x87,
    Snapshots = 0x88,
}

impl VlcUserDir {
    /// Converts a raw C `vlc_userdir_t` integer discriminator into `VlcUserDir`.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Home),
            1 => Some(Self::Config),
            2 => Some(Self::UserData),
            3 => Some(Self::Cache),
            0x80 => Some(Self::Desktop),
            0x81 => Some(Self::Download),
            0x82 => Some(Self::Templates),
            0x83 => Some(Self::PublicShare),
            0x84 => Some(Self::Documents),
            0x85 => Some(Self::Music),
            0x86 => Some(Self::Pictures),
            0x87 => Some(Self::Videos),
            0x88 => Some(Self::Snapshots),
            _ => None,
        }
    }

    /// Returns the upstream C enum constant name.
    pub const fn as_c_name(self) -> &'static str {
        match self {
            Self::Home => "VLC_HOME_DIR",
            Self::Config => "VLC_CONFIG_DIR",
            Self::UserData => "VLC_USERDATA_DIR",
            Self::Cache => "VLC_CACHE_DIR",
            Self::Desktop => "VLC_DESKTOP_DIR",
            Self::Download => "VLC_DOWNLOAD_DIR",
            Self::Templates => "VLC_TEMPLATES_DIR",
            Self::PublicShare => "VLC_PUBLICSHARE_DIR",
            Self::Documents => "VLC_DOCUMENTS_DIR",
            Self::Music => "VLC_MUSIC_DIR",
            Self::Pictures => "VLC_PICTURES_DIR",
            Self::Videos => "VLC_VIDEOS_DIR",
            Self::Snapshots => "VLC_SNAPSHOTS_DIR",
        }
    }
}

/// Windows Known Folder identifiers (`KNOWNFOLDERID`) referenced in `src/win32/dirs.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KnownFolderId {
    RoamingAppData,
    Documents,
    Desktop,
    Downloads,
    Music,
    Screenshots,
    Pictures,
    Videos,
}

impl KnownFolderId {
    /// Returns the canonical Windows `KNOWNFOLDERID` GUID string.
    pub const fn guid(self) -> &'static str {
        match self {
            Self::RoamingAppData => "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}",
            Self::Documents => "{FDD39AD0-238F-46AF-ADB4-6C85480369C7}",
            Self::Desktop => "{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}",
            Self::Downloads => "{374DE290-123F-4565-9164-39C4925E467B}",
            Self::Music => "{4BD8D571-6D19-48D3-BE97-422220080E43}",
            Self::Screenshots => "{B7BEDE81-DF94-4682-A7D8-57A52620B86F}",
            Self::Pictures => "{33E28130-4E1E-4676-835A-98395C3BC3BB}",
            Self::Videos => "{18989B1D-99B5-455B-841C-AB7C74E4DDFC}",
        }
    }

    /// Returns the symbolic Windows `FOLDERID_*` constant name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::RoamingAppData => "FOLDERID_RoamingAppData",
            Self::Documents => "FOLDERID_Documents",
            Self::Desktop => "FOLDERID_Desktop",
            Self::Downloads => "FOLDERID_Downloads",
            Self::Music => "FOLDERID_Music",
            Self::Screenshots => "FOLDERID_Screenshots",
            Self::Pictures => "FOLDERID_Pictures",
            Self::Videos => "FOLDERID_Videos",
        }
    }
}

/// Environment/filesystem abstraction backing pure-Rust Win32 directory resolution.
pub trait DirEnvironment {
    fn known_folder(&self, id: KnownFolderId) -> Option<PathBuf>;
    fn current_exe(&self) -> Option<PathBuf>;
    fn is_dir(&self, path: &Path) -> bool;
}

/// Standard-library environment resolver for Windows known folders and portable app dir.
#[derive(Debug, Default, Copy, Clone)]
pub struct StdWin32Env;

impl StdWin32Env {
    fn non_empty_env_path(key: &str) -> Option<PathBuf> {
        env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from)
    }

    fn user_profile_root() -> Option<PathBuf> {
        if let Some(profile) = Self::non_empty_env_path("USERPROFILE") {
            return Some(profile);
        }
        if let (Some(drive), Some(path)) = (
            env::var_os("HOMEDRIVE").filter(|v| !v.is_empty()),
            env::var_os("HOMEPATH").filter(|v| !v.is_empty()),
        ) {
            let mut combined = drive;
            combined.push(path);
            return Some(PathBuf::from(combined));
        }
        Self::non_empty_env_path("HOME")
    }
}

impl DirEnvironment for StdWin32Env {
    fn known_folder(&self, id: KnownFolderId) -> Option<PathBuf> {
        match id {
            KnownFolderId::RoamingAppData => Self::non_empty_env_path("APPDATA")
                .or_else(|| Self::user_profile_root().map(|p| p.join("AppData").join("Roaming"))),
            KnownFolderId::Documents => Self::user_profile_root().map(|p| p.join("Documents")),
            KnownFolderId::Desktop => Self::user_profile_root().map(|p| p.join("Desktop")),
            KnownFolderId::Downloads => Self::user_profile_root().map(|p| p.join("Downloads")),
            KnownFolderId::Music => Self::user_profile_root().map(|p| p.join("Music")),
            KnownFolderId::Pictures => Self::user_profile_root().map(|p| p.join("Pictures")),
            KnownFolderId::Videos => Self::user_profile_root().map(|p| p.join("Videos")),
            KnownFolderId::Screenshots => Self::user_profile_root()
                .map(|p| p.join("Pictures").join("Screenshots"))
                .filter(|p| p.is_dir()),
        }
    }

    fn current_exe(&self) -> Option<PathBuf> {
        env::current_exe().ok()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }
}

/// Port of `config_GetKnownFolder` using a provided [`DirEnvironment`].
pub fn config_get_known_folder_with(
    id: KnownFolderId,
    env: &dyn DirEnvironment,
) -> VlcResult<PathBuf> {
    env.known_folder(id)
        .ok_or_else(|| VlcError::NotFound(format!("{} ({})", id.name(), id.guid())))
}

/// Port of `config_GetKnownFolder`.
pub fn config_get_known_folder(id: KnownFolderId) -> VlcResult<PathBuf> {
    config_get_known_folder_with(id, &StdWin32Env)
}

/// Port of `config_GetAppDir` using a provided [`DirEnvironment`].
///
/// Checks for a `portable` sibling directory next to the running executable first;
/// otherwise returns `<RoamingAppData>/vlc`.
pub fn config_get_app_dir_with(env: &dyn DirEnvironment) -> VlcResult<PathBuf> {
    if let Some(exe_path) = env.current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let portable_dir = exe_dir.join("portable");
            if env.is_dir(&portable_dir) {
                return Ok(portable_dir);
            }
        }
    }

    let roaming = config_get_known_folder_with(KnownFolderId::RoamingAppData, env)?;
    Ok(roaming.join("vlc"))
}

/// Port of `config_GetAppDir`.
pub fn config_get_app_dir() -> VlcResult<PathBuf> {
    config_get_app_dir_with(&StdWin32Env)
}

/// Port of `platform_GetUserDir` using a provided [`DirEnvironment`].
pub fn platform_get_user_dir_with(
    dir_type: VlcUserDir,
    env: &dyn DirEnvironment,
) -> VlcResult<PathBuf> {
    match dir_type {
        VlcUserDir::Home => config_get_known_folder_with(KnownFolderId::Documents, env),
        VlcUserDir::Config | VlcUserDir::UserData | VlcUserDir::Cache => {
            config_get_app_dir_with(env)
        }
        VlcUserDir::Desktop => config_get_known_folder_with(KnownFolderId::Desktop, env),
        VlcUserDir::Download => config_get_known_folder_with(KnownFolderId::Downloads, env),
        VlcUserDir::Templates | VlcUserDir::PublicShare | VlcUserDir::Documents => {
            platform_get_user_dir_with(VlcUserDir::Home, env)
        }
        VlcUserDir::Music => config_get_known_folder_with(KnownFolderId::Music, env),
        VlcUserDir::Snapshots => config_get_known_folder_with(KnownFolderId::Screenshots, env)
            .or_else(|_| config_get_known_folder_with(KnownFolderId::Pictures, env)),
        VlcUserDir::Pictures => config_get_known_folder_with(KnownFolderId::Pictures, env),
        VlcUserDir::Videos => config_get_known_folder_with(KnownFolderId::Videos, env),
    }
}

/// Port of `platform_GetUserDir`.
pub fn platform_get_user_dir(dir_type: VlcUserDir) -> VlcResult<PathBuf> {
    platform_get_user_dir_with(dir_type, &StdWin32Env)
}

/// Upstream C-named entrypoint alias for [`platform_get_user_dir`].
#[allow(non_snake_case)]
pub fn platform_GetUserDir(dir_type: VlcUserDir) -> VlcResult<PathBuf> {
    platform_get_user_dir(dir_type)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    struct MockWin32Env {
        folders: HashMap<KnownFolderId, PathBuf>,
        exe: Option<PathBuf>,
        dirs: HashSet<PathBuf>,
    }

    impl MockWin32Env {
        fn new() -> Self {
            let mut folders = HashMap::new();
            folders.insert(
                KnownFolderId::RoamingAppData,
                PathBuf::from("/users/test/AppData/Roaming"),
            );
            folders.insert(KnownFolderId::Documents, PathBuf::from("/users/test/Documents"));
            folders.insert(KnownFolderId::Desktop, PathBuf::from("/users/test/Desktop"));
            folders.insert(KnownFolderId::Downloads, PathBuf::from("/users/test/Downloads"));
            folders.insert(KnownFolderId::Music, PathBuf::from("/users/test/Music"));
            folders.insert(KnownFolderId::Pictures, PathBuf::from("/users/test/Pictures"));
            folders.insert(KnownFolderId::Videos, PathBuf::from("/users/test/Videos"));
            Self {
                folders,
                exe: Some(PathBuf::from("/opt/vlc/vlc.exe")),
                dirs: HashSet::new(),
            }
        }
    }

    impl DirEnvironment for MockWin32Env {
        fn known_folder(&self, id: KnownFolderId) -> Option<PathBuf> {
            self.folders.get(&id).cloned()
        }

        fn current_exe(&self) -> Option<PathBuf> {
            self.exe.clone()
        }

        fn is_dir(&self, path: &Path) -> bool {
            self.dirs.contains(path)
        }
    }

    #[test]
    fn user_dir_discriminators_and_known_folder_guids() {
        assert_eq!(VlcUserDir::from_raw(0), Some(VlcUserDir::Home));
        assert_eq!(VlcUserDir::from_raw(0x80), Some(VlcUserDir::Desktop));
        assert_eq!(VlcUserDir::from_raw(0x88), Some(VlcUserDir::Snapshots));
        assert_eq!(VlcUserDir::from_raw(0x99), None);
        assert_eq!(
            KnownFolderId::RoamingAppData.guid(),
            "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}"
        );
        assert_eq!(
            KnownFolderId::Screenshots.guid(),
            "{B7BEDE81-DF94-4682-A7D8-57A52620B86F}"
        );
    }

    #[test]
    fn app_dir_prefers_portable_directory_and_falls_back_to_roaming_vlc() {
        let mut env = MockWin32Env::new();
        assert_eq!(
            config_get_app_dir_with(&env).unwrap(),
            PathBuf::from("/users/test/AppData/Roaming/vlc")
        );

        let portable = PathBuf::from("/opt/vlc/portable");
        env.dirs.insert(portable.clone());
        assert_eq!(config_get_app_dir_with(&env).unwrap(), portable);
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::Config, &env).unwrap(),
            portable
        );
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::UserData, &env).unwrap(),
            portable
        );
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::Cache, &env).unwrap(),
            portable
        );
    }

    #[test]
    fn snapshots_falls_through_to_pictures_when_screenshots_unavailable() {
        let mut env = MockWin32Env::new();
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::Snapshots, &env).unwrap(),
            PathBuf::from("/users/test/Pictures")
        );

        let screenshots = PathBuf::from("/users/test/Pictures/Screenshots");
        env.folders.insert(KnownFolderId::Screenshots, screenshots.clone());
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::Snapshots, &env).unwrap(),
            screenshots
        );
    }

    #[test]
    fn home_aliases_and_missing_folder_error() {
        let mut env = MockWin32Env::new();
        let docs = PathBuf::from("/users/test/Documents");
        assert_eq!(platform_get_user_dir_with(VlcUserDir::Home, &env).unwrap(), docs);
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::Templates, &env).unwrap(),
            docs
        );
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::PublicShare, &env).unwrap(),
            docs
        );
        assert_eq!(
            platform_get_user_dir_with(VlcUserDir::Documents, &env).unwrap(),
            docs
        );

        env.folders.remove(&KnownFolderId::RoamingAppData);
        let err = config_get_app_dir_with(&env).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }
}
