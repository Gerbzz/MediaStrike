//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/qt/network/standardpathmodel.hpp`
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Authors: Benjamin Arnaud <bunjee@omega.gg>
//!
//! Upstream license provenance: GPL-2.0-or-later / LGPL-2.1-or-later.
//! This module provides a self-contained pure-Rust representation of
//! `StandardPathModel`, its `Role` enumeration aligned with `NetworkBaseModel`,
//! its pimpl state (`StandardPathModelPrivate`), and `QAbstractItemModel`-style
//! `role_names()` and `data()` accessors.

use std::collections::HashMap;

use crate::prelude::*;

/// Qt `Qt::DisplayRole` constant (`0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::UserRole` constant (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Base roles defined by `NetworkBaseModel::Role` (`networkbasemodel.hpp`),
/// preserved here so `StandardPathModel::Role` stays numerically aligned.
pub const NETWORK_BASE_NAME: i32 = QT_USER_ROLE + 1;
pub const NETWORK_BASE_MRL: i32 = QT_USER_ROLE + 2;
pub const NETWORK_BASE_TYPE: i32 = QT_USER_ROLE + 3;
pub const NETWORK_BASE_PROTOCOL: i32 = QT_USER_ROLE + 4;
pub const NETWORK_BASE_ARTWORK: i32 = QT_USER_ROLE + 5;
pub const NETWORK_BASE_ARTWORK_FALLBACK: i32 = QT_USER_ROLE + 6;
pub const NETWORK_BASE_MAX: i32 = QT_USER_ROLE + 7;

/// Roles exposed by `StandardPathModel::Role`.
///
/// Aligned with `NetworkDeviceModel` and extending `NetworkBaseModel::NETWORK_BASE_MAX`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum StandardPathRole {
    /// `PATH_SOURCE = NetworkBaseModel::NETWORK_BASE_MAX`
    PathSource = NETWORK_BASE_MAX,
    /// `PATH_TREE`
    PathTree = NETWORK_BASE_MAX + 1,
    /// `PATH_ARTWORK`
    PathArtwork = NETWORK_BASE_MAX + 2,
}

impl StandardPathRole {
    /// Returns the numeric Qt item data role identifier.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts a raw Qt role identifier into a `StandardPathRole`, if valid.
    pub const fn from_i32(role: i32) -> Option<Self> {
        const PATH_SOURCE: i32 = StandardPathRole::PathSource as i32;
        const PATH_TREE: i32 = StandardPathRole::PathTree as i32;
        const PATH_ARTWORK: i32 = StandardPathRole::PathArtwork as i32;
        match role {
            PATH_SOURCE => Some(Self::PathSource),
            PATH_TREE => Some(Self::PathTree),
            PATH_ARTWORK => Some(Self::PathArtwork),
            _ => None,
        }
    }

    /// Returns the QML role name associated with this role.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::PathSource => "source",
            Self::PathTree => "tree",
            Self::PathArtwork => "artwork",
        }
    }
}

/// Item classification corresponding to `NetworkBaseModel::ItemType` / `input_item_type_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

impl NetworkItemType {
    /// Returns the default artwork resource fallback path for the item type.
    pub const fn artwork_fallback(self) -> &'static str {
        match self {
            Self::Directory => "qrc:///type/directory_black.svg",
            Self::Disc => "qrc:///type/disc.svg",
            Self::Card => "qrc:///type/capture-card.svg",
            Self::Stream => "qrc:///type/stream.svg",
            Self::Playlist => "qrc:///type/playlist.svg",
            Self::Node => "qrc:///type/node.svg",
            Self::File => "qrc:///type/file_black.svg",
            Self::Unknown => "qrc:///type/unknown.svg",
        }
    }
}

/// Media tree handle associated with `PATH_TREE` (`NetworkTreeItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct StandardPathTree {
    pub name: String,
    pub mrl: String,
    pub item_type: NetworkItemType,
}

/// Value returned by `StandardPathModel::data`.
#[derive(Debug, Clone, PartialEq)]
pub enum StandardPathVariant {
    Empty,
    String(String),
    ItemType(NetworkItemType),
    Tree(StandardPathTree),
}

