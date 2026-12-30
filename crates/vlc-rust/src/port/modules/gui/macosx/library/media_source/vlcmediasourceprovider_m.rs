//! Pure-Rust port of `modules/gui/macosx/library/media-source/VLCMediaSourceProvider.m`.
//!
//! Upstream file: `modules/gui/macosx/library/media-source/VLCMediaSourceProvider.m`
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later), with media-source core interfaces under LGPL-2.1-or-later.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Sane default initial capacity used by `VLCMediaSourceProvider` when building result lists.
pub const DEFAULT_MEDIA_SOURCE_CAPACITY: usize = 32;

/// Upstream description string for the local devices media source (`VLCMediaSource.m`).
pub const LOCAL_DEVICES_DESCRIPTION: &str = "My Machine";

/// Upstream description string for the user folders media source (`VLCMediaSource.m`).
pub const MY_FOLDERS_DESCRIPTION: &str = "My Folders";

/// Service discovery categories matching `enum services_discovery_category_e`
/// in `include/vlc_services_discovery.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum ServicesDiscoveryCategory {
    /// Devices, like portable music players (`SD_CAT_DEVICES = 1`).
    Devices = 1,
    /// LAN/WAN services, like UPnP or SAP (`SD_CAT_LAN = 2`).
    Lan = 2,
    /// Internet or website channels services (`SD_CAT_INTERNET = 3`).
    Internet = 3,
    /// Computer services, like Discs or Apps (`SD_CAT_MYCOMPUTER = 4`).
    MyComputer = 4,
}

impl ServicesDiscoveryCategory {
    /// Returns the raw C enum integer value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns a human-readable label for the category.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Devices => "Devices",
            Self::Lan => "LAN",
            Self::Internet => "Internet",
            Self::MyComputer => "My Computer",
        }
    }
}

impl TryFrom<i32> for ServicesDiscoveryCategory {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            1 => Ok(Self::Devices),
            2 => Ok(Self::Lan),
            3 => Ok(Self::Internet),
            4 => Ok(Self::MyComputer),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown services_discovery_category_e value: {value}"
            ))),
        }
    }
}

impl fmt::Display for ServicesDiscoveryCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Metadata entry describing an available media source (`struct vlc_media_source_meta`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaSourceMeta {
    pub name: String,
    pub longname: String,
    pub category: ServicesDiscoveryCategory,
}

impl MediaSourceMeta {
    /// Creates a new metadata entry for a service-discovery media source.
    pub fn new(
        name: impl Into<String>,
        longname: impl Into<String>,
        category: ServicesDiscoveryCategory,
    ) -> Self {
        Self {
            name: name.into(),
            longname: longname.into(),
            category,
        }
    }
}

/// Handle representing a VLC preparser instance (`vlc_preparser_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaPreparser {
    pub id: u64,
    pub name: String,
}

impl MediaPreparser {
    /// Creates a preparser handle with an identifier and label.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }

    /// Returns the default network preparser handle (`getNetworkPreparser()`).
    pub fn network() -> Self {
        Self::new(1, "network")
    }
}

impl Default for MediaPreparser {
    fn default() -> Self {
        Self::network()
    }
}

/// Core media source descriptor (`vlc_media_source_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaSourceRecord {
    pub name: String,
    pub description: String,
    pub meta: VlcMeta,
}

impl MediaSourceRecord {
    /// Creates a new core media source record.
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        let name = name.into();
        let description = description.into();
        let mut meta = VlcMeta::new();
        meta.set("name", name.clone());
        meta.set("description", description.clone());
        Self {
            name,
            description,
            meta,
        }
    }
}

/// Origin kind of a `VlcMediaSource` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaSourceKind {
    /// Backed by a core `vlc_media_source_t` discovered by `vlc_media_source_provider_t`.
    ServiceDiscovery,
    /// Custom `VLCLocalMediaSource` entry for user folders (`My Folders`).
    LocalMyFolders,
    /// Custom `VLCLocalMediaSource` entry for the local machine (`My Machine`).
    LocalDevices,
}

/// Pure-Rust representation of `VLCMediaSource` / `VLCLocalMediaSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaSource {
    pub kind: MediaSourceKind,
    pub name: String,
    pub description: String,
    pub category: ServicesDiscoveryCategory,
    pub preparser: Option<MediaPreparser>,
    pub meta: VlcMeta,
}

