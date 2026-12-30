//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/test_navigation_model.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/tests/test_navigation_model.cpp` (and its tested model
//!   `modules/gui/qt/maininterface/navigationmodel.{hpp,cpp}`)
//! - Copyright (C) 2020-2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later
//!
//! This module ports `TestVLCNavigationModel` along with a self-contained pure-Rust
//! representation of `NavigationModel` and row-insertion/removal signal spies so the
//! hierarchical navigation state machine, role queries, URI/depth resolution, and
//! expand/retract edge cases can be verified deterministically without Qt.

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Node expansion visual/structural state used by `TestVlcNavigationModel::compare_row`.
///
/// Bit 1 (`0b10`) encodes `expandable` and bit 0 (`0b01`) encodes `expanded`,
/// matching upstream `TestVLCNavigationModel::NodeState`:
/// - `Leaf = 0` (`expandable = false`, `expanded = false`)
/// - `Closed = 2` (`expandable = true`, `expanded = false`)
/// - `Opened = 3` (`expandable = true`, `expanded = true`)
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum NodeState {
    Leaf = 0,
    Closed = 2,
    Opened = 3,
}

impl NodeState {
    /// Returns `true` when the node has children and can be expanded (`!!(state & 2)`).
    pub const fn is_expandable(self) -> bool {
        (self as u8 & 2) != 0
    }

    /// Returns `true` when the node is currently expanded (`!!(state & 1)`).
    pub const fn is_expanded(self) -> bool {
        (self as u8 & 1) != 0
    }

    /// Derives a `NodeState` from `(expandable, expanded)` booleans.
    pub const fn from_flags(expandable: bool, expanded: bool) -> Option<Self> {
        match (expandable, expanded) {
            (false, false) => Some(Self::Leaf),
            (true, false) => Some(Self::Closed),
            (true, true) => Some(Self::Opened),
            (false, true) => None,
        }
    }
}

/// Data roles exposed by `NavigationModel`, mirroring `NavigationModel::Roles`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NavigationRole {
    Title,
    Uri,
    Depth,
    Icon,
    IconSvg,
    Expandable,
    Expanded,
    Children,
}

/// Child item descriptor returned by `NavigationRole::Children` (`NavigationModelItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NavigationModelItem {
    pub name: String,
    pub icon: String,
    pub icon_svg: String,
    pub uri: Vec<String>,
}

/// Typed value returned by `NavigationModel::data`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NavigationData {
    Text(String),
    Uri(Vec<String>),
    Depth(usize),
    Bool(bool),
    Children(Vec<NavigationModelItem>),
}

/// Recorded `(first, last)` row-range notification emitted by `NavigationModel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RowRangeEvent {
    pub first: usize,
    pub last: usize,
}

/// Signal spy capturing `rowsAboutToBeInserted` or `rowsAboutToBeRemoved` ranges.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct RowSignalSpy {
    events: Vec<RowRangeEvent>,
}

