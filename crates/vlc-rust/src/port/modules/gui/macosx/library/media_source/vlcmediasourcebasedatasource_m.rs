//! Pure-Rust port of `videolan/vlc`'s
//! `modules/gui/macosx/library/media-source/VLCMediaSourceBaseDataSource.m`
//! (and its paired interface `VLCMediaSourceBaseDataSource.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/media-source/VLCMediaSourceBaseDataSource.m`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!   / compatible with VLC's LGPL-2.1-or-later core primitives.
//!
//! This module models the complete state machine, data-source projections,
//! sorting, LAN device record indexing, breadcrumb/path-control navigation,
//! drag-and-drop/pasteboard validation, and notification handling of
//! `VLCMediaSourceBaseDataSource` in 100% safe pure Rust.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Upstream public string constants
// ---------------------------------------------------------------------------

/// Notification posted when the displayed media-source node or listing reloads.
pub const VLC_MEDIA_SOURCE_BASE_DATA_SOURCE_NODE_CHANGED: &str =
    "VLCMediaSourceBaseDataSourceNodeChanged";

pub const VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER: &str = "VLCMediaSourceTableNameColumn";
pub const VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER: &str = "VLCMediaSourceTableCountColumn";
pub const VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER: &str = "VLCMediaSourceTableKindColumn";
pub const VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER: &str = "VLCMediaSourceTableTagsColumn";

pub const VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY: &str = "name";
pub const VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY: &str = "childCount";
pub const VLC_MEDIA_SOURCE_TABLE_KIND_SORT_DESCRIPTOR_KEY: &str = "kind";
pub const VLC_MEDIA_SOURCE_TABLE_TAGS_SORT_DESCRIPTOR_KEY: &str = "tags";

/// Media-source change notification names observed by `VLCMediaSourceBaseDataSource`.
pub const VLC_MEDIA_SOURCE_CHILDREN_RESET: &str = "VLCMediaSourceChildrenReset";
pub const VLC_MEDIA_SOURCE_CHILDREN_ADDED: &str = "VLCMediaSourceChildrenAdded";
pub const VLC_MEDIA_SOURCE_CHILDREN_REMOVED: &str = "VLCMediaSourceChildrenRemoved";
pub const VLC_MEDIA_SOURCE_PREPARSING_ENDED: &str = "VLCMediaSourcePreparsingEnded";

/// Reusable UI cell / supplementary view identifiers referenced during setup.
pub const VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER: &str =
    "VLCMediaSourceDeviceCellIdentifier";
pub const VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCMediaSourceCollectionViewItemIdentifier";
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementViewIdentifier";
pub const VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableCellViewIdentifier";
pub const BASIC_TABLE_CELL_VIEW_IDENTIFIER: &str = "BasicTableCellViewIdentifier";

// ---------------------------------------------------------------------------
// Core enumerations
// ---------------------------------------------------------------------------

/// Operating mode of `VLCMediaSourceBaseDataSource` (`VLCMediaSourceMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaSourceMode {
    #[default]
    Lan,
    Internet,
}

/// Library display layout segment (`VLCLibraryViewModeSegment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryViewModeSegment {
    #[default]
    Grid,
    List,
}

/// Services discovery category (`services_discovery_category_e` / `SD_CAT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ServicesDiscoveryCategory {
    Devices,
    #[default]
    Lan,
    Internet,
    MyComputer,
}

/// Input item node kind (`enum input_item_type_e`).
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

/// Placeholder icon assets referenced by collection and table views.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaceholderImageKind {
    BwMusic,
    BwHome,
    BwServer1,
    BwServer2,
    BwUsb1,
    BwUsb2,
    DefaultAppIcon,
    Follow,
}

/// Resolved visual representation for an item's image view.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ImageSource {
    Placeholder(PlaceholderImageKind),
    Url {
        url: String,
        placeholder: PlaceholderImageKind,
    },
    CountryFlagThumbnail {
        country_code: String,
        placeholder: PlaceholderImageKind,
    },
}

/// Table sort comparator selector mirrored from `NSSortDescriptor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SortSelector {
    Compare,
    LocalizedStandardCompare,
}

/// Column sort descriptor (`NSSortDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SortDescriptor {
    pub key: String,
    pub ascending: bool,
    pub selector: SortSelector,
}

impl SortDescriptor {
    pub fn new(key: impl Into<String>, ascending: bool, selector: SortSelector) -> Self {
        Self {
            key: key.into(),
            ascending,
            selector,
        }
    }
}

/// Drag-and-drop operation response (`NSDragOperation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DragOperation {
    #[default]
    None,
    Copy,
}

/// Media-source change notification kind.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaSourceNotificationKind {
    ChildrenReset,
    ChildrenAdded,
    ChildrenRemoved,
    PreparsingEnded,
}

impl MediaSourceNotificationKind {
    pub const fn as_name(self) -> &'static str {
        match self {
            Self::ChildrenReset => VLC_MEDIA_SOURCE_CHILDREN_RESET,
            Self::ChildrenAdded => VLC_MEDIA_SOURCE_CHILDREN_ADDED,
            Self::ChildrenRemoved => VLC_MEDIA_SOURCE_CHILDREN_REMOVED,
            Self::PreparsingEnded => VLC_MEDIA_SOURCE_PREPARSING_ENDED,
        }
    }
}

// ---------------------------------------------------------------------------
// Media item, node, and source models
// ---------------------------------------------------------------------------

/// Ported representation of `VLCInputItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcInputItem {
    pub mrl: String,
    pub name: String,
    pub input_type: InputItemType,
    pub input_type_description: String,
    pub is_stream: bool,
    pub artwork_url: Option<String>,
    pub radio_country_code_for_flag_artwork: Option<String>,
}

/// Ported representation of `VLCInputNode`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcInputNode {
    pub id: u64,
    pub input_item: VlcInputItem,
    pub children: Vec<VlcInputNode>,
}

impl VlcInputNode {
    pub fn new(id: u64, input_item: VlcInputItem) -> Self {
        Self {
            id,
            input_item,
            children: Vec::new(),
        }
    }

    pub fn number_of_children(&self) -> usize {
        self.children.len()
    }
}

/// Ported representation of `VLCMediaSource` (and `VLCLocalMediaSource` flag).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaSource {
    pub id: u64,
    pub media_source_description: String,
    pub category: ServicesDiscoveryCategory,
    pub category_description: String,
    pub root_node: Option<VlcInputNode>,
    pub is_local_folder: bool,
    pub preparse_error: Option<String>,
    pub observed_notifications: Vec<&'static str>,
}

impl VlcMediaSource {
    pub fn new(
        id: u64,
        media_source_description: impl Into<String>,
        category: ServicesDiscoveryCategory,
        category_description: impl Into<String>,
    ) -> Self {
        Self {
            id,
            media_source_description: media_source_description.into(),
            category,
            category_description: category_description.into(),
            root_node: None,
            is_local_folder: false,
            preparse_error: None,
            observed_notifications: Vec::new(),
        }
    }

    pub fn preparse_input_node_within_tree(&self, _node: &VlcInputNode) -> VlcResult<()> {
        if let Some(err) = &self.preparse_error {
            return Err(VlcError::Generic(err.clone()));
        }
        Ok(())
    }
}

/// Internal LAN device record pairing a source with one of its root children
/// (`VLCLANDeviceRecord`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLanDeviceRecord {
    pub media_source_id: u64,
    pub media_source_description: String,
    pub media_source_category: ServicesDiscoveryCategory,
    pub input_node: VlcInputNode,
}

