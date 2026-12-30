//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/media-source/VLCMediaSourceDataSource.m`.
//!
//! Copyright (C) 2019-2026 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Notification posted when the displayed node's data in `VlcMediaSourceDataSource` changes.
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED: &str =
    "VLCMediaSourceDataSourceNodeChanged";
/// Notification posted when loading/preparsing starts for the displayed media-source node.
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED: &str =
    "VLCMediaSourceDataSourceLoadingStarted";
/// Notification posted when loading/preparsing ends for the displayed media-source node.
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_ENDED: &str =
    "VLCMediaSourceDataSourceLoadingEnded";

/// Media-source notification names observed by `VlcMediaSourceDataSource`.
pub const VLC_MEDIA_SOURCE_CHILDREN_RESET: &str = "VLCMediaSourceChildrenReset";
pub const VLC_MEDIA_SOURCE_CHILDREN_ADDED: &str = "VLCMediaSourceChildrenAdded";
pub const VLC_MEDIA_SOURCE_CHILDREN_REMOVED: &str = "VLCMediaSourceChildrenRemoved";
pub const VLC_MEDIA_SOURCE_PREPARSING_STARTED: &str = "VLCMediaSourcePreparsingStarted";
pub const VLC_MEDIA_SOURCE_PREPARSING_ENDED: &str = "VLCMediaSourcePreparsingEnded";

/// Notification userInfo keys.
pub const VLC_MEDIA_SOURCE_CHILDREN_PARENT_INPUT_ITEM_KEY: &str =
    "VLCMediaSourceChildrenParentInputItemKey";
pub const VLC_MEDIA_SOURCE_PREPARSE_INPUT_ITEM_KEY: &str =
    "VLCMediaSourcePreparseInputItemKey";
pub const VLC_MEDIA_SOURCE_PREPARSE_STATUS_KEY: &str =
    "VLCMediaSourcePreparseStatusKey";

/// Table column identifiers used in the media-source browse table view.
pub const VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER: &str =
    "VLCMediaSourceTableNameColumn";
pub const VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER: &str =
    "VLCMediaSourceTableCountColumn";
pub const VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER: &str =
    "VLCMediaSourceTableKindColumn";
pub const VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER: &str =
    "VLCMediaSourceTableTagsColumn";

/// Sort descriptor keys used in the media-source browse table view.
pub const VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY: &str = "name";
pub const VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY: &str = "childCount";
pub const VLC_MEDIA_SOURCE_TABLE_KIND_SORT_DESCRIPTOR_KEY: &str = "kind";
pub const VLC_MEDIA_SOURCE_TABLE_TAGS_SORT_DESCRIPTOR_KEY: &str = "tags";

/// Cell / item view identifiers.
pub const VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableCellViewIdentifier";
pub const BASIC_TABLE_CELL_VIEW_IDENTIFIER: &str = "BasicTableCellViewIdentifier";
pub const VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCMediaSourceCollectionViewItemIdentifier";

/// Pasteboard type constant mirroring `NSFilenamesPboardType`.
pub const NS_FILENAMES_PBOARD_TYPE: &str = "NSFilenamesPboardType";

/// Default collection item aspect ratio (`VLCLibraryCollectionViewItemAspectRatioDefaultItem`).
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_ASPECT_RATIO_DEFAULT_ITEM: f64 = 1.0;

/// Equivalent of `enum input_item_type_e` used by `VLCInputItem`.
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

impl InputItemType {
    /// Returns true for container types that navigate deeper when activated.
    pub const fn is_browsable_container(self) -> bool {
        matches!(self, Self::Directory | Self::Node | Self::Playlist)
    }

    /// Human-readable description mirroring `VLCInputItem.inputTypeDescription`.
    pub const fn default_description(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::File => "File",
            Self::Directory => "Folder",
            Self::Disc => "Disc",
            Self::Card => "Card",
            Self::Stream => "Stream",
            Self::Playlist => "Playlist",
            Self::Node => "Node",
        }
    }
}

/// Non-zero opaque identifier for an underlying `input_item_t` pointer/handle.
/// Mirrors `inputItemIdentifier(VLCInputItem *)` returning `NSValue` or `nil`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct InputItemIdentifier(pub u64);

impl InputItemIdentifier {
    /// Returns `None` if `raw_id == 0` (mirroring `vlcInputItem == NULL`).
    pub const fn from_raw(raw_id: u64) -> Option<Self> {
        if raw_id == 0 {
            None
        } else {
            Some(Self(raw_id))
        }
    }
}

/// Pure-Rust representation of `VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    /// Underlying `input_item_t` identifier (`0` represents `NULL`).
    pub raw_id: u64,
    pub mrl: String,
    pub name: String,
    pub input_type: InputItemType,
    pub input_type_description: String,
    pub finder_tags: Vec<String>,
    pub duration: VlcTick,
}

impl VlcInputItem {
    pub fn new(raw_id: u64, name: impl Into<String>, input_type: InputItemType) -> Self {
        Self {
            raw_id,
            mrl: String::new(),
            name: name.into(),
            input_type,
            input_type_description: input_type.default_description().to_owned(),
            finder_tags: Vec::new(),
            duration: VLC_TICK_INVALID,
        }
    }

    pub fn with_mrl(mut self, mrl: impl Into<String>) -> Self {
        self.mrl = mrl.into();
        self
    }

    pub fn with_tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.finder_tags = tags.into_iter().map(Into::into).collect();
        self
    }

    /// Mirrors `static NSValue *inputItemIdentifier(VLCInputItem *)`.
    pub const fn identifier(&self) -> Option<InputItemIdentifier> {
        InputItemIdentifier::from_raw(self.raw_id)
    }
}

/// Pure-Rust representation of `VLCInputNode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputNode {
    pub node_id: u64,
    pub input_item: Option<VlcInputItem>,
    pub children: Vec<VlcInputNode>,
    /// Tracks whether the cached children array has been invalidated via `clearChildrenCache`.
    pub children_cache_valid: bool,
}

