//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/networkdevicemodel.cpp`
//! (and its companion interface contract from `networkdevicemodel.hpp` /
//! `networkbasemodel.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/network/networkdevicemodel.cpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! This module provides a self-contained pure-Rust implementation of the Qt
//! `NetworkDeviceModel` list model, device item aggregation across multiple
//! `MediaSourceModel` providers, pattern filtering, MRL/name sorting, role data
//! lookup, playlist insertion/playback dispatch, and incremental index item
//! resolution.

#[allow(unused_imports)]
use crate::prelude::*;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Base Qt `UserRole` offset (`Qt::UserRole == 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Model data role identifiers matching `NetworkBaseModel::Role` and
/// `NetworkDeviceModel::Role`.
pub mod roles {
    use super::QT_USER_ROLE;

    pub const NETWORK_BASE_NAME: i32 = QT_USER_ROLE + 1;
    pub const NETWORK_BASE_MRL: i32 = QT_USER_ROLE + 2;
    pub const NETWORK_BASE_TYPE: i32 = QT_USER_ROLE + 3;
    pub const NETWORK_BASE_PROTOCOL: i32 = QT_USER_ROLE + 4;
    pub const NETWORK_BASE_ARTWORK: i32 = QT_USER_ROLE + 5;
    pub const NETWORK_BASE_ARTWORK_FALLBACK: i32 = QT_USER_ROLE + 6;
    pub const NETWORK_BASE_MAX: i32 = QT_USER_ROLE + 7;

    pub const NETWORK_SOURCE: i32 = NETWORK_BASE_MAX;
    pub const NETWORK_TREE: i32 = NETWORK_BASE_MAX + 1;
}

/// Qt-level mirror of `input_item_type_e` (`NetworkBaseModel::ItemType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ItemType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Card = 4,
    Stream = 5,
    Playlist = 6,
    Node = 7,
}

impl ItemType {
    /// Converts a raw `input_item_type_e` integer into `ItemType`.
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            1 => Self::File,
            2 => Self::Directory,
            3 => Self::Disc,
            4 => Self::Card,
            5 => Self::Stream,
            6 => Self::Playlist,
            7 => Self::Node,
            _ => Self::Unknown,
        }
    }

    /// Mirrors `NetworkBaseModel::artworkFallbackForType`.
    pub const fn artwork_fallback(self) -> &'static str {
        match self {
            Self::Disc => "qrc:///sd/disc.svg",
            Self::Card => "qrc:///sd/capture-card.svg",
            Self::Stream => "qrc:///sd/stream.svg",
            Self::Playlist => "qrc:///sd/playlist.svg",
            Self::Directory | Self::Node => "qrc:///sd/directory.svg",
            Self::File => "qrc:///sd/file.svg",
            Self::Unknown => "qrc:///sd/network.svg",
        }
    }
}

/// Service discovery category (`NetworkDeviceModel::SDCatType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SdCatType {
    #[default]
    Undefined = 0,
    Devices = 1,
    Lan = 2,
    Internet = 3,
    MyComputer = 4,
}

/// Sort order matching `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Sort criteria supported by `NetworkDeviceModelPrivate::getSortFunction`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortCriteria {
    #[default]
    Name,
    Mrl,
}

impl SortCriteria {
    /// Parses a QML sort criteria string (`"mrl"` -> `Mrl`, otherwise `Name`).
    pub fn from_str_name(s: &str) -> Self {
        if s == "mrl" {
            Self::Mrl
        } else {
            Self::Name
        }
    }
}

/// Pure-Rust representation of an upstream `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub name: String,
    pub uri: String,
    pub item_type: ItemType,
    pub artwork_url: Option<String>,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new `InputItem` with an explicit or derived identity hash.
    pub fn new(name: impl Into<String>, uri: impl Into<String>, item_type: ItemType) -> Self {
        let name = name.into();
        let uri = uri.into();
        let id = fnv1a_64_pair(&name, &uri);
        Self {
            id,
            name,
            uri,
            item_type,
            artwork_url: None,
            meta: VlcMeta::new(),
        }
    }

    /// Creates a new `InputItem` with an explicit stable `id` (useful when
    /// simulating distinct `input_item_t*` addresses or shared pointers).
    pub fn with_id(
        id: u64,
        name: impl Into<String>,
        uri: impl Into<String>,
        item_type: ItemType,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            uri: uri.into(),
            item_type,
            artwork_url: None,
            meta: VlcMeta::new(),
        }
    }

    /// Attaches an artwork URL (`input_item_GetArtworkURL` equivalent).
    pub fn with_artwork(mut self, artwork: impl Into<String>) -> Self {
        self.artwork_url = Some(artwork.into());
        self
    }
}

/// Reference-counted handle mirroring `SharedInputItem`.
pub type SharedInputItem = Arc<InputItem>;

/// Computes a deterministic 64-bit hash (`qHash(SharedInputItem)` equivalent).
pub fn hash_input_item(item: &SharedInputItem) -> u64 {
    item.id
}

