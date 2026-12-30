//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/addonsmodel.cpp`.
//!
//! Upstream provenance:
//! - `modules/gui/qt/network/addonsmodel.cpp` (GPL-2.0-or-later, Copyright (C) 2020 VLC authors and VideoLAN)
//! - `modules/gui/qt/network/addonsmodel.hpp` (GPL-2.0-or-later)
//! - `include/vlc_addons.h` (LGPL-2.1-or-later, Copyright (C) 2013 VideoLAN and authors)
//!
//! Provides `AddonsModel`, `AddonItem`, `AddonEntry`, filtering/sorting cache logic,
//! role/data accessors, addon lifecycle callbacks, and type presentation metadata
//! (labels, colors, icons, score bounds).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum addon score (`ADDON_MAX_SCORE` in `vlc_addons.h`, 0..5 in hundredths).
pub const ADDON_MAX_SCORE: i32 = 5 * 100;

/// Binary size in bytes of an addon UUID (`ADDON_UUID_SIZE`).
pub const ADDON_UUID_SIZE: usize = 16;

/// Formatted string length of an addon UUID (`ADDON_UUID_PSZ_SIZE`).
pub const ADDON_UUID_PSZ_SIZE: usize = ADDON_UUID_SIZE * 2 + 4;

/// 128-bit binary addon UUID (`addon_uuid_t`).
pub type AddonUuid = [u8; ADDON_UUID_SIZE];

/// Addon capability/status bitflags (`addon_flags_t`).
pub const ADDON_BROKEN: u32 = 1;
pub const ADDON_MANAGEABLE: u32 = 1 << 1;
pub const ADDON_UPDATABLE: u32 = 1 << 2;

/// Upstream C `addon_type_t` values (`vlc_addons.h`).
pub const ADDON_UNKNOWN: i32 = 0;
pub const ADDON_EXTENSION: i32 = 1;
pub const ADDON_PLAYLIST_PARSER: i32 = 2;
pub const ADDON_SERVICE_DISCOVERY: i32 = 3;
pub const ADDON_SKIN2: i32 = 4;
pub const ADDON_PLUGIN: i32 = 5;
pub const ADDON_INTERFACE: i32 = 6;
pub const ADDON_META: i32 = 7;
pub const ADDON_OTHER: i32 = 8;

/// Upstream C `addon_state_t` values (`vlc_addons.h`).
pub const ADDON_NOTINSTALLED: i32 = 0;
pub const ADDON_INSTALLING: i32 = 1;
pub const ADDON_INSTALLED: i32 = 2;
pub const ADDON_UNINSTALLING: i32 = 3;

/// Default repository URI passed to `addons_manager_Gather` by `loadFromDefaultRepository`.
pub const DEFAULT_ADDONS_REPO_URI: &str = "repo://";

/// Fallback artwork resource for broken addons.
pub const ARTWORK_BROKEN_URL: &str = ":/addons/addon_broken.svg";

/// Fallback artwork resource for addons without custom thumbnail data.
pub const ARTWORK_DEFAULT_URL: &str = ":/addons/addon_default.svg";

/// Tooltip shown when an addon is not manageable by VLC.
pub const UNMANAGEABLE_TOOLTIP: &str =
    "This addon has been installed manually. VLC can't manage it by itself.";

/// Qt `DisplayRole` constant.
pub const QT_DISPLAY_ROLE: i32 = 0;
/// Qt `DecorationRole` constant.
pub const QT_DECORATION_ROLE: i32 = 1;
/// Qt `ToolTipRole` constant.
pub const QT_TOOLTIP_ROLE: i32 = 3;
/// Qt `UserRole` base offset.
pub const QT_USER_ROLE: i32 = 0x0100;

/// Addon type enum matching `AddonsModel::Type` and `addon_type_t`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AddonType {
    #[default]
    Unknown = ADDON_UNKNOWN,
    Extension = ADDON_EXTENSION,
    PlaylistParser = ADDON_PLAYLIST_PARSER,
    ServiceDiscovery = ADDON_SERVICE_DISCOVERY,
    Skin2 = ADDON_SKIN2,
    Plugin = ADDON_PLUGIN,
    Interface = ADDON_INTERFACE,
    Meta = ADDON_META,
    Other = ADDON_OTHER,
    /// Filter sentinel (`TYPE_NONE`), not defined in `addon_type_t`.
    None = 9,
}

impl AddonType {
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            ADDON_UNKNOWN => Self::Unknown,
            ADDON_EXTENSION => Self::Extension,
            ADDON_PLAYLIST_PARSER => Self::PlaylistParser,
            ADDON_SERVICE_DISCOVERY => Self::ServiceDiscovery,
            ADDON_SKIN2 => Self::Skin2,
            ADDON_PLUGIN => Self::Plugin,
            ADDON_INTERFACE => Self::Interface,
            ADDON_META => Self::Meta,
            ADDON_OTHER => Self::Other,
            _ => Self::None,
        }
    }
}

/// Addon installation state matching `AddonsModel::State` and `addon_state_t`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AddonState {
    #[default]
    NotInstalled = ADDON_NOTINSTALLED,
    Installing = ADDON_INSTALLING,
    Installed = ADDON_INSTALLED,
    Uninstalling = ADDON_UNINSTALLING,
    /// Filter sentinel (`STATE_NONE`), not defined in `addon_state_t`.
    None = 4,
}