impl StandardPathVariant {
    /// Converts this model variant into a `VlcValue` when representable as a scalar.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Empty => VlcValue::Void,
            Self::String(s) => VlcValue::String(s.clone()),
            Self::ItemType(t) => VlcValue::Int(*t as i64),
            Self::Tree(tree) => VlcValue::String(tree.mrl.clone()),
        }
    }

    /// Returns true if the variant carries no value (`QVariant()`).
    pub const fn is_null(&self) -> bool {
        matches!(self, Self::Empty)
    }
}

/// Entry stored inside `StandardPathModelPrivate`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StandardPathItem {
    pub name: String,
    pub main_mrl: String,
    pub protocol: String,
    pub item_type: NetworkItemType,
    pub artwork: String,
    pub source: String,
    pub tree: StandardPathTree,
}

impl StandardPathItem {
    /// Constructs a new local standard path item from a filesystem path, display label, and artwork.
    pub fn from_local_path(
        path: impl Into<String>,
        name: impl Into<String>,
        artwork: impl Into<String>,
    ) -> Self {
        let path_str = path.into();
        let name_str = name.into();
        let artwork_str = artwork.into();
        let mrl = local_path_to_file_url(&path_str);

        Self {
            tree: StandardPathTree {
                name: name_str.clone(),
                mrl: mrl.clone(),
                item_type: NetworkItemType::Directory,
            },
            name: name_str,
            main_mrl: mrl,
            protocol: "file".to_string(),
            item_type: NetworkItemType::Directory,
            artwork: artwork_str,
            source: path_str,
        }
    }
}

/// Sort criterion supported by `StandardPathModelPrivate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StandardPathSortCriteria {
    #[default]
    Name,
    Mrl,
}

/// Pimpl state backing `StandardPathModel` (`StandardPathModelPrivate`).
#[derive(Debug, Clone, Default)]
pub struct StandardPathModelPrivate {
    pub items: Vec<StandardPathItem>,
    pub sort_criteria: StandardPathSortCriteria,
    pub ascending: bool,
    pub loading: bool,
    pub revision: u64,
}

impl StandardPathModelPrivate {
    /// Creates an empty private state with ascending name sort order.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            sort_criteria: StandardPathSortCriteria::Name,
            ascending: true,
            loading: false,
            revision: 0,
        }
    }

    /// Returns the item at `row`, if within bounds (`getItemForRow`).
    pub fn get_item_for_row(&self, row: usize) -> Option<&StandardPathItem> {
        self.items.get(row)
    }

    /// Appends a standard local path item and advances the model revision.
    pub fn add_item(
        &mut self,
        path: impl Into<String>,
        name: impl Into<String>,
        artwork: impl Into<String>,
    ) {
        self.items
            .push(StandardPathItem::from_local_path(path, name, artwork));
        self.revision = self.revision.saturating_add(1);
    }

    /// Sorts stored items according to `sort_criteria` and `ascending`.
    pub fn sort(&mut self, criteria: StandardPathSortCriteria, ascending: bool) {
        self.sort_criteria = criteria;
        self.ascending = ascending;
        self.items.sort_by(|a, b| {
            let ord = match criteria {
                StandardPathSortCriteria::Name => {
                    a.name.to_lowercase().cmp(&b.name.to_lowercase())
                }
                StandardPathSortCriteria::Mrl => {
                    a.main_mrl.to_lowercase().cmp(&b.main_mrl.to_lowercase())
                }
            };
            if ascending { ord } else { ord.reverse() }
        });
        self.revision = self.revision.saturating_add(1);
    }

    /// Filters items case-insensitively by `pattern` against item `name`.
    pub fn get_model_data(&self, pattern: &str) -> Vec<&StandardPathItem> {
        if pattern.is_empty() {
            return self.items.iter().collect();
        }
        let needle = pattern.to_lowercase();
        self.items
            .iter()
            .filter(|item| item.name.to_lowercase().contains(&needle))
            .collect()
    }
}

