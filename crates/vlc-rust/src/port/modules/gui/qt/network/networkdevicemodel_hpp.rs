//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/networkdevicemodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/network/networkdevicemodel.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with LGPL-2.1-or-later VLC core interfaces.
//!
//! This module provides a self-contained pure-Rust representation of Qt's
//! `NetworkDeviceModel` header contract, including roles, service discovery
//! category (`SDCatType`), model state (`NetworkDeviceModelPrivate`),
//! context/playlist integration hooks, item queries, and signal notifications.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Qt's `Qt::UserRole` baseline constant (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Base role values inherited from `NetworkBaseModel::Role`.
pub const NETWORK_BASE_NAME: i32 = QT_USER_ROLE + 1;
pub const NETWORK_BASE_MRL: i32 = QT_USER_ROLE + 2;
pub const NETWORK_BASE_TYPE: i32 = QT_USER_ROLE + 3;
pub const NETWORK_BASE_PROTOCOL: i32 = QT_USER_ROLE + 4;
pub const NETWORK_BASE_ARTWORK: i32 = QT_USER_ROLE + 5;
pub const NETWORK_BASE_ARTWORK_FALLBACK: i32 = QT_USER_ROLE + 6;
pub const NETWORK_BASE_MAX: i32 = QT_USER_ROLE + 7;

/// Upstream `services_discovery_category_e` constants from `vlc_services_discovery.h`.
pub const SD_CAT_DEVICES: i32 = 1;
pub const SD_CAT_LAN: i32 = 2;
pub const SD_CAT_INTERNET: i32 = 3;
pub const SD_CAT_MYCOMPUTER: i32 = 4;

/// Role identifiers exposed by `NetworkDeviceModel` (`NetworkDeviceModel::Role`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum NetworkDeviceRole {
    /// Device source description (`NETWORK_SOURCE = NetworkBaseModel::NETWORK_BASE_MAX`).
    NetworkSource = NETWORK_BASE_MAX,
    /// Network tree handle (`NETWORK_TREE`).
    NetworkTree = NETWORK_BASE_MAX + 1,
}

impl NetworkDeviceRole {
    /// Converts a raw Qt role integer into `NetworkDeviceRole`, if it matches
    /// one of the device-model-specific roles.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::NetworkSource as i32 => Some(Self::NetworkSource),
            x if x == Self::NetworkTree as i32 => Some(Self::NetworkTree),
            _ => None,
        }
    }

    /// Returns the raw integer role value.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the QML role name associated with this role.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::NetworkSource => "source",
            Self::NetworkTree => "tree",
        }
    }
}

/// Service discovery category (`NetworkDeviceModel::SDCatType`).
///
/// Mirrors `services_discovery_category_e` with `CAT_UNDEFINED = 0`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SDCatType {
    #[default]
    CatUndefined = 0,
    CatDevices = SD_CAT_DEVICES,
    CatLan = SD_CAT_LAN,
    CatInternet = SD_CAT_INTERNET,
    CatMyComputer = SD_CAT_MYCOMPUTER,
}

impl SDCatType {
    /// Converts an integer category code into `SDCatType`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::CatUndefined),
            SD_CAT_DEVICES => Some(Self::CatDevices),
            SD_CAT_LAN => Some(Self::CatLan),
            SD_CAT_INTERNET => Some(Self::CatInternet),
            SD_CAT_MYCOMPUTER => Some(Self::CatMyComputer),
            _ => None,
        }
    }

    /// Returns the integer category code.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Input item type (`NetworkBaseModel::ItemType` / `input_item_type_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NetworkItemType {
    #[default]
    TypeUnknown = 0,
    TypeFile = 1,
    TypeDirectory = 2,
    TypeDisc = 3,
    TypeCard = 4,
    TypeStream = 5,
    TypePlaylist = 6,
    TypeNode = 7,
}

impl NetworkItemType {
    /// Returns the fallback SVG resource path for the given item type.
    pub const fn artwork_fallback(self) -> &'static str {
        match self {
            Self::TypeDisc => "qrc:///sd/disc.svg",
            Self::TypeCard => "qrc:///sd/capture-card.svg",
            Self::TypeStream => "qrc:///sd/stream.svg",
            Self::TypePlaylist => "qrc:///sd/playlist.svg",
            Self::TypeFile => "qrc:///sd/file.svg",
            Self::TypeUnknown | Self::TypeDirectory | Self::TypeNode => "qrc:///sd/directory.svg",
        }
    }
}

