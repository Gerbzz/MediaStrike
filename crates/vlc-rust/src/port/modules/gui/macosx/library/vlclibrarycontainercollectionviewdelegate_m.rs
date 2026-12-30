//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryContainerCollectionViewDelegate.m`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later / LGPL-2.1-or-later provenance).

use std::collections::{BTreeSet, HashMap};
use std::ops::{BitAnd, BitOr};

use crate::prelude::{VlcError, VlcMeta, VlcResult};

/// AppKit `NSCarriageReturnCharacter` (`\r`, `0x000D`).
pub const NS_CARRIAGE_RETURN_CHARACTER: u16 = 0x000D;

/// AppKit `NSEnterCharacter` (`0x0003`, numeric keypad Enter).
pub const NS_ENTER_CHARACTER: u16 = 0x0003;

/// AppKit `NSAccessibilityGroupRole` identifier.
pub const NS_ACCESSIBILITY_GROUP_ROLE: &str = "AXGroup";

/// Accessibility custom action label for opening a library container (`_NS("Open")`).
pub const ACTION_NAME_OPEN: &str = "Open";

/// Objective-C selector name wired to the click gesture recognizer.
pub const ACTION_ACTIVATE_CONTAINER: &str = "activateContainer:";

const MAX_SUPERVIEW_WALK_DEPTH: usize = 1024;

/// Collection view item address (`NSIndexPath` for `NSCollectionView`: `section` + `item`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct NsIndexPath {
    pub section: usize,
    pub item: usize,
}

impl NsIndexPath {
    /// Creates a new `NsIndexPath` with the given section and item indices.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// 2D point in AppKit view or window coordinates (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Creates a new `NsPoint`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// AppKit `NSEventModifierFlags` subset used to gate click and key interactions.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct NsEventModifierFlags(u32);

impl NsEventModifierFlags {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(1 << 17);
    pub const CONTROL: Self = Self(1 << 18);
    pub const OPTION: Self = Self(1 << 19);
    pub const COMMAND: Self = Self(1 << 20);

    /// Combined mask: `Control | Command | Shift | Option`.
    pub const INTERACTION_BLOCKING_MASK: Self =
        Self(Self::CONTROL.0 | Self::COMMAND.0 | Self::SHIFT.0 | Self::OPTION.0);

    /// Creates flags from raw bits.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw modifier flag bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if any bit in `other` is also set in `self`.
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }
}

impl BitOr for NsEventModifierFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for NsEventModifierFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Minimal `NSEvent` projection for key-down and gesture-recognition checks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsEvent {
    pub characters_ignoring_modifiers: String,
    pub modifier_flags: NsEventModifierFlags,
    pub location_in_window: NsPoint,
}

impl NsEvent {
    /// Creates a key-down event.
    pub fn key_down(
        characters_ignoring_modifiers: impl Into<String>,
        modifier_flags: NsEventModifierFlags,
    ) -> Self {
        Self {
            characters_ignoring_modifiers: characters_ignoring_modifiers.into(),
            modifier_flags,
            location_in_window: NsPoint::default(),
        }
    }

    /// Creates a mouse/pointer event at `location_in_window`.
    pub fn pointer(location_in_window: NsPoint, modifier_flags: NsEventModifierFlags) -> Self {
        Self {
            characters_ignoring_modifiers: String::new(),
            modifier_flags,
            location_in_window,
        }
    }
}

/// Lightweight descriptor mirroring `id<VLCMediaLibraryItemProtocol>` and whether it
/// conforms to `VLCMediaLibraryContainerItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryItemDescriptor {
    pub item_id: u64,
    pub display_string: String,
    pub is_container: bool,
}

impl VlcLibraryItemDescriptor {
    /// Creates a descriptor for a media library item.
    pub fn new(item_id: u64, display_string: impl Into<String>, is_container: bool) -> Self {
        Self {
            item_id,
            display_string: display_string.into(),
            is_container,
        }
    }
}