impl VlcMediaSource {
    /// Mirrors `-[VLCMediaSource initWithMediaSource:andPreparser:forCategory:]`.
    pub fn with_media_source(
        source: &MediaSourceRecord,
        preparser: Option<MediaPreparser>,
        category: ServicesDiscoveryCategory,
    ) -> Self {
        Self {
            kind: MediaSourceKind::ServiceDiscovery,
            name: source.name.clone(),
            description: source.description.clone(),
            category,
            preparser,
            meta: source.meta.clone(),
        }
    }

    /// Mirrors `-[[VLCLocalMediaSource alloc] initMyFoldersMediaSourceWithPreparser:]`.
    pub fn my_folders(preparser: Option<MediaPreparser>) -> Self {
        let mut meta = VlcMeta::new();
        meta.set("description", MY_FOLDERS_DESCRIPTION);
        Self {
            kind: MediaSourceKind::LocalMyFolders,
            name: "my_folders".to_string(),
            description: MY_FOLDERS_DESCRIPTION.to_string(),
            category: ServicesDiscoveryCategory::MyComputer,
            preparser,
            meta,
        }
    }

    /// Mirrors `-[[VLCLocalMediaSource alloc] initForLocalDevices:]`.
    pub fn local_devices(preparser: Option<MediaPreparser>) -> Self {
        let mut meta = VlcMeta::new();
        meta.set("description", LOCAL_DEVICES_DESCRIPTION);
        Self {
            kind: MediaSourceKind::LocalDevices,
            name: "local_devices".to_string(),
            description: LOCAL_DEVICES_DESCRIPTION.to_string(),
            category: ServicesDiscoveryCategory::MyComputer,
            preparser,
            meta,
        }
    }
}

/// Abstraction over `vlc_media_source_provider_t`.
pub trait MediaSourceBackend {
    /// Lists metadata entries for `category` (`vlc_media_source_provider_List`).
    fn list(&self, category: ServicesDiscoveryCategory) -> Vec<MediaSourceMeta>;

    /// Opens or retrieves a media source by `name` (`vlc_media_source_provider_GetMediaSource`).
    ///
    /// Returning `None` mirrors `NULL` in C, causing the provider loop to skip the entry.
    fn get_media_source(&self, name: &str) -> Option<MediaSourceRecord>;
}

/// In-memory `vlc_media_source_provider_t` registry for deterministic use and testing.
#[derive(Debug, Default, Clone)]
pub struct MediaSourceRegistry {
    metas: Vec<MediaSourceMeta>,
    sources: HashMap<String, MediaSourceRecord>,
}

impl MediaSourceRegistry {
    /// Creates an empty media source registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers metadata for a discoverable media source without binding an active record.
    pub fn register_meta(&mut self, meta: MediaSourceMeta) {
        self.metas.push(meta);
    }

    /// Registers both metadata and an active `MediaSourceRecord` (using `longname` as description).
    pub fn register_source(&mut self, meta: MediaSourceMeta) {
        let record = MediaSourceRecord::new(meta.name.clone(), meta.longname.clone());
        self.sources.insert(meta.name.clone(), record);
        self.metas.push(meta);
    }

    /// Registers metadata alongside a custom `MediaSourceRecord`.
    pub fn register_custom_source(&mut self, meta: MediaSourceMeta, record: MediaSourceRecord) {
        self.sources.insert(meta.name.clone(), record);
        self.metas.push(meta);
    }
}

impl MediaSourceBackend for MediaSourceRegistry {
    fn list(&self, category: ServicesDiscoveryCategory) -> Vec<MediaSourceMeta> {
        self.metas
            .iter()
            .filter(|meta| meta.category == category)
            .cloned()
            .collect()
    }

    fn get_media_source(&self, name: &str) -> Option<MediaSourceRecord> {
        self.sources.get(name).cloned()
    }
}

/// Execution context supplying `getNetworkPreparser()` and `vlc_media_source_provider_Get()`.
pub struct MediaSourceContext<'a> {
    preparser: Option<MediaPreparser>,
    provider: Option<&'a dyn MediaSourceBackend>,
}

impl<'a> MediaSourceContext<'a> {
    /// Creates a new context with an optional network preparser and media source provider.
    pub fn new(
        preparser: Option<MediaPreparser>,
        provider: Option<&'a dyn MediaSourceBackend>,
    ) -> Self {
        Self {
            preparser,
            provider,
        }
    }

