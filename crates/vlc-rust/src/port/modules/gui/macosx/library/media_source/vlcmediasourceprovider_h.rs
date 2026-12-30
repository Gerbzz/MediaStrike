//! Pure-Rust port of `modules/gui/macosx/library/media-source/VLCMediaSourceProvider.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/media-source/VLCMediaSourceProvider.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne `<fkuehne # videolan -dot- org>`
//! - License: GPL-2.0-or-later (as declared in the upstream header)
//!
//! In upstream VLC, `VLCMediaSourceProvider.h` imports `<Foundation/Foundation.h>`
//! and `<vlc_services_discovery.h>`, forward-declares `@class VLCMediaSource`,
//! and declares `@interface VLCMediaSourceProvider : NSObject` inside
//! `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` with:
//! - `@property(class, readonly) NSArray<VLCMediaSource *> *listOfLocalMediaSources;`
//! - `+ (NSArray<VLCMediaSource *> *)listOfMediaSourcesForCategory:(enum services_discovery_category_e)category;`

use std::fmt;

use crate::prelude::*;

/// Upstream Objective-C class name declared by `VLCMediaSourceProvider.h`.
pub const VLC_MEDIA_SOURCE_PROVIDER_CLASS: &str = "VLCMediaSourceProvider";

/// Upstream Objective-C superclass of `VLCMediaSourceProvider`.
pub const VLC_MEDIA_SOURCE_PROVIDER_SUPERCLASS: &str = "NSObject";

/// Forward-declared Objective-C class (`@class VLCMediaSource;`).
pub const VLC_MEDIA_SOURCE_CLASS: &str = "VLCMediaSource";

/// Mirrors `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` in the header.
pub const NONNULL_ASSUMED: bool = true;

/// Synthetic local source identifier for "My Folders".
pub const LOCAL_SOURCE_MY_FOLDERS_NAME: &str = "my-folders";

/// Synthetic local source display label for "My Folders".
pub const LOCAL_SOURCE_MY_FOLDERS_DESCRIPTION: &str = "My Folders";

/// Synthetic local source identifier for "My Machine" / local devices.
pub const LOCAL_SOURCE_MY_MACHINE_NAME: &str = "local-devices";

/// Synthetic local source display label for "My Machine" / local devices.
pub const LOCAL_SOURCE_MY_MACHINE_DESCRIPTION: &str = "My Machine";

/// Services discovery category mirroring `enum services_discovery_category_e`
/// from `<vlc_services_discovery.h>`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum ServicesDiscoveryCategory {
    /// `SD_CAT_DEVICES = 1`: Devices, like portable music players.
    Devices = 1,
    /// `SD_CAT_LAN = 2`: LAN/WAN services, like UPnP or SAP.
    Lan = 2,
    /// `SD_CAT_INTERNET = 3`: Internet or website channel services.
    Internet = 3,
    /// `SD_CAT_MYCOMPUTER = 4`: Computer services, like Discs or Apps.
    #[default]
    MyComputer = 4,
}

impl ServicesDiscoveryCategory {
    /// Categories queried in order when building `listOfLocalMediaSources`.
    pub const LOCAL_CATEGORIES: [Self; 3] = [Self::MyComputer, Self::Devices, Self::Lan];

    /// All defined `services_discovery_category_e` variants in numeric order.
    pub const ALL: [Self; 4] = [Self::Devices, Self::Lan, Self::Internet, Self::MyComputer];

    /// Converts a raw C `enum services_discovery_category_e` integer value.
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            1 => Some(Self::Devices),
            2 => Some(Self::Lan),
            3 => Some(Self::Internet),
            4 => Some(Self::MyComputer),
            _ => None,
        }
    }

    /// Returns the raw C `enum services_discovery_category_e` discriminant.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns the upstream C enumerator identifier.
    pub const fn c_name(self) -> &'static str {
        match self {
            Self::Devices => "SD_CAT_DEVICES",
            Self::Lan => "SD_CAT_LAN",
            Self::Internet => "SD_CAT_INTERNET",
            Self::MyComputer => "SD_CAT_MYCOMPUTER",
        }
    }

    /// Returns a human-readable category description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Devices => "Devices",
            Self::Lan => "Local Network",
            Self::Internet => "Internet",
            Self::MyComputer => "My Computer",
        }
    }
}

