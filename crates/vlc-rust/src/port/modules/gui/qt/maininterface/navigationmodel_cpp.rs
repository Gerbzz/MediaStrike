//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/navigationmodel.cpp`
//! (with public types and enum definitions from `navigationmodel.hpp` and icon codepoints
//! from `style/vlcicons.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2020–2024 VLC authors and VideoLAN
//! - Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!   / GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Qt `Qt::UserRole` numeric base (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Icon font glyph codepoints from `VLCIcons` (`modules/gui/qt/style/vlcicons.hpp`).
pub const ICON_HOME: &str = "\u{e01f}";
pub const ICON_TOPBAR_DISCOVER: &str = "\u{e043}";
pub const ICON_TOPBAR_MUSIC: &str = "\u{e044}";
pub const ICON_TOPBAR_NETWORK: &str = "\u{e045}";
pub const ICON_TOPBAR_VIDEO: &str = "\u{e047}";

/// SVG resource paths referenced by `NavigationModelPrivate::initilializeModel`.
pub const SVG_HOME: &str = ":/icons/ic_fluent_home.svg";
pub const SVG_VIDEO: &str = ":/icons/ic_fluent_filmstrip.svg";
pub const SVG_MUSIC: &str = ":/icons/ic_fluent_music_note_2.svg";
pub const SVG_NETWORK: &str = ":/icons/ic_fluent_wifi_1.svg";
pub const SVG_DISCOVER: &str = ":/icons/ic_fluent_globe.svg";

/// Item descriptor exposed via `NavigationRole::Children` (`NavigationModelItem`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NavigationModelItem {
    pub name: String,
    pub icon: String,
    pub icon_svg: String,
    pub uri: Vec<String>,
}

impl NavigationModelItem {
    pub fn new(
        name: impl Into<String>,
        icon: impl Into<String>,
        icon_svg: impl Into<String>,
        uri: Vec<String>,
    ) -> Self {
        Self {
            name: name.into(),
            icon: icon.into(),
            icon_svg: icon_svg.into(),
            uri,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn icon(&self) -> &str {
        &self.icon
    }

    pub fn icon_svg(&self) -> &str {
        &self.icon_svg
    }

    pub fn uri(&self) -> &[String] {
        &self.uri
    }
}

/// Model data roles matching `NavigationModel::Roles`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum NavigationRole {
    Title = QT_USER_ROLE,
    Uri = QT_USER_ROLE + 1,
    Depth = QT_USER_ROLE + 2,
    Icon = QT_USER_ROLE + 3,
    IconSvg = QT_USER_ROLE + 4,
    Expandable = QT_USER_ROLE + 5,
    Expanded = QT_USER_ROLE + 6,
    Children = QT_USER_ROLE + 7,
}

impl NavigationRole {
    /// Converts a raw Qt role integer back into a `NavigationRole`.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::Title as i32 => Some(Self::Title),
            x if x == Self::Uri as i32 => Some(Self::Uri),
            x if x == Self::Depth as i32 => Some(Self::Depth),
            x if x == Self::Icon as i32 => Some(Self::Icon),
            x if x == Self::IconSvg as i32 => Some(Self::IconSvg),
            x if x == Self::Expandable as i32 => Some(Self::Expandable),
            x if x == Self::Expanded as i32 => Some(Self::Expanded),
            x if x == Self::Children as i32 => Some(Self::Children),
            _ => None,
        }
    }

    /// Returns the QML role name for this role (`NavigationModel::roleNames`).
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Uri => "uri",
            Self::Depth => "depth",
            // TODO (upstream): Use "icon" instead, when minimum Qt increases.
            Self::Icon => "icon_alias",
            Self::IconSvg => "icon_svg",
            Self::Expandable => "expandable",
            Self::Expanded => "expanded",
            Self::Children => "children",
        }
    }
}

/// Typed return value mirroring `QVariant` from `NavigationModel::data`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationData {
    Text(String),
    Uri(Vec<String>),
    Depth(i32),
    Bool(bool),
    Children(Vec<NavigationModelItem>),
    None,
}