/// Represented item returned by `VLCLibraryCollectionViewDataSource` (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item_id: u64,
    pub display_string: String,
    pub is_container: bool,
    pub meta: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    /// Creates a represented library item.
    pub fn new(item_id: u64, display_string: impl Into<String>, is_container: bool) -> Self {
        Self {
            item_id,
            display_string: display_string.into(),
            is_container,
            meta: VlcMeta::new(),
        }
    }
}

/// Trait mirroring `VLCLibraryCollectionViewDataSource`.
pub trait VlcLibraryCollectionViewDataSource {
    /// Returns the underlying library item at `index_path` (`libraryItemAtIndexPath:forCollectionView:`).
    fn library_item_at_index_path(
        &self,
        index_path: NsIndexPath,
    ) -> Option<VlcLibraryItemDescriptor>;

    /// Returns represented items for `index_paths` (`representedItemsAtIndexPaths:forCollectionView:`).
    fn represented_items_at_index_paths(
        &self,
        index_paths: &[NsIndexPath],
    ) -> Vec<VlcLibraryRepresentedItem>;
}

/// Classification of an `NSView` encountered while walking `hitTest:` superviews.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HitViewKind {
    CollectionView,
    Button,
    ItemView,
    Other,
}

/// Node in a view hierarchy inspected during `hitTest:` superview traversal.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HitTestNode {
    pub view_id: u64,
    pub kind: HitViewKind,
    pub superview_id: Option<u64>,
}

/// Accessibility custom action attached to a container item's view (`NSAccessibilityCustomAction`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AccessibilityCustomAction {
    pub name: String,
    pub target_item_id: u64,
}

impl AccessibilityCustomAction {
    /// Creates an accessibility custom action targeting `target_item_id`.
    pub fn new(name: impl Into<String>, target_item_id: u64) -> Self {
        Self {
            name: name.into(),
            target_item_id,
        }
    }
}

/// Accessibility metadata exposed on an item's root `NSView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ViewAccessibilityState {
    pub accessibility_element: bool,
    pub accessibility_label: Option<String>,
    pub accessibility_role: Option<String>,
    pub accessibility_custom_actions: Vec<AccessibilityCustomAction>,
}

/// Representation of an `NSCollectionViewItem` / `VLCLibraryCollectionViewItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryCollectionViewItem {
    pub item_id: u64,
    pub is_library_collection_view_item: bool,
    pub deselect_when_clicked_if_selected: bool,
    pub view: ViewAccessibilityState,
}

impl VlcLibraryCollectionViewItem {
    /// Creates a `VLCLibraryCollectionViewItem` instance.
    pub fn new(item_id: u64) -> Self {
        Self {
            item_id,
            is_library_collection_view_item: true,
            deselect_when_clicked_if_selected: true,
            view: ViewAccessibilityState::default(),
        }
    }
}

/// Representation of the `NSClickGestureRecognizer` attached to the collection view.
#[derive(Debug, Clone, PartialEq)]
pub struct ClickGestureRecognizer {
    pub target_delegate_id: u64,
    pub action: String,
    pub has_delegate: bool,
    pub view_id: u64,
    pub location_in_view: NsPoint,
}

/// Context abstraction for `NSCollectionView`, its data source, window, selection, and hit-testing.
pub trait CollectionViewContext {
    fn collection_view_id(&self) -> u64;
    fn number_of_sections(&self) -> usize;
    fn number_of_items_in_section(&self, section: usize) -> usize;
    fn library_data_source(&self) -> Option<&dyn VlcLibraryCollectionViewDataSource>;
    fn has_library_window(&self) -> bool;
    fn open_library_container(&mut self, item: &VlcLibraryRepresentedItem) -> bool;
    fn selection_index_paths(&self) -> BTreeSet<NsIndexPath>;
    fn convert_point_from_window_to_superview(&self, point_in_window: NsPoint) -> NsPoint;
    fn convert_point_from_window(&self, point_in_window: NsPoint) -> NsPoint;
    fn hit_test(&self, point_in_superview: NsPoint) -> Option<u64>;
    fn hit_view_node(&self, view_id: u64) -> Option<HitTestNode>;
    fn index_path_for_item_at_point(&self, point_in_collection_view: NsPoint) -> Option<NsIndexPath>;
    fn index_path_for_item(&self, view_item_id: u64) -> Option<NsIndexPath>;
    fn add_gesture_recognizer(&mut self, recognizer: ClickGestureRecognizer);
}

