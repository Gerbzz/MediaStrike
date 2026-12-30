//! Pure-Rust port of `videolan/vlc` header `modules/gui/qt/network/addonsmodel.hpp`.
//!
//! Copyright (C) 2020 VLC authors and VideoLAN
//! Upstream provenance: `modules/gui/qt/network/addonsmodel.hpp`
//! Licensed under GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// QML element name registered via `QML_NAMED_ELEMENT(ServicesDiscoveryModel)`.
pub const QML_NAMED_ELEMENT: &str = "ServicesDiscoveryModel";

/// Base value for `Qt::UserRole` (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Standard Qt item roles handled by `AddonsModel::data`.
pub const QT_DISPLAY_ROLE: i32 = 0;
pub const QT_DECORATION_ROLE: i32 = 1;
pub const QT_TOOLTIP_ROLE: i32 = 3;

/// Maximum addon score (`ADDON_MAX_SCORE = 5 * 100`).
pub const ADDON_MAX_SCORE: i32 = 5 * 100;

/// Binary UUID byte length (`ADDON_UUID_SIZE`).
pub const ADDON_UUID_SIZE: usize = 16;

/// Default VLC addons repository URI used by `loadFromDefaultRepository()`.
pub const DEFAULT_REPOSITORY_URI: &str = "repo://";

/// Addon flag bits matching `addon_flags_t` in `vlc_addons.h`.
pub const ADDON_BROKEN: u32 = 1 << 0;
pub const ADDON_MANAGEABLE: u32 = 1 << 1;
pub const ADDON_UPDATABLE: u32 = 1 << 2;

/// Qt `Qt::ItemFlag` bitmask equivalents used by `AddonsModel::flags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    pub const NO_ITEM_FLAGS: u32 = 0;
    pub const ITEM_IS_SELECTABLE: u32 = 1 << 0;
    pub const ITEM_IS_EDITABLE: u32 = 1 << 1;
    pub const ITEM_IS_DRAG_ENABLED: u32 = 1 << 2;
    pub const ITEM_IS_DROP_ENABLED: u32 = 1 << 3;
    pub const ITEM_IS_USER_CHECKABLE: u32 = 1 << 4;
    pub const ITEM_IS_ENABLED: u32 = 1 << 5;

    pub const fn new(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    pub const fn insert(self, flag: u32) -> Self {
        Self(self.0 | flag)
    }

    pub const fn remove(self, flag: u32) -> Self {
        Self(self.0 & !flag)
    }
}

/// RGBA color value returned by `AddonsModel::getColorForType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AddonColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
    pub valid: bool,
}

impl AddonColor {
    pub const fn invalid() -> Self {
        Self {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
            valid: false,
        }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r,
            g,
            b,
            a: 255,
            valid: true,
        }
    }
}

/// Equivalent to `AddonsModel::State` (`addon_state_t` + `STATE_NONE`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum State {
    NotInstalled = 0,
    Installing = 1,
    Installed = 2,
    Uninstalling = 3,
    /// Not defined in `addon_state_t`; disables state filtering.
    #[default]
    None = 4,
}

impl State {
    pub const STATE_NOTINSTALLED: Self = Self::NotInstalled;
    pub const STATE_INSTALLING: Self = Self::Installing;
    pub const STATE_INSTALLED: Self = Self::Installed;
    pub const STATE_UNINSTALLING: Self = Self::Uninstalling;
    pub const STATE_NONE: Self = Self::None;

    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::NotInstalled),
            1 => Some(Self::Installing),
            2 => Some(Self::Installed),
            3 => Some(Self::Uninstalling),
            4 => Some(Self::None),
            _ => None,
        }
    }
}

/// Equivalent to `AddonsModel::Role`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Role {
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
    /// `ADDON_VERSION` (`VERSION` conflicts with `config.h` define in C++).
    AddonVersion = QT_USER_ROLE + 12,
    Uuid = QT_USER_ROLE + 13,
    DownloadCount = QT_USER_ROLE + 14,
    Broken = QT_USER_ROLE + 15,
    Manageable = QT_USER_ROLE + 16,
    Updatable = QT_USER_ROLE + 17,
}

