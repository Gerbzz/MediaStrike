//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/networkmediamodel.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/network/networkmediamodel.hpp` (~191 LOC)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Upstream license: GPL-2.0-or-later (within VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase)
//!
//! Exposes pure-Rust equivalents of the declarations in `networkmediamodel.hpp`:
//! - `NetworkTreeItem`: lightweight handle binding a `SharedMediaSourceModel`,
//!   `MediaTreePtr`, and `SharedInputItem`, including `is_valid()` lookup against
//!   the media tree.
//! - `PathNode`: breadcrumb path entry pairing a `NetworkTreeItem` with its
//!   display string.
//! - `NetworkMediaRole`: model data roles extending `NetworkBaseModel::Role`
//!   starting at `NETWORK_BASE_MAX`.
//! - `NetworkMediaModel`: reactive list model over a network media tree node,
//!   exposing properties (`ctx`, `tree`, `path`, `name`, `url`, `type`,
//!   `indexed`, `can_be_indexed`), `data`/`role_names`/`flags`/`set_data`,
//!   playlist operations (`insert_into_playlist`, `add_to_playlist*`,
//!   `add_and_play*`), batch item lookup (`get_items_for_indexes`), and
//!   change signal tracking.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Qt `Qt::UserRole` baseline (`0x0100` = 256).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Base model roles from `NetworkBaseModel::Role` (`networkbasemodel.hpp`).
pub const NETWORK_BASE_NAME: i32 = QT_USER_ROLE + 1;
pub const NETWORK_BASE_MRL: i32 = QT_USER_ROLE + 2;
pub const NETWORK_BASE_TYPE: i32 = QT_USER_ROLE + 3;
pub const NETWORK_BASE_PROTOCOL: i32 = QT_USER_ROLE + 4;
pub const NETWORK_BASE_ARTWORK: i32 = QT_USER_ROLE + 5;
pub const NETWORK_BASE_ARTWORK_FALLBACK: i32 = QT_USER_ROLE + 6;
pub const NETWORK_BASE_MAX: i32 = QT_USER_ROLE + 7;

/// Qt-equivalent `input_item_type_e` (`NetworkBaseModel::ItemType`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ItemType {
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

impl ItemType {
    /// Converts a raw integer `input_item_type_e` value to `ItemType`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::TypeUnknown),
            1 => Some(Self::TypeFile),
            2 => Some(Self::TypeDirectory),
            3 => Some(Self::TypeDisc),
            4 => Some(Self::TypeCard),
            5 => Some(Self::TypeStream),
            6 => Some(Self::TypePlaylist),
            7 => Some(Self::TypeNode),
            _ => None,
        }
    }

    /// Returns the fallback artwork resource URI for this item type
    /// (`NetworkBaseModel::artworkFallbackForType`).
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

/// Pure-Rust representation of `input_item_t` metadata used by `NetworkMediaModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub name: String,
    pub uri: String,
    pub item_type: ItemType,
    pub artwork_url: Option<String>,
    pub file_size: i64,
    pub file_modified_secs: Option<i64>,
    pub duration: VlcTick,
}

impl InputItem {
    /// Creates a new `InputItem` with minimal identifying metadata.
    pub fn new(id: u64, name: impl Into<String>, uri: impl Into<String>, item_type: ItemType) -> Self {
        Self {
            id,
            name: name.into(),
            uri: uri.into(),
            item_type,
            artwork_url: None,
            file_size: 0,
            file_modified_secs: None,
            duration: VLC_TICK_INVALID,
        }
    }
}

/// Reference-counted `SharedInputItem` (`vlc_shared_data_ptr<input_item_t>`).
pub type SharedInputItem = Arc<InputItem>;

/// Node inside a VLC media tree (`input_item_node_t`).
#[derive(Debug, Clone)]
pub struct MediaTreeNode {
    pub item: Option<SharedInputItem>,
    pub children: Vec<MediaTreeNode>,
}

impl MediaTreeNode {
    /// Creates a node wrapping an optional `SharedInputItem` with no children.
    pub fn new(item: Option<SharedInputItem>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child node and returns a mutable reference to it.
    pub fn push_child(&mut self, child: MediaTreeNode) -> &mut MediaTreeNode {
        self.children.push(child);
        let idx = self.children.len() - 1;
        &mut self.children[idx]
    }
}

/// Pure-Rust `vlc_media_tree_t` container with internal lock (`MediaTreeLocker`).
#[derive(Debug)]
pub struct MediaTree {
    root: Mutex<MediaTreeNode>,
}

impl Default for MediaTree {
    fn default() -> Self {
        Self::new(MediaTreeNode::new(None))
    }
}

impl MediaTree {
    /// Creates a new `MediaTree` rooted at `root`.
    pub fn new(root: MediaTreeNode) -> Self {
        Self {
            root: Mutex::new(root),
        }
    }

    /// Finds `target` in the tree (`vlc_media_tree_Find`), returning
    /// `(matched_node, parent_chain_from_root_to_parent)` on success.
    pub fn find(&self, target: &SharedInputItem) -> Option<(MediaTreeNode, Vec<SharedInputItem>)> {
        let guard = self.root.lock().ok()?;
        let mut chain = Vec::new();
        Self::find_recursive(&guard, target, &mut chain)
    }

    fn find_recursive(
        node: &MediaTreeNode,
        target: &SharedInputItem,
        ancestors: &mut Vec<SharedInputItem>,
    ) -> Option<(MediaTreeNode, Vec<SharedInputItem>)> {
        if let Some(ref item) = node.item {
            if Arc::ptr_eq(item, target) {
                return Some((node.clone(), ancestors.clone()));
            }
        }

        if let Some(ref item) = node.item {
            ancestors.push(Arc::clone(item));
        }

        for child in &node.children {
            if let Some(found) = Self::find_recursive(child, target, ancestors) {
                return Some(found);
            }
        }

        if node.item.is_some() {
            ancestors.pop();
        }
        None
    }