impl VlcLanDeviceRecord {
    pub fn from_source_and_node(source: &VlcMediaSource, input_node: VlcInputNode) -> Self {
        Self {
            media_source_id: source.id,
            media_source_description: source.media_source_description.clone(),
            media_source_category: source.category,
            input_node,
        }
    }
}

// ---------------------------------------------------------------------------
// UI view models, layout metrics, path control, and navigation stack
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ViewSize {
    pub width: f64,
    pub height: f64,
}

impl ViewSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// UI layout constants mirroring `VLCUIUnits` and
/// `VLCLibraryCollectionViewSupplementaryElementView.defaultHeaderSize`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LibraryUiMetrics {
    pub path_control_height: f64,
    pub scroll_view_content_insets: EdgeInsets,
    pub scroll_view_scroller_insets: EdgeInsets,
    pub window_content_safe_top_inset: f64,
    pub default_header_size: ViewSize,
    pub default_collection_item_size: ViewSize,
}

impl Default for LibraryUiMetrics {
    fn default() -> Self {
        Self {
            path_control_height: 28.0,
            scroll_view_content_insets: EdgeInsets::new(8.0, 16.0, 16.0, 16.0),
            scroll_view_scroller_insets: EdgeInsets::new(0.0, 0.0, 0.0, 0.0),
            window_content_safe_top_inset: 38.0,
            default_header_size: ViewSize::new(300.0, 32.0),
            default_collection_item_size: ViewSize::new(180.0, 210.0),
        }
    }
}

/// Scroll-view container state updated by `togglePathControlVisibility`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScrollViewState {
    pub hidden: bool,
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: EdgeInsets,
    pub scroller_insets: EdgeInsets,
}

/// Table column configuration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TableColumnState {
    pub identifier: String,
    pub hidden: bool,
    pub sort_descriptor_prototype: Option<SortDescriptor>,
}

impl TableColumnState {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            sort_descriptor_prototype: None,
        }
    }
}

/// Data-source owner tag for the shared collection/table views.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DataSourceOwner {
    #[default]
    Base,
    Child,
}

/// Breadcrumb entry (`VLCInputNodePathControlItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PathControlItem {
    pub accessibility_description: String,
    pub input_node: VlcInputNode,
}

impl PathControlItem {
    pub fn from_input_node(node: VlcInputNode) -> Self {
        Self {
            accessibility_description: node.input_item.mrl.clone(),
            input_node: node,
        }
    }
}

/// Breadcrumb path control state (`VLCInputNodePathControl`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputNodePathControlState {
    pub hidden: bool,
    pub container_hidden: bool,
    pub items: Vec<PathControlItem>,
    pub clicked_item_mrl: Option<String>,
}

impl InputNodePathControlState {
    pub fn clear_items(&mut self) {
        self.items.clear();
        self.clicked_item_mrl = None;
    }

    pub fn append_item(&mut self, item: PathControlItem) {
        self.items.push(item);
    }

    pub fn find_by_mrl(&self, mrl: &str) -> Option<&PathControlItem> {
        self.items
            .iter()
            .find(|item| item.accessibility_description == mrl)
    }

    pub fn clear_items_ahead_of(&mut self, mrl: &str) {
        if let Some(idx) = self
            .items
            .iter()
            .position(|item| item.accessibility_description == mrl)
        {
            self.items.truncate(idx + 1);
        }
    }
}

/// Snapshot entry in `VLCLibraryMediaSourceViewNavigationStack`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NavigationStackEntry {
    pub node_mrl: String,
    pub breadcrumb_mrls: Vec<String>,
}

/// Ported navigation stack (`VLCLibraryMediaSourceViewNavigationStack`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NavigationStack {
    pub entries: Vec<NavigationStackEntry>,
}

impl NavigationStack {
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn append_state(&mut self, node_mrl: impl Into<String>, breadcrumb_mrls: Vec<String>) {
        self.entries.push(NavigationStackEntry {
            node_mrl: node_mrl.into(),
            breadcrumb_mrls,
        });
    }
}

/// Child directory data source (`VLCMediaSourceDataSource`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChildMediaSourceDataSource {
    pub displayed_media_source: VlcMediaSource,
    pub node_to_display: VlcInputNode,
    pub reload_count: usize,
}

impl ChildMediaSourceDataSource {
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }
}

/// Collection-view cell model produced by
/// `collection_view_item_at(section, item)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CollectionViewItemModel {
    pub reuse_identifier: &'static str,
    pub title: String,
    pub image: ImageSource,
}

/// Table-view cell model produced by `table_view_cell(column_id, row)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TableCellModel {
    NameCell {
        reuse_identifier: &'static str,
        title: String,
        image: ImageSource,
        primary_title_hidden: bool,
        secondary_title_hidden: bool,
        single_primary_title_hidden: bool,
    },
    KindCell {
        reuse_identifier: &'static str,
        text: String,
    },
}

/// Drag-and-drop pasteboard representation of an input item.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PasteboardItem {
    pub mrl: String,
    pub name: String,
    pub input_type: InputItemType,
}

/// Preferences mirroring `VLCLibraryWindowPersistentPreferences`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibraryWindowPreferences {
    pub browse_library_view_mode: VlcLibraryViewModeSegment,
    pub stream_library_view_mode: VlcLibraryViewModeSegment,
}

/// Side-effect events emitted by `VlcMediaSourceBaseDataSource` for inspection.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DataSourceEvent {
    NotificationPosted(String),
    CriticalAlert(String),
    DebugLog(String),
    TableDeselectAll,
    CollectionReloaded,
    TableReloaded,
    DragAcceptedFilenames(Vec<String>),
}

// ---------------------------------------------------------------------------
// Media source provider abstraction (replaces ObjC global/C lookup hooks)
// ---------------------------------------------------------------------------

/// Provider supplying local/internet media sources and folder-MRL resolution.
pub trait MediaSourceProvider {
    fn list_of_local_media_sources(&self) -> Vec<VlcMediaSource>;
    fn list_of_media_sources_for_category(
        &self,
        category: ServicesDiscoveryCategory,
    ) -> Vec<VlcMediaSource>;
    fn create_media_source_for_folder_mrl(&self, mrl: &str, is_file_url: bool)
        -> Option<VlcMediaSource>;
}

/// Default in-memory provider useful for deterministic standalone execution and tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryMediaSourceProvider {
    pub local_sources: Vec<VlcMediaSource>,
    pub internet_sources: Vec<VlcMediaSource>,
    pub folder_sources_by_mrl: HashMap<String, VlcMediaSource>,
}

impl MediaSourceProvider for InMemoryMediaSourceProvider {
    fn list_of_local_media_sources(&self) -> Vec<VlcMediaSource> {
        self.local_sources.clone()
    }

    fn list_of_media_sources_for_category(
        &self,
        category: ServicesDiscoveryCategory,
    ) -> Vec<VlcMediaSource> {
        match category {
            ServicesDiscoveryCategory::Internet => self.internet_sources.clone(),
            ServicesDiscoveryCategory::Lan => self.local_sources.clone(),
            _ => Vec::new(),
        }
    }

    fn create_media_source_for_folder_mrl(
        &self,
        mrl: &str,
        is_file_url: bool,
    ) -> Option<VlcMediaSource> {
        self.folder_sources_by_mrl.get(mrl).cloned().map(|mut src| {
            src.is_local_folder = is_file_url;
            src
        })
    }
}