/// Delegate installed on grids that support drilling into library containers.
///
/// Mirrors `VLCLibraryContainerCollectionViewDelegate`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryContainerCollectionViewDelegate {
    pub delegate_id: u64,
}

impl Default for VlcLibraryContainerCollectionViewDelegate {
    fn default() -> Self {
        Self { delegate_id: 1 }
    }
}

impl VlcLibraryContainerCollectionViewDelegate {
    /// Creates a new delegate instance and attaches an `NSClickGestureRecognizer`
    /// targeting `activateContainer:` to `collection_view`.
    ///
    /// Mirrors `- (instancetype)initWithCollectionView:(NSCollectionView *)collectionView`.
    pub fn init_with_collection_view(
        delegate_id: u64,
        collection_view: &mut dyn CollectionViewContext,
    ) -> Self {
        let delegate = Self { delegate_id };
        let recognizer = ClickGestureRecognizer {
            target_delegate_id: delegate_id,
            action: ACTION_ACTIVATE_CONTAINER.to_string(),
            has_delegate: true,
            view_id: collection_view.collection_view_id(),
            location_in_view: NsPoint::default(),
        };
        collection_view.add_gesture_recognizer(recognizer);
        delegate
    }

    /// Returns the represented container item at `index_path`, or `None` if the index path
    /// is missing/out of bounds, the data source does not conform to
    /// `VLCLibraryCollectionViewDataSource`, or the item does not conform to
    /// `VLCMediaLibraryContainerItem`.
    ///
    /// Mirrors `- (nullable VLCLibraryRepresentedItem *)collectionView:containerAtIndexPath:`.
    pub fn container_at_index_path(
        &self,
        collection_view: &dyn CollectionViewContext,
        index_path: Option<NsIndexPath>,
    ) -> Option<VlcLibraryRepresentedItem> {
        let index_path = index_path?;
        if index_path.section >= collection_view.number_of_sections()
            || index_path.item >= collection_view.number_of_items_in_section(index_path.section)
        {
            return None;
        }

        let library_data_source = collection_view.library_data_source()?;
        let item = library_data_source.library_item_at_index_path(index_path)?;
        if !item.is_container {
            return None;
        }

        library_data_source
            .represented_items_at_index_paths(&[index_path])
            .into_iter()
            .next()
    }

    /// Attempts to open the container at `index_path`, returning rich error status.
    pub fn try_open_container_at_index_path(
        &self,
        collection_view: &mut dyn CollectionViewContext,
        index_path: NsIndexPath,
    ) -> VlcResult<()> {
        if !collection_view.has_library_window() {
            return Err(VlcError::Unsupported(
                "collectionView.window is not a VLCLibraryWindow".to_string(),
            ));
        }

        let Some(item) = self.container_at_index_path(collection_view, Some(index_path)) else {
            return Err(VlcError::NotFound(format!(
                "no container item at section {} item {}",
                index_path.section, index_path.item
            )));
        };

        if collection_view.open_library_container(&item) {
            Ok(())
        } else {
            Err(VlcError::Generic(format!(
                "failed to open library container '{}'",
                item.display_string
            )))
        }
    }

    /// Opens the container at `index_path` if `collection_view.window` is a `VLCLibraryWindow`
    /// and the item at `index_path` is a valid container.
    ///
    /// Mirrors `- (BOOL)collectionView:openContainerAtIndexPath:`.
    pub fn open_container_at_index_path(
        &self,
        collection_view: &mut dyn CollectionViewContext,
        index_path: NsIndexPath,
    ) -> bool {
        self.try_open_container_at_index_path(collection_view, index_path)
            .is_ok()
    }