    /// Replaces the root node under the tree lock.
    pub fn set_root(&self, root: MediaTreeNode) -> VlcResult<()> {
        let mut guard = self
            .root
            .lock()
            .map_err(|_| VlcError::Generic("media tree lock poisoned".to_string()))?;
        *guard = root;
        Ok(())
    }
}

/// Shared pointer to a `MediaTree` (`MediaTreePtr`).
pub type MediaTreePtr = Arc<MediaTree>;

/// Pure-Rust representation of `MediaSourceModel` (`SharedMediaSourceModel`).
#[derive(Debug, Clone)]
pub struct MediaSourceModel {
    pub name: String,
    pub tree: MediaTreePtr,
}

impl MediaSourceModel {
    /// Creates a `MediaSourceModel` bound to the given `MediaTreePtr`.
    pub fn new(name: impl Into<String>, tree: MediaTreePtr) -> Self {
        Self {
            name: name.into(),
            tree,
        }
    }

    /// Returns a cloned handle to the underlying `MediaTreePtr` (`source->getTree()`).
    pub fn get_tree(&self) -> MediaTreePtr {
        Arc::clone(&self.tree)
    }
}

/// Reference-counted `SharedMediaSourceModel`.
pub type SharedMediaSourceModel = Arc<MediaSourceModel>;

/// Pure-Rust equivalent of `NetworkTreeItem` (`networkmediamodel.hpp`).
#[derive(Debug, Clone, Default)]
pub struct NetworkTreeItem {
    pub source: Option<SharedMediaSourceModel>,
    pub tree: Option<MediaTreePtr>,
    pub media: Option<SharedInputItem>,
}

impl NetworkTreeItem {
    /// Constructs an empty/null `NetworkTreeItem` (`NetworkTreeItem()`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs a `NetworkTreeItem` from a `SharedMediaSourceModel` and `SharedInputItem`.
    pub fn from_source(source: SharedMediaSourceModel, item: SharedInputItem) -> Self {
        let tree = source.get_tree();
        Self {
            source: Some(source),
            tree: Some(tree),
            media: Some(item),
        }
    }

    /// Constructs a `NetworkTreeItem` directly from a `MediaTreePtr` and `SharedInputItem`.
    pub fn from_tree(tree: MediaTreePtr, item: SharedInputItem) -> Self {
        Self {
            source: None,
            tree: Some(tree),
            media: Some(item),
        }
    }

    /// Builds a `NetworkTreeItem` sharing the same `source` and `tree` as `parent`.
    pub fn from_parent(parent: &NetworkTreeItem, item: SharedInputItem) -> Self {
        Self {
            source: parent.source.clone(),
            tree: parent.tree.clone(),
            media: Some(item),
        }
    }

    /// Equivalent to `operator bool() const`: returns `true` when `tree` is present.
    pub fn is_truthy(&self) -> bool {
        self.tree.is_some()
    }

    /// Equivalent to `bool isValid()`: locks `tree` and checks whether `media`
    /// is still present via `vlc_media_tree_Find`.
    pub fn is_valid(&self) -> bool {
        let (Some(tree), Some(media)) = (&self.tree, &self.media) else {
            return false;
        };
        tree.find(media).is_some()
    }
}

/// Pure-Rust equivalent of `PathNode` (`networkmediamodel.hpp`).
#[derive(Debug, Clone)]
pub struct PathNode {
    m_tree: NetworkTreeItem,
    m_display: String,
}

impl Default for PathNode {
    fn default() -> Self {
        Self {
            m_tree: NetworkTreeItem::new(),
            m_display: String::new(),
        }
    }
}

impl PathNode {
    /// Constructs a `PathNode` from a `NetworkTreeItem` and display label.
    pub fn new(tree: NetworkTreeItem, display: impl Into<String>) -> Self {
        Self {
            m_tree: tree,
            m_display: display.into(),
        }
    }

    /// Returns the `NetworkTreeItem` associated with this breadcrumb node (`getTree()`).
    pub fn get_tree(&self) -> &NetworkTreeItem {
        &self.m_tree
    }

    /// Returns the display string for this breadcrumb node (`getDisplay()`).
    pub fn get_display(&self) -> &str {
        &self.m_display
    }
}

/// Model data roles exposed by `NetworkMediaModel` (`NetworkMediaModel::Role`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NetworkMediaRole {
    NetworkIndexed = NETWORK_BASE_MAX,
    NetworkCanIndex = NETWORK_BASE_MAX + 1,
    NetworkTree = NETWORK_BASE_MAX + 2,
    NetworkFileSize = NETWORK_BASE_MAX + 3,
    NetworkFileModified = NETWORK_BASE_MAX + 4,
    NetworkMedia = NETWORK_BASE_MAX + 5,
    NetworkMediaProgress = NETWORK_BASE_MAX + 6,
    NetworkMediaDuration = NETWORK_BASE_MAX + 7,
    Url = NETWORK_BASE_MAX + 8,
}

impl NetworkMediaRole {
    /// All custom roles introduced by `NetworkMediaModel` in declaration order.
    pub const ALL: [Self; 9] = [
        Self::NetworkIndexed,
        Self::NetworkCanIndex,
        Self::NetworkTree,
        Self::NetworkFileSize,
        Self::NetworkFileModified,
        Self::NetworkMedia,
        Self::NetworkMediaProgress,
        Self::NetworkMediaDuration,
        Self::Url,
    ];

