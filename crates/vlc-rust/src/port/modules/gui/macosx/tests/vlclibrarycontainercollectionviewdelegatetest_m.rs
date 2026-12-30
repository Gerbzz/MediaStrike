//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryContainerCollectionViewDelegateTest.m`.
//!
//! Mixed library grid navigation tests covering keyboard activation, modified-key
//! and multi-selection rejection, mouse click hit-testing against nested play
//! buttons, and accessibility custom-action revalidation when backing items change.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/tests/VLCLibraryContainerCollectionViewDelegateTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN (Claudio Cambra)
//! - License: GPL-2.0-or-later (with LGPL-2.1-or-later / GPL-2.0-or-later VLC core provenance)

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::BTreeSet;

/// AppKit carriage-return character (`NSCarriageReturnCharacter`).
pub const NS_CARRIAGE_RETURN_CHARACTER: char = '\r';

/// AppKit numeric-keypad enter character (`NSEnterCharacter`, `0x0003`).
pub const NS_ENTER_CHARACTER: char = '\u{0003}';

/// Default fixture window/grid width matching `NSMakeRect(0., 0., 320., 220.)`.
pub const FIXTURE_GRID_WIDTH: f64 = 320.0;

/// Default fixture window/grid height matching `NSMakeRect(0., 0., 320., 220.)`.
pub const FIXTURE_GRID_HEIGHT: f64 = 220.0;

/// Default static item size matching `NSMakeSize(100., 100.)`.
pub const FIXTURE_ITEM_SIZE: NsSize = NsSize::new(100.0, 100.0);

/// AppKit modifier flags subset used by keyboard and mouse activation checks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct NsEventModifierFlags(pub u32);

impl NsEventModifierFlags {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(1 << 17);
    pub const CONTROL: Self = Self(1 << 18);
    pub const OPTION: Self = Self(1 << 19);
    pub const COMMAND: Self = Self(1 << 20);
    pub const NUMERIC_PAD: Self = Self(1 << 21);

    /// Modifier flags that block single-click or Return/Enter container activation.
    pub const ACTIVATION_FORBIDDEN_MASK: Self = Self(
        Self::SHIFT.0 | Self::CONTROL.0 | Self::OPTION.0 | Self::COMMAND.0,
    );

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }
}

/// 2D point mirroring `NSPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size mirroring `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Axis-aligned rectangle mirroring `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    pub fn contains(&self, point: NsPoint) -> bool {
        point.x >= self.origin.x
            && point.x < self.origin.x + self.size.width
            && point.y >= self.origin.y
            && point.y < self.origin.y + self.size.height
    }

    pub fn convert_point_to_window(&self, local: NsPoint) -> NsPoint {
        NsPoint::new(self.origin.x + local.x, self.origin.y + local.y)
    }

    pub fn convert_point_from_window(&self, window_point: NsPoint) -> NsPoint {
        NsPoint::new(window_point.x - self.origin.x, window_point.y - self.origin.y)
    }
}

/// Section/item coordinate mirroring `NSIndexPath`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct NsIndexPath {
    pub section: usize,
    pub item: usize,
}

impl NsIndexPath {
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// AppKit event kind subset (`NSEventType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum NsEventType {
    KeyDown,
    LeftMouseDown,
}

/// Synthetic input event mirroring `NSEvent`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsEvent {
    pub event_type: NsEventType,
    pub location: NsPoint,
    pub modifier_flags: NsEventModifierFlags,
    pub timestamp: f64,
    pub window_number: u64,
    pub characters: String,
    pub characters_ignoring_modifiers: String,
    pub is_a_repeat: bool,
    pub key_code: u16,
    pub event_number: i64,
    pub click_count: usize,
    pub pressure: f32,
}

/// Accessibility role subset mirroring `NSAccessibilityRole`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum NsAccessibilityRole {
    Group,
}

/// Revalidating accessibility custom action mirroring `NSAccessibilityCustomAction`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsAccessibilityCustomAction {
    pub name: String,
    pub card_index: usize,
}