/// Lightweight model row index mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: isize,
    pub column: isize,
    pub valid: bool,
}

impl ModelIndex {
    /// Creates a valid model index at `(row, 0)`.
    pub const fn from_row(row: isize) -> Self {
        Self {
            row,
            column: 0,
            valid: row >= 0,
        }
    }

    /// Creates an invalid model index.
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: 0,
            valid: false,
        }
    }

    /// Returns whether this index is valid and addresses a non-negative row.
    pub const fn is_valid(&self) -> bool {
        self.valid && self.row >= 0 && self.column >= 0
    }
}

/// A media source backing a discovered network device entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NetworkDeviceSource {
    pub mrl: String,
    pub source_name: String,
    pub source_description: String,
}

/// Reference returned for `NetworkDeviceRole::NetworkTree`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NetworkTreeItem {
    pub source_name: String,
    pub source_description: String,
    pub media_name: String,
    pub media_mrl: String,
    pub item_type: NetworkItemType,
}

/// Represents a discovered device entry managed by `NetworkDeviceModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworkDeviceItem {
    pub id: u64,
    pub name: String,
    pub main_mrl: String,
    pub protocol: String,
    pub item_type: NetworkItemType,
    pub artwork: String,
    pub sources: Vec<NetworkDeviceSource>,
    pub meta: VlcMeta,
    pub discovered_at: VlcTick,
}

impl NetworkDeviceItem {
    /// Creates a new device item from an initial source.
    pub fn new(
        id: u64,
        name: impl Into<String>,
        main_mrl: impl Into<String>,
        item_type: NetworkItemType,
        source: NetworkDeviceSource,
    ) -> Self {
        let mrl_str = main_mrl.into();
        let protocol = extract_scheme(&mrl_str).to_string();
        Self {
            id,
            name: name.into(),
            main_mrl: mrl_str,
            protocol,
            item_type,
            artwork: String::new(),
            sources: vec![source],
            meta: VlcMeta::new(),
            discovered_at: VLC_TICK_0,
        }
    }

    /// Returns the description of the primary media source, if any.
    pub fn source_description(&self) -> &str {
        self.sources
            .first()
            .map(|s| s.source_description.as_str())
            .unwrap_or("")
    }

    /// Builds a `NetworkTreeItem` from the primary media source.
    pub fn make_tree_item(&self) -> Option<NetworkTreeItem> {
        let src = self.sources.first()?;
        Some(NetworkTreeItem {
            source_name: src.source_name.clone(),
            source_description: src.source_description.clone(),
            media_name: self.name.clone(),
            media_mrl: src.mrl.clone(),
            item_type: self.item_type,
        })
    }

    /// Adds an additional backing source for this device item.
    pub fn add_source(&mut self, source: NetworkDeviceSource) {
        if self.main_mrl.is_empty() {
            self.main_mrl = source.mrl.clone();
            self.protocol = extract_scheme(&self.main_mrl).to_string();
        }
        self.sources.push(source);
    }

    /// Removes sources matching `mrl` and `source_name`.
    ///
    /// Returns `true` if at least one source remains, or `false` when no
    /// sources are left (matching upstream's `removeSource` contract).
    pub fn remove_source(&mut self, mrl: &str, source_name: &str) -> bool {
        self.sources
            .retain(|s| !(s.mrl == mrl && s.source_name == source_name));
        if let Some(front) = self.sources.first() {
            self.main_mrl = front.mrl.clone();
            self.protocol = extract_scheme(&self.main_mrl).to_string();
            true
        } else {
            self.main_mrl.clear();
            self.protocol.clear();
            false
        }
    }
}

/// Typed data value returned by [`NetworkDeviceModel::data`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum NetworkDeviceData {
    #[default]
    Invalid,
    Text(String),
    ItemType(NetworkItemType),
    Tree(NetworkTreeItem),
}

/// Sort criteria supported by `NetworkDeviceModelPrivate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SortCriteria {
    #[default]
    Name,
    Mrl,
}

/// Sort direction mirroring `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Signals declared in `NetworkDeviceModel`'s `signals:` section.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NetworkDeviceSignal {
    CtxChanged,
    SdSourceChanged,
    SourceNameChanged,
    NameChanged,
    ItemsUpdated,
}