impl AddonState {
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            ADDON_NOTINSTALLED => Self::NotInstalled,
            ADDON_INSTALLING => Self::Installing,
            ADDON_INSTALLED => Self::Installed,
            ADDON_UNINSTALLING => Self::Uninstalling,
            _ => Self::None,
        }
    }
}

// Compile-time assertions mirroring `CHECK_ADDON_TYPE_MATCH` / `CHECK_ADDON_STATE_MATCH`.
const _: () = {
    assert!(AddonType::Unknown as i32 == ADDON_UNKNOWN);
    assert!(AddonType::PlaylistParser as i32 == ADDON_PLAYLIST_PARSER);
    assert!(AddonType::ServiceDiscovery as i32 == ADDON_SERVICE_DISCOVERY);
    assert!(AddonType::Skin2 as i32 == ADDON_SKIN2);
    assert!(AddonType::Plugin as i32 == ADDON_PLUGIN);
    assert!(AddonType::Interface as i32 == ADDON_INTERFACE);
    assert!(AddonType::Meta as i32 == ADDON_META);
    assert!(AddonType::Other as i32 == ADDON_OTHER);
    assert!(AddonState::Installing as i32 == ADDON_INSTALLING);
    assert!(AddonState::Installed as i32 == ADDON_INSTALLED);
    assert!(AddonState::Uninstalling as i32 == ADDON_UNINSTALLING);
};

/// Model data roles matching `AddonsModel::Role`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AddonRole {
    Name = QT_USER_ROLE + 1,
    Author = QT_USER_ROLE + 2,
    Summary = QT_USER_ROLE + 3,
    Description = QT_USER_ROLE + 4,
    Downloads = QT_USER_ROLE + 5,
    Score = QT_USER_ROLE + 6,
    State = QT_USER_ROLE + 7,
    Type = QT_USER_ROLE + 8,
    Artwork = QT_USER_ROLE + 9,
    Link = QT_USER_ROLE + 10,
    Filename = QT_USER_ROLE + 11,
    AddonVersion = QT_USER_ROLE + 12,
    Uuid = QT_USER_ROLE + 13,
    DownloadCount = QT_USER_ROLE + 14,
    Broken = QT_USER_ROLE + 15,
    Manageable = QT_USER_ROLE + 16,
    Updatable = QT_USER_ROLE + 17,
}

impl AddonRole {
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::Name as i32 => Some(Self::Name),
            x if x == Self::Author as i32 => Some(Self::Author),
            x if x == Self::Summary as i32 => Some(Self::Summary),
            x if x == Self::Description as i32 => Some(Self::Description),
            x if x == Self::Downloads as i32 => Some(Self::Downloads),
            x if x == Self::Score as i32 => Some(Self::Score),
            x if x == Self::State as i32 => Some(Self::State),
            x if x == Self::Type as i32 => Some(Self::Type),
            x if x == Self::Artwork as i32 => Some(Self::Artwork),
            x if x == Self::Link as i32 => Some(Self::Link),
            x if x == Self::Filename as i32 => Some(Self::Filename),
            x if x == Self::AddonVersion as i32 => Some(Self::AddonVersion),
            x if x == Self::Uuid as i32 => Some(Self::Uuid),
            x if x == Self::DownloadCount as i32 => Some(Self::DownloadCount),
            x if x == Self::Broken as i32 => Some(Self::Broken),
            x if x == Self::Manageable as i32 => Some(Self::Manageable),
            x if x == Self::Updatable as i32 => Some(Self::Updatable),
            _ => None,
        }
    }
}

/// Sort order matching `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// RGB color matching `QColor(r, g, b)` returned by `getColorForType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// Qt-style item flags returned by `AddonsModel::flags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ItemFlags(u32);

impl ItemFlags {
    pub const NO_ITEM_FLAGS: Self = Self(0);
    pub const ITEM_IS_SELECTABLE: Self = Self(1 << 0);
    pub const ITEM_IS_EDITABLE: Self = Self(1 << 1);
    pub const ITEM_IS_ENABLED: Self = Self(1 << 5);

    pub const fn empty() -> Self {
        Self::NO_ITEM_FLAGS
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub const fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    pub const fn bits(self) -> u32 {
        self.0
    }
}

impl Default for ItemFlags {
    fn default() -> Self {
        Self(Self::ITEM_IS_ENABLED.0 | Self::ITEM_IS_SELECTABLE.0)
    }
}

/// Single file entry within an addon (`addon_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AddonFile {
    pub filetype: AddonType,
    pub download_uri: String,
    pub filename: String,
}

/// Mutable inner state of an `addon_entry_t`, protected by a mutex (`AddonEntry`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AddonEntryData {
    pub addon_type: AddonType,
    pub state: AddonState,
    pub flags: u32,
    pub uuid: AddonUuid,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub author: String,
    pub source_uri: String,
    pub image_uri: String,
    pub image_data: Option<String>,
    pub version: String,
    pub downloads: i64,
    pub score: i32,
    pub source_module: String,
    pub archive_uri: String,
    pub files: Vec<AddonFile>,
}

