//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/sd.c`.
//!
//! Upstream provenance:
//! - Source: `modules/lua/libs/sd.c` (Services discovery related Lua functions)
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier, Fabio Ritrovato
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   with core header definitions (`vlc_input_item.h`, `vlc_services_discovery.h`,
//!   `vlc_hash.h`) under `LGPL-2.1-or-later`.
//!
//! This module provides a self-contained, safe pure-Rust implementation of the
//! VLC Lua Services Discovery (`vlc.sd`) bridge, including:
//! - `InputItem` / `InputItemRef` (`input_item_t`) and `NodeHandle` / `ItemHandle`
//!   reference wrappers with double-remove protection and metatable descriptors.
//! - All 23 `vlclua_item_meta` (`set_*`) metadata setters and registry tables.
//! - Item and node construction (`vlclua_sd_create_item`, `vlclua_sd_create_node`)
//!   with options parsing, standard & custom metadata, duration conversion in
//!   microseconds (`VlcTick`), UTF-8 sanitization (`ensure_utf8`), and RFC 1321
//!   MD5 `uiddata` hashing (`"uid"` / `"md5"` info entry).
//! - Services discovery lifecycle callbacks (`add_item`, `add_node`, `remove_item`,
//!   `remove_node`, `add_subitem`, `add_subnode`) and namespace registration
//!   (`luaopen_sd_sd`).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Dummy URI used for node/directory items (`INPUT_ITEM_URI_NOP`).
pub const INPUT_ITEM_URI_NOP: &str = "vlc://nop";

/// Placeholder duration for items with unknown duration (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Known indefinite duration for nodes / continuous sources (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Input option flag indicating a trusted option (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x0002;

/// Input option flag indicating uniqueness (`VLC_INPUT_OPTION_UNIQUE`).
pub const VLC_INPUT_OPTION_UNIQUE: u32 = 0x0100;

/// MD5 raw digest length in bytes (`VLC_HASH_MD5_DIGEST_SIZE`).
pub const VLC_HASH_MD5_DIGEST_SIZE: usize = 16;

/// MD5 hex string buffer size including NUL terminator in C (`VLC_HASH_MD5_DIGEST_HEX_SIZE`).
pub const VLC_HASH_MD5_DIGEST_HEX_SIZE: usize = 33;

/// Lua metatable name for input items.
pub const METATABLE_INPUT_ITEM: &str = "input_item_t";

/// Lua metatable name for services discovery tree nodes.
pub const METATABLE_NODE: &str = "node";

/// Sentinel `__metatable` protection string used in `vlclua_sd_create_item`.
pub const METATABLE_LOCKED_VALUE: &str = "none of your business";

static NEXT_ITEM_ID: AtomicU64 = AtomicU64::new(1);

/// Input item type (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Network locality classification (`enum input_item_net_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemNetType {
    #[default]
    Unknown,
    Net,
    Local,
}

/// Input item option (`ppsz_options` + `optflagv`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputOption {
    pub value: String,
    pub flags: u32,
}

/// Metadata field identifiers matching the 23 `vlclua_item_meta` entries in `sd.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ItemMetaField {
    Title,
    Artist,
    Genre,
    Copyright,
    Album,
    TrackNum,
    Description,
    Rating,
    Date,
    Setting,
    Url,
    Language,
    NowPlaying,
    Publisher,
    EncodedBy,
    ArtworkUrl,
    TrackId,
    TrackTotal,
    Director,
    Season,
    Episode,
    ShowName,
    Actors,
}

impl ItemMetaField {
    /// Returns the lowercase Lua `set_<name>` suffix (without `set_`).
    pub const fn lua_suffix(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
            Self::Genre => "genre",
            Self::Copyright => "copyright",
            Self::Album => "album",
            Self::TrackNum => "tracknum",
            Self::Description => "description",
            Self::Rating => "rating",
            Self::Date => "date",
            Self::Setting => "setting",
            Self::Url => "url",
            Self::Language => "language",
            Self::NowPlaying => "nowplaying",
            Self::Publisher => "publisher",
            Self::EncodedBy => "encodedby",
            Self::ArtworkUrl => "arturl",
            Self::TrackId => "trackid",
            Self::TrackTotal => "tracktotal",
            Self::Director => "director",
            Self::Season => "season",
            Self::Episode => "episode",
            Self::ShowName => "showname",
            Self::Actors => "actors",
        }
    }

    /// Returns the Lua method name (`set_<lowercase>`).
    pub const fn lua_method_name(self) -> &'static str {
        match self {
            Self::Title => "set_title",
            Self::Artist => "set_artist",
            Self::Genre => "set_genre",
            Self::Copyright => "set_copyright",
            Self::Album => "set_album",
            Self::TrackNum => "set_tracknum",
            Self::Description => "set_description",
            Self::Rating => "set_rating",
            Self::Date => "set_date",
            Self::Setting => "set_setting",
            Self::Url => "set_url",
            Self::Language => "set_language",
            Self::NowPlaying => "set_nowplaying",
            Self::Publisher => "set_publisher",
            Self::EncodedBy => "set_encodedby",
            Self::ArtworkUrl => "set_arturl",
            Self::TrackId => "set_trackid",
            Self::TrackTotal => "set_tracktotal",
            Self::Director => "set_director",
            Self::Season => "set_season",
            Self::Episode => "set_episode",
            Self::ShowName => "set_showname",
            Self::Actors => "set_actors",
        }
    }

    /// Returns the canonical `VlcMeta` key name corresponding to `vlc_meta_*`.
    pub const fn meta_key(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Genre => "Genre",
            Self::Copyright => "Copyright",
            Self::Album => "Album",
            Self::TrackNum => "TrackNumber",
            Self::Description => "Description",
            Self::Rating => "Rating",
            Self::Date => "Date",
            Self::Setting => "Setting",
            Self::Url => "URL",
            Self::Language => "Language",
            Self::NowPlaying => "NowPlaying",
            Self::Publisher => "Publisher",
            Self::EncodedBy => "EncodedBy",
            Self::ArtworkUrl => "ArtworkURL",
            Self::TrackId => "TrackID",
            Self::TrackTotal => "TrackTotal",
            Self::Director => "Director",
            Self::Season => "Season",
            Self::Episode => "Episode",
            Self::ShowName => "ShowName",
            Self::Actors => "Actors",
        }
    }

    /// Looks up a field by its `set_<name>` method name.
    pub fn from_lua_method(method: &str) -> Option<Self> {
        VLCLUA_ITEM_REG
            .iter()
            .find(|entry| entry.name == method)
            .map(|entry| entry.field)
    }

    /// Looks up a field by its Lua table key (`"title"`, `"arturl"`, `"showname"`, etc.).
    pub fn from_table_key(key: &str) -> Option<Self> {
        match key {
            "title" => Some(Self::Title),
            "artist" => Some(Self::Artist),
            "genre" => Some(Self::Genre),
            "copyright" => Some(Self::Copyright),
            "album" => Some(Self::Album),
            "tracknum" => Some(Self::TrackNum),
            "description" => Some(Self::Description),
            "rating" => Some(Self::Rating),
            "date" => Some(Self::Date),
            "setting" => Some(Self::Setting),
            "url" => Some(Self::Url),
            "language" => Some(Self::Language),
            "nowplaying" => Some(Self::NowPlaying),
            "publisher" => Some(Self::Publisher),
            "encodedby" => Some(Self::EncodedBy),
            "arturl" => Some(Self::ArtworkUrl),
            "trackid" => Some(Self::TrackId),
            "tracktotal" => Some(Self::TrackTotal),
            "director" => Some(Self::Director),
            "season" => Some(Self::Season),
            "episode" => Some(Self::Episode),
            "showname" | "show_name" => Some(Self::ShowName),
            "actors" => Some(Self::Actors),
            _ => None,
        }
    }
}

