//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/media-source/VLCMediaSourceBaseDataSource.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/media-source/VLCMediaSourceBaseDataSource.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use std::fmt;

use crate::prelude::*;

/// Notification name posted when the active media-source node changes
/// (`VLCMediaSourceBaseDataSourceNodeChanged`).
pub const VLC_MEDIA_SOURCE_BASE_DATA_SOURCE_NODE_CHANGED: &str =
    "VLCMediaSourceBaseDataSourceNodeChanged";

/// Table column identifier for item names (`VLCMediaSourceTableNameColumnIdentifier`).
pub const VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER: &str = "VLCMediaSourceTableNameColumn";

/// Table column identifier for child item counts (`VLCMediaSourceTableCountColumnIdentifier`).
pub const VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER: &str = "VLCMediaSourceTableCountColumn";

/// Table column identifier for item kinds (`VLCMediaSourceTableKindColumnIdentifier`).
pub const VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER: &str = "VLCMediaSourceTableKindColumn";

/// Table column identifier for item tags (`VLCMediaSourceTableTagsColumnIdentifier`).
pub const VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER: &str = "VLCMediaSourceTableTagsColumn";

/// Sort descriptor key for the name column (`VLCMediaSourceTableNameSortDescriptorKey`).
pub const VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY: &str = "name";

/// Sort descriptor key for the child-count column (`VLCMediaSourceTableCountSortDescriptorKey`).
pub const VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY: &str = "childCount";

/// Sort descriptor key for the kind column (`VLCMediaSourceTableKindSortDescriptorKey`).
pub const VLC_MEDIA_SOURCE_TABLE_KIND_SORT_DESCRIPTOR_KEY: &str = "kind";

/// Sort descriptor key for the tags column (`VLCMediaSourceTableTagsSortDescriptorKey`).
pub const VLC_MEDIA_SOURCE_TABLE_TAGS_SORT_DESCRIPTOR_KEY: &str = "tags";

/// Presentation category for `VLCMediaSourceBaseDataSource` (`VLCMediaSourceMode`).
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum VlcMediaSourceMode {
    /// Local network / browse media sources (`VLCMediaSourceModeLAN`).
    #[default]
    Lan = 0,
    /// Internet streaming / service discovery sources (`VLCMediaSourceModeInternet`).
    Internet = 1,
}

impl VlcMediaSourceMode {
    /// Converts a raw `NSInteger` value into `VlcMediaSourceMode`.
    pub const fn from_raw(value: isize) -> Option<Self> {
        match value {
            0 => Some(Self::Lan),
            1 => Some(Self::Internet),
            _ => None,
        }
    }

    /// Returns the underlying `NSInteger` representation.
    pub const fn to_raw(self) -> isize {
        self as isize
    }
}

impl TryFrom<isize> for VlcMediaSourceMode {
    type Error = VlcError;

    fn try_from(value: isize) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid VLCMediaSourceMode value: {value}"))
        })
    }
}

impl From<VlcMediaSourceMode> for isize {
    fn from(mode: VlcMediaSourceMode) -> Self {
        mode.to_raw()
    }
}

impl fmt::Display for VlcMediaSourceMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lan => f.write_str("LAN"),
            Self::Internet => f.write_str("Internet"),
        }
    }
}

/// View mode segments selectable in `VLCLibraryWindow` (`VLCLibraryViewModeSegment`).
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum VlcLibraryViewModeSegment {
    /// Lower sentinel (`VLCLibrarySmallestSentinelViewModeSegment = -1`).
    SmallestSentinel = -1,
    /// Collection grid view (`VLCLibraryGridViewModeSegment = 0`).
    #[default]
    Grid = 0,
    /// Table list view (`VLCLibraryListViewModeSegment = 1`).
    List = 1,
    /// Upper sentinel (`VLCLibraryLargestSentinelViewModeSegment = 2`).
    LargestSentinel = 2,
}

impl VlcLibraryViewModeSegment {
    /// Converts a raw `NSInteger` segment value into `VlcLibraryViewModeSegment`.
    pub const fn from_raw(value: isize) -> Option<Self> {
        match value {
            -1 => Some(Self::SmallestSentinel),
            0 => Some(Self::Grid),
            1 => Some(Self::List),
            2 => Some(Self::LargestSentinel),
            _ => None,
        }
    }