/// Thread-safe shared handle mirroring `vlc_shared_data_ptr<addon_entry_t>`.
pub type AddonPtr = Arc<Mutex<AddonEntryData>>;

/// Typed model cell value mirroring `QVariant` returned by `data()` / `setData()`.
#[derive(Debug, Clone, PartialEq)]
pub enum AddonVariant {
    String(String),
    StringList(Vec<String>),
    I32(i32),
    I64(i64),
    U32(u32),
    Bool(bool),
    Bytes(Vec<u8>),
    State(AddonState),
    Type(AddonType),
}

/// Signals emitted by `AddonsModel` on property/state changes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModelSignal {
    CtxChanged,
    TypeFilterChanged,
    StateFilterChanged,
    LoadingChanged,
    ModelReset,
}

/// Application context abstraction replacing `MainCtx*`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AddonsContext {
    pub cache_dir: Option<PathBuf>,
}

impl AddonsContext {
    pub fn new(cache_dir: Option<PathBuf>) -> Self {
        Self { cache_dir }
    }
}

/// Manager callback sink mirroring `addons_manager_owner`.
pub trait AddonsManagerBackend: Send + Sync {
    fn load_catalog(&mut self) -> VlcResult<Vec<AddonPtr>>;
    fn gather(&mut self, uri: Option<&str>) -> VlcResult<()>;
    fn install(&mut self, uuid: AddonUuid) -> VlcResult<()>;
    fn remove(&mut self, uuid: AddonUuid) -> VlcResult<()>;
}

/// Default in-memory `addons_manager_t` backend tracking queued/installed entries.
#[derive(Debug, Default)]
pub struct InMemoryAddonsManager {
    pub catalog: Vec<AddonPtr>,
    pub gathered_uris: Vec<Option<String>>,
    pub installed_uuids: Vec<AddonUuid>,
    pub removed_uuids: Vec<AddonUuid>,
}

impl AddonsManagerBackend for InMemoryAddonsManager {
    fn load_catalog(&mut self) -> VlcResult<Vec<AddonPtr>> {
        Ok(self.catalog.clone())
    }

    fn gather(&mut self, uri: Option<&str>) -> VlcResult<()> {
        self.gathered_uris.push(uri.map(ToOwned::to_owned));
        Ok(())
    }

    fn install(&mut self, uuid: AddonUuid) -> VlcResult<()> {
        self.installed_uuids.push(uuid);
        for entry in &self.catalog {
            if let Ok(mut guard) = entry.lock() {
                if guard.uuid == uuid {
                    guard.state = AddonState::Installing;
                }
            }
        }
        Ok(())
    }

    fn remove(&mut self, uuid: AddonUuid) -> VlcResult<()> {
        self.removed_uuids.push(uuid);
        for entry in &self.catalog {
            if let Ok(mut guard) = entry.lock() {
                if guard.uuid == uuid {
                    guard.state = AddonState::Uninstalling;
                }
            }
        }
        Ok(())
    }
}

/// Format an `AddonUuid` using VLC's `addons_uuid_to_psz` layout (`vlc_addons.h`).
pub fn addons_uuid_to_psz(uuid: &AddonUuid) -> String {
    let mut out = String::with_capacity(ADDON_UUID_PSZ_SIZE);
    for (i, byte) in uuid.iter().enumerate() {
        if i == 4 || i == 7 || i == 9 || i == 11 {
            out.push('-');
        }
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

/// Parse an `ADDON_UUID_PSZ_SIZE` formatted UUID string into `AddonUuid` (`addons_uuid_read`).
pub fn addons_uuid_read(psz_uuid: &str) -> Option<AddonUuid> {
    let bytes = psz_uuid.as_bytes();
    if bytes.len() < ADDON_UUID_PSZ_SIZE {
        return None;
    }
    let mut out = [0u8; ADDON_UUID_SIZE];
    let mut i = 0usize;
    let mut j = 0usize;
    while i < ADDON_UUID_PSZ_SIZE && j < ADDON_UUID_SIZE {
        if bytes[i] == b'-' {
            i += 1;
            if i + 1 >= bytes.len() {
                return None;
            }
        }
        if i + 2 > bytes.len() {
            return None;
        }
        let hex = std::str::from_utf8(&bytes[i..i + 2]).ok()?;
        out[j] = u8::from_str_radix(hex, 16).ok()?;
        j += 1;
        i += 2;
    }
    if j == ADDON_UUID_SIZE {
        Some(out)
    } else {
        None
    }
}

/// Pure-Rust RFC 4648 base64 decoder for `addon->psz_image_data`.
fn decode_base64(input: &str) -> VlcResult<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.len() % 4 != 0 {
        return Err(VlcError::InvalidArg("invalid base64 length".to_owned()));
    }

    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.chunks_exact(4) {
        let a = val(chunk[0])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_owned()))?;
        let b = val(chunk[1])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_owned()))?;
        out.push((a << 2) | (b >> 4));

        if chunk[2] != b'=' {
            let c = val(chunk[2])
                .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_owned()))?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])
                    .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_owned()))?;
                out.push((c << 6) | d);
            }
        } else if chunk[3] != b'=' {
            return Err(VlcError::InvalidArg("invalid base64 padding".to_owned()));
        }
    }
    Ok(out)
}