impl VlcInputNode {
    pub fn new(node_id: u64, input_item: Option<VlcInputItem>) -> Self {
        Self {
            node_id,
            input_item,
            children: Vec::new(),
            children_cache_valid: true,
        }
    }

    pub fn with_children(mut self, children: Vec<VlcInputNode>) -> Self {
        self.children = children;
        self.children_cache_valid = true;
        self
    }

    pub fn number_of_children(&self) -> usize {
        self.children.len()
    }

    pub fn clear_children_cache(&mut self) {
        self.children_cache_valid = false;
    }

    pub fn input_item_identifier(&self) -> Option<InputItemIdentifier> {
        self.input_item.as_ref().and_then(VlcInputItem::identifier)
    }
}

/// Mirrors `VLCMediaSourceNodeChange`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaSourceNodeChange {
    ChildrenUpdated,
    Invalidated,
}

/// Active observation handle mirroring `id<VLCMediaSourceNodeObservation>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NodeObservationHandle {
    pub observation_id: u64,
    pub media_source_id: u64,
    pub node_id: u64,
    pub cancelled: bool,
}

impl NodeObservationHandle {
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }
}

/// IndexPath in a collection view `(section, item)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// 2D size mirroring `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ViewSize {
    pub width: f64,
    pub height: f64,
}

/// Mirrors `NSDragOperation` flags relevant to the media source table view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DragOperation {
    None,
    Copy,
}

/// Mirrors `NSTableViewDropOperation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableViewDropOperation {
    On,
    Above,
}

/// Sort descriptor mirroring `NSSortDescriptor`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SortDescriptor {
    pub key: String,
    pub ascending: bool,
    pub case_insensitive: bool,
}

impl SortDescriptor {
    pub fn new(key: impl Into<String>, ascending: bool) -> Self {
        Self {
            key: key.into(),
            ascending,
            case_insensitive: true,
        }
    }
}

/// Typed sort value extracted for a `VlcInputNode`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SortValue {
    Text(String),
    Int(i64),
}

impl SortValue {
    fn cmp_with(&self, other: &Self, case_insensitive: bool) -> Ordering {
        match (self, other) {
            (Self::Int(a), Self::Int(b)) => a.cmp(b),
            (Self::Text(a), Self::Text(b)) => {
                if case_insensitive {
                    a.to_lowercase()
                        .cmp(&b.to_lowercase())
                        .then_with(|| a.cmp(b))
                } else {
                    a.cmp(b)
                }
            }
            (Self::Int(a), Self::Text(b)) => a.to_string().cmp(b),
            (Self::Text(a), Self::Int(b)) => a.cmp(&b.to_string()),
        }
    }
}

/// Mirrors `VLCMediaSourceTableViewSorting` for sorting `VlcInputNode` rows.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MediaSourceTableViewSorting {
    pub sort_descriptors: Vec<SortDescriptor>,
}

impl MediaSourceTableViewSorting {
    pub fn new(sort_descriptors: Vec<SortDescriptor>) -> Self {
        Self { sort_descriptors }
    }

    pub fn sorts_by_key(&self, sort_descriptor_key: &str) -> bool {
        self.sort_descriptors
            .iter()
            .any(|descriptor| descriptor.key == sort_descriptor_key)
    }

    /// Stable multi-descriptor sort caching per-item key values once per distinct node.
    pub fn sorted_items<F>(&self, items: &[VlcInputNode], mut value_for_item: F) -> Vec<VlcInputNode>
    where
        F: FnMut(&VlcInputNode, &str) -> VlcResult<SortValue>,
    {
        if self.sort_descriptors.is_empty() {
            return items.to_vec();
        }

        let mut cached_values: Vec<HashMap<String, SortValue>> = Vec::with_capacity(items.len());
        for item in items {
            let mut map = HashMap::new();
            for descriptor in &self.sort_descriptors {
                if !map.contains_key(&descriptor.key) {
                    let val = value_for_item(item, &descriptor.key)
                        .unwrap_or_else(|_| SortValue::Text(String::new()));
                    map.insert(descriptor.key.clone(), val);
                }
            }
            cached_values.push(map);
        }

        let mut indices: Vec<usize> = (0..items.len()).collect();
        indices.sort_by(|&left_idx, &right_idx| {
            for descriptor in &self.sort_descriptors {
                let left_val = &cached_values[left_idx][&descriptor.key];
                let right_val = &cached_values[right_idx][&descriptor.key];
                let mut ord = left_val.cmp_with(right_val, descriptor.case_insensitive);
                if !descriptor.ascending {
                    ord = ord.reverse();
                }
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            Ordering::Equal
        });

        indices.into_iter().map(|idx| items[idx].clone()).collect()
    }
}

/// Cell rendering result for `tableView:viewForTableColumn:row:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableCellViewModel {
    LibraryItemCell {
        identifier: &'static str,
        represented_input_item: Option<VlcInputItem>,
        primary_title_hidden: bool,
        secondary_title_hidden: bool,
    },
    BasicTextCell {
        identifier: &'static str,
        text: String,
    },
}

/// Collection view item state mirroring `VLCMediaSourceCollectionViewItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionViewItemModel {
    pub identifier: &'static str,
    pub represented_item: Option<VlcInputItem>,
}

/// Preparse notification payload mirroring `VLCMediaSourcePreparsingStarted` / `Ended`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparseStateNotification {
    pub media_source_id: u64,
    pub input_item: Option<VlcInputItem>,
    pub started: bool,
    /// `None` or `Some(Ok(()))` represents `VLC_SUCCESS`; `Some(Err(_))` represents failure.
    pub status: Option<VlcResult<()>>,
}

/// Children changed notification payload mirroring `VLCMediaSourceChildren*`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildrenChangedNotification {
    pub name: &'static str,
    pub media_source_id: u64,
    pub parent_input_item: Option<VlcInputItem>,
}