impl TryFrom<i32> for ServicesDiscoveryCategory {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_raw(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown services_discovery_category_e: {value}")))
    }
}

impl fmt::Display for ServicesDiscoveryCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}

/// Metadata entry mirroring `struct vlc_media_source_meta` returned by the
/// underlying `vlc_media_source_provider_List` lookup.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaSourceMeta {
    pub name: String,
    pub long_name: String,
    pub category: ServicesDiscoveryCategory,
}

impl MediaSourceMeta {
    /// Creates a new [`MediaSourceMeta`] record.
    pub fn new(
        name: impl Into<String>,
        long_name: impl Into<String>,
        category: ServicesDiscoveryCategory,
    ) -> Self {
        Self {
            name: name.into(),
            long_name: long_name.into(),
            category,
        }
    }
}

/// Safe pure-Rust representation of the forward-declared `@class VLCMediaSource`
/// returned by [`VlcMediaSourceProvider`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaSource {
    pub name: String,
    pub description: String,
    pub category: ServicesDiscoveryCategory,
    pub is_local_synthetic: bool,
    pub meta: VlcMeta,
}

impl MediaSource {
    /// Constructs a non-null [`MediaSource`] entry.
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        category: ServicesDiscoveryCategory,
    ) -> Self {
        let name = name.into();
        let description = description.into();
        let mut meta = VlcMeta::new();
        meta.set("name", name.clone());
        meta.set("description", description.clone());
        meta.set("category", category.c_name());
        Self {
            name,
            description,
            category,
            is_local_synthetic: false,
            meta,
        }
    }

    /// Constructs a [`MediaSource`] from a [`MediaSourceMeta`] entry.
    pub fn from_meta(source_meta: &MediaSourceMeta) -> Self {
        let description = if source_meta.long_name.is_empty() {
            source_meta.name.clone()
        } else {
            source_meta.long_name.clone()
        };
        Self::new(source_meta.name.clone(), description, source_meta.category)
    }

    /// Constructs the synthetic "My Folders" local media source.
    pub fn my_folders() -> Self {
        let mut src = Self::new(
            LOCAL_SOURCE_MY_FOLDERS_NAME,
            LOCAL_SOURCE_MY_FOLDERS_DESCRIPTION,
            ServicesDiscoveryCategory::MyComputer,
        );
        src.is_local_synthetic = true;
        src
    }

    /// Constructs the synthetic "My Machine" local-devices media source.
    pub fn local_devices() -> Self {
        let mut src = Self::new(
            LOCAL_SOURCE_MY_MACHINE_NAME,
            LOCAL_SOURCE_MY_MACHINE_DESCRIPTION,
            ServicesDiscoveryCategory::Devices,
        );
        src.is_local_synthetic = true;
        src
    }

    /// Returns the internal media source identifier.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the human-readable media source description.
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Returns the services discovery category of this media source.
    pub const fn category(&self) -> ServicesDiscoveryCategory {
        self.category
    }

    /// Returns `true` if this entry is one of the synthetic local media sources.
    pub const fn is_local_synthetic(&self) -> bool {
        self.is_local_synthetic
    }

    /// Returns the attached metadata dictionary.
    pub const fn meta(&self) -> &VlcMeta {
        &self.meta
    }
}

/// Interface contract corresponding to `@interface VLCMediaSourceProvider : NSObject`.
pub trait MediaSourceProviderContract {
    /// Mirrors `@property(class, readonly) NSArray<VLCMediaSource *> *listOfLocalMediaSources`.
    fn list_of_local_media_sources(&self) -> Vec<MediaSource>;

    /// Mirrors `+ (NSArray<VLCMediaSource *> *)listOfMediaSourcesForCategory:(enum services_discovery_category_e)category`.
    fn list_of_media_sources_for_category(
        &self,
        category: ServicesDiscoveryCategory,
    ) -> Vec<MediaSource>;
}

/// Pure-Rust provider mirroring `VLCMediaSourceProvider`.
///
/// Maintains registered services-discovery media sources and exposes the two
/// non-null list queries declared in `VLCMediaSourceProvider.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaSourceProvider {
    sources: Vec<MediaSource>,
    include_synthetic_local_sources: bool,
}