fn path_to_file_url(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    if raw.starts_with('/') {
        format!("file://{raw}")
    } else {
        format!("file:///{raw}")
    }
}

/// Snapshot item wrapping an `AddonPtr` (`AddonItem` in `addonsmodel.cpp`).
#[derive(Debug, Clone)]
pub struct AddonItem {
    pub uuid: AddonUuid,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub author: String,
    pub source_url: String,
    pub artwork_url: String,
    pub entry: AddonPtr,
}

impl AddonItem {
    /// Construct an `AddonItem` by locking `addon` and resolving its thumbnail/artwork URL.
    pub fn from_entry(addon: AddonPtr, cache_dir: Option<&Path>) -> VlcResult<Self> {
        let guard = addon
            .lock()
            .map_err(|_| VlcError::Generic("addon entry mutex poisoned".to_owned()))?;

        let name = guard.name.clone();
        let summary = guard.summary.trim().to_owned();
        let description = guard.description.trim().to_owned();
        let author = guard.author.clone();
        let source_url = guard.source_uri.clone();
        let uuid = guard.uuid;

        let artwork_url = if let Some(image_b64) = guard.image_data.as_deref() {
            if let Some(base_dir) = cache_dir {
                let cover_dir = base_dir.join("art").join("qt-addon-covers");
                let _ = fs::create_dir_all(&cover_dir);
                let uuid_str = addons_uuid_to_psz(&uuid);
                let filename = format!("addon_thumbnail_{uuid_str}.png");
                let abs_path = cover_dir.join(filename);
                if !abs_path.exists() {
                    if let Ok(decoded) = decode_base64(image_b64) {
                        let _ = fs::write(&abs_path, decoded);
                    }
                }
                path_to_file_url(&abs_path)
            } else if (guard.flags & ADDON_BROKEN) != 0 {
                ARTWORK_BROKEN_URL.to_owned()
            } else {
                ARTWORK_DEFAULT_URL.to_owned()
            }
        } else if (guard.flags & ADDON_BROKEN) != 0 {
            ARTWORK_BROKEN_URL.to_owned()
        } else {
            ARTWORK_DEFAULT_URL.to_owned()
        };

        drop(guard);

        Ok(Self {
            uuid,
            name,
            summary,
            description,
            author,
            source_url,
            artwork_url,
            entry: addon,
        })
    }
}

pub type AddonItemPtr = Arc<AddonItem>;
pub type AddonItemList = Vec<AddonItemPtr>;

/// `ListCache<AddonItemPtr>::compareItems` specialization.
pub fn compare_addon_items(a: &AddonItemPtr, b: &AddonItemPtr) -> bool {
    a.uuid == b.uuid
}

/// Pure-Rust list cache mirroring `ListCache<AddonItemPtr>` used by `LocalListBaseModelPrivate`.
#[derive(Debug, Default)]
pub struct AddonListCache {
    items: AddonItemList,
    valid: bool,
}

impl AddonListCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn invalidate(&mut self) {
        self.valid = false;
    }

    pub fn is_valid(&self) -> bool {
        self.valid
    }

    pub fn set_items(&mut self, items: AddonItemList) {
        self.items = items;
        self.valid = true;
    }

    pub fn update_item(&mut self, updated: AddonItemPtr) -> bool {
        for slot in &mut self.items {
            if compare_addon_items(slot, &updated) {
                *slot = updated;
                return true;
            }
        }
        false
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, row: usize) -> Option<&AddonItemPtr> {
        self.items.get(row)
    }

    pub fn items(&self) -> &[AddonItemPtr] {
        &self.items
    }
}

/// Private state mirroring `AddonsModelPrivate`.
pub struct AddonsModelPrivate {
    pub ctx: Option<AddonsContext>,
    pub manager: Box<dyn AddonsManagerBackend>,
    pub items: AddonItemList,
    pub cache: AddonListCache,
    pub type_filter: AddonType,
    pub state_filter: AddonState,
    pub search_pattern: String,
    pub sort_order: SortOrder,
    pub loading: bool,
    pub qml_initializing: bool,
    pub revision: u64,
    pub signals: Vec<ModelSignal>,
}

impl Default for AddonsModelPrivate {
    fn default() -> Self {
        Self {
            ctx: None,
            manager: Box::new(InMemoryAddonsManager::default()),
            items: Vec::new(),
            cache: AddonListCache::new(),
            type_filter: AddonType::None,
            state_filter: AddonState::None,
            search_pattern: String::new(),
            sort_order: SortOrder::Ascending,
            loading: false,
            qml_initializing: false,
            revision: 0,
            signals: Vec::new(),
        }
    }
}

impl AddonsModelPrivate {
    pub fn new(manager: Box<dyn AddonsManagerBackend>) -> Self {
        Self {
            manager,
            ..Self::default()
        }
    }

    fn ensure_cache(&mut self) {
        if !self.cache.is_valid() {
            let mut filtered = self.get_model_data(&self.search_pattern);
            let order = self.sort_order;
            filtered.sort_by(|a, b| match order {
                SortOrder::Ascending => a.name.cmp(&b.name),
                SortOrder::Descending => b.name.cmp(&a.name),
            });
            self.cache.set_items(filtered);
        }
    }