    /// Returns the configured preparser (`getNetworkPreparser()`).
    pub fn network_preparser(&self) -> Option<&MediaPreparser> {
        self.preparser.as_ref()
    }

    /// Returns the configured media source provider (`vlc_media_source_provider_Get`).
    pub fn provider(&self) -> Option<&'a dyn MediaSourceBackend> {
        self.provider
    }
}

/// Appends all available media sources in `category` to `output`.
///
/// Direct port of `getMediaSourcesForCategory` in `VLCMediaSourceProvider.m`.
pub fn get_media_sources_for_category(
    output: &mut Vec<VlcMediaSource>,
    preparser: Option<&MediaPreparser>,
    provider: &dyn MediaSourceBackend,
    category: ServicesDiscoveryCategory,
) {
    let source_meta_list = provider.list(category);
    for source_meta_item in &source_meta_list {
        let Some(media_source_record) = provider.get_media_source(&source_meta_item.name) else {
            continue;
        };

        let media_source = VlcMediaSource::with_media_source(
            &media_source_record,
            preparser.cloned(),
            category,
        );
        output.push(media_source);
    }
}

/// Pure-Rust port of `@implementation VLCMediaSourceProvider`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcMediaSourceProvider;

impl VlcMediaSourceProvider {
    /// Mirrors `+[VLCMediaSourceProvider listOfMediaSourcesForCategory:]`.
    pub fn list_of_media_sources_for_category(
        ctx: &MediaSourceContext<'_>,
        category: ServicesDiscoveryCategory,
    ) -> Vec<VlcMediaSource> {
        let Some(source_provider) = ctx.provider() else {
            return Vec::new();
        };

        let mut sources = Vec::with_capacity(DEFAULT_MEDIA_SOURCE_CAPACITY);
        get_media_sources_for_category(
            &mut sources,
            ctx.network_preparser(),
            source_provider,
            category,
        );
        sources
    }