impl RowSignalSpy {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    pub fn push(&mut self, first: usize, last: usize) {
        self.events.push(RowRangeEvent { first, last });
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn take_first(&mut self) -> Option<RowRangeEvent> {
        if self.events.is_empty() {
            None
        } else {
            Some(self.events.remove(0))
        }
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum RetractRangePolicy {
    RetractSelf,
    RetractChildren,
}

/// Hierarchical entry inside `NavigationModel` (`ModelEntry`).
#[derive(Debug, Clone)]
struct ModelEntry {
    name: String,
    urinode: String,
    icon: String,
    icon_svg: String,
    children: Vec<ModelEntry>,
    visible_children: usize,
    expanded_index: Option<usize>,
}

impl ModelEntry {
    fn new(name: &str, urinode: &str, icon: &str, icon_svg: &str) -> Self {
        Self {
            name: name.to_string(),
            urinode: urinode.to_string(),
            icon: icon.to_string(),
            icon_svg: icon_svg.to_string(),
            children: Vec::new(),
            visible_children: 0,
            expanded_index: None,
        }
    }

    fn get_index_path(&self, index: usize, out: &mut Vec<usize>) -> bool {
        if index >= self.visible_children {
            return false;
        }

        match self.expanded_index {
            None => {
                debug_assert!(index <= self.children.len());
                out.push(index);
                true
            }
            Some(exp) => {
                if index <= exp {
                    out.push(index);
                    true
                } else {
                    let children_gap = self.children[exp].visible_children;
                    if index <= exp + children_gap {
                        out.push(exp);
                        self.children[exp].get_index_path(index - (exp + 1), out)
                    } else {
                        out.push(index - children_gap);
                        true
                    }
                }
            }
        }
    }

    fn get_expand_index_range(&self, path: &[usize], index: usize) -> Option<(usize, usize)> {
        if path.is_empty() {
            if self.visible_children != 0 || self.children.is_empty() {
                return None;
            }
            return Some((index + 1, index + self.children.len()));
        }

        let child_index = path[0];
        if self.expanded_index.is_none() || self.expanded_index == Some(child_index) {
            self.children[child_index].get_expand_index_range(&path[1..], index + child_index)
        } else {
            None
        }
    }

    fn expand(&mut self, path: &[usize]) {
        if path.is_empty() {
            self.visible_children = self.children.len();
        } else {
            let new_expanded_index = path[0];
            self.children[new_expanded_index].expand(&path[1..]);
            self.expanded_index = Some(new_expanded_index);
            self.visible_children =
                self.children[new_expanded_index].visible_children + self.children.len();
        }
    }

    fn get_retract_range(
        &self,
        path: &[usize],
        policy: RetractRangePolicy,
        index: usize,
    ) -> Option<(usize, usize)> {
        if path.is_empty() {
            match policy {
                RetractRangePolicy::RetractChildren => {
                    let exp = self.expanded_index?;
                    let vis = self.children[exp].visible_children;
                    if vis == 0 {
                        None
                    } else {
                        Some((index + exp + 1, index + exp + vis))
                    }
                }
                RetractRangePolicy::RetractSelf => {
                    if self.visible_children == 0 {
                        None
                    } else {
                        Some((index + 1, index + self.visible_children))
                    }
                }
            }
        } else {
            let child_index = path[0];
            if self.expanded_index != Some(child_index) {
                return None;
            }
            self.children[child_index].get_retract_range(&path[1..], policy, index + child_index)
        }
    }

    fn retract_all(&mut self) {
        for child in &mut self.children {
            child.retract_all();
        }
        self.expanded_index = None;
        self.visible_children = 0;
    }

    fn retract(&mut self, path: &[usize]) {
        if path.len() <= 1 {
            let Some(exp) = self.expanded_index else {
                return;
            };
            self.children[exp].retract_all();
            self.expanded_index = None;
            self.visible_children = self.children.len();
        } else {
            let index = path[0];
            self.children[index].retract(&path[1..]);
            self.visible_children = self.children[index].visible_children + self.children.len();
        }
    }

    fn entry_at(&self, path: &[usize]) -> &ModelEntry {
        let mut cur = self;
        for &idx in path {
            cur = &cur.children[idx];
        }
        cur
    }

    fn collect_uri(&self, path: &[usize], out: &mut Vec<String>) {
        out.push(self.urinode.clone());
        if let Some((&first, rest)) = path.split_first() {
            self.children[first].collect_uri(rest, out);
        }
    }
}

/// Pure-Rust port of VLC Qt's `NavigationModel`.
#[derive(Debug, Clone)]
pub struct NavigationModel {
    root: ModelEntry,
    has_medialib: bool,
    initialized: bool,
    pub inserted_spy: RowSignalSpy,
    pub removed_spy: RowSignalSpy,
}

impl Default for NavigationModel {
    fn default() -> Self {
        Self::new()
    }
}

impl NavigationModel {
    /// Constructs an uninitialized `NavigationModel` (matching `QAbstractListModel` + `QQmlParserStatus`).
    pub fn new() -> Self {
        Self {
            root: ModelEntry::new("MC", "mc", "", ""),
            has_medialib: false,
            initialized: false,
            inserted_spy: RowSignalSpy::new(),
            removed_spy: RowSignalSpy::new(),
        }
    }

    /// Mirrors `QQmlParserStatus::classBegin()`.
    pub fn class_begin(&mut self) {}

    /// Mirrors `NavigationModel::setHasMedialib(bool)`.
    pub fn set_has_medialib(&mut self, has_medialib: bool) {
        self.has_medialib = has_medialib;
    }

    /// Mirrors `NavigationModel::hasMedialib() const`.
    pub fn has_medialib(&self) -> bool {
        self.has_medialib
    }

    /// Returns `true` after `component_complete` has populated the root model entries.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Mirrors `QQmlParserStatus::componentComplete()`, populating the root entries.
    pub fn component_complete(&mut self) {
        self.root = ModelEntry::new("MC", "mc", "", "");

        self.root.children.push(ModelEntry::new(
            "Home",
            "home",
            "home",
            ":/icons/ic_fluent_home.svg",
        ));

        if self.has_medialib {
            let mut video = ModelEntry::new(
                "Video",
                "video",
                "topbar_video",
                ":/icons/ic_fluent_filmstrip.svg",
            );
            video.children.push(ModelEntry::new("All", "all", "", ""));
            video
                .children
                .push(ModelEntry::new("Playlists", "playlists", "", ""));
            self.root.children.push(video);

            let mut music = ModelEntry::new(
                "Music",
                "music",
                "topbar_music",
                ":/icons/ic_fluent_music_note_2.svg",
            );
            music
                .children
                .push(ModelEntry::new("Artists", "artists", "", ""));
            music
                .children
                .push(ModelEntry::new("Albums", "albums", "", ""));
            music
                .children
                .push(ModelEntry::new("Tracks", "tracks", "", ""));
            music
                .children
                .push(ModelEntry::new("Genres", "genres", "", ""));
            music
                .children
                .push(ModelEntry::new("Playlists", "playlists", "", ""));
            self.root.children.push(music);
        }

        self.root.children.push(ModelEntry::new(
            "Browse",
            "network",
            "topbar_network",
            ":/icons/ic_fluent_wifi_1.svg",
        ));

        let mut discover = ModelEntry::new(
            "Discover",
            "discover",
            "topbar_discover",
            ":/icons/ic_fluent_globe.svg",
        );
        discover
            .children
            .push(ModelEntry::new("Services", "services", "", ""));
        discover
            .children
            .push(ModelEntry::new("URL", "url", "", ""));
        self.root.children.push(discover);

        self.root.visible_children = self.root.children.len();
        self.initialized = true;
    }

    /// Mirrors `NavigationModel::rowCount()`.
    pub fn row_count(&self) -> usize {
        self.root.visible_children
    }

    /// Mirrors `NavigationModel::data(index, role)`.
    pub fn data(&self, row: usize, role: NavigationRole) -> Option<NavigationData> {
        let mut path = Vec::new();
        if !self.root.get_index_path(row, &mut path) {
            return None;
        }

        let entry = self.root.entry_at(&path);
        match role {
            NavigationRole::Title => Some(NavigationData::Text(entry.name.clone())),
            NavigationRole::Uri => {
                let mut uri = Vec::new();
                self.root.collect_uri(&path, &mut uri);
                if !uri.is_empty() {
                    uri.remove(0);
                }
                Some(NavigationData::Uri(uri))
            }
            NavigationRole::Depth => Some(NavigationData::Depth(path.len().saturating_sub(1))),
            NavigationRole::Icon => Some(NavigationData::Text(entry.icon.clone())),
            NavigationRole::IconSvg => Some(NavigationData::Text(entry.icon_svg.clone())),
            NavigationRole::Expandable => Some(NavigationData::Bool(!entry.children.is_empty())),
            NavigationRole::Expanded => Some(NavigationData::Bool(entry.visible_children != 0)),
            NavigationRole::Children => {
                let mut base_uri = Vec::new();
                self.root.collect_uri(&path, &mut base_uri);
                if !base_uri.is_empty() {
                    base_uri.remove(0);
                }
                let items = entry
                    .children
                    .iter()
                    .map(|child| {
                        let mut child_uri = base_uri.clone();
                        child_uri.push(child.urinode.clone());
                        NavigationModelItem {
                            name: child.name.clone(),
                            icon: child.icon.clone(),
                            icon_svg: child.icon_svg.clone(),
                            uri: child_uri,
                        }
                    })
                    .collect();
                Some(NavigationData::Children(items))
            }
        }
    }

    /// Mirrors `NavigationModel::setData(index, value, NavigationModel::EXPANDED)`.
    pub fn set_expanded(&mut self, row: usize, expanded: bool) -> bool {
        let mut old_expanded_path = Vec::new();
        if let Some(exp) = self.root.expanded_index {
            self.root.get_index_path(exp, &mut old_expanded_path);
        }

        let mut new_expanded_path = Vec::new();
        if !self.root.get_index_path(row, &mut new_expanded_path) {
            return false;
        }

        if !expanded {
            if let Some((first, last)) = self.root.get_retract_range(
                &new_expanded_path,
                RetractRangePolicy::RetractSelf,
                0,
            ) {
                self.removed_spy.push(first, last);
                self.root.retract(&new_expanded_path);
            }
            return true;
        }

        if self.root.expanded_index == Some(row) {
            return true;
        }

        let common_len = old_expanded_path
            .iter()
            .zip(new_expanded_path.iter())
            .take_while(|(a, b)| a == b)
            .count();

        let retract_prefix = &old_expanded_path[..common_len];
        if let Some((first, last)) =
            self.root
                .get_retract_range(retract_prefix, RetractRangePolicy::RetractChildren, 0)
        {
            self.removed_spy.push(first, last);
            self.root.retract(retract_prefix);
        }

        if let Some((first, last)) = self.root.get_expand_index_range(&new_expanded_path, 0) {
            self.inserted_spy.push(first, last);
            self.root.expand(&new_expanded_path);
        } else {
            self.root.expand(&new_expanded_path);
        }

        true
    }
}

/// Test harness mirroring `TestVLCNavigationModel` from
/// `modules/gui/qt/tests/test_navigation_model.cpp`.
#[derive(Debug, Default)]
pub struct TestVlcNavigationModel {
    pub model: NavigationModel,
}

impl fmt::Display for NodeState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Leaf => write!(f, "Leaf"),
            Self::Closed => write!(f, "Closed"),
            Self::Opened => write!(f, "Opened"),
        }
    }
}