/// Pure-Rust representation of `StandardPathModel` (`modules/gui/qt/network/standardpathmodel.hpp`).
///
/// Exposes standard user directory entries (Home, Desktop, Documents, Music,
/// Videos, Download) through a `QAbstractItemModel`-compatible role and data API.
#[derive(Debug, Clone)]
pub struct StandardPathModel {
    d_ptr: StandardPathModelPrivate,
}

impl Default for StandardPathModel {
    fn default() -> Self {
        Self::new()
    }
}

impl StandardPathModel {
    /// Constructs a new `StandardPathModel` (`StandardPathModel(QObject * parent = nullptr)`).
    pub fn new() -> Self {
        Self {
            d_ptr: StandardPathModelPrivate::new(),
        }
    }

    /// Constructs a `StandardPathModel` pre-populated from `(path, name, artwork)` tuples,
    /// deduplicating entries whose path matches `home_path` after the first insertion.
    pub fn from_standard_paths<'a, I>(home_path: Option<&str>, entries: I) -> Self
    where
        I: IntoIterator<Item = (&'a str, &'a str, &'a str)>,
    {
        let mut model = Self::new();
        let mut home_added = false;

        for (path, label, artwork) in entries {
            if home_path == Some(path) {
                if home_added {
                    continue;
                }
                home_added = true;
            }
            model.d_ptr.add_item(path, label, artwork);
        }

        model.d_ptr.loading = false;
        model
    }

    /// Returns an immutable reference to the private implementation (`Q_DECLARE_PRIVATE`).
    pub fn d_func(&self) -> &StandardPathModelPrivate {
        &self.d_ptr
    }

    /// Returns a mutable reference to the private implementation (`Q_DECLARE_PRIVATE`).
    pub fn d_func_mut(&mut self) -> &mut StandardPathModelPrivate {
        &mut self.d_ptr
    }

    /// Returns the number of rows in the model.
    pub fn row_count(&self) -> usize {
        self.d_ptr.items.len()
    }

    /// Adds a standard path item to the model.
    pub fn add_item(
        &mut self,
        path: impl Into<String>,
        name: impl Into<String>,
        artwork: impl Into<String>,
    ) {
        self.d_ptr.add_item(path, name, artwork);
    }

    /// Returns the mapping from role IDs to QML role names (`roleNames() const override`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::with_capacity(9);
        roles.insert(NETWORK_BASE_NAME, "name");
        roles.insert(NETWORK_BASE_MRL, "mrl");
        roles.insert(NETWORK_BASE_TYPE, "type");
        roles.insert(NETWORK_BASE_PROTOCOL, "protocol");
        roles.insert(NETWORK_BASE_ARTWORK, "artwork");
        roles.insert(NETWORK_BASE_ARTWORK_FALLBACK, "artworkFallback");
        roles.insert(
            StandardPathRole::PathSource.as_i32(),
            StandardPathRole::PathSource.role_name(),
        );
        roles.insert(
            StandardPathRole::PathTree.as_i32(),
            StandardPathRole::PathTree.role_name(),
        );
        roles.insert(
            StandardPathRole::PathArtwork.as_i32(),
            StandardPathRole::PathArtwork.role_name(),
        );
        roles
    }

    /// Retrieves model data for `row` and `role` (`data(const QModelIndex & index, int role) const override`).
    ///
    /// Pass [`QT_DISPLAY_ROLE`] for default display data (`Qt::DisplayRole`).
    pub fn data(&self, row: usize, role: i32) -> VlcResult<StandardPathVariant> {
        let Some(item) = self.d_ptr.get_item_for_row(row) else {
            return Err(VlcError::NotFound(format!("row {row} out of bounds")));
        };

        let value = match role {
            QT_DISPLAY_ROLE | NETWORK_BASE_NAME => StandardPathVariant::String(item.name.clone()),
            NETWORK_BASE_MRL => StandardPathVariant::String(item.main_mrl.clone()),
            NETWORK_BASE_TYPE => StandardPathVariant::ItemType(item.item_type),
            NETWORK_BASE_PROTOCOL => StandardPathVariant::String(item.protocol.clone()),
            NETWORK_BASE_ARTWORK => StandardPathVariant::String(item.artwork.clone()),
            NETWORK_BASE_ARTWORK_FALLBACK => {
                StandardPathVariant::String(item.item_type.artwork_fallback().to_string())
            }
            r if r == StandardPathRole::PathSource.as_i32() => {
                StandardPathVariant::String(item.source.clone())
            }
            r if r == StandardPathRole::PathTree.as_i32() => {
                StandardPathVariant::Tree(item.tree.clone())
            }
            r if r == StandardPathRole::PathArtwork.as_i32() => {
                StandardPathVariant::String(item.artwork.clone())
            }
            _ => StandardPathVariant::Empty,
        };

        Ok(value)
    }

