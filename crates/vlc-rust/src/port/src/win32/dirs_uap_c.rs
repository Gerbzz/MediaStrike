//! Pure-Rust port of `videolan/vlc` `src/win32/dirs-uap.c`.
//!
//! Original upstream provenance:
//! - File: `src/win32/dirs-uap.c` (UWP / Universal Windows Platform directories configuration)
//! - Copyright (C) 2001-2010 VLC authors and VideoLAN
//! - Copyright (C) 2007-2012 Rémi Denis-Courmont
//! - Authors: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module preserves the WinRT `Windows.Storage.KnownFolders` and
//! `Windows.Storage.ApplicationData` folder-resolution contracts, UTF-16
//! (`HSTRING` / `FromWide`) conversion semantics, and `platform_GetUserDir`
//! routing rules of `src/win32/dirs-uap.c` in 100% safe pure Rust.

use std::fmt;

use crate::prelude::*;

/// WinRT runtime class name for `Windows.Storage.KnownFolders`.
pub const KNOWN_FOLDERS_CLASS: &str = "Windows.Storage.KnownFolders";

/// WinRT runtime class name for `Windows.Storage.ApplicationData`.
pub const APPLICATION_DATA_CLASS: &str = "Windows.Storage.ApplicationData";

/// Subdirectory appended to `ApplicationData.Current.LocalFolder` for VLC
/// configuration and user data (`"%s\\vlc"` in upstream `config_GetAppDir`).
pub const VLC_APP_SUBDIR: &str = "vlc";

/// WinRT interface identifier for `Windows.Storage.IStorageItem`.
pub const IID_ISTORAGE_ITEM: &str = "Windows.Storage.IStorageItem";

/// WinRT interface identifier for `Windows.Storage.IKnownFoldersStatics`.
pub const IID_IKNOWN_FOLDERS_STATICS: &str = "Windows.Storage.IKnownFoldersStatics";

/// WinRT interface identifier for `Windows.Storage.IApplicationDataStatics`.
pub const IID_IAPPLICATION_DATA_STATICS: &str = "Windows.Storage.IApplicationDataStatics";

/// WinRT interface identifier for `Windows.Storage.IApplicationData2`.
pub const IID_IAPPLICATION_DATA2: &str = "Windows.Storage.IApplicationData2";

/// User directory identifier mirroring `vlc_userdir_t` from `include/vlc_configuration.h`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcUserDir {
    /// User's home directory (`VLC_HOME_DIR`).
    Home = 0x00,
    /// VLC-specific configuration directory (`VLC_CONFIG_DIR`).
    Config = 0x01,
    /// VLC-specific user data directory (`VLC_USERDATA_DIR`).
    UserData = 0x02,
    /// VLC-specific user cache directory (`VLC_CACHE_DIR`).
    Cache = 0x03,
    /// Desktop directory (`VLC_DESKTOP_DIR = 0x80`).
    Desktop = 0x80,
    /// Downloads directory (`VLC_DOWNLOAD_DIR`).
    Download = 0x81,
    /// Templates directory (`VLC_TEMPLATES_DIR`).
    Templates = 0x82,
    /// Public shared directory (`VLC_PUBLICSHARE_DIR`).
    PublicShare = 0x83,
    /// Documents directory (`VLC_DOCUMENTS_DIR`).
    Documents = 0x84,
    /// Music directory (`VLC_MUSIC_DIR`).
    Music = 0x85,
    /// Pictures directory (`VLC_PICTURES_DIR`).
    Pictures = 0x86,
    /// Videos directory (`VLC_VIDEOS_DIR`).
    Videos = 0x87,
    /// Snapshots directory (`VLC_SNAPSHOTS_DIR`).
    Snapshots = 0x88,
}

/// C-style type alias for `vlc_userdir_t`.
#[allow(non_camel_case_types)]
pub type vlc_userdir_t = VlcUserDir;

impl VlcUserDir {
    /// Returns all defined `VlcUserDir` variants in upstream declaration order.
    pub const ALL: [Self; 13] = [
        Self::Home,
        Self::Config,
        Self::UserData,
        Self::Cache,
        Self::Desktop,
        Self::Download,
        Self::Templates,
        Self::PublicShare,
        Self::Documents,
        Self::Music,
        Self::Pictures,
        Self::Videos,
        Self::Snapshots,
    ];