    /// Returns the underlying `NSInteger` segment value.
    pub const fn to_raw(self) -> isize {
        self as isize
    }

    /// Returns `true` when the segment represents an active display mode (`Grid` or `List`).
    pub const fn is_valid_mode(self) -> bool {
        matches!(self, Self::Grid | Self::List)
    }
}

impl TryFrom<isize> for VlcLibraryViewModeSegment {
    type Error = VlcError;

    fn try_from(value: isize) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid VLCLibraryViewModeSegment value: {value}"))
        })
    }
}

impl From<VlcLibraryViewModeSegment> for isize {
    fn from(segment: VlcLibraryViewModeSegment) -> Self {
        segment.to_raw()
    }
}

/// Known columns of the media source table view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaSourceTableColumnKind {
    Name,
    Count,
    Kind,
    Tags,
}

impl MediaSourceTableColumnKind {
    /// Returns the Cocoa table column identifier string for this column.
    pub const fn identifier(self) -> &'static str {
        match self {
            Self::Name => VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER,
            Self::Count => VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER,
            Self::Kind => VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER,
            Self::Tags => VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER,
        }
    }

    /// Returns the sort descriptor key associated with this column.
    pub const fn sort_descriptor_key(self) -> &'static str {
        match self {
            Self::Name => VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY,
            Self::Count => VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY,
            Self::Kind => VLC_MEDIA_SOURCE_TABLE_KIND_SORT_DESCRIPTOR_KEY,
            Self::Tags => VLC_MEDIA_SOURCE_TABLE_TAGS_SORT_DESCRIPTOR_KEY,
        }
    }

    /// Resolves a column kind from a Cocoa table column identifier.
    pub fn from_identifier(identifier: &str) -> Option<Self> {
        match identifier {
            VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER => Some(Self::Name),
            VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER => Some(Self::Count),
            VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER => Some(Self::Kind),
            VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER => Some(Self::Tags),
            _ => None,
        }
    }
}

/// Resolves the sort descriptor key for a table column identifier.
pub fn sort_descriptor_key_for_column(identifier: &str) -> Option<&'static str> {
    MediaSourceTableColumnKind::from_identifier(identifier).map(|c| c.sort_descriptor_key())
}

/// Sort descriptor metadata attached to a media source table column (`NSSortDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaSourceSortDescriptor {
    pub key: String,
    pub ascending: bool,
}

/// State of a column in the media source `NSTableView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaSourceTableColumn {
    pub identifier: String,
    pub hidden: bool,
    pub sort_descriptor_prototype: Option<MediaSourceSortDescriptor>,
}

impl MediaSourceTableColumn {
    /// Creates a visible table column with the given Cocoa identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            sort_descriptor_prototype: None,
        }
    }
}

/// Pure-Rust representation of `VLCInputItem` referenced by `VLCMediaSourceBaseDataSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputItem {
    pub mrl: String,
    pub name: String,
    pub kind: String,
    pub child_count: usize,
    pub tags: Vec<String>,
    pub duration: VlcTick,
    pub is_directory: bool,
}

impl VlcInputItem {
    /// Creates a new `VlcInputItem` with default empty metadata.
    pub fn new(mrl: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            name: name.into(),
            kind: String::new(),
            child_count: 0,
            tags: Vec::new(),
            duration: VLC_TICK_INVALID,
            is_directory: false,
        }
    }
}

/// Item displayed inside `VLCInputNodePathControl`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputNodePathControlItem {
    pub title: String,
    pub mrl: String,
}

/// Pure-Rust counterpart to `VLCInputNodePathControl`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcInputNodePathControl {
    pub items: Vec<InputNodePathControlItem>,
    pub action_configured: bool,
}

impl VlcInputNodePathControl {
    /// Clears all path control breadcrumb items (`clearInputNodePathControlItems`).
    pub fn clear_items(&mut self) {
        self.items.clear();
    }