/// Async child-count computation request queued on `childCountQueue`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildCountRequest {
    pub media_source_id: u64,
    pub input_node: VlcInputNode,
    pub identifier: InputItemIdentifier,
}

/// Result delivered by `childCountQueue` back onto the main queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChildCountFetchOutcome {
    /// `childCount == nil && error == nil` -> requires preparse within tree.
    NeedsPreparse,
    /// Computed child count successfully.
    Count(usize),
    /// Lookup failed with an error.
    Unavailable(VlcError),
}

/// Side effects emitted by `VlcMediaSourceDataSource` for the host UI / media-source layer.
#[derive(Debug, Clone, PartialEq)]
pub enum DataSourceEffect {
    NotificationPosted {
        name: String,
    },
    CollectionViewReloaded,
    TableViewReloaded,
    TableViewRowColumnReloaded {
        row: usize,
        column_identifier: String,
    },
    TableViewSelectionRestored {
        selected_rows: Vec<usize>,
    },
    TableViewDropTargetUpdated {
        drop_row: isize,
        drop_operation: TableViewDropOperation,
    },
    TableViewConfigured {
        double_action: &'static str,
        dragged_types: Vec<&'static str>,
        local_drag_operation: DragOperation,
        remote_drag_operation: DragOperation,
    },
    ObservationCancelled {
        observation_id: u64,
    },
    ObservationStarted {
        observation_id: u64,
        media_source_id: u64,
        node_id: u64,
    },
    HomeButtonActionTriggered,
    PathControlAppended {
        node_id: u64,
        name: String,
    },
    NavigationStackPushed {
        node_id: u64,
    },
    PreparseRequested {
        media_source_id: u64,
        node_id: u64,
    },
    ChildCountFetchEnqueued(ChildCountRequest),
    PlayQueueAddRequested {
        input_item_id: u64,
        position: isize,
        start_playback: bool,
    },
    CriticalAlert {
        error: VlcError,
    },
    PlayQueueDropHandled {
        filenames: Vec<String>,
        accepted: bool,
    },
}

/// Host media-source capability interface needed when performing node actions.
pub trait MediaSourceDriver {
    fn preparse_input_node_within_tree(
        &mut self,
        media_source_id: u64,
        node: &VlcInputNode,
    ) -> VlcResult<()>;

    fn observe_input_node(
        &mut self,
        media_source_id: u64,
        node: &VlcInputNode,
    ) -> u64;

    fn cancel_observation(&mut self, observation_id: u64);

    fn handle_drag_filenames_as_play_queue_items(&mut self, filenames: &[String]) -> bool;
}

/// Configuration snapshot of the attached UI views and parent data source bindings.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachedViewsState {
    pub data_source_id: u64,
    pub parent_active_child_data_source_id: Option<u64>,
    pub table_view_attached: bool,
    pub table_view_data_source_id: Option<u64>,
    pub table_view_hidden: bool,
    pub table_view_columns: Vec<String>,
    pub table_view_sort_descriptors: Vec<SortDescriptor>,
    pub table_view_selected_rows: Vec<usize>,
    pub collection_view_data_source_id: Option<u64>,
    pub collection_view_hidden: bool,
    pub collection_view_width: f64,
    pub collection_view_item_spacing: f64,
    pub collection_view_section_inset_left: f64,
    pub collection_view_section_inset_right: f64,
    pub collection_view_columns: usize,
}

impl Default for AttachedViewsState {
    fn default() -> Self {
        Self {
            data_source_id: 1,
            parent_active_child_data_source_id: Some(1),
            table_view_attached: true,
            table_view_data_source_id: Some(1),
            table_view_hidden: false,
            table_view_columns: vec![
                VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER.to_owned(),
                VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER.to_owned(),
                VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER.to_owned(),
                VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER.to_owned(),
            ],
            table_view_sort_descriptors: Vec::new(),
            table_view_selected_rows: Vec::new(),
            collection_view_data_source_id: Some(1),
            collection_view_hidden: true,
            collection_view_width: 640.0,
            collection_view_item_spacing: 10.0,
            collection_view_section_inset_left: 20.0,
            collection_view_section_inset_right: 20.0,
            collection_view_columns: 4,
        }
    }
}

/// Pure-Rust port of `VLCMediaSourceDataSource`.
#[derive(Debug, Clone)]
pub struct VlcMediaSourceDataSource {
    pub parent_base_data_source_id: u64,
    pub displayed_media_source_id: u64,
    pub node_to_display: Option<VlcInputNode>,
    pub table_view_nodes: Vec<VlcInputNode>,
    pub ignoring_table_view_selection_changes: bool,
    pub node_observation: Option<NodeObservationHandle>,
    pub preparing_input_item_identifiers: HashSet<InputItemIdentifier>,
    pub prepared_input_item_identifiers: HashSet<InputItemIdentifier>,
    pub unavailable_input_item_identifiers: HashSet<InputItemIdentifier>,
    pub child_counts_by_input_item_identifier: HashMap<InputItemIdentifier, usize>,
    pub child_count_queue_name: &'static str,
    pub views: AttachedViewsState,
    next_observation_id: u64,
    effects: Vec<DataSourceEffect>,
}

impl VlcMediaSourceDataSource {
    /// Mirrors `initWithParentBaseDataSource:`.
    pub fn new(parent_base_data_source_id: u64) -> Self {
        Self {
            parent_base_data_source_id,
            displayed_media_source_id: 0,
            node_to_display: None,
            table_view_nodes: Vec::new(),
            ignoring_table_view_selection_changes: false,
            node_observation: None,
            preparing_input_item_identifiers: HashSet::new(),
            prepared_input_item_identifiers: HashSet::new(),
            unavailable_input_item_identifiers: HashSet::new(),
            child_counts_by_input_item_identifier: HashMap::new(),
            child_count_queue_name: "org.videolan.vlc.media-source-child-count",
            views: AttachedViewsState::default(),
            next_observation_id: 1,
            effects: Vec::new(),
        }
    }