fn fnv1a_64_pair(a: &str, b: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in a.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash ^= 0xff;
    hash = hash.wrapping_mul(0x100000001b3);
    for byte in b.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Extracts the URL scheme from an encoded MRL (`QUrl::fromEncoded(...).scheme()`).
pub fn extract_url_scheme(mrl: &str) -> String {
    if let Some(pos) = mrl.find("://") {
        let candidate = &mrl[..pos];
        if !candidate.is_empty()
            && candidate
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        {
            return candidate.to_ascii_lowercase();
        }
    }
    if let Some(pos) = mrl.find(':') {
        let candidate = &mrl[..pos];
        if !candidate.is_empty()
            && candidate.bytes().next().is_some_and(|b| b.is_ascii_alphabetic())
            && candidate
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        {
            return candidate.to_ascii_lowercase();
        }
    }
    String::new()
}

/// Case-insensitive ASCII/Unicode-lowercase comparison matching `QString::compare(..., Qt::CaseInsensitive)`.
fn cmp_case_insensitive(a: &str, b: &str) -> Ordering {
    if a.is_ascii() && b.is_ascii() {
        for (ab, bb) in a.bytes().zip(b.bytes()) {
            let ord = ab.to_ascii_lowercase().cmp(&bb.to_ascii_lowercase());
            if ord != Ordering::Equal {
                return ord;
            }
        }
        return a.len().cmp(&b.len());
    }
    a.to_lowercase().cmp(&b.to_lowercase())
}

/// Case-insensitive substring containment check matching `QString::contains(pattern, Qt::CaseInsensitive)`.
fn contains_case_insensitive(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle.is_ascii() {
        let hb = haystack.as_bytes();
        let nb = needle.as_bytes();
        if nb.len() > hb.len() {
            return false;
        }
        return hb
            .windows(nb.len())
            .any(|w| w.eq_ignore_ascii_case(nb));
    }
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

/// Represents a media source (`MediaSourceModel`) providing discovered `InputItem`s.
#[derive(Debug, Clone)]
pub struct MediaSourceModel {
    pub description: String,
    pub medias: Vec<SharedInputItem>,
}

impl MediaSourceModel {
    pub fn new(description: impl Into<String>) -> Self {
        Self {
            description: description.into(),
            medias: Vec::new(),
        }
    }

    pub fn with_medias(
        description: impl Into<String>,
        medias: Vec<SharedInputItem>,
    ) -> Self {
        Self {
            description: description.into(),
            medias,
        }
    }

    pub fn get_description(&self) -> &str {
        &self.description
    }

    pub fn get_medias(&self) -> &[SharedInputItem] {
        &self.medias
    }

    pub fn add_media(&mut self, item: SharedInputItem) {
        self.medias.push(item);
    }

    pub fn remove_media(&mut self, item: &SharedInputItem) -> bool {
        let before = self.medias.len();
        self.medias.retain(|m| !Arc::ptr_eq(m, item));
        self.medias.len() != before
    }
}

pub type SharedMediaSourceModel = Arc<MediaSourceModel>;

/// Provider of `MediaSourceModel` instances for a service-discovery category
/// and source name (`DeviceSourceProvider`).
#[derive(Debug, Clone)]
pub struct DeviceSourceProvider {
    pub sd_source: SdCatType,
    pub source_name: String,
    pub name: String,
    pub media_sources: Vec<SharedMediaSourceModel>,
    pub initialized: bool,
    pub failed: bool,
}

impl DeviceSourceProvider {
    pub fn new(sd_source: SdCatType, source_name: impl Into<String>) -> Self {
        Self {
            sd_source,
            source_name: source_name.into(),
            name: String::new(),
            media_sources: Vec::new(),
            initialized: false,
            failed: false,
        }
    }

    pub fn init(&mut self) {
        self.initialized = true;
    }

    pub fn get_media_sources(&self) -> &[SharedMediaSourceModel] {
        &self.media_sources
    }

    pub fn add_media_source(&mut self, source: SharedMediaSourceModel) {
        self.media_sources.push(source);
    }
}

/// Tree item handle returned by `roles::NETWORK_TREE` (`NetworkTreeItem`).
#[derive(Debug, Clone)]
pub struct NetworkTreeItem {
    pub source: SharedMediaSourceModel,
    pub item: SharedInputItem,
}

/// Common fields shared by network models (`NetworkBaseItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkBaseItem {
    pub name: String,
    pub main_mrl: String,
    pub protocol: String,
    pub item_type: ItemType,
    pub artwork: Option<String>,
}

/// A single source entry attached to a `NetworkDeviceItem` (`NetworkDeviceItem::Source`).
#[derive(Debug, Clone)]
pub struct NetworkDeviceSource {
    pub mrl: String,
    pub item: SharedInputItem,
    pub source: SharedMediaSourceModel,
}

/// Represents a deduplicated network device entry in `NetworkDeviceModel`.
#[derive(Debug, Clone)]
pub struct NetworkDeviceItem {
    pub base: NetworkBaseItem,
    pub id: u64,
    pub mrls: Vec<NetworkDeviceSource>,
}

impl NetworkDeviceItem {
    /// Constructs a `NetworkDeviceItem` from its initial `SharedInputItem` and
    /// `SharedMediaSourceModel`.
    pub fn new(item: SharedInputItem, source: SharedMediaSourceModel) -> Self {
        let main_mrl = item.uri.clone();
        let protocol = extract_url_scheme(&main_mrl);
        let id = hash_input_item(&item);
        let base = NetworkBaseItem {
            name: item.name.clone(),
            main_mrl: main_mrl.clone(),
            protocol,
            item_type: item.item_type,
            artwork: item.artwork_url.clone(),
        };
        let mrls = vec![NetworkDeviceSource {
            mrl: main_mrl,
            item,
            source,
        }];
        Self { base, id, mrls }
    }

    /// Mirrors `NetworkDeviceItem::sourceDesciption()`.
    pub fn source_description(&self) -> &str {
        self.mrls
            .first()
            .map(|s| s.source.get_description())
            .unwrap_or("")
    }

    /// Mirrors `NetworkDeviceItem::makeTreeItem()`.
    pub fn make_tree_item(&self) -> Option<NetworkTreeItem> {
        let src = self.mrls.first()?;
        Some(NetworkTreeItem {
            source: Arc::clone(&src.source),
            item: Arc::clone(&src.item),
        })
    }

    /// Mirrors `NetworkDeviceItem::getInputItem()`.
    pub fn get_input_item(&self) -> Option<SharedInputItem> {
        self.mrls.first().map(|s| Arc::clone(&s.item))
    }

    /// Appends an additional source reporting the same device (`addSource`).
    pub fn add_source(&mut self, item: SharedInputItem, source: SharedMediaSourceModel) {
        self.mrls.push(NetworkDeviceSource {
            mrl: item.uri.clone(),
            item,
            source,
        });
    }

    /// Removes a source matching `item`; returns `false` when no sources remain,
    /// or `true` while at least one source remains (updating `base.main_mrl`).
    pub fn remove_source(
        &mut self,
        item: &SharedInputItem,
        _source: &SharedMediaSourceModel,
    ) -> bool {
        self.mrls.retain(|src| !Arc::ptr_eq(&src.item, item));
        if let Some(first) = self.mrls.first() {
            self.base.main_mrl = first.mrl.clone();
            true
        } else {
            self.base.main_mrl.clear();
            false
        }
    }
}

/// Equality check mirroring `operator==(const NetworkDeviceItemPtr&, const NetworkDeviceItemPtr&)`.
pub fn device_items_equal(a: &NetworkDeviceItem, b: &NetworkDeviceItem) -> bool {
    a.id == b.id
        && cmp_case_insensitive(&a.base.name, &b.base.name) == Ordering::Equal
        && cmp_case_insensitive(&a.base.protocol, &b.base.protocol) == Ordering::Equal
}

/// Case-insensitive name filter matching `itemMatchPattern`.
pub fn item_match_pattern(item: &NetworkDeviceItem, pattern: &str) -> bool {
    contains_case_insensitive(&item.base.name, pattern)
}

/// Ascending MRL comparator (`ascendingMrl`).
pub fn cmp_ascending_mrl(a: &NetworkDeviceItem, b: &NetworkDeviceItem) -> Ordering {
    cmp_case_insensitive(&a.base.main_mrl, &b.base.main_mrl)
}

/// Ascending name comparator with MRL tie-breaker (`ascendingName`).
pub fn cmp_ascending_name(a: &NetworkDeviceItem, b: &NetworkDeviceItem) -> Ordering {
    match cmp_case_insensitive(&a.base.name, &b.base.name) {
        Ordering::Equal => cmp_ascending_mrl(a, b),
        ord => ord,
    }
}

/// Descending MRL comparator (`descendingMrl`).
pub fn cmp_descending_mrl(a: &NetworkDeviceItem, b: &NetworkDeviceItem) -> Ordering {
    cmp_ascending_mrl(b, a)
}

/// Descending name comparator with descending MRL tie-breaker (`descendingName`).
pub fn cmp_descending_name(a: &NetworkDeviceItem, b: &NetworkDeviceItem) -> Ordering {
    match cmp_case_insensitive(&a.base.name, &b.base.name) {
        Ordering::Equal => cmp_descending_mrl(a, b),
        ord => ord.reverse(),
    }
}

/// Playlist entry created when inserting/playing device items (`vlc::playlist::Media`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistMedia {
    pub item: SharedInputItem,
}