impl NsAccessibilityCustomAction {
    pub fn execute(
        &self,
        delegate: &VlcLibraryContainerCollectionViewDelegate,
        grid: &VlcLibraryCollectionView,
        data_source: &VlcLibraryContainerTestSource,
        window: &mut VlcLibraryWindow,
    ) -> bool {
        let Some(current_path) = grid.index_path_for_item_card(self.card_index) else {
            return false;
        };
        delegate.open_container_at_index_path(grid, data_source, window, current_path)
    }
}

/// Mirror of `vlc_ml_album_t` fixture metadata.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlAlbum {
    pub title: String,
    pub meta: VlcMeta,
}

impl VlcMlAlbum {
    pub fn new(title: impl Into<String>) -> Self {
        let title_str = title.into();
        let mut meta = VlcMeta::new();
        meta.set("title", title_str.clone());
        Self {
            title: title_str,
            meta,
        }
    }
}

/// Parent group context mirroring `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryParentGroupType {
    Unknown,
    Album,
}

/// Item kind mirroring `VLCMediaLibraryAlbum` vs `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMediaLibraryItemKind {
    Album(VlcMlAlbum),
    MediaItem { id: u64, title: String },
}

impl VlcMediaLibraryItemKind {
    /// Mirrors `[item conformsToProtocol:@protocol(VLCMediaLibraryContainerItem)]`.
    pub const fn is_container(&self) -> bool {
        matches!(self, Self::Album(_))
    }

    pub fn display_string(&self) -> &str {
        match self {
            Self::Album(album) => &album.title,
            Self::MediaItem { title, .. } => title,
        }
    }
}

/// Mirror of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub id: usize,
    pub item: VlcMediaLibraryItemKind,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    pub fn new(
        id: usize,
        item: VlcMediaLibraryItemKind,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self {
            id,
            item,
            parent_type,
        }
    }
}

/// Mirror of `VLCLibraryWindow` test double recording container opens.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindow {
    pub frame: NsRect,
    pub window_number: u64,
    pub released_when_closed: bool,
    pub is_closed: bool,
    pub open_count: usize,
    pub opened_item: Option<VlcLibraryRepresentedItem>,
    pub opening_view_id: Option<usize>,
}

impl VlcLibraryWindow {
    pub fn with_content_rect(frame: NsRect, window_number: u64) -> Self {
        Self {
            frame,
            window_number,
            released_when_closed: true,
            is_closed: false,
            open_count: 0,
            opened_item: None,
            opening_view_id: None,
        }
    }

    pub fn open_library_container(
        &mut self,
        item: VlcLibraryRepresentedItem,
        source_view_id: usize,
    ) -> bool {
        self.open_count += 1;
        self.opened_item = Some(item);
        self.opening_view_id = Some(source_view_id);
        true
    }

    pub fn close(&mut self) {
        self.is_closed = true;
    }
}

/// Hit-test target inside a collection view card.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CardHitTarget {
    Outside,
    CardView,
    PlayButton,
}

/// Mirror of `VLCLibraryContainerTestCard : VLCLibraryCollectionViewItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryContainerTestCard {
    pub card_index: usize,
    pub index_path: NsIndexPath,
    pub view_frame: NsRect,
    pub play_button_title: String,
    pub play_button_frame_in_view: NsRect,
    pub deselect_when_clicked_if_selected: bool,
    pub is_accessibility_element: bool,
    pub accessibility_label: Option<String>,
    pub accessibility_role: Option<NsAccessibilityRole>,
    pub accessibility_custom_actions: Vec<NsAccessibilityCustomAction>,
}

impl VlcLibraryContainerTestCard {
    pub fn load_view(card_index: usize, index_path: NsIndexPath, view_frame: NsRect) -> Self {
        Self {
            card_index,
            index_path,
            view_frame,
            play_button_title: String::from("Play"),
            play_button_frame_in_view: NsRect::new(5.0, 5.0, 50.0, 30.0),
            deselect_when_clicked_if_selected: false,
            is_accessibility_element: false,
            accessibility_label: None,
            accessibility_role: None,
            accessibility_custom_actions: Vec::new(),
        }
    }