    /// Drains recorded UI/host side effects emitted since the last drain.
    pub fn take_effects(&mut self) -> Vec<DataSourceEffect> {
        std::mem::take(&mut self.effects)
    }

    /// Inspects recorded effects without draining them.
    pub fn effects(&self) -> &[DataSourceEffect] {
        &self.effects
    }

    fn is_active_child_data_source(&self) -> bool {
        self.views.parent_active_child_data_source_id == Some(self.views.data_source_id)
    }

    fn is_table_view_bound(&self) -> bool {
        self.views.table_view_attached
            && self.views.table_view_data_source_id == Some(self.views.data_source_id)
    }

    fn is_collection_view_bound(&self) -> bool {
        self.views.collection_view_data_source_id == Some(self.views.data_source_id)
    }

    /// Mirrors `hasDisplayedItems`.
    pub fn has_displayed_items(&self) -> bool {
        self.node_to_display
            .as_ref()
            .is_some_and(|node| node.number_of_children() > 0)
    }

    /// Mirrors `preparseStateChanged:`.
    pub fn handle_preparse_state_changed(&mut self, notification: &PreparseStateNotification) {
        if notification.media_source_id != self.displayed_media_source_id {
            return;
        }

        let Some(identifier) = notification
            .input_item
            .as_ref()
            .and_then(VlcInputItem::identifier)
        else {
            return;
        };

        if notification.started {
            self.preparing_input_item_identifiers.insert(identifier);
        } else {
            self.preparing_input_item_identifiers.remove(&identifier);
            let succeeded = match &notification.status {
                None => true,
                Some(Ok(())) => true,
                Some(Err(_)) => false,
            };
            if succeeded {
                self.prepared_input_item_identifiers.insert(identifier);
                self.unavailable_input_item_identifiers.remove(&identifier);
            } else {
                self.unavailable_input_item_identifiers.insert(identifier);
                self.prepared_input_item_identifiers.remove(&identifier);
            }
        }

        let displayed_node_identifier = self
            .node_to_display
            .as_ref()
            .and_then(VlcInputNode::input_item_identifier);

        if Some(identifier) != displayed_node_identifier {
            if !notification.started {
                self.reload_count_for_input_item_identifier(identifier);
            }
            return;
        }

        if !notification.started
            && let Some(node) = self.node_to_display.as_mut()
        {
            node.clear_children_cache();
        }

        if !self.is_active_child_data_source() || !self.is_table_view_bound() {
            return;
        }

        if !notification.started {
            self.reload_data();
        }

        let loading_notification = if notification.started {
            VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED
        } else {
            VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_ENDED
        };
        self.effects.push(DataSourceEffect::NotificationPosted {
            name: loading_notification.to_owned(),
        });
    }

    /// Mirrors `knownChildCountForInputNode:`.
    pub fn known_child_count_for_input_node(&self, input_node: &VlcInputNode) -> Option<usize> {
        let input_item = input_node.input_item.as_ref()?;
        if input_item.input_type != InputItemType::Directory {
            return None;
        }

        let identifier = input_item.identifier()?;
        if self.unavailable_input_item_identifiers.contains(&identifier) {
            return None;
        }

        let number_of_children = input_node.number_of_children();
        if number_of_children > 0 || self.prepared_input_item_identifiers.contains(&identifier) {
            return Some(number_of_children);
        }

        self.child_counts_by_input_item_identifier
            .get(&identifier)
            .copied()
    }

    /// Mirrors `reloadCountForInputItemIdentifier:`.
    pub fn reload_count_for_input_item_identifier(&mut self, identifier: InputItemIdentifier) {
        let Some(row) = self
            .table_view_nodes
            .iter()
            .position(|child_node| child_node.input_item_identifier() == Some(identifier))
        else {
            return;
        };

        self.table_view_nodes[row].clear_children_cache();
        if !self.is_table_view_bound() {
            return;
        }

        let sorting =
            MediaSourceTableViewSorting::new(self.views.table_view_sort_descriptors.clone());
        if sorting.sorts_by_key(VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY) {
            self.reload_data();
            return;
        }

        let has_count_column = self
            .views
            .table_view_columns
            .iter()
            .any(|col| col == VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER);
        if self.views.table_view_hidden || !has_count_column {
            return;
        }

        self.effects
            .push(DataSourceEffect::TableViewRowColumnReloaded {
                row,
                column_identifier: VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER.to_owned(),
            });
    }

    /// Mirrors `clearDisplayedNodeChildrenCaches`.
    pub fn clear_displayed_node_children_caches(&mut self) {
        if let Some(node) = self.node_to_display.as_mut() {
            node.clear_children_cache();
            for child_node in &mut node.children {
                child_node.clear_children_cache();
            }
        }
    }

    /// Mirrors `mediaSourceChildrenChanged:`.
    pub fn handle_media_source_children_changed(
        &mut self,
        notification: &ChildrenChangedNotification,
    ) {
        if notification.media_source_id != self.displayed_media_source_id {
            return;
        }

        let displayed_raw_id = self
            .node_to_display
            .as_ref()
            .and_then(|node| node.input_item.as_ref())
            .map(|item| item.raw_id)
            .unwrap_or(0);

        if let Some(changed_parent) = notification.parent_input_item.as_ref()
            && changed_parent.raw_id != displayed_raw_id
        {
            return;
        }

        self.clear_displayed_node_children_caches();
        if !self.is_active_child_data_source() {
            return;
        }
        self.reload_data();
    }