    pub fn get_item_for_row(&mut self, row: usize) -> Option<AddonItemPtr> {
        self.ensure_cache();
        self.cache.get(row).cloned()
    }

    pub fn gather_repository(&mut self, uri: Option<&str>) -> bool {
        self.loading = true;
        self.signals.push(ModelSignal::LoadingChanged);
        self.manager.gather(uri).is_ok()
    }

    pub fn initialize_model(&mut self) -> bool {
        if self.qml_initializing || self.ctx.is_none() {
            return false;
        }
        self.items.clear();
        self.cache.invalidate();
        self.signals.push(ModelSignal::LoadingChanged);

        let cache_dir = self.ctx.as_ref().and_then(|c| c.cache_dir.clone());
        if let Ok(entries) = self.manager.load_catalog() {
            for entry in entries {
                if let Ok(item) = AddonItem::from_entry(entry, cache_dir.as_deref()) {
                    self.items.push(Arc::new(item));
                }
            }
        }

        self.revision += 1;
        self.loading = false;
        self.signals.push(ModelSignal::LoadingChanged);
        true
    }

    pub fn get_sort_compare(&self) -> fn(&AddonItemPtr, &AddonItemPtr) -> Ordering {
        match self.sort_order {
            SortOrder::Descending => |a, b| b.name.cmp(&a.name),
            SortOrder::Ascending => |a, b| a.name.cmp(&b.name),
        }
    }

    pub fn addon_found(&mut self, addon: AddonPtr) {
        let cache_dir = self.ctx.as_ref().and_then(|c| c.cache_dir.as_deref());
        if let Ok(item) = AddonItem::from_entry(addon, cache_dir) {
            self.items.push(Arc::new(item));
            self.cache.invalidate();
        }
    }

    pub fn addon_changed(&mut self, addon: AddonPtr) {
        let cache_dir = self.ctx.as_ref().and_then(|c| c.cache_dir.as_deref());
        if let Ok(item) = AddonItem::from_entry(addon, cache_dir) {
            let arc_item = Arc::new(item);
            for slot in &mut self.items {
                if compare_addon_items(slot, &arc_item) {
                    *slot = Arc::clone(&arc_item);
                    break;
                }
            }
            self.cache.update_item(arc_item);
            self.revision += 1;
            self.invalidate_cache();
        }
    }

    pub fn discovery_ended(&mut self) {
        self.loading = false;
        self.signals.push(ModelSignal::LoadingChanged);
        self.revision += 1;
        self.invalidate_cache();
    }

    pub fn invalidate_cache(&mut self) {
        self.cache.invalidate();
        self.signals.push(ModelSignal::ModelReset);
    }

    /// Filter `m_items` by `state_filter`, `type_filter`, and case-insensitive `pattern`.
    pub fn get_model_data(&self, pattern: &str) -> AddonItemList {
        if pattern.is_empty()
            && self.type_filter == AddonType::None
            && self.state_filter == AddonState::None
        {
            return self.items.clone();
        }

        let needle = pattern.to_lowercase();
        let type_filter = self.type_filter;
        let state_filter = self.state_filter;

        self.items
            .iter()
            .filter(|item| {
                let Ok(guard) = item.entry.lock() else {
                    return false;
                };
                if state_filter != AddonState::None && guard.state != state_filter {
                    return false;
                }
                if type_filter != AddonType::None && guard.addon_type != type_filter {
                    return false;
                }
                if needle.is_empty() {
                    true
                } else {
                    item.name.to_lowercase().contains(&needle)
                }
            })
            .cloned()
            .collect()
    }
}

/// Qt-style `AddonsModel` wrapping `AddonsModelPrivate`.
pub struct AddonsModel {
    d: AddonsModelPrivate,
}

impl Default for AddonsModel {
    fn default() -> Self {
        Self::new()
    }
}

impl AddonsModel {
    pub fn new() -> Self {
        Self {
            d: AddonsModelPrivate::default(),
        }
    }

    pub fn with_manager(manager: Box<dyn AddonsManagerBackend>) -> Self {
        Self {
            d: AddonsModelPrivate::new(manager),
        }
    }

    pub fn row_count(&mut self) -> usize {
        if self.d.ctx.is_none() {
            return 0;
        }
        self.d.ensure_cache();
        self.d.cache.len()
    }