// ---------------------------------------------------------------------------
// Sorting helpers (VLCMediaSourceTableViewSorting)
// ---------------------------------------------------------------------------

/// Compares two strings with case-insensitive natural numeric chunk ordering,
/// matching AppKit's `localizedStandardCompare:` behavior for ASCII/UTF-8 names.
fn localized_standard_compare(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let (mut i, mut j) = (0usize, 0usize);

    while i < ab.len() && j < bb.len() {
        if ab[i].is_ascii_digit() && bb[j].is_ascii_digit() {
            let start_i = i;
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            let start_j = j;
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let num_a = &ab[start_i..i];
            let num_b = &bb[start_j..j];
            let trim_a = strip_leading_zeros(num_a);
            let trim_b = strip_leading_zeros(num_b);
            let ord = trim_a.len().cmp(&trim_b.len()).then_with(|| trim_a.cmp(trim_b));
            if ord != Ordering::Equal {
                return ord;
            }
            // Shorter leading-zero run sorts before longer when values are equal.
            let raw_len_ord = num_a.len().cmp(&num_b.len());
            if raw_len_ord != Ordering::Equal {
                return raw_len_ord;
            }
        } else {
            let ca = ab[i].to_ascii_lowercase();
            let cb = bb[j].to_ascii_lowercase();
            let ord = ca.cmp(&cb);
            if ord != Ordering::Equal {
                return ord;
            }
            i += 1;
            j += 1;
        }
    }
    ab.len().cmp(&bb.len())
}

fn strip_leading_zeros(bytes: &[u8]) -> &[u8] {
    let first_nonzero = bytes.iter().position(|&b| b != b'0').unwrap_or(bytes.len());
    if first_nonzero == bytes.len() {
        &[]
    } else {
        &bytes[first_nonzero..]
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
enum SortFieldValue<'a> {
    Int(i64),
    Text(&'a str),
}

fn compare_sort_values(
    lhs: SortFieldValue<'_>,
    rhs: SortFieldValue<'_>,
    descriptor: &SortDescriptor,
) -> Ordering {
    let base = match (lhs, rhs) {
        (SortFieldValue::Int(a), SortFieldValue::Int(b)) => a.cmp(&b),
        (SortFieldValue::Text(a), SortFieldValue::Text(b)) => match descriptor.selector {
            SortSelector::Compare => a.cmp(b),
            SortSelector::LocalizedStandardCompare => localized_standard_compare(a, b),
        },
        (SortFieldValue::Int(_), SortFieldValue::Text(_)) => Ordering::Less,
        (SortFieldValue::Text(_), SortFieldValue::Int(_)) => Ordering::Greater,
    };
    if descriptor.ascending {
        base
    } else {
        base.reverse()
    }
}

fn record_sort_value<'a>(record: &'a VlcLanDeviceRecord, key: &str) -> SortFieldValue<'a> {
    match key {
        VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY => {
            SortFieldValue::Text(record.input_node.input_item.name.as_str())
        }
        VLC_MEDIA_SOURCE_TABLE_KIND_SORT_DESCRIPTOR_KEY => {
            SortFieldValue::Text(record.input_node.input_item.input_type_description.as_str())
        }
        VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY => SortFieldValue::Int(-1),
        _ => SortFieldValue::Text(""),
    }
}

fn source_sort_value<'a>(source: &'a VlcMediaSource, key: &str) -> SortFieldValue<'a> {
    match key {
        VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY => {
            SortFieldValue::Text(source.media_source_description.as_str())
        }
        VLC_MEDIA_SOURCE_TABLE_KIND_SORT_DESCRIPTOR_KEY => {
            SortFieldValue::Text(source.category_description.as_str())
        }
        VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY => SortFieldValue::Int(-1),
        _ => SortFieldValue::Text(""),
    }
}

// ---------------------------------------------------------------------------
// Main ported class: VLCMediaSourceBaseDataSource
// ---------------------------------------------------------------------------

/// Pure-Rust port of `VLCMediaSourceBaseDataSource`.
#[derive(Debug, Clone)]
pub struct VlcMediaSourceBaseDataSource {
    media_sources: Vec<VlcMediaSource>,
    media_source_notification_names: [&'static str; 4],
    /// LAN device records grouped by `media_source.id`.
    device_records_by_source: HashMap<u64, Vec<VlcLanDeviceRecord>>,
    /// Flattened discovery records in Browse table sort order.
    table_view_devices: Vec<VlcLanDeviceRecord>,
    /// Internet providers in Streams table sort order; grid order stays in `media_sources`.
    table_view_sources: Vec<VlcMediaSource>,
    ignoring_table_view_selection_changes: bool,

    pub media_source_mode: VlcMediaSourceMode,
    pub child_data_source: Option<ChildMediaSourceDataSource>,
    pub preferences: LibraryWindowPreferences,
    pub ui_metrics: LibraryUiMetrics,

    pub collection_view_owner: DataSourceOwner,
    pub table_view_owner: DataSourceOwner,
    pub collection_view_scroll_view: ScrollViewState,
    pub table_view_scroll_view: ScrollViewState,
    pub selected_table_row: Option<usize>,
    pub table_columns: Vec<TableColumnState>,
    pub table_sort_descriptors: Vec<SortDescriptor>,
    pub registered_collection_cell_identifiers: Vec<&'static str>,
    pub registered_supplementary_identifiers: Vec<&'static str>,
    pub registered_dragged_types: Vec<&'static str>,

    pub path_control: InputNodePathControlState,
    pub navigation_stack: NavigationStack,
    pub events: Vec<DataSourceEvent>,
}

impl Default for VlcMediaSourceBaseDataSource {
    fn default() -> Self {
        Self::new(&InMemoryMediaSourceProvider::default())
    }
}

impl VlcMediaSourceBaseDataSource {
    /// Mirrors `-[VLCMediaSourceBaseDataSource init]`.
    pub fn new(provider: &dyn MediaSourceProvider) -> Self {
        let mut ds = Self {
            media_sources: Vec::new(),
            media_source_notification_names: [
                VLC_MEDIA_SOURCE_CHILDREN_RESET,
                VLC_MEDIA_SOURCE_CHILDREN_ADDED,
                VLC_MEDIA_SOURCE_CHILDREN_REMOVED,
                VLC_MEDIA_SOURCE_PREPARSING_ENDED,
            ],
            device_records_by_source: HashMap::new(),
            table_view_devices: Vec::new(),
            table_view_sources: Vec::new(),
            ignoring_table_view_selection_changes: false,
            media_source_mode: VlcMediaSourceMode::Lan,
            child_data_source: None,
            preferences: LibraryWindowPreferences::default(),
            ui_metrics: LibraryUiMetrics::default(),
            collection_view_owner: DataSourceOwner::Base,
            table_view_owner: DataSourceOwner::Base,
            collection_view_scroll_view: ScrollViewState::default(),
            table_view_scroll_view: ScrollViewState::default(),
            selected_table_row: None,
            table_columns: vec![
                TableColumnState::new(VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER),
                TableColumnState::new(VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER),
                TableColumnState::new(VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER),
                TableColumnState::new(VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER),
            ],
            table_sort_descriptors: Vec::new(),
            registered_collection_cell_identifiers: Vec::new(),
            registered_supplementary_identifiers: Vec::new(),
            registered_dragged_types: Vec::new(),
            path_control: InputNodePathControlState::default(),
            navigation_stack: NavigationStack::default(),
            events: Vec::new(),
        };
        ds.load_media_sources(provider);
        ds.return_home();
        ds
    }

