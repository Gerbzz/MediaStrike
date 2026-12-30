//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/networkmediamodel.cpp`
//! (and its companion definitions in `networkmediamodel.hpp` / `networkbasemodel.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2019 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later)
//! / GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use crate::prelude::*;

/// Shared medialibrary background queue name (matches `mlfoldermodel`).
pub const ML_FOLDER_ADD_QUEUE: &str = "ML_FOLDER_ADD_QUEUE";

/// Qt `Qt::UserRole` base constant (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Base role offset matching `NetworkBaseModel::NETWORK_BASE_MAX`.
pub const NETWORK_BASE_MAX: i32 = QT_USER_ROLE + 7;

/// Item flags mirroring `Qt::ItemFlags`.
pub const ITEM_FLAG_NONE: u32 = 0;
pub const ITEM_FLAG_SELECTABLE: u32 = 1 << 0;
pub const ITEM_FLAG_EDITABLE: u32 = 1 << 1;
pub const ITEM_FLAG_ENABLED: u32 = 1 << 5;

/// Network item type corresponding to `NetworkBaseModel::ItemType` (`input_item_type_e`).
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
    /// Converts a raw VLC `input_item_type_e` integer into `ItemType`.
    pub const fn from_i32(raw: i32) -> Self {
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

    /// Returns `true` if the item is a directory (`isADir` in upstream).
    pub const fn is_dir(self) -> bool {
        matches!(self, Self::Directory)
    }

    /// Returns `true` if the item is a directory or tree node.
    pub const fn is_dir_or_node(self) -> bool {
        matches!(self, Self::Directory | Self::Node)
    }
}

/// Model roles combining `NetworkBaseModel::Role` and `NetworkMediaModel::Role`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum NetworkRole {
    BaseName = QT_USER_ROLE + 1,
    BaseMrl = QT_USER_ROLE + 2,
    BaseType = QT_USER_ROLE + 3,
    BaseProtocol = QT_USER_ROLE + 4,
    BaseArtwork = QT_USER_ROLE + 5,
    BaseArtworkFallback = QT_USER_ROLE + 6,
    Indexed = NETWORK_BASE_MAX,
    CanIndex = NETWORK_BASE_MAX + 1,
    Tree = NETWORK_BASE_MAX + 2,
    FileSize = NETWORK_BASE_MAX + 3,
    FileModified = NETWORK_BASE_MAX + 4,
    Media = NETWORK_BASE_MAX + 5,
    MediaProgress = NETWORK_BASE_MAX + 6,
    MediaDuration = NETWORK_BASE_MAX + 7,
    Url = NETWORK_BASE_MAX + 8,
}

impl NetworkRole {
    /// Converts a raw integer role identifier to `NetworkRole`.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::BaseName as i32 => Some(Self::BaseName),
            x if x == Self::BaseMrl as i32 => Some(Self::BaseMrl),
            x if x == Self::BaseType as i32 => Some(Self::BaseType),
            x if x == Self::BaseProtocol as i32 => Some(Self::BaseProtocol),
            x if x == Self::BaseArtwork as i32 => Some(Self::BaseArtwork),
            x if x == Self::BaseArtworkFallback as i32 => Some(Self::BaseArtworkFallback),
            x if x == Self::Indexed as i32 => Some(Self::Indexed),
            x if x == Self::CanIndex as i32 => Some(Self::CanIndex),
            x if x == Self::Tree as i32 => Some(Self::Tree),
            x if x == Self::FileSize as i32 => Some(Self::FileSize),
            x if x == Self::FileModified as i32 => Some(Self::FileModified),
            x if x == Self::Media as i32 => Some(Self::Media),
            x if x == Self::MediaProgress as i32 => Some(Self::MediaProgress),
            x if x == Self::MediaDuration as i32 => Some(Self::MediaDuration),
            x if x == Self::Url as i32 => Some(Self::Url),
            _ => None,
        }
    }
}

/// Sort criteria supported by `NetworkMediaModelPrivate::getSortFunction`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortCriteria {
    #[default]
    Name,
    Mrl,
    FileSizeRaw64,
    FileModified,
    Duration,
}

impl SortCriteria {
    /// Parses a QML sort criteria string (defaults to `Name` like upstream `else`).
    pub fn from_name(criteria: &str) -> Self {
        match criteria {
            "mrl" => Self::Mrl,
            "fileSizeRaw64" => Self::FileSizeRaw64,
            "fileModified" => Self::FileModified,
            "duration" => Self::Duration,
            _ => Self::Name,
        }
    }
}

/// Sort direction corresponding to `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Representation of VLC `VLCDuration` backed by `VlcTick`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcDuration {
    ticks: VlcTick,
}

impl Default for VlcDuration {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VlcDuration {
    /// Invalid / unset duration.
    pub const fn invalid() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
        }
    }

    /// Constructs a duration from milliseconds (`vlc_tick_from_ms`).
    pub const fn from_ms(ms: i64) -> Self {
        if ms < 0 {
            Self::invalid()
        } else {
            Self {
                ticks: VLC_TICK_0 + vlc_tick_from_ms(ms),
            }
        }
    }

    /// Constructs a duration directly from `VlcTick`.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks }
    }

    /// Returns `true` when this duration holds a valid timestamp.
    pub const fn is_valid(self) -> bool {
        self.ticks != VLC_TICK_INVALID
    }

    /// Returns the underlying `VlcTick`.
    pub const fn ticks(self) -> VlcTick {
        self.ticks
    }

    /// Returns the duration in milliseconds (excluding `VLC_TICK_0` offset).
    pub const fn to_ms(self) -> i64 {
        if !self.is_valid() {
            -1
        } else {
            ms_from_vlc_tick(self.ticks - VLC_TICK_0)
        }
    }
}

/// Media library metadata item (`MLMedia`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlMedia {
    pub id: u64,
    pub valid: bool,
    pub duration: VlcDuration,
    pub progress: f64,
    pub banner_cover: String,
    pub small_cover: String,
}

impl Default for MlMedia {
    fn default() -> Self {
        Self {
            id: 0,
            valid: false,
            duration: VlcDuration::invalid(),
            progress: 0.0,
            banner_cover: String::new(),
            small_cover: String::new(),
        }
    }
}