    pub fn data(&mut self, row: usize, role: i32) -> Option<AddonVariant> {
        self.d.ctx.as_ref()?;
        let item = self.d.get_item_for_row(row)?;

        if role == QT_DISPLAY_ROLE || role == AddonRole::Name as i32 {
            return Some(AddonVariant::String(item.name.clone()));
        }
        if role == QT_DECORATION_ROLE {
            return Some(AddonVariant::String(item.artwork_url.clone()));
        }

        let parsed = AddonRole::from_i32(role);
        match parsed {
            Some(AddonRole::Author) => Some(AddonVariant::String(item.author.clone())),
            Some(AddonRole::Summary) => Some(AddonVariant::String(item.summary.clone())),
            Some(AddonRole::Description) => Some(AddonVariant::String(item.description.clone())),
            Some(AddonRole::Uuid) => Some(AddonVariant::Bytes(item.uuid.to_vec())),
            Some(AddonRole::Artwork) => {
                let _guard = item.entry.lock().ok()?;
                Some(AddonVariant::String(item.artwork_url.clone()))
            }
            Some(AddonRole::Downloads) | Some(AddonRole::DownloadCount) => {
                let guard = item.entry.lock().ok()?;
                Some(AddonVariant::I64(guard.downloads))
            }
            Some(AddonRole::Score) => {
                let guard = item.entry.lock().ok()?;
                Some(AddonVariant::I32(guard.score))
            }
            Some(AddonRole::State) => {
                let guard = item.entry.lock().ok()?;
                Some(AddonVariant::State(guard.state))
            }
            Some(AddonRole::Type) => {
                let guard = item.entry.lock().ok()?;
                Some(AddonVariant::Type(guard.addon_type))
            }
            Some(AddonRole::Link) => {
                let guard = item.entry.lock().ok()?;
                Some(AddonVariant::String(guard.source_uri.clone()))
            }
            Some(AddonRole::AddonVersion) => {
                let guard = item.entry.lock().ok()?;
                Some(AddonVariant::String(guard.version.clone()))
            }
            Some(AddonRole::Filename) => {
                let guard = item.entry.lock().ok()?;
                let list = guard.files.iter().map(|f| f.filename.clone()).collect();
                Some(AddonVariant::StringList(list))
            }
            Some(AddonRole::Broken) => {
                let guard = item.entry.lock().ok()?;
                Some(AddonVariant::Bool((guard.flags & ADDON_BROKEN) != 0))
            }
            Some(AddonRole::Manageable) => {
                let guard = item.entry.lock().ok()?;
                Some(AddonVariant::Bool((guard.flags & ADDON_MANAGEABLE) != 0))
            }
            Some(AddonRole::Updatable) => {
                let guard = item.entry.lock().ok()?;
                Some(AddonVariant::Bool((guard.flags & ADDON_UPDATABLE) != 0))
            }
            _ if role == QT_TOOLTIP_ROLE => {
                let guard = item.entry.lock().ok()?;
                if (guard.flags & ADDON_MANAGEABLE) == 0 {
                    Some(AddonVariant::String(UNMANAGEABLE_TOOLTIP.to_owned()))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn set_data(&mut self, row: usize, value: &AddonVariant, role: i32) -> bool {
        if role == AddonRole::State as i32 {
            if let AddonVariant::State(state) = value {
                match state {
                    AddonState::Installing => self.install_service(row),
                    AddonState::Uninstalling => self.remove_service(row),
                    _ => {}
                }
            }
        }
        true
    }

    pub fn flags(&mut self, row: usize) -> ItemFlags {
        let mut qt_flags = ItemFlags::default();
        let Some(item) = self.d.get_item_for_row(row) else {
            return qt_flags;
        };

        if let Ok(guard) = item.entry.lock() {
            if guard.state == AddonState::Installing || guard.state == AddonState::Uninstalling {
                qt_flags.remove(ItemFlags::ITEM_IS_ENABLED);
            }
        }
        qt_flags.insert(ItemFlags::ITEM_IS_EDITABLE);
        qt_flags
    }

    pub fn role_names() -> HashMap<i32, &'static str> {
        HashMap::from([
            (AddonRole::Name as i32, "name"),
            (AddonRole::Author as i32, "author"),
            (AddonRole::Summary as i32, "summary"),
            (AddonRole::Description as i32, "description"),
            (AddonRole::Downloads as i32, "downloads"),
            (AddonRole::Score as i32, "score"),
            (AddonRole::State as i32, "state"),
            (AddonRole::Artwork as i32, "artwork"),
            (AddonRole::Type as i32, "type"),
            (AddonRole::Link as i32, "link"),
            (AddonRole::Filename as i32, "filename"),
            (AddonRole::AddonVersion as i32, "version"),
            (AddonRole::Uuid as i32, "uuid"),
            (AddonRole::DownloadCount as i32, "downloadCount"),
            (AddonRole::Broken as i32, "broken"),
            (AddonRole::Manageable as i32, "manageable"),
            (AddonRole::Updatable as i32, "updatable"),
        ])
    }

    pub fn install_service(&mut self, idx: usize) {
        let Some(item) = self.d.get_item_for_row(idx) else {
            return;
        };
        let _ = self.d.manager.install(item.uuid);
    }

    pub fn remove_service(&mut self, idx: usize) {
        let Some(item) = self.d.get_item_for_row(idx) else {
            return;
        };
        let _ = self.d.manager.remove(item.uuid);
    }

    pub fn load_from_default_repository(&mut self) -> bool {
        self.d.gather_repository(Some(DEFAULT_ADDONS_REPO_URI))
    }

    pub fn load_from_external_repository(&mut self, uri: &str) -> bool {
        self.d.gather_repository(Some(uri))
    }

    pub fn set_ctx(&mut self, ctx: AddonsContext) {
        if self.d.ctx.as_ref() == Some(&ctx) {
            return;
        }
        self.d.ctx = Some(ctx);
        self.d.initialize_model();
        self.d.signals.push(ModelSignal::CtxChanged);
    }

    pub fn get_ctx(&self) -> Option<&AddonsContext> {
        self.d.ctx.as_ref()
    }

    pub fn get_type_filter(&self) -> AddonType {
        self.d.type_filter
    }

    pub fn set_type_filter(&mut self, addon_type: AddonType) {
        if addon_type == self.d.type_filter {
            return;
        }
        self.d.type_filter = addon_type;
        self.d.revision += 1;
        self.d.invalidate_cache();
        self.d.signals.push(ModelSignal::TypeFilterChanged);
    }

    pub fn get_state_filter(&self) -> AddonState {
        self.d.state_filter
    }

    pub fn set_state_filter(&mut self, state: AddonState) {
        if state == self.d.state_filter {
            return;
        }
        self.d.state_filter = state;
        self.d.revision += 1;
        self.d.invalidate_cache();
        self.d.signals.push(ModelSignal::StateFilterChanged);
    }

    pub fn set_search_pattern(&mut self, pattern: impl Into<String>) {
        let pattern = pattern.into();
        if pattern == self.d.search_pattern {
            return;
        }
        self.d.search_pattern = pattern;
        self.d.revision += 1;
        self.d.invalidate_cache();
    }

    pub fn set_sort_order(&mut self, order: SortOrder) {
        if order == self.d.sort_order {
            return;
        }
        self.d.sort_order = order;
        self.d.revision += 1;
        self.d.invalidate_cache();
    }

    pub fn is_loading(&self) -> bool {
        self.d.loading
    }

    pub fn revision(&self) -> u64 {
        self.d.revision
    }

    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.d.signals)
    }

    pub fn on_addon_found(&mut self, addon: AddonPtr) {
        self.d.addon_found(addon);
    }

    pub fn on_addon_changed(&mut self, addon: AddonPtr) {
        self.d.addon_changed(addon);
    }

    pub fn on_discovery_ended(&mut self) {
        self.d.discovery_ended();
    }

    pub const fn get_label_for_type(addon_type: AddonType) -> &'static str {
        match addon_type {
            AddonType::Skin2 => "Skins",
            AddonType::PlaylistParser => "Playlist parsers",
            AddonType::ServiceDiscovery => "Service Discovery",
            AddonType::Interface => "Interfaces",
            AddonType::Meta => "Art and meta fetchers",
            AddonType::Extension => "Extensions",
            _ => "Unknown",
        }
    }