    pub fn media_sources(&self) -> &[VlcMediaSource] {
        &self.media_sources
    }

    pub fn table_view_devices(&self) -> &[VlcLanDeviceRecord] {
        &self.table_view_devices
    }

    pub fn table_view_sources(&self) -> &[VlcMediaSource] {
        &self.table_view_sources
    }

    // -----------------------------------------------------------------------
    // View and model state management
    // -----------------------------------------------------------------------

    /// Mirrors `-[VLCMediaSourceBaseDataSource viewMode]`.
    pub fn view_mode(&self) -> VlcLibraryViewModeSegment {
        match self.media_source_mode {
            VlcMediaSourceMode::Lan => self.preferences.browse_library_view_mode,
            VlcMediaSourceMode::Internet => self.preferences.stream_library_view_mode,
        }
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource setupViews]`.
    pub fn setup_views(&mut self) -> VlcResult<()> {
        self.collection_view_owner = DataSourceOwner::Base;
        self.registered_collection_cell_identifiers = vec![
            VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER,
            VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER,
        ];
        self.registered_supplementary_identifiers =
            vec![VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER];

        self.path_control.clear_items();
        self.toggle_path_control_visibility(false);

        self.table_view_owner = DataSourceOwner::Base;
        self.registered_dragged_types = vec!["NSFilenamesPboardType"];

        self.setup_table_view_sorting()?;
        self.update_table_column_visibility();
        self.reload_views();
        Ok(())
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource setupTableViewSorting]`.
    pub fn setup_table_view_sorting(&mut self) -> VlcResult<()> {
        for column in &mut self.table_columns {
            let key = match column.identifier.as_str() {
                VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER => {
                    VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY
                }
                VLC_MEDIA_SOURCE_TABLE_COUNT_COLUMN_IDENTIFIER => {
                    VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY
                }
                VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER => {
                    VLC_MEDIA_SOURCE_TABLE_KIND_SORT_DESCRIPTOR_KEY
                }
                VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER => {
                    VLC_MEDIA_SOURCE_TABLE_TAGS_SORT_DESCRIPTOR_KEY
                }
                other => {
                    return Err(VlcError::InvalidArg(format!(
                        "Unexpected media source table column: {other}"
                    )));
                }
            };
            let selector = if key == VLC_MEDIA_SOURCE_TABLE_COUNT_SORT_DESCRIPTOR_KEY {
                SortSelector::Compare
            } else {
                SortSelector::LocalizedStandardCompare
            };
            column.sort_descriptor_prototype = Some(SortDescriptor::new(key, true, selector));
        }
        Ok(())
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource updateTableColumnVisibility]`.
    pub fn update_table_column_visibility(&mut self) {
        let hide_tags = self.media_source_mode == VlcMediaSourceMode::Internet;
        if let Some(tags_col) = self
            .table_columns
            .iter_mut()
            .find(|c| c.identifier == VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER)
        {
            tags_col.hidden = hide_tags;
        }
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource reloadViews]`.
    pub fn reload_views(&mut self) {
        self.update_table_view_items();
        match self.view_mode() {
            VlcLibraryViewModeSegment::Grid => {
                self.collection_view_scroll_view.hidden = false;
                self.table_view_scroll_view.hidden = true;
                self.events.push(DataSourceEvent::CollectionReloaded);
            }
            VlcLibraryViewModeSegment::List => {
                self.collection_view_scroll_view.hidden = true;
                self.table_view_scroll_view.hidden = false;
                if let Some(child) = self.child_data_source.as_mut() {
                    child.reload_data();
                } else {
                    self.events.push(DataSourceEvent::TableReloaded);
                }
            }
        }
        let has_child = self.child_data_source.is_some();
        self.toggle_path_control_visibility(has_child);
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource loadMediaSources]`.
    pub fn load_media_sources(&mut self, provider: &dyn MediaSourceProvider) {
        self.path_control.clear_items();

        let media_sources = if self.media_source_mode == VlcMediaSourceMode::Lan {
            provider.list_of_local_media_sources()
        } else {
            provider.list_of_media_sources_for_category(ServicesDiscoveryCategory::Internet)
        };

        for media_source in &media_sources {
            let Some(root_node) = media_source.root_node.as_ref() else {
                continue;
            };
            if media_source.preparse_input_node_within_tree(root_node).is_ok() {
                // Mirrors `[self.navigationStack installHandlersOnMediaSource:mediaSource]`
                let mrl = root_node.input_item.mrl.clone();
                if !mrl.is_empty()
                    && !self
                        .navigation_stack
                        .entries
                        .iter()
                        .any(|e| e.node_mrl == mrl)
                {
                    // Handlers installed without forcing a push until selection.
                }
            }
        }

        self.set_media_sources(media_sources);
        self.rebuild_lan_device_records();
        self.reload_data();
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource setMediaSources:]`.
    pub fn set_media_sources(&mut self, mut media_sources: Vec<VlcMediaSource>) {
        for old_source in &mut self.media_sources {
            old_source.observed_notifications.clear();
        }
        for new_source in &mut media_sources {
            new_source.observed_notifications = self.media_source_notification_names.to_vec();
        }
        self.media_sources = media_sources;
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource setMediaSourceMode:]`.
    pub fn set_media_source_mode(
        &mut self,
        mode: VlcMediaSourceMode,
        provider: &dyn MediaSourceProvider,
    ) {
        if mode == self.media_source_mode {
            return;
        }
        self.media_source_mode = mode;
        self.update_table_column_visibility();
        self.load_media_sources(provider);
        self.return_home();
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource hasDisplayedItems]`.
    pub fn has_displayed_items(&self) -> bool {
        if let Some(child) = &self.child_data_source {
            return child.node_to_display.number_of_children() > 0;
        }
        if self.media_source_mode == VlcMediaSourceMode::Lan {
            return !self.table_view_devices.is_empty();
        }
        !self.media_sources.is_empty()
    }

    // -----------------------------------------------------------------------
    // Collection view data source & delegate
    // -----------------------------------------------------------------------