    /// Appends a breadcrumb item for a browsed node.
    pub fn push_item(&mut self, title: impl Into<String>, mrl: impl Into<String>) {
        self.items.push(InputNodePathControlItem {
            title: title.into(),
            mrl: mrl.into(),
        });
    }

    /// Truncates the breadcrumb trail to include up to `index` (inclusive).
    pub fn truncate_to_index(&mut self, index: usize) -> Option<&InputNodePathControlItem> {
        if index < self.items.len() {
            self.items.truncate(index + 1);
            self.items.last()
        } else {
            None
        }
    }
}

/// Pure-Rust counterpart to `VLCLibraryMediaSourceViewNavigationStack`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryMediaSourceViewNavigationStack {
    entries: Vec<String>,
    current_index: Option<usize>,
}

impl VlcLibraryMediaSourceViewNavigationStack {
    /// Creates an empty navigation stack.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes a browsed MRL onto the forward history, discarding stale forward entries.
    pub fn push(&mut self, mrl: impl Into<String>) {
        let mrl = mrl.into();
        if let Some(idx) = self.current_index {
            self.entries.truncate(idx + 1);
        } else {
            self.entries.clear();
        }
        self.entries.push(mrl);
        self.current_index = Some(self.entries.len() - 1);
    }

    /// Returns the currently active MRL, if any.
    pub fn current(&self) -> Option<&str> {
        self.current_index
            .and_then(|idx| self.entries.get(idx))
            .map(String::as_str)
    }

    /// Clears all navigation history.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.current_index = None;
    }

    /// Returns the number of recorded navigation entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no navigation history entries are stored.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Pure-Rust counterpart to `VLCMediaSourceDataSource` for a browsed child directory/node.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMediaSourceDataSource {
    pub node_mrl: String,
    pub node_title: String,
    pub items: Vec<VlcInputItem>,
    pub reload_count: u64,
}

impl VlcMediaSourceDataSource {
    /// Creates a child data source rooted at `node_mrl`.
    pub fn new(node_mrl: impl Into<String>, node_title: impl Into<String>) -> Self {
        Self {
            node_mrl: node_mrl.into(),
            node_title: node_title.into(),
            items: Vec::new(),
            reload_count: 0,
        }
    }

    /// Reloads the child data source (`reloadData`).
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Lightweight view state for `NSScrollView` / `NSView`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ViewVisibilityState {
    pub hidden: bool,
}

/// Lightweight state for `NSButton` (`homeButton`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ButtonControlState {
    pub enabled: bool,
    pub action_configured: bool,
}

/// Lightweight state for `NSCollectionView`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CollectionViewState {
    pub data_source_bound: bool,
    pub delegate_bound: bool,
    pub registered_item_identifiers: Vec<String>,
    pub registered_supplementary_kinds: Vec<String>,
    pub reload_count: u64,
}

/// Lightweight state for `NSTableView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TableViewState {
    pub data_source_bound: bool,
    pub delegate_bound: bool,
    pub columns: Vec<MediaSourceTableColumn>,
    pub selected_row: Option<usize>,
    pub reload_count: u64,
}

impl Default for TableViewState {
    fn default() -> Self {
        Self {
            data_source_bound: false,
            delegate_bound: false,
            columns: vec![
                MediaSourceTableColumn::new(VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER),
                MediaSourceTableColumn::new(VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER),
                MediaSourceTableColumn::new(VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER),
                MediaSourceTableColumn::new(VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER),
            ],
            selected_row: None,
            reload_count: 0,
        }
    }
}

/// Pure-Rust representation of an `id<NSPasteboardWriting>` payload returned by
/// `pasteboardWriterForInputItem:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PasteboardWritingPayload {
    pub pasteboard_types: Vec<String>,
    pub mrl: String,
    pub title: String,
}

/// Two-dimensional layout size in Cocoa points (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CollectionViewSize {
    pub width: f64,
    pub height: f64,
}

/// Edge insets in Cocoa points (`NSEdgeInsets`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CollectionViewEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