    /// Converts a point in card-view coordinates to window/grid coordinates.
    pub fn view_point_to_window(&self, local: NsPoint) -> NsPoint {
        self.view_frame.convert_point_to_window(local)
    }

    /// Converts a point in `playButton` coordinates to window/grid coordinates.
    pub fn play_button_point_to_window(&self, local: NsPoint) -> NsPoint {
        let in_card = self.play_button_frame_in_view.convert_point_to_window(local);
        self.view_frame.convert_point_to_window(in_card)
    }

    pub fn hit_test_in_window(&self, point: NsPoint) -> CardHitTarget {
        if !self.view_frame.contains(point) {
            return CardHitTarget::Outside;
        }
        let local = self.view_frame.convert_point_from_window(point);
        if self.play_button_frame_in_view.contains(local) {
            CardHitTarget::PlayButton
        } else {
            CardHitTarget::CardView
        }
    }
}

/// Trait mirroring `VLCLibraryCollectionViewDataSource`.
pub trait VlcLibraryCollectionViewDataSource {
    fn number_of_items_in_section(&self, section: usize) -> usize;
    fn library_item_at_index_path(&self, index_path: NsIndexPath) -> Option<&VlcMediaLibraryItemKind>;
    fn represented_items_at_index_paths(
        &self,
        index_paths: &[NsIndexPath],
    ) -> Vec<VlcLibraryRepresentedItem>;
    fn index_path_for_library_item_id(&self, represented_id: usize) -> Option<NsIndexPath>;
    fn supplementary_detail_view_kind(&self) -> &'static str;
    fn reload_data(&mut self);
}

/// Mirror of `VLCLibraryContainerTestSource`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLibraryContainerTestSource {
    pub items: Vec<VlcLibraryRepresentedItem>,
}

impl VlcLibraryCollectionViewDataSource for VlcLibraryContainerTestSource {
    fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.items.len()
        } else {
            0
        }
    }

    fn library_item_at_index_path(&self, index_path: NsIndexPath) -> Option<&VlcMediaLibraryItemKind> {
        if index_path.section != 0 {
            return None;
        }
        self.items.get(index_path.item).map(|rep| &rep.item)
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &[NsIndexPath],
    ) -> Vec<VlcLibraryRepresentedItem> {
        index_paths
            .first()
            .filter(|p| p.section == 0)
            .and_then(|p| self.items.get(p.item).cloned())
            .into_iter()
            .collect()
    }

    fn index_path_for_library_item_id(&self, represented_id: usize) -> Option<NsIndexPath> {
        self.items
            .iter()
            .position(|candidate| candidate.id == represented_id)
            .map(|idx| NsIndexPath::for_item_in_section(idx, 0))
    }

    fn supplementary_detail_view_kind(&self) -> &'static str {
        "ContainerTestDetail"
    }

    fn reload_data(&mut self) {}
}

/// Click gesture recognizer descriptor attached to the grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickGestureRecognizer {
    pub delegate_id: usize,
    pub action_name: &'static str,
}

/// Mirror of `VLCLibraryContainerTestGesture : NSClickGestureRecognizer`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryContainerTestGesture {
    pub hit_point: NsPoint,
    pub action_name: &'static str,
}

impl VlcLibraryContainerTestGesture {
    pub fn new(hit_point: NsPoint, action_name: &'static str) -> Self {
        Self {
            hit_point,
            action_name,
        }
    }

    pub fn location_in_view(&self, view_frame: NsRect) -> NsPoint {
        view_frame.convert_point_from_window(self.hit_point)
    }
}

/// Mirror of `VLCLibraryCollectionView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionView {
    pub view_id: usize,
    pub frame: NsRect,
    pub selectable: bool,
    pub allows_multiple_selection: bool,
    pub selection_index_paths: BTreeSet<NsIndexPath>,
    pub registered_card_identifier: Option<String>,
    pub cards: Vec<VlcLibraryContainerTestCard>,
    pub gesture_recognizers: Vec<ClickGestureRecognizer>,
}