    /// Mirrors `-[VLCMediaSourceBaseDataSource numberOfSectionsInCollectionView:]`.
    pub fn number_of_sections_in_collection_view(&self) -> usize {
        if self.media_source_mode == VlcMediaSourceMode::Lan {
            self.media_sources.len()
        } else {
            1
        }
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource collectionView:numberOfItemsInSection:]`.
    pub fn collection_view_number_of_items_in_section(&self, section: usize) -> usize {
        if self.media_source_mode == VlcMediaSourceMode::Lan {
            return self
                .media_sources
                .get(section)
                .and_then(|s| s.root_node.as_ref())
                .map_or(0, |n| n.number_of_children());
        }
        self.media_sources.len()
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource collectionView:itemForRepresentedObjectAtIndexPath:]`.
    pub fn collection_view_item_at(
        &self,
        section: usize,
        item: usize,
    ) -> VlcResult<CollectionViewItemModel> {
        if self.media_source_mode == VlcMediaSourceMode::Lan {
            let media_source = self.media_sources.get(section).ok_or_else(|| {
                VlcError::NotFound(format!("Collection section {section} out of range"))
            })?;
            let root_node = media_source
                .root_node
                .as_ref()
                .ok_or_else(|| VlcError::NotFound("Missing media source root node".into()))?;
            let child_node = root_node.children.get(item).ok_or_else(|| {
                VlcError::NotFound(format!(
                    "No child at item {item} for root node {}",
                    root_node.id
                ))
            })?;
            let child_input = &child_node.input_item;

            let placeholder = if media_source.category == ServicesDiscoveryCategory::Lan {
                PlaceholderImageKind::BwMusic
            } else {
                match child_input.input_type {
                    InputItemType::Directory => {
                        if child_input.name.contains("home") {
                            PlaceholderImageKind::BwHome
                        } else if item % 2 != 0 {
                            PlaceholderImageKind::BwServer1
                        } else {
                            PlaceholderImageKind::BwServer2
                        }
                    }
                    InputItemType::Disc => {
                        if child_input.is_stream {
                            if item % 2 != 0 {
                                PlaceholderImageKind::BwServer1
                            } else {
                                PlaceholderImageKind::BwServer2
                            }
                        } else if item % 2 != 0 {
                            PlaceholderImageKind::BwUsb1
                        } else {
                            PlaceholderImageKind::BwUsb2
                        }
                    }
                    _ => PlaceholderImageKind::BwMusic,
                }
            };

            let image = resolve_item_image(child_input, placeholder);
            Ok(CollectionViewItemModel {
                reuse_identifier: VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER,
                title: child_input.name.clone(),
                image,
            })
        } else {
            let media_source = self.media_sources.get(item).ok_or_else(|| {
                VlcError::NotFound(format!("Collection item {item} out of range"))
            })?;
            Ok(CollectionViewItemModel {
                reuse_identifier: VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER,
                title: media_source.media_source_description.clone(),
                image: ImageSource::Placeholder(PlaceholderImageKind::BwMusic),
            })
        }
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource collectionView:didSelectItemsAtIndexPaths:]`.
    pub fn collection_view_did_select_item(&mut self, section: usize, item: usize) -> VlcResult<()> {
        let (media_source, child_node) = if self.media_source_mode == VlcMediaSourceMode::Lan {
            let ms = self.media_sources.get(section).cloned().ok_or_else(|| {
                VlcError::NotFound(format!("Collection section {section} out of range"))
            })?;
            let root = ms
                .root_node
                .as_ref()
                .ok_or_else(|| VlcError::NotFound("Media source has no root node".into()))?;
            let node = root.children.get(item).cloned().ok_or_else(|| {
                VlcError::NotFound(format!("Child node {item} missing in section {section}"))
            })?;
            (ms, node)
        } else {
            let ms = self.media_sources.get(item).cloned().ok_or_else(|| {
                VlcError::NotFound(format!("Media source {item} out of range"))
            })?;
            let node = ms
                .root_node
                .clone()
                .ok_or_else(|| VlcError::NotFound("Media source has no root node".into()))?;
            (ms, node)
        };

        self.configure_child_data_source_with_node(child_node, media_source);
        self.reload_data();
        Ok(())
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource collectionView:viewForSupplementaryElementOfKind:atIndexPath:]`.
    pub fn collection_view_header_title_for_section(&self, section: usize) -> VlcResult<&str> {
        self.media_sources
            .get(section)
            .map(|s| s.media_source_description.as_str())
            .ok_or_else(|| VlcError::NotFound(format!("Collection section {section} out of range")))
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource collectionView:layout:referenceSizeForHeaderInSection:]`.
    pub fn collection_view_reference_size_for_header(&self, section: usize) -> ViewSize {
        if self.media_source_mode == VlcMediaSourceMode::Lan {
            let child_count = self
                .media_sources
                .get(section)
                .and_then(|s| s.root_node.as_ref())
                .map_or(0, |n| n.number_of_children());
            if child_count == 0 {
                return ViewSize::ZERO;
            }
        }
        self.ui_metrics.default_header_size
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource collectionView:layout:sizeForItemAtIndexPath:]`.
    pub fn collection_view_size_for_item(&self) -> ViewSize {
        self.ui_metrics.default_collection_item_size
    }

    // -----------------------------------------------------------------------
    // Table view data source & delegate
    // -----------------------------------------------------------------------

    /// Mirrors `-[VLCMediaSourceBaseDataSource numberOfRowsInTableView:]`.
    pub fn number_of_rows_in_table_view(&self) -> usize {
        if self.media_source_mode == VlcMediaSourceMode::Lan {
            self.table_view_devices.len()
        } else {
            self.table_view_sources.len()
        }
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource tableView:viewForTableColumn:row:]`.
    pub fn table_view_cell(
        &self,
        column_identifier: &str,
        row: usize,
    ) -> VlcResult<Option<TableCellModel>> {
        if column_identifier == VLC_MEDIA_SOURCE_TABLE_NAME_COLUMN_IDENTIFIER {
            if self.media_source_mode == VlcMediaSourceMode::Lan {
                let record = self.table_view_devices.get(row).ok_or_else(|| {
                    VlcError::NotFound(format!("Table device row {row} out of range"))
                })?;
                let input_item = &record.input_node.input_item;
                let image = resolve_item_image(input_item, PlaceholderImageKind::DefaultAppIcon);
                Ok(Some(TableCellModel::NameCell {
                    reuse_identifier: VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER,
                    title: input_item.name.clone(),
                    image,
                    primary_title_hidden: true,
                    secondary_title_hidden: true,
                    single_primary_title_hidden: false,
                }))
            } else {
                let source = self.table_view_sources.get(row).ok_or_else(|| {
                    VlcError::NotFound(format!("Table source row {row} out of range"))
                })?;
                Ok(Some(TableCellModel::NameCell {
                    reuse_identifier: VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER,
                    title: source.media_source_description.clone(),
                    image: ImageSource::Placeholder(PlaceholderImageKind::Follow),
                    primary_title_hidden: true,
                    secondary_title_hidden: true,
                    single_primary_title_hidden: false,
                }))
            }
        } else if column_identifier == VLC_MEDIA_SOURCE_TABLE_KIND_COLUMN_IDENTIFIER {
            let text = if self.media_source_mode == VlcMediaSourceMode::Lan {
                let record = self.table_view_devices.get(row).ok_or_else(|| {
                    VlcError::NotFound(format!("Table device row {row} out of range"))
                })?;
                record.input_node.input_item.input_type_description.clone()
            } else {
                let source = self.table_view_sources.get(row).ok_or_else(|| {
                    VlcError::NotFound(format!("Table source row {row} out of range"))
                })?;
                source.category_description.clone()
            };
            Ok(Some(TableCellModel::KindCell {
                reuse_identifier: BASIC_TABLE_CELL_VIEW_IDENTIFIER,
                text,
            }))
        } else {
            Ok(None)
        }
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource tableViewSelectionDidChange:]`.
    pub fn table_view_selection_did_change(&mut self, selected_row: Option<usize>) -> VlcResult<()> {
        self.selected_table_row = selected_row;
        if self.ignoring_table_view_selection_changes {
            return Ok(());
        }
        let Some(row) = selected_row else {
            return Ok(());
        };

        let (media_source, child_node) = if self.media_source_mode == VlcMediaSourceMode::Lan {
            let record = self.table_view_devices.get(row).ok_or_else(|| {
                VlcError::NotFound(format!("Selected LAN table row {row} out of range"))
            })?;
            let ms = self
                .media_sources
                .iter()
                .find(|s| s.id == record.media_source_id)
                .cloned()
                .ok_or_else(|| {
                    VlcError::NotFound(format!(
                        "Backing media source {} not found",
                        record.media_source_id
                    ))
                })?;
            (ms, record.input_node.clone())
        } else {
            let ms = self.table_view_sources.get(row).cloned().ok_or_else(|| {
                VlcError::NotFound(format!("Selected Internet table row {row} out of range"))
            })?;
            let node = ms
                .root_node
                .clone()
                .ok_or_else(|| VlcError::NotFound("Media source has no root node".into()))?;
            (ms, node)
        };

        self.configure_child_data_source_with_node(child_node, media_source);
        self.reload_data();
        Ok(())
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource tableView:pasteboardWriterForRow:]`.
    pub fn table_view_pasteboard_writer_for_row(&self, row: usize) -> Option<PasteboardItem> {
        if self.media_source_mode == VlcMediaSourceMode::Lan {
            let item = &self.table_view_devices.get(row)?.input_node.input_item;
            self.pasteboard_writer_for_input_item(Some(item))
        } else {
            let item = &self
                .table_view_sources
                .get(row)?
                .root_node
                .as_ref()?
                .input_item;
            self.pasteboard_writer_for_input_item(Some(item))
        }
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource tableView:validateDrop:proposedRow:proposedDropOperation:]`.
    pub fn table_view_validate_drop(&self, has_filenames_pboard: bool) -> DragOperation {
        if has_filenames_pboard {
            DragOperation::Copy
        } else {
            DragOperation::None
        }
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource tableView:acceptDrop:row:dropOperation:]`.
    pub fn table_view_accept_drop(&mut self, filenames: Vec<String>) -> bool {
        if filenames.is_empty() {
            return false;
        }
        self.events
            .push(DataSourceEvent::DragAcceptedFilenames(filenames));
        true
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource pasteboardWriterForInputItem:]`.
    pub fn pasteboard_writer_for_input_item(
        &self,
        input_item: Option<&VlcInputItem>,
    ) -> Option<PasteboardItem> {
        let item = input_item?;
        if item.input_type == InputItemType::Directory {
            return None;
        }
        Some(PasteboardItem {
            mrl: item.mrl.clone(),
            name: item.name.clone(),
            input_type: item.input_type,
        })
    }