impl Role {
    pub const NAME: Self = Self::Name;
    pub const AUTHOR: Self = Self::Author;
    pub const SUMMARY: Self = Self::Summary;
    pub const DESCRIPTION: Self = Self::Description;
    pub const DOWNLOADS: Self = Self::Downloads;
    pub const SCORE: Self = Self::Score;
    pub const STATE: Self = Self::State;
    pub const TYPE: Self = Self::Type;
    pub const ARTWORK: Self = Self::Artwork;
    pub const LINK: Self = Self::Link;
    pub const FILENAME: Self = Self::Filename;
    pub const ADDON_VERSION: Self = Self::AddonVersion;
    pub const UUID: Self = Self::Uuid;
    pub const DOWNLOAD_COUNT: Self = Self::DownloadCount;
    pub const BROKEN: Self = Self::Broken;
    pub const MANAGEABLE: Self = Self::Manageable;
    pub const UPDATABLE: Self = Self::Updatable;

    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        const R_NAME: i32 = Role::Name as i32;
        const R_AUTHOR: i32 = Role::Author as i32;
        const R_SUMMARY: i32 = Role::Summary as i32;
        const R_DESCRIPTION: i32 = Role::Description as i32;
        const R_DOWNLOADS: i32 = Role::Downloads as i32;
        const R_SCORE: i32 = Role::Score as i32;
        const R_STATE: i32 = Role::State as i32;
        const R_TYPE: i32 = Role::Type as i32;
        const R_ARTWORK: i32 = Role::Artwork as i32;
        const R_LINK: i32 = Role::Link as i32;
        const R_FILENAME: i32 = Role::Filename as i32;
        const R_ADDON_VERSION: i32 = Role::AddonVersion as i32;
        const R_UUID: i32 = Role::Uuid as i32;
        const R_DOWNLOAD_COUNT: i32 = Role::DownloadCount as i32;
        const R_BROKEN: i32 = Role::Broken as i32;
        const R_MANAGEABLE: i32 = Role::Manageable as i32;
        const R_UPDATABLE: i32 = Role::Updatable as i32;

        match value {
            R_NAME => Some(Self::Name),
            R_AUTHOR => Some(Self::Author),
            R_SUMMARY => Some(Self::Summary),
            R_DESCRIPTION => Some(Self::Description),
            R_DOWNLOADS => Some(Self::Downloads),
            R_SCORE => Some(Self::Score),
            R_STATE => Some(Self::State),
            R_TYPE => Some(Self::Type),
            R_ARTWORK => Some(Self::Artwork),
            R_LINK => Some(Self::Link),
            R_FILENAME => Some(Self::Filename),
            R_ADDON_VERSION => Some(Self::AddonVersion),
            R_UUID => Some(Self::Uuid),
            R_DOWNLOAD_COUNT => Some(Self::DownloadCount),
            R_BROKEN => Some(Self::Broken),
            R_MANAGEABLE => Some(Self::Manageable),
            R_UPDATABLE => Some(Self::Updatable),
            _ => None,
        }
    }

    pub const fn qml_name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Author => "author",
            Self::Summary => "summary",
            Self::Description => "description",
            Self::Downloads => "downloads",
            Self::Score => "score",
            Self::State => "state",
            Self::Artwork => "artwork",
            Self::Type => "type",
            Self::Link => "link",
            Self::Filename => "filename",
            Self::AddonVersion => "version",
            Self::Uuid => "uuid",
            Self::DownloadCount => "downloadCount",
            Self::Broken => "broken",
            Self::Manageable => "manageable",
            Self::Updatable => "updatable",
        }
    }
}