/// Entry in `vlclua_item_reg` mapping Lua method names to metadata fields.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaItemRegEntry {
    pub name: &'static str,
    pub field: ItemMetaField,
}

/// Port of `vlclua_item_reg[]` from `modules/lua/libs/sd.c`.
pub const VLCLUA_ITEM_REG: [LuaItemRegEntry; 23] = [
    LuaItemRegEntry { name: "set_title", field: ItemMetaField::Title },
    LuaItemRegEntry { name: "set_artist", field: ItemMetaField::Artist },
    LuaItemRegEntry { name: "set_genre", field: ItemMetaField::Genre },
    LuaItemRegEntry { name: "set_copyright", field: ItemMetaField::Copyright },
    LuaItemRegEntry { name: "set_album", field: ItemMetaField::Album },
    LuaItemRegEntry { name: "set_tracknum", field: ItemMetaField::TrackNum },
    LuaItemRegEntry { name: "set_description", field: ItemMetaField::Description },
    LuaItemRegEntry { name: "set_rating", field: ItemMetaField::Rating },
    LuaItemRegEntry { name: "set_date", field: ItemMetaField::Date },
    LuaItemRegEntry { name: "set_setting", field: ItemMetaField::Setting },
    LuaItemRegEntry { name: "set_url", field: ItemMetaField::Url },
    LuaItemRegEntry { name: "set_language", field: ItemMetaField::Language },
    LuaItemRegEntry { name: "set_nowplaying", field: ItemMetaField::NowPlaying },
    LuaItemRegEntry { name: "set_publisher", field: ItemMetaField::Publisher },
    LuaItemRegEntry { name: "set_encodedby", field: ItemMetaField::EncodedBy },
    LuaItemRegEntry { name: "set_arturl", field: ItemMetaField::ArtworkUrl },
    LuaItemRegEntry { name: "set_trackid", field: ItemMetaField::TrackId },
    LuaItemRegEntry { name: "set_tracktotal", field: ItemMetaField::TrackTotal },
    LuaItemRegEntry { name: "set_director", field: ItemMetaField::Director },
    LuaItemRegEntry { name: "set_season", field: ItemMetaField::Season },
    LuaItemRegEntry { name: "set_episode", field: ItemMetaField::Episode },
    LuaItemRegEntry { name: "set_showname", field: ItemMetaField::ShowName },
    LuaItemRegEntry { name: "set_actors", field: ItemMetaField::Actors },
];

/// Port of `vlclua_node_reg[]` method names.
pub const VLCLUA_NODE_REG: [&str; 2] = ["add_subitem", "add_subnode"];

/// Port of `vlclua_sd_sd_reg[]` method names.
pub const VLCLUA_SD_REG: [&str; 4] = ["add_item", "add_node", "remove_item", "remove_node"];

/// Ordered standard metadata keys read by `vlclua_read_meta_data`.
const STANDARD_READ_META_KEYS: [(&str, ItemMetaField); 22] = [
    ("title", ItemMetaField::Title),
    ("artist", ItemMetaField::Artist),
    ("genre", ItemMetaField::Genre),
    ("copyright", ItemMetaField::Copyright),
    ("album", ItemMetaField::Album),
    ("tracknum", ItemMetaField::TrackNum),
    ("description", ItemMetaField::Description),
    ("rating", ItemMetaField::Rating),
    ("date", ItemMetaField::Date),
    ("setting", ItemMetaField::Setting),
    ("url", ItemMetaField::Url),
    ("language", ItemMetaField::Language),
    ("nowplaying", ItemMetaField::NowPlaying),
    ("publisher", ItemMetaField::Publisher),
    ("encodedby", ItemMetaField::EncodedBy),
    ("arturl", ItemMetaField::ArtworkUrl),
    ("trackid", ItemMetaField::TrackId),
    ("director", ItemMetaField::Director),
    ("season", ItemMetaField::Season),
    ("episode", ItemMetaField::Episode),
    ("show_name", ItemMetaField::ShowName),
    ("actors", ItemMetaField::Actors),
];