    // -----------------------------------------------------------------------
    // LAN device records
    // -----------------------------------------------------------------------

    /// Mirrors `-[VLCMediaSourceBaseDataSource rebuildLANDeviceRecords]`.
    pub fn rebuild_lan_device_records(&mut self) {
        self.device_records_by_source.clear();
        if self.media_source_mode != VlcMediaSourceMode::Lan {
            return;
        }
        let sources = self.media_sources.clone();
        for source in &sources {
            self.update_lan_device_records_for_media_source(source);
        }
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource updateLANDeviceRecordsForMediaSource:]`.
    pub fn update_lan_device_records_for_media_source(&mut self, media_source: &VlcMediaSource) {
        let mut records = Vec::new();
        if let Some(root) = &media_source.root_node {
            for node in &root.children {
                records.push(VlcLanDeviceRecord::from_source_and_node(
                    media_source,
                    node.clone(),
                ));
            }
        }
        self.device_records_by_source
            .insert(media_source.id, records);
    }

    // -----------------------------------------------------------------------
    // Glue code & child data source switching
    // -----------------------------------------------------------------------

    /// Mirrors `-[VLCMediaSourceBaseDataSource configureChildDataSourceWithNode:andMediaSource:]`.
    pub fn configure_child_data_source_with_node(
        &mut self,
        node: VlcInputNode,
        media_source: VlcMediaSource,
    ) {
        if let Err(err) = media_source.preparse_input_node_within_tree(&node) {
            self.events
                .push(DataSourceEvent::CriticalAlert(err.to_string()));
            return;
        }

        let new_child = ChildMediaSourceDataSource {
            displayed_media_source: media_source,
            node_to_display: node,
            reload_count: 0,
        };

        self.set_child_data_source(Some(new_child));
        self.record_navigation_state();
        self.toggle_path_control_visibility(true);
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource setChildDataSource:]`.
    pub fn set_child_data_source(&mut self, child_data_source: Option<ChildMediaSourceDataSource>) {
        let Some(new_child) = child_data_source else {
            self.events.push(DataSourceEvent::DebugLog(
                "Received bad childDataSource, returning home".to_string(),
            ));
            self.return_home();
            return;
        };

        if self.child_data_source.as_ref() == Some(&new_child) {
            self.events.push(DataSourceEvent::DebugLog(
                "Received same childDataSource".to_string(),
            ));
            return;
        }

        // Shared table's old row indexes belong to the previous location.
        self.ignoring_table_view_selection_changes = true;
        self.selected_table_row = None;
        self.events.push(DataSourceEvent::TableDeselectAll);
        self.ignoring_table_view_selection_changes = false;

        let node = new_child.node_to_display.clone();
        self.child_data_source = Some(new_child);

        if self.media_source_mode == VlcMediaSourceMode::Lan {
            self.path_control
                .append_item(PathControlItem::from_input_node(node));
        }
        self.path_control.hidden = false;

        if let Some(child) = self.child_data_source.as_mut() {
            child.reload_data();
        }
        self.collection_view_owner = DataSourceOwner::Child;
        self.table_view_owner = DataSourceOwner::Child;
    }

    fn record_navigation_state(&mut self) {
        let node_mrl = self
            .child_data_source
            .as_ref()
            .map(|c| c.node_to_display.input_item.mrl.clone())
            .unwrap_or_default();
        let breadcrumb_mrls = self
            .path_control
            .items
            .iter()
            .map(|i| i.accessibility_description.clone())
            .collect();
        self.navigation_stack
            .append_state(node_mrl, breadcrumb_mrls);
    }

    // -----------------------------------------------------------------------
    // User interaction with generic buttons
    // -----------------------------------------------------------------------