impl TestVlcNavigationModel {
    pub fn new() -> Self {
        Self {
            model: NavigationModel::new(),
        }
    }

    /// Mirrors `TestVLCNavigationModel::initWithMedialib(bool)`.
    pub fn init_with_medialib(&mut self, has_medialib: bool) {
        self.model = NavigationModel::new();
        self.model.class_begin();
        self.model.set_has_medialib(has_medialib);
        self.model.component_complete();
    }

    /// Mirrors `COMPARE_ROW(row, title, state)`.
    pub fn compare_row(&self, row: usize, expected_title: &str, state: NodeState) -> VlcResult<()> {
        let title = self
            .model
            .data(row, NavigationRole::Title)
            .ok_or_else(|| VlcError::NotFound(format!("missing title at row {row}")))?;
        if title != NavigationData::Text(expected_title.to_string()) {
            return Err(VlcError::InvalidArg(format!(
                "row {row} title mismatch: expected {expected_title:?}, got {title:?}"
            )));
        }

        let expandable = self
            .model
            .data(row, NavigationRole::Expandable)
            .ok_or_else(|| VlcError::NotFound(format!("missing expandable at row {row}")))?;
        if expandable != NavigationData::Bool(state.is_expandable()) {
            return Err(VlcError::InvalidArg(format!(
                "row {row} expandable mismatch for {state}: got {expandable:?}"
            )));
        }

        let expanded = self
            .model
            .data(row, NavigationRole::Expanded)
            .ok_or_else(|| VlcError::NotFound(format!("missing expanded at row {row}")))?;
        if expanded != NavigationData::Bool(state.is_expanded()) {
            return Err(VlcError::InvalidArg(format!(
                "row {row} expanded mismatch for {state}: got {expanded:?}"
            )));
        }

        Ok(())
    }

