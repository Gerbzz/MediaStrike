//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/media-source/VLCMediaSourceDataSource.h`
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Upstream license provenance: GPL-2.0-or-later (within VLC's
//! LGPL-2.1-or-later / GPL-2.0-or-later codebase).
//!
//! This module provides pure-Rust interface declarations, notification keys,
//! AppKit data-source/delegate traits, and weak/strong reference state for
//! `VLCMediaSourceDataSource`.

use std::collections::BTreeSet;
use std::sync::{Arc, Weak};

use crate::prelude::*;

/// Notification posted when the displayed node changes
/// (`VLCMediaSourceDataSourceNodeChanged`).
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED: &str = "VLCMediaSourceDataSourceNodeChanged";

/// Notification posted when media-source loading begins
/// (`VLCMediaSourceDataSourceLoadingStarted`).
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED: &str =
    "VLCMediaSourceDataSourceLoadingStarted";

/// Notification posted when media-source loading completes
/// (`VLCMediaSourceDataSourceLoadingEnded`).
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_ENDED: &str =
    "VLCMediaSourceDataSourceLoadingEnded";

/// Forward-declared input item descriptor (`@class VLCInputItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    pub name: String,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcInputItem {
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Forward-declared tree node wrapping a `VlcInputItem` and child nodes
/// (`@class VLCInputNode`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcInputNode {
    pub input_item: Option<Arc<VlcInputItem>>,
    pub children: Vec<Arc<VlcInputNode>>,
}

impl VlcInputNode {
    pub fn new(input_item: Option<Arc<VlcInputItem>>) -> Self {
        Self {
            input_item,
            children: Vec::new(),
        }
    }

    pub fn with_children(
        input_item: Option<Arc<VlcInputItem>>,
        children: Vec<Arc<VlcInputNode>>,
    ) -> Self {
        Self {
            input_item,
            children,
        }
    }

    pub fn child_count(&self) -> usize {
        self.children.len()
    }
}

/// Forward-declared path control UI reference (`@class VLCInputNodePathControl`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcInputNodePathControl {
    pub current_path: Vec<String>,
}

/// Forward-declared navigation stack UI reference
/// (`@class VLCLibraryMediaSourceViewNavigationStack`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLibraryMediaSourceViewNavigationStack {
    pub current_depth: usize,
}

/// Forward-declared media source object (`@class VLCMediaSource`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaSource {
    pub identifier: String,
    pub description: String,
    pub root_node: Option<Arc<VlcInputNode>>,
}

impl VlcMediaSource {
    pub fn new(identifier: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            description: description.into(),
            root_node: None,
        }
    }
}

/// Forward-declared parent base data source
/// (`@class VLCMediaSourceBaseDataSource`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMediaSourceBaseDataSource {
    pub source_mode_name: String,
}

impl VlcMediaSourceBaseDataSource {
    pub fn new(source_mode_name: impl Into<String>) -> Self {
        Self {
            source_mode_name: source_mode_name.into(),
        }
    }
}

/// Minimal pure-Rust counterpart of `NSCollectionView`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CollectionViewHandle {
    pub identifier: String,
}

/// Minimal pure-Rust counterpart of `NSTableView`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableViewHandle {
    pub identifier: String,
}

/// Pure-Rust counterpart of `NSIndexPath` for collection view item addressing.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Pure-Rust counterpart of `NSSize` / `CGSize` used by `NSCollectionViewDelegateFlowLayout`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayoutSize {
    pub width: f64,
    pub height: f64,
}

/// Pure-Rust counterpart of `NSCollectionViewDataSource`.
pub trait CollectionViewDataSource {
    fn number_of_sections(&self) -> usize;
    fn number_of_items_in_section(&self, section: usize) -> usize;
}

/// Pure-Rust counterpart of `NSCollectionViewDelegate`.
pub trait CollectionViewDelegate {
    fn did_select_items_at(&mut self, _index_paths: &BTreeSet<IndexPath>) {}
    fn did_deselect_items_at(&mut self, _index_paths: &BTreeSet<IndexPath>) {}
}

/// Pure-Rust counterpart of `NSCollectionViewDelegateFlowLayout`.
pub trait CollectionViewDelegateFlowLayout: CollectionViewDelegate {
    fn size_for_item_at(&self, _index_path: IndexPath) -> LayoutSize {
        LayoutSize {
            width: 214.0,
            height: 260.0,
        }
    }
}

/// Pure-Rust counterpart of `NSTableViewDataSource`.
pub trait TableViewDataSource {
    fn number_of_rows(&self) -> usize;
}

/// Pure-Rust counterpart of `NSTableViewDelegate`.
pub trait TableViewDelegate {
    fn table_view_selection_did_change(&mut self, _selected_row: Option<usize>) {}
}