    /// Mirrors `+[VLCMediaSourceProvider listOfLocalMediaSources]`.
    ///
    /// Always prepends the custom `"My Folders"` and `"My Machine"` local sources,
    /// then queries `SD_CAT_MYCOMPUTER`, `SD_CAT_DEVICES`, and `SD_CAT_LAN` when a
    /// media source provider is available.
    pub fn list_of_local_media_sources(ctx: &MediaSourceContext<'_>) -> Vec<VlcMediaSource> {
        let preparser = ctx.network_preparser().cloned();
        let mut sources = Vec::with_capacity(DEFAULT_MEDIA_SOURCE_CAPACITY);

        // "My Folders" and "My Machine" entries are custom local implementations.
        sources.push(VlcMediaSource::my_folders(preparser.clone()));
        sources.push(VlcMediaSource::local_devices(preparser.clone()));

        if let Some(source_provider) = ctx.provider() {
            // Upstream notes SD_CAT_MYCOMPUTER and SD_CAT_DEVICES may currently return empty lists,
            // and queries them in order followed by SD_CAT_LAN.
            get_media_sources_for_category(
                &mut sources,
                preparser.as_ref(),
                source_provider,
                ServicesDiscoveryCategory::MyComputer,
            );
            get_media_sources_for_category(
                &mut sources,
                preparser.as_ref(),
                source_provider,
                ServicesDiscoveryCategory::Devices,
            );
            get_media_sources_for_category(
                &mut sources,
                preparser.as_ref(),
                source_provider,
                ServicesDiscoveryCategory::Lan,
            );
        }

        sources
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_conversions_and_constants() {
        assert_eq!(DEFAULT_MEDIA_SOURCE_CAPACITY, 32);
        assert_eq!(ServicesDiscoveryCategory::Devices.as_raw(), 1);
        assert_eq!(ServicesDiscoveryCategory::Lan.as_raw(), 2);
        assert_eq!(ServicesDiscoveryCategory::Internet.as_raw(), 3);
        assert_eq!(ServicesDiscoveryCategory::MyComputer.as_raw(), 4);

        assert_eq!(
            ServicesDiscoveryCategory::try_from(1),
            Ok(ServicesDiscoveryCategory::Devices)
        );
        assert_eq!(
            ServicesDiscoveryCategory::try_from(4),
            Ok(ServicesDiscoveryCategory::MyComputer)
        );
        assert!(matches!(
            ServicesDiscoveryCategory::try_from(0),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn list_for_category_returns_empty_when_provider_missing() {
        let preparser = MediaPreparser::network();
        let ctx = MediaSourceContext::new(Some(preparser), None);

        let result = VlcMediaSourceProvider::list_of_media_sources_for_category(
            &ctx,
            ServicesDiscoveryCategory::Lan,
        );
        assert!(result.is_empty());
    }

    #[test]
    fn list_for_category_skips_null_sources_and_preserves_order() {
        let mut registry = MediaSourceRegistry::new();
        registry.register_source(MediaSourceMeta::new(
            "upnp",
            "Universal Plug'n'Play",
            ServicesDiscoveryCategory::Lan,
        ));
        // Metadata only (no active record) => simulates GetMediaSource returning NULL.
        registry.register_meta(MediaSourceMeta::new(
            "broken_lan",
            "Unavailable LAN Source",
            ServicesDiscoveryCategory::Lan,
        ));
        registry.register_source(MediaSourceMeta::new(
            "sap",
            "Network streams (SAP)",
            ServicesDiscoveryCategory::Lan,
        ));
        registry.register_source(MediaSourceMeta::new(
            "podcast",
            "Podcasts",
            ServicesDiscoveryCategory::Internet,
        ));

        let preparser = MediaPreparser::network();
        let ctx = MediaSourceContext::new(Some(preparser.clone()), Some(&registry));

        let lan_sources = VlcMediaSourceProvider::list_of_media_sources_for_category(
            &ctx,
            ServicesDiscoveryCategory::Lan,
        );
        assert_eq!(lan_sources.len(), 2);
        assert_eq!(lan_sources[0].name, "upnp");
        assert_eq!(lan_sources[0].description, "Universal Plug'n'Play");
        assert_eq!(lan_sources[0].category, ServicesDiscoveryCategory::Lan);
        assert_eq!(lan_sources[0].kind, MediaSourceKind::ServiceDiscovery);
        assert_eq!(lan_sources[0].preparser, Some(preparser));
        assert_eq!(lan_sources[1].name, "sap");
    }

    #[test]
    fn list_of_local_media_sources_prepends_local_entries_and_queries_categories_in_order() {
        let preparser = MediaPreparser::network();

        // Even with no provider, "My Folders" and "My Machine" are always returned.
        let ctx_no_provider = MediaSourceContext::new(Some(preparser.clone()), None);
        let base_local = VlcMediaSourceProvider::list_of_local_media_sources(&ctx_no_provider);
        assert_eq!(base_local.len(), 2);
        assert_eq!(base_local[0].kind, MediaSourceKind::LocalMyFolders);
        assert_eq!(base_local[0].description, MY_FOLDERS_DESCRIPTION);
        assert_eq!(base_local[0].category, ServicesDiscoveryCategory::MyComputer);
        assert_eq!(base_local[1].kind, MediaSourceKind::LocalDevices);
        assert_eq!(base_local[1].description, LOCAL_DEVICES_DESCRIPTION);
        assert_eq!(base_local[1].category, ServicesDiscoveryCategory::MyComputer);

        // With a provider, categories are appended in order: MyComputer, Devices, Lan.
        let mut registry = MediaSourceRegistry::new();
        registry.register_source(MediaSourceMeta::new(
            "smb",
            "SMB Shares",
            ServicesDiscoveryCategory::Lan,
        ));
        registry.register_source(MediaSourceMeta::new(
            "mtp",
            "MTP Devices",
            ServicesDiscoveryCategory::Devices,
        ));
        registry.register_source(MediaSourceMeta::new(
            "disc",
            "Optical Discs",
            ServicesDiscoveryCategory::MyComputer,
        ));
        registry.register_source(MediaSourceMeta::new(
            "icecast",
            "Icecast Radio",
            ServicesDiscoveryCategory::Internet,
        ));

        let ctx_with_provider = MediaSourceContext::new(Some(preparser), Some(&registry));
        let all_local = VlcMediaSourceProvider::list_of_local_media_sources(&ctx_with_provider);
        let names: Vec<&str> = all_local.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["my_folders", "local_devices", "disc", "mtp", "smb"]
        );
    }
}