/// Rust trait mirroring `NSCollectionViewDataSource`.
pub trait CollectionViewDataSource {
    fn number_of_sections(&self) -> usize;
    fn number_of_items_in_section(&self, section: usize) -> usize;
    fn item_at(&self, section: usize, index: usize) -> Option<&VlcInputItem>;
}

/// Rust trait mirroring `NSCollectionViewDelegate`.
pub trait CollectionViewDelegate {
    fn did_select_item_at(&mut self, section: usize, index: usize) -> bool;
}

/// Rust trait mirroring `NSCollectionViewDelegateFlowLayout`.
pub trait CollectionViewDelegateFlowLayout {
    fn size_for_item_at(&self, section: usize, index: usize) -> CollectionViewSize;
    fn inset_for_section(&self, section: usize) -> CollectionViewEdgeInsets;
}

/// Rust trait mirroring `NSTableViewDataSource`.
pub trait TableViewDataSource {
    fn number_of_rows(&self) -> usize;
    fn row_item(&self, row: usize) -> Option<&VlcInputItem>;
    fn pasteboard_writer_for_row(&self, row: usize) -> Option<PasteboardWritingPayload>;
}

/// Rust trait mirroring `NSTableViewDelegate`.
pub trait TableViewDelegate {
    fn table_view_selection_did_change(&mut self, selected_row: Option<usize>);
}

/// Pure-Rust port of `VLCMediaSourceBaseDataSource`.
#[derive(Debug, Clone)]
pub struct VlcMediaSourceBaseDataSource {
    pub collection_view: CollectionViewState,
    pub collection_view_scroll_view: ViewVisibilityState,
    pub table_view: TableViewState,
    pub table_view_scroll_view: ViewVisibilityState,
    pub home_button: ButtonControlState,
    pub path_control: VlcInputNodePathControl,
    pub path_control_container_view: ViewVisibilityState,
    pub media_source_mode: VlcMediaSourceMode,
    pub child_data_source: Option<VlcMediaSourceDataSource>,
    pub navigation_stack: VlcLibraryMediaSourceViewNavigationStack,
    /// Root items displayed when `child_data_source` is `None`.
    pub root_items: Vec<VlcInputItem>,
    /// Preferred view mode for `VlcMediaSourceMode::Lan`.
    pub lan_view_mode: VlcLibraryViewModeSegment,
    /// Preferred view mode for `VlcMediaSourceMode::Internet`.
    pub internet_view_mode: VlcLibraryViewModeSegment,
    /// Recorded node-change notifications (mirrors `VLCMediaSourceBaseDataSourceNodeChanged`).
    pub node_changed_notifications: u64,
}

impl Default for VlcMediaSourceBaseDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaSourceBaseDataSource {
    /// Creates a new `VlcMediaSourceBaseDataSource` initialized in LAN mode.
    pub fn new() -> Self {
        Self {
            collection_view: CollectionViewState::default(),
            collection_view_scroll_view: ViewVisibilityState::default(),
            table_view: TableViewState::default(),
            table_view_scroll_view: ViewVisibilityState::default(),
            home_button: ButtonControlState::default(),
            path_control: VlcInputNodePathControl::default(),
            path_control_container_view: ViewVisibilityState { hidden: true },
            media_source_mode: VlcMediaSourceMode::Lan,
            child_data_source: None,
            navigation_stack: VlcLibraryMediaSourceViewNavigationStack::new(),
            root_items: Vec::new(),
            lan_view_mode: VlcLibraryViewModeSegment::Grid,
            internet_view_mode: VlcLibraryViewModeSegment::Grid,
            node_changed_notifications: 0,
        }
    }

    /// Returns whether any items are currently displayed (`hasDisplayedItems`).
    pub fn has_displayed_items(&self) -> bool {
        match &self.child_data_source {
            Some(child) => !child.items.is_empty(),
            None => !self.root_items.is_empty(),
        }
    }

    /// Returns the active presentation mode (`viewMode`).
    pub fn view_mode(&self) -> VlcLibraryViewModeSegment {
        let mode = match self.media_source_mode {
            VlcMediaSourceMode::Lan => self.lan_view_mode,
            VlcMediaSourceMode::Internet => self.internet_view_mode,
        };
        if mode.is_valid_mode() {
            mode
        } else {
            VlcLibraryViewModeSegment::Grid
        }
    }