    /// Converts a raw integer role into `NetworkMediaRole`, if it matches.
    pub const fn from_i32(role: i32) -> Option<Self> {
        const INDEXED: i32 = NetworkMediaRole::NetworkIndexed as i32;
        const CANINDEX: i32 = NetworkMediaRole::NetworkCanIndex as i32;
        const TREE: i32 = NetworkMediaRole::NetworkTree as i32;
        const FILE_SIZE: i32 = NetworkMediaRole::NetworkFileSize as i32;
        const FILE_MODIFIED: i32 = NetworkMediaRole::NetworkFileModified as i32;
        const MEDIA: i32 = NetworkMediaRole::NetworkMedia as i32;
        const PROGRESS: i32 = NetworkMediaRole::NetworkMediaProgress as i32;
        const DURATION: i32 = NetworkMediaRole::NetworkMediaDuration as i32;
        const URL: i32 = NetworkMediaRole::Url as i32;

        match role {
            INDEXED => Some(Self::NetworkIndexed),
            CANINDEX => Some(Self::NetworkCanIndex),
            TREE => Some(Self::NetworkTree),
            FILE_SIZE => Some(Self::NetworkFileSize),
            FILE_MODIFIED => Some(Self::NetworkFileModified),
            MEDIA => Some(Self::NetworkMedia),
            PROGRESS => Some(Self::NetworkMediaProgress),
            DURATION => Some(Self::NetworkMediaDuration),
            URL => Some(Self::Url),
            _ => None,
        }
    }

    /// Returns the QML role name associated with this role (`NetworkMediaModel::roleNames`).
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::NetworkIndexed => "indexed",
            Self::NetworkCanIndex => "can_index",
            Self::NetworkTree => "tree",
            Self::NetworkFileSize => "fileSizeRaw64",
            Self::NetworkFileModified => "fileModified",
            Self::NetworkMedia => "media",
            Self::NetworkMediaProgress => "progress",
            Self::NetworkMediaDuration => "duration",
            Self::Url => "url",
        }
    }
}

/// Bitmask flags mirroring `Qt::ItemFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    pub const NONE: Self = Self(0);
    pub const ITEM_IS_SELECTABLE: Self = Self(1 << 0);
    pub const ITEM_IS_EDITABLE: Self = Self(1 << 1);
    pub const ITEM_IS_ENABLED: Self = Self(1 << 5);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Pure-Rust representation of `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ModelIndex {
    row: Option<usize>,
}

impl ModelIndex {
    /// Constructs an invalid `ModelIndex`.
    pub const fn invalid() -> Self {
        Self { row: None }
    }

    /// Constructs a valid `ModelIndex` pointing at `row`.
    pub const fn from_row(row: usize) -> Self {
        Self { row: Some(row) }
    }

    /// Returns `true` if this index refers to a valid row (`QModelIndex::isValid`).
    pub const fn is_valid(self) -> bool {
        self.row.is_some()
    }

    /// Returns the row index if valid.
    pub const fn row(self) -> Option<usize> {
        self.row
    }
}

/// Medialibrary item attachment for `NETWORK_MEDIA*` roles (`MLMedia`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlMedia {
    pub id: i64,
    pub banner_cover: String,
    pub small_cover: String,
    pub progress: f32,
    pub duration: VlcTick,
}

impl MlMedia {
    /// Returns `true` when this media entry refers to a valid medialibrary record.
    pub const fn is_valid(&self) -> bool {
        self.id > 0
    }
}

/// Variant value returned by `NetworkMediaModel::data` and passed to `set_data`.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelVariant {
    Bool(bool),
    Int64(i64),
    Float(f32),
    String(String),
    ItemType(ItemType),
    Duration(VlcTick),
    Tree(NetworkTreeItem),
    Media(MlMedia),
}

impl PartialEq for NetworkTreeItem {
    fn eq(&self, other: &Self) -> bool {
        let same_source = match (&self.source, &other.source) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let same_tree = match (&self.tree, &other.tree) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let same_media = match (&self.media, &other.media) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same_source && same_tree && same_media
    }
}

/// Selector element accepted by `addToPlaylist(QVariantList)` and `addAndPlay(QVariantList)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlaylistSelector {
    Row(usize),
    Index(ModelIndex),
}

/// Sort criteria supported by `NetworkMediaModelPrivate::getSortFunction`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SortCriteria {
    #[default]
    Name,
    Mrl,
    FileSizeRaw64,
    FileModified,
    Duration,
}

/// Sort direction (`Qt::SortOrder`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Playlist entry queued from `NetworkMediaModel` actions (`vlc::playlist::Media`).
#[derive(Debug, Clone)]
pub struct PlaylistInsertion {
    pub index: Option<isize>,
    pub items: Vec<SharedInputItem>,
    pub start_playing: bool,
}

/// Pure-Rust stand-in for `MainCtx` + `MediaLib` + `MainPlaylistController`
/// state needed by `NetworkMediaModel`.
#[derive(Debug, Default)]
pub struct MainCtxInner {
    pub has_medialib: bool,
    pub indexed_folders: HashSet<String>,
    pub ml_medias: HashMap<String, MlMedia>,
    pub playlist: Vec<SharedInputItem>,
    pub last_started: Option<SharedInputItem>,
    pub insertions: Vec<PlaylistInsertion>,
}

/// Shared handle representing `MainCtx*`.
#[derive(Debug, Clone, Default)]
pub struct MainCtxHandle {
    inner: Arc<Mutex<MainCtxInner>>,
}