/// Categorized info entry (`info_category_t` / `info_t` from `vlc_input_item.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InfoCategory {
    pub name: String,
    pub infos: BTreeMap<String, String>,
}

impl InfoCategory {
    /// Returns true if the category is hidden (name starts with `.`).
    pub fn is_hidden(&self) -> bool {
        self.name.starts_with('.')
    }
}

/// Core input item (`input_item_t`).
#[derive(Debug, Clone)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub net_type: InputItemNetType,
    pub options: Vec<InputOption>,
    pub meta: VlcMeta,
    pub extra_meta: BTreeMap<String, String>,
    pub info_categories: BTreeMap<String, InfoCategory>,
}

impl InputItem {
    /// Mirrors `input_item_New(psz_uri, psz_name)`.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self::new_ext(
            uri,
            name,
            INPUT_DURATION_UNSET,
            InputItemType::Unknown,
            InputItemNetType::Unknown,
        )
    }

    /// Mirrors `input_item_NewExt(psz_uri, psz_name, duration, type, net)`.
    pub fn new_ext(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        net_type: InputItemNetType,
    ) -> Self {
        let id = NEXT_ITEM_ID.fetch_add(1, Ordering::Relaxed);
        let name_str = name.into();
        let mut meta = VlcMeta::new();
        if !name_str.is_empty() {
            meta.set(ItemMetaField::Title.meta_key(), name_str.clone());
        }
        Self {
            id,
            uri: uri.into(),
            name: name_str,
            duration,
            item_type,
            net_type,
            options: Vec::new(),
            meta,
            extra_meta: BTreeMap::new(),
            info_categories: BTreeMap::new(),
        }
    }

    /// Mirrors `input_item_AddOptions`.
    pub fn add_options(&mut self, options: &[String], flags: u32) {
        let unique = (flags & VLC_INPUT_OPTION_UNIQUE) != 0;
        for opt in options {
            if unique && self.options.iter().any(|existing| existing.value == *opt) {
                continue;
            }
            self.options.push(InputOption {
                value: opt.clone(),
                flags,
            });
        }
    }

    /// Mirrors `input_item_Set<Field>`.
    pub fn set_meta(&mut self, field: ItemMetaField, value: impl Into<String>) {
        let val = value.into();
        if field == ItemMetaField::Title {
            self.name = val.clone();
        }
        self.meta.set(field.meta_key(), val);
    }

    /// Gets a standard metadata field if present.
    pub fn get_meta(&self, field: ItemMetaField) -> Option<&str> {
        self.meta.get(field.meta_key())
    }

    /// Sets custom extra metadata (`vlc_meta_SetExtraWithPriority`).
    pub fn set_extra_meta(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.extra_meta.insert(key.into(), value.into());
    }

    /// Mirrors `input_item_AddInfo(p_input, cat, name, ...)`.
    pub fn add_info(
        &mut self,
        category: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) {
        let cat_name = category.into();
        let entry = self
            .info_categories
            .entry(cat_name.clone())
            .or_insert_with(|| InfoCategory {
                name: cat_name,
                infos: BTreeMap::new(),
            });
        entry.infos.insert(name.into(), value.into());
    }

    /// Retrieves an info entry by category and name.
    pub fn get_info(&self, category: &str, name: &str) -> Option<&str> {
        self.info_categories
            .get(category)
            .and_then(|c| c.infos.get(name))
            .map(String::as_str)
    }
}

/// Thread-safe refcounted handle to an `InputItem` (`input_item_t *`).
#[derive(Debug, Clone)]
pub struct InputItemRef {
    inner: Arc<Mutex<InputItem>>,
}

impl InputItemRef {
    /// Wraps an `InputItem` in a refcounted handle.
    pub fn new(item: InputItem) -> Self {
        Self {
            inner: Arc::new(Mutex::new(item)),
        }
    }

    /// Executes a read closure against the inner `InputItem`.
    pub fn with<R>(&self, f: impl FnOnce(&InputItem) -> R) -> VlcResult<R> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input item lock poisoned".into()))?;
        Ok(f(&guard))
    }

    /// Executes a mutating closure against the inner `InputItem`.
    pub fn with_mut<R>(&self, f: impl FnOnce(&mut InputItem) -> R) -> VlcResult<R> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input item lock poisoned".into()))?;
        Ok(f(&mut guard))
    }

    /// Returns the item's unique ID.
    pub fn id(&self) -> VlcResult<u64> {
        self.with(|item| item.id)
    }

    /// Returns whether two handles point to the exact same `InputItem`.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

/// Lua userdata slot (`input_item_t **pp_item`) for an item (`"input_item_t"`).
///
/// Removing the item via `remove_item` clears the inner `Option` so subsequent
/// removals fail with `"already removed item"` and drop/GC becomes a safe no-op.
#[derive(Debug, Clone)]
pub struct ItemHandle {
    item: Option<InputItemRef>,
    metatable: &'static str,
}

impl ItemHandle {
    fn new(item: InputItemRef) -> Self {
        Self {
            item: Some(item),
            metatable: METATABLE_INPUT_ITEM,
        }
    }

