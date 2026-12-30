//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/standardpathmodel.cpp`.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2019 VLC authors and VideoLAN (Benjamin Arnaud <bunjee@omega.gg>).
//! Licensed under the GNU General Public License version 2 or later
//! (GPL-2.0-or-later; compatible with VLC module LGPL-2.1-or-later / GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Base Qt `UserRole` value (`Qt::UserRole = 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Role identifiers matching `NetworkBaseModel::Role` and `StandardPathModel::Role`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum StandardPathRole {
    NetworkBaseName = QT_USER_ROLE + 1,
    NetworkBaseMrl = QT_USER_ROLE + 2,
    NetworkBaseType = QT_USER_ROLE + 3,
    NetworkBaseProtocol = QT_USER_ROLE + 4,
    NetworkBaseArtwork = QT_USER_ROLE + 5,
    NetworkBaseArtworkFallback = QT_USER_ROLE + 6,
    PathSource = QT_USER_ROLE + 7,
    PathTree = QT_USER_ROLE + 8,
    PathArtwork = QT_USER_ROLE + 9,
}

impl StandardPathRole {
    /// Convert a raw integer role identifier into a `StandardPathRole`.
    pub const fn from_raw(role: i32) -> Option<Self> {
        match role {
            x if x == Self::NetworkBaseName as i32 => Some(Self::NetworkBaseName),
            x if x == Self::NetworkBaseMrl as i32 => Some(Self::NetworkBaseMrl),
            x if x == Self::NetworkBaseType as i32 => Some(Self::NetworkBaseType),
            x if x == Self::NetworkBaseProtocol as i32 => Some(Self::NetworkBaseProtocol),
            x if x == Self::NetworkBaseArtwork as i32 => Some(Self::NetworkBaseArtwork),
            x if x == Self::NetworkBaseArtworkFallback as i32 => {
                Some(Self::NetworkBaseArtworkFallback)
            }
            x if x == Self::PathSource as i32 => Some(Self::PathSource),
            x if x == Self::PathTree as i32 => Some(Self::PathTree),
            x if x == Self::PathArtwork as i32 => Some(Self::PathArtwork),
            _ => None,
        }
    }
}

/// Network item types mirroring `NetworkBaseModel::ItemType` / `input_item_type_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum NetworkItemType {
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

/// Input item source classification (`ITEM_LOCAL`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemLocality {
    #[default]
    Local,
    Net,
}

/// VLC user directory kinds (`vlc_userdir_t`) queried during model initialization.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcUserDir {
    Home,
    Desktop,
    Documents,
    Music,
    Videos,
    Download,
}

/// Sort order mirroring `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Sort criteria supported by `StandardPathModelPrivate::getSortFunction`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortCriteria {
    #[default]
    Name,
    Mrl,
}

impl SortCriteria {
    /// Parse sort criteria string matching upstream `"mrl"` vs default `"name"`.
    pub fn from_str_name(criteria: &str) -> Self {
        if criteria == "mrl" {
            Self::Mrl
        } else {
            Self::Name
        }
    }
}

/// Representation of `input_item_t` created via `input_item_NewDirectory`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub item_type: NetworkItemType,
    pub locality: InputItemLocality,
}

/// Reference-counted input item mirroring `SharedInputItem`.
pub type SharedInputItem = Arc<InputItem>;

/// Construct a directory `InputItem` mirroring `input_item_NewDirectory`.
pub fn input_item_new_directory(
    uri: impl Into<String>,
    name: impl Into<String>,
    locality: InputItemLocality,
) -> SharedInputItem {
    Arc::new(InputItem {
        uri: uri.into(),
        name: name.into(),
        item_type: NetworkItemType::Directory,
        locality,
    })
}

/// Node in a `MediaTree` (`input_item_node_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MediaTreeNode {
    pub item: Option<SharedInputItem>,
    pub children: Vec<MediaTreeNode>,
}

/// Thread-safe media tree mirroring `vlc_media_tree_t` + `MediaTreeLocker`.
#[derive(Debug, Default)]
pub struct MediaTree {
    root: Mutex<MediaTreeNode>,
}

/// Reference-counted `MediaTree` mirroring `MediaTreePtr`.
pub type MediaTreePtr = Arc<MediaTree>;

impl MediaTree {
    /// Create a new empty media tree mirroring `vlc_media_tree_New()`.
    pub fn new() -> MediaTreePtr {
        Arc::new(Self {
            root: Mutex::new(MediaTreeNode::default()),
        })
    }