    /// Mirrors `VERIFY_INSERTED(first, last)`.
    pub fn verify_inserted(&mut self, first: usize, last: usize) -> VlcResult<()> {
        if self.model.inserted_spy.len() != 1 {
            return Err(VlcError::Generic(format!(
                "expected 1 insertion event, got {}",
                self.model.inserted_spy.len()
            )));
        }
        let ev = self
            .model
            .inserted_spy
            .take_first()
            .ok_or_else(|| VlcError::Generic("missing inserted event".to_string()))?;
        if ev.first != first || ev.last != last {
            return Err(VlcError::InvalidArg(format!(
                "inserted range mismatch: expected ({first}, {last}), got ({}, {})",
                ev.first, ev.last
            )));
        }
        Ok(())
    }

    /// Mirrors `VERIFY_NOT_INSERTED`.
    pub fn verify_not_inserted(&self) -> VlcResult<()> {
        if !self.model.inserted_spy.is_empty() {
            return Err(VlcError::Generic(format!(
                "expected no insertion events, got {}",
                self.model.inserted_spy.len()
            )));
        }
        Ok(())
    }

    /// Mirrors `VERIFY_REMOVED(first, last)`.
    pub fn verify_removed(&mut self, first: usize, last: usize) -> VlcResult<()> {
        if self.model.removed_spy.len() != 1 {
            return Err(VlcError::Generic(format!(
                "expected 1 removal event, got {}",
                self.model.removed_spy.len()
            )));
        }
        let ev = self
            .model
            .removed_spy
            .take_first()
            .ok_or_else(|| VlcError::Generic("missing removed event".to_string()))?;
        if ev.first != first || ev.last != last {
            return Err(VlcError::InvalidArg(format!(
                "removed range mismatch: expected ({first}, {last}), got ({}, {})",
                ev.first, ev.last
            )));
        }
        Ok(())
    }