/// Recorded playlist operation performed by `MainPlaylistController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistAction {
    Insert {
        index: usize,
        medias: Vec<PlaylistMedia>,
        start_playing: bool,
    },
    Append {
        medias: Vec<PlaylistMedia>,
        start_playing: bool,
    },
}

/// Pure-Rust stand-in for VLC's `MainPlaylistController` used by `MainCtx`.
#[derive(Debug, Default)]
pub struct MainPlaylistController {
    pub items: Vec<PlaylistMedia>,
    pub actions: Vec<PlaylistAction>,
    pub playing_index: Option<usize>,
}

impl MainPlaylistController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `p_mainPlaylistController->insert(playlistIndex, medias, startPlaying)`.
    pub fn insert(&mut self, index: usize, medias: Vec<PlaylistMedia>, start_playing: bool) {
        let clamped = index.min(self.items.len());
        self.actions.push(PlaylistAction::Insert {
            index: clamped,
            medias: medias.clone(),
            start_playing,
        });
        for (offset, media) in medias.into_iter().enumerate() {
            self.items.insert(clamped + offset, media);
        }
        if start_playing && !self.items.is_empty() {
            self.playing_index = Some(clamped);
        }
    }

    /// Mirrors `p_mainPlaylistController->append(medias, startPlaying)`.
    pub fn append(&mut self, medias: Vec<PlaylistMedia>, start_playing: bool) {
        let start_idx = self.items.len();
        self.actions.push(PlaylistAction::Append {
            medias: medias.clone(),
            start_playing,
        });
        let added_any = !medias.is_empty();
        self.items.extend(medias);
        if start_playing && added_any {
            self.playing_index = Some(start_idx);
        }
    }
}