impl VlcLibraryCollectionView {
    pub fn new(view_id: usize, frame: NsRect) -> Self {
        Self {
            view_id,
            frame,
            selectable: false,
            allows_multiple_selection: false,
            selection_index_paths: BTreeSet::new(),
            registered_card_identifier: None,
            cards: Vec::new(),
            gesture_recognizers: Vec::new(),
        }
    }

    pub const fn number_of_sections(&self) -> usize {
        1
    }

    pub fn number_of_items_in_section(
        &self,
        data_source: &VlcLibraryContainerTestSource,
        section: usize,
    ) -> usize {
        data_source.number_of_items_in_section(section)
    }

    pub fn add_gesture_recognizer(&mut self, recognizer: ClickGestureRecognizer) {
        self.gesture_recognizers.push(recognizer);
    }

    pub fn set_selection_index_paths(&mut self, paths: impl IntoIterator<Item = NsIndexPath>) {
        self.selection_index_paths = paths.into_iter().collect();
    }

    pub fn reload_data(
        &mut self,
        data_source: &VlcLibraryContainerTestSource,
        delegate: &VlcLibraryContainerCollectionViewDelegate,
    ) {
        self.cards.clear();
        let count = data_source.number_of_items_in_section(0);
        let item_w = delegate.static_item_size.width;
        let item_h = delegate.static_item_size.height;
        let cols = (self.frame.size.width / item_w).floor().max(1.0) as usize;

        for idx in 0..count {
            let col = idx % cols;
            let row = idx / cols;
            let card_frame = NsRect::new(
                self.frame.origin.x + (col as f64) * item_w,
                self.frame.origin.y + (row as f64) * item_h,
                item_w,
                item_h,
            );
            let path = NsIndexPath::for_item_in_section(idx, 0);
            let card = VlcLibraryContainerTestCard::load_view(idx, path, card_frame);
            self.cards.push(card);
        }

        for idx in 0..count {
            let path = NsIndexPath::for_item_in_section(idx, 0);
            delegate.will_display_item(self, data_source, idx, path);
        }
    }

    pub fn item_at_index_path(&self, index_path: NsIndexPath) -> Option<&VlcLibraryContainerTestCard> {
        if index_path.section != 0 {
            return None;
        }
        self.cards.get(index_path.item)
    }

    pub fn index_path_for_item_card(&self, card_index: usize) -> Option<NsIndexPath> {
        self.cards.get(card_index).map(|card| card.index_path)
    }

    pub fn index_path_for_item_at_point(&self, point: NsPoint) -> Option<NsIndexPath> {
        self.cards
            .iter()
            .find(|card| card.view_frame.contains(point))
            .map(|card| card.index_path)
    }

    pub fn hit_test(&self, point: NsPoint) -> CardHitTarget {
        for card in &self.cards {
            let hit = card.hit_test_in_window(point);
            if hit != CardHitTarget::Outside {
                return hit;
            }
        }
        CardHitTarget::Outside
    }

    pub fn key_down(
        &self,
        event: &NsEvent,
        data_source: &VlcLibraryContainerTestSource,
        window: &mut VlcLibraryWindow,
        delegate: &VlcLibraryContainerCollectionViewDelegate,
    ) -> bool {
        delegate.handle_key_down(self, data_source, window, event)
    }
}

/// Pure-Rust port of `VLCLibraryContainerCollectionViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryContainerCollectionViewDelegate {
    pub delegate_id: usize,
    pub dynamic_item_sizing: bool,
    pub static_item_size: NsSize,
}

impl VlcLibraryContainerCollectionViewDelegate {
    pub const ACTIVATE_CONTAINER_ACTION: &'static str = "activateContainer:";