/// Playlist insertion record captured by [`MainCtxHandle`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistAction {
    pub index: Option<isize>,
    pub mrls: Vec<String>,
    pub start_playing: bool,
}

/// Safe pure-Rust representation of `MainCtx*` passed via `setCtx` / `getCtx`.
#[derive(Debug, Clone)]
pub struct MainCtxHandle {
    pub id: u64,
    playlist_actions: Arc<Mutex<Vec<PlaylistAction>>>,
}

impl PartialEq for MainCtxHandle {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for MainCtxHandle {}

impl MainCtxHandle {
    /// Creates a new context handle with the given identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            playlist_actions: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Appends or inserts media MRLs into the playlist log.
    pub fn record_playlist_action(
        &self,
        index: Option<isize>,
        mrls: Vec<String>,
        start_playing: bool,
    ) -> VlcResult<()> {
        if mrls.is_empty() {
            return Err(VlcError::InvalidArg("playlist media list is empty".into()));
        }
        let mut guard = self
            .playlist_actions
            .lock()
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))?;
        guard.push(PlaylistAction {
            index,
            mrls,
            start_playing,
        });
        Ok(())
    }

    /// Returns a snapshot of recorded playlist actions.
    pub fn playlist_actions(&self) -> Vec<PlaylistAction> {
        self.playlist_actions
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

/// Private state backing [`NetworkDeviceModel`] (`NetworkDeviceModelPrivate`).
#[derive(Debug, Clone, Default)]
pub struct NetworkDeviceModelPrivate {
    pub ctx: Option<MainCtxHandle>,
    pub sd_source: SDCatType,
    pub source_name: String,
    pub name: String,
    pub items: Vec<NetworkDeviceItem>,
    pub loaded_count: Option<usize>,
    pub maximum_count: Option<usize>,
    pub revision: u64,
    pub initialized: bool,
    pub sort_criteria: SortCriteria,
    pub sort_order: SortOrder,
    pub search_pattern: String,
    pub emitted_signals: Vec<NetworkDeviceSignal>,
}

impl NetworkDeviceModelPrivate {
    /// Creates a fresh private state instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attempts model initialization (`initializeModel` preconditions).
    ///
    /// Returns `true` when `ctx` is set, `sd_source != CatUndefined`, and
    /// `source_name` is non-empty.
    pub fn initialize_model(&mut self) -> bool {
        let Some(_) = self.ctx else {
            self.initialized = false;
            return false;
        };
        if self.sd_source == SDCatType::CatUndefined || self.source_name.is_empty() {
            self.initialized = false;
            return false;
        }
        self.initialized = true;
        self.revision = self.revision.saturating_add(1);
        self.emitted_signals.push(NetworkDeviceSignal::ItemsUpdated);
        true
    }

    /// Returns a reference to the item at `row`, if within bounds.
    pub fn item_for_row(&self, row: isize) -> Option<&NetworkDeviceItem> {
        if row < 0 {
            return None;
        }
        self.items.get(row as usize)
    }

    /// Returns the number of loaded items (defaults to `items.len()`).
    pub fn loaded_count(&self) -> usize {
        self.loaded_count.unwrap_or(self.items.len()).min(self.items.len())
    }

    /// Returns the maximum available item count (defaults to `items.len()`).
    pub fn maximum_count(&self) -> usize {
        self.maximum_count.unwrap_or(self.items.len())
    }

    /// Sorts `items` in place according to `sort_criteria` and `sort_order`.
    pub fn sort_items(&mut self) {
        let criteria = self.sort_criteria;
        let order = self.sort_order;
        self.items.sort_by(|a, b| {
            let cmp = match criteria {
                SortCriteria::Mrl => cmp_case_insensitive(&a.main_mrl, &b.main_mrl),
                SortCriteria::Name => {
                    let by_name = cmp_case_insensitive(&a.name, &b.name);
                    if by_name != std::cmp::Ordering::Equal {
                        by_name
                    } else {
                        cmp_case_insensitive(&a.main_mrl, &b.main_mrl)
                    }
                }
            };
            match order {
                SortOrder::Ascending => cmp,
                SortOrder::Descending => cmp.reverse(),
            }
        });
    }

    /// Returns items matching `search_pattern` (case-insensitive substring).
    pub fn filtered_items(&self) -> Vec<&NetworkDeviceItem> {
        if self.search_pattern.is_empty() {
            return self.items.iter().collect();
        }
        let needle = self.search_pattern.to_lowercase();
        self.items
            .iter()
            .filter(|item| item.name.to_lowercase().contains(&needle))
            .collect()
    }
}

/// Pure-Rust port of `NetworkDeviceModel` (`modules/gui/qt/network/networkdevicemodel.hpp`).
#[derive(Debug, Clone, Default)]
pub struct NetworkDeviceModel {
    d: NetworkDeviceModelPrivate,
}

impl fmt::Display for NetworkDeviceModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "NetworkDeviceModel(source={:?}, source_name={:?}, items={})",
            self.d.sd_source,
            self.d.source_name,
            self.d.items.len()
        )
    }
}