impl Default for VlcMediaSourceProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaSourceProvider {
    /// Creates an empty [`VlcMediaSourceProvider`] with standard synthetic local
    /// entries enabled for [`Self::list_of_local_media_sources`].
    pub fn new() -> Self {
        Self {
            sources: Vec::new(),
            include_synthetic_local_sources: true,
        }
    }

    /// Creates a [`VlcMediaSourceProvider`] pre-populated with the given valid sources.
    pub fn with_sources<I>(sources: I) -> Self
    where
        I: IntoIterator<Item = MediaSource>,
    {
        let mut provider = Self::new();
        for source in sources {
            let _ = provider.register_source(source);
        }
        provider
    }

    /// Controls whether [`Self::list_of_local_media_sources`] prepends the
    /// synthetic "My Folders" and "My Machine" sources.
    pub fn set_include_synthetic_local_sources(&mut self, include: bool) {
        self.include_synthetic_local_sources = include;
    }

    /// Registers or updates a [`MediaSource`] by `(name, category)` key.
    ///
    /// Rejects sources with an empty `name`.
    pub fn register_source(&mut self, source: MediaSource) -> VlcResult<()> {
        if source.name.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "media source name must not be empty".to_owned(),
            ));
        }
        if let Some(existing) = self
            .sources
            .iter_mut()
            .find(|s| s.name == source.name && s.category == source.category)
        {
            *existing = source;
        } else {
            self.sources.push(source);
        }
        Ok(())
    }

    /// Registers a media source directly from a [`MediaSourceMeta`] descriptor.
    pub fn register_meta(&mut self, source_meta: &MediaSourceMeta) -> VlcResult<()> {
        self.register_source(MediaSource::from_meta(source_meta))
    }

    /// Removes all sources matching `name` and returns whether any were removed.
    pub fn unregister_source(&mut self, name: &str) -> bool {
        let before = self.sources.len();
        self.sources.retain(|s| s.name != name);
        self.sources.len() != before
    }

    /// Clears all registered non-synthetic media sources.
    pub fn clear(&mut self) {
        self.sources.clear();
    }

    /// Returns all registered non-synthetic media sources.
    pub fn registered_sources(&self) -> &[MediaSource] {
        &self.sources
    }

    /// Class-style default local media sources list (synthetic local entries only
    /// when no external discovery backend is attached).
    pub fn default_local_media_sources() -> Vec<MediaSource> {
        Self::new().list_of_local_media_sources()
    }

    /// Mirrors `@property(class, readonly) NSArray<VLCMediaSource *> *listOfLocalMediaSources`.
    pub fn list_of_local_media_sources(&self) -> Vec<MediaSource> {
        let mut output = Vec::with_capacity(self.sources.len() + 2);
        if self.include_synthetic_local_sources {
            output.push(MediaSource::my_folders());
            output.push(MediaSource::local_devices());
        }
        for category in ServicesDiscoveryCategory::LOCAL_CATEGORIES {
            output.extend(self.list_of_media_sources_for_category(category));
        }
        output
    }

    /// Mirrors `+ (NSArray<VLCMediaSource *> *)listOfMediaSourcesForCategory:(enum services_discovery_category_e)category`.
    pub fn list_of_media_sources_for_category(
        &self,
        category: ServicesDiscoveryCategory,
    ) -> Vec<MediaSource> {
        self.sources
            .iter()
            .filter(|source| source.category == category)
            .cloned()
            .collect()
    }
}

impl MediaSourceProviderContract for VlcMediaSourceProvider {
    fn list_of_local_media_sources(&self) -> Vec<MediaSource> {
        VlcMediaSourceProvider::list_of_local_media_sources(self)
    }