    /// Add an input item under the root node while holding the tree lock,
    /// mirroring `MediaTreeLocker` + `vlc_media_tree_Add`.
    pub fn add_to_root(&self, item: SharedInputItem) -> VlcResult<()> {
        let mut root = self
            .root
            .lock()
            .map_err(|_| VlcError::Generic("media tree lock poisoned".to_string()))?;
        root.children.push(MediaTreeNode {
            item: Some(item),
            children: Vec::new(),
        });
        Ok(())
    }

    /// Return a snapshot of child items directly under `root`.
    pub fn root_children(&self) -> VlcResult<Vec<SharedInputItem>> {
        let root = self
            .root
            .lock()
            .map_err(|_| VlcError::Generic("media tree lock poisoned".to_string()))?;
        Ok(root
            .children
            .iter()
            .filter_map(|child| child.item.as_ref().map(Arc::clone))
            .collect())
    }

    /// Check whether `target` exists in the tree (`vlc_media_tree_Find`).
    pub fn contains(&self, target: &SharedInputItem) -> VlcResult<bool> {
        let root = self
            .root
            .lock()
            .map_err(|_| VlcError::Generic("media tree lock poisoned".to_string()))?;
        Ok(node_contains(&root, target))
    }
}

fn node_contains(node: &MediaTreeNode, target: &SharedInputItem) -> bool {
    if let Some(item) = &node.item {
        if Arc::ptr_eq(item, target) {
            return true;
        }
    }
    node.children
        .iter()
        .any(|child| node_contains(child, target))
}

/// Tree handle returned for `StandardPathRole::PathTree` (`NetworkTreeItem`).
#[derive(Debug, Clone)]
pub struct NetworkTreeItem {
    pub tree: MediaTreePtr,
    pub media: SharedInputItem,
}

impl NetworkTreeItem {
    pub fn new(tree: MediaTreePtr, media: SharedInputItem) -> Self {
        Self { tree, media }
    }

    /// Check whether `media` is present in `tree` (`NetworkTreeItem::isValid`).
    pub fn is_valid(&self) -> bool {
        self.tree.contains(&self.media).unwrap_or(false)
    }
}

/// Base item fields mirroring `NetworkBaseItem` plus `StandardPathItem` extensions.
#[derive(Debug, Clone)]
pub struct StandardPathItem {
    pub name: String,
    pub main_mrl: String,
    pub protocol: String,
    pub item_type: NetworkItemType,
    pub artwork: String,
    pub input_item: SharedInputItem,
    pub tree: MediaTreePtr,
}

/// Reference-counted pointer mirroring `StandardPathItemPtr`.
pub type StandardPathItemPtr = Arc<StandardPathItem>;

/// Pointer-equality comparison mirroring `ListCache<StandardPathItemPtr>::compareItems`.
pub fn compare_items(a: &StandardPathItemPtr, b: &StandardPathItemPtr) -> bool {
    Arc::ptr_eq(a, b)
}

/// Case-insensitive substring check mirroring `itemMatchPattern`.
pub fn item_match_pattern(item: &StandardPathItemPtr, pattern: &str) -> bool {
    if pattern.is_empty() {
        return true;
    }
    item.name
        .to_lowercase()
        .contains(&pattern.to_lowercase())
}