    pub const fn get_color_for_type(addon_type: AddonType) -> Option<RgbColor> {
        match addon_type {
            AddonType::Extension => Some(RgbColor::new(0xDB, 0xC5, 0x40)),
            AddonType::PlaylistParser => Some(RgbColor::new(0x36, 0xBB, 0x59)),
            AddonType::ServiceDiscovery => Some(RgbColor::new(0xDB, 0x52, 0x40)),
            AddonType::Skin2 => Some(RgbColor::new(0x8B, 0xD6, 0xFC)),
            AddonType::Interface => Some(RgbColor::new(0x00, 0x13, 0x85)),
            AddonType::Meta => Some(RgbColor::new(0xCD, 0x23, 0xBF)),
            AddonType::Plugin | AddonType::Unknown | AddonType::Other | AddonType::None => None,
        }
    }

    pub const fn get_icon_for_type(addon_type: AddonType) -> &'static str {
        match addon_type {
            AddonType::Extension => "qrc:///addons/addon_yellow.svg",
            AddonType::PlaylistParser => "qrc:///addons/addon_green.svg",
            AddonType::ServiceDiscovery => "qrc:///addons/addon_red.svg",
            AddonType::Skin2 => "qrc:///addons/addon_cyan.svg",
            AddonType::Interface => "qrc:///addons/addon_blue.svg",
            AddonType::Meta => "qrc:///addons/addon_magenta.svg",
            _ => "qrc:///addons/addon_default.svg",
        }
    }

    pub const fn get_max_score() -> i32 {
        ADDON_MAX_SCORE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(
        id: u8,
        name: &str,
        addon_type: AddonType,
        state: AddonState,
        flags: u32,
    ) -> AddonPtr {
        let mut uuid = [0u8; ADDON_UUID_SIZE];
        uuid[0] = id;
        uuid[15] = id;
        Arc::new(Mutex::new(AddonEntryData {
            addon_type,
            state,
            flags,
            uuid,
            name: name.to_owned(),
            summary: format!("  Summary for {name}  "),
            description: format!("\nDetailed {name}\n"),
            author: "VideoLAN".to_owned(),
            source_uri: format!("https://addons.videolan.org/{id}"),
            image_uri: String::new(),
            image_data: None,
            version: "1.2.3".to_owned(),
            downloads: 4200,
            score: 450,
            source_module: "repo".to_owned(),
            archive_uri: String::new(),
            files: vec![AddonFile {
                filetype: addon_type,
                download_uri: "https://addons.videolan.org/file.lua".to_owned(),
                filename: "plugin.lua".to_owned(),
            }],
        }))
    }

    #[test]
    fn type_presentation_metadata_and_constants() {
        assert_eq!(AddonsModel::get_max_score(), 500);
        assert_eq!(AddonsModel::get_label_for_type(AddonType::Skin2), "Skins");
        assert_eq!(
            AddonsModel::get_label_for_type(AddonType::Meta),
            "Art and meta fetchers"
        );
        assert_eq!(
            AddonsModel::get_color_for_type(AddonType::Extension),
            Some(RgbColor::new(0xDB, 0xC5, 0x40))
        );
        assert_eq!(AddonsModel::get_color_for_type(AddonType::Plugin), None);
        assert_eq!(
            AddonsModel::get_icon_for_type(AddonType::ServiceDiscovery),
            "qrc:///addons/addon_red.svg"
        );
        assert_eq!(
            AddonsModel::get_icon_for_type(AddonType::Other),
            "qrc:///addons/addon_default.svg"
        );
        assert_eq!(AddonsModel::role_names().len(), 17);
    }

    #[test]
    fn uuid_round_trip_and_base64_decode() {
        let uuid: AddonUuid = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x10, 0x32, 0x54, 0x76, 0x98, 0xba,
            0xdc, 0xfe,
        ];
        let formatted = addons_uuid_to_psz(&uuid);
        assert_eq!(formatted.len(), ADDON_UUID_PSZ_SIZE);
        assert_eq!(addons_uuid_read(&formatted), Some(uuid));
        assert_eq!(decode_base64("SGVsbG8=").unwrap(), b"Hello");
    }

    #[test]
    fn filtering_sorting_data_and_flags() {
        let e1 = make_entry(
            1,
            "Zeta Skin",
            AddonType::Skin2,
            AddonState::Installed,
            ADDON_MANAGEABLE,
        );
        let e2 = make_entry(
            2,
            "Alpha Parser",
            AddonType::PlaylistParser,
            AddonState::Installing,
            ADDON_BROKEN,
        );
        let e3 = make_entry(
            3,
            "Beta Extension",
            AddonType::Extension,
            AddonState::NotInstalled,
            ADDON_MANAGEABLE | ADDON_UPDATABLE,
        );

        let manager = InMemoryAddonsManager {
            catalog: vec![e1, e2, e3],
            ..Default::default()
        };
        let mut model = AddonsModel::with_manager(Box::new(manager));
        assert_eq!(model.row_count(), 0);

        model.set_ctx(AddonsContext::default());
        assert_eq!(model.row_count(), 3);

        // Ascending alphabetical order: Alpha Parser (row 0), Beta Extension (row 1), Zeta Skin (row 2)
        assert_eq!(
            model.data(0, AddonRole::Name as i32),
            Some(AddonVariant::String("Alpha Parser".to_owned()))
        );
        assert_eq!(
            model.data(0, AddonRole::Artwork as i32),
            Some(AddonVariant::String(ARTWORK_BROKEN_URL.to_owned()))
        );
        assert_eq!(
            model.data(0, QT_TOOLTIP_ROLE),
            Some(AddonVariant::String(UNMANAGEABLE_TOOLTIP.to_owned()))
        );
        assert!(!model.flags(0).contains(ItemFlags::ITEM_IS_ENABLED));
        assert!(model.flags(0).contains(ItemFlags::ITEM_IS_EDITABLE));

        assert!(model.flags(1).contains(ItemFlags::ITEM_IS_ENABLED));
        assert_eq!(
            model.data(1, AddonRole::Summary as i32),
            Some(AddonVariant::String("Summary for Beta Extension".to_owned()))
        );
        assert_eq!(
            model.data(1, AddonRole::Filename as i32),
            Some(AddonVariant::StringList(vec!["plugin.lua".to_owned()]))
        );

        // Filter by type and pattern
        model.set_type_filter(AddonType::Skin2);
        assert_eq!(model.row_count(), 1);
        assert_eq!(
            model.data(0, AddonRole::Name as i32),
            Some(AddonVariant::String("Zeta Skin".to_owned()))
        );

        model.set_type_filter(AddonType::None);
        model.set_search_pattern("beta");
        assert_eq!(model.row_count(), 1);
        assert_eq!(
            model.data(0, AddonRole::Updatable as i32),
            Some(AddonVariant::Bool(true))
        );
    }

    #[test]
    fn lifecycle_and_state_mutations() {
        let e1 = make_entry(
            9,
            "Sample Ext",
            AddonType::Extension,
            AddonState::NotInstalled,
            ADDON_MANAGEABLE,
        );
        let manager = InMemoryAddonsManager {
            catalog: vec![Arc::clone(&e1)],
            ..Default::default()
        };
        let mut model = AddonsModel::with_manager(Box::new(manager));
        model.set_ctx(AddonsContext::default());
        assert!(model.load_from_default_repository());
        assert!(model.is_loading());

        assert!(model.set_data(
            0,
            &AddonVariant::State(AddonState::Installing),
            AddonRole::State as i32
        ));
        assert_eq!(
            model.data(0, AddonRole::State as i32),
            Some(AddonVariant::State(AddonState::Installing))
        );

        if let Ok(mut guard) = e1.lock() {
            guard.state = AddonState::Installed;
        }
        model.on_addon_changed(Arc::clone(&e1));
        model.on_discovery_ended();
        assert!(!model.is_loading());
        assert_eq!(
            model.data(0, AddonRole::State as i32),
            Some(AddonVariant::State(AddonState::Installed))
        );
    }
}