    /// Returns the upstream C enum identifier name.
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

impl TryFrom<u32> for VlcUserDir {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0x00 => Ok(Self::Home),
            0x01 => Ok(Self::Config),
            0x02 => Ok(Self::UserData),
            0x03 => Ok(Self::Cache),
            0x80 => Ok(Self::Desktop),
            0x81 => Ok(Self::Download),
            0x82 => Ok(Self::Templates),
            0x83 => Ok(Self::PublicShare),
            0x84 => Ok(Self::Documents),
            0x85 => Ok(Self::Music),
            0x86 => Ok(Self::Pictures),
            0x87 => Ok(Self::Videos),
            0x88 => Ok(Self::Snapshots),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_userdir_t value: 0x{value:02x}"
            ))),
        }
    }
}

impl fmt::Display for VlcUserDir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_c_name())
    }
}

/// Decodes a UTF-16 (optionally NUL-terminated) WinRT `HSTRING` / `PCWSTR` buffer
/// into a UTF-8 `String`, mirroring VLC's `FromWide`.
pub fn from_wide(wide: &[u16]) -> VlcResult<String> {
    let len = wide.iter().position(|&ch| ch == 0).unwrap_or(wide.len());
    String::from_utf16(&wide[..len])
        .map_err(|err| VlcError::InvalidArg(format!("invalid UTF-16 string: {err}")))
}

/// Encodes a UTF-8 string slice into a NUL-terminated UTF-16 buffer matching a
/// WinRT `HSTRING_HEADER` / `PCWSTR` representation.
pub fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Abstraction over WinRT `Windows.Storage.IStorageItem`.
pub trait StorageItem {
    /// Returns the raw UTF-16 path buffer (`IStorageItem::get_Path` +
    /// `WindowsGetStringRawBuffer`).
    fn path_wide(&self) -> VlcResult<&[u16]>;
}

/// Abstraction over WinRT `Windows.Storage.IStorageFolder`.
pub trait StorageFolder {
    /// Queries the `IStorageItem` interface (`IStorageFolder::QueryInterface`
    /// with `IID_IStorageItem`).
    fn query_storage_item(&self) -> VlcResult<&dyn StorageItem>;
}

/// Concrete `IStorageFolder` / `IStorageItem` value backed by a NUL-terminated
/// UTF-16 path buffer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UapStorageFolder {
    path_utf16: Vec<u16>,
    supports_storage_item: bool,
    has_path: bool,
}

impl UapStorageFolder {
    /// Creates a valid storage folder for the given path.
    pub fn new(path: impl AsRef<str>) -> Self {
        Self {
            path_utf16: to_wide(path.as_ref()),
            supports_storage_item: true,
            has_path: true,
        }
    }

    /// Creates a storage folder from a raw UTF-16 slice (useful for testing
    /// malformed surrogate handling in `from_wide`).
    pub fn from_raw_wide(path_utf16: Vec<u16>) -> Self {
        Self {
            path_utf16,
            supports_storage_item: true,
            has_path: true,
        }
    }

    /// Returns a copy with `IStorageItem` interface availability configured.
    pub fn with_storage_item_support(mut self, supported: bool) -> Self {
        self.supports_storage_item = supported;
        self
    }

    /// Returns a copy with `IStorageItem::get_Path` availability configured.
    pub fn with_path_available(mut self, available: bool) -> Self {
        self.has_path = available;
        self
    }
}

impl StorageItem for UapStorageFolder {
    fn path_wide(&self) -> VlcResult<&[u16]> {
        if !self.has_path {
            return Err(VlcError::NotFound(
                "IStorageItem::get_Path failed".to_owned(),
            ));
        }
        Ok(&self.path_utf16)
    }
}

impl StorageFolder for UapStorageFolder {
    fn query_storage_item(&self) -> VlcResult<&dyn StorageItem> {
        if !self.supports_storage_item {
            return Err(VlcError::Unsupported(format!(
                "QueryInterface({IID_ISTORAGE_ITEM}) failed"
            )));
        }
        Ok(self)
    }
}