    /// Returns the metatable name (`"input_item_t"`).
    pub const fn metatable(&self) -> &'static str {
        self.metatable
    }

    /// Returns the `__metatable` lock value (`"none of your business"`).
    pub const fn metatable_guard(&self) -> &'static str {
        METATABLE_LOCKED_VALUE
    }

    /// Returns a reference to the underlying `InputItemRef` if not yet removed.
    pub fn item(&self) -> Option<&InputItemRef> {
        self.item.as_ref()
    }

    /// Returns `true` if the item has already been removed.
    pub fn is_removed(&self) -> bool {
        self.item.is_none()
    }

    /// Port of `vlclua_item_set_<field>` for any `ItemMetaField`.
    pub fn set_meta(
        &self,
        sd: &ServicesDiscovery,
        field: ItemMetaField,
        arg: &LuaValue,
    ) -> VlcResult<()> {
        if let Some(item) = &self.item {
            if let Some(s) = arg.as_str() {
                item.with_mut(|inner| inner.set_meta(field, s))?;
            } else {
                sd.log(
                    SdLogLevel::Err,
                    format!("Error parsing set_ {} arguments", field.lua_suffix()),
                );
            }
        }
        Ok(())
    }

    /// Dynamic dispatch for `item:set_<field>(value)` methods in `vlclua_item_reg`.
    pub fn call_method(
        &self,
        sd: &ServicesDiscovery,
        method: &str,
        arg: &LuaValue,
    ) -> VlcResult<()> {
        let Some(field) = ItemMetaField::from_lua_method(method) else {
            return Err(VlcError::NotFound(format!(
                "unknown input_item_t method: {method}"
            )));
        };
        self.set_meta(sd, field, arg)
    }

    /// Port of `vlclua_sd_item_delete` (`__gc`).
    pub fn delete(mut self) -> i32 {
        vlclua_sd_delete_common(&mut self.item)
    }
}

/// Lua userdata slot (`input_item_t **pp_node`) for a tree node (`"node"`).
#[derive(Debug, Clone)]
pub struct NodeHandle {
    item: Option<InputItemRef>,
    metatable: &'static str,
}

impl NodeHandle {
    fn new(item: InputItemRef) -> Self {
        Self {
            item: Some(item),
            metatable: METATABLE_NODE,
        }
    }

    /// Returns the metatable name (`"node"`).
    pub const fn metatable(&self) -> &'static str {
        self.metatable
    }

    /// Returns a reference to the underlying `InputItemRef` if not yet removed.
    pub fn item(&self) -> Option<&InputItemRef> {
        self.item.as_ref()
    }

    /// Returns `true` if the node has already been removed.
    pub fn is_removed(&self) -> bool {
        self.item.is_none()
    }

    /// Port of `vlclua_node_add_subitem`.
    pub fn add_subitem(
        &self,
        sd: &ServicesDiscovery,
        arg: &LuaValue,
    ) -> VlcResult<Option<ItemHandle>> {
        let created = vlclua_sd_create_item(sd, arg)?;
        let Some(handle) = created else {
            return Ok(None);
        };
        if let (Some(parent), Some(child)) = (&self.item, handle.item()) {
            sd.add_sub_item(parent, child);
        }
        Ok(Some(handle))
    }

    /// Port of `vlclua_node_add_subnode`.
    pub fn add_subnode(
        &self,
        sd: &ServicesDiscovery,
        arg: &LuaValue,
    ) -> VlcResult<Option<NodeHandle>> {
        let created = vlclua_sd_create_node(sd, arg)?;
        let Some(handle) = created else {
            return Ok(None);
        };
        if let (Some(parent), Some(child)) = (&self.item, handle.item()) {
            sd.add_sub_item(parent, child);
        }
        Ok(Some(handle))
    }

    /// Port of `vlclua_sd_node_delete` (`__gc`).
    pub fn delete(mut self) -> i32 {
        vlclua_sd_delete_common(&mut self.item)
    }
}

/// Lightweight safe representation of Lua values passed across the `vlc.sd` boundary.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Bool(bool),
    Number(f64),
    String(String),
    Table(Vec<(LuaValue, LuaValue)>),
}

impl LuaValue {
    /// Constructs a Lua table from key-value pairs.
    pub fn table(entries: Vec<(LuaValue, LuaValue)>) -> Self {
        Self::Table(entries)
    }

    /// Constructs a string-keyed Lua table entry.
    pub fn kv(key: impl Into<String>, value: LuaValue) -> (LuaValue, LuaValue) {
        (LuaValue::String(key.into()), value)
    }

    /// Constructs a 1-based integer-keyed Lua array entry.
    pub fn idx(index: usize, value: LuaValue) -> (LuaValue, LuaValue) {
        (LuaValue::Number(index as f64), value)
    }

    pub fn is_nil(&self) -> bool {
        matches!(self, Self::Nil)
    }

    pub fn is_table(&self) -> bool {
        matches!(self, Self::Table(_))
    }

    pub fn is_string(&self) -> bool {
        matches!(self, Self::String(_))
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Self::Number(_))
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&[(LuaValue, LuaValue)]> {
        match self {
            Self::Table(entries) => Some(entries.as_slice()),
            _ => None,
        }
    }

    /// Mirrors `lua_getfield(L, idx, key)` for string keys.
    pub fn get_field(&self, key: &str) -> &LuaValue {
        if let Self::Table(entries) = self {
            for (k, v) in entries.iter().rev() {
                if let Self::String(ks) = k {
                    if ks == key {
                        return v;
                    }
                }
            }
        }
        &LuaValue::Nil
    }
}

/// Log severity levels matching VLC's `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdLogLevel {
    Dbg,
    Warn,
    Err,
}

/// Captured diagnostic message from `services_discovery_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdLogEntry {
    pub level: SdLogLevel,
    pub message: String,
}

/// Event emitted by `services_discovery_AddItem` / `AddSubItem` / `RemoveItem`.
#[derive(Debug, Clone)]
pub enum SdEvent {
    ItemAdded {
        parent: Option<InputItemRef>,
        item: InputItemRef,
    },
    ItemRemoved {
        item: InputItemRef,
    },
}