    /// Mirrors `setNodeToDisplay:`.
    pub fn set_node_to_display(&mut self, node_to_display: VlcInputNode) -> VlcResult<()> {
        if self.parent_base_data_source_id == 0 {
            return Err(VlcError::InvalidArg(
                "parentBaseDataSource must be set before setting nodeToDisplay".to_owned(),
            ));
        }

        if let Some(mut old_obs) = self.node_observation.take() {
            old_obs.cancel();
            self.effects.push(DataSourceEffect::ObservationCancelled {
                observation_id: old_obs.observation_id,
            });
        }

        let observation_id = self.next_observation_id;
        self.next_observation_id += 1;
        let obs = NodeObservationHandle {
            observation_id,
            media_source_id: self.displayed_media_source_id,
            node_id: node_to_display.node_id,
            cancelled: false,
        };
        self.effects.push(DataSourceEffect::ObservationStarted {
            observation_id,
            media_source_id: self.displayed_media_source_id,
            node_id: node_to_display.node_id,
        });
        self.node_observation = Some(obs);

        let identifier = node_to_display.input_item_identifier();
        self.node_to_display = Some(node_to_display);

        if !self.views.table_view_attached {
            self.update_table_view_nodes();
        } else {
            self.reload_data();
        }

        let loading_notification = match identifier {
            Some(id) if self.preparing_input_item_identifiers.contains(&id) => {
                VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED
            }
            _ => VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_ENDED,
        };
        self.effects.push(DataSourceEffect::NotificationPosted {
            name: loading_notification.to_owned(),
        });

        Ok(())
    }

    /// Delivers a `VLCMediaSourceNodeChange` callback to the active observation.
    pub fn handle_observed_node_change(
        &mut self,
        observation_id: u64,
        change: MediaSourceNodeChange,
    ) {
        let is_valid_active_observation = self
            .node_observation
            .as_ref()
            .is_some_and(|obs| obs.observation_id == observation_id && !obs.cancelled);
        if !is_valid_active_observation
            || !self.is_active_child_data_source()
            || !self.is_table_view_bound()
        {
            return;
        }

        match change {
            MediaSourceNodeChange::ChildrenUpdated => self.reload_data(),
            MediaSourceNodeChange::Invalidated => {
                self.effects.push(DataSourceEffect::HomeButtonActionTriggered);
            }
        }
    }

    /// Mirrors `setupViews`.
    pub fn setup_views(&mut self) {
        self.update_table_view_nodes();
        self.effects.push(DataSourceEffect::TableViewConfigured {
            double_action: "tableViewAction:",
            dragged_types: vec![NS_FILENAMES_PBOARD_TYPE],
            local_drag_operation: DragOperation::Copy,
            remote_drag_operation: DragOperation::Copy,
        });
    }

    /// Mirrors `inputNodeForIndexPath:`.
    pub fn input_node_for_index_path(&self, index_path: IndexPath) -> Option<&VlcInputNode> {
        let root_node = self.node_to_display.as_ref()?;
        root_node.children.get(index_path.item)
    }