    /// Handles `keyDown:` events on `collection_view`, opening the single selected container
    /// when Return or Enter is pressed with no active modifier keys.
    ///
    /// Mirrors `- (BOOL)collectionView:handleKeyDown:`.
    pub fn handle_key_down(
        &self,
        collection_view: &mut dyn CollectionViewContext,
        event: &NsEvent,
    ) -> bool {
        let mut utf16 = event.characters_ignoring_modifiers.encode_utf16();
        let Some(key) = utf16.next() else {
            return false;
        };
        if utf16.next().is_some() {
            return false;
        }

        let selection = collection_view.selection_index_paths();
        if event
            .modifier_flags
            .intersects(NsEventModifierFlags::INTERACTION_BLOCKING_MASK)
            || selection.len() != 1
        {
            return false;
        }

        let is_enter_key = key == NS_CARRIAGE_RETURN_CHARACTER || key == NS_ENTER_CHARACTER;
        if !is_enter_key {
            return false;
        }

        let Some(selected_path) = selection.into_iter().next() else {
            return false;
        };
        self.open_container_at_index_path(collection_view, selected_path)
    }

    /// Determines whether the click gesture recognizer should attempt to recognize `event`.
    ///
    /// Rejects modified clicks, clicks inside `NSButton` subviews, and clicks that do not
    /// land on a container item.
    ///
    /// Mirrors `- (BOOL)gestureRecognizer:shouldAttemptToRecognizeWithEvent:`.
    pub fn gesture_recognizer_should_attempt_to_recognize_with_event(
        &self,
        collection_view: &dyn CollectionViewContext,
        event: &NsEvent,
    ) -> bool {
        if event
            .modifier_flags
            .intersects(NsEventModifierFlags::INTERACTION_BLOCKING_MASK)
        {
            return false;
        }

        let cv_id = collection_view.collection_view_id();
        let location = collection_view.convert_point_from_window_to_superview(event.location_in_window);
        let mut current = collection_view.hit_test(location);
        let mut steps = 0usize;
        while let Some(hit_id) = current {
            if hit_id == cv_id {
                break;
            }
            let Some(node) = collection_view.hit_view_node(hit_id) else {
                break;
            };
            if node.kind == HitViewKind::Button {
                return false;
            }
            current = node.superview_id;
            steps += 1;
            if steps >= MAX_SUPERVIEW_WALK_DEPTH {
                break;
            }
        }

        let item_location = collection_view.convert_point_from_window(event.location_in_window);
        let index_path = collection_view.index_path_for_item_at_point(item_location);
        self.container_at_index_path(collection_view, index_path)
            .is_some()
    }

    /// Action handler invoked when the click gesture recognizer fires (`activateContainer:`).
    ///
    /// Returns `true` if a container at the gesture location was opened.
    pub fn activate_container(
        &self,
        collection_view: &mut dyn CollectionViewContext,
        gesture: &ClickGestureRecognizer,
    ) -> bool {
        if let Some(index_path) =
            collection_view.index_path_for_item_at_point(gesture.location_in_view)
        {
            self.open_container_at_index_path(collection_view, index_path)
        } else {
            false
        }
    }

    /// Configures click-deselection behavior and accessibility attributes before an item is
    /// displayed (`collectionView:willDisplayItem:forRepresentedObjectAtIndexPath:`).
    pub fn will_display_item(
        &self,
        collection_view: &dyn CollectionViewContext,
        view_item: &mut VlcLibraryCollectionViewItem,
        index_path: NsIndexPath,
    ) {
        let item = self.container_at_index_path(collection_view, Some(index_path));
        if view_item.is_library_collection_view_item {
            view_item.deselect_when_clicked_if_selected = item.is_none();
        }
        let Some(item) = item else {
            return;
        };

        view_item.view.accessibility_element = true;
        view_item.view.accessibility_label = Some(item.display_string);
        view_item.view.accessibility_role = Some(NS_ACCESSIBILITY_GROUP_ROLE.to_string());
        view_item.view.accessibility_custom_actions = vec![AccessibilityCustomAction::new(
            ACTION_NAME_OPEN,
            view_item.item_id,
        )];
    }