    /// Binds collection/table views, configures controls, sorting, and performs an initial reload
    /// (`setupViews`).
    pub fn setup_views(&mut self) -> VlcResult<()> {
        self.collection_view.data_source_bound = true;
        self.collection_view.delegate_bound = true;
        self.collection_view.registered_item_identifiers = vec![
            "VLCMediaSourceDeviceCellIdentifier".to_string(),
            "VLCMediaSourceCollectionViewItemIdentifier".to_string(),
        ];
        self.collection_view.registered_supplementary_kinds =
            vec!["NSCollectionElementKindSectionHeader".to_string()];

        self.home_button.enabled = true;
        self.home_button.action_configured = true;
        self.path_control.clear_items();
        self.path_control.action_configured = true;
        self.path_control_container_view.hidden = true;

        self.table_view.data_source_bound = true;
        self.table_view.delegate_bound = true;
        self.setup_table_view_sorting()?;
        self.update_table_column_visibility();
        self.reload_views()
    }

    /// Configures sort descriptors on each recognized media source table column.
    pub fn setup_table_view_sorting(&mut self) -> VlcResult<()> {
        for column in &mut self.table_view.columns {
            let key = sort_descriptor_key_for_column(&column.identifier).ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "unexpected media source table column: {}",
                    column.identifier
                ))
            })?;
            column.sort_descriptor_prototype = Some(MediaSourceSortDescriptor {
                key: key.to_string(),
                ascending: true,
            });
        }
        Ok(())
    }

    /// Updates column visibility based on `media_source_mode` (hides tags in Internet mode).
    pub fn update_table_column_visibility(&mut self) {
        let hide_tags = self.media_source_mode == VlcMediaSourceMode::Internet;
        for column in &mut self.table_view.columns {
            if column.identifier == VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER {
                column.hidden = hide_tags;
            }
        }
    }

    /// Reloads the active view hierarchy and updates path control visibility (`reloadViews`).
    pub fn reload_views(&mut self) -> VlcResult<()> {
        self.update_table_column_visibility();
        match self.view_mode() {
            VlcLibraryViewModeSegment::Grid => {
                self.collection_view_scroll_view.hidden = false;
                self.table_view_scroll_view.hidden = true;
                self.collection_view.reload_count =
                    self.collection_view.reload_count.saturating_add(1);
            }
            VlcLibraryViewModeSegment::List => {
                self.collection_view_scroll_view.hidden = true;
                self.table_view_scroll_view.hidden = false;
                if let Some(child) = &mut self.child_data_source {
                    child.reload_data();
                } else {
                    self.table_view.reload_count =
                        self.table_view.reload_count.saturating_add(1);
                }
            }
            other => {
                return Err(VlcError::InvalidArg(format!(
                    "view mode must be grid or list, got {other:?}"
                )));
            }
        }
        self.path_control_container_view.hidden = self.child_data_source.is_none();
        Ok(())
    }

    /// Returns to the top-level media source listing (`homeButtonAction:`).
    pub fn home_button_action(&mut self) -> VlcResult<()> {
        self.child_data_source = None;
        self.path_control.clear_items();
        self.navigation_stack.clear();
        self.node_changed_notifications = self.node_changed_notifications.saturating_add(1);
        self.reload_views()
    }

    /// Navigates to the breadcrumb at `index` in `path_control` (`pathControlAction:`).
    pub fn path_control_action(&mut self, index: usize) -> VlcResult<()> {
        let Some(target) = self.path_control.truncate_to_index(index).cloned() else {
            return self.home_button_action();
        };
        let mut child = VlcMediaSourceDataSource::new(&target.mrl, &target.title);
        child.reload_data();
        self.child_data_source = Some(child);
        self.navigation_stack.push(target.mrl);
        self.node_changed_notifications = self.node_changed_notifications.saturating_add(1);
        self.reload_views()
    }

    /// Browses a folder or node identified by `mrl` (`browseFolderByMrl:`).
    pub fn browse_folder_by_mrl(&mut self, mrl: &str) -> VlcResult<()> {
        let trimmed = mrl.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg(
                "browse_folder_by_mrl requires a non-empty MRL".to_string(),
            ));
        }

        let title = self
            .displayed_items()
            .iter()
            .find(|item| item.mrl == trimmed)
            .map(|item| item.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| trimmed.to_string());

        self.path_control.push_item(&title, trimmed);
        self.navigation_stack.push(trimmed);
        self.child_data_source = Some(VlcMediaSourceDataSource::new(trimmed, title));
        self.node_changed_notifications = self.node_changed_notifications.saturating_add(1);
        self.reload_views()
    }

    /// Builds a pasteboard writing payload for `input_item` (`pasteboardWriterForInputItem:`).
    pub fn pasteboard_writer_for_input_item(
        &self,
        input_item: Option<&VlcInputItem>,
    ) -> Option<PasteboardWritingPayload> {
        let item = input_item?;
        if item.mrl.trim().is_empty() {
            return None;
        }
        Some(PasteboardWritingPayload {
            pasteboard_types: vec![
                "NSFilenamesPboardType".to_string(),
                "public.file-url".to_string(),
            ],
            mrl: item.mrl.clone(),
            title: item.name.clone(),
        })
    }

    fn displayed_items(&self) -> &[VlcInputItem] {
        match &self.child_data_source {
            Some(child) => &child.items,
            None => &self.root_items,
        }
    }
}