    fn list_of_media_sources_for_category(
        &self,
        category: ServicesDiscoveryCategory,
    ) -> Vec<MediaSource> {
        VlcMediaSourceProvider::list_of_media_sources_for_category(self, category)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_discovery_category_discriminants_match_vlc_header() {
        assert_eq!(ServicesDiscoveryCategory::Devices.as_raw(), 1);
        assert_eq!(ServicesDiscoveryCategory::Lan.as_raw(), 2);
        assert_eq!(ServicesDiscoveryCategory::Internet.as_raw(), 3);
        assert_eq!(ServicesDiscoveryCategory::MyComputer.as_raw(), 4);

        for cat in ServicesDiscoveryCategory::ALL {
            assert_eq!(ServicesDiscoveryCategory::from_raw(cat.as_raw()), Some(cat));
            assert_eq!(ServicesDiscoveryCategory::try_from(cat.as_raw()), Ok(cat));
        }
        assert_eq!(ServicesDiscoveryCategory::from_raw(0), None);
        assert!(ServicesDiscoveryCategory::try_from(99).is_err());
    }

    #[test]
    fn list_of_media_sources_for_category_filters_registered_entries() {
        let mut provider = VlcMediaSourceProvider::new();
        provider
            .register_meta(&MediaSourceMeta::new(
                "upnp",
                "Universal Plug'n'Play",
                ServicesDiscoveryCategory::Lan,
            ))
            .expect("valid UPnP meta");
        provider
            .register_meta(&MediaSourceMeta::new(
                "podcast",
                "Podcasts",
                ServicesDiscoveryCategory::Internet,
            ))
            .expect("valid podcast meta");
        provider
            .register_meta(&MediaSourceMeta::new(
                "sap",
                "Network streams (SAP)",
                ServicesDiscoveryCategory::Lan,
            ))
            .expect("valid SAP meta");

        let lan = provider.list_of_media_sources_for_category(ServicesDiscoveryCategory::Lan);
        assert_eq!(lan.len(), 2);
        assert_eq!(lan[0].name(), "upnp");
        assert_eq!(lan[1].name(), "sap");

        let internet =
            provider.list_of_media_sources_for_category(ServicesDiscoveryCategory::Internet);
        assert_eq!(internet.len(), 1);
        assert_eq!(internet[0].description(), "Podcasts");

        let devices =
            provider.list_of_media_sources_for_category(ServicesDiscoveryCategory::Devices);
        assert!(devices.is_empty());
    }

    #[test]
    fn list_of_local_media_sources_orders_synthetic_then_local_categories() {
        let mut provider = VlcMediaSourceProvider::new();
        provider
            .register_source(MediaSource::new(
                "bonjour",
                "Bonjour Network Discovery",
                ServicesDiscoveryCategory::Lan,
            ))
            .expect("register lan");
        provider
            .register_source(MediaSource::new(
                "podcast",
                "Podcasts",
                ServicesDiscoveryCategory::Internet,
            ))
            .expect("register internet");
        provider
            .register_source(MediaSource::new(
                "mtp",
                "MTP Devices",
                ServicesDiscoveryCategory::Devices,
            ))
            .expect("register devices");
        provider
            .register_source(MediaSource::new(
                "disc",
                "Discs",
                ServicesDiscoveryCategory::MyComputer,
            ))
            .expect("register mycomputer");

        let local = provider.list_of_local_media_sources();
        let names: Vec<&str> = local.iter().map(MediaSource::name).collect();
        assert_eq!(
            names,
            vec![
                LOCAL_SOURCE_MY_FOLDERS_NAME,
                LOCAL_SOURCE_MY_MACHINE_NAME,
                "disc",
                "mtp",
                "bonjour",
            ]
        );
        assert!(local[0].is_local_synthetic());
        assert!(local[1].is_local_synthetic());
        assert!(!local[2].is_local_synthetic());
    }

    #[test]
    fn rejects_empty_source_name_and_supports_dedup_and_unregister() {
        let mut provider = VlcMediaSourceProvider::new();
        let err = provider
            .register_source(MediaSource::new(
                "   ",
                "Blank",
                ServicesDiscoveryCategory::Lan,
            ))
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        provider
            .register_source(MediaSource::new(
                "upnp",
                "UPnP Old",
                ServicesDiscoveryCategory::Lan,
            ))
            .expect("first register");
        provider
            .register_source(MediaSource::new(
                "upnp",
                "UPnP Updated",
                ServicesDiscoveryCategory::Lan,
            ))
            .expect("update existing");

        let lan = provider.list_of_media_sources_for_category(ServicesDiscoveryCategory::Lan);
        assert_eq!(lan.len(), 1);
        assert_eq!(lan[0].description(), "UPnP Updated");

        assert!(provider.unregister_source("upnp"));
        assert!(!provider.unregister_source("upnp"));
        assert!(provider.registered_sources().is_empty());
    }
}