/// Callback interface mirroring `struct services_discovery_callbacks`.
pub trait ServicesDiscoveryCallbacks: Send + Sync {
    fn item_added(&self, sd_name: &str, parent: Option<&InputItemRef>, item: &InputItemRef);
    fn item_removed(&self, sd_name: &str, item: &InputItemRef);
}

/// Registered `"sd"` namespace descriptor returned by `luaopen_sd_sd`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LuaSdNamespace {
    pub field_name: &'static str,
    pub functions: Vec<&'static str>,
}

/// Services discovery instance (`services_discovery_t`) bound as Lua `this`.
pub struct ServicesDiscovery {
    pub name: String,
    pub description: String,
    events: Mutex<Vec<SdEvent>>,
    logs: Mutex<Vec<SdLogEntry>>,
    callbacks: Option<Arc<dyn ServicesDiscoveryCallbacks>>,
}

impl fmt::Debug for ServicesDiscovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServicesDiscovery")
            .field("name", &self.name)
            .field("description", &self.description)
            .finish()
    }
}

impl ServicesDiscovery {
    /// Creates a new services discovery instance without external callbacks
    /// (all events are still recorded in `events()`).
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            events: Mutex::new(Vec::new()),
            logs: Mutex::new(Vec::new()),
            callbacks: None,
        }
    }

    /// Creates a new services discovery instance with custom `services_discovery_callbacks`.
    pub fn with_callbacks(
        name: impl Into<String>,
        description: impl Into<String>,
        callbacks: Arc<dyn ServicesDiscoveryCallbacks>,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            events: Mutex::new(Vec::new()),
            logs: Mutex::new(Vec::new()),
            callbacks: Some(callbacks),
        }
    }

    /// Records a diagnostic log entry.
    pub fn log(&self, level: SdLogLevel, message: impl Into<String>) {
        if let Ok(mut guard) = self.logs.lock() {
            guard.push(SdLogEntry {
                level,
                message: message.into(),
            });
        }
    }

    /// Returns a snapshot of recorded diagnostic logs.
    pub fn logs(&self) -> Vec<SdLogEntry> {
        self.logs.lock().map(|g| g.clone()).unwrap_or_default()
    }

    /// Returns a snapshot of recorded add/remove events.
    pub fn events(&self) -> Vec<SdEvent> {
        self.events.lock().map(|g| g.clone()).unwrap_or_default()
    }

    /// Mirrors `services_discovery_AddItem(sd, item)`.
    pub fn add_item_ref(&self, item: &InputItemRef) {
        self.dispatch_item_added(None, item);
    }

    /// Mirrors `services_discovery_AddSubItem(sd, parent, item)`.
    pub fn add_sub_item(&self, parent: &InputItemRef, item: &InputItemRef) {
        self.dispatch_item_added(Some(parent), item);
    }

    fn dispatch_item_added(&self, parent: Option<&InputItemRef>, item: &InputItemRef) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(SdEvent::ItemAdded {
                parent: parent.cloned(),
                item: item.clone(),
            });
        }
        if let Some(cb) = &self.callbacks {
            cb.item_added(&self.name, parent, item);
        }
    }

    /// Mirrors `services_discovery_RemoveItem(sd, item)`.
    pub fn remove_item_ref(&self, item: &InputItemRef) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(SdEvent::ItemRemoved { item: item.clone() });
        }
        if let Some(cb) = &self.callbacks {
            cb.item_removed(&self.name, item);
        }
    }

    /// Port of `vlclua_sd_add_item`.
    pub fn add_item(&self, arg: &LuaValue) -> VlcResult<Option<ItemHandle>> {
        let created = vlclua_sd_create_item(self, arg)?;
        if let Some(handle) = &created {
            if let Some(item) = handle.item() {
                self.dispatch_item_added(None, item);
            }
        }
        Ok(created)
    }

    /// Port of `vlclua_sd_add_node`.
    pub fn add_node(&self, arg: &LuaValue) -> VlcResult<Option<NodeHandle>> {
        let created = vlclua_sd_create_node(self, arg)?;
        if let Some(handle) = &created {
            if let Some(item) = handle.item() {
                self.dispatch_item_added(None, item);
            }
        }
        Ok(created)
    }

    /// Port of `vlclua_sd_remove_item`.
    pub fn remove_item(&self, handle: Option<&mut ItemHandle>) -> VlcResult<()> {
        let Some(handle) = handle else {
            return Err(VlcError::InvalidArg("expected item".into()));
        };
        vlclua_sd_remove_common(self, &mut handle.item)
    }

    /// Port of `vlclua_sd_remove_node`.
    pub fn remove_node(&self, handle: Option<&mut NodeHandle>) -> VlcResult<()> {
        let Some(handle) = handle else {
            return Err(VlcError::InvalidArg("expected item".into()));
        };
        vlclua_sd_remove_common(self, &mut handle.item)
    }
}

/// Port of `vlclua_sd_delete_common`: releases item reference if present.
pub fn vlclua_sd_delete_common(pp_item: &mut Option<InputItemRef>) -> i32 {
    let _released = pp_item.take();
    1
}

/// Port of `vlclua_sd_remove_common`.
pub fn vlclua_sd_remove_common(
    sd: &ServicesDiscovery,
    pp_item: &mut Option<InputItemRef>,
) -> VlcResult<()> {
    let Some(item) = pp_item.take() else {
        return Err(VlcError::InvalidArg("already removed item".into()));
    };
    sd.remove_item_ref(&item);
    Ok(())
}