    pub fn init_with_collection_view(
        delegate_id: usize,
        collection_view: &mut VlcLibraryCollectionView,
    ) -> Self {
        collection_view.add_gesture_recognizer(ClickGestureRecognizer {
            delegate_id,
            action_name: Self::ACTIVATE_CONTAINER_ACTION,
        });
        Self {
            delegate_id,
            dynamic_item_sizing: true,
            static_item_size: FIXTURE_ITEM_SIZE,
        }
    }

    pub fn container_at_index_path(
        &self,
        collection_view: &VlcLibraryCollectionView,
        data_source: &VlcLibraryContainerTestSource,
        index_path: NsIndexPath,
    ) -> Option<VlcLibraryRepresentedItem> {
        if index_path.section >= collection_view.number_of_sections()
            || index_path.item >= collection_view.number_of_items_in_section(data_source, index_path.section)
        {
            return None;
        }
        let item = data_source.library_item_at_index_path(index_path)?;
        if !item.is_container() {
            return None;
        }
        data_source
            .represented_items_at_index_paths(&[index_path])
            .into_iter()
            .next()
    }

    pub fn open_container_at_index_path(
        &self,
        collection_view: &VlcLibraryCollectionView,
        data_source: &VlcLibraryContainerTestSource,
        window: &mut VlcLibraryWindow,
        index_path: NsIndexPath,
    ) -> bool {
        if window.is_closed {
            return false;
        }
        let Some(item) = self.container_at_index_path(collection_view, data_source, index_path) else {
            return false;
        };
        window.open_library_container(item, collection_view.view_id)
    }

    pub fn handle_key_down(
        &self,
        collection_view: &VlcLibraryCollectionView,
        data_source: &VlcLibraryContainerTestSource,
        window: &mut VlcLibraryWindow,
        event: &NsEvent,
    ) -> bool {
        if event.event_type != NsEventType::KeyDown {
            return false;
        }
        let mut chars = event.characters_ignoring_modifiers.chars();
        let Some(key) = chars.next() else {
            return false;
        };
        if chars.next().is_some()
            || event.modifier_flags.intersects(NsEventModifierFlags::ACTIVATION_FORBIDDEN_MASK)
            || collection_view.selection_index_paths.len() != 1
        {
            return false;
        }
        let is_enter_key = key == NS_CARRIAGE_RETURN_CHARACTER || key == NS_ENTER_CHARACTER;
        if !is_enter_key {
            return false;
        }
        let Some(&selected_path) = collection_view.selection_index_paths.iter().next() else {
            return false;
        };
        self.open_container_at_index_path(collection_view, data_source, window, selected_path)
    }

    pub fn gesture_recognizer_should_attempt_to_recognize_with_event(
        &self,
        collection_view: &VlcLibraryCollectionView,
        data_source: &VlcLibraryContainerTestSource,
        event: &NsEvent,
    ) -> bool {
        if event.modifier_flags.intersects(NsEventModifierFlags::ACTIVATION_FORBIDDEN_MASK) {
            return false;
        }
        if collection_view.hit_test(event.location) == CardHitTarget::PlayButton {
            return false;
        }
        let item_location = collection_view.frame.convert_point_from_window(event.location);
        let Some(index_path) = collection_view.index_path_for_item_at_point(item_location) else {
            return false;
        };
        self.container_at_index_path(collection_view, data_source, index_path)
            .is_some()
    }

    pub fn activate_container(
        &self,
        collection_view: &VlcLibraryCollectionView,
        data_source: &VlcLibraryContainerTestSource,
        window: &mut VlcLibraryWindow,
        gesture: &VlcLibraryContainerTestGesture,
    ) -> bool {
        if gesture.action_name != Self::ACTIVATE_CONTAINER_ACTION {
            return false;
        }
        let location = gesture.location_in_view(collection_view.frame);
        let Some(index_path) = collection_view.index_path_for_item_at_point(location) else {
            return false;
        };
        self.open_container_at_index_path(collection_view, data_source, window, index_path)
    }