/// Equivalent to `AddonsModel::Type` (`addon_type_t` + `TYPE_NONE`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Type {
    Unknown = 0,
    Extension = 1,
    PlaylistParser = 2,
    ServiceDiscovery = 3,
    Skin2 = 4,
    Plugin = 5,
    Interface = 6,
    Meta = 7,
    Other = 8,
    /// Not defined in `addon_type_t`; disables type filtering.
    #[default]
    None = 9,
}

impl Type {
    pub const TYPE_UNKNOWN: Self = Self::Unknown;
    pub const TYPE_EXTENSION: Self = Self::Extension;
    pub const TYPE_PLAYLIST_PARSER: Self = Self::PlaylistParser;
    pub const TYPE_SERVICE_DISCOVERY: Self = Self::ServiceDiscovery;
    pub const TYPE_SKIN2: Self = Self::Skin2;
    pub const TYPE_PLUGIN: Self = Self::Plugin;
    pub const TYPE_INTERFACE: Self = Self::Interface;
    pub const TYPE_META: Self = Self::Meta;
    pub const TYPE_OTHER: Self = Self::Other;
    pub const TYPE_NONE: Self = Self::None;

    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::Extension),
            2 => Some(Self::PlaylistParser),
            3 => Some(Self::ServiceDiscovery),
            4 => Some(Self::Skin2),
            5 => Some(Self::Plugin),
            6 => Some(Self::Interface),
            7 => Some(Self::Meta),
            8 => Some(Self::Other),
            9 => Some(Self::None),
            _ => None,
        }
    }
}

/// Lightweight handle representing `MainCtx*` passed to `AddonsModel::setCtx`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct MainCtx {
    pub id: u64,
    pub interface_name: String,
}

impl MainCtx {
    pub fn new(id: u64, interface_name: impl Into<String>) -> Self {
        Self {
            id,
            interface_name: interface_name.into(),
        }
    }
}

/// Addon entry stored in `AddonsModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddonEntry {
    pub uuid: [u8; ADDON_UUID_SIZE],
    pub name: String,
    pub author: String,
    pub summary: String,
    pub description: String,
    pub source_uri: String,
    pub artwork_uri: String,
    pub version: String,
    pub downloads: i64,
    pub score: i32,
    pub state: State,
    pub addon_type: Type,
    pub flags: u32,
    pub filenames: Vec<String>,
}

impl Default for AddonEntry {
    fn default() -> Self {
        Self {
            uuid: [0u8; ADDON_UUID_SIZE],
            name: String::new(),
            author: String::new(),
            summary: String::new(),
            description: String::new(),
            source_uri: String::new(),
            artwork_uri: String::from(":/addons/addon_default.svg"),
            version: String::new(),
            downloads: 0,
            score: 0,
            state: State::NotInstalled,
            addon_type: Type::Unknown,
            flags: 0,
            filenames: Vec::new(),
        }
    }
}

impl AddonEntry {
    pub fn is_broken(&self) -> bool {
        (self.flags & ADDON_BROKEN) != 0
    }

    pub fn is_manageable(&self) -> bool {
        (self.flags & ADDON_MANAGEABLE) != 0
    }

    pub fn is_updatable(&self) -> bool {
        (self.flags & ADDON_UPDATABLE) != 0
    }

    pub fn default_artwork(&self) -> &'static str {
        if self.is_broken() {
            ":/addons/addon_broken.svg"
        } else {
            ":/addons/addon_default.svg"
        }
    }
}

/// Value returned/accepted by `AddonsModel::data` and `AddonsModel::setData`.
#[derive(Debug, Clone, PartialEq)]
pub enum AddonVariant {
    Invalid,
    Value(VlcValue),
    State(State),
    Type(Type),
    StringList(Vec<String>),
    Bytes(Vec<u8>),
}

impl AddonVariant {
    pub fn is_valid(&self) -> bool {
        !matches!(self, Self::Invalid)
    }