/// Port of `vlclua_sd_add_common`.
pub fn vlclua_sd_add_common(sd: &ServicesDiscovery, item: Option<&InputItemRef>) -> i32 {
    if let Some(item) = item {
        sd.dispatch_item_added(None, item);
    }
    1
}

/// Port of `vlclua_sd_add_sub_common`.
pub fn vlclua_sd_add_sub_common(
    sd: &ServicesDiscovery,
    node: Option<&InputItemRef>,
    item: Option<&InputItemRef>,
) -> i32 {
    if let (Some(node), Some(item)) = (node, item) {
        sd.add_sub_item(node, item);
    }
    1
}

/// Port of `vlclua_read_options`: extracts string options from `"options"` subtable.
pub fn vlclua_read_options(sd: &ServicesDiscovery, table: &LuaValue) -> Vec<String> {
    let mut options = Vec::new();
    let opts_val = table.get_field("options");
    if let Some(entries) = opts_val.as_table() {
        for (_k, v) in entries {
            if let Some(opt) = v.as_str() {
                sd.log(SdLogLevel::Dbg, format!("Option: {opt}"));
                options.push(opt.to_owned());
            } else {
                sd.log(SdLogLevel::Warn, "Option should be a string");
            }
        }
    }
    options
}

/// Port of `vlclua_read_meta_data`: reads standard metadata keys from table.
pub fn vlclua_read_meta_data(sd: &ServicesDiscovery, table: &LuaValue, item: &mut InputItem) {
    for &(key, field) in &STANDARD_READ_META_KEYS {
        let val = table.get_field(key);
        if let Some(raw) = val.as_str() {
            if !raw.is_empty() {
                let clean = ensure_utf8(raw.as_bytes());
                sd.log(SdLogLevel::Dbg, format!("{}: {clean}", field.meta_key()));
                item.set_meta(field, clean);
            }
        }
    }
    // Also honor "showname" / "tracktotal" if present in SD item tables.
    for &(key, field) in &[
        ("showname", ItemMetaField::ShowName),
        ("tracktotal", ItemMetaField::TrackTotal),
    ] {
        let val = table.get_field(key);
        if let Some(raw) = val.as_str() {
            if !raw.is_empty() {
                let clean = ensure_utf8(raw.as_bytes());
                sd.log(SdLogLevel::Dbg, format!("{}: {clean}", field.meta_key()));
                item.set_meta(field, clean);
            }
        }
    }
}

/// Port of `vlclua_read_custom_meta_data`: reads custom string key/value pairs from `"meta"` table.
pub fn vlclua_read_custom_meta_data(
    sd: &ServicesDiscovery,
    table: &LuaValue,
    item: &mut InputItem,
) {
    let meta_val = table.get_field("meta");
    if let Some(entries) = meta_val.as_table() {
        for (k, v) in entries {
            let (Some(ks), Some(vs)) = (k.as_str(), v.as_str()) else {
                sd.log(SdLogLevel::Err, "'meta' keys and values must be strings");
                continue;
            };
            item.set_extra_meta(ks.to_owned(), vs.to_owned());
        }
    }
}

/// Port of `vlclua_sd_create_item`.
///
/// Parses a Lua item specification table containing:
/// - `"path"` (required string)
/// - `"title"` (optional string, defaults to `"path"`)
/// - `"options"` (optional table of strings, added with `VLC_INPUT_OPTION_TRUSTED`)
/// - standard metadata keys & `"meta"` custom metadata table
/// - `"duration"` (optional number in seconds, converted via `round(sec * 1e6)`)
/// - `"uiddata"` (optional string, MD5-hashed into `"uid"` / `"md5"` item info)
pub fn vlclua_sd_create_item(
    sd: &ServicesDiscovery,
    table: &LuaValue,
) -> VlcResult<Option<ItemHandle>> {
    if !table.is_table() {
        sd.log(SdLogLevel::Err, "Error: argument must be table");
        return Ok(None);
    }

    let path_val = table.get_field("path");
    let Some(path) = path_val.as_str() else {
        sd.log(SdLogLevel::Err, "Error: \"path\" parameter is required");
        return Ok(None);
    };

    let title_val = table.get_field("title");
    let title = match title_val {
        LuaValue::String(s) => s.as_str(),
        LuaValue::Nil => path,
        _ => {
            return Err(VlcError::InvalidArg(
                "bad argument 'title' (string expected)".into(),
            ));
        }
    };

    let mut item = InputItem::new(path, title);

    let options = vlclua_read_options(sd, table);
    item.add_options(&options, VLC_INPUT_OPTION_TRUSTED);

    vlclua_read_meta_data(sd, table, &mut item);
    vlclua_read_custom_meta_data(sd, table, &mut item);

    let duration_val = table.get_field("duration");
    if let Some(secs) = duration_val.as_f64() {
        if secs.is_finite() {
            item.duration = (secs * (CLOCK_FREQ as f64)).round() as VlcTick;
        }
    } else if !duration_val.is_nil() {
        sd.log(
            SdLogLevel::Warn,
            "Item duration should be a number (in seconds).",
        );
    }

    let uid_val = table.get_field("uiddata");
    if let Some(uid_src) = uid_val.as_str() {
        let hex = md5_hex(uid_src.as_bytes());
        item.add_info("uid", "md5", hex);
    }

    Ok(Some(ItemHandle::new(InputItemRef::new(item))))
}