impl MlMedia {
    /// Creates a valid `MlMedia` record.
    pub fn new(id: u64, duration: VlcDuration, progress: f64) -> Self {
        Self {
            id,
            valid: true,
            duration,
            progress,
            banner_cover: String::new(),
            small_cover: String::new(),
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.valid
    }

    pub const fn get_id(&self) -> u64 {
        self.id
    }

    pub const fn duration(&self) -> VlcDuration {
        self.duration
    }

    pub const fn progress(&self) -> f64 {
        self.progress
    }

    pub fn banner_cover(&self) -> &str {
        &self.banner_cover
    }

    pub fn small_cover(&self) -> &str {
        &self.small_cover
    }
}

/// Pure-Rust representation of VLC `input_item_t` (`SharedInputItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub psz_name: String,
    pub psz_uri: String,
    pub i_type: i32,
    pub artwork_url: Option<String>,
    pub meta: VlcMeta,
    pub stat_info: HashMap<String, String>,
}

impl InputItem {
    /// Creates a new `InputItem`.
    pub fn new(id: u64, name: impl Into<String>, uri: impl Into<String>, item_type: ItemType) -> Self {
        Self {
            id,
            psz_name: name.into(),
            psz_uri: uri.into(),
            i_type: item_type as i32,
            artwork_url: None,
            meta: VlcMeta::new(),
            stat_info: HashMap::new(),
        }
    }

    /// Mirrors `input_item_GetArtworkURL`.
    pub fn get_artwork_url(&self) -> Option<&str> {
        self.artwork_url.as_deref()
    }

    /// Mirrors `input_item_GetInfo(item, ".stat", key)`.
    pub fn get_stat_info(&self, key: &str) -> Option<&str> {
        self.stat_info.get(key).map(String::as_str)
    }

    /// Sets a `.stat` info entry (e.g. `"size"`, `"mtime"`).
    pub fn set_stat_info(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.stat_info.insert(key.into(), val.into());
    }
}

/// Node in an in-memory `MediaTree` (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTreeNode {
    pub item: Arc<InputItem>,
    pub children: Vec<MediaTreeNode>,
}

impl MediaTreeNode {
    pub fn new(item: Arc<InputItem>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }
}

/// Pure-Rust representation of `vlc_media_tree_t` (`MediaTreePtr`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaTree {
    pub tree_id: u64,
    pub root: Option<MediaTreeNode>,
}

impl MediaTree {
    pub fn new(tree_id: u64, root: Option<MediaTreeNode>) -> Self {
        Self { tree_id, root }
    }

    /// Mirrors `vlc_media_tree_Find(tree, target, &mediaNode, &parent)` returning
    /// `(found_node, parent_item)`.
    pub fn find<'a>(
        &'a self,
        target: &InputItem,
    ) -> Option<(&'a MediaTreeNode, Option<&'a Arc<InputItem>>)> {
        let root = self.root.as_ref()?;
        Self::find_recursive(root, None, target)
    }

    fn find_recursive<'a>(
        node: &'a MediaTreeNode,
        parent: Option<&'a Arc<InputItem>>,
        target: &InputItem,
    ) -> Option<(&'a MediaTreeNode, Option<&'a Arc<InputItem>>)> {
        if node.item.id == target.id && node.item.psz_uri == target.psz_uri {
            return Some((node, parent));
        }
        for child in &node.children {
            if let Some(found) = Self::find_recursive(child, Some(&node.item), target) {
                return Some(found);
            }
        }
        None
    }
}

/// Reference to a node inside a `MediaTree` (`NetworkTreeItem`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NetworkTreeItem {
    pub tree: Option<Arc<MediaTree>>,
    pub media: Option<Arc<InputItem>>,
}

impl NetworkTreeItem {
    pub fn new(tree: Arc<MediaTree>, media: Arc<InputItem>) -> Self {
        Self {
            tree: Some(tree),
            media: Some(media),
        }
    }

    /// Mirrors `NetworkTreeItem(NetworkTreeItem& parent, const SharedInputItem& item)`.
    pub fn with_parent(parent: &Self, item: Arc<InputItem>) -> Self {
        Self {
            tree: parent.tree.clone(),
            media: Some(item),
        }
    }

    /// Mirrors `operator bool()`.
    pub fn is_present(&self) -> bool {
        self.tree.is_some()
    }

    /// Mirrors `NetworkTreeItem::isValid()`.
    pub fn is_valid(&self) -> bool {
        match (&self.tree, &self.media) {
            (Some(tree), Some(media)) => tree.find(media).is_some(),
            _ => false,
        }
    }
}

/// Breadcrumb entry (`PathNode` in `networkmediamodel.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathNode {
    pub tree: NetworkTreeItem,
    pub display: String,
}

impl PathNode {
    pub fn new(tree: NetworkTreeItem, display: impl Into<String>) -> Self {
        Self {
            tree,
            display: display.into(),
        }
    }
}

/// Single network media item stored inside `NetworkMediaModelPrivate::m_items`.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworkMediaItem {
    pub name: String,
    pub main_mrl: String,
    pub protocol: String,
    pub item_type: ItemType,
    pub artwork: String,
    pub uri: String,
    pub indexed: bool,
    pub can_be_indexed: bool,
    pub tree: NetworkTreeItem,
    pub file_size: i64,
    pub file_modified: Option<i64>,
    pub media: MlMedia,
}

impl NetworkMediaItem {
    /// Returns `true` if `item_type == ItemType::Directory` (matches `isADir`).
    pub const fn is_dir(&self) -> bool {
        self.item_type.is_dir()
    }
}

/// Dynamic role value returned by `NetworkMediaModel::data` (mirrors `QVariant`).
#[derive(Debug, Clone, PartialEq)]
pub enum ModelValue {
    Empty,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    ItemType(ItemType),
    Tree(NetworkTreeItem),
    Media(MlMedia),
    Duration(VlcDuration),
    InputItem(Arc<InputItem>),
}

impl ModelValue {
    /// Mirrors `QVariant::toBool()`.
    pub fn to_bool(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Int(i) => *i != 0,
            Self::Float(f) => *f != 0.0,
            Self::String(s) => !s.is_empty() && s != "false" && s != "0",
            _ => false,
        }
    }
}