    /// Mirrors `VERIFY_NOT_REMOVED`.
    pub fn verify_not_removed(&self) -> VlcResult<()> {
        if !self.model.removed_spy.is_empty() {
            return Err(VlcError::Generic(format!(
                "expected no removal events, got {}",
                self.model.removed_spy.len()
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_rows(harness: &TestVlcNavigationModel, expected: &[(&str, NodeState)]) {
        assert_eq!(harness.model.row_count(), expected.len());
        for (idx, &(title, state)) in expected.iter().enumerate() {
            harness
                .compare_row(idx, title, state)
                .expect("row state must match upstream expectation");
        }
    }

    #[test]
    fn test_initial_values_and_oob() {
        let mut h = TestVlcNavigationModel::new();

        // testInitialValues
        h.init_with_medialib(true);
        assert_rows(
            &h,
            &[
                ("Home", NodeState::Leaf),
                ("Video", NodeState::Closed),
                ("Music", NodeState::Closed),
                ("Browse", NodeState::Leaf),
                ("Discover", NodeState::Closed),
            ],
        );

        // testInitialValuesNoML
        h.init_with_medialib(false);
        assert_rows(
            &h,
            &[
                ("Home", NodeState::Leaf),
                ("Browse", NodeState::Leaf),
                ("Discover", NodeState::Closed),
            ],
        );

        // testExpandExpandedOOB
        h.init_with_medialib(true);
        assert!(!h.model.set_expanded(5, true));
        assert!(!h.model.set_expanded(5, false));

        // testExpandOOB
        assert!(h.model.set_expanded(1, true));
        assert_eq!(h.model.row_count(), 7);
        assert!(!h.model.set_expanded(7, true));
        assert!(!h.model.set_expanded(7, false));
    }

    #[test]
    fn test_expand_video_and_uri() {
        let mut h = TestVlcNavigationModel::new();

        // testExpandVideo
        h.init_with_medialib(true);
        assert!(h.model.set_expanded(1, true));
        h.verify_inserted(2, 3).unwrap();
        h.verify_not_removed().unwrap();
        assert_rows(
            &h,
            &[
                ("Home", NodeState::Leaf),
                ("Video", NodeState::Opened),
                ("All", NodeState::Leaf),
                ("Playlists", NodeState::Leaf),
                ("Music", NodeState::Closed),
                ("Browse", NodeState::Leaf),
                ("Discover", NodeState::Closed),
            ],
        );

        // testURI
        assert_eq!(
            h.model.data(0, NavigationRole::Uri),
            Some(NavigationData::Uri(vec!["home".to_string()]))
        );
        assert_eq!(
            h.model.data(0, NavigationRole::Depth),
            Some(NavigationData::Depth(0))
        );
        assert_eq!(
            h.model.data(2, NavigationRole::Uri),
            Some(NavigationData::Uri(vec![
                "video".to_string(),
                "all".to_string(),
            ]))
        );
        assert_eq!(
            h.model.data(2, NavigationRole::Depth),
            Some(NavigationData::Depth(1))
        );
        assert_eq!(
            h.model.data(4, NavigationRole::Uri),
            Some(NavigationData::Uri(vec!["music".to_string()]))
        );
    }

    #[test]
    fn test_expand_music_twice_and_browse_leaf() {
        let mut h = TestVlcNavigationModel::new();

        // testExpandMusic + testExpandMusicTwice
        h.init_with_medialib(true);
        assert!(h.model.set_expanded(2, true));
        h.verify_inserted(3, 7).unwrap();
        h.verify_not_removed().unwrap();
        let expected_music = [
            ("Home", NodeState::Leaf),
            ("Video", NodeState::Closed),
            ("Music", NodeState::Opened),
            ("Artists", NodeState::Leaf),
            ("Albums", NodeState::Leaf),
            ("Tracks", NodeState::Leaf),
            ("Genres", NodeState::Leaf),
            ("Playlists", NodeState::Leaf),
            ("Browse", NodeState::Leaf),
            ("Discover", NodeState::Closed),
        ];
        assert_rows(&h, &expected_music);

        // Expanding Music a second time is a no-op with no signals.
        assert!(h.model.set_expanded(2, true));
        h.verify_not_inserted().unwrap();
        h.verify_not_removed().unwrap();
        assert_rows(&h, &expected_music);

        // testExpandBrowse / testRetractBrowse
        h.init_with_medialib(true);
        assert!(h.model.set_expanded(3, true));
        h.verify_not_inserted().unwrap();
        h.verify_not_removed().unwrap();
        assert!(h.model.set_expanded(3, false));
        h.verify_not_inserted().unwrap();
        h.verify_not_removed().unwrap();
        assert_rows(
            &h,
            &[
                ("Home", NodeState::Leaf),
                ("Video", NodeState::Closed),
                ("Music", NodeState::Closed),
                ("Browse", NodeState::Leaf),
                ("Discover", NodeState::Closed),
            ],
        );
    }

    #[test]
    fn test_retract_and_switch_expanded_sections() {
        let mut h = TestVlcNavigationModel::new();

        // testExpandVideoRetractVideo
        h.init_with_medialib(true);
        assert!(h.model.set_expanded(1, true));
        h.verify_inserted(2, 3).unwrap();
        h.verify_not_removed().unwrap();
        assert!(h.model.set_expanded(1, false));
        h.verify_removed(2, 3).unwrap();
        h.verify_not_inserted().unwrap();
        assert_eq!(h.model.row_count(), 5);

        // testExpandVideoRetractAll (index 8 is OOB)
        h.init_with_medialib(true);
        assert!(h.model.set_expanded(1, true));
        h.verify_inserted(2, 3).unwrap();
        h.verify_not_removed().unwrap();
        assert!(!h.model.set_expanded(8, false));
        h.verify_not_inserted().unwrap();
        h.verify_not_removed().unwrap();
        assert_eq!(h.model.row_count(), 7);

        // testExpandVideoRetractAudio (retracting collapsed Music is a no-op)
        assert!(h.model.set_expanded(4, false));
        h.verify_not_inserted().unwrap();
        h.verify_not_removed().unwrap();
        assert_eq!(h.model.row_count(), 7);

        // testExpandVideoExpandAudio (expanding Music retracts Video and inserts Music children)
        assert!(h.model.set_expanded(4, true));
        h.verify_removed(2, 3).unwrap();
        h.verify_inserted(3, 7).unwrap();
        assert_rows(
            &h,
            &[
                ("Home", NodeState::Leaf),
                ("Video", NodeState::Closed),
                ("Music", NodeState::Opened),
                ("Artists", NodeState::Leaf),
                ("Albums", NodeState::Leaf),
                ("Tracks", NodeState::Leaf),
                ("Genres", NodeState::Leaf),
                ("Playlists", NodeState::Leaf),
                ("Browse", NodeState::Leaf),
                ("Discover", NodeState::Closed),
            ],
        );

        // testExpandVideoExpandHome (expanding leaf Home retracts currently expanded Video)
        h.init_with_medialib(true);
        assert!(h.model.set_expanded(1, true));
        h.verify_inserted(2, 3).unwrap();
        h.verify_not_removed().unwrap();
        assert!(h.model.set_expanded(0, true));
        h.verify_not_inserted().unwrap();
        h.verify_removed(2, 3).unwrap();
        assert_rows(
            &h,
            &[
                ("Home", NodeState::Leaf),
                ("Video", NodeState::Closed),
                ("Music", NodeState::Closed),
                ("Browse", NodeState::Leaf),
                ("Discover", NodeState::Closed),
            ],
        );
    }
}