/// Port of `vlclua_sd_create_node`.
///
/// Parses a Lua node specification table containing:
/// - `"title"` (required string)
/// - `"arturl"` (optional non-empty string, UTF-8 sanitized)
pub fn vlclua_sd_create_node(
    sd: &ServicesDiscovery,
    table: &LuaValue,
) -> VlcResult<Option<NodeHandle>> {
    if !table.is_table() {
        sd.log(SdLogLevel::Err, "Error: argument must be table");
        return Ok(None);
    }

    let title_val = table.get_field("title");
    let Some(name) = title_val.as_str() else {
        sd.log(SdLogLevel::Err, "Error: \"title\" parameter is required");
        return Ok(None);
    };

    let mut item = InputItem::new_ext(
        INPUT_ITEM_URI_NOP,
        name,
        INPUT_DURATION_INDEFINITE,
        InputItemType::Node,
        InputItemNetType::Unknown,
    );

    let art_val = table.get_field("arturl");
    if let Some(art_raw) = art_val.as_str() {
        if !art_raw.is_empty() {
            let clean = ensure_utf8(art_raw.as_bytes());
            sd.log(SdLogLevel::Dbg, format!("ArtURL: {clean}"));
            item.set_meta(ItemMetaField::ArtworkUrl, clean);
        }
    }

    Ok(Some(NodeHandle::new(InputItemRef::new(item))))
}

/// Port of `luaopen_sd_sd(lua_State *L)`.
///
/// Returns the `"sd"` namespace registration metadata matching `vlclua_sd_sd_reg`.
pub fn luaopen_sd_sd() -> LuaSdNamespace {
    LuaSdNamespace {
        field_name: "sd",
        functions: VLCLUA_SD_REG.to_vec(),
    }
}

/// Port of VLC's `EnsureUTF8`: keeps valid UTF-8 sequences and replaces each
/// invalid byte with `'?'`.
pub fn ensure_utf8(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(valid) => {
                out.push_str(valid);
                break;
            }
            Err(err) => {
                let valid_up_to = err.valid_up_to();
                if valid_up_to > 0 {
                    if let Ok(valid_prefix) = std::str::from_utf8(&rest[..valid_up_to]) {
                        out.push_str(valid_prefix);
                    }
                }
                let bad_len = err.error_len().unwrap_or(rest.len() - valid_up_to);
                for _ in 0..bad_len {
                    out.push('?');
                }
                rest = &rest[valid_up_to + bad_len..];
            }
        }
    }
    out
}

/// RFC 1321 MD5 hash context (`vlc_hash_md5_t`).
#[derive(Debug, Clone)]
pub struct VlcHashMd5 {
    state: [u32; 4],
    bit_count: u64,
    buffer: [u8; 64],
    buffer_len: usize,
}