/// Model notification events emitted by `NavigationModel` mutations,
/// mirroring `QAbstractListModel` signals (`beginRemoveRows`/`endRemoveRows`,
/// `beginInsertRows`/`endInsertRows`, `dataChanged`, `hasMedialibChanged`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelChangeEvent {
    BeginRemoveRows { first: usize, last: usize },
    EndRemoveRows,
    BeginInsertRows { first: usize, last: usize },
    EndInsertRows,
    DataChanged {
        first: usize,
        last: usize,
        roles: Vec<NavigationRole>,
    },
    HasMedialibChanged(bool),
}

/// Policy controlling whether `ModelEntry::get_retract_range` targets
/// the node's own visible children or its currently expanded child's subtree.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RetractRangePolicy {
    /// Retract all visible children of the target node itself (`RectractSelf`).
    RetractSelf,
    /// Retract the currently expanded child's subtree (`RectractChildren`).
    RetractChildren,
}

/// Hierarchical navigation tree entry (`ModelEntry` in `navigationmodel.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelEntry {
    pub name: String,
    pub urinode: String,
    pub icon: String,
    pub icon_svg: String,
    pub children: Vec<ModelEntry>,
    pub visible_children: usize,
    pub expanded_index: Option<usize>,
}

impl ModelEntry {
    pub fn new(
        name: impl Into<String>,
        uri: impl Into<String>,
        icon: impl Into<String>,
        icon_svg: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            urinode: uri.into(),
            icon: icon.into(),
            icon_svg: icon_svg.into(),
            children: Vec::new(),
            visible_children: 0,
            expanded_index: None,
        }
    }

    /// Maps a flattened visible row `index` into a hierarchical index path.
    pub fn get_index_path(&self, index: usize, path_out: &mut Vec<usize>) -> bool {
        if index >= self.visible_children {
            return false;
        }

        match self.expanded_index {
            None => {
                debug_assert!(index <= self.children.len());
                path_out.push(index);
                true
            }
            Some(expanded_idx) => {
                if index <= expanded_idx {
                    path_out.push(index);
                    true
                } else {
                    let children_gap = self.children[expanded_idx].visible_children;
                    if index <= expanded_idx + children_gap {
                        path_out.push(expanded_idx);
                        self.children[expanded_idx]
                            .get_index_path(index - (expanded_idx + 1), path_out)
                    } else {
                        path_out.push(index - children_gap);
                        true
                    }
                }
            }
        }
    }

    /// Computes the inclusive `[first, last]` flat row range that will be inserted
    /// when expanding the entry at `path`, or `None` if already expanded or non-expandable.
    pub fn get_expand_index_range(&self, path: &[usize], index: usize) -> Option<(usize, usize)> {
        if path.is_empty() {
            // Already expanded or not expandable.
            if self.visible_children != 0 || self.children.is_empty() {
                return None;
            }
            return Some((index + 1, index + self.children.len()));
        }

        let child_index = path[0];
        let child = self.children.get(child_index)?;
        if self.expanded_index.is_none() || self.expanded_index == Some(child_index) {
            child.get_expand_index_range(&path[1..], index + child_index)
        } else {
            None
        }
    }

    /// Expands along `path`, updating `expanded_index` and `visible_children` counts.
    pub fn expand(&mut self, path: &[usize]) {
        if path.is_empty() {
            self.visible_children = self.children.len();
        } else {
            let new_expanded_index = path[0];
            if let Some(child) = self.children.get_mut(new_expanded_index) {
                child.expand(&path[1..]);
                self.expanded_index = Some(new_expanded_index);
                self.visible_children = child.visible_children + self.children.len();
            }
        }
    }

    /// Computes the inclusive `[first, last]` flat row range that will be removed
    /// upon retraction, or `None` if nothing is expanded along `path`.
    pub fn get_retract_range(
        &self,
        path: &[usize],
        policy: RetractRangePolicy,
        index: usize,
    ) -> Option<(usize, usize)> {
        if path.is_empty() {
            match policy {
                RetractRangePolicy::RetractChildren => {
                    let expanded_idx = self.expanded_index?;
                    let child_visible = self.children.get(expanded_idx)?.visible_children;
                    Some((index + expanded_idx + 1, index + expanded_idx + child_visible))
                }
                RetractRangePolicy::RetractSelf => {
                    if self.visible_children == 0 {
                        return None;
                    }
                    Some((index + 1, index + self.visible_children))
                }
            }
        } else {
            let child_index = path[0];
            if self.expanded_index != Some(child_index) {
                return None;
            }
            self.children
                .get(child_index)?
                .get_retract_range(&path[1..], policy, index + child_index)
        }
    }

    /// Recursively collapses this entry and all descendants.
    pub fn retract_all(&mut self) {
        for child in &mut self.children {
            child.retract_all();
        }
        self.expanded_index = None;
        self.visible_children = 0;
    }

    /// Retracts the expanded child along `path` and recalculates `visible_children`.
    pub fn retract(&mut self, path: &[usize]) {
        if path.len() <= 1 {
            let Some(expanded_idx) = self.expanded_index else {
                return;
            };
            if let Some(child) = self.children.get_mut(expanded_idx) {
                child.retract_all();
            }
            self.expanded_index = None;
            self.visible_children = self.children.len();
        } else {
            let index = path[0];
            if let Some(child) = self.children.get_mut(index) {
                child.retract(&path[1..]);
                self.visible_children = child.visible_children + self.children.len();
            }
        }
    }

    pub fn get_name(&self, path: &[usize]) -> Option<&str> {
        if path.is_empty() {
            Some(&self.name)
        } else {
            self.children.get(path[0])?.get_name(&path[1..])
        }
    }

    pub fn is_expandable(&self, path: &[usize]) -> bool {
        if path.is_empty() {
            !self.children.is_empty()
        } else {
            self.children
                .get(path[0])
                .is_some_and(|c| c.is_expandable(&path[1..]))
        }
    }

    pub fn is_expanded(&self, path: &[usize]) -> bool {
        if path.is_empty() {
            self.visible_children != 0
        } else {
            self.children
                .get(path[0])
                .is_some_and(|c| c.is_expanded(&path[1..]))
        }
    }

    pub fn get_depth(&self, path: &[usize]) -> usize {
        if path.is_empty() {
            0
        } else {
            self.children
                .get(path[0])
                .map_or(0, |c| 1 + c.get_depth(&path[1..]))
        }
    }

    pub fn get_icon(&self, path: &[usize]) -> Option<&str> {
        if path.is_empty() {
            Some(&self.icon)
        } else {
            self.children.get(path[0])?.get_icon(&path[1..])
        }
    }

    pub fn get_icon_svg(&self, path: &[usize]) -> Option<&str> {
        if path.is_empty() {
            Some(&self.icon_svg)
        } else {
            self.children.get(path[0])?.get_icon_svg(&path[1..])
        }
    }

    pub fn get_index(&self, path: &[usize]) -> usize {
        path.iter().copied().sum()
    }

    pub fn get_model_entry(&self, path: &[usize]) -> Option<&ModelEntry> {
        if path.is_empty() {
            Some(self)
        } else {
            self.children.get(path[0])?.get_model_entry(&path[1..])
        }
    }

    pub fn get_uri(&self, path: &[usize], out: &mut Vec<String>) {
        out.push(self.urinode.clone());
        if let Some(&index) = path.first() {
            if let Some(child) = self.children.get(index) {
                child.get_uri(&path[1..], out);
            }
        }
    }
}