    pub fn will_display_item(
        &self,
        collection_view: &mut VlcLibraryCollectionView,
        data_source: &VlcLibraryContainerTestSource,
        card_index: usize,
        index_path: NsIndexPath,
    ) {
        let container_item = self.container_at_index_path(collection_view, data_source, index_path);
        let Some(card) = collection_view.cards.get_mut(card_index) else {
            return;
        };
        card.deselect_when_clicked_if_selected = container_item.is_none();
        let Some(item) = container_item else {
            return;
        };
        card.is_accessibility_element = true;
        card.accessibility_label = Some(item.item.display_string().to_owned());
        card.accessibility_role = Some(NsAccessibilityRole::Group);
        card.accessibility_custom_actions = vec![NsAccessibilityCustomAction {
            name: String::from("Open"),
            card_index,
        }];
    }

    pub fn shows_inline_details_for_item_at_index_path(
        &self,
        collection_view: &VlcLibraryCollectionView,
        data_source: &VlcLibraryContainerTestSource,
        index_path: NsIndexPath,
    ) -> bool {
        self.container_at_index_path(collection_view, data_source, index_path)
            .is_none()
    }
}

/// Test fixture mirroring `VLCLibraryContainerCollectionViewDelegateTest`.
#[derive(Debug, Clone)]
pub struct VlcLibraryContainerCollectionViewDelegateFixture {
    pub window: VlcLibraryWindow,
    pub grid: VlcLibraryCollectionView,
    pub delegate: VlcLibraryContainerCollectionViewDelegate,
    pub data_source: VlcLibraryContainerTestSource,
    pub album_path: NsIndexPath,
    pub media_path: NsIndexPath,
}

impl VlcLibraryContainerCollectionViewDelegateFixture {
    pub fn set_up() -> Self {
        let frame = NsRect::new(0.0, 0.0, FIXTURE_GRID_WIDTH, FIXTURE_GRID_HEIGHT);
        let mut window = VlcLibraryWindow::with_content_rect(frame, 1);
        window.released_when_closed = false;

        let mut grid = VlcLibraryCollectionView::new(101, frame);
        grid.selectable = true;
        grid.allows_multiple_selection = true;
        grid.registered_card_identifier = Some(String::from("ContainerTestCard"));

        let mut delegate =
            VlcLibraryContainerCollectionViewDelegate::init_with_collection_view(1, &mut grid);
        delegate.dynamic_item_sizing = false;
        delegate.static_item_size = FIXTURE_ITEM_SIZE;

        let album = VlcMlAlbum::new("Fixture Album");
        let album_item = VlcMediaLibraryItemKind::Album(album);
        let media_item = VlcMediaLibraryItemKind::MediaItem {
            id: 2,
            title: String::from("Fixture Media"),
        };

        let mut data_source = VlcLibraryContainerTestSource::default();
        data_source.items = vec![
            VlcLibraryRepresentedItem::new(
                1,
                album_item,
                VlcMediaLibraryParentGroupType::Album,
            ),
            VlcLibraryRepresentedItem::new(
                2,
                media_item,
                VlcMediaLibraryParentGroupType::Album,
            ),
        ];

        let album_path = NsIndexPath::for_item_in_section(0, 0);
        let media_path = NsIndexPath::for_item_in_section(1, 0);

        grid.reload_data(&data_source, &delegate);

        Self {
            window,
            grid,
            delegate,
            data_source,
            album_path,
            media_path,
        }
    }

    pub fn tear_down(&mut self) {
        self.window.close();
    }

    pub fn key_event_with_character(
        &self,
        character: char,
        modifiers: NsEventModifierFlags,
    ) -> NsEvent {
        let mut characters = String::with_capacity(character.len_utf8());
        characters.push(character);
        NsEvent {
            event_type: NsEventType::KeyDown,
            location: NsPoint::ZERO,
            modifier_flags: modifiers,
            timestamp: 0.0,
            window_number: self.window.window_number,
            characters: characters.clone(),
            characters_ignoring_modifiers: characters,
            is_a_repeat: false,
            key_code: 0,
            event_number: 0,
            click_count: 1,
            pressure: 1.0,
        }
    }