/// Pure-Rust interface state mirroring `VLCMediaSourceDataSource`
/// (`@interface VLCMediaSourceDataSource : NSObject <...>`).
#[derive(Debug, Clone, Default)]
pub struct VlcMediaSourceDataSource {
    /// `@property (readwrite, retain) VLCMediaSource *displayedMediaSource;`
    pub displayed_media_source: Option<Arc<VlcMediaSource>>,
    /// `@property (readwrite, retain, nonatomic) VLCInputNode *nodeToDisplay;`
    pub node_to_display: Option<Arc<VlcInputNode>>,
    /// `@property (readwrite, weak) NSCollectionView *collectionView;`
    pub collection_view: Option<Weak<CollectionViewHandle>>,
    /// `@property (readwrite, weak) NSTableView *tableView;`
    pub table_view: Option<Weak<TableViewHandle>>,
    /// `@property (readwrite, weak) VLCInputNodePathControl *pathControl;`
    pub path_control: Option<Weak<VlcInputNodePathControl>>,
    /// `@property (readwrite, weak) VLCLibraryMediaSourceViewNavigationStack *navigationStack;`
    pub navigation_stack: Option<Weak<VlcLibraryMediaSourceViewNavigationStack>>,
    /// `@property (readwrite, weak) VLCMediaSourceBaseDataSource *parentBaseDataSource;`
    pub parent_base_data_source: Option<Weak<VlcMediaSourceBaseDataSource>>,

    views_configured: bool,
    reload_generation: u64,
    last_notification: Option<&'static str>,
}

impl VlcMediaSourceDataSource {
    /// Designated initializer mirroring
    /// `- (instancetype)initWithParentBaseDataSource:(VLCMediaSourceBaseDataSource *)parentBaseDataSource;`.
    pub fn new(parent_base_data_source: &Arc<VlcMediaSourceBaseDataSource>) -> Self {
        Self::with_weak_parent(Arc::downgrade(parent_base_data_source))
    }

    /// Initializes the data source from a weak parent reference.
    pub fn with_weak_parent(parent_base_data_source: Weak<VlcMediaSourceBaseDataSource>) -> Self {
        Self {
            displayed_media_source: None,
            node_to_display: None,
            collection_view: None,
            table_view: None,
            path_control: None,
            navigation_stack: None,
            parent_base_data_source: Some(parent_base_data_source),
            views_configured: false,
            reload_generation: 0,
            last_notification: None,
        }
    }

    /// Readonly computed property mirroring
    /// `@property (readonly, nonatomic) BOOL hasDisplayedItems;`.
    pub fn has_displayed_items(&self) -> bool {
        self.node_to_display
            .as_ref()
            .is_some_and(|node| !node.children.is_empty())
    }

    /// Updates `nodeToDisplay` and records `VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED`.
    pub fn set_node_to_display(&mut self, node: Option<Arc<VlcInputNode>>) {
        self.node_to_display = node;
        self.last_notification = Some(VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED);
    }

    /// Mirrors `- (void)setupViews;`.
    pub fn setup_views(&mut self) {
        self.views_configured = true;
    }

    /// Returns whether `setup_views` has been invoked.
    pub fn views_configured(&self) -> bool {
        self.views_configured
    }

    /// Mirrors `- (void)reloadData;`.
    pub fn reload_data(&mut self) {
        self.reload_generation = self.reload_generation.saturating_add(1);
    }

    /// Returns how many times `reload_data` has been called.
    pub fn reload_generation(&self) -> u64 {
        self.reload_generation
    }

    /// Returns the most recently recorded notification constant, if any.
    pub fn last_notification(&self) -> Option<&'static str> {
        self.last_notification
    }

    /// Mirrors `- (VLCInputItem *)mediaSourceInputItemAtRow:(NSInteger)tableViewRow;`.
    ///
    /// Negative or out-of-range row indices safely yield `None`.
    pub fn media_source_input_item_at_row(&self, table_view_row: isize) -> Option<Arc<VlcInputItem>> {
        if table_view_row < 0 {
            return None;
        }
        let row = table_view_row as usize;
        self.node_to_display
            .as_ref()
            .and_then(|node| node.children.get(row))
            .and_then(|child| child.input_item.as_ref())
            .cloned()
    }

    /// Checked variant returning a `VlcResult` when an exact lookup is required.
    pub fn try_media_source_input_item_at_row(
        &self,
        table_view_row: isize,
    ) -> VlcResult<Arc<VlcInputItem>> {
        if table_view_row < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative tableViewRow: {table_view_row}"
            )));
        }
        self.media_source_input_item_at_row(table_view_row)
            .ok_or_else(|| {
                VlcError::NotFound(format!("no input item at row {table_view_row}"))
            })
    }

    /// Mirrors `- (NSArray<VLCInputItem *> *)mediaSourceInputItemsAtIndexPaths:(NSSet<NSIndexPath *> *const)indexPaths;`.
    pub fn media_source_input_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<IndexPath>,
    ) -> Vec<Arc<VlcInputItem>> {
        let Some(node) = self.node_to_display.as_ref() else {
            return Vec::new();
        };

        let mut items = Vec::with_capacity(index_paths.len());
        for path in index_paths {
            if path.section == 0 {
                if let Some(item) = node
                    .children
                    .get(path.item)
                    .and_then(|child| child.input_item.as_ref())
                {
                    items.push(Arc::clone(item));
                }
            }
        }
        items
    }
}