/// Abstraction over WinRT `Windows.Storage.IKnownFoldersStatics`.
pub trait KnownFoldersStatics {
    /// `IKnownFoldersStatics::get_DocumentsLibrary`.
    fn documents_library(&self) -> VlcResult<UapStorageFolder>;
    /// `IKnownFoldersStatics::get_MusicLibrary`.
    fn music_library(&self) -> VlcResult<UapStorageFolder>;
    /// `IKnownFoldersStatics::get_PicturesLibrary`.
    fn pictures_library(&self) -> VlcResult<UapStorageFolder>;
    /// `IKnownFoldersStatics::get_VideosLibrary`.
    fn videos_library(&self) -> VlcResult<UapStorageFolder>;
}

/// Abstraction over WinRT `Windows.Storage.IApplicationData2`.
pub trait ApplicationData2 {
    /// `IApplicationData2::get_LocalCacheFolder`.
    fn local_cache_folder(&self) -> VlcResult<UapStorageFolder>;
}

/// Abstraction over WinRT `Windows.Storage.IApplicationData`.
pub trait ApplicationData {
    /// `IApplicationData::get_LocalFolder`.
    fn local_folder(&self) -> VlcResult<UapStorageFolder>;
    /// `IApplicationData::QueryInterface(&IID_IApplicationData2, ...)`.
    fn query_application_data2(&self) -> VlcResult<&dyn ApplicationData2>;
}

/// Abstraction over WinRT `Windows.Storage.IApplicationDataStatics`.
pub trait ApplicationDataStatics {
    /// `IApplicationDataStatics::get_Current`.
    fn current(&self) -> VlcResult<&dyn ApplicationData>;
}

/// Abstraction over `RoGetActivationFactory` for UAP storage classes.
pub trait UapActivationFactory {
    /// Activates `Windows.Storage.KnownFolders` (`IID_IKnownFoldersStatics`).
    fn known_folders_statics(&self) -> VlcResult<&dyn KnownFoldersStatics>;
    /// Activates `Windows.Storage.ApplicationData` (`IID_IApplicationDataStatics`).
    fn application_data_statics(&self) -> VlcResult<&dyn ApplicationDataStatics>;
}

/// Static/in-memory UAP storage environment implementing the WinRT contracts.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct StaticUapEnvironment {
    pub documents_library: Option<UapStorageFolder>,
    pub music_library: Option<UapStorageFolder>,
    pub pictures_library: Option<UapStorageFolder>,
    pub videos_library: Option<UapStorageFolder>,
    pub local_folder: Option<UapStorageFolder>,
    pub local_cache_folder: Option<UapStorageFolder>,
    pub known_folders_available: bool,
    pub application_data_available: bool,
    pub application_data2_available: bool,
}

impl StaticUapEnvironment {
    /// Creates an environment with all WinRT factories enabled and concrete paths.
    pub fn with_paths(
        documents: impl AsRef<str>,
        music: impl AsRef<str>,
        pictures: impl AsRef<str>,
        videos: impl AsRef<str>,
        local_folder: impl AsRef<str>,
        local_cache_folder: impl AsRef<str>,
    ) -> Self {
        Self {
            documents_library: Some(UapStorageFolder::new(documents)),
            music_library: Some(UapStorageFolder::new(music)),
            pictures_library: Some(UapStorageFolder::new(pictures)),
            videos_library: Some(UapStorageFolder::new(videos)),
            local_folder: Some(UapStorageFolder::new(local_folder)),
            local_cache_folder: Some(UapStorageFolder::new(local_cache_folder)),
            known_folders_available: true,
            application_data_available: true,
            application_data2_available: true,
        }
    }
}

impl KnownFoldersStatics for StaticUapEnvironment {
    fn documents_library(&self) -> VlcResult<UapStorageFolder> {
        self.documents_library
            .clone()
            .ok_or_else(|| VlcError::NotFound("KnownFolders.DocumentsLibrary unavailable".to_owned()))
    }