impl CollectionViewDataSource for VlcMediaSourceBaseDataSource {
    fn number_of_sections(&self) -> usize {
        1
    }

    fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.displayed_items().len()
        } else {
            0
        }
    }

    fn item_at(&self, section: usize, index: usize) -> Option<&VlcInputItem> {
        if section == 0 {
            self.displayed_items().get(index)
        } else {
            None
        }
    }
}

impl CollectionViewDelegate for VlcMediaSourceBaseDataSource {
    fn did_select_item_at(&mut self, section: usize, index: usize) -> bool {
        self.item_at(section, index).is_some()
    }
}

impl CollectionViewDelegateFlowLayout for VlcMediaSourceBaseDataSource {
    fn size_for_item_at(&self, _section: usize, _index: usize) -> CollectionViewSize {
        CollectionViewSize {
            width: 214.0,
            height: 240.0,
        }
    }

    fn inset_for_section(&self, _section: usize) -> CollectionViewEdgeInsets {
        CollectionViewEdgeInsets {
            top: 20.0,
            left: 20.0,
            bottom: 20.0,
            right: 20.0,
        }
    }
}

impl TableViewDataSource for VlcMediaSourceBaseDataSource {
    fn number_of_rows(&self) -> usize {
        self.displayed_items().len()
    }

    fn row_item(&self, row: usize) -> Option<&VlcInputItem> {
        self.displayed_items().get(row)
    }

    fn pasteboard_writer_for_row(&self, row: usize) -> Option<PasteboardWritingPayload> {
        self.pasteboard_writer_for_input_item(self.row_item(row))
    }
}