/// Qt interface context (`MainCtx`) holding the `MainPlaylistController`.
#[derive(Debug, Default)]
pub struct MainCtx {
    pub playlist_controller: Mutex<MainPlaylistController>,
}

impl MainCtx {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_playlist(
        &self,
        index: usize,
        medias: Vec<PlaylistMedia>,
        start_playing: bool,
    ) -> VlcResult<()> {
        let mut guard = self
            .playlist_controller
            .lock()
            .map_err(|_| VlcError::Generic("playlist controller mutex poisoned".into()))?;
        guard.insert(index, medias, start_playing);
        Ok(())
    }

    pub fn append_playlist(
        &self,
        medias: Vec<PlaylistMedia>,
        start_playing: bool,
    ) -> VlcResult<()> {
        let mut guard = self
            .playlist_controller
            .lock()
            .map_err(|_| VlcError::Generic("playlist controller mutex poisoned".into()))?;
        guard.append(medias, start_playing);
        Ok(())
    }
}

/// Variant returned by `NetworkDeviceModel::data` and `NetworkBaseModel::basedata`.
#[derive(Debug, Clone)]
pub enum NetworkData {
    Value(VlcValue),
    ItemType(ItemType),
    Tree(NetworkTreeItem),
}

/// Signals emitted by `NetworkDeviceModel` state transitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelSignal {
    CtxChanged,
    SdSourceChanged,
    SourceNameChanged,
    NameChanged,
    LoadingChanged,
    DataChanged,
    ItemsUpdated,
}

type PendingItemsCallback = Box<dyn FnOnce(&[SharedInputItem]) + Send>;

/// Pure-Rust port of `NetworkDeviceModel` and `NetworkDeviceModelPrivate`.
pub struct NetworkDeviceModel {
    ctx: Option<Arc<MainCtx>>,
    sd_source: SdCatType,
    source_name: String,
    name: String,

    sort_criteria: SortCriteria,
    sort_order: SortOrder,
    search_pattern: String,

    qml_initializing: bool,
    loading: bool,
    revision: u64,

    sources_provider: Option<DeviceSourceProvider>,
    items: Vec<Arc<NetworkDeviceItem>>,
    cached_items: Vec<Arc<NetworkDeviceItem>>,
    cache_valid: bool,
    loaded_limit: Option<usize>,

    signals: Vec<ModelSignal>,
    pending_callbacks: Vec<(Vec<usize>, PendingItemsCallback)>,
}

impl Default for NetworkDeviceModel {
    fn default() -> Self {
        Self::new()
    }
}

impl NetworkDeviceModel {
    /// Constructs an empty `NetworkDeviceModel`.
    pub fn new() -> Self {
        Self {
            ctx: None,
            sd_source: SdCatType::Undefined,
            source_name: String::new(),
            name: String::new(),
            sort_criteria: SortCriteria::Name,
            sort_order: SortOrder::Ascending,
            search_pattern: String::new(),
            qml_initializing: false,
            loading: false,
            revision: 0,
            sources_provider: None,
            items: Vec::new(),
            cached_items: Vec::new(),
            cache_valid: false,
            loaded_limit: None,
            signals: Vec::new(),
            pending_callbacks: Vec::new(),
        }
    }

    pub fn set_qml_initializing(&mut self, initializing: bool) {
        self.qml_initializing = initializing;
    }

    pub fn get_ctx(&self) -> Option<&Arc<MainCtx>> {
        self.ctx.as_ref()
    }

    pub fn set_ctx(&mut self, ctx: Option<Arc<MainCtx>>) {
        let same = match (&self.ctx, &ctx) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.ctx = ctx;
        self.initialize_model();
        self.signals.push(ModelSignal::CtxChanged);
    }

    pub fn get_sd_source(&self) -> SdCatType {
        self.sd_source
    }

    pub fn set_sd_source(&mut self, s: SdCatType) {
        if self.sd_source == s {
            return;
        }
        self.sd_source = s;
        self.initialize_model();
        self.signals.push(ModelSignal::SdSourceChanged);
    }