    fn music_library(&self) -> VlcResult<UapStorageFolder> {
        self.music_library
            .clone()
            .ok_or_else(|| VlcError::NotFound("KnownFolders.MusicLibrary unavailable".to_owned()))
    }

    fn pictures_library(&self) -> VlcResult<UapStorageFolder> {
        self.pictures_library
            .clone()
            .ok_or_else(|| VlcError::NotFound("KnownFolders.PicturesLibrary unavailable".to_owned()))
    }

    fn videos_library(&self) -> VlcResult<UapStorageFolder> {
        self.videos_library
            .clone()
            .ok_or_else(|| VlcError::NotFound("KnownFolders.VideosLibrary unavailable".to_owned()))
    }
}

impl ApplicationData2 for StaticUapEnvironment {
    fn local_cache_folder(&self) -> VlcResult<UapStorageFolder> {
        self.local_cache_folder.clone().ok_or_else(|| {
            VlcError::NotFound("ApplicationData.LocalCacheFolder unavailable".to_owned())
        })
    }
}

impl ApplicationData for StaticUapEnvironment {
    fn local_folder(&self) -> VlcResult<UapStorageFolder> {
        self.local_folder
            .clone()
            .ok_or_else(|| VlcError::NotFound("ApplicationData.LocalFolder unavailable".to_owned()))
    }

    fn query_application_data2(&self) -> VlcResult<&dyn ApplicationData2> {
        if !self.application_data2_available {
            return Err(VlcError::Unsupported(format!(
                "QueryInterface({IID_IAPPLICATION_DATA2}) failed"
            )));
        }
        Ok(self)
    }
}

impl ApplicationDataStatics for StaticUapEnvironment {
    fn current(&self) -> VlcResult<&dyn ApplicationData> {
        Ok(self)
    }
}

impl UapActivationFactory for StaticUapEnvironment {
    fn known_folders_statics(&self) -> VlcResult<&dyn KnownFoldersStatics> {
        if !self.known_folders_available {
            return Err(VlcError::Unsupported(format!(
                "RoGetActivationFactory({KNOWN_FOLDERS_CLASS}, {IID_IKNOWN_FOLDERS_STATICS}) failed"
            )));
        }
        Ok(self)
    }

    fn application_data_statics(&self) -> VlcResult<&dyn ApplicationDataStatics> {
        if !self.application_data_available {
            return Err(VlcError::Unsupported(format!(
                "RoGetActivationFactory({APPLICATION_DATA_CLASS}, {IID_IAPPLICATION_DATA_STATICS}) failed"
            )));
        }
        Ok(self)
    }
}

/// Environment-variable-backed UAP storage resolver used when no WinRT activation
/// factory is supplied explicitly.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EnvUapEnvironment {
    inner: StaticUapEnvironment,
}

impl EnvUapEnvironment {
    /// Builds a UAP folder resolver from the current process environment.
    pub fn from_env() -> Self {
        Self::from_lookup(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
    }

    /// Builds a UAP folder resolver using a custom variable lookup function.
    pub fn from_lookup<F>(mut get_var: F) -> Self
    where
        F: FnMut(&str) -> Option<String>,
    {
        let home = get_var("USERPROFILE").or_else(|| get_var("HOME"));
        let local_app_data = get_var("LOCALAPPDATA")
            .or_else(|| home.as_ref().map(|h| format!("{h}\\AppData\\Local")));

        let documents = get_var("VLC_UAP_DOCUMENTS_DIR")
            .or_else(|| home.as_ref().map(|h| format!("{h}\\Documents")));
        let music = get_var("VLC_UAP_MUSIC_DIR")
            .or_else(|| home.as_ref().map(|h| format!("{h}\\Music")));
        let pictures = get_var("VLC_UAP_PICTURES_DIR")
            .or_else(|| home.as_ref().map(|h| format!("{h}\\Pictures")));
        let videos = get_var("VLC_UAP_VIDEOS_DIR")
            .or_else(|| home.as_ref().map(|h| format!("{h}\\Videos")));
        let local_folder = get_var("VLC_UAP_LOCAL_FOLDER")
            .or_else(|| local_app_data.as_ref().map(|l| format!("{l}\\LocalState")));
        let local_cache_folder = get_var("VLC_UAP_LOCAL_CACHE_FOLDER")
            .or_else(|| local_app_data.as_ref().map(|l| format!("{l}\\LocalCache")));

        let known_folders_available =
            documents.is_some() || music.is_some() || pictures.is_some() || videos.is_some();
        let application_data_available =
            local_folder.is_some() || local_cache_folder.is_some();

        Self {
            inner: StaticUapEnvironment {
                documents_library: documents.map(UapStorageFolder::new),
                music_library: music.map(UapStorageFolder::new),
                pictures_library: pictures.map(UapStorageFolder::new),
                videos_library: videos.map(UapStorageFolder::new),
                local_folder: local_folder.map(UapStorageFolder::new),
                local_cache_folder: local_cache_folder.map(UapStorageFolder::new),
                known_folders_available,
                application_data_available,
                application_data2_available: application_data_available,
            },
        }
    }

    /// Returns a reference to the underlying `StaticUapEnvironment`.
    pub fn as_static(&self) -> &StaticUapEnvironment {
        &self.inner
    }
}

impl UapActivationFactory for EnvUapEnvironment {
    fn known_folders_statics(&self) -> VlcResult<&dyn KnownFoldersStatics> {
        self.inner.known_folders_statics()
    }