    /// Mirrors `mediaSourceInputItemsAtIndexPaths:`.
    pub fn media_source_input_items_at_index_paths(
        &self,
        index_paths: &[IndexPath],
    ) -> Vec<VlcInputItem> {
        let mut input_items = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            if let Some(input_node) = self.input_node_for_index_path(index_path)
                && let Some(item) = input_node.input_item.as_ref()
            {
                input_items.push(item.clone());
            }
        }
        input_items
    }

    /// Mirrors `numberOfSectionsInCollectionView:`.
    pub const fn number_of_sections_in_collection_view(&self) -> usize {
        1
    }

    /// Mirrors `collectionView:numberOfItemsInSection:`.
    pub fn collection_view_number_of_items_in_section(&self, _section: usize) -> usize {
        self.node_to_display
            .as_ref()
            .map_or(0, VlcInputNode::number_of_children)
    }

    /// Mirrors `collectionView:itemForRepresentedObjectAtIndexPath:`.
    pub fn collection_view_item_for_represented_object_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> CollectionViewItemModel {
        let represented_item = self
            .input_node_for_index_path(index_path)
            .and_then(|node| node.input_item.clone());
        CollectionViewItemModel {
            identifier: VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER,
            represented_item,
        }
    }

    /// Mirrors `collectionView:didSelectItemsAtIndexPaths:`.
    pub fn collection_view_did_select_items_at_index_paths(
        &mut self,
        index_paths: &[IndexPath],
        driver: &mut dyn MediaSourceDriver,
    ) {
        if index_paths.len() != 1 {
            return;
        }
        let Some(child_node) = self.input_node_for_index_path(index_paths[0]).cloned() else {
            return;
        };
        self.perform_action_for_node(&child_node, true, driver);
    }

    /// Mirrors `collectionView:layout:sizeForItemAtIndexPath:`.
    pub fn collection_view_size_for_item_at_index_path(
        &self,
        _index_path: IndexPath,
    ) -> VlcResult<ViewSize> {
        let columns = self.views.collection_view_columns.max(1) as f64;
        let total_spacing = self.views.collection_view_item_spacing * (columns - 1.0).max(0.0);
        let available_width = (self.views.collection_view_width
            - self.views.collection_view_section_inset_left
            - self.views.collection_view_section_inset_right
            - total_spacing)
            .max(0.0);
        let item_width = available_width / columns;
        let item_height = item_width * VLC_LIBRARY_COLLECTION_VIEW_ITEM_ASPECT_RATIO_DEFAULT_ITEM;
        Ok(ViewSize {
            width: item_width,
            height: item_height,
        })
    }

    /// Mirrors `updateTableViewNodes`.
    pub fn update_table_view_nodes(&mut self) {
        let sorting =
            MediaSourceTableViewSorting::new(self.views.table_view_sort_descriptors.clone());
        let children = self
            .node_to_display
            .as_ref()
            .map(|n| n.children.as_slice())
            .unwrap_or(&[]);

        let known_counts: HashMap<InputItemIdentifier, Option<usize>> = children
            .iter()
            .filter_map(|node| {
                node.input_item_identifier()
                    .map(|id| (id, self.known_child_count_for_input_node(node)))
            })
            .collect();

        self.table_view_nodes = sorting.sorted_items(children, |node, key| {
            let input_item = node.input_item.as_ref();
            match key {
                VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY => Ok(SortValue::Text(
                    input_item.map(|i| i.name.clone()).unwrap_or_default(),
                )),
                VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY => {
                    let count = node
                        .input_item_identifier()
                        .and_then(|id| known_counts.get(&id).copied().flatten())
                        .map(|c| c as i64)
                        .unwrap_or(-1);
                    Ok(SortValue::Int(count))
                }
                VLC_MEDIA_SOURCE_TABLE_KIND_SORT_DESCRIPTOR_KEY => Ok(SortValue::Text(
                    input_item
                        .map(|i| i.input_type_description.clone())
                        .unwrap_or_default(),
                )),
                VLC_MEDIA_SOURCE_TABLE_TAGS_SORT_DESCRIPTOR_KEY => Ok(SortValue::Text(
                    input_item
                        .map(|i| i.finder_tags.join(", "))
                        .unwrap_or_default(),
                )),
                other => Err(VlcError::InvalidArg(format!(
                    "Unexpected media source sort key: {other}"
                ))),
            }
        });
    }

    /// Mirrors `numberOfRowsInTableView:`.
    pub fn number_of_rows_in_table_view(&self) -> usize {
        if self.node_to_display.is_some() {
            self.table_view_nodes.len()
        } else {
            0
        }
    }

    /// Mirrors `tableView:sortDescriptorsDidChange:`.
    pub fn table_view_sort_descriptors_did_change(&mut self, new_descriptors: Vec<SortDescriptor>) {
        self.views.table_view_sort_descriptors = new_descriptors;
        self.reload_data();
    }

    /// Mirrors `tableView:viewForTableColumn:row:`.
    pub fn table_view_view_for_table_column(
        &mut self,
        table_column_identifier: &str,
        row: isize,
    ) -> Option<TableCellViewModel> {
        let input_node = self.media_source_input_node_at_row(row)?.clone();
        let input_item = input_node.input_item.as_ref();

        if table_column_identifier == VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER {
            return Some(TableCellViewModel::LibraryItemCell {
                identifier: VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER,
                represented_input_item: input_item.cloned(),
                primary_title_hidden: true,
                secondary_title_hidden: true,
            });
        }

        if table_column_identifier == VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER
            && input_item.map(|i| i.input_type) != Some(InputItemType::Directory)
        {
            return None;
        }

        let text = if table_column_identifier == VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER {
            let identifier = input_item.and_then(VlcInputItem::identifier);
            let known_child_count = self.known_child_count_for_input_node(&input_node);
            if identifier
                .as_ref()
                .is_some_and(|id| self.unavailable_input_item_identifiers.contains(id))
            {
                "Unavailable".to_owned()
            } else if let Some(count) = known_child_count {
                format!("{count} items")
            } else {
                if let Some(id) = identifier
                    && !self.preparing_input_item_identifiers.contains(&id)
                {
                    self.preparing_input_item_identifiers.insert(id);
                    self.effects.push(DataSourceEffect::ChildCountFetchEnqueued(
                        ChildCountRequest {
                            media_source_id: self.displayed_media_source_id,
                            input_node: input_node.clone(),
                            identifier: id,
                        },
                    ));
                }
                "Loading…".to_owned()
            }
        } else if table_column_identifier == VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER {
            input_item
                .map(|i| i.input_type_description.clone())
                .unwrap_or_default()
        } else if table_column_identifier == VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER {
            input_item
                .map(|i| i.finder_tags.join(", "))
                .unwrap_or_default()
        } else {
            String::new()
        };

        Some(TableCellViewModel::BasicTextCell {
            identifier: BASIC_TABLE_CELL_VIEW_IDENTIFIER,
            text,
        })
    }

    /// Completes an async child-count fetch originally dispatched onto `childCountQueue`.
    pub fn complete_child_count_fetch(
        &mut self,
        request: &ChildCountRequest,
        outcome: ChildCountFetchOutcome,
    ) {
        match outcome {
            ChildCountFetchOutcome::NeedsPreparse => {
                self.effects.push(DataSourceEffect::PreparseRequested {
                    media_source_id: request.media_source_id,
                    node_id: request.input_node.node_id,
                });
            }
            ChildCountFetchOutcome::Count(count) => {
                self.preparing_input_item_identifiers
                    .remove(&request.identifier);
                self.unavailable_input_item_identifiers
                    .remove(&request.identifier);
                self.child_counts_by_input_item_identifier
                    .insert(request.identifier, count);
                self.reload_count_for_input_item_identifier(request.identifier);
            }
            ChildCountFetchOutcome::Unavailable(_) => {
                self.preparing_input_item_identifiers
                    .remove(&request.identifier);
                self.unavailable_input_item_identifiers
                    .insert(request.identifier);
                self.reload_count_for_input_item_identifier(request.identifier);
            }
        }
    }

    /// Mirrors `tableViewSelectionDidChange:`.
    pub fn table_view_selection_did_change(
        &mut self,
        selected_row: isize,
        driver: &mut dyn MediaSourceDriver,
    ) {
        if self.ignoring_table_view_selection_changes || selected_row < 0 {
            return;
        }
        if let Some(child_node) = self.media_source_input_node_at_row(selected_row).cloned() {
            self.perform_action_for_node(&child_node, false, driver);
        }
    }

    /// Mirrors `tableViewAction:`.
    pub fn table_view_action(
        &mut self,
        selected_row: isize,
        driver: &mut dyn MediaSourceDriver,
    ) {
        if selected_row < 0 {
            return;
        }
        if let Some(child_node) = self.media_source_input_node_at_row(selected_row).cloned() {
            self.perform_action_for_node(&child_node, true, driver);
        }
    }

    /// Mirrors `tableView:validateDrop:proposedRow:proposedDropOperation:`.
    pub fn table_view_validate_drop(
        &mut self,
        has_filenames_pasteboard: bool,
    ) -> DragOperation {
        if !has_filenames_pasteboard {
            return DragOperation::None;
        }
        self.effects.push(DataSourceEffect::TableViewDropTargetUpdated {
            drop_row: -1,
            drop_operation: TableViewDropOperation::On,
        });
        DragOperation::Copy
    }

    /// Mirrors `tableView:acceptDrop:row:dropOperation:`.
    pub fn table_view_accept_drop(
        &mut self,
        filenames: &[String],
        driver: &mut dyn MediaSourceDriver,
    ) -> bool {
        let accepted = driver.handle_drag_filenames_as_play_queue_items(filenames);
        self.effects.push(DataSourceEffect::PlayQueueDropHandled {
            filenames: filenames.to_vec(),
            accepted,
        });
        accepted
    }

    /// Mirrors `mediaSourceInputNodeAtRow:`.
    pub fn media_source_input_node_at_row(&self, table_view_row: isize) -> Option<&VlcInputNode> {
        if self.node_to_display.is_none() || table_view_row < 0 {
            return None;
        }
        self.table_view_nodes.get(table_view_row as usize)
    }

    /// Mirrors `mediaSourceInputItemAtRow:`.
    pub fn media_source_input_item_at_row(&self, table_view_row: isize) -> Option<&VlcInputItem> {
        self.media_source_input_node_at_row(table_view_row)
            .and_then(|node| node.input_item.as_ref())
    }

    /// Mirrors `performActionForNode:allowPlayback:`.
    pub fn perform_action_for_node(
        &mut self,
        node: &VlcInputNode,
        allow_playback: bool,
        driver: &mut dyn MediaSourceDriver,
    ) {
        let Some(child_root_input) = node.input_item.as_ref() else {
            return;
        };

        if child_root_input.input_type.is_browsable_container() {
            self.effects.push(DataSourceEffect::PathControlAppended {
                node_id: node.node_id,
                name: child_root_input.name.clone(),
            });

            if let Err(error) =
                driver.preparse_input_node_within_tree(self.displayed_media_source_id, node)
            {
                self.effects.push(DataSourceEffect::CriticalAlert { error });
                return;
            }

            let _ = self.set_node_to_display(node.clone());
            self.effects.push(DataSourceEffect::NavigationStackPushed {
                node_id: node.node_id,
            });
        } else if child_root_input.input_type == InputItemType::File && allow_playback {
            self.effects.push(DataSourceEffect::PlayQueueAddRequested {
                input_item_id: child_root_input.raw_id,
                position: -1,
                start_playback: true,
            });
        }
    }

    /// Mirrors `reloadData`.
    pub fn reload_data(&mut self) {
        if !self.is_active_child_data_source()
            || !self.is_table_view_bound()
            || !self.is_collection_view_bound()
        {
            return;
        }

        if !self.views.collection_view_hidden {
            self.effects.push(DataSourceEffect::CollectionViewReloaded);
        }

        let mut selected_input_item_identifiers = HashSet::new();
        for &row in &self.views.table_view_selected_rows {
            if let Some(node) = self.table_view_nodes.get(row)
                && let Some(id) = node.input_item_identifier()
            {
                selected_input_item_identifiers.insert(id);
            }
        }

        self.update_table_view_nodes();

        self.ignoring_table_view_selection_changes = true;
        self.effects.push(DataSourceEffect::TableViewReloaded);

        let restored_rows: Vec<usize> = self
            .table_view_nodes
            .iter()
            .enumerate()
            .filter_map(|(row, node)| {
                node.input_item_identifier()
                    .filter(|id| selected_input_item_identifiers.contains(id))
                    .map(|_| row)
            })
            .collect();

        self.views.table_view_selected_rows = restored_rows.clone();
        self.effects
            .push(DataSourceEffect::TableViewSelectionRestored {
                selected_rows: restored_rows,
            });
        self.ignoring_table_view_selection_changes = false;

        self.effects.push(DataSourceEffect::NotificationPosted {
            name: VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED.to_owned(),
        });
    }
}