impl MainCtxHandle {
    /// Creates a new `MainCtxHandle` with optional medialibrary support.
    pub fn new(has_medialib: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(MainCtxInner {
                has_medialib,
                ..MainCtxInner::default()
            })),
        }
    }

    /// Returns whether a medialibrary instance is attached.
    pub fn has_medialib(&self) -> bool {
        self.inner.lock().map(|g| g.has_medialib).unwrap_or(false)
    }

    /// Registers a folder URI as indexed or unindexed in the mock/local medialibrary.
    pub fn set_folder_indexed(&self, uri: &str, indexed: bool) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if !guard.has_medialib {
            return false;
        }
        let normalized = ensure_trailing_slash(uri);
        if indexed {
            guard.indexed_folders.insert(normalized);
        } else {
            guard.indexed_folders.remove(&normalized);
        }
        true
    }

    /// Checks whether a folder URI is currently indexed in the medialibrary.
    pub fn is_folder_indexed(&self, uri: &str) -> bool {
        let Ok(guard) = self.inner.lock() else {
            return false;
        };
        guard.indexed_folders.contains(&ensure_trailing_slash(uri))
    }

    /// Registers an `MlMedia` record keyed by URI.
    pub fn register_ml_media(&self, uri: impl Into<String>, media: MlMedia) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.ml_medias.insert(uri.into(), media);
        }
    }

    /// Looks up an `MlMedia` record by URI.
    pub fn lookup_ml_media(&self, uri: &str) -> Option<MlMedia> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.ml_medias.get(uri).cloned())
    }

    /// Inserts items into the main playlist at `playlist_index`.
    pub fn insert_playlist(&self, playlist_index: isize, items: Vec<SharedInputItem>) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if items.is_empty() {
            return false;
        }
        let len = guard.playlist.len() as isize;
        let clamped = if playlist_index < 0 {
            guard.playlist.len()
        } else {
            (playlist_index.min(len)) as usize
        };
        for (offset, item) in items.iter().enumerate() {
            guard.playlist.insert(clamped + offset, Arc::clone(item));
        }
        guard.insertions.push(PlaylistInsertion {
            index: Some(playlist_index),
            items,
            start_playing: false,
        });
        true
    }

    /// Appends items to the main playlist, optionally starting playback on the first.
    pub fn append_playlist(&self, items: Vec<SharedInputItem>, start_playing: bool) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if items.is_empty() {
            return false;
        }
        if start_playing {
            guard.last_started = items.first().cloned();
        }
        guard.playlist.extend(items.iter().cloned());
        guard.insertions.push(PlaylistInsertion {
            index: None,
            items,
            start_playing,
        });
        true
    }

    /// Returns a snapshot of the queued playlist items.
    pub fn playlist_snapshot(&self) -> Vec<SharedInputItem> {
        self.inner
            .lock()
            .map(|g| g.playlist.clone())
            .unwrap_or_default()
    }

    /// Returns the last item started via `addAndPlay`.
    pub fn last_started(&self) -> Option<SharedInputItem> {
        self.inner.lock().ok().and_then(|g| g.last_started.clone())
    }
}

/// Signal identifiers emitted by `NetworkMediaModel` (`signals:` in `networkmediamodel.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NetworkMediaSignal {
    NameChanged,
    UrlChanged,
    TypeChanged,
    IsIndexedChanged,
    CanBeIndexedChanged,
    CtxChanged,
    TreeChanged,
    IsOnProviderListChanged,
    SdSourceChanged,
    PathChanged,
    DataChanged,
}

/// Internal item record held by `NetworkMediaModel` (`NetworkMediaItem`).
#[derive(Debug, Clone)]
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
    pub file_modified_secs: Option<i64>,
    pub media: Option<MlMedia>,
}

/// Pure-Rust equivalent of `NetworkMediaModel` (`modules/gui/qt/network/networkmediamodel.hpp`).
#[derive(Debug, Default)]
pub struct NetworkMediaModel {
    m_ctx: Option<MainCtxHandle>,
    m_tree_item: NetworkTreeItem,
    m_has_tree: bool,
    m_path: Vec<PathNode>,
    m_items: Vec<NetworkMediaItem>,

    m_name: String,
    m_url: String,
    m_type: ItemType,
    m_indexed: bool,
    m_can_be_indexed: bool,

    m_sort_criteria: SortCriteria,
    m_sort_order: SortOrder,
    m_emitted_signals: Vec<NetworkMediaSignal>,
}

impl NetworkMediaModel {
    /// Constructs a new empty `NetworkMediaModel`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of rows currently exposed by the model (`rowCount()`).
    pub fn row_count(&self) -> usize {
        self.m_items.len()
    }

    /// Returns the model data for `index` and `role` (`NetworkMediaModel::data`).
    pub fn data(&self, index: ModelIndex, role: i32) -> Option<ModelVariant> {
        self.m_ctx.as_ref()?;
        let row = index.row()?;
        let item = self.m_items.get(row)?;

        if let Some(nm_role) = NetworkMediaRole::from_i32(role) {
            return match nm_role {
                NetworkMediaRole::NetworkIndexed => Some(ModelVariant::Bool(item.indexed)),
                NetworkMediaRole::NetworkCanIndex => Some(ModelVariant::Bool(item.can_be_indexed)),
                NetworkMediaRole::NetworkTree => Some(ModelVariant::Tree(item.tree.clone())),
                NetworkMediaRole::NetworkFileSize => Some(ModelVariant::Int64(item.file_size)),
                NetworkMediaRole::NetworkFileModified => item
                    .file_modified_secs
                    .map(ModelVariant::Int64),
                NetworkMediaRole::NetworkMedia => item
                    .media
                    .as_ref()
                    .filter(|m| m.is_valid())
                    .cloned()
                    .map(ModelVariant::Media),
                NetworkMediaRole::NetworkMediaProgress => item
                    .media
                    .as_ref()
                    .filter(|m| m.is_valid())
                    .map(|m| ModelVariant::Float(m.progress)),
                NetworkMediaRole::NetworkMediaDuration => item
                    .media
                    .as_ref()
                    .filter(|m| m.is_valid() && m.duration != VLC_TICK_INVALID)
                    .map(|m| ModelVariant::Duration(m.duration)),
                NetworkMediaRole::Url => Some(ModelVariant::String(item.uri.clone())),
            };
        }

        match role {
            NETWORK_BASE_NAME => Some(ModelVariant::String(item.name.trim().to_string())),
            NETWORK_BASE_MRL => Some(ModelVariant::String(item.main_mrl.clone())),
            NETWORK_BASE_TYPE => Some(ModelVariant::ItemType(item.item_type)),
            NETWORK_BASE_PROTOCOL => Some(ModelVariant::String(item.protocol.clone())),
            NETWORK_BASE_ARTWORK => {
                if !item.artwork.is_empty() {
                    Some(ModelVariant::String(item.artwork.clone()))
                } else if let Some(media) = item.media.as_ref().filter(|m| m.is_valid()) {
                    let cover = if !media.banner_cover.is_empty() {
                        &media.banner_cover
                    } else {
                        &media.small_cover
                    };
                    Some(ModelVariant::String(cover.clone()))
                } else {
                    None
                }
            }
            NETWORK_BASE_ARTWORK_FALLBACK => Some(ModelVariant::String(
                item.item_type.artwork_fallback().to_string(),
            )),
            _ => None,
        }
    }