    fn application_data_statics(&self) -> VlcResult<&dyn ApplicationDataStatics> {
        self.inner.application_data_statics()
    }
}

/// Port of `GetFolderName(IStorageFolder *folder)` from `src/win32/dirs-uap.c`.
///
/// Queries `IStorageItem` from `folder`, reads its UTF-16 path string, and
/// converts it to UTF-8 via `from_wide`.
pub fn get_folder_name(folder: &dyn StorageFolder) -> VlcResult<String> {
    let item = folder.query_storage_item()?;
    let wide = item.path_wide()?;
    from_wide(wide)
}

/// C-name alias for [`get_folder_name`].
#[allow(non_snake_case)]
pub fn GetFolderName(folder: &dyn StorageFolder) -> VlcResult<String> {
    get_folder_name(folder)
}

/// Port of `config_GetShellDir(vlc_userdir_t csidl)` from `src/win32/dirs-uap.c`.
///
/// Activates `Windows.Storage.KnownFolders` and resolves the folder for
/// `VlcUserDir::Home` (DocumentsLibrary), `Music`, `Pictures`, or `Videos`.
/// Any other `VlcUserDir` value corresponds to `vlc_assert_unreachable()` in C
/// and returns `Err(VlcError::InvalidArg(...))`.
pub fn config_get_shell_dir(
    factory: &dyn UapActivationFactory,
    csidl: VlcUserDir,
) -> VlcResult<String> {
    let known_folders = factory.known_folders_statics()?;
    let folder = match csidl {
        VlcUserDir::Home => known_folders.documents_library()?,
        VlcUserDir::Music => known_folders.music_library()?,
        VlcUserDir::Pictures => known_folders.pictures_library()?,
        VlcUserDir::Videos => known_folders.videos_library()?,
        other => {
            return Err(VlcError::InvalidArg(format!(
                "unsupported csidl for config_GetShellDir: {other}"
            )));
        }
    };
    get_folder_name(&folder)
}

/// C-name alias for [`config_get_shell_dir`].
#[allow(non_snake_case)]
pub fn config_GetShellDir(
    factory: &dyn UapActivationFactory,
    csidl: vlc_userdir_t,
) -> VlcResult<String> {
    config_get_shell_dir(factory, csidl)
}

/// Port of `config_GetAppDir(void)` from `src/win32/dirs-uap.c`.
///
/// Activates `Windows.Storage.ApplicationData`, reads `Current.LocalFolder`,
/// and appends `"\\vlc"` (mirroring `asprintf(&psz_dir, "%s\\vlc", psz_parent)`).
pub fn config_get_app_dir(factory: &dyn UapActivationFactory) -> VlcResult<String> {
    let app_data_statics = factory.application_data_statics()?;
    let app_data = app_data_statics.current()?;
    let folder = app_data.local_folder()?;
    let parent = get_folder_name(&folder)?;
    Ok(format!("{parent}\\{VLC_APP_SUBDIR}"))
}

/// C-name alias for [`config_get_app_dir`].
#[allow(non_snake_case)]
pub fn config_GetAppDir(factory: &dyn UapActivationFactory) -> VlcResult<String> {
    config_get_app_dir(factory)
}

/// Port of `config_GetCacheDir(void)` from `src/win32/dirs-uap.c`.
///
/// Activates `Windows.Storage.ApplicationData`, queries `IApplicationData2`
/// on `Current`, and resolves `LocalCacheFolder`.
pub fn config_get_cache_dir(factory: &dyn UapActivationFactory) -> VlcResult<String> {
    let app_data_statics = factory.application_data_statics()?;
    let app_data = app_data_statics.current()?;
    let app_data2 = app_data.query_application_data2()?;
    let folder = app_data2.local_cache_folder()?;
    get_folder_name(&folder)
}

/// C-name alias for [`config_get_cache_dir`].
#[allow(non_snake_case)]
pub fn config_GetCacheDir(factory: &dyn UapActivationFactory) -> VlcResult<String> {
    config_get_cache_dir(factory)
}

/// Port of `platform_GetUserDir(vlc_userdir_t type)` returning a `VlcResult<String>`.
pub fn platform_get_user_dir_checked(
    factory: &dyn UapActivationFactory,
    dir_type: VlcUserDir,
) -> VlcResult<String> {
    match dir_type {
        VlcUserDir::Home
        | VlcUserDir::Desktop
        | VlcUserDir::Download
        | VlcUserDir::Templates
        | VlcUserDir::PublicShare
        | VlcUserDir::Documents => config_get_shell_dir(factory, VlcUserDir::Home),
        VlcUserDir::Config | VlcUserDir::UserData => config_get_app_dir(factory),
        VlcUserDir::Cache => config_get_cache_dir(factory),
        VlcUserDir::Music => config_get_shell_dir(factory, VlcUserDir::Music),
        VlcUserDir::Snapshots | VlcUserDir::Pictures => {
            config_get_shell_dir(factory, VlcUserDir::Pictures)
        }
        VlcUserDir::Videos => config_get_shell_dir(factory, VlcUserDir::Videos),
    }
}

/// Port of `platform_GetUserDir(vlc_userdir_t type)` using an explicit
/// `UapActivationFactory`, returning `None` when resolution fails (matching
/// `NULL` return in C).
pub fn platform_get_user_dir_with(
    factory: &dyn UapActivationFactory,
    dir_type: VlcUserDir,
) -> Option<String> {
    platform_get_user_dir_checked(factory, dir_type).ok()
}

/// Port of `platform_GetUserDir(vlc_userdir_t type)` using the process
/// environment fallback [`EnvUapEnvironment`].
#[allow(non_snake_case)]
pub fn platform_GetUserDir(dir_type: vlc_userdir_t) -> Option<String> {
    let env = EnvUapEnvironment::from_env();
    platform_get_user_dir_with(&env, dir_type)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn sample_uap_env() -> StaticUapEnvironment {
        StaticUapEnvironment::with_paths(
            r"C:\Users\Alice\Documents",
            r"C:\Users\Alice\Music",
            r"C:\Users\Alice\Pictures",
            r"C:\Users\Alice\Videos",
            r"C:\Users\Alice\AppData\Local\Packages\VideoLAN.VLC\LocalState",
            r"C:\Users\Alice\AppData\Local\Packages\VideoLAN.VLC\LocalCache",
        )
    }

    #[test]
    fn user_dir_enum_values_and_conversion() {
        assert_eq!(VlcUserDir::Home as u32, 0x00);
        assert_eq!(VlcUserDir::Cache as u32, 0x03);
        assert_eq!(VlcUserDir::Desktop as u32, 0x80);
        assert_eq!(VlcUserDir::Snapshots as u32, 0x88);

        for dir in VlcUserDir::ALL {
            let raw = dir as u32;
            assert_eq!(VlcUserDir::try_from(raw), Ok(dir));
        }
        assert!(matches!(
            VlcUserDir::try_from(0x7f),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn platform_get_user_dir_routing_matches_uap_c() {
        let env = sample_uap_env();

        for dir in [
            VlcUserDir::Home,
            VlcUserDir::Desktop,
            VlcUserDir::Download,
            VlcUserDir::Templates,
            VlcUserDir::PublicShare,
            VlcUserDir::Documents,
        ] {
            assert_eq!(
                platform_get_user_dir_with(&env, dir).as_deref(),
                Some(r"C:\Users\Alice\Documents")
            );
        }

        assert_eq!(
            platform_get_user_dir_with(&env, VlcUserDir::Config).as_deref(),
            Some(r"C:\Users\Alice\AppData\Local\Packages\VideoLAN.VLC\LocalState\vlc")
        );
        assert_eq!(
            platform_get_user_dir_with(&env, VlcUserDir::UserData).as_deref(),
            Some(r"C:\Users\Alice\AppData\Local\Packages\VideoLAN.VLC\LocalState\vlc")
        );
        assert_eq!(
            platform_get_user_dir_with(&env, VlcUserDir::Cache).as_deref(),
            Some(r"C:\Users\Alice\AppData\Local\Packages\VideoLAN.VLC\LocalCache")
        );
        assert_eq!(
            platform_get_user_dir_with(&env, VlcUserDir::Music).as_deref(),
            Some(r"C:\Users\Alice\Music")
        );
        assert_eq!(
            platform_get_user_dir_with(&env, VlcUserDir::Pictures).as_deref(),
            Some(r"C:\Users\Alice\Pictures")
        );
        assert_eq!(
            platform_get_user_dir_with(&env, VlcUserDir::Snapshots).as_deref(),
            Some(r"C:\Users\Alice\Pictures")
        );
        assert_eq!(
            platform_get_user_dir_with(&env, VlcUserDir::Videos).as_deref(),
            Some(r"C:\Users\Alice\Videos")
        );
    }

    #[test]
    fn wide_string_and_interface_failure_handling() {
        let wide = to_wide(r"C:\Media\Vídeos");
        assert_eq!(wide.last().copied(), Some(0));
        assert_eq!(from_wide(&wide).as_deref(), Ok(r"C:\Media\Vídeos"));

        // Unpaired UTF-16 surrogate triggers an error.
        let invalid_wide = vec![0xD800, 0];
        assert!(matches!(
            from_wide(&invalid_wide),
            Err(VlcError::InvalidArg(_))
        ));

        // Missing IStorageItem interface causes GetFolderName to fail cleanly.
        let no_item = UapStorageFolder::new(r"C:\Test").with_storage_item_support(false);
        assert!(matches!(
            get_folder_name(&no_item),
            Err(VlcError::Unsupported(_))
        ));

        // Missing IApplicationData2 causes config_GetCacheDir to fail cleanly.
        let mut env = sample_uap_env();
        env.application_data2_available = false;
        assert!(matches!(
            config_get_cache_dir(&env),
            Err(VlcError::Unsupported(_))
        ));
        assert_eq!(platform_get_user_dir_with(&env, VlcUserDir::Cache), None);

        // Passing non-shell enum directly to config_GetShellDir is rejected.
        assert!(matches!(
            config_get_shell_dir(&env, VlcUserDir::Cache),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn env_uap_environment_fallback() {
        let vars = HashMap::from([
            ("USERPROFILE", r"C:\Users\Bob"),
            ("LOCALAPPDATA", r"C:\Users\Bob\AppData\Local"),
        ]);
        let env = EnvUapEnvironment::from_lookup(|k| vars.get(k).map(|v| (*v).to_owned()));

        assert_eq!(
            platform_get_user_dir_with(&env, VlcUserDir::Documents).as_deref(),
            Some(r"C:\Users\Bob\Documents")
        );
        assert_eq!(
            platform_get_user_dir_with(&env, VlcUserDir::Config).as_deref(),
            Some(r"C:\Users\Bob\AppData\Local\LocalState\vlc")
        );
        assert_eq!(
            platform_get_user_dir_with(&env, VlcUserDir::Cache).as_deref(),
            Some(r"C:\Users\Bob\AppData\Local\LocalCache")
        );
    }
}