impl NetworkDeviceModel {
    /// Constructs a new `NetworkDeviceModel` (`NetworkDeviceModel(QObject* parent = nullptr)`).
    pub fn new() -> Self {
        Self::with_private(NetworkDeviceModelPrivate::new())
    }

    /// Protected-equivalent constructor accepting an explicit private state
    /// (`NetworkDeviceModel(NetworkDeviceModelPrivate* priv, QObject* parent = nullptr)`).
    pub fn with_private(priv_state: NetworkDeviceModelPrivate) -> Self {
        Self { d: priv_state }
    }

    /// Provides read-only access to the underlying private state.
    pub fn private(&self) -> &NetworkDeviceModelPrivate {
        &self.d
    }

    /// Provides mutable access to the underlying private state.
    pub fn private_mut(&mut self) -> &mut NetworkDeviceModelPrivate {
        &mut self.d
    }

    /// `QVariant data(const QModelIndex& index, int role) const override`
    pub fn data(&self, index: &ModelIndex, role: i32) -> NetworkDeviceData {
        if self.d.ctx.is_none() || !index.is_valid() {
            return NetworkDeviceData::Invalid;
        }
        let Some(item) = self.d.item_for_row(index.row) else {
            return NetworkDeviceData::Invalid;
        };

        match NetworkDeviceRole::from_i32(role) {
            Some(NetworkDeviceRole::NetworkSource) => {
                NetworkDeviceData::Text(item.source_description().to_string())
            }
            Some(NetworkDeviceRole::NetworkTree) => match item.make_tree_item() {
                Some(tree) => NetworkDeviceData::Tree(tree),
                None => NetworkDeviceData::Invalid,
            },
            None => match role {
                NETWORK_BASE_NAME => NetworkDeviceData::Text(item.name.trim().to_string()),
                NETWORK_BASE_MRL => NetworkDeviceData::Text(item.main_mrl.clone()),
                NETWORK_BASE_TYPE => NetworkDeviceData::ItemType(item.item_type),
                NETWORK_BASE_PROTOCOL => NetworkDeviceData::Text(item.protocol.clone()),
                NETWORK_BASE_ARTWORK => NetworkDeviceData::Text(item.artwork.clone()),
                NETWORK_BASE_ARTWORK_FALLBACK => {
                    NetworkDeviceData::Text(item.item_type.artwork_fallback().to_string())
                }
                _ => NetworkDeviceData::Invalid,
            },
        }
    }