    /// Returns the full role-name dictionary combining `NetworkBaseModel` and `NetworkMediaModel`
    /// (`NetworkMediaModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::with_capacity(15);
        roles.insert(NETWORK_BASE_NAME, "name");
        roles.insert(NETWORK_BASE_MRL, "mrl");
        roles.insert(NETWORK_BASE_TYPE, "type");
        roles.insert(NETWORK_BASE_PROTOCOL, "protocol");
        roles.insert(NETWORK_BASE_ARTWORK, "artwork");
        roles.insert(NETWORK_BASE_ARTWORK_FALLBACK, "artworkFallback");

        for role in NetworkMediaRole::ALL {
            roles.insert(role as i32, role.role_name());
        }
        roles
    }

    /// Returns item flags for `idx` (`NetworkMediaModel::flags`).
    pub fn flags(&self, idx: ModelIndex) -> ItemFlags {
        if !idx.is_valid() {
            return ItemFlags::NONE;
        }
        ItemFlags::ITEM_IS_ENABLED
            .union(ItemFlags::ITEM_IS_SELECTABLE)
            .union(ItemFlags::ITEM_IS_EDITABLE)
    }

    /// Updates editable model data (`NetworkMediaModel::setData`).
    ///
    /// Upstream only allows editing `NETWORK_INDEXED` when a medialibrary is active.
    pub fn set_data(&mut self, idx: ModelIndex, value: ModelVariant, role: i32) -> bool {
        let Some(ctx) = self.m_ctx.as_ref() else {
            return false;
        };
        if !ctx.has_medialib() {
            return false;
        }
        if role != NetworkMediaRole::NetworkIndexed as i32 {
            return false;
        }
        let ModelVariant::Bool(enabled) = value else {
            return false;
        };
        let Some(row) = idx.row() else {
            return false;
        };
        let Some(item) = self.m_items.get_mut(row) else {
            return false;
        };
        if item.indexed == enabled {
            return true;
        }

        if !ctx.set_folder_indexed(&item.uri, enabled) {
            return false;
        }
        item.indexed = enabled;
        self.m_emitted_signals.push(NetworkMediaSignal::DataChanged);
        true
    }

    /// Updates the indexed state of the current root directory (`setIndexed`).
    pub fn set_indexed(&mut self, indexed: bool) {
        if indexed == self.m_indexed || !self.m_can_be_indexed {
            return;
        }
        let Some(ctx) = self.m_ctx.as_ref() else {
            return;
        };
        if ctx.set_folder_indexed(&self.m_url, indexed) {
            self.m_indexed = indexed;
            self.m_emitted_signals
                .push(NetworkMediaSignal::IsIndexedChanged);
        }
    }

    /// Sets the `MainCtx` handle and reinitializes the model (`setCtx`).
    pub fn set_ctx(&mut self, ctx: MainCtxHandle) {
        self.m_ctx = Some(ctx);
        self.initialize_model();
        self.m_emitted_signals.push(NetworkMediaSignal::CtxChanged);
    }

    /// Sets the current `NetworkTreeItem` and reinitializes the model (`setTree`).
    pub fn set_tree(&mut self, tree: Option<NetworkTreeItem>) {
        self.m_tree_item = tree.unwrap_or_default();
        self.m_has_tree = true;
        self.initialize_model();
        self.m_emitted_signals.push(NetworkMediaSignal::TreeChanged);
    }

    /// Returns the attached `MainCtxHandle`, if any (`getCtx`).
    pub fn get_ctx(&self) -> Option<&MainCtxHandle> {
        self.m_ctx.as_ref()
    }

    /// Returns the active `NetworkTreeItem` (`getTree`).
    pub fn get_tree(&self) -> &NetworkTreeItem {
        &self.m_tree_item
    }

    /// Returns the breadcrumb path from the tree root to the active node (`getPath`).
    pub fn get_path(&self) -> &[PathNode] {
        &self.m_path
    }

    /// Returns the display name of the current tree node (`getName`).
    pub fn get_name(&self) -> &str {
        &self.m_name
    }

    /// Returns the normalized URL of the current tree node (`getUrl`).
    pub fn get_url(&self) -> &str {
        &self.m_url
    }

    /// Returns the `ItemType` of the current tree node (`getType`).
    pub const fn get_type(&self) -> ItemType {
        self.m_type
    }

    /// Returns whether the current node is indexed in the medialibrary (`isIndexed`).
    pub const fn is_indexed(&self) -> bool {
        self.m_indexed
    }

    /// Returns whether the current node can be indexed in the medialibrary (`canBeIndexed`).
    pub const fn can_be_indexed(&self) -> bool {
        self.m_can_be_indexed
    }

    /// Sets sort criteria and order and resorts the loaded items.
    pub fn set_sort(&mut self, criteria: SortCriteria, order: SortOrder) {
        self.m_sort_criteria = criteria;
        self.m_sort_order = order;
        self.sort_items();
    }

    /// Drains and returns the signals emitted since the previous drain.
    pub fn take_emitted_signals(&mut self) -> Vec<NetworkMediaSignal> {
        std::mem::take(&mut self.m_emitted_signals)
    }

    /// Inserts selected rows into the main playlist at `playlist_index`
    /// (`NetworkMediaModel::insertIntoPlaylist`).
    pub fn insert_into_playlist(
        &mut self,
        item_id_list: &[ModelIndex],
        playlist_index: isize,
    ) -> bool {
        let Some(ctx) = self.m_ctx.as_ref() else {
            return false;
        };
        if !self.m_has_tree {
            return false;
        }
        let mut medias = Vec::with_capacity(item_id_list.len());
        for idx in item_id_list {
            let Some(row) = idx.row() else {
                continue;
            };
            let Some(item) = self.m_items.get(row) else {
                continue;
            };
            if let Some(media) = item.tree.media.as_ref() {
                medias.push(Arc::clone(media));
            }
        }
        if medias.is_empty() {
            return false;
        }
        ctx.insert_playlist(playlist_index, medias)
    }

    /// Appends a single row to the main playlist (`addToPlaylist(int)`).
    pub fn add_to_playlist_index(&mut self, index: usize) -> bool {
        let Some(ctx) = self.m_ctx.as_ref() else {
            return false;
        };
        if !self.m_has_tree {
            return false;
        }
        let Some(item) = self.m_items.get(index) else {
            return false;
        };
        let Some(media) = item.tree.media.as_ref() else {
            return false;
        };
        ctx.append_playlist(vec![Arc::clone(media)], false)
    }

    /// Appends a list of variant selectors to the main playlist (`addToPlaylist(QVariantList)`).
    pub fn add_to_playlist_variants(&mut self, item_id_list: &[PlaylistSelector]) -> bool {
        let mut ret = false;
        for selector in item_id_list {
            let Some(row) = resolve_selector_row(*selector) else {
                continue;
            };
            ret |= self.add_to_playlist_index(row);
        }
        ret
    }

    /// Appends a list of model indexes to the main playlist (`addToPlaylist(QModelIndexList)`).
    pub fn add_to_playlist_indexes(&mut self, item_id_list: &[ModelIndex]) -> bool {
        let mut ret = false;
        for index in item_id_list {
            let Some(row) = index.row() else {
                continue;
            };
            ret |= self.add_to_playlist_index(row);
        }
        ret
    }

    /// Appends a single row and starts playback (`addAndPlay(int)`).
    pub fn add_and_play_index(&mut self, index: usize) -> bool {
        let Some(ctx) = self.m_ctx.as_ref() else {
            return false;
        };
        if !self.m_has_tree {
            return false;
        }
        let Some(item) = self.m_items.get(index) else {
            return false;
        };
        let Some(media) = item.tree.media.as_ref() else {
            return false;
        };
        ctx.append_playlist(vec![Arc::clone(media)], true)
    }

    /// Appends variant selectors, starting playback on the first valid entry
    /// (`addAndPlay(QVariantList)`).
    pub fn add_and_play_variants(&mut self, item_id_list: &[PlaylistSelector]) -> bool {
        let mut ret = false;
        for selector in item_id_list {
            let Some(row) = resolve_selector_row(*selector) else {
                continue;
            };
            if !ret {
                ret |= self.add_and_play_index(row);
            } else {
                ret |= self.add_to_playlist_index(row);
            }
        }
        ret
    }

    /// Appends model indexes, starting playback on the first valid entry
    /// (`addAndPlay(QModelIndexList)`).
    pub fn add_and_play_indexes(&mut self, item_id_list: &[ModelIndex]) -> bool {
        let mut ret = false;
        for index in item_id_list {
            let Some(row) = index.row() else {
                continue;
            };
            if !ret {
                ret |= self.add_and_play_index(row);
            } else {
                ret |= self.add_to_playlist_index(row);
            }
        }
        ret
    }

    /// Invokes `callback` with the `SharedInputItem`s corresponding to `indexes`
    /// (`getItemsForIndexes`).
    pub fn get_items_for_indexes<F>(&self, indexes: &[ModelIndex], callback: F)
    where
        F: FnOnce(&[SharedInputItem]),
    {
        if indexes.is_empty() {
            callback(&[]);
            return;
        }
        let mut resolved = Vec::with_capacity(indexes.len());
        for idx in indexes {
            let Some(row) = idx.row() else {
                continue;
            };
            let Some(item) = self.m_items.get(row) else {
                continue;
            };
            if let Some(media) = item.tree.media.as_ref() {
                resolved.push(Arc::clone(media));
            }
        }
        callback(&resolved);
    }

    fn initialize_model(&mut self) -> bool {
        let Some(ctx) = self.m_ctx.clone() else {
            return false;
        };
        if !self.m_has_tree {
            return false;
        }
        self.m_items.clear();

        if !self.m_tree_item.is_truthy() {
            return false;
        }

        if let Some(media) = self.m_tree_item.media.clone() {
            self.m_name = media.name.clone();
            self.m_emitted_signals.push(NetworkMediaSignal::NameChanged);

            self.m_url = ensure_trailing_slash(&media.uri);
            self.m_emitted_signals.push(NetworkMediaSignal::UrlChanged);

            self.m_type = media.item_type;
            self.m_emitted_signals.push(NetworkMediaSignal::TypeChanged);

            let can_index = can_be_indexed(&ctx, &self.m_url, self.m_type);
            self.m_can_be_indexed = can_index;
            self.m_emitted_signals
                .push(NetworkMediaSignal::CanBeIndexedChanged);

            let indexed = ctx.is_folder_indexed(&self.m_url);
            self.m_indexed = indexed;
            self.m_emitted_signals
                .push(NetworkMediaSignal::IsIndexedChanged);
        }

        let mut path = vec![PathNode::new(self.m_tree_item.clone(), self.m_name.clone())];
        let mut children_items = Vec::new();

        if let (Some(tree), Some(media)) = (&self.m_tree_item.tree, &self.m_tree_item.media) {
            if let Some((found_node, ancestors)) = tree.find(media) {
                for child in found_node.children {
                    if let Some(item) = child.item {
                        children_items.push(item);
                    }
                }
                for ancestor in ancestors.into_iter().rev() {
                    let display = ancestor.name.clone();
                    let node_tree = NetworkTreeItem::from_parent(&self.m_tree_item, ancestor);
                    path.insert(0, PathNode::new(node_tree, display));
                }
            }
        }

        self.m_path = path;
        self.m_emitted_signals.push(NetworkMediaSignal::PathChanged);

        self.refresh_media_list(&ctx, children_items, true);
        true
    }

    fn refresh_media_list(
        &mut self,
        ctx: &MainCtxHandle,
        children: Vec<SharedInputItem>,
        clear: bool,
    ) {
        if clear {
            self.m_items.clear();
        }

        for input_item in children {
            let is_dir_or_node = matches!(
                input_item.item_type,
                ItemType::TypeDirectory | ItemType::TypeNode
            );
            let main_mrl = if is_dir_or_node {
                ensure_trailing_slash(&input_item.uri)
            } else {
                input_item.uri.clone()
            };
            let item_can_index = can_be_indexed(ctx, &main_mrl, input_item.item_type);
            let indexed = if item_can_index {
                ctx.is_folder_indexed(&input_item.uri)
            } else {
                false
            };
            let protocol = extract_scheme(&main_mrl).unwrap_or_default().to_string();
            let ml_media = if input_item.item_type == ItemType::TypeFile {
                ctx.lookup_ml_media(&input_item.uri)
            } else {
                None
            };

            let item_tree = NetworkTreeItem::from_parent(&self.m_tree_item, Arc::clone(&input_item));
            self.m_items.push(NetworkMediaItem {
                name: input_item.name.clone(),
                main_mrl,
                protocol,
                item_type: input_item.item_type,
                artwork: input_item.artwork_url.clone().unwrap_or_default(),
                uri: input_item.uri.clone(),
                indexed,
                can_be_indexed: item_can_index,
                tree: item_tree,
                file_size: input_item.file_size,
                file_modified_secs: input_item.file_modified_secs,
                media: ml_media,
            });
        }

        self.sort_items();
        self.m_emitted_signals.push(NetworkMediaSignal::DataChanged);
    }

    fn sort_items(&mut self) {
        let criteria = self.m_sort_criteria;
        let order = self.m_sort_order;
        self.m_items.sort_by(|a, b| {
            let a_dir = a.item_type == ItemType::TypeDirectory;
            let b_dir = b.item_type == ItemType::TypeDirectory;
            if a_dir != b_dir {
                return b_dir.cmp(&a_dir);
            }

            let ord = match criteria {
                SortCriteria::Mrl => a.main_mrl.cmp(&b.main_mrl),
                SortCriteria::FileSizeRaw64 => a.file_size.cmp(&b.file_size),
                SortCriteria::FileModified => a.file_modified_secs.cmp(&b.file_modified_secs),
                SortCriteria::Duration => {
                    let ad = a.media.as_ref().filter(|m| m.is_valid()).map(|m| m.duration);
                    let bd = b.media.as_ref().filter(|m| m.is_valid()).map(|m| m.duration);
                    ad.cmp(&bd)
                }
                SortCriteria::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            };

            match order {
                SortOrder::Ascending => ord,
                SortOrder::Descending => ord.reverse(),
            }
        });
    }
}