    /// Convenience wrapper mimicking `data(index, Qt::DisplayRole)`.
    pub fn display_data(&self, row: usize) -> VlcResult<StandardPathVariant> {
        self.data(row, QT_DISPLAY_ROLE)
    }
}

/// Converts a local filesystem path into a `file://` URL string (`QUrl::fromLocalFile`).
fn local_path_to_file_url(path: &str) -> String {
    if path.starts_with("file://") {
        return path.to_string();
    }
    let normalized = path.replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_values_align_with_network_base_max() {
        assert_eq!(NETWORK_BASE_MAX, QT_USER_ROLE + 7);
        assert_eq!(StandardPathRole::PathSource.as_i32(), NETWORK_BASE_MAX);
        assert_eq!(StandardPathRole::PathTree.as_i32(), NETWORK_BASE_MAX + 1);
        assert_eq!(
            StandardPathRole::PathArtwork.as_i32(),
            NETWORK_BASE_MAX + 2
        );
        assert_eq!(
            StandardPathRole::from_i32(NETWORK_BASE_MAX + 1),
            Some(StandardPathRole::PathTree)
        );
        assert_eq!(StandardPathRole::from_i32(0), None);
    }

    #[test]
    fn role_names_and_data_lookup() {
        let mut model = StandardPathModel::new();
        model.add_item("/home/user/Music", "Music", "qrc:///music.svg");

        let roles = model.role_names();
        assert_eq!(roles.get(&NETWORK_BASE_NAME), Some(&"name"));
        assert_eq!(
            roles.get(&StandardPathRole::PathSource.as_i32()),
            Some(&"source")
        );
        assert_eq!(
            roles.get(&StandardPathRole::PathTree.as_i32()),
            Some(&"tree")
        );
        assert_eq!(
            roles.get(&StandardPathRole::PathArtwork.as_i32()),
            Some(&"artwork")
        );

        assert_eq!(
            model.display_data(0).unwrap(),
            StandardPathVariant::String("Music".to_string())
        );
        assert_eq!(
            model.data(0, NETWORK_BASE_MRL).unwrap(),
            StandardPathVariant::String("file:///home/user/Music".to_string())
        );
        assert_eq!(
            model.data(0, NETWORK_BASE_TYPE).unwrap(),
            StandardPathVariant::ItemType(NetworkItemType::Directory)
        );
        assert_eq!(
            model.data(0, StandardPathRole::PathTree.as_i32()).unwrap(),
            StandardPathVariant::Tree(StandardPathTree {
                name: "Music".to_string(),
                mrl: "file:///home/user/Music".to_string(),
                item_type: NetworkItemType::Directory,
            })
        );
        assert!(matches!(model.data(1, QT_DISPLAY_ROLE), Err(VlcError::NotFound(_))));
    }

    #[test]
    fn deduplicates_home_and_sorts_case_insensitively() {
        let model = StandardPathModel::from_standard_paths(
            Some("/home/user"),
            [
                ("/home/user", "Home", ""),
                ("/home/user/Videos", "Videos", ""),
                ("/home/user", "Desktop", ""),
                ("/home/user/Documents", "Documents", ""),
            ],
        );

        assert_eq!(model.row_count(), 3);
        let mut sorted = model;
        sorted
            .d_func_mut()
            .sort(StandardPathSortCriteria::Name, false);
        assert_eq!(
            sorted.display_data(0).unwrap().to_vlc_value(),
            VlcValue::String("Videos".to_string())
        );
        assert_eq!(
            sorted.d_func().get_model_data("doc").len(),
            1
        );
    }
}