    /// Executes an `AccessibilityCustomAction` configured by [`Self::will_display_item`],
    /// resolving the item's current index path inside `collection_view`.
    pub fn perform_accessibility_action(
        &self,
        collection_view: &mut dyn CollectionViewContext,
        view_item: &VlcLibraryCollectionViewItem,
        action: &AccessibilityCustomAction,
    ) -> bool {
        if action.name != ACTION_NAME_OPEN || action.target_item_id != view_item.item_id {
            return false;
        }

        let Some(current_path) = collection_view.index_path_for_item(view_item.item_id) else {
            return false;
        };
        self.open_container_at_index_path(collection_view, current_path)
    }

    /// Returns `true` when inline details should be shown for `index_path`
    /// (i.e., when the item is *not* a library container).
    ///
    /// Mirrors `- (BOOL)collectionView:showsInlineDetailsForItemAtIndexPath:`.
    pub fn shows_inline_details_for_item_at_index_path(
        &self,
        collection_view: &dyn CollectionViewContext,
        index_path: NsIndexPath,
    ) -> bool {
        self.container_at_index_path(collection_view, Some(index_path))
            .is_none()
    }
}

/// In-memory `VlcLibraryCollectionViewDataSource` implementation useful for host bindings and tests.
#[derive(Debug, Default, Clone)]
pub struct InMemoryLibraryDataSource {
    pub items: HashMap<NsIndexPath, VlcLibraryRepresentedItem>,
}

impl InMemoryLibraryDataSource {
    /// Creates an empty in-memory data source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces an item at `index_path`.
    pub fn insert(&mut self, index_path: NsIndexPath, item: VlcLibraryRepresentedItem) {
        self.items.insert(index_path, item);
    }
}