/// Playlist entry emitted by `insertIntoPlaylist`, `addToPlaylist`, and `addAndPlay`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistMediaEntry {
    pub item: Arc<InputItem>,
    pub start_playing: bool,
}

/// Trait abstracting VLC medialibrary folder indexing operations (`vlc_ml_*`).
pub trait MediaLibraryBackend {
    fn is_indexed(&self, uri_with_slash: &str) -> VlcResult<bool>;
    fn add_folder(&mut self, uri_with_slash: &str) -> VlcResult<()>;
    fn remove_folder(&mut self, uri_with_slash: &str) -> VlcResult<()>;
}

/// In-memory deterministic `MediaLibraryBackend` for pure-Rust use and testing.
#[derive(Debug, Default, Clone)]
pub struct InMemoryMediaLibrary {
    pub indexed_folders: HashSet<String>,
    pub queue_log: Vec<(String, String)>,
}

impl MediaLibraryBackend for InMemoryMediaLibrary {
    fn is_indexed(&self, uri_with_slash: &str) -> VlcResult<bool> {
        Ok(self.indexed_folders.contains(uri_with_slash))
    }

    fn add_folder(&mut self, uri_with_slash: &str) -> VlcResult<()> {
        self.indexed_folders.insert(uri_with_slash.to_string());
        self.queue_log
            .push((ML_FOLDER_ADD_QUEUE.to_string(), format!("+{uri_with_slash}")));
        Ok(())
    }

    fn remove_folder(&mut self, uri_with_slash: &str) -> VlcResult<()> {
        self.indexed_folders.remove(uri_with_slash);
        self.queue_log
            .push((ML_FOLDER_ADD_QUEUE.to_string(), format!("-{uri_with_slash}")));
        Ok(())
    }
}

/// Signal emission counters corresponding to Qt `signals:` on `NetworkMediaModel`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ModelSignalLog {
    pub name_changed: u64,
    pub url_changed: u64,
    pub type_changed: u64,
    pub is_indexed_changed: u64,
    pub can_be_indexed_changed: u64,
    pub ctx_changed: u64,
    pub tree_changed: u64,
    pub path_changed: u64,
    pub loading_changed: u64,
    pub data_changed: u64,
}

/// Extracts lowercase URL scheme from an encoded MRL/URI string.
pub fn url_scheme(uri: &str) -> String {
    match uri.split_once(':') {
        Some((scheme, _)) => scheme.to_ascii_lowercase(),
        None => String::new(),
    }
}

/// Appends `'/'` matching `QByteArray(uri).append('/')` in `networkmediamodel.cpp`.
pub fn append_trailing_slash(uri: &str) -> String {
    let mut out = String::with_capacity(uri.len() + 1);
    out.push_str(uri);
    out.push('/');
    out
}

/// Case-insensitive string comparison matching `QString::compare(a, b, Qt::CaseInsensitive)`.
pub fn compare_case_insensitive(a: &str, b: &str) -> Ordering {
    let mut it_a = a.chars().flat_map(|c| c.to_lowercase());
    let mut it_b = b.chars().flat_map(|c| c.to_lowercase());
    loop {
        match (it_a.next(), it_b.next()) {
            (Some(ca), Some(cb)) => match ca.cmp(&cb) {
                Ordering::Equal => continue,
                non_eq => return non_eq,
            },
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
        }
    }
}

/// Case-insensitive substring search matching `QString::contains(pattern, Qt::CaseInsensitive)`.
pub fn contains_case_insensitive(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let h_lower = haystack.to_lowercase();
    let n_lower = needle.to_lowercase();
    h_lower.contains(&n_lower)
}

/// Compares two items by medialibrary duration (`compareMediaDuration` in upstream).
pub fn compare_media_duration(l: &NetworkMediaItem, r: &NetworkMediaItem) -> Ordering {
    let l_has = l.media.is_valid();
    let r_has = r.media.is_valid();
    if l_has != r_has {
        return if l_has {
            Ordering::Greater
        } else {
            Ordering::Less
        };
    }
    if !l_has && !r_has {
        return Ordering::Equal;
    }
    l.media.duration().cmp(&r.media.duration())
}