    /// `QHash<int, QByteArray> roleNames() const override`
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::new();
        roles.insert(NETWORK_BASE_NAME, "name");
        roles.insert(NETWORK_BASE_MRL, "mrl");
        roles.insert(NETWORK_BASE_TYPE, "type");
        roles.insert(NETWORK_BASE_PROTOCOL, "protocol");
        roles.insert(NETWORK_BASE_ARTWORK, "artwork");
        roles.insert(NETWORK_BASE_ARTWORK_FALLBACK, "artworkFallback");
        roles.insert(
            NetworkDeviceRole::NetworkSource.as_i32(),
            NetworkDeviceRole::NetworkSource.role_name(),
        );
        roles.insert(
            NetworkDeviceRole::NetworkTree.as_i32(),
            NetworkDeviceRole::NetworkTree.role_name(),
        );
        roles
    }

    /// `void setCtx(MainCtx* ctx)`
    pub fn set_ctx(&mut self, ctx: Option<MainCtxHandle>) {
        if self.d.ctx == ctx {
            return;
        }
        self.d.ctx = ctx;
        self.d.initialize_model();
        self.d.emitted_signals.push(NetworkDeviceSignal::CtxChanged);
    }

    /// `void setSdSource(SDCatType s)`
    pub fn set_sd_source(&mut self, s: SDCatType) {
        if self.d.sd_source == s {
            return;
        }
        self.d.sd_source = s;
        self.d.initialize_model();
        self.d
            .emitted_signals
            .push(NetworkDeviceSignal::SdSourceChanged);
    }

    /// `void setSourceName(const QString& sourceName)`
    pub fn set_source_name(&mut self, source_name: impl Into<String>) {
        let next = source_name.into();
        if self.d.source_name == next {
            return;
        }
        self.d.source_name = next;
        self.d.initialize_model();
        self.d
            .emitted_signals
            .push(NetworkDeviceSignal::SourceNameChanged);
    }

    /// Sets the human-readable source name (`m_name`) and emits `NameChanged`.
    pub fn set_name(&mut self, name: impl Into<String>) {
        let next = name.into();
        if self.d.name == next {
            return;
        }
        self.d.name = next;
        self.d.emitted_signals.push(NetworkDeviceSignal::NameChanged);
    }

    /// `MainCtx* getCtx() const`
    pub fn get_ctx(&self) -> Option<&MainCtxHandle> {
        self.d.ctx.as_ref()
    }

    /// `SDCatType getSdSource() const`
    pub const fn get_sd_source(&self) -> SDCatType {
        self.d.sd_source
    }

    /// `QString getName() const`
    pub fn get_name(&self) -> &str {
        &self.d.name
    }

    /// `QString getSourceName() const`
    pub fn get_source_name(&self) -> &str {
        &self.d.source_name
    }

    /// `bool insertIntoPlaylist(const QModelIndexList& itemIdList, ssize_t playlistIndex)`
    pub fn insert_into_playlist(
        &mut self,
        item_id_list: &[ModelIndex],
        playlist_index: isize,
    ) -> bool {
        let Some(ctx) = self.d.ctx.as_ref() else {
            return false;
        };
        if self.d.sd_source == SDCatType::CatMyComputer {
            return false;
        }
        let mut mrls = Vec::with_capacity(item_id_list.len());
        for idx in item_id_list {
            if !idx.is_valid() {
                continue;
            }
            if let Some(item) = self.d.item_for_row(idx.row) {
                if !item.main_mrl.is_empty() {
                    mrls.push(item.main_mrl.clone());
                }
            }
        }
        if mrls.is_empty() {
            return false;
        }
        ctx.record_playlist_action(Some(playlist_index), mrls, false)
            .is_ok()
    }

    /// `bool addToPlaylist(int row)`
    pub fn add_to_playlist_row(&mut self, row: i32) -> bool {
        self.append_row_to_playlist(row, false)
    }

    /// `bool addToPlaylist(const QVariantList& itemIdList)`
    pub fn add_to_playlist_variants(&mut self, item_id_list: &[VlcValue]) -> bool {
        let mut ret = false;
        for val in item_id_list {
            if let VlcValue::Int(row) = val {
                if let Ok(row_i32) = i32::try_from(*row) {
                    ret |= self.add_to_playlist_row(row_i32);
                }
            }
        }
        ret
    }

    /// `bool addToPlaylist(const QModelIndexList& itemIdList)`
    pub fn add_to_playlist_indexes(&mut self, item_id_list: &[ModelIndex]) -> bool {
        let mut ret = false;
        for idx in item_id_list {
            if !idx.is_valid() {
                continue;
            }
            if let Ok(row_i32) = i32::try_from(idx.row) {
                ret |= self.add_to_playlist_row(row_i32);
            }
        }
        ret
    }

    /// `bool addAndPlay(int row)`
    pub fn add_and_play_row(&mut self, row: i32) -> bool {
        self.append_row_to_playlist(row, true)
    }

    /// `bool addAndPlay(const QVariantList& itemIdList)`
    pub fn add_and_play_variants(&mut self, item_id_list: &[VlcValue]) -> bool {
        let mut ret = false;
        for val in item_id_list {
            if let VlcValue::Int(row) = val {
                if let Ok(row_i32) = i32::try_from(*row) {
                    if !ret {
                        ret |= self.add_and_play_row(row_i32);
                    } else {
                        ret |= self.add_to_playlist_row(row_i32);
                    }
                }
            }
        }
        ret
    }

    /// `bool addAndPlay(const QModelIndexList& itemIdList)`
    pub fn add_and_play_indexes(&mut self, item_id_list: &[ModelIndex]) -> bool {
        let mut ret = false;
        for idx in item_id_list {
            if !idx.is_valid() {
                continue;
            }
            if let Ok(row_i32) = i32::try_from(idx.row) {
                if !ret {
                    ret |= self.add_and_play_row(row_i32);
                } else {
                    ret |= self.add_to_playlist_row(row_i32);
                }
            }
        }
        ret
    }

    /// `void getItemsForIndexes(const QModelIndexList& indexes, std::function<void(const QVariantList&)> callback)`
    ///
    /// Resolves valid requested indexes once loaded count covers `max_index + 1`
    /// (or reaches `maximum_count`), otherwise advances `loaded_count` to cover
    /// the requested range before invoking `callback`.
    pub fn get_items_for_indexes<F>(&mut self, indexes: &[ModelIndex], mut callback: F)
    where
        F: FnMut(&[NetworkDeviceItem]),
    {
        if indexes.is_empty() {
            callback(&[]);
            return;
        }

        let mut max_index: usize = 0;
        let mut has_valid = false;
        for idx in indexes {
            if idx.is_valid() {
                has_valid = true;
                let row = idx.row as usize;
                if row > max_index {
                    max_index = row;
                }
            }
        }
        if !has_valid {
            callback(&[]);
            return;
        }

        let needed = max_index.saturating_add(1);
        let loaded = self.d.loaded_count();
        let maximum = self.d.maximum_count();
        if loaded < needed && loaded < maximum {
            let next_loaded = needed.min(self.d.items.len());
            self.d.loaded_count = Some(next_loaded);
        }

        let mut resolved = Vec::new();
        for idx in indexes {
            if !idx.is_valid() {
                continue;
            }
            if let Some(item) = self.d.item_for_row(idx.row) {
                resolved.push(item.clone());
            }
        }
        callback(&resolved);
    }

    /// Convenience helper draining emitted signal notifications.
    pub fn take_signals(&mut self) -> Vec<NetworkDeviceSignal> {
        std::mem::take(&mut self.d.emitted_signals)
    }

    fn append_row_to_playlist(&mut self, row: i32, start_playing: bool) -> bool {
        let Some(ctx) = self.d.ctx.as_ref() else {
            return false;
        };
        if self.d.sd_source == SDCatType::CatMyComputer {
            return false;
        }
        let Some(item) = self.d.item_for_row(row as isize) else {
            return false;
        };
        if item.main_mrl.is_empty() {
            return false;
        }
        ctx.record_playlist_action(None, vec![item.main_mrl.clone()], start_playing)
            .is_ok()
    }
}