impl CollectionViewDataSource for VlcMediaSourceDataSource {
    fn number_of_sections(&self) -> usize {
        1
    }

    fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.node_to_display
                .as_ref()
                .map_or(0, |node| node.child_count())
        } else {
            0
        }
    }
}

impl CollectionViewDelegate for VlcMediaSourceDataSource {}

impl CollectionViewDelegateFlowLayout for VlcMediaSourceDataSource {}

impl TableViewDataSource for VlcMediaSourceDataSource {
    fn number_of_rows(&self) -> usize {
        self.node_to_display
            .as_ref()
            .map_or(0, |node| node.child_count())
    }
}

impl TableViewDelegate for VlcMediaSourceDataSource {}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_sample_node() -> Arc<VlcInputNode> {
        let item_a = Arc::new(VlcInputItem::new("Track A", "file:///music/a.flac"));
        let item_b = Arc::new(VlcInputItem::new("Track B", "file:///music/b.flac"));
        let child_a = Arc::new(VlcInputNode::new(Some(item_a)));
        let child_b = Arc::new(VlcInputNode::new(Some(item_b)));
        Arc::new(VlcInputNode::with_children(None, vec![child_a, child_b]))
    }

    #[test]
    fn notification_constants_match_upstream_names() {
        assert_eq!(
            VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED,
            "VLCMediaSourceDataSourceNodeChanged"
        );
        assert_eq!(
            VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED,
            "VLCMediaSourceDataSourceLoadingStarted"
        );
        assert_eq!(
            VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_ENDED,
            "VLCMediaSourceDataSourceLoadingEnded"
        );
    }

    #[test]
    fn init_and_weak_parent_and_view_lifecycle() {
        let parent = Arc::new(VlcMediaSourceBaseDataSource::new("LAN"));
        let mut ds = VlcMediaSourceDataSource::new(&parent);

        assert!(!ds.has_displayed_items());
        assert!(!ds.views_configured());
        assert_eq!(ds.reload_generation(), 0);
        assert!(
            ds.parent_base_data_source
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some()
        );

        ds.setup_views();
        ds.reload_data();
        assert!(ds.views_configured());
        assert_eq!(ds.reload_generation(), 1);

        drop(parent);
        assert!(
            ds.parent_base_data_source
                .as_ref()
                .and_then(Weak::upgrade)
                .is_none()
        );
    }

    #[test]
    fn row_and_index_path_lookup_and_data_source_counts() {
        let parent = Arc::new(VlcMediaSourceBaseDataSource::new("Devices"));
        let mut ds = VlcMediaSourceDataSource::new(&parent);
        ds.set_node_to_display(Some(make_sample_node()));

        assert!(ds.has_displayed_items());
        assert_eq!(
            ds.last_notification(),
            Some(VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED)
        );
        assert_eq!(ds.number_of_sections(), 1);
        assert_eq!(ds.number_of_items_in_section(0), 2);
        assert_eq!(ds.number_of_items_in_section(1), 0);
        assert_eq!(ds.number_of_rows(), 2);

        assert_eq!(
            ds.media_source_input_item_at_row(0).map(|i| i.name.clone()),
            Some("Track A".to_string())
        );
        assert_eq!(
            ds.media_source_input_item_at_row(1).map(|i| i.name.clone()),
            Some("Track B".to_string())
        );
        assert!(ds.media_source_input_item_at_row(-1).is_none());
        assert!(ds.media_source_input_item_at_row(2).is_none());
        assert!(matches!(
            ds.try_media_source_input_item_at_row(-1),
            Err(VlcError::InvalidArg(_))
        ));

        let mut paths = BTreeSet::new();
        paths.insert(IndexPath::new(0, 1));
        paths.insert(IndexPath::new(0, 99));
        paths.insert(IndexPath::new(1, 0));
        let resolved = ds.media_source_input_items_at_index_paths(&paths);
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].name, "Track B");
    }
}