impl TableViewDelegate for VlcMediaSourceBaseDataSource {
    fn table_view_selection_did_change(&mut self, selected_row: Option<usize>) {
        self.table_view.selected_row =
            selected_row.filter(|&row| row < self.displayed_items().len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_mode_roundtrip_match_upstream() {
        assert_eq!(
            VLC_MEDIA_SOURCE_BASE_DATA_SOURCE_NODE_CHANGED,
            "VLCMediaSourceBaseDataSourceNodeChanged"
        );
        assert_eq!(
            sort_descriptor_key_for_column(VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER),
            Some(VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY)
        );
        assert_eq!(
            sort_descriptor_key_for_column(VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER),
            Some(VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY)
        );
        assert_eq!(
            sort_descriptor_key_for_column(VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER),
            Some(VLC_MEDIA_SOURCE_TABLE_KIND_SORT_DESCRIPTOR_KEY)
        );
        assert_eq!(
            sort_descriptor_key_for_column(VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER),
            Some(VLC_MEDIA_SOURCE_TABLE_TAGS_SORT_DESCRIPTOR_KEY)
        );
        assert_eq!(sort_descriptor_key_for_column("UnknownColumn"), None);

        assert_eq!(VlcMediaSourceMode::try_from(0), Ok(VlcMediaSourceMode::Lan));
        assert_eq!(
            VlcMediaSourceMode::try_from(1),
            Ok(VlcMediaSourceMode::Internet)
        );
        assert!(VlcMediaSourceMode::try_from(99).is_err());
    }

    #[test]
    fn setup_views_and_mode_visibility_transitions() {
        let mut ds = VlcMediaSourceBaseDataSource::new();
        ds.media_source_mode = VlcMediaSourceMode::Internet;
        ds.internet_view_mode = VlcLibraryViewModeSegment::List;

        ds.setup_views().expect("setup_views should succeed");

        assert!(ds.collection_view.data_source_bound);
        assert!(ds.table_view.data_source_bound);
        assert!(ds.collection_view_scroll_view.hidden);
        assert!(!ds.table_view_scroll_view.hidden);
        assert!(ds.path_control_container_view.hidden);

        let tags_col = ds
            .table_view
            .columns
            .iter()
            .find(|c| c.identifier == VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER)
            .expect("tags column must exist");
        assert!(tags_col.hidden);
        assert_eq!(
            tags_col
                .sort_descriptor_prototype
                .as_ref()
                .map(|s| s.key.as_str()),
            Some(VLC_MEDIA_SOURCE_TABLE_TAGS_SORT_DESCRIPTOR_KEY)
        );
    }

    #[test]
    fn browse_path_control_and_home_navigation() {
        let mut ds = VlcMediaSourceBaseDataSource::new();
        let mut folder = VlcInputItem::new("smb://nas.local/Movies", "Movies");
        folder.is_directory = true;
        ds.root_items.push(folder);
        assert!(ds.has_displayed_items());

        ds.setup_views().expect("setup_views should succeed");
        ds.browse_folder_by_mrl("smb://nas.local/Movies")
            .expect("first browse should succeed");
        ds.browse_folder_by_mrl("smb://nas.local/Movies/SciFi")
            .expect("second browse should succeed");

        assert!(!ds.path_control_container_view.hidden);
        assert_eq!(ds.path_control.items.len(), 2);
        assert_eq!(
            ds.navigation_stack.current(),
            Some("smb://nas.local/Movies/SciFi")
        );

        ds.path_control_action(0)
            .expect("path control navigation should succeed");
        assert_eq!(ds.path_control.items.len(), 1);
        assert_eq!(ds.navigation_stack.current(), Some("smb://nas.local/Movies"));

        ds.home_button_action()
            .expect("home action should return to root");
        assert!(ds.child_data_source.is_none());
        assert!(ds.path_control.items.is_empty());
        assert!(ds.path_control_container_view.hidden);
        assert!(ds.navigation_stack.is_empty());
        assert!(ds.browse_folder_by_mrl("   ").is_err());
    }

    #[test]
    fn pasteboard_writer_and_data_source_traits() {
        let mut ds = VlcMediaSourceBaseDataSource::new();
        let item = VlcInputItem::new("file:///tmp/demo.mkv", "Demo Video");
        let empty = VlcInputItem::new("", "Invalid");
        ds.root_items.push(item.clone());

        assert_eq!(ds.number_of_sections(), 1);
        assert_eq!(ds.number_of_items_in_section(0), 1);
        assert_eq!(ds.number_of_rows(), 1);
        assert!(ds.did_select_item_at(0, 0));
        assert!(!ds.did_select_item_at(0, 1));

        ds.table_view_selection_did_change(Some(0));
        assert_eq!(ds.table_view.selected_row, Some(0));
        ds.table_view_selection_did_change(Some(5));
        assert_eq!(ds.table_view.selected_row, None);

        let writer = ds
            .pasteboard_writer_for_row(0)
            .expect("valid item should produce pasteboard writer");
        assert_eq!(writer.mrl, "file:///tmp/demo.mkv");
        assert_eq!(writer.title, "Demo Video");
        assert!(ds.pasteboard_writer_for_input_item(None).is_none());
        assert!(ds.pasteboard_writer_for_input_item(Some(&empty)).is_none());
    }
}