impl Default for VlcHashMd5 {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcHashMd5 {
    /// Initializes an MD5 context (`vlc_hash_md5_Init`).
    pub const fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476],
            bit_count: 0,
            buffer: [0u8; 64],
            buffer_len: 0,
        }
    }

    /// Resets the context to initial state (`vlc_hash_md5_Init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Feeds input bytes into the MD5 digest (`vlc_hash_md5_Update`).
    pub fn update(&mut self, data: &[u8]) {
        self.bit_count = self.bit_count.wrapping_add((data.len() as u64).wrapping_mul(8));
        let mut offset = 0usize;

        if self.buffer_len > 0 {
            let space = 64 - self.buffer_len;
            let take = data.len().min(space);
            self.buffer[self.buffer_len..self.buffer_len + take]
                .copy_from_slice(&data[..take]);
            self.buffer_len += take;
            offset += take;

            if self.buffer_len == 64 {
                let block = self.buffer;
                Self::transform(&mut self.state, &block);
                self.buffer_len = 0;
            }
        }

        while offset + 64 <= data.len() {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[offset..offset + 64]);
            Self::transform(&mut self.state, &block);
            offset += 64;
        }

        if offset < data.len() {
            let rem = data.len() - offset;
            self.buffer[..rem].copy_from_slice(&data[offset..]);
            self.buffer_len = rem;
        }
    }

    /// Finalizes the MD5 computation and returns the 16-byte digest (`vlc_hash_md5_Finish`).
    pub fn finish(mut self) -> [u8; VLC_HASH_MD5_DIGEST_SIZE] {
        let bit_len_bytes = self.bit_count.to_le_bytes();

        let pad_len = if self.buffer_len < 56 {
            56 - self.buffer_len
        } else {
            120 - self.buffer_len
        };
        let mut padding = [0u8; 64];
        padding[0] = 0x80;
        self.update(&padding[..pad_len]);

        // Append original 64-bit little-endian length.
        self.buffer[56..64].copy_from_slice(&bit_len_bytes);
        let final_block = self.buffer;
        Self::transform(&mut self.state, &final_block);

        let mut digest = [0u8; VLC_HASH_MD5_DIGEST_SIZE];
        for (i, word) in self.state.iter().enumerate() {
            digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        digest
    }

    /// Finalizes the MD5 computation and returns lowercase hex (`vlc_hash_FinishHex`).
    pub fn finish_hex(self) -> String {
        let digest = self.finish();
        let mut hex = String::with_capacity(VLC_HASH_MD5_DIGEST_SIZE * 2);
        for b in digest {
            hex.push_str(&format!("{b:02x}"));
        }
        hex
    }

    fn transform(state: &mut [u32; 4], block: &[u8; 64]) {
        const S: [u32; 64] = [
            7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
            5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
            4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
            6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
        ];
        const K: [u32; 64] = [
            0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee,
            0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
            0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be,
            0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
            0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa,
            0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
            0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
            0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
            0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
            0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
            0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05,
            0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
            0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039,
            0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
            0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1,
            0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
        ];

        let mut m = [0u32; 16];
        for (i, chunk) in block.chunks_exact(4).enumerate() {
            m[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }

        let [mut a, mut b, mut c, mut d] = *state;

        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }
}

/// Computes lowercase RFC 1321 MD5 hex digest for a byte slice.
pub fn md5_hex(data: &[u8]) -> String {
    let mut ctx = VlcHashMd5::new();
    ctx.update(data);
    ctx.finish_hex()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_rfc1321_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
        // Test multi-block boundary (>56 and >64 bytes).
        assert_eq!(
            md5_hex(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"),
            "d174ab98d277d9f5a5611c2c9f419d9f"
        );
    }

    #[test]
    fn sd_add_item_populates_options_meta_duration_and_uid() {
        let sd = ServicesDiscovery::new("test-sd", "Test SD");
        let spec = LuaValue::table(vec![
            LuaValue::kv("path", LuaValue::String("http://example.com/stream.m3u8".into())),
            LuaValue::kv("title", LuaValue::String("Live Stream".into())),
            LuaValue::kv(
                "options",
                LuaValue::table(vec![
                    LuaValue::idx(1, LuaValue::String("http-reconnect=true".into())),
                    LuaValue::idx(2, LuaValue::Number(42.0)),
                ]),
            ),
            LuaValue::kv("artist", LuaValue::String("VideoLAN".into())),
            LuaValue::kv(
                "meta",
                LuaValue::table(vec![LuaValue::kv(
                    "custom_key",
                    LuaValue::String("custom_val".into()),
                )]),
            ),
            LuaValue::kv("duration", LuaValue::Number(12.5)),
            LuaValue::kv("uiddata", LuaValue::String("abc".into())),
        ]);

        let mut handle = sd
            .add_item(&spec)
            .expect("add_item should succeed")
            .expect("item handle should be created");

        assert_eq!(handle.metatable(), METATABLE_INPUT_ITEM);
        assert_eq!(handle.metatable_guard(), METATABLE_LOCKED_VALUE);

        let item_ref = handle.item().expect("item should be active").clone();
        item_ref
            .with(|item| {
                assert_eq!(item.uri, "http://example.com/stream.m3u8");
                assert_eq!(item.name, "Live Stream");
                assert_eq!(item.duration, 12_500_000);
                assert_eq!(
                    item.options,
                    vec![InputOption {
                        value: "http-reconnect=true".into(),
                        flags: VLC_INPUT_OPTION_TRUSTED
                    }]
                );
                assert_eq!(item.get_meta(ItemMetaField::Artist), Some("VideoLAN"));
                assert_eq!(
                    item.extra_meta.get("custom_key").map(String::as_str),
                    Some("custom_val")
                );
                assert_eq!(
                    item.get_info("uid", "md5"),
                    Some("900150983cd24fb0d6963f7d28e17f72")
                );
            })
            .unwrap();

        // Test dynamic Lua setter from vlclua_item_reg.
        handle
            .call_method(&sd, "set_album", &LuaValue::String("Season 1".into()))
            .unwrap();
        item_ref
            .with(|item| assert_eq!(item.get_meta(ItemMetaField::Album), Some("Season 1")))
            .unwrap();

        // Removing once succeeds; removing twice errors with "already removed item".
        sd.remove_item(Some(&mut handle)).expect("first remove ok");
        assert!(handle.is_removed());
        let err = sd
            .remove_item(Some(&mut handle))
            .expect_err("second remove must fail");
        assert_eq!(
            err,
            VlcError::InvalidArg("already removed item".into())
        );

        let events = sd.events();
        assert_eq!(events.len(), 2);
        assert!(matches!(events[0], SdEvent::ItemAdded { parent: None, .. }));
        assert!(matches!(events[1], SdEvent::ItemRemoved { .. }));
    }

    #[test]
    fn sd_node_hierarchy_and_utf8_sanitization() {
        let sd = ServicesDiscovery::new("podcast", "Podcasts");
        let node_spec = LuaValue::table(vec![
            LuaValue::kv("title", LuaValue::String("Channels".into())),
            LuaValue::kv("arturl", LuaValue::String("https://example.com/icon.png".into())),
        ]);

        let mut node = sd
            .add_node(&node_spec)
            .unwrap()
            .expect("node should be created");
        assert_eq!(node.metatable(), METATABLE_NODE);

        let child_spec = LuaValue::table(vec![LuaValue::kv(
            "path",
            LuaValue::String("https://example.com/ep1.mp3".into()),
        )]);
        let subitem = node
            .add_subitem(&sd, &child_spec)
            .unwrap()
            .expect("subitem created");

        let sub_title = subitem
            .item()
            .unwrap()
            .with(|it| it.name.clone())
            .unwrap();
        assert_eq!(sub_title, "https://example.com/ep1.mp3");

        let events = sd.events();
        assert_eq!(events.len(), 2);
        assert!(matches!(events[0], SdEvent::ItemAdded { parent: None, .. }));
        assert!(matches!(
            events[1],
            SdEvent::ItemAdded { parent: Some(_), .. }
        ));

        // Verify invalid UTF-8 bytes are replaced with '?'.
        assert_eq!(ensure_utf8(b"ok\xff\xfe!"), "ok??!");
        assert_eq!(luaopen_sd_sd().functions, VLCLUA_SD_REG);
        assert_eq!(VLCLUA_ITEM_REG.len(), 23);

        sd.remove_node(Some(&mut node)).unwrap();
        assert_eq!(subitem.delete(), 1);
    }

    #[test]
    fn sd_create_rejects_invalid_tables_gracefully() {
        let sd = ServicesDiscovery::new("err-sd", "Error SD");

        assert!(vlclua_sd_create_item(&sd, &LuaValue::Number(1.0))
            .unwrap()
            .is_none());
        assert!(vlclua_sd_create_item(&sd, &LuaValue::table(vec![]))
            .unwrap()
            .is_none());
        assert!(vlclua_sd_create_node(&sd, &LuaValue::table(vec![]))
            .unwrap()
            .is_none());

        let logs = sd.logs();
        assert_eq!(logs.len(), 3);
        assert!(logs.iter().all(|l| l.level == SdLogLevel::Err));
    }
}