/// Case-insensitive string comparison mirroring `QString::compare(a, b, Qt::CaseInsensitive)`.
fn compare_case_insensitive(a: &str, b: &str) -> Ordering {
    let mut a_chars = a.chars().flat_map(char::to_lowercase);
    let mut b_chars = b.chars().flat_map(char::to_lowercase);
    loop {
        match (a_chars.next(), b_chars.next()) {
            (Some(ac), Some(bc)) => {
                let ord = ac.cmp(&bc);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
        }
    }
}

/// Predicate mirroring `ascendingName`.
pub fn ascending_name(a: &StandardPathItemPtr, b: &StandardPathItemPtr) -> bool {
    compare_case_insensitive(&a.name, &b.name) != Ordering::Greater
}

/// Predicate mirroring `ascendingMrl`.
pub fn ascending_mrl(a: &StandardPathItemPtr, b: &StandardPathItemPtr) -> bool {
    compare_case_insensitive(&a.main_mrl, &b.main_mrl) != Ordering::Greater
}

/// Predicate mirroring `descendingName`.
pub fn descending_name(a: &StandardPathItemPtr, b: &StandardPathItemPtr) -> bool {
    compare_case_insensitive(&a.name, &b.name) != Ordering::Less
}

/// Predicate mirroring `descendingMrl`.
pub fn descending_mrl(a: &StandardPathItemPtr, b: &StandardPathItemPtr) -> bool {
    compare_case_insensitive(&a.main_mrl, &b.main_mrl) != Ordering::Less
}

/// Total ordering function corresponding to `StandardPathLoader::ItemCompare`.
pub type ItemCompareFn = fn(&StandardPathItemPtr, &StandardPathItemPtr) -> Ordering;

fn cmp_ascending_name(a: &StandardPathItemPtr, b: &StandardPathItemPtr) -> Ordering {
    compare_case_insensitive(&a.name, &b.name)
}

fn cmp_descending_name(a: &StandardPathItemPtr, b: &StandardPathItemPtr) -> Ordering {
    compare_case_insensitive(&b.name, &a.name)
}

fn cmp_ascending_mrl(a: &StandardPathItemPtr, b: &StandardPathItemPtr) -> Ordering {
    compare_case_insensitive(&a.main_mrl, &b.main_mrl)
}

fn cmp_descending_mrl(a: &StandardPathItemPtr, b: &StandardPathItemPtr) -> Ordering {
    compare_case_insensitive(&b.main_mrl, &a.main_mrl)
}

/// Convert a local filesystem path to a `file://` URL string mirroring `QUrl::fromLocalFile`.
pub fn url_from_local_file(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let normalized = path.replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

/// Extract URL scheme mirroring `QUrl::scheme()` for local/standard URLs.
pub fn url_scheme(url: &str) -> String {
    match url.find("://") {
        Some(idx) if idx > 0 => url[..idx].to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// Artwork fallback path matching `NetworkBaseModel::artworkFallbackForType`.
pub const fn artwork_fallback_for_type(item_type: NetworkItemType) -> &'static str {
    match item_type {
        NetworkItemType::Disc => "qrc:///sd/disc.svg",
        NetworkItemType::Card => "qrc:///sd/capture-card.svg",
        NetworkItemType::Stream => "qrc:///sd/stream.svg",
        NetworkItemType::Playlist => "qrc:///sd/playlist.svg",
        NetworkItemType::File => "qrc:///sd/file.svg",
        NetworkItemType::Unknown | NetworkItemType::Directory | NetworkItemType::Node => {
            "qrc:///sd/directory.svg"
        }
    }
}

/// Provider abstraction for `QVLCUserDir(...)` so directory resolution is deterministic and testable.
pub trait UserDirProvider {
    fn user_dir(&self, dir: VlcUserDir) -> String;
    fn is_unix_platform(&self) -> bool {
        cfg!(unix)
    }
}

/// Default environment-backed user directory resolver mirroring `QVLCUserDir` defaults.
#[derive(Debug, Clone, Default)]
pub struct EnvUserDirProvider;

impl UserDirProvider for EnvUserDirProvider {
    fn user_dir(&self, dir: VlcUserDir) -> String {
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".to_string());
        let suffix = match dir {
            VlcUserDir::Home => return home,
            VlcUserDir::Desktop => "Desktop",
            VlcUserDir::Documents => "Documents",
            VlcUserDir::Music => "Music",
            VlcUserDir::Videos => "Videos",
            VlcUserDir::Download => "Downloads",
        };
        let sep = if home.contains('\\') { '\\' } else { '/' };
        let trimmed = home.trim_end_matches(['/', '\\']);
        format!("{trimmed}{sep}{suffix}")
    }
}

/// Static user-directory table useful for deterministic unit testing and sandboxed environments.
#[derive(Debug, Clone)]
pub struct StaticUserDirProvider {
    pub home: String,
    pub desktop: String,
    pub documents: String,
    pub music: String,
    pub videos: String,
    pub download: String,
    pub unix_platform: bool,
}

impl UserDirProvider for StaticUserDirProvider {
    fn user_dir(&self, dir: VlcUserDir) -> String {
        match dir {
            VlcUserDir::Home => self.home.clone(),
            VlcUserDir::Desktop => self.desktop.clone(),
            VlcUserDir::Documents => self.documents.clone(),
            VlcUserDir::Music => self.music.clone(),
            VlcUserDir::Videos => self.videos.clone(),
            VlcUserDir::Download => self.download.clone(),
        }
    }

    fn is_unix_platform(&self) -> bool {
        self.unix_platform
    }
}

/// Typed value returned by `StandardPathModel::data`.
#[derive(Debug, Clone)]
pub enum StandardPathData {
    Text(String),
    ItemType(NetworkItemType),
    Tree(NetworkTreeItem),
}

/// Private model state mirroring `StandardPathModelPrivate`.
#[derive(Debug, Default)]
pub struct StandardPathModelPrivate {
    pub sort_criteria: SortCriteria,
    pub sort_order: SortOrder,
    pub qml_initializing: bool,
    pub revision: u64,
    pub loading: bool,
    pub loading_changed_emits: u64,
    pub items: Vec<StandardPathItemPtr>,
}

impl StandardPathModelPrivate {
    pub fn new() -> Self {
        Self {
            sort_criteria: SortCriteria::Name,
            sort_order: SortOrder::Ascending,
            qml_initializing: false,
            revision: 0,
            loading: true,
            loading_changed_emits: 0,
            items: Vec::new(),
        }
    }

    /// Select the active comparison predicate matching `getSortFunction()`.
    pub fn get_sort_predicate(&self) -> fn(&StandardPathItemPtr, &StandardPathItemPtr) -> bool {
        match (self.sort_criteria, self.sort_order) {
            (SortCriteria::Mrl, SortOrder::Ascending) => ascending_mrl,
            (SortCriteria::Mrl, SortOrder::Descending) => descending_mrl,
            (SortCriteria::Name, SortOrder::Ascending) => ascending_name,
            (SortCriteria::Name, SortOrder::Descending) => descending_name,
        }
    }

    /// Select the active `Ordering` comparator for sorting `items`.
    pub fn get_sort_function(&self) -> ItemCompareFn {
        match (self.sort_criteria, self.sort_order) {
            (SortCriteria::Mrl, SortOrder::Ascending) => cmp_ascending_mrl,
            (SortCriteria::Mrl, SortOrder::Descending) => cmp_descending_mrl,
            (SortCriteria::Name, SortOrder::Ascending) => cmp_ascending_name,
            (SortCriteria::Name, SortOrder::Descending) => cmp_descending_name,
        }
    }

    /// Populate standard user directory entries mirroring `initializeModel()`.
    pub fn initialize_model(&mut self, provider: &dyn UserDirProvider) -> VlcResult<bool> {
        if self.qml_initializing {
            return Err(VlcError::InvalidArg(
                "cannot initialize StandardPathModel while QML is still initializing".to_string(),
            ));
        }

        let home_path = provider.user_dir(VlcUserDir::Home);
        let mut home_added = false;

        if provider.is_unix_platform() {
            self.add_item(&home_path, "Home", "")?;
            home_added = true;
        }

        let dirs = [
            (VlcUserDir::Desktop, "Desktop"),
            (VlcUserDir::Documents, "Documents"),
            (VlcUserDir::Music, "Music"),
            (VlcUserDir::Videos, "Videos"),
            (VlcUserDir::Download, "Download"),
        ];

        for (dir_kind, label) in dirs {
            let path = provider.user_dir(dir_kind);
            if path == home_path {
                if !home_added {
                    self.add_item(&home_path, "Home", "")?;
                    home_added = true;
                }
            } else {
                self.add_item(&path, label, "")?;
            }
        }

        self.revision = self.revision.saturating_add(1);
        self.loading = false;
        self.loading_changed_emits = self.loading_changed_emits.saturating_add(1);
        Ok(true)
    }

    /// Look up an item by row index mirroring `getItemForRow(int row)`.
    pub fn get_item_for_row(&self, row: usize) -> Option<&StandardPathItem> {
        self.items.get(row).map(|item| item.as_ref())
    }

    /// Construct and append a `StandardPathItem` mirroring `addItem(path, name, artwork)`.
    pub fn add_item(&mut self, path: &str, name: &str, artwork: &str) -> VlcResult<()> {
        let url = url_from_local_file(path);
        let protocol = url_scheme(&url);
        let input_item = input_item_new_directory(&url, name, InputItemLocality::Local);

        let tree = MediaTree::new();
        tree.add_to_root(Arc::clone(&input_item))?;

        let item = Arc::new(StandardPathItem {
            name: name.to_string(),
            main_mrl: url,
            protocol,
            item_type: NetworkItemType::Directory,
            artwork: artwork.to_string(),
            input_item,
            tree,
        });

        self.items.push(item);
        Ok(())
    }

    /// Return filtered items matching `pattern` (`getModelData`), preserving order.
    pub fn get_model_data(&self, pattern: &str) -> Vec<StandardPathItemPtr> {
        if pattern.is_empty() {
            return self.items.clone();
        }
        self.items
            .iter()
            .filter(|item| item_match_pattern(item, pattern))
            .cloned()
            .collect()
    }

    /// Return filtered and sorted items using `get_sort_function()`.
    pub fn get_sorted_model_data(&self, pattern: &str) -> Vec<StandardPathItemPtr> {
        let mut items = self.get_model_data(pattern);
        let cmp = self.get_sort_function();
        items.sort_by(cmp);
        items
    }
}

/// Public list model mirroring `StandardPathModel`.
#[derive(Debug, Default)]
pub struct StandardPathModel {
    d: StandardPathModelPrivate,
}

impl StandardPathModel {
    /// Construct a new uninitialized `StandardPathModel`.
    pub fn new() -> Self {
        Self {
            d: StandardPathModelPrivate::new(),
        }
    }

    /// Initialize the model using the default environment directory provider.
    pub fn initialize(&mut self) -> VlcResult<bool> {
        self.d.initialize_model(&EnvUserDirProvider)
    }

    /// Initialize the model using a custom `UserDirProvider`.
    pub fn initialize_with(&mut self, provider: &dyn UserDirProvider) -> VlcResult<bool> {
        self.d.initialize_model(provider)
    }

    /// Access the inner private state.
    pub fn inner(&self) -> &StandardPathModelPrivate {
        &self.d
    }

    /// Mutably access the inner private state.
    pub fn inner_mut(&mut self) -> &mut StandardPathModelPrivate {
        &mut self.d
    }

    /// Set sort criteria (`"mrl"` or `"name"`) and order.
    pub fn set_sort(&mut self, criteria: &str, order: SortOrder) {
        self.d.sort_criteria = SortCriteria::from_str_name(criteria);
        self.d.sort_order = order;
    }

    /// Number of rows currently in the model.
    pub fn row_count(&self) -> usize {
        self.d.items.len()
    }

    /// Role name mapping mirroring `StandardPathModel::roleNames()`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::new();
        roles.insert(StandardPathRole::NetworkBaseName as i32, "name");
        roles.insert(StandardPathRole::NetworkBaseMrl as i32, "mrl");
        roles.insert(StandardPathRole::NetworkBaseType as i32, "type");
        roles.insert(StandardPathRole::NetworkBaseProtocol as i32, "protocol");
        roles.insert(StandardPathRole::NetworkBaseArtwork as i32, "artwork");
        roles.insert(
            StandardPathRole::NetworkBaseArtworkFallback as i32,
            "artworkFallback",
        );
        roles.insert(StandardPathRole::PathSource as i32, "source");
        roles.insert(StandardPathRole::PathTree as i32, "tree");
        roles
    }

    /// Retrieve row data for `role` mirroring `StandardPathModel::data()`.
    pub fn data(&self, row: usize, role: i32) -> Option<StandardPathData> {
        let item = self.d.get_item_for_row(row)?;
        match StandardPathRole::from_raw(role) {
            Some(StandardPathRole::PathTree) => Some(StandardPathData::Tree(NetworkTreeItem::new(
                Arc::clone(&item.tree),
                Arc::clone(&item.input_item),
            ))),
            Some(StandardPathRole::NetworkBaseName) => {
                Some(StandardPathData::Text(item.name.trim().to_string()))
            }
            Some(StandardPathRole::NetworkBaseMrl) => {
                Some(StandardPathData::Text(item.main_mrl.clone()))
            }
            Some(StandardPathRole::NetworkBaseType) => {
                Some(StandardPathData::ItemType(item.item_type))
            }
            Some(StandardPathRole::NetworkBaseProtocol) => {
                Some(StandardPathData::Text(item.protocol.clone()))
            }
            Some(StandardPathRole::NetworkBaseArtwork) => {
                Some(StandardPathData::Text(item.artwork.clone()))
            }
            Some(StandardPathRole::NetworkBaseArtworkFallback) => Some(StandardPathData::Text(
                artwork_fallback_for_type(item.item_type).to_string(),
            )),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_provider(unix_platform: bool, desktop_is_home: bool) -> StaticUserDirProvider {
        let home = if unix_platform {
            "/home/vlc".to_string()
        } else {
            "C:\\Users\\vlc".to_string()
        };
        let sep = if unix_platform { "/" } else { "\\" };
        StaticUserDirProvider {
            desktop: if desktop_is_home {
                home.clone()
            } else {
                format!("{home}{sep}Desktop")
            },
            documents: format!("{home}{sep}Documents"),
            music: format!("{home}{sep}Music"),
            videos: format!("{home}{sep}Videos"),
            download: format!("{home}{sep}Downloads"),
            home,
            unix_platform,
        }
    }

    #[test]
    fn initialize_deduplicates_home_and_populates_trees() {
        let mut model = StandardPathModel::new();
        let provider = sample_provider(false, true);
        assert!(model.initialize_with(&provider).unwrap());
        assert_eq!(model.row_count(), 5);
        assert_eq!(model.inner().revision, 1);
        assert!(!model.inner().loading);
        assert_eq!(model.inner().loading_changed_emits, 1);

        // First entry came from desktop defaulting to home -> labeled "Home".
        match model.data(0, StandardPathRole::NetworkBaseName as i32) {
            Some(StandardPathData::Text(name)) => assert_eq!(name, "Home"),
            other => panic!("unexpected name data: {other:?}"),
        }
        match model.data(0, StandardPathRole::NetworkBaseProtocol as i32) {
            Some(StandardPathData::Text(proto)) => assert_eq!(proto, "file"),
            other => panic!("unexpected protocol data: {other:?}"),
        }
        match model.data(0, StandardPathRole::PathTree as i32) {
            Some(StandardPathData::Tree(tree_item)) => {
                assert!(tree_item.is_valid());
                assert_eq!(tree_item.tree.root_children().unwrap().len(), 1);
            }
            other => panic!("unexpected tree data: {other:?}"),
        }
    }

    #[test]
    fn unix_initialize_always_adds_home_first_and_never_duplicates() {
        let mut model = StandardPathModel::new();
        let provider = sample_provider(true, true);
        assert!(model.initialize_with(&provider).unwrap());
        assert_eq!(model.row_count(), 5);
        match model.data(0, StandardPathRole::NetworkBaseMrl as i32) {
            Some(StandardPathData::Text(mrl)) => assert_eq!(mrl, "file:///home/vlc"),
            other => panic!("unexpected mrl data: {other:?}"),
        }
    }

    #[test]
    fn filter_sort_and_role_names_match_upstream() {
        let mut model = StandardPathModel::new();
        let provider = sample_provider(true, false);
        model.initialize_with(&provider).unwrap();
        assert_eq!(model.row_count(), 6);

        let filtered = model.inner().get_model_data("DOC");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "Documents");

        model.set_sort("mrl", SortOrder::Descending);
        let sorted = model.inner().get_sorted_model_data("");
        assert_eq!(sorted[0].name, "Videos");
        assert_eq!(sorted.last().unwrap().name, "Home");

        let roles = model.role_names();
        assert_eq!(roles.get(&(StandardPathRole::PathSource as i32)), Some(&"source"));
        assert_eq!(roles.get(&(StandardPathRole::PathTree as i32)), Some(&"tree"));
        assert_eq!(
            roles.get(&(StandardPathRole::NetworkBaseArtworkFallback as i32)),
            Some(&"artworkFallback")
        );
        assert!(model.data(99, StandardPathRole::NetworkBaseName as i32).is_none());
    }

    #[test]
    fn pointer_compare_and_fallback_artwork() {
        let mut model = StandardPathModel::new();
        model
            .inner_mut()
            .add_item("/tmp/media", "  Media  ", "art.png")
            .unwrap();
        let item_a = Arc::clone(&model.inner().items[0]);
        let item_b = Arc::clone(&model.inner().items[0]);
        assert!(compare_items(&item_a, &item_b));

        match model.data(0, StandardPathRole::NetworkBaseName as i32) {
            Some(StandardPathData::Text(name)) => assert_eq!(name, "Media"),
            other => panic!("unexpected trimmed name: {other:?}"),
        }
        match model.data(0, StandardPathRole::NetworkBaseArtworkFallback as i32) {
            Some(StandardPathData::Text(fb)) => assert_eq!(fb, "qrc:///sd/directory.svg"),
            other => panic!("unexpected fallback: {other:?}"),
        }
    }
}