    pub fn as_state(&self) -> Option<State> {
        match self {
            Self::State(s) => Some(*s),
            Self::Value(VlcValue::Int(v)) => i32::try_from(*v).ok().and_then(State::from_i32),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Value(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

impl From<VlcValue> for AddonVariant {
    fn from(val: VlcValue) -> Self {
        Self::Value(val)
    }
}

/// Observable signal counters mirroring Qt `signals:` on `AddonsModel`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ModelSignals {
    pub ctx_changed: u64,
    pub state_filter_changed: u64,
    pub type_filter_changed: u64,
    pub loading_changed: u64,
    pub cache_invalidated: u64,
}

/// Pure-Rust port of `AddonsModel` (`BaseModel` subclass exposed as `ServicesDiscoveryModel`).
#[derive(Debug, Clone)]
pub struct AddonsModel {
    ctx: Option<MainCtx>,
    type_filter: Type,
    state_filter: State,
    search_pattern: String,
    sort_descending: bool,
    loading: bool,
    initialized: bool,
    revision: u64,
    last_gathered_uri: Option<String>,
    items: Vec<AddonEntry>,
    signals: ModelSignals,
}

impl Default for AddonsModel {
    fn default() -> Self {
        Self::new()
    }
}

impl AddonsModel {
    /// Constructs a new `AddonsModel` with `TYPE_NONE` and `STATE_NONE` filters.
    pub fn new() -> Self {
        Self {
            ctx: None,
            type_filter: Type::None,
            state_filter: State::None,
            search_pattern: String::new(),
            sort_descending: false,
            loading: false,
            initialized: false,
            revision: 0,
            last_gathered_uri: None,
            items: Vec::new(),
            signals: ModelSignals::default(),
        }
    }

    /// Returns the `MainCtx` property (`getCtx`).
    pub fn get_ctx(&self) -> Option<&MainCtx> {
        self.ctx.as_ref()
    }

    /// Sets the `MainCtx` property (`setCtx`), initializes the model, and emits `ctxChanged`.
    pub fn set_ctx(&mut self, ctx: MainCtx) {
        if self.ctx.as_ref() == Some(&ctx) {
            return;
        }
        self.ctx = Some(ctx);
        self.initialize_model();
        self.signals.ctx_changed += 1;
    }

    /// Returns the active `State` filter (`getStateFilter`).
    pub fn get_state_filter(&self) -> State {
        self.state_filter
    }

    /// Updates the active `State` filter (`setStateFilter`), invalidates cache, and emits `stateFilterChanged`.
    pub fn set_state_filter(&mut self, state: State) {
        if self.state_filter == state {
            return;
        }
        self.state_filter = state;
        self.revision += 1;
        self.signals.cache_invalidated += 1;
        self.signals.state_filter_changed += 1;
    }

    /// Returns the active `Type` filter (`getTypeFilter`).
    pub fn get_type_filter(&self) -> Type {
        self.type_filter
    }

    /// Updates the active `Type` filter (`setTypeFilter`), invalidates cache, and emits `typeFilterChanged`.
    pub fn set_type_filter(&mut self, addon_type: Type) {
        if self.type_filter == addon_type {
            return;
        }
        self.type_filter = addon_type;
        self.revision += 1;
        self.signals.cache_invalidated += 1;
        self.signals.type_filter_changed += 1;
    }

    /// Returns the maximum addon rating score (`AddonsModel::getMaxScore`).
    pub const fn get_max_score() -> i32 {
        ADDON_MAX_SCORE
    }

    /// Returns the human-readable label for a given addon `Type` (`AddonsModel::getLabelForType`).
    pub const fn get_label_for_type(addon_type: Type) -> &'static str {
        match addon_type {
            Type::Skin2 => "Skins",
            Type::PlaylistParser => "Playlist parsers",
            Type::ServiceDiscovery => "Service Discovery",
            Type::Interface => "Interfaces",
            Type::Meta => "Art and meta fetchers",
            Type::Extension => "Extensions",
            Type::Unknown | Type::Plugin | Type::Other | Type::None => "Unknown",
        }
    }

    /// Returns the badge color for a given addon `Type` (`AddonsModel::getColorForType`).
    pub const fn get_color_for_type(addon_type: Type) -> AddonColor {
        match addon_type {
            Type::Extension => AddonColor::rgb(0xDB, 0xC5, 0x40),
            Type::PlaylistParser => AddonColor::rgb(0x36, 0xBB, 0x59),
            Type::ServiceDiscovery => AddonColor::rgb(0xDB, 0x52, 0x40),
            Type::Skin2 => AddonColor::rgb(0x8B, 0xD6, 0xFC),
            Type::Interface => AddonColor::rgb(0x00, 0x13, 0x85),
            Type::Meta => AddonColor::rgb(0xCD, 0x23, 0xBF),
            Type::Plugin | Type::Unknown | Type::Other | Type::None => AddonColor::invalid(),
        }
    }

    /// Returns the resource icon path for a given addon `Type` (`AddonsModel::getIconForType`).
    pub const fn get_icon_for_type(addon_type: Type) -> &'static str {
        match addon_type {
            Type::Extension => "qrc:///addons/addon_yellow.svg",
            Type::PlaylistParser => "qrc:///addons/addon_green.svg",
            Type::ServiceDiscovery => "qrc:///addons/addon_red.svg",
            Type::Skin2 => "qrc:///addons/addon_cyan.svg",
            Type::Interface => "qrc:///addons/addon_blue.svg",
            Type::Meta => "qrc:///addons/addon_magenta.svg",
            Type::Unknown | Type::Plugin | Type::Other | Type::None => {
                "qrc:///addons/addon_default.svg"
            }
        }
    }

    /// Returns the mapping of QML role IDs to property names (`AddonsModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let roles = [
            Role::Name,
            Role::Author,
            Role::Summary,
            Role::Description,
            Role::Downloads,
            Role::Score,
            Role::State,
            Role::Artwork,
            Role::Type,
            Role::Link,
            Role::Filename,
            Role::AddonVersion,
            Role::Uuid,
            Role::DownloadCount,
            Role::Broken,
            Role::Manageable,
            Role::Updatable,
        ];
        roles
            .into_iter()
            .map(|r| (r.as_i32(), r.qml_name()))
            .collect()
    }

    /// Adds or replaces an addon entry in the backing store.
    pub fn push_addon(&mut self, entry: AddonEntry) {
        if let Some(existing) = self.items.iter_mut().find(|e| e.uuid == entry.uuid) {
            *existing = entry;
        } else {
            self.items.push(entry);
        }
        self.revision += 1;
        self.signals.cache_invalidated += 1;
    }

    /// Sets the case-insensitive name filter pattern.
    pub fn set_search_pattern(&mut self, pattern: impl Into<String>) {
        let next = pattern.into();
        if self.search_pattern != next {
            self.search_pattern = next;
            self.revision += 1;
            self.signals.cache_invalidated += 1;
        }
    }

    pub fn search_pattern(&self) -> &str {
        &self.search_pattern
    }

    /// Sets sort direction by addon name (`Qt::SortOrder`).
    pub fn set_sort_descending(&mut self, descending: bool) {
        if self.sort_descending != descending {
            self.sort_descending = descending;
            self.revision += 1;
            self.signals.cache_invalidated += 1;
        }
    }

    /// Returns visible row indices matching `typeFilter`, `stateFilter`, and `search_pattern`,
    /// sorted by `name`.
    pub fn filtered_indices(&self) -> Vec<usize> {
        let needle = self.search_pattern.to_lowercase();
        let mut indices: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                if self.state_filter != State::None && item.state != self.state_filter {
                    return false;
                }
                if self.type_filter != Type::None && item.addon_type != self.type_filter {
                    return false;
                }
                if !needle.is_empty() && !item.name.to_lowercase().contains(&needle) {
                    return false;
                }
                true
            })
            .map(|(idx, _)| idx)
            .collect();

        indices.sort_by(|&a, &b| {
            let ord = self.items[a].name.cmp(&self.items[b].name);
            if self.sort_descending {
                ord.reverse()
            } else {
                ord
            }
        });
        indices
    }

    pub fn row_count(&self) -> usize {
        self.filtered_indices().len()
    }

    fn item_for_row(&self, row: usize) -> Option<&AddonEntry> {
        let indices = self.filtered_indices();
        indices.get(row).and_then(|&idx| self.items.get(idx))
    }

    fn item_for_row_mut(&mut self, row: usize) -> Option<&mut AddonEntry> {
        let indices = self.filtered_indices();
        let actual_idx = *indices.get(row)?;
        self.items.get_mut(actual_idx)
    }

    /// Equivalent to `AddonsModel::data(const QModelIndex&, int role)`.
    pub fn data(&self, row: usize, role: i32) -> AddonVariant {
        if self.ctx.is_none() {
            return AddonVariant::Invalid;
        }
        let Some(item) = self.item_for_row(row) else {
            return AddonVariant::Invalid;
        };

        if role == QT_DISPLAY_ROLE || role == Role::Name.as_i32() {
            return AddonVariant::Value(VlcValue::String(item.name.clone()));
        }
        if role == QT_TOOLTIP_ROLE {
            if !item.is_manageable() {
                return AddonVariant::Value(VlcValue::String(String::from(
                    "This addon has been installed manually. VLC can't manage it by itself.",
                )));
            }
            return AddonVariant::Invalid;
        }
        if role == QT_DECORATION_ROLE {
            return AddonVariant::Value(VlcValue::String(item.artwork_uri.clone()));
        }

        match Role::from_i32(role) {
            Some(Role::Name) => AddonVariant::Value(VlcValue::String(item.name.clone())),
            Some(Role::Author) => AddonVariant::Value(VlcValue::String(item.author.clone())),
            Some(Role::Summary) => AddonVariant::Value(VlcValue::String(item.summary.clone())),
            Some(Role::Description) => {
                AddonVariant::Value(VlcValue::String(item.description.clone()))
            }
            Some(Role::Downloads) | Some(Role::DownloadCount) => {
                AddonVariant::Value(VlcValue::Int(item.downloads))
            }
            Some(Role::Score) => AddonVariant::Value(VlcValue::Int(i64::from(item.score))),
            Some(Role::State) => AddonVariant::State(item.state),
            Some(Role::Type) => AddonVariant::Type(item.addon_type),
            Some(Role::Artwork) => AddonVariant::Value(VlcValue::String(item.artwork_uri.clone())),
            Some(Role::Link) => AddonVariant::Value(VlcValue::String(item.source_uri.clone())),
            Some(Role::Filename) => AddonVariant::StringList(item.filenames.clone()),
            Some(Role::AddonVersion) => AddonVariant::Value(VlcValue::String(item.version.clone())),
            Some(Role::Uuid) => AddonVariant::Bytes(item.uuid.to_vec()),
            Some(Role::Broken) => AddonVariant::Value(VlcValue::Bool(item.is_broken())),
            Some(Role::Manageable) => AddonVariant::Value(VlcValue::Bool(item.is_manageable())),
            Some(Role::Updatable) => AddonVariant::Value(VlcValue::Bool(item.is_updatable())),
            None => AddonVariant::Invalid,
        }
    }

    /// Equivalent to `AddonsModel::setData(const QModelIndex&, const QVariant&, int role)`.
    pub fn set_data(&mut self, row: usize, value: &AddonVariant, role: i32) -> bool {
        if role == Role::State.as_i32() {
            if let Some(target_state) = value.as_state() {
                if target_state == State::Installing {
                    let _ = self.install_service(row);
                } else if target_state == State::Uninstalling {
                    let _ = self.remove_service(row);
                }
            }
        }
        true
    }

    /// Equivalent to `AddonsModel::flags(const QModelIndex&)`.
    pub fn flags(&self, row: usize) -> ItemFlags {
        let base = ItemFlags::new(ItemFlags::ITEM_IS_SELECTABLE | ItemFlags::ITEM_IS_ENABLED);
        let Some(item) = self.item_for_row(row) else {
            return base;
        };

        let mut flags = base;
        if matches!(item.state, State::Installing | State::Uninstalling) {
            flags = flags.remove(ItemFlags::ITEM_IS_ENABLED);
        }
        flags.insert(ItemFlags::ITEM_IS_EDITABLE)
    }

    /// Invokable `installService(int idx)`: transitions an uninstalled addon into `Installing`.
    pub fn install_service(&mut self, idx: usize) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::NoObj);
        }
        let item = self
            .item_for_row_mut(idx)
            .ok_or_else(|| VlcError::NotFound(format!("addon row {idx} out of range")))?;
        item.state = State::Installing;
        self.revision += 1;
        self.signals.cache_invalidated += 1;
        Ok(())
    }

    /// Invokable `removeService(int idx)`: transitions an installed addon into `Uninstalling`.
    pub fn remove_service(&mut self, idx: usize) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::NoObj);
        }
        let item = self
            .item_for_row_mut(idx)
            .ok_or_else(|| VlcError::NotFound(format!("addon row {idx} out of range")))?;
        item.state = State::Uninstalling;
        self.revision += 1;
        self.signals.cache_invalidated += 1;
        Ok(())
    }

    /// Invokable `loadFromDefaultRepository()`.
    pub fn load_from_default_repository(&mut self) -> VlcResult<()> {
        self.gather_repository(DEFAULT_REPOSITORY_URI)
    }

    /// Invokable `loadFromExternalRepository(QUrl uri)`.
    pub fn load_from_external_repository(&mut self, uri: &str) -> VlcResult<()> {
        if uri.trim().is_empty() {
            return Err(VlcError::InvalidArg(String::from(
                "repository URI must not be empty",
            )));
        }
        self.gather_repository(uri)
    }

    /// Marks asynchronous repository discovery as completed (`discoveryEnded()`).
    pub fn finish_discovery(&mut self) {
        if self.loading {
            self.loading = false;
            self.signals.loading_changed += 1;
            self.revision += 1;
            self.signals.cache_invalidated += 1;
        }
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn last_gathered_uri(&self) -> Option<&str> {
        self.last_gathered_uri.as_deref()
    }

    pub fn signals(&self) -> &ModelSignals {
        &self.signals
    }

    fn initialize_model(&mut self) {
        if self.ctx.is_none() {
            return;
        }
        self.initialized = true;
        self.revision += 1;
        self.loading = false;
        self.signals.loading_changed += 1;
    }

    fn gather_repository(&mut self, uri: &str) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::NoObj);
        }
        self.loading = true;
        self.last_gathered_uri = Some(uri.to_string());
        self.signals.loading_changed += 1;
        Ok(())
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(AddonsModel::get_label_for_type(*self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_match_upstream_discriminants_and_role_names() {
        assert_eq!(State::NotInstalled.as_i32(), 0);
        assert_eq!(State::Installing.as_i32(), 1);
        assert_eq!(State::Installed.as_i32(), 2);
        assert_eq!(State::Uninstalling.as_i32(), 3);
        assert_eq!(State::None.as_i32(), 4);

        assert_eq!(Type::Unknown.as_i32(), 0);
        assert_eq!(Type::Extension.as_i32(), 1);
        assert_eq!(Type::None.as_i32(), 9);

        assert_eq!(Role::Name.as_i32(), QT_USER_ROLE + 1);
        assert_eq!(Role::Updatable.as_i32(), QT_USER_ROLE + 17);
        assert_eq!(AddonsModel::get_max_score(), 500);
        assert_eq!(QML_NAMED_ELEMENT, "ServicesDiscoveryModel");

        let model = AddonsModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), 17);
        assert_eq!(names.get(&Role::AddonVersion.as_i32()), Some(&"version"));
        assert_eq!(
            names.get(&Role::DownloadCount.as_i32()),
            Some(&"downloadCount")
        );
    }

    #[test]
    fn type_metadata_helpers_match_qt_mappings() {
        assert_eq!(
            AddonsModel::get_label_for_type(Type::PlaylistParser),
            "Playlist parsers"
        );
        assert_eq!(
            AddonsModel::get_color_for_type(Type::ServiceDiscovery),
            AddonColor::rgb(0xDB, 0x52, 0x40)
        );
        assert_eq!(
            AddonsModel::get_color_for_type(Type::Other),
            AddonColor::invalid()
        );
        assert_eq!(
            AddonsModel::get_icon_for_type(Type::Meta),
            "qrc:///addons/addon_magenta.svg"
        );
        assert_eq!(
            AddonsModel::get_icon_for_type(Type::Plugin),
            "qrc:///addons/addon_default.svg"
        );
    }

    #[test]
    fn filtering_signals_and_data_roles_work() {
        let mut model = AddonsModel::new();
        assert_eq!(model.data(0, Role::Name.as_i32()), AddonVariant::Invalid);

        model.set_ctx(MainCtx::new(1, "qt"));
        assert!(model.is_initialized());
        assert_eq!(model.signals().ctx_changed, 1);

        model.push_addon(AddonEntry {
            uuid: [1u8; ADDON_UUID_SIZE],
            name: String::from("Alpha Skin"),
            author: String::from("VLC"),
            downloads: 42,
            score: 450,
            state: State::Installed,
            addon_type: Type::Skin2,
            flags: ADDON_MANAGEABLE | ADDON_UPDATABLE,
            ..AddonEntry::default()
        });
        model.push_addon(AddonEntry {
            uuid: [2u8; ADDON_UUID_SIZE],
            name: String::from("Beta Lua"),
            state: State::NotInstalled,
            addon_type: Type::Extension,
            ..AddonEntry::default()
        });

        assert_eq!(model.row_count(), 2);
        model.set_type_filter(Type::Skin2);
        model.set_state_filter(State::Installed);
        assert_eq!(model.row_count(), 1);
        assert_eq!(model.signals().type_filter_changed, 1);
        assert_eq!(model.signals().state_filter_changed, 1);
        assert_eq!(
            model.data(0, Role::Name.as_i32()).as_str(),
            Some("Alpha Skin")
        );
        assert_eq!(
            model.data(0, Role::Updatable.as_i32()),
            AddonVariant::Value(VlcValue::Bool(true))
        );

        let flags = model.flags(0);
        assert!(flags.contains(ItemFlags::ITEM_IS_ENABLED));
        assert!(flags.contains(ItemFlags::ITEM_IS_EDITABLE));
    }

    #[test]
    fn install_remove_and_repository_transitions() {
        let mut model = AddonsModel::new();
        assert!(model.load_from_default_repository().is_err());

        model.set_ctx(MainCtx::new(7, "qt"));
        model.push_addon(AddonEntry {
            uuid: [9u8; ADDON_UUID_SIZE],
            name: String::from("Podcaster"),
            state: State::NotInstalled,
            addon_type: Type::ServiceDiscovery,
            flags: ADDON_MANAGEABLE,
            ..AddonEntry::default()
        });

        assert!(model.set_data(0, &AddonVariant::State(State::Installing), Role::State.as_i32()));
        assert_eq!(
            model.data(0, Role::State.as_i32()),
            AddonVariant::State(State::Installing)
        );
        assert!(!model.flags(0).contains(ItemFlags::ITEM_IS_ENABLED));

        assert!(model.set_data(0, &AddonVariant::State(State::Uninstalling), Role::State.as_i32()));
        assert_eq!(
            model.data(0, Role::State.as_i32()),
            AddonVariant::State(State::Uninstalling)
        );

        assert!(model.load_from_default_repository().is_ok());
        assert_eq!(model.last_gathered_uri(), Some(DEFAULT_REPOSITORY_URI));
        assert!(model.is_loading());
        model.finish_discovery();
        assert!(!model.is_loading());

        assert!(model.load_from_external_repository("").is_err());
        assert!(model
            .load_from_external_repository("https://addons.videolan.org")
            .is_ok());
    }
}