fn resolve_selector_row(selector: PlaylistSelector) -> Option<usize> {
    match selector {
        PlaylistSelector::Row(row) => Some(row),
        PlaylistSelector::Index(idx) => idx.row(),
    }
}

fn ensure_trailing_slash(uri: &str) -> String {
    if uri.ends_with('/') {
        uri.to_string()
    } else {
        let mut out = String::with_capacity(uri.len() + 1);
        out.push_str(uri);
        out.push('/');
        out
    }
}

fn extract_scheme(url: &str) -> Option<&str> {
    let idx = url.find("://")?;
    Some(&url[..idx])
}

fn can_be_indexed(ctx: &MainCtxHandle, url: &str, item_type: ItemType) -> bool {
    if !ctx.has_medialib() || item_type == ItemType::TypeFile {
        return false;
    }
    matches!(
        extract_scheme(url).map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("smb" | "ftp" | "file")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tree() -> (MediaTreePtr, SharedInputItem, SharedInputItem, SharedInputItem) {
        let root_item = Arc::new(InputItem::new(1, "Share", "smb://nas", ItemType::TypeDirectory));
        let sub_item = Arc::new(InputItem::new(
            2,
            "Movies",
            "smb://nas/Movies",
            ItemType::TypeDirectory,
        ));
        let mut file_a = InputItem::new(
            3,
            "Zeta.mkv",
            "smb://nas/Movies/Zeta.mkv",
            ItemType::TypeFile,
        );
        file_a.file_size = 4096;
        file_a.file_modified_secs = Some(1_700_000_000);
        let file_a = Arc::new(file_a);

        let mut file_b = InputItem::new(
            4,
            "Alpha.mkv",
            "smb://nas/Movies/Alpha.mkv",
            ItemType::TypeFile,
        );
        file_b.file_size = 1024;
        let file_b = Arc::new(file_b);

        let mut sub_node = MediaTreeNode::new(Some(Arc::clone(&sub_item)));
        sub_node.push_child(MediaTreeNode::new(Some(Arc::clone(&file_a))));
        sub_node.push_child(MediaTreeNode::new(Some(Arc::clone(&file_b))));

        let mut root_node = MediaTreeNode::new(Some(Arc::clone(&root_item)));
        root_node.push_child(sub_node);

        let tree = Arc::new(MediaTree::new(root_node));
        (tree, sub_item, file_a, file_b)
    }

    #[test]
    fn role_values_and_names_match_upstream() {
        let model = NetworkMediaModel::new();
        let names = model.role_names();

        assert_eq!(NetworkMediaRole::NetworkIndexed as i32, NETWORK_BASE_MAX);
        assert_eq!(NetworkMediaRole::Url as i32, NETWORK_BASE_MAX + 8);
        assert_eq!(names.get(&(NetworkMediaRole::NetworkIndexed as i32)), Some(&"indexed"));
        assert_eq!(names.get(&(NetworkMediaRole::NetworkCanIndex as i32)), Some(&"can_index"));
        assert_eq!(names.get(&(NetworkMediaRole::NetworkFileSize as i32)), Some(&"fileSizeRaw64"));
        assert_eq!(names.get(&(NetworkMediaRole::Url as i32)), Some(&"url"));
        assert_eq!(names.get(&NETWORK_BASE_NAME), Some(&"name"));
        assert_eq!(names.len(), 15);
    }

    #[test]
    fn network_tree_item_validity_and_parent_inheritance() {
        let (tree, sub_item, file_a, _) = sample_tree();
        let empty = NetworkTreeItem::new();
        assert!(!empty.is_truthy());
        assert!(!empty.is_valid());

        let source = Arc::new(MediaSourceModel::new("smb", Arc::clone(&tree)));
        let parent = NetworkTreeItem::from_source(source, Arc::clone(&sub_item));
        assert!(parent.is_truthy());
        assert!(parent.is_valid());

        let child = NetworkTreeItem::from_parent(&parent, file_a);
        assert!(child.is_valid());
        assert!(child.source.is_some());

        let detached = Arc::new(InputItem::new(99, "Ghost", "smb://nas/ghost", ItemType::TypeFile));
        let invalid_child = NetworkTreeItem::from_parent(&parent, detached);
        assert!(invalid_child.is_truthy());
        assert!(!invalid_child.is_valid());
    }

    #[test]
    fn model_initialization_path_roles_and_set_data() {
        let (tree, sub_item, _, _) = sample_tree();
        let ctx = MainCtxHandle::new(true);
        ctx.register_ml_media(
            "smb://nas/Movies/Alpha.mkv",
            MlMedia {
                id: 7,
                banner_cover: "file:///cover.jpg".to_string(),
                small_cover: String::new(),
                progress: 0.45,
                duration: vlc_tick_from_sec(120),
            },
        );

        let mut model = NetworkMediaModel::new();
        model.set_ctx(ctx.clone());
        model.set_tree(Some(NetworkTreeItem::from_tree(tree, sub_item)));

        assert_eq!(model.get_name(), "Movies");
        assert_eq!(model.get_url(), "smb://nas/Movies/");
        assert_eq!(model.get_type(), ItemType::TypeDirectory);
        assert!(model.can_be_indexed());
        assert!(!model.is_indexed());

        // Path should include ancestor "Share" followed by current "Movies".
        let path: Vec<&str> = model.get_path().iter().map(PathNode::get_display).collect();
        assert_eq!(path, vec!["Share", "Movies"]);

        // Items sorted ascending by name: Alpha.mkv then Zeta.mkv.
        assert_eq!(model.row_count(), 2);
        let idx0 = ModelIndex::from_row(0);
        let idx1 = ModelIndex::from_row(1);
        assert_eq!(
            model.data(idx0, NETWORK_BASE_NAME),
            Some(ModelVariant::String("Alpha.mkv".to_string()))
        );
        assert_eq!(
            model.data(idx0, NetworkMediaRole::NetworkMediaProgress as i32),
            Some(ModelVariant::Float(0.45))
        );
        assert_eq!(
            model.data(idx0, NetworkMediaRole::NetworkMediaDuration as i32),
            Some(ModelVariant::Duration(vlc_tick_from_sec(120)))
        );
        assert_eq!(
            model.data(idx1, NetworkMediaRole::NetworkFileSize as i32),
            Some(ModelVariant::Int64(4096))
        );

        // Toggle root indexed flag and verify medialibrary updates.
        model.set_indexed(true);
        assert!(model.is_indexed());
        assert!(ctx.is_folder_indexed("smb://nas/Movies"));

        // set_data only allows NETWORK_INDEXED.
        assert!(!model.set_data(idx0, ModelVariant::Bool(true), NetworkMediaRole::Url as i32));
        assert!(model.set_data(
            idx0,
            ModelVariant::Bool(true),
            NetworkMediaRole::NetworkIndexed as i32
        ));
        assert_eq!(
            model.data(idx0, NetworkMediaRole::NetworkIndexed as i32),
            Some(ModelVariant::Bool(true))
        );
    }

    #[test]
    fn playlist_actions_and_get_items_for_indexes() {
        let (tree, sub_item, _, _) = sample_tree();
        let ctx = MainCtxHandle::new(false);

        let mut model = NetworkMediaModel::new();
        model.set_ctx(ctx.clone());
        model.set_tree(Some(NetworkTreeItem::from_tree(tree, sub_item)));

        assert!(model.add_and_play_variants(&[
            PlaylistSelector::Row(1),
            PlaylistSelector::Index(ModelIndex::from_row(0)),
        ]));
        let snapshot = ctx.playlist_snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(snapshot[0].name, "Zeta.mkv");
        assert_eq!(snapshot[1].name, "Alpha.mkv");
        assert_eq!(
            ctx.last_started().as_ref().map(|i| i.name.as_str()),
            Some("Zeta.mkv")
        );

        assert!(model.insert_into_playlist(&[ModelIndex::from_row(0)], 1));
        let snapshot = ctx.playlist_snapshot();
        assert_eq!(snapshot.len(), 3);
        assert_eq!(snapshot[1].name, "Alpha.mkv");

        let mut collected = Vec::new();
        model.get_items_for_indexes(
            &[ModelIndex::invalid(), ModelIndex::from_row(1)],
            |items| {
                collected = items.iter().map(|i| i.name.clone()).collect();
            },
        );
        assert_eq!(collected, vec!["Zeta.mkv"]);
    }
}