    pub fn mouse_event_at_point(
        &self,
        point: NsPoint,
        modifiers: NsEventModifierFlags,
    ) -> NsEvent {
        NsEvent {
            event_type: NsEventType::LeftMouseDown,
            location: point,
            modifier_flags: modifiers,
            timestamp: 0.0,
            window_number: self.window.window_number,
            characters: String::new(),
            characters_ignoring_modifiers: String::new(),
            is_a_repeat: false,
            key_code: 0,
            event_number: 1,
            click_count: 1,
            pressure: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_return_and_keypad_enter_open_selected_album() {
        let mut fx = VlcLibraryContainerCollectionViewDelegateFixture::set_up();
        fx.grid.set_selection_index_paths([fx.album_path]);

        let ret_event =
            fx.key_event_with_character(NS_CARRIAGE_RETURN_CHARACTER, NsEventModifierFlags::NONE);
        assert!(fx
            .grid
            .key_down(&ret_event, &fx.data_source, &mut fx.window, &fx.delegate));
        assert_eq!(fx.window.open_count, 1);
        assert_eq!(
            fx.window.opened_item.as_ref(),
            fx.data_source.items.first()
        );
        assert_eq!(fx.window.opening_view_id, Some(fx.grid.view_id));

        let keypad_enter = fx.key_event_with_character(
            NS_ENTER_CHARACTER,
            NsEventModifierFlags::NUMERIC_PAD,
        );
        assert!(fx.grid.key_down(
            &keypad_enter,
            &fx.data_source,
            &mut fx.window,
            &fx.delegate
        ));
        assert_eq!(fx.window.open_count, 2);

        fx.tear_down();
    }

    #[test]
    fn test_activation_rejects_modified_keys_multiple_selections_and_media() {
        let mut fx = VlcLibraryContainerCollectionViewDelegateFixture::set_up();
        let enter =
            fx.key_event_with_character(NS_CARRIAGE_RETURN_CHARACTER, NsEventModifierFlags::NONE);

        fx.grid.set_selection_index_paths([fx.album_path]);
        let selection_modifiers = [
            NsEventModifierFlags::SHIFT,
            NsEventModifierFlags::CONTROL,
            NsEventModifierFlags::OPTION,
            NsEventModifierFlags::COMMAND,
        ];
        for modifier in selection_modifiers {
            let modified_enter =
                fx.key_event_with_character(NS_CARRIAGE_RETURN_CHARACTER, modifier);
            assert!(!fx.delegate.handle_key_down(
                &fx.grid,
                &fx.data_source,
                &mut fx.window,
                &modified_enter
            ));
        }

        fx.grid
            .set_selection_index_paths([fx.album_path, fx.media_path]);
        assert!(!fx
            .delegate
            .handle_key_down(&fx.grid, &fx.data_source, &mut fx.window, &enter));

        fx.grid.set_selection_index_paths([fx.media_path]);
        assert!(!fx
            .delegate
            .handle_key_down(&fx.grid, &fx.data_source, &mut fx.window, &enter));

        fx.grid.set_selection_index_paths([]);
        assert!(!fx
            .delegate
            .handle_key_down(&fx.grid, &fx.data_source, &mut fx.window, &enter));

        let invalid_path = NsIndexPath::for_item_in_section(fx.data_source.items.len(), 0);
        assert!(!fx.delegate.open_container_at_index_path(
            &fx.grid,
            &fx.data_source,
            &mut fx.window,
            invalid_path
        ));

        let invalid_section =
            NsIndexPath::for_item_in_section(0, fx.grid.number_of_sections());
        assert!(!fx.delegate.open_container_at_index_path(
            &fx.grid,
            &fx.data_source,
            &mut fx.window,
            invalid_section
        ));

        assert!(!fx.delegate.shows_inline_details_for_item_at_index_path(
            &fx.grid,
            &fx.data_source,
            fx.album_path
        ));
        assert!(fx.delegate.shows_inline_details_for_item_at_index_path(
            &fx.grid,
            &fx.data_source,
            fx.media_path
        ));
        assert_eq!(fx.window.open_count, 0);

        fx.tear_down();
    }

    #[test]
    fn test_click_opens_album_but_leaves_its_play_button_and_media_alone() {
        let mut fx = VlcLibraryContainerCollectionViewDelegateFixture::set_up();
        let album_card = fx.grid.item_at_index_path(fx.album_path).expect("album card");
        let media_card = fx.grid.item_at_index_path(fx.media_path).expect("media card");
        let click = fx
            .grid
            .gesture_recognizers
            .last()
            .expect("click recognizer")
            .clone();
        assert_eq!(click.delegate_id, fx.delegate.delegate_id);

        let album_point = album_card.view_point_to_window(NsPoint::new(75.0, 75.0));
        let button_point = album_card.play_button_point_to_window(NsPoint::new(20.0, 15.0));
        let media_point = media_card.view_point_to_window(NsPoint::new(75.0, 75.0));

        let album_event = fx.mouse_event_at_point(album_point, NsEventModifierFlags::NONE);
        let button_event = fx.mouse_event_at_point(button_point, NsEventModifierFlags::NONE);
        let media_event = fx.mouse_event_at_point(media_point, NsEventModifierFlags::NONE);
        let modified_event = fx.mouse_event_at_point(album_point, NsEventModifierFlags::SHIFT);

        assert!(fx
            .delegate
            .gesture_recognizer_should_attempt_to_recognize_with_event(
                &fx.grid,
                &fx.data_source,
                &album_event
            ));
        assert!(!fx
            .delegate
            .gesture_recognizer_should_attempt_to_recognize_with_event(
                &fx.grid,
                &fx.data_source,
                &button_event
            ));
        assert!(!fx
            .delegate
            .gesture_recognizer_should_attempt_to_recognize_with_event(
                &fx.grid,
                &fx.data_source,
                &media_event
            ));
        assert!(!fx
            .delegate
            .gesture_recognizer_should_attempt_to_recognize_with_event(
                &fx.grid,
                &fx.data_source,
                &modified_event
            ));

        let recognized_click =
            VlcLibraryContainerTestGesture::new(album_point, click.action_name);
        assert!(fx.delegate.activate_container(
            &fx.grid,
            &fx.data_source,
            &mut fx.window,
            &recognized_click
        ));
        assert_eq!(fx.window.open_count, 1);
        assert_eq!(
            fx.window.opened_item.as_ref(),
            fx.data_source.items.first()
        );

        fx.tear_down();
    }

    #[test]
    fn test_accessibility_open_revalidates_the_current_card() {
        let mut fx = VlcLibraryContainerCollectionViewDelegateFixture::set_up();
        let album_card = fx.grid.item_at_index_path(fx.album_path).expect("album card");
        let media_card = fx.grid.item_at_index_path(fx.media_path).expect("media card");

        assert!(album_card.is_accessibility_element);
        assert_eq!(album_card.accessibility_custom_actions.len(), 1);
        assert_eq!(media_card.accessibility_custom_actions.len(), 0);
        assert!(!album_card.deselect_when_clicked_if_selected);

        let open = album_card.accessibility_custom_actions[0].clone();
        assert!(open.execute(&fx.delegate, &fx.grid, &fx.data_source, &mut fx.window));
        assert_eq!(fx.window.open_count, 1);
        assert_eq!(
            fx.window.opened_item.as_ref(),
            fx.data_source.items.first()
        );

        // The old action may still be held by AppKit when its index now represents media.
        fx.data_source.items.reverse();
        fx.delegate.will_display_item(
            &mut fx.grid,
            &fx.data_source,
            fx.album_path.item,
            fx.album_path,
        );

        let updated_card = fx.grid.item_at_index_path(fx.album_path).expect("updated card");
        assert!(updated_card.deselect_when_clicked_if_selected);
        assert!(!open.execute(&fx.delegate, &fx.grid, &fx.data_source, &mut fx.window));
        assert_eq!(fx.window.open_count, 1);

        fx.tear_down();
    }
}