    pub fn get_source_name(&self) -> &str {
        &self.source_name
    }

    pub fn set_source_name(&mut self, source_name: impl Into<String>) {
        let source_name = source_name.into();
        if self.source_name == source_name {
            return;
        }
        self.source_name = source_name;
        self.initialize_model();
        self.signals.push(ModelSignal::SourceNameChanged);
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn set_sort(&mut self, criteria: SortCriteria, order: SortOrder) {
        if self.sort_criteria != criteria || self.sort_order != order {
            self.sort_criteria = criteria;
            self.sort_order = order;
            self.invalidate_cache();
        }
    }

    pub fn set_sort_criteria_name(&mut self, criteria: &str, order: SortOrder) {
        self.set_sort(SortCriteria::from_str_name(criteria), order);
    }

    pub fn set_search_pattern(&mut self, pattern: impl Into<String>) {
        let pattern = pattern.into();
        if self.search_pattern != pattern {
            self.search_pattern = pattern;
            self.invalidate_cache();
        }
    }

    /// Configures a lazy cache window (`loaded_limit`) to exercise the
    /// asynchronous `getItemsForIndexes` cache-loading path.
    pub fn set_loaded_limit(&mut self, limit: Option<usize>) {
        self.loaded_limit = limit;
    }

    /// Drains recorded model signals since the last call.
    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Returns the sort comparator matching `NetworkDeviceModelPrivate::getSortFunction`.
    pub fn sort_comparator(&self) -> fn(&NetworkDeviceItem, &NetworkDeviceItem) -> Ordering {
        match (self.sort_criteria, self.sort_order) {
            (SortCriteria::Mrl, SortOrder::Ascending) => cmp_ascending_mrl,
            (SortCriteria::Mrl, SortOrder::Descending) => cmp_descending_mrl,
            (SortCriteria::Name, SortOrder::Ascending) => cmp_ascending_name,
            (SortCriteria::Name, SortOrder::Descending) => cmp_descending_name,
        }
    }

    /// Mirrors `NetworkDeviceModelPrivate::initializeModel`.
    pub fn initialize_model(&mut self) -> bool {
        if self.qml_initializing
            || self.ctx.is_none()
            || self.sd_source == SdCatType::Undefined
            || self.source_name.is_empty()
        {
            return false;
        }

        self.items.clear();
        self.sources_provider = None;
        self.name.clear();
        self.signals.push(ModelSignal::NameChanged);

        let mut provider = DeviceSourceProvider::new(self.sd_source, self.source_name.clone());
        provider.init();
        self.sources_provider = Some(provider);

        // Service discovery does not notify preparse end.
        self.loading = false;
        self.signals.push(ModelSignal::LoadingChanged);
        self.invalidate_cache();
        true
    }

    /// Mirrors the `DeviceSourceProvider::failed` signal handler.
    pub fn on_provider_failed(&mut self) {
        if let Some(provider) = &mut self.sources_provider {
            provider.failed = true;
        }
        self.items.clear();
        self.revision += 1;
        self.invalidate_cache();
    }

    /// Mirrors the `DeviceSourceProvider::nameUpdated` signal handler.
    pub fn on_provider_name_updated(&mut self, name: impl Into<String>) {
        self.name = name.into();
        self.signals.push(ModelSignal::NameChanged);
    }

    /// Mirrors the `DeviceSourceProvider::itemsUpdated` signal handler: ingests
    /// all initial media items from the attached `DeviceSourceProvider`s sources.
    pub fn on_provider_items_updated(&mut self, sources: Vec<SharedMediaSourceModel>) {
        if let Some(provider) = &mut self.sources_provider {
            provider.media_sources = sources.clone();
        }
        for source in sources {
            for media in source.get_medias() {
                self.on_media_added_internal(&source, Arc::clone(media), false);
            }
        }
        self.revision += 1;
        self.invalidate_cache();
        self.signals.push(ModelSignal::ItemsUpdated);
    }

    /// Mirrors `NetworkDeviceModelPrivate::onMediaAdded`.
    pub fn on_media_added(&mut self, media_source: &SharedMediaSourceModel, media: SharedInputItem) {
        self.on_media_added_internal(media_source, media, true);
    }

    fn on_media_added_internal(
        &mut self,
        media_source: &SharedMediaSourceModel,
        media: SharedInputItem,
        bump_revision: bool,
    ) {
        let hash = hash_input_item(&media);
        if let Some(existing) = self.items.iter_mut().find(|item| item.id == hash) {
            Arc::make_mut(existing).add_source(media, Arc::clone(media_source));
        } else {
            self.items.push(Arc::new(NetworkDeviceItem::new(
                media,
                Arc::clone(media_source),
            )));
            if bump_revision {
                self.revision += 1;
                self.invalidate_cache();
            }
        }
    }

    /// Mirrors `NetworkDeviceModelPrivate::onMediaRemoved`.
    pub fn on_media_removed(
        &mut self,
        media_source: &SharedMediaSourceModel,
        media: &SharedInputItem,
    ) {
        let hash = hash_input_item(media);
        let Some(pos) = self.items.iter().position(|item| item.id == hash) else {
            return;
        };

        let still_has_sources =
            Arc::make_mut(&mut self.items[pos]).remove_source(media, media_source);
        if !still_has_sources {
            self.items.remove(pos);
        }

        self.revision += 1;
        self.invalidate_cache();
    }

    /// Mirrors `NetworkDeviceModelPrivate::getModelData(pattern)`.
    pub fn get_model_data(&self, pattern: &str) -> Vec<Arc<NetworkDeviceItem>> {
        if pattern.is_empty() {
            self.items.clone()
        } else {
            self.items
                .iter()
                .filter(|item| item_match_pattern(item, pattern))
                .cloned()
                .collect()
        }
    }

    fn ensure_cache(&mut self) {
        if self.cache_valid {
            return;
        }
        let mut filtered = self.get_model_data(&self.search_pattern);
        let cmp = self.sort_comparator();
        filtered.sort_by(|a, b| cmp(a, b));
        self.cached_items = filtered;
        self.cache_valid = true;
    }

    fn invalidate_cache(&mut self) {
        self.cache_valid = false;
        self.cached_items.clear();
        self.signals.push(ModelSignal::DataChanged);
    }

    /// Total number of items matching the current filter (`getMaximumCount`).
    pub fn get_maximum_count(&mut self) -> usize {
        self.ensure_cache();
        self.cached_items.len()
    }

    /// Number of currently loaded items in the cache window (`getLoadedCount`).
    pub fn get_loaded_count(&mut self) -> usize {
        self.ensure_cache();
        match self.loaded_limit {
            Some(limit) => limit.min(self.cached_items.len()),
            None => self.cached_items.len(),
        }
    }

    /// Mirrors `NetworkDeviceModelPrivate::getItemForRow`.
    pub fn get_item_for_row(&mut self, row: usize) -> Option<&NetworkDeviceItem> {
        self.ensure_cache();
        let loaded = self.get_loaded_count();
        if row >= loaded {
            return None;
        }
        self.cached_items.get(row).map(|arc| arc.as_ref())
    }

    /// Mirrors `NetworkDeviceModel::roleNames`.
    pub fn role_names(&self) -> HashMap<i32, String> {
        let mut map = HashMap::new();
        map.insert(roles::NETWORK_BASE_NAME, "name".to_owned());
        map.insert(roles::NETWORK_BASE_MRL, "mrl".to_owned());
        map.insert(roles::NETWORK_BASE_TYPE, "type".to_owned());
        map.insert(roles::NETWORK_BASE_PROTOCOL, "protocol".to_owned());
        map.insert(roles::NETWORK_BASE_ARTWORK, "artwork".to_owned());
        map.insert(
            roles::NETWORK_BASE_ARTWORK_FALLBACK,
            "artwork_fallback".to_owned(),
        );
        map.insert(roles::NETWORK_SOURCE, "source".to_owned());
        map.insert(roles::NETWORK_TREE, "tree".to_owned());
        map
    }

    /// Mirrors `NetworkDeviceModel::data` + `NetworkBaseModel::basedata`.
    pub fn data(&mut self, row: usize, role: i32) -> Option<NetworkData> {
        if self.ctx.is_none() {
            return None;
        }
        let item = self.get_item_for_row(row)?;
        match role {
            roles::NETWORK_SOURCE => Some(NetworkData::Value(VlcValue::String(
                item.source_description().to_owned(),
            ))),
            roles::NETWORK_TREE => item.make_tree_item().map(NetworkData::Tree),
            roles::NETWORK_BASE_NAME => {
                Some(NetworkData::Value(VlcValue::String(item.base.name.clone())))
            }
            roles::NETWORK_BASE_MRL => Some(NetworkData::Value(VlcValue::String(
                item.base.main_mrl.clone(),
            ))),
            roles::NETWORK_BASE_TYPE => Some(NetworkData::ItemType(item.base.item_type)),
            roles::NETWORK_BASE_PROTOCOL => Some(NetworkData::Value(VlcValue::String(
                item.base.protocol.clone(),
            ))),
            roles::NETWORK_BASE_ARTWORK => Some(NetworkData::Value(VlcValue::String(
                item.base.artwork.clone().unwrap_or_default(),
            ))),
            roles::NETWORK_BASE_ARTWORK_FALLBACK => Some(NetworkData::Value(VlcValue::String(
                item.base.item_type.artwork_fallback().to_owned(),
            ))),
            _ => None,
        }
    }

    fn can_mutate_playlist(&self) -> bool {
        self.ctx.is_some() && self.sd_source != SdCatType::MyComputer
    }

    /// Mirrors `NetworkDeviceModel::insertIntoPlaylist`.
    pub fn insert_into_playlist(&mut self, rows: &[usize], playlist_index: usize) -> bool {
        if !self.can_mutate_playlist() {
            return false;
        }
        let mut medias = Vec::with_capacity(rows.len());
        for &row in rows {
            if let Some(input) = self
                .get_item_for_row(row)
                .and_then(NetworkDeviceItem::get_input_item)
            {
                medias.push(PlaylistMedia { item: input });
            }
        }
        if medias.is_empty() {
            return false;
        }
        let Some(ctx) = self.ctx.clone() else {
            return false;
        };
        ctx.insert_playlist(playlist_index, medias, false).is_ok()
    }

    /// Mirrors `NetworkDeviceModel::addToPlaylist(int row)`.
    pub fn add_to_playlist_row(&mut self, row: usize) -> bool {
        if !self.can_mutate_playlist() {
            return false;
        }
        let Some(input) = self
            .get_item_for_row(row)
            .and_then(NetworkDeviceItem::get_input_item)
        else {
            return false;
        };
        let Some(ctx) = self.ctx.clone() else {
            return false;
        };
        ctx.append_playlist(vec![PlaylistMedia { item: input }], false)
            .is_ok()
    }

    /// Mirrors `NetworkDeviceModel::addToPlaylist(const QModelIndexList&)`.
    pub fn add_to_playlist(&mut self, rows: &[usize]) -> bool {
        let mut ret = false;
        for &row in rows {
            ret |= self.add_to_playlist_row(row);
        }
        ret
    }

    /// Mirrors `NetworkDeviceModel::addAndPlay(int row)`.
    pub fn add_and_play_row(&mut self, row: usize) -> bool {
        if !self.can_mutate_playlist() {
            return false;
        }
        let Some(input) = self
            .get_item_for_row(row)
            .and_then(NetworkDeviceItem::get_input_item)
        else {
            return false;
        };
        let Some(ctx) = self.ctx.clone() else {
            return false;
        };
        ctx.append_playlist(vec![PlaylistMedia { item: input }], true)
            .is_ok()
    }

    /// Mirrors `NetworkDeviceModel::addAndPlay(const QModelIndexList&)`.
    pub fn add_and_play(&mut self, rows: &[usize]) -> bool {
        let mut ret = false;
        for &row in rows {
            if !ret {
                ret |= self.add_and_play_row(row);
            } else {
                ret |= self.add_to_playlist_row(row);
            }
        }
        ret
    }

    /// Mirrors `NetworkDeviceModel::getItemsForIndexes`: invokes `callback`
    /// immediately if all requested rows are loaded, or queues a single-shot
    /// continuation to be resolved once `refer_and_notify_loaded` advances the
    /// loaded window.
    pub fn get_items_for_indexes<F>(&mut self, rows: &[usize], callback: F)
    where
        F: FnOnce(&[SharedInputItem]) + Send + 'static,
    {
        if rows.is_empty() {
            callback(&[]);
            return;
        }

        let max_index = rows.iter().copied().max().unwrap_or(0);
        let loaded = self.get_loaded_count();
        let maximum = self.get_maximum_count();
        let needed = max_index.saturating_add(1);

        if loaded >= needed || loaded >= maximum {
            let mut resolved = Vec::with_capacity(rows.len());
            for &row in rows {
                if let Some(input) = self
                    .get_item_for_row(row)
                    .and_then(NetworkDeviceItem::get_input_item)
                {
                    resolved.push(input);
                }
            }
            callback(&resolved);
            return;
        }

        self.pending_callbacks
            .push((rows.to_vec(), Box::new(callback)));
    }

    /// Simulates the cache completing `refer(max_index)` and emitting `dataChanged`,
    /// flushing any pending `get_items_for_indexes` callbacks whose rows are now
    /// available.
    pub fn complete_cache_load(&mut self, new_limit: Option<usize>) {
        self.loaded_limit = new_limit;
        self.signals.push(ModelSignal::DataChanged);
        let pending = std::mem::take(&mut self.pending_callbacks);
        for (rows, cb) in pending {
            self.get_items_for_indexes(&rows, cb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_source_with_devices() -> SharedMediaSourceModel {
        let upnp_nas = Arc::new(
            InputItem::with_id(100, "Living Room NAS", "upnp://192.168.1.20/root", ItemType::Directory)
                .with_artwork("http://192.168.1.20/icon.png"),
        );
        let smb_server = Arc::new(InputItem::with_id(
            200,
            "alpha-share",
            "smb://192.168.1.50/media",
            ItemType::Directory,
        ));
        Arc::new(MediaSourceModel::with_medias(
            "UPnP / SMB",
            vec![upnp_nas, smb_server],
        ))
    }

    #[test]
    fn test_initialize_filter_sort_and_roles() {
        let mut model = NetworkDeviceModel::new();
        assert!(!model.initialize_model());

        let ctx = Arc::new(MainCtx::new());
        model.set_ctx(Some(ctx));
        model.set_sd_source(SdCatType::Lan);
        model.set_source_name("*");

        let src = make_source_with_devices();
        model.on_provider_name_updated("Local Network");
        model.on_provider_items_updated(vec![src]);

        assert_eq!(model.get_name(), "Local Network");
        assert_eq!(model.get_maximum_count(), 2);

        // Ascending name sort places "alpha-share" before "Living Room NAS".
        let first_name = model.data(0, roles::NETWORK_BASE_NAME);
        assert!(matches!(
            first_name,
            Some(NetworkData::Value(VlcValue::String(ref s))) if s == "alpha-share"
        ));
        let first_proto = model.data(0, roles::NETWORK_BASE_PROTOCOL);
        assert!(matches!(
            first_proto,
            Some(NetworkData::Value(VlcValue::String(ref s))) if s == "smb"
        ));

        // Sort by MRL descending puts "upnp://..." before "smb://...".
        model.set_sort_criteria_name("mrl", SortOrder::Descending);
        let sorted_mrl = model.data(0, roles::NETWORK_BASE_MRL);
        assert!(matches!(
            sorted_mrl,
            Some(NetworkData::Value(VlcValue::String(ref s))) if s.starts_with("upnp://")
        ));

        // Case-insensitive pattern filter.
        model.set_search_pattern("NAS");
        assert_eq!(model.get_maximum_count(), 1);
        assert!(matches!(
            model.data(0, roles::NETWORK_SOURCE),
            Some(NetworkData::Value(VlcValue::String(ref s))) if s == "UPnP / SMB"
        ));
    }

    #[test]
    fn test_multi_source_dedup_and_removal() {
        let mut model = NetworkDeviceModel::new();
        model.set_ctx(Some(Arc::new(MainCtx::new())));
        model.set_sd_source(SdCatType::Lan);
        model.set_source_name("*");

        let src1 = Arc::new(MediaSourceModel::new("Source A"));
        let src2 = Arc::new(MediaSourceModel::new("Source B"));
        let item_a = Arc::new(InputItem::with_id(
            42,
            "MediaBox",
            "smb://mediabox.local/share",
            ItemType::Node,
        ));
        let item_b = Arc::new(InputItem::with_id(
            42,
            "MediaBox",
            "nfs://mediabox.local/export",
            ItemType::Node,
        ));

        model.on_media_added(&src1, Arc::clone(&item_a));
        model.on_media_added(&src2, Arc::clone(&item_b));
        assert_eq!(model.get_maximum_count(), 1);
        assert_eq!(model.items[0].mrls.len(), 2);

        // Removing first source switches main_mrl to the second source's MRL.
        model.on_media_removed(&src1, &item_a);
        assert_eq!(model.get_maximum_count(), 1);
        assert!(matches!(
            model.data(0, roles::NETWORK_BASE_MRL),
            Some(NetworkData::Value(VlcValue::String(ref s))) if s == "nfs://mediabox.local/export"
        ));

        // Removing last source removes the device item entirely.
        model.on_media_removed(&src2, &item_b);
        assert_eq!(model.get_maximum_count(), 0);
    }

    #[test]
    fn test_playlist_dispatch_and_mycomputer_guard() {
        let ctx = Arc::new(MainCtx::new());
        let mut model = NetworkDeviceModel::new();
        model.set_ctx(Some(Arc::clone(&ctx)));
        model.set_sd_source(SdCatType::Lan);
        model.set_source_name("*");
        model.on_provider_items_updated(vec![make_source_with_devices()]);

        assert!(model.add_and_play(&[0, 1]));
        assert!(model.insert_into_playlist(&[0], 1));

        {
            let guard = ctx.playlist_controller.lock().expect("lock");
            assert_eq!(guard.items.len(), 3);
            assert_eq!(guard.playing_index, Some(0));
            assert!(matches!(
                guard.actions[0],
                PlaylistAction::Append { start_playing: true, .. }
            ));
            assert!(matches!(
                guard.actions[1],
                PlaylistAction::Append { start_playing: false, .. }
            ));
            assert!(matches!(
                guard.actions[2],
                PlaylistAction::Insert { index: 1, start_playing: false, .. }
            ));
        }

        // CAT_MYCOMPUTER blocks playlist mutations per upstream guard.
        model.set_sd_source(SdCatType::MyComputer);
        model.on_provider_items_updated(vec![make_source_with_devices()]);
        assert!(!model.add_to_playlist_row(0));
        assert!(!model.add_and_play_row(0));
        assert!(!model.insert_into_playlist(&[0], 0));
    }

    #[test]
    fn test_get_items_for_indexes_deferred_cache_load() {
        let mut model = NetworkDeviceModel::new();
        model.set_ctx(Some(Arc::new(MainCtx::new())));
        model.set_sd_source(SdCatType::Lan);
        model.set_source_name("*");
        model.on_provider_items_updated(vec![make_source_with_devices()]);
        model.set_loaded_limit(Some(1));

        let received: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let received_clone = Arc::clone(&received);
        model.get_items_for_indexes(&[0, 1], move |items| {
            let mut guard = received_clone.lock().expect("lock");
            for item in items {
                guard.push(item.name.clone());
            }
        });

        assert!(received.lock().expect("lock").is_empty());

        model.complete_cache_load(None);
        let names = received.lock().expect("lock").clone();
        assert_eq!(names, vec!["alpha-share", "Living Room NAS"]);
    }
}