fn extract_scheme(mrl: &str) -> &str {
    match mrl.find("://") {
        Some(pos) => &mrl[..pos],
        None => match mrl.find(':') {
            Some(pos) => &mrl[..pos],
            None => "",
        },
    }
}

fn cmp_case_insensitive(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_model() -> (NetworkDeviceModel, MainCtxHandle) {
        let ctx = MainCtxHandle::new(1);
        let mut model = NetworkDeviceModel::new();
        model.set_ctx(Some(ctx.clone()));
        model.set_sd_source(SDCatType::CatLan);
        model.set_source_name("*");

        let item0 = NetworkDeviceItem::new(
            100,
            "  NAS Server  ",
            "smb://192.168.1.10/media",
            NetworkItemType::TypeDirectory,
            NetworkDeviceSource {
                mrl: "smb://192.168.1.10/media".into(),
                source_name: "smb".into(),
                source_description: "Samba Shares".into(),
            },
        );
        let item1 = NetworkDeviceItem::new(
            200,
            "DLNA Living Room",
            "upnp://192.168.1.20/root",
            NetworkItemType::TypeNode,
            NetworkDeviceSource {
                mrl: "upnp://192.168.1.20/root".into(),
                source_name: "upnp".into(),
                source_description: "UPnP / DLNA".into(),
            },
        );
        model.private_mut().items.push(item0);
        model.private_mut().items.push(item1);
        (model, ctx)
    }

    #[test]
    fn constants_and_role_names_match_upstream() {
        assert_eq!(SDCatType::CatUndefined.as_i32(), 0);
        assert_eq!(SDCatType::CatDevices.as_i32(), SD_CAT_DEVICES);
        assert_eq!(SDCatType::CatLan.as_i32(), 2);
        assert_eq!(SDCatType::CatInternet.as_i32(), 3);
        assert_eq!(SDCatType::CatMyComputer.as_i32(), 4);

        assert_eq!(
            NetworkDeviceRole::NetworkSource.as_i32(),
            NETWORK_BASE_MAX
        );
        assert_eq!(
            NetworkDeviceRole::NetworkTree.as_i32(),
            NETWORK_BASE_MAX + 1
        );

        let model = NetworkDeviceModel::new();
        let roles = model.role_names();
        assert_eq!(roles.get(&NETWORK_BASE_NAME), Some(&"name"));
        assert_eq!(roles.get(&NETWORK_BASE_ARTWORK_FALLBACK), Some(&"artworkFallback"));
        assert_eq!(
            roles.get(&NetworkDeviceRole::NetworkSource.as_i32()),
            Some(&"source")
        );
        assert_eq!(
            roles.get(&NetworkDeviceRole::NetworkTree.as_i32()),
            Some(&"tree")
        );
    }

    #[test]
    fn data_and_property_signals_behave_faithfully() {
        let (mut model, _ctx) = sample_model();
        let signals = model.take_signals();
        assert!(signals.contains(&NetworkDeviceSignal::CtxChanged));
        assert!(signals.contains(&NetworkDeviceSignal::SdSourceChanged));
        assert!(signals.contains(&NetworkDeviceSignal::SourceNameChanged));
        assert!(model.private().initialized);

        let idx0 = ModelIndex::from_row(0);
        assert_eq!(
            model.data(&idx0, NETWORK_BASE_NAME),
            NetworkDeviceData::Text("NAS Server".into())
        );
        assert_eq!(
            model.data(&idx0, NETWORK_BASE_PROTOCOL),
            NetworkDeviceData::Text("smb".into())
        );
        assert_eq!(
            model.data(&idx0, NetworkDeviceRole::NetworkSource.as_i32()),
            NetworkDeviceData::Text("Samba Shares".into())
        );
        assert!(matches!(
            model.data(&idx0, NetworkDeviceRole::NetworkTree.as_i32()),
            NetworkDeviceData::Tree(ref t) if t.source_name == "smb"
        ));
    }

    #[test]
    fn playlist_actions_and_mycomputer_guard() {
        let (mut model, ctx) = sample_model();

        assert!(model.add_and_play_variants(&[
            VlcValue::Int(0),
            VlcValue::String("ignored".into()),
            VlcValue::Int(1),
        ]));
        assert!(model.insert_into_playlist(&[ModelIndex::from_row(1)], 3));

        let actions = ctx.playlist_actions();
        assert_eq!(actions.len(), 3);
        assert!(actions[0].start_playing);
        assert_eq!(actions[0].mrls, vec!["smb://192.168.1.10/media"]);
        assert!(!actions[1].start_playing);
        assert_eq!(actions[1].mrls, vec!["upnp://192.168.1.20/root"]);
        assert_eq!(actions[2].index, Some(3));

        model.set_sd_source(SDCatType::CatMyComputer);
        assert!(!model.add_to_playlist_row(0));
        assert!(!model.add_and_play_row(0));
        assert!(!model.insert_into_playlist(&[ModelIndex::from_row(0)], 0));
    }

    #[test]
    fn get_items_for_indexes_and_source_removal() {
        let (mut model, _ctx) = sample_model();
        model.private_mut().loaded_count = Some(1);
        model.private_mut().maximum_count = Some(2);

        let mut captured_names = Vec::new();
        model.get_items_for_indexes(
            &[ModelIndex::from_row(1), ModelIndex::invalid()],
            |items| {
                captured_names = items.iter().map(|i| i.name.clone()).collect();
            },
        );
        assert_eq!(captured_names, vec!["DLNA Living Room"]);
        assert_eq!(model.private().loaded_count(), 2);

        let item = &mut model.private_mut().items[0];
        assert!(!item.remove_source("smb://192.168.1.10/media", "smb"));
        assert!(item.main_mrl.is_empty());
    }
}