/// Pure-Rust port of `NavigationModel` (`QAbstractListModel` + `QQmlParserStatus`).
#[derive(Debug, Clone)]
pub struct NavigationModel {
    model: ModelEntry,
    has_medialib: bool,
    events: Vec<ModelChangeEvent>,
}

impl Default for NavigationModel {
    fn default() -> Self {
        Self::new()
    }
}

impl NavigationModel {
    /// Creates an uninitialized `NavigationModel` with root node `("MC", "mc")`.
    /// Call `component_complete()` after configuring properties (e.g. `set_has_medialib`)
    /// to populate the navigation tree, matching QML `QQmlParserStatus`.
    pub fn new() -> Self {
        Self {
            model: ModelEntry::new("MC", "mc", "", ""),
            has_medialib: false,
            events: Vec::new(),
        }
    }

    /// Returns the role ID -> role name mapping matching `NavigationModel::roleNames()`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        [
            NavigationRole::Title,
            NavigationRole::Uri,
            NavigationRole::Depth,
            NavigationRole::Icon,
            NavigationRole::IconSvg,
            NavigationRole::Expandable,
            NavigationRole::Expanded,
            NavigationRole::Children,
        ]
        .into_iter()
        .map(|r| (r as i32, r.role_name()))
        .collect()
    }

    /// Returns data for the flattened `row` and `role` (`NavigationModel::data`).
    pub fn data(&self, row: isize, role: NavigationRole) -> NavigationData {
        if row < 0 {
            return NavigationData::None;
        }

        let mut path = Vec::new();
        if !self.model.get_index_path(row as usize, &mut path) {
            return NavigationData::None;
        }

        match role {
            NavigationRole::Title => self
                .model
                .get_name(&path)
                .map_or(NavigationData::None, |s| NavigationData::Text(s.to_owned())),
            NavigationRole::Uri => {
                let mut outlist = Vec::new();
                self.model.get_uri(&path, &mut outlist);
                // Don't advertise our root node.
                if !outlist.is_empty() {
                    outlist.remove(0);
                }
                NavigationData::Uri(outlist)
            }
            NavigationRole::Depth => {
                // Don't advertise our root node as part of the depth.
                NavigationData::Depth(self.model.get_depth(&path) as i32 - 1)
            }
            NavigationRole::Icon => self
                .model
                .get_icon(&path)
                .map_or(NavigationData::None, |s| NavigationData::Text(s.to_owned())),
            NavigationRole::IconSvg => self
                .model
                .get_icon_svg(&path)
                .map_or(NavigationData::None, |s| NavigationData::Text(s.to_owned())),
            NavigationRole::Expandable => {
                NavigationData::Bool(self.model.is_expandable(&path))
            }
            NavigationRole::Expanded => {
                NavigationData::Bool(self.model.is_expanded(&path))
            }
            NavigationRole::Children => {
                let Some(model_entry) = self.model.get_model_entry(&path) else {
                    return NavigationData::None;
                };
                let mut list = Vec::with_capacity(model_entry.children.len());
                for child in &model_entry.children {
                    let mut outlist = Vec::new();
                    self.model.get_uri(&path, &mut outlist);
                    // Don't advertise our root node.
                    if !outlist.is_empty() {
                        outlist.remove(0);
                    }
                    outlist.push(child.urinode.clone());
                    list.push(NavigationModelItem::new(
                        child.name.clone(),
                        child.icon.clone(),
                        child.icon_svg.clone(),
                        outlist,
                    ));
                }
                NavigationData::Children(list)
            }
        }
    }

    /// Convenience wrapper accepting a raw `i32` Qt role value.
    pub fn data_by_role_id(&self, row: isize, role_id: i32) -> NavigationData {
        match NavigationRole::from_i32(role_id) {
            Some(role) => self.data(row, role),
            None => NavigationData::None,
        }
    }

    /// Sets data at `row` for `role` (`NavigationModel::setData`).
    /// Only `NavigationRole::Expanded` is writable.
    pub fn set_data(&mut self, row: isize, expanded: bool, role: NavigationRole) -> bool {
        if row < 0 {
            return false;
        }
        if role != NavigationRole::Expanded {
            return false;
        }
        self.set_expanded(row as usize, expanded)
    }

    /// Returns the number of currently visible flattened rows (`NavigationModel::rowCount`).
    pub fn row_count(&self) -> usize {
        self.model.visible_children
    }

    /// `QQmlParserStatus::classBegin` hook (no-op in upstream VLC).
    pub fn class_begin(&mut self) {}

    /// `QQmlParserStatus::componentComplete` hook: populates the model entries.
    pub fn component_complete(&mut self) {
        self.initialize_model();
    }

    /// Populates the root model (`NavigationModelPrivate::initilializeModel`).
    fn initialize_model(&mut self) {
        self.model.children.clear();
        self.model.expanded_index = None;
        self.model.visible_children = 0;

        self.model
            .children
            .push(ModelEntry::new("Home", "home", ICON_HOME, SVG_HOME));

        if self.has_medialib {
            let mut video_entry =
                ModelEntry::new("Video", "video", ICON_TOPBAR_VIDEO, SVG_VIDEO);
            video_entry.children.push(ModelEntry::new("All", "all", "", ""));
            video_entry
                .children
                .push(ModelEntry::new("Playlists", "playlists", "", ""));
            self.model.children.push(video_entry);

            let mut music_entry =
                ModelEntry::new("Music", "music", ICON_TOPBAR_MUSIC, SVG_MUSIC);
            music_entry
                .children
                .push(ModelEntry::new("Artists", "artists", "", ""));
            music_entry
                .children
                .push(ModelEntry::new("Albums", "albums", "", ""));
            music_entry
                .children
                .push(ModelEntry::new("Tracks", "tracks", "", ""));
            music_entry
                .children
                .push(ModelEntry::new("Genres", "genres", "", ""));
            music_entry
                .children
                .push(ModelEntry::new("Playlists", "playlists", "", ""));
            self.model.children.push(music_entry);
        }

        self.model.children.push(ModelEntry::new(
            "Browse",
            "network",
            ICON_TOPBAR_NETWORK,
            SVG_NETWORK,
        ));

        let mut discover_entry =
            ModelEntry::new("Discover", "discover", ICON_TOPBAR_DISCOVER, SVG_DISCOVER);
        discover_entry
            .children
            .push(ModelEntry::new("Services", "services", "", ""));
        discover_entry
            .children
            .push(ModelEntry::new("URL", "url", "", ""));
        self.model.children.push(discover_entry);

        self.model.visible_children = self.model.children.len();
    }

    /// Expands or collapses the item at flattened row `new_expanded_index`
    /// (`NavigationModelPrivate::setExpanded`).
    pub fn set_expanded(&mut self, new_expanded_index: usize, expanded: bool) -> bool {
        let mut old_expanded_path = Vec::new();
        if let Some(exp) = self.model.expanded_index {
            self.model.get_index_path(exp, &mut old_expanded_path);
        }

        let mut new_expanded_path = Vec::new();
        if !self
            .model
            .get_index_path(new_expanded_index, &mut new_expanded_path)
        {
            return false;
        }

        // Advertise row changes before mutating, then commit the operation.
        if !expanded {
            if let Some((first, last)) = self.model.get_retract_range(
                &new_expanded_path,
                RetractRangePolicy::RetractSelf,
                0,
            ) {
                self.events
                    .push(ModelChangeEvent::BeginRemoveRows { first, last });
                self.model.retract(&new_expanded_path);
                self.events.push(ModelChangeEvent::EndRemoveRows);
            }

            // `itemIndex` does not change on retraction.
            self.events.push(ModelChangeEvent::DataChanged {
                first: new_expanded_index,
                last: new_expanded_index,
                roles: vec![NavigationRole::Expanded],
            });

            for i in 0..self.row_count() {
                self.events.push(ModelChangeEvent::DataChanged {
                    first: i,
                    last: i,
                    roles: vec![NavigationRole::Children],
                });
            }

            return true;
        }

        if self.model.expanded_index == Some(new_expanded_index) {
            return true;
        }

        let common_prefix_len = old_expanded_path
            .iter()
            .zip(new_expanded_path.iter())
            .take_while(|(a, b)| a == b)
            .count();
        let retract_prefix = &old_expanded_path[..common_prefix_len];

        if let Some((first, last)) = self.model.get_retract_range(
            retract_prefix,
            RetractRangePolicy::RetractChildren,
            0,
        ) {
            self.events
                .push(ModelChangeEvent::BeginRemoveRows { first, last });
            self.model.retract(retract_prefix);
            self.events.push(ModelChangeEvent::EndRemoveRows);
        }

        if let Some((first, last)) = self.model.get_expand_index_range(&new_expanded_path, 0) {
            self.events
                .push(ModelChangeEvent::BeginInsertRows { first, last });
            self.model.expand(&new_expanded_path);
            self.events.push(ModelChangeEvent::EndInsertRows);
        }

        // Compute current item's new flattened row position.
        let mut item_index_row: usize = 0;
        for &i in &new_expanded_path {
            item_index_row += i + 1;
        }
        let item_index_row = item_index_row.saturating_sub(1);

        self.events.push(ModelChangeEvent::DataChanged {
            first: item_index_row,
            last: item_index_row,
            roles: vec![NavigationRole::Expanded],
        });

        for i in 0..self.row_count() {
            self.events.push(ModelChangeEvent::DataChanged {
                first: i,
                last: i,
                roles: vec![NavigationRole::Children],
            });
        }

        true
    }

    pub fn has_medialib(&self) -> bool {
        self.has_medialib
    }

    pub fn set_has_medialib(&mut self, has_medialib: bool) {
        if self.has_medialib == has_medialib {
            return;
        }
        self.has_medialib = has_medialib;
        self.events
            .push(ModelChangeEvent::HasMedialibChanged(has_medialib));
    }

    /// Returns recorded model change events without clearing them.
    pub fn events(&self) -> &[ModelChangeEvent] {
        &self.events
    }

    /// Drains and returns all recorded model change events.
    pub fn take_events(&mut self) -> Vec<ModelChangeEvent> {
        std::mem::take(&mut self.events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_with_and_without_medialib() {
        let mut model_no_ml = NavigationModel::new();
        model_no_ml.class_begin();
        model_no_ml.component_complete();
        assert_eq!(model_no_ml.row_count(), 3);
        assert_eq!(
            model_no_ml.data(0, NavigationRole::Title),
            NavigationData::Text("Home".to_owned())
        );
        assert_eq!(
            model_no_ml.data(1, NavigationRole::Uri),
            NavigationData::Uri(vec!["network".to_owned()])
        );
        assert_eq!(
            model_no_ml.data(2, NavigationRole::Expandable),
            NavigationData::Bool(true)
        );
        assert_eq!(
            model_no_ml.data(0, NavigationRole::Expandable),
            NavigationData::Bool(false)
        );

        let mut model_ml = NavigationModel::new();
        model_ml.set_has_medialib(true);
        assert_eq!(
            model_ml.take_events(),
            vec![ModelChangeEvent::HasMedialibChanged(true)]
        );
        model_ml.set_has_medialib(true);
        assert!(model_ml.take_events().is_empty());

        model_ml.component_complete();
        assert_eq!(model_ml.row_count(), 5);
        assert_eq!(
            model_ml.data(1, NavigationRole::Title),
            NavigationData::Text("Video".to_owned())
        );
        assert_eq!(
            model_ml.data(2, NavigationRole::Title),
            NavigationData::Text("Music".to_owned())
        );
    }

    #[test]
    fn expand_switch_and_retract_rows_and_events() {
        let mut model = NavigationModel::new();
        model.set_has_medialib(true);
        model.component_complete();
        let _ = model.take_events();

        // Expand Video (row 1): inserts 2 children at rows 2..=3.
        assert!(model.set_data(1, true, NavigationRole::Expanded));
        assert_eq!(model.row_count(), 7);
        assert_eq!(
            model.data(1, NavigationRole::Expanded),
            NavigationData::Bool(true)
        );
        assert_eq!(
            model.data(2, NavigationRole::Uri),
            NavigationData::Uri(vec!["video".to_owned(), "all".to_owned()])
        );
        assert_eq!(
            model.data(2, NavigationRole::Depth),
            NavigationData::Depth(1)
        );
        assert_eq!(
            model.data(4, NavigationRole::Title),
            NavigationData::Text("Music".to_owned())
        );

        let events = model.take_events();
        assert!(events.contains(&ModelChangeEvent::BeginInsertRows { first: 2, last: 3 }));
        assert!(events.contains(&ModelChangeEvent::EndInsertRows));

        // Expand Discover (currently at flattened row 6): retracts Video (2..=3),
        // leaving Home(0), Video(1), Music(2), Browse(3), Discover(4), then inserts
        // Discover children at rows 5..=6.
        assert!(model.set_data(6, true, NavigationRole::Expanded));
        assert_eq!(model.row_count(), 7);
        assert_eq!(
            model.data(1, NavigationRole::Expanded),
            NavigationData::Bool(false)
        );
        assert_eq!(
            model.data(3, NavigationRole::Title),
            NavigationData::Text("Browse".to_owned())
        );
        assert_eq!(
            model.data(4, NavigationRole::Expanded),
            NavigationData::Bool(true)
        );
        assert_eq!(
            model.data(5, NavigationRole::Uri),
            NavigationData::Uri(vec!["discover".to_owned(), "services".to_owned()])
        );
        assert_eq!(
            model.data(6, NavigationRole::Uri),
            NavigationData::Uri(vec!["discover".to_owned(), "url".to_owned()])
        );

        let switch_events = model.take_events();
        assert!(switch_events.contains(&ModelChangeEvent::BeginRemoveRows { first: 2, last: 3 }));
        assert!(switch_events.contains(&ModelChangeEvent::BeginInsertRows { first: 5, last: 6 }));

        // Collapse Discover (row 4).
        assert!(model.set_data(4, false, NavigationRole::Expanded));
        assert_eq!(model.row_count(), 5);
        assert_eq!(
            model.data(4, NavigationRole::Expanded),
            NavigationData::Bool(false)
        );
        let retract_events = model.take_events();
        assert!(retract_events.contains(&ModelChangeEvent::BeginRemoveRows { first: 5, last: 6 }));
    }

    #[test]
    fn children_role_and_bounds_handling() {
        let mut model = NavigationModel::new();
        model.set_has_medialib(true);
        model.component_complete();

        let roles = model.role_names();
        assert_eq!(roles.get(&(NavigationRole::Icon as i32)), Some(&"icon_alias"));
        assert_eq!(roles.get(&(NavigationRole::Children as i32)), Some(&"children"));

        match model.data(2, NavigationRole::Children) {
            NavigationData::Children(items) => {
                assert_eq!(items.len(), 5);
                assert_eq!(items[0].name(), "Artists");
                assert_eq!(items[0].uri(), &["music".to_owned(), "artists".to_owned()]);
                assert_eq!(items[4].name(), "Playlists");
                assert_eq!(items[4].uri(), &["music".to_owned(), "playlists".to_owned()]);
            }
            other => panic!("expected Children variant, got {other:?}"),
        }

        // Invalid rows / non-writable roles fail safely.
        assert_eq!(model.data(-1, NavigationRole::Title), NavigationData::None);
        assert_eq!(model.data(99, NavigationRole::Title), NavigationData::None);
        assert_eq!(model.data_by_role_id(0, 9999), NavigationData::None);
        assert!(!model.set_data(-1, true, NavigationRole::Expanded));
        assert!(!model.set_data(1, true, NavigationRole::Title));
        assert!(!model.set_data(99, true, NavigationRole::Expanded));
    }
}