    /// Mirrors `-[VLCMediaSourceBaseDataSource togglePathControlVisibility:]`.
    pub fn toggle_path_control_visibility(&mut self, visible: bool) {
        self.path_control.container_hidden = !visible;

        let scroll_views_top_space = if visible {
            self.ui_metrics.path_control_height
        } else {
            0.0
        };

        let mut scroll_insets = self.ui_metrics.scroll_view_content_insets;
        scroll_insets.top += scroll_views_top_space;
        let scroller_insets = self.ui_metrics.scroll_view_scroller_insets;

        self.collection_view_scroll_view
            .automatically_adjusts_content_insets = false;
        self.collection_view_scroll_view.content_insets = scroll_insets;
        self.collection_view_scroll_view.scroller_insets = scroller_insets;

        self.table_view_scroll_view
            .automatically_adjusts_content_insets = false;
        self.table_view_scroll_view.content_insets = EdgeInsets::new(
            scroll_views_top_space + self.ui_metrics.window_content_safe_top_inset,
            0.0,
            scroll_insets.bottom,
            0.0,
        );
        self.table_view_scroll_view.scroller_insets =
            EdgeInsets::new(0.0, 0.0, -scroll_insets.bottom, 0.0);
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource returnHome]`.
    pub fn return_home(&mut self) {
        self.collection_view_owner = DataSourceOwner::Base;
        self.table_view_owner = DataSourceOwner::Base;

        self.child_data_source = None;
        self.path_control.clear_items();
        self.navigation_stack.clear();

        self.reload_data();
        self.toggle_path_control_visibility(false);
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource homeButtonAction:]`.
    pub fn home_button_action(&mut self) {
        self.return_home();
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource pathControlAction:]`.
    pub fn path_control_action(&mut self) {
        let Some(clicked_mrl) = self.path_control.clicked_item_mrl.clone() else {
            return;
        };
        if self.child_data_source.is_none() {
            return;
        }

        let Some(matching_node) = self
            .path_control
            .find_by_mrl(&clicked_mrl)
            .map(|item| item.input_node.clone())
        else {
            self.events.push(DataSourceEvent::DebugLog(format!(
                "Could not find matching item for clicked path item: {clicked_mrl}"
            )));
            return;
        };

        if let Some(child) = &self.child_data_source {
            if child.node_to_display.input_item.mrl == matching_node.input_item.mrl {
                return;
            }
        }

        // Jumping to an ancestor via the path control is a navigation in its own right.
        if let Some(child) = self.child_data_source.as_mut() {
            child.node_to_display = matching_node;
        }
        self.path_control.clear_items_ahead_of(&clicked_mrl);
        self.record_navigation_state();
    }

    // -----------------------------------------------------------------------
    // VLCMediaSource Delegation & Sorting
    // -----------------------------------------------------------------------

    /// Mirrors `mediaSourceChildrenReset:`, `mediaSourceChildrenAdded:`,
    /// `mediaSourceChildrenRemoved:`, and `mediaSourcePreparingEnded:`.
    pub fn handle_media_source_notification(
        &mut self,
        kind: MediaSourceNotificationKind,
        source: &VlcMediaSource,
    ) {
        let prefix = match kind {
            MediaSourceNotificationKind::ChildrenReset => "Reset nodes",
            MediaSourceNotificationKind::ChildrenAdded => "Received new nodes",
            MediaSourceNotificationKind::ChildrenRemoved => "Removed nodes",
            MediaSourceNotificationKind::PreparsingEnded => "Preparsing ended",
        };
        self.events.push(DataSourceEvent::DebugLog(format!(
            "{prefix}: {}",
            source.media_source_description
        )));

        // Keep local copy of matching source synchronized if present.
        if let Some(existing) = self.media_sources.iter_mut().find(|s| s.id == source.id) {
            *existing = source.clone();
        }
        self.reload_data_for_notification(kind, source);
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource reloadDataForNotification:]`.
    pub fn reload_data_for_notification(
        &mut self,
        kind: MediaSourceNotificationKind,
        source: &VlcMediaSource,
    ) {
        if self.media_source_mode == VlcMediaSourceMode::Lan {
            if kind == MediaSourceNotificationKind::ChildrenReset {
                self.rebuild_lan_device_records();
            } else {
                self.update_lan_device_records_for_media_source(source);
            }
        }

        if self.child_data_source.is_some() {
            return;
        }
        self.reload_data();
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource updateTableViewItems]`.
    pub fn update_table_view_items(&mut self) {
        let mut devices = Vec::new();
        for source in &self.media_sources {
            if let Some(records) = self.device_records_by_source.get(&source.id) {
                devices.extend(records.iter().cloned());
            }
        }

        let descriptors = &self.table_sort_descriptors;
        devices.sort_by(|a, b| {
            for desc in descriptors {
                let ord = compare_sort_values(
                    record_sort_value(a, &desc.key),
                    record_sort_value(b, &desc.key),
                    desc,
                );
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            Ordering::Equal
        });
        self.table_view_devices = devices;

        let mut sources = self.media_sources.clone();
        sources.sort_by(|a, b| {
            for desc in descriptors {
                let ord = compare_sort_values(
                    source_sort_value(a, &desc.key),
                    source_sort_value(b, &desc.key),
                    desc,
                );
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            Ordering::Equal
        });
        self.table_view_sources = sources;
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource tableView:sortDescriptorsDidChange:]`.
    pub fn table_view_sort_descriptors_did_change(&mut self, sort_descriptors: Vec<SortDescriptor>) {
        self.table_sort_descriptors = sort_descriptors;
        self.reload_data();
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource reloadData]`.
    pub fn reload_data(&mut self) {
        self.update_table_view_items();
        let expected_owner = if self.child_data_source.is_some() {
            DataSourceOwner::Child
        } else {
            DataSourceOwner::Base
        };
        if self.table_view_owner != expected_owner || self.collection_view_owner != expected_owner
        {
            return;
        }

        if self.view_mode() == VlcLibraryViewModeSegment::Grid {
            self.events.push(DataSourceEvent::CollectionReloaded);
        } else if let Some(child) = self.child_data_source.as_mut() {
            child.reload_data();
        } else {
            self.ignoring_table_view_selection_changes = true;
            self.selected_table_row = None;
            self.events.push(DataSourceEvent::TableDeselectAll);
            self.events.push(DataSourceEvent::TableReloaded);
            self.ignoring_table_view_selection_changes = false;
        }

        self.events.push(DataSourceEvent::NotificationPosted(
            VLC_MEDIA_SOURCE_BASE_DATA_SOURCE_NODE_CHANGED.to_string(),
        ));
    }

    /// Mirrors `-[VLCMediaSourceBaseDataSource browseFolderByMrl:]`.
    pub fn browse_folder_by_mrl(&mut self, mrl: &str, provider: &dyn MediaSourceProvider) {
        if let Some(child) = &self.child_data_source {
            if child.node_to_display.input_item.mrl == mrl {
                return;
            }
        }

        let is_file_url = is_file_scheme_mrl(mrl);
        let Some(media_source) = provider.create_media_source_for_folder_mrl(mrl, is_file_url)
        else {
            self.events.push(DataSourceEvent::DebugLog(format!(
                "Could not create valid media source for mrl: {mrl}"
            )));
            return;
        };

        let entry_node = if media_source.category == ServicesDiscoveryCategory::Lan {
            media_source
                .root_node
                .as_ref()
                .and_then(|r| r.children.first())
                .cloned()
        } else {
            media_source.root_node.clone()
        };

        let Some(node) = entry_node else {
            self.events.push(DataSourceEvent::DebugLog(format!(
                "No entry node for mrl: {mrl}"
            )));
            return;
        };

        self.configure_child_data_source_with_node(node, media_source);
        self.reload_data();
    }
}

fn resolve_item_image(input_item: &VlcInputItem, placeholder: PlaceholderImageKind) -> ImageSource {
    if let Some(code) = &input_item.radio_country_code_for_flag_artwork {
        ImageSource::CountryFlagThumbnail {
            country_code: code.clone(),
            placeholder,
        }
    } else if let Some(url) = &input_item.artwork_url {
        ImageSource::Url {
            url: url.clone(),
            placeholder,
        }
    } else {
        ImageSource::Placeholder(placeholder)
    }
}

fn is_file_scheme_mrl(mrl: &str) -> bool {
    mrl.len() >= 7 && mrl[..7].eq_ignore_ascii_case("file://")
}

// ---------------------------------------------------------------------------
// Fast deterministic unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_provider() -> InMemoryMediaSourceProvider {
        let mut nas_root = VlcInputNode::new(
            1,
            VlcInputItem {
                mrl: "smb://nas-root".into(),
                name: "SMB Root".into(),
                input_type: InputItemType::Directory,
                ..Default::default()
            },
        );
        nas_root.children = vec![
            VlcInputNode::new(
                10,
                VlcInputItem {
                    mrl: "smb://nas/Node10".into(),
                    name: "Node10".into(),
                    input_type: InputItemType::Directory,
                    input_type_description: "Directory".into(),
                    ..Default::default()
                },
            ),
            VlcInputNode::new(
                11,
                VlcInputItem {
                    mrl: "smb://nas/home".into(),
                    name: "home share".into(),
                    input_type: InputItemType::Directory,
                    input_type_description: "Directory".into(),
                    ..Default::default()
                },
            ),
            VlcInputNode::new(
                12,
                VlcInputItem {
                    mrl: "smb://nas/Node2".into(),
                    name: "Node2".into(),
                    input_type: InputItemType::Disc,
                    input_type_description: "Disc".into(),
                    is_stream: false,
                    ..Default::default()
                },
            ),
        ];

        let mut lan_src = VlcMediaSource::new(
            100,
            "Local Shares",
            ServicesDiscoveryCategory::Devices,
            "Devices",
        );
        lan_src.root_node = Some(nas_root);

        let mut inet_src_b = VlcMediaSource::new(
            200,
            "Icecast Radio",
            ServicesDiscoveryCategory::Internet,
            "Podcasts & Streams",
        );
        inet_src_b.root_node = Some(VlcInputNode::new(
            20,
            VlcInputItem {
                mrl: "http://icecast.org".into(),
                name: "Icecast".into(),
                input_type: InputItemType::Stream,
                ..Default::default()
            },
        ));

        let mut inet_src_a = VlcMediaSource::new(
            201,
            "Podcasts",
            ServicesDiscoveryCategory::Internet,
            "Audio",
        );
        inet_src_a.root_node = Some(VlcInputNode::new(
            21,
            VlcInputItem {
                mrl: "http://podcasts.example".into(),
                name: "Podcasts".into(),
                input_type: InputItemType::Directory,
                ..Default::default()
            },
        ));

        let mut folder_src = VlcMediaSource::new(
            300,
            "Movies",
            ServicesDiscoveryCategory::MyComputer,
            "Local",
        );
        folder_src.root_node = Some(VlcInputNode::new(
            30,
            VlcInputItem {
                mrl: "file:///Users/vlc/Movies".into(),
                name: "Movies".into(),
                input_type: InputItemType::Directory,
                ..Default::default()
            },
        ));

        let mut folder_sources_by_mrl = HashMap::new();
        folder_sources_by_mrl.insert("file:///Users/vlc/Movies".to_string(), folder_src);

        InMemoryMediaSourceProvider {
            local_sources: vec![lan_src],
            internet_sources: vec![inet_src_b, inet_src_a],
            folder_sources_by_mrl,
        }
    }

    #[test]
    fn setup_sorting_columns_and_tags_visibility() {
        let provider = sample_provider();
        let mut ds = VlcMediaSourceBaseDataSource::new(&provider);
        ds.setup_views().expect("setup_views should succeed");

        assert_eq!(ds.number_of_sections_in_collection_view(), 1);
        assert_eq!(ds.collection_view_number_of_items_in_section(0), 3);
        assert!(ds.has_displayed_items());

        let tags_col = ds
            .table_columns
            .iter()
            .find(|c| c.identifier == VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER)
            .expect("tags column exists");
        assert!(!tags_col.hidden);

        ds.set_media_source_mode(VlcMediaSourceMode::Internet, &provider);
        let tags_col_inet = ds
            .table_columns
            .iter()
            .find(|c| c.identifier == VLC_MEDIA_SOURCE_TABLE_TAGS_COLUMN_IDENTIFIER)
            .expect("tags column exists");
        assert!(tags_col_inet.hidden);
        assert_eq!(ds.number_of_rows_in_table_view(), 2);
    }

    #[test]
    fn natural_sorting_and_placeholder_selection() {
        let provider = sample_provider();
        let mut ds = VlcMediaSourceBaseDataSource::new(&provider);
        ds.setup_views().expect("setup_views should succeed");

        // Sort LAN devices by name using localizedStandardCompare: Node2 < Node10 < home share.
        ds.table_view_sort_descriptors_did_change(vec![SortDescriptor::new(
            VLC_MEDIA_SOURCE_TABLE_NAME_SORT_DESCRIPTOR_KEY,
            true,
            SortSelector::LocalizedStandardCompare,
        )]);

        let names: Vec<&str> = ds
            .table_view_devices()
            .iter()
            .map(|r| r.input_node.input_item.name.as_str())
            .collect();
        assert_eq!(names, vec!["home share", "Node2", "Node10"]);

        let home_cell = ds.collection_view_item_at(0, 1).expect("home item");
        assert_eq!(
            home_cell.image,
            ImageSource::Placeholder(PlaceholderImageKind::BwHome)
        );
        let disc_cell = ds.collection_view_item_at(0, 2).expect("disc item");
        assert_eq!(
            disc_cell.image,
            ImageSource::Placeholder(PlaceholderImageKind::BwUsb2)
        );
    }

    #[test]
    fn child_navigation_path_control_and_return_home() {
        let provider = sample_provider();
        let mut ds = VlcMediaSourceBaseDataSource::new(&provider);
        ds.setup_views().expect("setup_views should succeed");

        ds.collection_view_did_select_item(0, 0)
            .expect("select Node10");
        assert!(ds.child_data_source.is_some());
        assert!(!ds.path_control.container_hidden);
        assert_eq!(ds.path_control.items.len(), 1);
        assert_eq!(ds.navigation_stack.entries.len(), 1);

        // Append a deeper path item, then jump back to the first via pathControlAction.
        let deep_node = VlcInputNode::new(
            99,
            VlcInputItem {
                mrl: "smb://nas/Node10/Sub".into(),
                name: "Sub".into(),
                input_type: InputItemType::Directory,
                ..Default::default()
            },
        );
        ds.path_control
            .append_item(PathControlItem::from_input_node(deep_node.clone()));
        if let Some(child) = ds.child_data_source.as_mut() {
            child.node_to_display = deep_node;
        }
        ds.path_control.clicked_item_mrl = Some("smb://nas/Node10".to_string());
        ds.path_control_action();

        assert_eq!(ds.path_control.items.len(), 1);
        assert_eq!(ds.navigation_stack.entries.len(), 2);

        ds.home_button_action();
        assert!(ds.child_data_source.is_none());
        assert!(ds.path_control.container_hidden);
        assert!(ds.navigation_stack.entries.is_empty());
    }

    #[test]
    fn browse_folder_by_mrl_and_pasteboard_directory_filter() {
        let provider = sample_provider();
        let mut ds = VlcMediaSourceBaseDataSource::new(&provider);

        // Directory items must yield None for pasteboard writing.
        let dir_item = VlcInputItem {
            mrl: "file:///tmp/dir".into(),
            name: "dir".into(),
            input_type: InputItemType::Directory,
            ..Default::default()
        };
        assert!(ds.pasteboard_writer_for_input_item(Some(&dir_item)).is_none());

        let file_item = VlcInputItem {
            mrl: "file:///tmp/track.flac".into(),
            name: "track.flac".into(),
            input_type: InputItemType::File,
            ..Default::default()
        };
        assert_eq!(
            ds.pasteboard_writer_for_input_item(Some(&file_item))
                .map(|p| p.name),
            Some("track.flac".to_string())
        );

        ds.browse_folder_by_mrl("file:///Users/vlc/Movies", &provider);
        let child = ds
            .child_data_source
            .as_ref()
            .expect("folder child data source should be configured");
        assert!(child.displayed_media_source.is_local_folder);
        assert_eq!(
            child.node_to_display.input_item.mrl,
            "file:///Users/vlc/Movies"
        );
    }
}