/// Compares two `NetworkMediaItem`s according to `NetworkMediaModelPrivate::getSortFunction`.
///
/// Directories (`ItemType::Directory`) always sort before non-directories regardless of
/// `sort_order`.
pub fn compare_network_items(
    a: &NetworkMediaItem,
    b: &NetworkMediaItem,
    criteria: SortCriteria,
    order: SortOrder,
) -> Ordering {
    let a_dir = a.is_dir();
    let b_dir = b.is_dir();
    if a_dir != b_dir {
        return if a_dir {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }

    match criteria {
        SortCriteria::Mrl => match order {
            SortOrder::Descending => b.main_mrl.cmp(&a.main_mrl),
            SortOrder::Ascending => a.main_mrl.cmp(&b.main_mrl),
        },
        // Preserves upstream C++ comparator ordering in getSortFunction() lines 298-319:
        // Descending uses `<` and Ascending uses `>`.
        SortCriteria::FileSizeRaw64 => match order {
            SortOrder::Descending => a.file_size.cmp(&b.file_size),
            SortOrder::Ascending => b.file_size.cmp(&a.file_size),
        },
        SortCriteria::FileModified => match order {
            SortOrder::Descending => a.file_modified.cmp(&b.file_modified),
            SortOrder::Ascending => b.file_modified.cmp(&a.file_modified),
        },
        SortCriteria::Duration => match order {
            SortOrder::Descending => compare_media_duration(b, a),
            SortOrder::Ascending => compare_media_duration(a, b),
        },
        SortCriteria::Name => match order {
            SortOrder::Descending => compare_case_insensitive(&b.name, &a.name),
            SortOrder::Ascending => compare_case_insensitive(&a.name, &b.name),
        },
    }
}

/// Pure-Rust model implementing `NetworkMediaModel` and `NetworkMediaModelPrivate`.
#[derive(Debug)]
pub struct NetworkMediaModel<M: MediaLibraryBackend = InMemoryMediaLibrary> {
    pub ctx_ready: bool,
    pub preparser_available: bool,
    pub media_lib: Option<M>,
    pub has_tree: bool,
    pub qml_initializing: bool,
    pub loading: bool,

    preparse_sem_available: bool,
    parser_req_id: Option<u64>,
    next_req_id: u64,
    listener_active: bool,

    pub items: HashMap<String, Arc<NetworkMediaItem>>,
    pub ml_medias: HashSet<String>,
    cached_rows: Vec<Arc<NetworkMediaItem>>,
    cache_dirty: bool,
    loaded_count: usize,
    pub revision: u64,

    // Properties of the current node
    pub name: String,
    pub url: String,
    pub item_type: ItemType,
    pub indexed: bool,
    pub can_be_indexed: bool,

    pub tree_item: NetworkTreeItem,
    pub path: Vec<PathNode>,

    pub sort_criteria: SortCriteria,
    pub sort_order: SortOrder,
    pub search_pattern: String,

    pub playlist: Vec<PlaylistMediaEntry>,
    pub signals: ModelSignalLog,
}

impl<M: MediaLibraryBackend> Default for NetworkMediaModel<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: MediaLibraryBackend> NetworkMediaModel<M> {
    /// Creates an empty `NetworkMediaModel` matching `NetworkMediaModelPrivate(pub)`.
    pub fn new() -> Self {
        Self {
            ctx_ready: false,
            preparser_available: true,
            media_lib: None,
            has_tree: false,
            qml_initializing: false,
            loading: false,
            preparse_sem_available: true,
            parser_req_id: None,
            next_req_id: 1,
            listener_active: false,
            items: HashMap::new(),
            ml_medias: HashSet::new(),
            cached_rows: Vec::new(),
            cache_dirty: true,
            loaded_count: 0,
            revision: 0,
            name: String::new(),
            url: String::new(),
            item_type: ItemType::Unknown,
            indexed: false,
            can_be_indexed: false,
            tree_item: NetworkTreeItem::default(),
            path: Vec::new(),
            sort_criteria: SortCriteria::Name,
            sort_order: SortOrder::Ascending,
            search_pattern: String::new(),
            playlist: Vec::new(),
            signals: ModelSignalLog::default(),
        }
    }

    /// Returns the role name map matching `NetworkMediaModel::roleNames()`.
    pub fn role_names() -> HashMap<i32, &'static str> {
        let mut roles = HashMap::new();
        roles.insert(NetworkRole::BaseName as i32, "name");
        roles.insert(NetworkRole::BaseMrl as i32, "mrl");
        roles.insert(NetworkRole::BaseType as i32, "type");
        roles.insert(NetworkRole::BaseProtocol as i32, "protocol");
        roles.insert(NetworkRole::BaseArtwork as i32, "artwork");
        roles.insert(NetworkRole::BaseArtworkFallback as i32, "artworkFallback");
        roles.insert(NetworkRole::Indexed as i32, "indexed");
        roles.insert(NetworkRole::CanIndex as i32, "can_index");
        roles.insert(NetworkRole::Tree as i32, "tree");
        roles.insert(NetworkRole::FileSize as i32, "fileSizeRaw64");
        roles.insert(NetworkRole::FileModified as i32, "fileModified");
        roles.insert(NetworkRole::Media as i32, "media");
        roles.insert(NetworkRole::MediaProgress as i32, "progress");
        roles.insert(NetworkRole::MediaDuration as i32, "duration");
        roles.insert(NetworkRole::Url as i32, "url");
        roles
    }

    /// Mirrors `NetworkBaseModel::artworkFallbackForType`.
    pub const fn artwork_fallback_for_type(item_type: ItemType) -> &'static str {
        match item_type {
            ItemType::Disc => "qrc:///sd/disc.svg",
            ItemType::Card => "qrc:///sd/capture-card.svg",
            ItemType::Stream => "qrc:///sd/stream.svg",
            ItemType::Playlist => "qrc:///sd/playlist.svg",
            ItemType::File => "qrc:///sd/file.svg",
            _ => "qrc:///sd/directory.svg",
        }
    }

    /// Mirrors `NetworkMediaModelPrivate::canBeIndexed`.
    pub fn can_be_indexed_url(&self, url: &str, item_type: ItemType) -> bool {
        self.media_lib.is_some()
            && item_type != ItemType::File
            && matches!(url_scheme(url).as_str(), "smb" | "ftp" | "file")
    }

    /// Updates the search filter and invalidates the view cache.
    pub fn set_search_pattern(&mut self, pattern: impl Into<String>) {
        self.search_pattern = pattern.into();
        self.invalidate_cache();
    }

    /// Updates the sort criteria/order and invalidates the view cache.
    pub fn set_sort(&mut self, criteria: SortCriteria, order: SortOrder) {
        self.sort_criteria = criteria;
        self.sort_order = order;
        self.invalidate_cache();
    }

    fn invalidate_cache(&mut self) {
        self.cache_dirty = true;
    }

    /// Materializes `getModelData(pattern)` sorted via `compare_network_items`.
    pub fn rebuild_cache(&mut self) {
        if !self.cache_dirty {
            return;
        }
        let mut rows = self.get_model_data(&self.search_pattern);
        let criteria = self.sort_criteria;
        let order = self.sort_order;
        rows.sort_by(|a, b| compare_network_items(a, b, criteria, order));
        self.loaded_count = rows.len();
        self.cached_rows = rows;
        self.cache_dirty = false;
        self.signals.data_changed += 1;
    }

    /// Mirrors `NetworkMediaModelPrivate::getModelData(pattern)`.
    pub fn get_model_data(&self, pattern: &str) -> Vec<Arc<NetworkMediaItem>> {
        let mut items = Vec::with_capacity(self.items.len() / 2);
        for item in self.items.values() {
            if contains_case_insensitive(&item.name, pattern) {
                items.push(Arc::clone(item));
            }
        }
        items
    }

    /// Mirrors `NetworkMediaModelPrivate::getItemForRow(row)`.
    pub fn get_item_for_row(&mut self, row: usize) -> Option<&Arc<NetworkMediaItem>> {
        self.rebuild_cache();
        self.cached_rows.get(row)
    }

    pub fn row_count(&mut self) -> usize {
        self.rebuild_cache();
        self.cached_rows.len()
    }

    pub fn loaded_count(&mut self) -> usize {
        self.rebuild_cache();
        self.loaded_count
    }

    pub fn maximum_count(&mut self) -> usize {
        self.row_count()
    }

    /// Mirrors `NetworkMediaModel::flags`.
    pub fn flags(&mut self, row: usize) -> u32 {
        if row < self.row_count() {
            ITEM_FLAG_ENABLED | ITEM_FLAG_SELECTABLE | ITEM_FLAG_EDITABLE
        } else {
            ITEM_FLAG_EDITABLE
        }
    }

    /// Mirrors `NetworkBaseModel::basedata`.
    pub fn basedata(&self, item: &NetworkMediaItem, role: i32) -> ModelValue {
        match NetworkRole::from_i32(role) {
            Some(NetworkRole::BaseName) => ModelValue::String(item.name.trim().to_string()),
            Some(NetworkRole::BaseMrl) => ModelValue::String(item.main_mrl.clone()),
            Some(NetworkRole::BaseType) => ModelValue::ItemType(item.item_type),
            Some(NetworkRole::BaseProtocol) => ModelValue::String(item.protocol.clone()),
            Some(NetworkRole::BaseArtwork) => ModelValue::String(item.artwork.clone()),
            Some(NetworkRole::BaseArtworkFallback) => {
                ModelValue::String(Self::artwork_fallback_for_type(item.item_type).to_string())
            }
            _ => ModelValue::Empty,
        }
    }

    /// Mirrors `NetworkMediaModel::data(index, role)`.
    pub fn data(&mut self, row: usize, role: i32) -> ModelValue {
        if !self.ctx_ready {
            return ModelValue::Empty;
        }
        let Some(item) = self.get_item_for_row(row).cloned() else {
            return ModelValue::Empty;
        };

        match NetworkRole::from_i32(role) {
            Some(NetworkRole::Indexed) => ModelValue::Bool(item.indexed),
            Some(NetworkRole::CanIndex) => ModelValue::Bool(item.can_be_indexed),
            Some(NetworkRole::Tree) => ModelValue::Tree(item.tree.clone()),
            Some(NetworkRole::BaseArtwork) => {
                if !item.artwork.is_empty() {
                    return ModelValue::String(item.artwork.clone());
                }
                if item.media.is_valid() {
                    let banner = item.media.banner_cover();
                    if !banner.is_empty() {
                        return ModelValue::String(banner.to_string());
                    }
                    return ModelValue::String(item.media.small_cover().to_string());
                }
                ModelValue::Empty
            }
            Some(NetworkRole::FileSize) => ModelValue::Int(item.file_size),
            Some(NetworkRole::FileModified) => match item.file_modified {
                Some(ts) => ModelValue::Int(ts),
                None => ModelValue::Empty,
            },
            Some(NetworkRole::Media) => {
                if item.media.is_valid() {
                    ModelValue::Media(item.media.clone())
                } else {
                    ModelValue::Empty
                }
            }
            Some(NetworkRole::MediaProgress) => {
                if item.media.is_valid() {
                    ModelValue::Float(item.media.progress())
                } else {
                    ModelValue::Empty
                }
            }
            Some(NetworkRole::MediaDuration) => {
                if item.media.is_valid() {
                    let duration = item.media.duration();
                    if duration.is_valid() {
                        ModelValue::Duration(duration)
                    } else {
                        ModelValue::Empty
                    }
                } else {
                    ModelValue::Empty
                }
            }
            Some(NetworkRole::Url) => ModelValue::String(item.uri.clone()),
            _ => self.basedata(&item, role),
        }
    }

    /// Mirrors `NetworkMediaModelPrivate::mediaUpdated`.
    pub fn media_updated(&mut self, mrl: &str, media: MlMedia) {
        let Some(existing) = self.items.get(mrl) else {
            return;
        };
        let mut updated = (**existing).clone();
        updated.media = media;
        self.items.insert(mrl.to_string(), Arc::new(updated));
        self.revision += 1;
        self.invalidate_cache();
    }

    /// Mirrors `NetworkMediaModelPrivate::setIntexedState`.
    pub fn set_indexed_state(&mut self, uri: &str, indexed: bool) {
        let Some(existing) = self.items.get(uri) else {
            return;
        };
        if existing.indexed == indexed {
            return;
        }
        let mut updated = (**existing).clone();
        updated.indexed = indexed;
        self.items.insert(uri.to_string(), Arc::new(updated));
        self.revision += 1;
        self.invalidate_cache();
    }

    /// Mirrors `NetworkMediaModelPrivate::removeItem`.
    pub fn remove_item(&mut self, node: &InputItem, items_list: &[Arc<InputItem>]) {
        let matches_node = self
            .tree_item
            .media
            .as_ref()
            .is_some_and(|m| m.id == node.id && m.psz_uri == node.psz_uri);
        if !matches_node {
            return;
        }

        for p_item in items_list {
            let item_scheme = url_scheme(&p_item.psz_uri);
            let found_key = self.items.iter().find_map(|(key, entry)| {
                let same_name =
                    compare_case_insensitive(&p_item.psz_name, &entry.name) == Ordering::Equal;
                let same_scheme = item_scheme == url_scheme(&entry.main_mrl);
                if same_name && same_scheme {
                    Some(key.clone())
                } else {
                    None
                }
            });

            if let Some(key) = found_key {
                if let Some(removed) = self.items.remove(&key) {
                    if removed.media.is_valid() {
                        self.ml_medias.remove(&removed.uri);
                    }
                }
            }
        }

        self.revision += 1;
        self.invalidate_cache();
    }

    /// Mirrors `NetworkMediaModelPrivate::refreshMediaList`.
    pub fn refresh_media_list(
        &mut self,
        tree_item: &NetworkTreeItem,
        children: Vec<Arc<InputItem>>,
        clear: bool,
    ) {
        if clear {
            self.items.clear();
            self.ml_medias.clear();
        }

        for input_item in children {
            let item_type = ItemType::from_i32(input_item.i_type);
            let main_mrl = if item_type.is_dir_or_node() {
                append_trailing_slash(&input_item.psz_uri)
            } else {
                input_item.psz_uri.clone()
            };
            let can_be_indexed = self.can_be_indexed_url(&main_mrl, item_type);
            let artwork = input_item
                .get_artwork_url()
                .unwrap_or_default()
                .to_string();
            let file_size = input_item
                .get_stat_info("size")
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            let file_modified = input_item
                .get_stat_info("mtime")
                .and_then(|s| s.parse::<i64>().ok());

            let mut indexed = false;
            if let Some(ml) = &self.media_lib {
                if can_be_indexed {
                    let ml_uri = append_trailing_slash(&input_item.psz_uri);
                    if let Ok(state) = ml.is_indexed(&ml_uri) {
                        indexed = state;
                    }
                }
            }

            let uri = input_item.psz_uri.clone();
            let item = Arc::new(NetworkMediaItem {
                name: input_item.psz_name.clone(),
                main_mrl,
                protocol: String::new(),
                item_type,
                artwork,
                uri: uri.clone(),
                indexed,
                can_be_indexed,
                tree: NetworkTreeItem::with_parent(tree_item, Arc::clone(&input_item)),
                file_size,
                file_modified,
                media: MlMedia::default(),
            });

            self.items.insert(uri.clone(), item);
            if self.media_lib.is_some() && item_type == ItemType::File {
                self.ml_medias.insert(uri);
            }
        }

        self.revision += 1;
        self.invalidate_cache();
    }

    /// Mirrors `NetworkMediaModelPrivate::initializeModel`.
    pub fn initialize_model(&mut self) -> bool {
        if !self.ctx_ready || !self.has_tree || self.qml_initializing {
            return false;
        }
        if !self.preparser_available {
            return false;
        }

        self.listener_active = false;
        self.items.clear();
        self.ml_medias.clear();

        if !self.tree_item.is_present() {
            return false;
        }

        let tree = match self.tree_item.tree.as_ref() {
            Some(t) => Arc::clone(t),
            None => return false,
        };

        if let Some(media) = self.tree_item.media.as_ref().cloned() {
            self.name = media.psz_name.clone();
            self.signals.name_changed += 1;

            self.url = append_trailing_slash(&media.psz_uri);
            self.signals.url_changed += 1;

            self.item_type = ItemType::from_i32(media.i_type);
            self.signals.type_changed += 1;

            self.can_be_indexed = self.can_be_indexed_url(&self.url, self.item_type);
            self.signals.can_be_indexed_changed += 1;

            if let Some(ml) = &self.media_lib {
                let uri = append_trailing_slash(&media.psz_uri);
                if let Ok(is_idx) = ml.is_indexed(&uri) {
                    self.indexed = is_idx;
                    self.signals.is_indexed_changed += 1;
                }
            }
        }

        // Cancel any previous preparse request
        if self.parser_req_id.is_some() {
            self.parser_req_id = None;
            self.preparse_sem_available = true;
        }

        let mut path_deque = VecDeque::new();
        path_deque.push_back(PathNode::new(self.tree_item.clone(), self.name.clone()));

        let mut item_list = Vec::new();
        if let Some(target) = self.tree_item.media.as_ref() {
            if let Some((media_node, mut parent_opt)) = tree.find(target) {
                item_list.reserve(media_node.children.len());
                for child in &media_node.children {
                    item_list.push(Arc::clone(&child.item));
                }

                while let Some(parent_item) = parent_opt {
                    path_deque.push_front(PathNode::new(
                        NetworkTreeItem::with_parent(&self.tree_item, Arc::clone(parent_item)),
                        parent_item.psz_name.clone(),
                    ));
                    parent_opt = match tree.find(parent_item) {
                        Some((_, grand_parent)) => grand_parent,
                        None => break,
                    };
                }
            }
        }

        self.path = path_deque.into_iter().collect();
        if !item_list.is_empty() {
            let tree_snapshot = self.tree_item.clone();
            self.refresh_media_list(&tree_snapshot, item_list, true);
        }
        self.signals.path_changed += 1;

        // Acquire preparse semaphore and start new preparse request
        self.preparse_sem_available = false;
        self.loading = true;
        self.parser_req_id = Some(self.next_req_id);
        self.next_req_id += 1;
        self.listener_active = true;

        true
    }

    /// Mirrors `NetworkMediaModel::setData`.
    pub fn set_data(&mut self, row: usize, value: ModelValue, role: i32) -> bool {
        if self.media_lib.is_none() {
            return false;
        }
        if role != NetworkRole::Indexed as i32 {
            return false;
        }

        let enabled = value.to_bool();
        let Some(item) = self.get_item_for_row(row).cloned() else {
            return false;
        };

        if item.indexed == enabled {
            return true;
        }

        let ml_uri = append_trailing_slash(&item.uri);
        let res = if let Some(ml) = &mut self.media_lib {
            if enabled {
                ml.add_folder(&ml_uri)
            } else {
                ml.remove_folder(&ml_uri)
            }
        } else {
            return false;
        };

        if res.is_ok() {
            self.set_indexed_state(&item.uri, enabled);
        }
        true
    }

    /// Mirrors `NetworkMediaModel::setIndexed`.
    pub fn set_indexed(&mut self, indexed: bool) {
        if indexed == self.indexed || !self.can_be_indexed {
            return;
        }
        let url = self.url.clone();
        let ok = if let Some(ml) = &mut self.media_lib {
            if indexed {
                ml.add_folder(&url).is_ok()
            } else {
                ml.remove_folder(&url).is_ok()
            }
        } else {
            false
        };

        if ok {
            self.indexed = indexed;
            self.signals.is_indexed_changed += 1;
        }
    }

    /// Mirrors `NetworkMediaModel::setCtx`.
    pub fn set_ctx(&mut self, media_lib: Option<M>) {
        self.ctx_ready = true;
        self.media_lib = media_lib;
        self.initialize_model();
        self.signals.ctx_changed += 1;
    }

    /// Mirrors `NetworkMediaModel::setTree`.
    pub fn set_tree(&mut self, parent_tree: Option<NetworkTreeItem>) {
        self.tree_item = parent_tree.unwrap_or_default();
        self.has_tree = true;
        self.initialize_model();
        self.signals.tree_changed += 1;
    }

    /// Mirrors `NetworkMediaModel::insertIntoPlaylist`.
    pub fn insert_into_playlist(&mut self, rows: &[usize], playlist_index: isize) -> bool {
        if !(self.ctx_ready && self.has_tree) {
            return false;
        }
        let mut entries = Vec::with_capacity(rows.len());
        for &row in rows {
            if let Some(media) = self
                .get_item_for_row(row)
                .and_then(|item| item.tree.media.as_ref().map(Arc::clone))
            {
                entries.push(PlaylistMediaEntry {
                    item: media,
                    start_playing: false,
                });
            }
        }
        if entries.is_empty() {
            return false;
        }

        let insert_pos = if playlist_index < 0 {
            self.playlist.len()
        } else {
            (playlist_index as usize).min(self.playlist.len())
        };
        self.playlist.splice(insert_pos..insert_pos, entries);
        true
    }

    /// Mirrors `NetworkMediaModel::addToPlaylist(int)`.
    pub fn add_to_playlist(&mut self, row: usize) -> bool {
        if !(self.ctx_ready && self.has_tree) {
            return false;
        }
        let Some(media) = self
            .get_item_for_row(row)
            .and_then(|item| item.tree.media.as_ref().map(Arc::clone))
        else {
            return false;
        };
        self.playlist.push(PlaylistMediaEntry {
            item: media,
            start_playing: false,
        });
        true
    }

    /// Mirrors `NetworkMediaModel::addToPlaylist(const QModelIndexList&)`.
    pub fn add_to_playlist_many(&mut self, rows: &[usize]) -> bool {
        let mut ret = false;
        for &row in rows {
            ret |= self.add_to_playlist(row);
        }
        ret
    }

    /// Mirrors `NetworkMediaModel::addAndPlay(int)`.
    pub fn add_and_play(&mut self, row: usize) -> bool {
        if !(self.ctx_ready && self.has_tree) {
            return false;
        }
        let Some(media) = self
            .get_item_for_row(row)
            .and_then(|item| item.tree.media.as_ref().map(Arc::clone))
        else {
            return false;
        };
        self.playlist.push(PlaylistMediaEntry {
            item: media,
            start_playing: true,
        });
        true
    }

    /// Mirrors `NetworkMediaModel::addAndPlay(const QModelIndexList&)`.
    pub fn add_and_play_many(&mut self, rows: &[usize]) -> bool {
        let mut ret = false;
        for &row in rows {
            if !ret {
                ret |= self.add_and_play(row);
            } else {
                ret |= self.add_to_playlist(row);
            }
        }
        ret
    }

    /// Mirrors `NetworkMediaModel::getItemsForIndexes`.
    pub fn get_items_for_indexes(&mut self, rows: &[usize]) -> Vec<Arc<InputItem>> {
        if rows.is_empty() {
            return Vec::new();
        }
        self.rebuild_cache();
        let mut out = Vec::with_capacity(rows.len());
        for &row in rows {
            if let Some(item) = self.get_item_for_row(row) {
                if let Some(media) = &item.tree.media {
                    out.push(Arc::clone(media));
                }
            }
        }
        out
    }

    /// Mirrors `NetworkMediaModelPrivate::ListenerCb::onItemCleared`.
    pub fn on_item_cleared(&mut self, node: &InputItem) {
        let matches = self
            .tree_item
            .media
            .as_ref()
            .is_some_and(|m| m.id == node.id && m.psz_uri == node.psz_uri);
        if !matches {
            return;
        }

        let item_list = match (&self.tree_item.tree, &self.tree_item.media) {
            (Some(tree), Some(media)) => match tree.find(media) {
                Some((res, _)) => res.children.iter().map(|c| Arc::clone(&c.item)).collect(),
                None => return,
            },
            _ => return,
        };

        let snapshot = self.tree_item.clone();
        self.refresh_media_list(&snapshot, item_list, true);
    }

    /// Mirrors `NetworkMediaModelPrivate::ListenerCb::onItemAdded`.
    pub fn on_item_added(&mut self, parent: &InputItem, children: Vec<Arc<InputItem>>) {
        let matches = self
            .tree_item
            .media
            .as_ref()
            .is_some_and(|m| m.id == parent.id && m.psz_uri == parent.psz_uri);
        if matches {
            let snapshot = self.tree_item.clone();
            self.refresh_media_list(&snapshot, children, false);
        }
    }

    /// Mirrors `NetworkMediaModelPrivate::ListenerCb::onItemRemoved`.
    pub fn on_item_removed(&mut self, node: &InputItem, children: &[Arc<InputItem>]) {
        self.remove_item(node, children);
    }

    /// Mirrors `NetworkMediaModelPrivate::ListenerCb::onItemPreparseEnded`.
    pub fn on_item_preparse_ended(&mut self, node: &InputItem, _status: i32) {
        self.preparse_sem_available = true;
        let matches = self
            .tree_item
            .media
            .as_ref()
            .is_some_and(|m| m.id == node.id && m.psz_uri == node.psz_uri);
        if !matches {
            return;
        }
        self.loading = false;
        self.signals.loading_changed += 1;
    }

    // Property getters matching `NetworkMediaModel::get*` / `is*` / `can*`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_url(&self) -> &str {
        &self.url
    }

    pub const fn get_type(&self) -> ItemType {
        self.item_type
    }

    pub const fn is_indexed(&self) -> bool {
        self.indexed
    }

    pub const fn can_be_indexed(&self) -> bool {
        self.can_be_indexed
    }

    pub fn get_path(&self) -> &[PathNode] {
        &self.path
    }

    pub const fn get_tree(&self) -> &NetworkTreeItem {
        &self.tree_item
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sample_tree() -> (Arc<MediaTree>, Arc<InputItem>, Arc<InputItem>) {
        let root_item = Arc::new(InputItem::new(1, "SMB Root", "smb://nas", ItemType::Node));
        let share_item = Arc::new(InputItem::new(2, "Movies", "smb://nas/movies", ItemType::Directory));

        let mut dir_b = InputItem::new(3, "beta_dir", "smb://nas/movies/beta", ItemType::Directory);
        dir_b.set_stat_info("size", "0");

        let mut file_a = InputItem::new(4, "Alpha.mkv", "smb://nas/movies/Alpha.mkv", ItemType::File);
        file_a.set_stat_info("size", "1024");
        file_a.set_stat_info("mtime", "1700000000");
        file_a.artwork_url = Some("smb://nas/movies/Alpha.jpg".to_string());

        let mut file_c = InputItem::new(5, "gamma.mp4", "smb://nas/movies/gamma.mp4", ItemType::File);
        file_c.set_stat_info("size", "512");
        file_c.set_stat_info("mtime", "1700000100");

        let mut share_node = MediaTreeNode::new(Arc::clone(&share_item));
        share_node.children.push(MediaTreeNode::new(Arc::new(file_c)));
        share_node.children.push(MediaTreeNode::new(Arc::new(dir_b)));
        share_node.children.push(MediaTreeNode::new(Arc::new(file_a)));

        let mut root_node = MediaTreeNode::new(Arc::clone(&root_item));
        root_node.children.push(share_node);

        let tree = Arc::new(MediaTree::new(10, Some(root_node)));
        (tree, root_item, share_item)
    }

    #[test]
    fn test_role_names_and_artwork_fallbacks() {
        let roles = NetworkMediaModel::<InMemoryMediaLibrary>::role_names();
        assert_eq!(roles.get(&(NetworkRole::Indexed as i32)), Some(&"indexed"));
        assert_eq!(roles.get(&(NetworkRole::CanIndex as i32)), Some(&"can_index"));
        assert_eq!(roles.get(&(NetworkRole::FileSize as i32)), Some(&"fileSizeRaw64"));
        assert_eq!(roles.get(&(NetworkRole::Url as i32)), Some(&"url"));
        assert_eq!(
            NetworkMediaModel::<InMemoryMediaLibrary>::artwork_fallback_for_type(ItemType::Disc),
            "qrc:///sd/disc.svg"
        );
        assert_eq!(
            NetworkMediaModel::<InMemoryMediaLibrary>::artwork_fallback_for_type(ItemType::File),
            "qrc:///sd/file.svg"
        );
    }

    #[test]
    fn test_initialize_model_sorting_path_and_indexing() {
        let (tree, _root, share) = build_sample_tree();
        let mut ml = InMemoryMediaLibrary::default();
        ml.add_folder("smb://nas/movies/").unwrap();

        let mut model = NetworkMediaModel::new();
        model.set_ctx(Some(ml));
        model.set_tree(Some(NetworkTreeItem::new(Arc::clone(&tree), Arc::clone(&share))));

        assert_eq!(model.get_name(), "Movies");
        assert_eq!(model.get_url(), "smb://nas/movies/");
        assert_eq!(model.get_type(), ItemType::Directory);
        assert!(model.can_be_indexed());
        assert!(model.is_indexed());
        assert_eq!(model.get_path().len(), 2);
        assert_eq!(model.get_path()[0].display, "SMB Root");
        assert_eq!(model.get_path()[1].display, "Movies");

        // Directories must always come first, then files sorted case-insensitively.
        assert_eq!(model.row_count(), 3);
        assert_eq!(
            model.data(0, NetworkRole::BaseName as i32),
            ModelValue::String("beta_dir".to_string())
        );
        assert_eq!(
            model.data(1, NetworkRole::BaseName as i32),
            ModelValue::String("Alpha.mkv".to_string())
        );
        assert_eq!(
            model.data(2, NetworkRole::BaseName as i32),
            ModelValue::String("gamma.mp4".to_string())
        );

        // Toggle directory indexing via setData.
        assert!(model.set_data(0, ModelValue::Bool(true), NetworkRole::Indexed as i32));
        assert_eq!(
            model.data(0, NetworkRole::Indexed as i32),
            ModelValue::Bool(true)
        );
        assert_eq!(
            model.data(1, NetworkRole::CanIndex as i32),
            ModelValue::Bool(false)
        );
    }

    #[test]
    fn test_media_update_duration_sort_and_remove() {
        let (tree, _root, share) = build_sample_tree();
        let mut model = NetworkMediaModel::<InMemoryMediaLibrary>::new();
        model.set_ctx(Some(InMemoryMediaLibrary::default()));
        model.set_tree(Some(NetworkTreeItem::new(tree, Arc::clone(&share))));

        let media_alpha = MlMedia::new(101, VlcDuration::from_ms(120_000), 0.25);
        model.media_updated("smb://nas/movies/Alpha.mkv", media_alpha);

        model.set_sort(SortCriteria::Duration, SortOrder::Descending);
        assert_eq!(
            model.data(0, NetworkRole::BaseName as i32),
            ModelValue::String("beta_dir".to_string())
        );
        assert_eq!(
            model.data(1, NetworkRole::BaseName as i32),
            ModelValue::String("Alpha.mkv".to_string())
        );
        assert_eq!(
            model.data(1, NetworkRole::MediaProgress as i32),
            ModelValue::Float(0.25)
        );

        let removed = Arc::new(InputItem::new(
            4,
            "alpha.mkv",
            "smb://nas/movies/Alpha.mkv",
            ItemType::File,
        ));
        model.on_item_removed(&share, &[removed]);
        assert_eq!(model.row_count(), 2);
    }

    #[test]
    fn test_playlist_actions_and_preparse_lifecycle() {
        let (tree, _root, share) = build_sample_tree();
        let mut model = NetworkMediaModel::<InMemoryMediaLibrary>::new();
        model.set_ctx(Some(InMemoryMediaLibrary::default()));
        model.set_tree(Some(NetworkTreeItem::new(tree, Arc::clone(&share))));

        assert!(model.loading);
        model.on_item_preparse_ended(&share, 0);
        assert!(!model.loading);
        assert_eq!(model.signals.loading_changed, 1);

        assert!(model.add_and_play_many(&[1, 2]));
        assert_eq!(model.playlist.len(), 2);
        assert!(model.playlist[0].start_playing);
        assert!(!model.playlist[1].start_playing);

        assert!(model.insert_into_playlist(&[0], 0));
        assert_eq!(model.playlist.len(), 3);
        assert_eq!(model.playlist[0].item.psz_name, "beta_dir");
        assert_eq!(model.get_items_for_indexes(&[0, 2]).len(), 2);
    }
}