impl Drop for VlcMediaSourceDataSource {
    fn drop(&mut self) {
        if let Some(mut obs) = self.node_observation.take() {
            obs.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDriver {
        preparse_result: VlcResult<()>,
        preparsed_nodes: Vec<u64>,
        accept_drop: bool,
        next_obs_id: u64,
    }

    impl MockDriver {
        fn new() -> Self {
            Self {
                preparse_result: Ok(()),
                preparsed_nodes: Vec::new(),
                accept_drop: true,
                next_obs_id: 100,
            }
        }
    }

    impl MediaSourceDriver for MockDriver {
        fn preparse_input_node_within_tree(
            &mut self,
            _media_source_id: u64,
            node: &VlcInputNode,
        ) -> VlcResult<()> {
            self.preparsed_nodes.push(node.node_id);
            self.preparse_result.clone()
        }

        fn observe_input_node(
            &mut self,
            _media_source_id: u64,
            _node: &VlcInputNode,
        ) -> u64 {
            let id = self.next_obs_id;
            self.next_obs_id += 1;
            id
        }

        fn cancel_observation(&mut self, _observation_id: u64) {}

        fn handle_drag_filenames_as_play_queue_items(&mut self, filenames: &[String]) -> bool {
            self.accept_drop && !filenames.is_empty()
        }
    }

    fn make_dir_node(node_id: u64, item_id: u64, name: &str, children: Vec<VlcInputNode>) -> VlcInputNode {
        VlcInputNode::new(node_id, Some(VlcInputItem::new(item_id, name, InputItemType::Directory)))
            .with_children(children)
    }

    fn make_file_node(node_id: u64, item_id: u64, name: &str, tags: &[&str]) -> VlcInputNode {
        VlcInputNode::new(
            node_id,
            Some(VlcInputItem::new(item_id, name, InputItemType::File).with_tags(tags.iter().copied())),
        )
    }

    #[test]
    fn known_child_count_and_async_preparse_lifecycle() {
        let mut ds = VlcMediaSourceDataSource::new(1);
        ds.displayed_media_source_id = 42;

        let folder = make_dir_node(10, 1001, "Movies", vec![]);
        let file = make_file_node(11, 1002, "clip.mkv", &["HD"]);
        let root = make_dir_node(1, 1000, "Root", vec![folder.clone(), file.clone()]);

        ds.set_node_to_display(root).unwrap();
        let _ = ds.take_effects();

        // Non-directory has no count cell.
        assert_eq!(
            ds.table_view_view_for_table_column(VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER, 1),
            None
        );

        // Unprepared empty folder triggers Loading… + async enqueue.
        let cell = ds
            .table_view_view_for_table_column(VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER, 0)
            .unwrap();
        assert_eq!(
            cell,
            TableCellViewModel::BasicTextCell {
                identifier: BASIC_TABLE_CELL_VIEW_IDENTIFIER,
                text: "Loading…".to_owned(),
            }
        );

        let effects = ds.take_effects();
        let req = match effects.first() {
            Some(DataSourceEffect::ChildCountFetchEnqueued(r)) => r.clone(),
            other => panic!("expected ChildCountFetchEnqueued, got {other:?}"),
        };

        ds.complete_child_count_fetch(&req, ChildCountFetchOutcome::Count(7));
        assert_eq!(ds.known_child_count_for_input_node(&folder), Some(7));
        let updated_cell = ds
            .table_view_view_for_table_column(VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER, 0)
            .unwrap();
        assert_eq!(
            updated_cell,
            TableCellViewModel::BasicTextCell {
                identifier: BASIC_TABLE_CELL_VIEW_IDENTIFIER,
                text: "7 items".to_owned(),
            }
        );
    }

    #[test]
    fn reload_data_preserves_selection_across_sort_order_changes() {
        let mut ds = VlcMediaSourceDataSource::new(1);
        ds.displayed_media_source_id = 7;

        let alpha = make_file_node(2, 201, "Alpha.mp4", &["Work"]);
        let zeta = make_file_node(3, 202, "Zeta.mp4", &["Home"]);
        let root = make_dir_node(1, 200, "Root", vec![alpha, zeta]);

        ds.set_node_to_display(root).unwrap();
        // Select row 1 ("Zeta.mp4", item id 202).
        ds.views.table_view_selected_rows = vec![1];
        let _ = ds.take_effects();

        // Sort descending by name so "Zeta.mp4" moves to row 0.
        ds.table_view_sort_descriptors_did_change(vec![SortDescriptor::new(
            VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY,
            false,
        )]);

        assert_eq!(
            ds.media_source_input_item_at_row(0).map(|i| i.raw_id),
            Some(202)
        );
        assert_eq!(ds.views.table_view_selected_rows, vec![0]);
        assert!(!ds.ignoring_table_view_selection_changes);
        assert!(ds.effects().iter().any(|e| matches!(
            e,
            DataSourceEffect::NotificationPosted { name }
                if name == VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED
        )));
    }

    #[test]
    fn preparse_state_changed_updates_sets_and_emits_loading_notifications() {
        let mut ds = VlcMediaSourceDataSource::new(1);
        ds.displayed_media_source_id = 9;
        let root_item = VlcInputItem::new(500, "NAS", InputItemType::Directory);
        let root = VlcInputNode::new(1, Some(root_item.clone()));
        ds.set_node_to_display(root).unwrap();
        let _ = ds.take_effects();

        ds.handle_preparse_state_changed(&PreparseStateNotification {
            media_source_id: 9,
            input_item: Some(root_item.clone()),
            started: true,
            status: None,
        });
        assert!(ds
            .preparing_input_item_identifiers
            .contains(&InputItemIdentifier(500)));
        assert_eq!(
            ds.take_effects(),
            vec![DataSourceEffect::NotificationPosted {
                name: VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED.to_owned(),
            }]
        );

        ds.handle_preparse_state_changed(&PreparseStateNotification {
            media_source_id: 9,
            input_item: Some(root_item),
            started: false,
            status: Some(Err(VlcError::Timeout)),
        });
        assert!(!ds
            .preparing_input_item_identifiers
            .contains(&InputItemIdentifier(500)));
        assert!(ds
            .unavailable_input_item_identifiers
            .contains(&InputItemIdentifier(500)));
        assert!(ds.effects().iter().any(|e| matches!(
            e,
            DataSourceEffect::NotificationPosted { name }
                if name == VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_ENDED
        )));
    }

    #[test]
    fn perform_action_navigates_directories_and_plays_files_only_when_allowed() {
        let mut ds = VlcMediaSourceDataSource::new(1);
        ds.displayed_media_source_id = 5;
        let mut driver = MockDriver::new();

        let sub = make_dir_node(20, 301, "Subfolder", vec![]);
        let song = make_file_node(21, 302, "track.flac", &[]);
        let root = make_dir_node(1, 300, "Root", vec![sub, song]);
        ds.set_node_to_display(root).unwrap();
        let _ = ds.take_effects();

        // Single-click selection on file does not start playback.
        ds.table_view_selection_did_change(1, &mut driver);
        assert!(ds.take_effects().is_empty());

        // Double-click action on file adds to play queue and starts playback.
        ds.table_view_action(1, &mut driver);
        assert_eq!(
            ds.take_effects(),
            vec![DataSourceEffect::PlayQueueAddRequested {
                input_item_id: 302,
                position: -1,
                start_playback: true,
            }]
        );

        // Selecting directory row navigates into it when preparse succeeds.
        ds.table_view_selection_did_change(0, &mut driver);
        assert_eq!(ds.node_to_display.as_ref().map(|n| n.node_id), Some(20));
        assert_eq!(driver.preparsed_nodes, vec![20]);
    }
}