impl VlcLibraryCollectionViewDataSource for InMemoryLibraryDataSource {
    fn library_item_at_index_path(
        &self,
        index_path: NsIndexPath,
    ) -> Option<VlcLibraryItemDescriptor> {
        self.items.get(&index_path).map(|item| {
            VlcLibraryItemDescriptor::new(item.item_id, item.display_string.clone(), item.is_container)
        })
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &[NsIndexPath],
    ) -> Vec<VlcLibraryRepresentedItem> {
        index_paths
            .iter()
            .filter_map(|path| self.items.get(path).cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestCollectionView {
        id: u64,
        sections: Vec<usize>,
        data_source: Option<InMemoryLibraryDataSource>,
        has_library_window: bool,
        opened_containers: Vec<u64>,
        selection: BTreeSet<NsIndexPath>,
        superview_offset: NsPoint,
        view_offset: NsPoint,
        hit_nodes: HashMap<u64, HitTestNode>,
        hit_points: Vec<(NsPoint, u64)>,
        point_to_index: Vec<(NsPoint, NsIndexPath)>,
        item_to_index: HashMap<u64, NsIndexPath>,
        gesture_recognizers: Vec<ClickGestureRecognizer>,
    }

    impl TestCollectionView {
        fn new(sections: Vec<usize>) -> Self {
            let mut hit_nodes = HashMap::new();
            hit_nodes.insert(
                100,
                HitTestNode {
                    view_id: 100,
                    kind: HitViewKind::CollectionView,
                    superview_id: None,
                },
            );
            Self {
                id: 100,
                sections,
                data_source: Some(InMemoryLibraryDataSource::new()),
                has_library_window: true,
                opened_containers: Vec::new(),
                selection: BTreeSet::new(),
                superview_offset: NsPoint::default(),
                view_offset: NsPoint::default(),
                hit_nodes,
                hit_points: Vec::new(),
                point_to_index: Vec::new(),
                item_to_index: HashMap::new(),
                gesture_recognizers: Vec::new(),
            }
        }
    }

    impl CollectionViewContext for TestCollectionView {
        fn collection_view_id(&self) -> u64 {
            self.id
        }

        fn number_of_sections(&self) -> usize {
            self.sections.len()
        }

        fn number_of_items_in_section(&self, section: usize) -> usize {
            self.sections.get(section).copied().unwrap_or(0)
        }

        fn library_data_source(&self) -> Option<&dyn VlcLibraryCollectionViewDataSource> {
            self.data_source
                .as_ref()
                .map(|ds| ds as &dyn VlcLibraryCollectionViewDataSource)
        }

        fn has_library_window(&self) -> bool {
            self.has_library_window
        }

        fn open_library_container(&mut self, item: &VlcLibraryRepresentedItem) -> bool {
            self.opened_containers.push(item.item_id);
            true
        }

        fn selection_index_paths(&self) -> BTreeSet<NsIndexPath> {
            self.selection.clone()
        }

        fn convert_point_from_window_to_superview(&self, point_in_window: NsPoint) -> NsPoint {
            NsPoint::new(
                point_in_window.x - self.superview_offset.x,
                point_in_window.y - self.superview_offset.y,
            )
        }

        fn convert_point_from_window(&self, point_in_window: NsPoint) -> NsPoint {
            NsPoint::new(
                point_in_window.x - self.view_offset.x,
                point_in_window.y - self.view_offset.y,
            )
        }

        fn hit_test(&self, point_in_superview: NsPoint) -> Option<u64> {
            self.hit_points
                .iter()
                .find(|(pt, _)| *pt == point_in_superview)
                .map(|(_, id)| *id)
        }

        fn hit_view_node(&self, view_id: u64) -> Option<HitTestNode> {
            self.hit_nodes.get(&view_id).cloned()
        }

        fn index_path_for_item_at_point(
            &self,
            point_in_collection_view: NsPoint,
        ) -> Option<NsIndexPath> {
            self.point_to_index
                .iter()
                .find(|(pt, _)| *pt == point_in_collection_view)
                .map(|(_, path)| *path)
        }

        fn index_path_for_item(&self, view_item_id: u64) -> Option<NsIndexPath> {
            self.item_to_index.get(&view_item_id).copied()
        }

        fn add_gesture_recognizer(&mut self, recognizer: ClickGestureRecognizer) {
            self.gesture_recognizers.push(recognizer);
        }
    }

    #[test]
    fn init_and_container_lookup_validate_bounds_and_conformance() {
        let mut cv = TestCollectionView::new(vec![2]);
        let album_path = NsIndexPath::new(0, 0);
        let track_path = NsIndexPath::new(0, 1);
        let ds = cv.data_source.as_mut().expect("data source present");
        ds.insert(album_path, VlcLibraryRepresentedItem::new(10, "Album A", true));
        ds.insert(track_path, VlcLibraryRepresentedItem::new(11, "Track 1", false));

        let delegate = VlcLibraryContainerCollectionViewDelegate::init_with_collection_view(7, &mut cv);
        assert_eq!(cv.gesture_recognizers.len(), 1);
        assert_eq!(cv.gesture_recognizers[0].action, ACTION_ACTIVATE_CONTAINER);
        assert!(cv.gesture_recognizers[0].has_delegate);

        assert_eq!(
            delegate
                .container_at_index_path(&cv, Some(album_path))
                .map(|i| i.item_id),
            Some(10)
        );
        assert!(delegate.container_at_index_path(&cv, Some(track_path)).is_none());
        assert!(
            delegate
                .container_at_index_path(&cv, Some(NsIndexPath::new(1, 0)))
                .is_none()
        );
        assert!(
            delegate
                .container_at_index_path(&cv, Some(NsIndexPath::new(0, 5)))
                .is_none()
        );
        assert!(delegate.container_at_index_path(&cv, None).is_none());

        cv.data_source = None;
        assert!(delegate.container_at_index_path(&cv, Some(album_path)).is_none());
    }

    #[test]
    fn open_container_requires_library_window_and_controls_inline_details() {
        let mut cv = TestCollectionView::new(vec![2]);
        let album_path = NsIndexPath::new(0, 0);
        let track_path = NsIndexPath::new(0, 1);
        let ds = cv.data_source.as_mut().expect("data source present");
        ds.insert(album_path, VlcLibraryRepresentedItem::new(20, "Artist", true));
        ds.insert(track_path, VlcLibraryRepresentedItem::new(21, "Song", false));

        let delegate = VlcLibraryContainerCollectionViewDelegate::default();
        assert!(!delegate.shows_inline_details_for_item_at_index_path(&cv, album_path));
        assert!(delegate.shows_inline_details_for_item_at_index_path(&cv, track_path));

        cv.has_library_window = false;
        assert!(!delegate.open_container_at_index_path(&mut cv, album_path));
        assert!(cv.opened_containers.is_empty());

        cv.has_library_window = true;
        assert!(delegate.open_container_at_index_path(&mut cv, album_path));
        assert!(!delegate.open_container_at_index_path(&mut cv, track_path));
        assert_eq!(cv.opened_containers, vec![20]);
    }

    #[test]
    fn handle_key_down_opens_only_on_unmodified_enter_with_single_selection() {
        let mut cv = TestCollectionView::new(vec![2]);
        let album_path = NsIndexPath::new(0, 0);
        let second_path = NsIndexPath::new(0, 1);
        let ds = cv.data_source.as_mut().expect("data source present");
        ds.insert(album_path, VlcLibraryRepresentedItem::new(30, "Folder", true));
        ds.insert(second_path, VlcLibraryRepresentedItem::new(31, "Folder 2", true));

        let delegate = VlcLibraryContainerCollectionViewDelegate::default();
        cv.selection.insert(album_path);

        // Modified Enter is rejected.
        let modified_enter = NsEvent::key_down("\r", NsEventModifierFlags::COMMAND);
        assert!(!delegate.handle_key_down(&mut cv, &modified_enter));

        // Multi-character or non-Enter keys are rejected.
        assert!(!delegate.handle_key_down(&mut cv, &NsEvent::key_down("ab", NsEventModifierFlags::NONE)));
        assert!(!delegate.handle_key_down(&mut cv, &NsEvent::key_down(" ", NsEventModifierFlags::NONE)));

        // Unmodified Return and keypad Enter succeed for single selection.
        assert!(delegate.handle_key_down(&mut cv, &NsEvent::key_down("\r", NsEventModifierFlags::NONE)));
        assert!(delegate.handle_key_down(
            &mut cv,
            &NsEvent::key_down("\u{0003}", NsEventModifierFlags::NONE)
        ));

        // Multiple selected items are rejected.
        cv.selection.insert(second_path);
        assert!(!delegate.handle_key_down(&mut cv, &NsEvent::key_down("\r", NsEventModifierFlags::NONE)));
        assert_eq!(cv.opened_containers, vec![30, 30]);
    }

    #[test]
    fn gesture_recognition_blocks_buttons_and_modifiers_and_activates_container() {
        let mut cv = TestCollectionView::new(vec![2]);
        let album_path = NsIndexPath::new(0, 0);
        let track_path = NsIndexPath::new(0, 1);
        let ds = cv.data_source.as_mut().expect("data source present");
        ds.insert(album_path, VlcLibraryRepresentedItem::new(40, "Show", true));
        ds.insert(track_path, VlcLibraryRepresentedItem::new(41, "Episode", false));

        // Hierarchy: CollectionView(100) -> ItemView(200) -> Button(300)
        cv.hit_nodes.insert(
            200,
            HitTestNode {
                view_id: 200,
                kind: HitViewKind::ItemView,
                superview_id: Some(100),
            },
        );
        cv.hit_nodes.insert(
            300,
            HitTestNode {
                view_id: 300,
                kind: HitViewKind::Button,
                superview_id: Some(200),
            },
        );

        let pt_container = NsPoint::new(10.0, 10.0);
        let pt_button = NsPoint::new(20.0, 20.0);
        let pt_track = NsPoint::new(30.0, 30.0);
        cv.hit_points.push((pt_container, 200));
        cv.hit_points.push((pt_button, 300));
        cv.hit_points.push((pt_track, 200));
        cv.point_to_index.push((pt_container, album_path));
        cv.point_to_index.push((pt_button, album_path));
        cv.point_to_index.push((pt_track, track_path));

        let delegate = VlcLibraryContainerCollectionViewDelegate::init_with_collection_view(1, &mut cv);
        assert!(!delegate.gesture_recognizer_should_attempt_to_recognize_with_event(
            &cv,
            &NsEvent::pointer(pt_container, NsEventModifierFlags::SHIFT),
        ));
        assert!(!delegate.gesture_recognizer_should_attempt_to_recognize_with_event(
            &cv,
            &NsEvent::pointer(pt_button, NsEventModifierFlags::NONE),
        ));
        assert!(!delegate.gesture_recognizer_should_attempt_to_recognize_with_event(
            &cv,
            &NsEvent::pointer(pt_track, NsEventModifierFlags::NONE),
        ));
        assert!(delegate.gesture_recognizer_should_attempt_to_recognize_with_event(
            &cv,
            &NsEvent::pointer(pt_container, NsEventModifierFlags::NONE),
        ));

        let mut gesture = cv.gesture_recognizers[0].clone();
        gesture.location_in_view = pt_container;
        assert!(delegate.activate_container(&mut cv, &gesture));
        assert_eq!(cv.opened_containers, vec![40]);
    }

    #[test]
    fn will_display_item_configures_deselection_and_accessibility_open_action() {
        let mut cv = TestCollectionView::new(vec![2]);
        let album_path = NsIndexPath::new(0, 0);
        let track_path = NsIndexPath::new(0, 1);
        let ds = cv.data_source.as_mut().expect("data source present");
        ds.insert(album_path, VlcLibraryRepresentedItem::new(50, "Playlist", true));
        ds.insert(track_path, VlcLibraryRepresentedItem::new(51, "Single", false));

        let delegate = VlcLibraryContainerCollectionViewDelegate::default();

        let mut container_view_item = VlcLibraryCollectionViewItem::new(500);
        cv.item_to_index.insert(500, album_path);
        delegate.will_display_item(&cv, &mut container_view_item, album_path);

        assert!(!container_view_item.deselect_when_clicked_if_selected);
        assert!(container_view_item.view.accessibility_element);
        assert_eq!(
            container_view_item.view.accessibility_label.as_deref(),
            Some("Playlist")
        );
        assert_eq!(
            container_view_item.view.accessibility_role.as_deref(),
            Some(NS_ACCESSIBILITY_GROUP_ROLE)
        );
        assert_eq!(container_view_item.view.accessibility_custom_actions.len(), 1);
        let action = container_view_item.view.accessibility_custom_actions[0].clone();
        assert_eq!(action.name, ACTION_NAME_OPEN);
        assert!(delegate.perform_accessibility_action(&mut cv, &container_view_item, &action));
        assert_eq!(cv.opened_containers, vec![50]);

        let mut non_container_view_item = VlcLibraryCollectionViewItem::new(501);
        non_container_view_item.deselect_when_clicked_if_selected = false;
        delegate.will_display_item(&cv, &mut non_container_view_item, track_path);
        assert!(non_container_view_item.deselect_when_clicked_if_selected);
        assert!(!non_container_view_item.view.accessibility_element);
        assert!(non_container_view_item.view.accessibility_custom_actions.is_empty());
    }
}
