//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryWindowToolbarDelegate.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under the GNU General Public License as published by the Free
//!   Software Foundation; either version 2 of the License, or (at your option)
//!   any later version (GPL-2.0-or-later), compatible with LGPL-2.1-or-later
//!   for shared VLC interface bindings.
//!
//! Declares `VLCLibraryWindowToolbarDisplayFlags`, the tracking separator
//! toolbar item identifier constant, and the `VLCLibraryWindowToolbarDelegate`
//! interface (`NSToolbarDelegate`) managing macOS library window toolbar items,
//! visibility flags, renderer controls, and section title state.

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};

/// Standard AppKit flexible space toolbar item identifier (`NSToolbarFlexibleSpaceItemIdentifier`).
pub const NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER: &str = "NSToolbarFlexibleSpaceItemIdentifier";

/// Exported identifier for the navigation sidebar tracking separator toolbar item.
///
/// Mirrors `extern NSString * const VLCLibraryWindowTrackingSeparatorToolbarItemIdentifier;`.
pub const VLC_LIBRARY_WINDOW_TRACKING_SEPARATOR_TOOLBAR_ITEM_IDENTIFIER: &str =
    "VLCLibraryWindowTrackingSeparatorToolbarItemIdentifier";

/// Upstream Objective-C symbol alias for
/// `VLC_LIBRARY_WINDOW_TRACKING_SEPARATOR_TOOLBAR_ITEM_IDENTIFIER`.
#[allow(non_upper_case_globals)]
pub const VLCLibraryWindowTrackingSeparatorToolbarItemIdentifier: &str =
    VLC_LIBRARY_WINDOW_TRACKING_SEPARATOR_TOOLBAR_ITEM_IDENTIFIER;

/// Internal identifier for the clear playback history toolbar item.
pub const VLC_LIBRARY_WINDOW_CLEAR_HISTORY_TOOLBAR_ITEM_IDENTIFIER: &str =
    "VLCLibraryWindowClearHistoryToolbarItemIdentifier";

/// Internal identifier for the dynamic section title toolbar item.
pub const VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER: &str =
    "VLCLibraryWindowSectionTitleToolbarItemIdentifier";

/// Bitmask of toolbar items displayed by the macOS library window.
///
/// Mirrors `typedef NS_OPTIONS(NSUInteger, VLCLibraryWindowToolbarDisplayFlags)`.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash)]
#[repr(transparent)]
pub struct VlcLibraryWindowToolbarDisplayFlags(pub usize);

/// Upstream Objective-C type alias for `VlcLibraryWindowToolbarDisplayFlags`.
pub type VLCLibraryWindowToolbarDisplayFlags = VlcLibraryWindowToolbarDisplayFlags;

impl VlcLibraryWindowToolbarDisplayFlags {
    /// No toolbar items displayed (`0`).
    pub const NONE: Self = Self(0);
    /// `VLCLibraryWindowToolbarDisplayFlagNavigationButtons` (`1 << 0`).
    pub const NAVIGATION_BUTTONS: Self = Self(1 << 0);
    /// `VLCLibraryWindowToolbarDisplayFlagToggleViewModeSegmentButton` (`1 << 1`).
    pub const TOGGLE_VIEW_MODE_SEGMENT_BUTTON: Self = Self(1 << 1);
    /// `VLCLibraryWindowToolbarDisplayFlagSortOrderButton` (`1 << 2`).
    pub const SORT_ORDER_BUTTON: Self = Self(1 << 2);
    /// `VLCLibraryWindowToolbarDisplayFlagLibrarySearchBar` (`1 << 3`).
    pub const LIBRARY_SEARCH_BAR: Self = Self(1 << 3);
    /// `VLCLibraryWindowToolbarDisplayFlagClearHistoryButton` (`1 << 4`).
    pub const CLEAR_HISTORY_BUTTON: Self = Self(1 << 4);
    /// `VLCLibraryWindowToolbarDisplayFlagBackButton` (`1 << 5`).
    pub const BACK_BUTTON: Self = Self(1 << 5);

    /// Mask containing all defined display flags.
    pub const ALL: Self = Self(
        Self::NAVIGATION_BUTTONS.0
            | Self::TOGGLE_VIEW_MODE_SEGMENT_BUTTON.0
            | Self::SORT_ORDER_BUTTON.0
            | Self::LIBRARY_SEARCH_BAR.0
            | Self::CLEAR_HISTORY_BUTTON.0
            | Self::BACK_BUTTON.0,
    );

    /// Returns an empty flag set (`0`).
    pub const fn empty() -> Self {
        Self::NONE
    }

    /// Returns the raw `NSUInteger`-compatible bitmask value.
    pub const fn bits(self) -> usize {
        self.0
    }

    /// Constructs flags from a raw bitmask if only known bits are set.
    pub const fn from_bits(bits: usize) -> Option<Self> {
        if (bits & !Self::ALL.0) == 0 {
            Some(Self(bits))
        } else {
            None
        }
    }

    /// Constructs flags from a raw bitmask, masking out unknown bits.
    pub const fn from_bits_truncate(bits: usize) -> Self {
        Self(bits & Self::ALL.0)
    }

    /// Returns `true` when no display flags are active.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` when every flag in `other` is present in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` when any flag in `other` is present in `self`.
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    /// Returns the bitwise union (`self | other`).
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns the bitwise intersection (`self & other`).
    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Returns the bitwise set difference (`self & !other`).
    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Sets all flags from `other` in `self`.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Clears all flags from `other` in `self`.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

/// Upstream `NS_OPTIONS` enumerator constant aliases.
#[allow(non_upper_case_globals)]
pub const VLCLibraryWindowToolbarDisplayFlagNavigationButtons: VlcLibraryWindowToolbarDisplayFlags =
    VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS;
#[allow(non_upper_case_globals)]
pub const VLCLibraryWindowToolbarDisplayFlagToggleViewModeSegmentButton:
    VlcLibraryWindowToolbarDisplayFlags =
    VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON;
#[allow(non_upper_case_globals)]
pub const VLCLibraryWindowToolbarDisplayFlagSortOrderButton: VlcLibraryWindowToolbarDisplayFlags =
    VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON;
#[allow(non_upper_case_globals)]
pub const VLCLibraryWindowToolbarDisplayFlagLibrarySearchBar: VlcLibraryWindowToolbarDisplayFlags =
    VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR;
#[allow(non_upper_case_globals)]
pub const VLCLibraryWindowToolbarDisplayFlagClearHistoryButton:
    VlcLibraryWindowToolbarDisplayFlags =
    VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON;
#[allow(non_upper_case_globals)]
pub const VLCLibraryWindowToolbarDisplayFlagBackButton: VlcLibraryWindowToolbarDisplayFlags =
    VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON;

impl BitOr for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for VlcLibraryWindowToolbarDisplayFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for VlcLibraryWindowToolbarDisplayFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl BitXor for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;

    fn bitxor(self, rhs: Self) -> Self::Output {
        Self(self.0 ^ rhs.0)
    }
}

impl BitXorAssign for VlcLibraryWindowToolbarDisplayFlags {
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0;
    }
}

impl Not for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self(!self.0 & Self::ALL.0)
    }
}

/// Toolbar item visibility priority mirroring `NSToolbarItemVisibilityPriority`.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum ToolbarItemVisibilityPriority {
    Low,
    #[default]
    Standard,
    High,
    User,
}

/// Pure-Rust model of AppKit `NSToolbarItem` referenced by `VLCLibraryWindowToolbarDelegate.h`.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarItem {
    pub item_identifier: String,
    pub label: String,
    pub palette_label: String,
    pub tool_tip: String,
    pub min_size: Option<(f64, f64)>,
    pub max_size: Option<(f64, f64)>,
    pub visibility_priority: ToolbarItemVisibilityPriority,
    pub bordered: bool,
    pub alpha_value: f64,
}

impl ToolbarItem {
    /// Creates a new toolbar item with the given `NSToolbarItemIdentifier`.
    pub fn new(item_identifier: impl Into<String>) -> Self {
        let id = item_identifier.into();
        Self {
            label: id.clone(),
            palette_label: id.clone(),
            item_identifier: id,
            tool_tip: String::new(),
            min_size: None,
            max_size: None,
            visibility_priority: ToolbarItemVisibilityPriority::Standard,
            bordered: true,
            alpha_value: 1.0,
        }
    }
}

/// Pure-Rust model of AppKit `NSToolbar` holding ordered toolbar items.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Toolbar {
    pub identifier: String,
    pub allows_user_customization: bool,
    pub items: Vec<ToolbarItem>,
}

impl Toolbar {
    /// Creates an empty toolbar with the specified identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            allows_user_customization: false,
            items: Vec::new(),
        }
    }

    /// Returns the index of the first item matching `identifier`.
    pub fn index_of_identifier(&self, identifier: &str) -> Option<usize> {
        self.items
            .iter()
            .position(|item| item.item_identifier == identifier)
    }

    /// Returns `true` if an item with `identifier` is currently in the toolbar.
    pub fn contains_identifier(&self, identifier: &str) -> bool {
        self.index_of_identifier(identifier).is_some()
    }

    /// Inserts `item` at `index` (clamped to `self.items.len()`).
    pub fn insert_item(&mut self, item: ToolbarItem, index: usize) {
        let clamped = index.min(self.items.len());
        self.items.insert(clamped, item);
    }

    /// Removes the item matching `identifier`, returning `true` if removed.
    pub fn remove_item_with_identifier(&mut self, identifier: &str) -> bool {
        if let Some(idx) = self.index_of_identifier(identifier) {
            self.items.remove(idx);
            true
        } else {
            false
        }
    }
}

/// Forward-declared representation of `@class VLCLibraryPage` from `VLCLibraryWindowToolbarDelegate.h`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VlcLibraryPage {
    pub view_id: u64,
    pub attached_to_window: bool,
    pub shows_page_title: bool,
    pub content_scrolled: bool,
}

/// Upstream Objective-C type alias for `VlcLibraryPage`.
pub type VLCLibraryPage = VlcLibraryPage;

/// Forward-declared representation of `@class VLCLibraryWindow` from `VLCLibraryWindowToolbarDelegate.h`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VlcLibraryWindow {
    pub filter_string: String,
    pub has_attached_sheet: bool,
    pub is_history_segment: bool,
}

/// Upstream Objective-C type alias for `VlcLibraryWindow`.
pub type VLCLibraryWindow = VlcLibraryWindow;

impl VlcLibraryWindow {
    /// Clears the active library filter string (`clearFilterString`).
    pub fn clear_filter_string(&mut self) {
        self.filter_string.clear();
    }
}

/// Pure-Rust trait mirroring AppKit's `NSToolbarDelegate` protocol implemented by
/// `VLCLibraryWindowToolbarDelegate`.
pub trait ToolbarDelegate {
    /// Mirrors `- (NSToolbarItem *)toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:`.
    fn toolbar_item_for_identifier(
        &mut self,
        item_identifier: &str,
        will_be_inserted_into_toolbar: bool,
    ) -> Option<ToolbarItem>;
}

/// Pure-Rust representation of
/// `@interface VLCLibraryWindowToolbarDelegate : NSObject<NSToolbarDelegate>`.
#[derive(Clone, Debug, PartialEq)]
pub struct VlcLibraryWindowToolbarDelegate {
    pub library_window: Option<VlcLibraryWindow>,
    pub toolbar: Toolbar,
    tracking_separator_toolbar_item: Option<ToolbarItem>,

    pub vlc_icon_toolbar_item: ToolbarItem,
    pub toggle_nav_sidebar_toolbar_item: ToolbarItem,
    pub backwards_toolbar_item: ToolbarItem,
    pub forwards_toolbar_item: ToolbarItem,
    pub library_view_mode_toolbar_item: ToolbarItem,
    pub sort_order_toolbar_item: ToolbarItem,
    pub flexible_space_toolbar_item: ToolbarItem,
    pub library_search_toolbar_item: ToolbarItem,
    pub toggle_play_queue_toolbar_item: ToolbarItem,
    pub renderers_toolbar_item: ToolbarItem,

    clear_history_toolbar_item: Option<ToolbarItem>,
    section_title_toolbar_item: Option<ToolbarItem>,
    section_page: Option<VlcLibraryPage>,
    section_title: String,
    section_title_animation_generation: usize,
    section_title_visible: bool,
    renderer_menu_open_requests: usize,
    last_renderer_sender: Option<String>,
}

/// Upstream Objective-C type alias for `VlcLibraryWindowToolbarDelegate`.
pub type VLCLibraryWindowToolbarDelegate = VlcLibraryWindowToolbarDelegate;

impl Default for VlcLibraryWindowToolbarDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryWindowToolbarDelegate {
    /// Creates a new `VlcLibraryWindowToolbarDelegate` initialized with default
    /// toolbar item identifiers and baseline layout mirroring XIB outlets.
    pub fn new() -> Self {
        let mut vlc_icon = ToolbarItem::new("VLCIconToolbarItem");
        vlc_icon.min_size = Some((18.0, 18.0));
        vlc_icon.max_size = Some((18.0, 18.0));

        let toggle_nav_sidebar = ToolbarItem::new("NSToolbarToggleSidebarItemIdentifier");
        let backwards = ToolbarItem::new("VLCBackwardsToolbarItem");
        let forwards = ToolbarItem::new("VLCForwardsToolbarItem");
        let mut library_view_mode = ToolbarItem::new("VLCLibraryViewModeToolbarItem");
        library_view_mode.tool_tip = "Grid View or List View".to_owned();

        let mut sort_order = ToolbarItem::new("VLCSortOrderToolbarItem");
        sort_order.tool_tip = "Select Sorting Mode".to_owned();

        let flexible_space = ToolbarItem::new(NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER);
        let library_search = ToolbarItem::new("VLCLibrarySearchToolbarItem");

        let mut toggle_play_queue = ToolbarItem::new("VLCTogglePlayQueueToolbarItem");
        toggle_play_queue.tool_tip = "Toggle Play Queue".to_owned();

        let renderers = ToolbarItem::new("VLCRenderersToolbarItem");

        let tracking_separator =
            ToolbarItem::new(VLC_LIBRARY_WINDOW_TRACKING_SEPARATOR_TOOLBAR_ITEM_IDENTIFIER);

        let mut toolbar = Toolbar::new("VLCLibraryWindowToolbar");
        toolbar.items = vec![
            vlc_icon.clone(),
            toggle_nav_sidebar.clone(),
            tracking_separator.clone(),
            flexible_space.clone(),
            toggle_play_queue.clone(),
        ];

        Self {
            library_window: Some(VlcLibraryWindow::default()),
            toolbar,
            tracking_separator_toolbar_item: Some(tracking_separator),
            vlc_icon_toolbar_item: vlc_icon,
            toggle_nav_sidebar_toolbar_item: toggle_nav_sidebar,
            backwards_toolbar_item: backwards,
            forwards_toolbar_item: forwards,
            library_view_mode_toolbar_item: library_view_mode,
            sort_order_toolbar_item: sort_order,
            flexible_space_toolbar_item: flexible_space,
            library_search_toolbar_item: library_search,
            toggle_play_queue_toolbar_item: toggle_play_queue,
            renderers_toolbar_item: renderers,
            clear_history_toolbar_item: None,
            section_title_toolbar_item: None,
            section_page: None,
            section_title: String::new(),
            section_title_animation_generation: 0,
            section_title_visible: false,
            renderer_menu_open_requests: 0,
            last_renderer_sender: None,
        }
    }

    /// Read-only getter mirroring `@property (readonly, strong) NSToolbarItem *trackingSeparatorToolbarItem;`.
    pub fn tracking_separator_toolbar_item(&self) -> Option<&ToolbarItem> {
        self.tracking_separator_toolbar_item.as_ref()
    }

    /// Returns the currently displayed section title string, if any.
    pub fn section_title(&self) -> &str {
        &self.section_title
    }

    /// Returns whether the toolbar section title item is currently visible.
    pub fn is_section_title_visible(&self) -> bool {
        self.section_title_visible
    }

    /// Returns how many times `renderer_control_action` was triggered.
    pub fn renderer_menu_open_requests(&self) -> usize {
        self.renderer_menu_open_requests
    }

    /// Mirrors `- (IBAction)rendererControlAction:(id)sender;`.
    pub fn renderer_control_action(&mut self, sender_identifier: Option<&str>) -> VlcResult<()> {
        self.renderer_menu_open_requests = self.renderer_menu_open_requests.saturating_add(1);
        self.last_renderer_sender = sender_identifier.map(str::to_owned);
        Ok(())
    }

    /// Mirrors `- (void)applyVisiblityFlags:(VLCLibraryWindowToolbarDisplayFlags)flags;`
    /// (preserving upstream method spelling).
    pub fn apply_visiblity_flags(&mut self, flags: VlcLibraryWindowToolbarDisplayFlags) {
        let forwards_visible = flags.contains(VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS);
        let backwards_visible =
            forwards_visible || flags.contains(VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON);
        self.set_backwards_and_forwards_visible(backwards_visible, forwards_visible);
        self.set_sort_order_toolbar_item_visible(
            flags.contains(VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON),
        );
        self.set_library_search_toolbar_item_visible(
            flags.contains(VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR),
        );
        self.set_view_mode_toolbar_item_visible(
            flags.contains(VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON),
        );
        self.set_clear_history_toolbar_item_visible(
            flags.contains(VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON),
        );
    }

    /// Ergonomic alias for [`Self::apply_visiblity_flags`].
    pub fn apply_visibility_flags(&mut self, flags: VlcLibraryWindowToolbarDisplayFlags) {
        self.apply_visiblity_flags(flags);
    }

    /// Mirrors `- (void)updateSectionTitle:(NSString *)title page:(nullable VLCLibraryPage *)page;`.
    pub fn update_section_title(&mut self, title: &str, page: Option<&VlcLibraryPage>) {
        let prev_view = self.section_page.as_ref().map(|p| p.view_id);
        let next_view = page.map(|p| p.view_id);
        if prev_view != next_view {
            self.hide_section_title_immediately();
        }
        self.section_title = title.to_owned();
        self.section_page = page.cloned();
        self.update_section_title_visibility();
    }

    fn clear_history_toolbar_item(&mut self) -> ToolbarItem {
        if let Some(item) = &self.clear_history_toolbar_item {
            return item.clone();
        }
        let mut item = ToolbarItem::new(VLC_LIBRARY_WINDOW_CLEAR_HISTORY_TOOLBAR_ITEM_IDENTIFIER);
        item.label = "Clear History".to_owned();
        item.palette_label = "Clear History".to_owned();
        item.tool_tip = "Clear playback history".to_owned();
        item.bordered = true;
        self.clear_history_toolbar_item = Some(item.clone());
        item
    }

    fn hide_toolbar_item(&mut self, item_identifier: &str) {
        self.toolbar.remove_item_with_identifier(item_identifier);
    }

    fn insert_toolbar_item_in_front_of(
        &mut self,
        toolbar_item: &ToolbarItem,
        preceding_candidates: &[ToolbarItem],
    ) {
        if toolbar_item.item_identifier.is_empty() {
            return;
        }

        let mut index_map = HashMap::with_capacity(self.toolbar.items.len());
        for (idx, item) in self.toolbar.items.iter().enumerate() {
            index_map.insert(item.item_identifier.clone(), idx);
        }

        if index_map.contains_key(&toolbar_item.item_identifier) {
            return;
        }

        for candidate in preceding_candidates {
            if let Some(&idx) = index_map.get(&candidate.item_identifier) {
                self.toolbar.insert_item(toolbar_item.clone(), idx + 1);
                return;
            }
        }

        self.toolbar.insert_item(toolbar_item.clone(), 0);
    }

    fn leading_anchor_items(&self) -> Vec<ToolbarItem> {
        let mut anchors = Vec::with_capacity(3);
        if let Some(sep) = &self.tracking_separator_toolbar_item {
            anchors.push(sep.clone());
        }
        anchors.push(self.toggle_nav_sidebar_toolbar_item.clone());
        anchors.push(self.vlc_icon_toolbar_item.clone());
        anchors
    }

    fn set_backwards_and_forwards_visible(
        &mut self,
        backwards_visible: bool,
        forwards_visible: bool,
    ) {
        if !forwards_visible {
            let id = self.forwards_toolbar_item.item_identifier.clone();
            self.hide_toolbar_item(&id);
        }
        if !backwards_visible {
            let id = self.backwards_toolbar_item.item_identifier.clone();
            self.hide_toolbar_item(&id);
            return;
        }

        let anchors = self.leading_anchor_items();
        let backwards = self.backwards_toolbar_item.clone();
        self.insert_toolbar_item_in_front_of(&backwards, &anchors);

        if !forwards_visible {
            return;
        }
        let mut forward_anchors = Vec::with_capacity(anchors.len() + 1);
        forward_anchors.push(backwards);
        forward_anchors.extend(anchors);
        let forwards = self.forwards_toolbar_item.clone();
        self.insert_toolbar_item_in_front_of(&forwards, &forward_anchors);
    }

    fn set_sort_order_toolbar_item_visible(&mut self, visible: bool) {
        if !visible {
            let id = self.sort_order_toolbar_item.item_identifier.clone();
            self.hide_toolbar_item(&id);
            return;
        }

        let mut anchors = vec![
            self.library_view_mode_toolbar_item.clone(),
            self.forwards_toolbar_item.clone(),
            self.backwards_toolbar_item.clone(),
        ];
        anchors.extend(self.leading_anchor_items());
        let item = self.sort_order_toolbar_item.clone();
        self.insert_toolbar_item_in_front_of(&item, &anchors);
    }

    fn set_library_search_toolbar_item_visible(&mut self, visible: bool) {
        if !visible {
            let id = self.library_search_toolbar_item.item_identifier.clone();
            self.hide_toolbar_item(&id);
            if let Some(window) = &mut self.library_window {
                window.clear_filter_string();
            }
            return;
        }

        let mut current = self.toolbar.items.clone();
        if current
            .last()
            .is_some_and(|item| item.item_identifier == self.toggle_play_queue_toolbar_item.item_identifier)
        {
            current.pop();
        }
        current.reverse();
        let search = self.library_search_toolbar_item.clone();
        self.insert_toolbar_item_in_front_of(&search, &current);
    }

    fn set_view_mode_toolbar_item_visible(&mut self, visible: bool) {
        if !visible {
            let id = self.library_view_mode_toolbar_item.item_identifier.clone();
            self.hide_toolbar_item(&id);
            return;
        }

        let mut anchors = vec![
            self.forwards_toolbar_item.clone(),
            self.backwards_toolbar_item.clone(),
        ];
        anchors.extend(self.leading_anchor_items());
        let item = self.library_view_mode_toolbar_item.clone();
        self.insert_toolbar_item_in_front_of(&item, &anchors);
    }

    fn set_clear_history_toolbar_item_visible(&mut self, visible: bool) {
        let item = self.clear_history_toolbar_item();
        if !visible {
            self.hide_toolbar_item(&item.item_identifier);
            return;
        }
        let flex = self.flexible_space_toolbar_item.clone();
        self.insert_toolbar_item_in_front_of(&item, &[flex]);
    }

    fn hide_section_title_immediately(&mut self) {
        self.section_title_visible = false;
        self.section_title_animation_generation =
            self.section_title_animation_generation.saturating_add(1);
        if let Some(item) = self.section_title_toolbar_item.as_ref() {
            let id = item.item_identifier.clone();
            self.hide_toolbar_item(&id);
        }
    }

    fn set_section_title_visible(&mut self, visible: bool) {
        if self.section_title_visible == visible {
            return;
        }
        self.section_title_visible = visible;
        self.section_title_animation_generation =
            self.section_title_animation_generation.saturating_add(1);
        if let Some(item) = self.section_title_toolbar_item.as_mut() {
            item.alpha_value = if visible { 1.0 } else { 0.0 };
        }
        if !visible {
            if let Some(item) = self.section_title_toolbar_item.as_ref() {
                let id = item.item_identifier.clone();
                self.hide_toolbar_item(&id);
            }
        }
    }

    fn update_section_title_visibility(&mut self) {
        let Some(page) = self.section_page.as_ref() else {
            self.hide_section_title_immediately();
            return;
        };
        if !page.attached_to_window || self.library_window.is_none() || self.section_title.is_empty()
        {
            self.hide_section_title_immediately();
            return;
        }
        if page.shows_page_title && !page.content_scrolled {
            self.set_section_title_visible(false);
            return;
        }

        let label_matches = self
            .section_title_toolbar_item
            .as_ref()
            .is_some_and(|item| item.label == self.section_title);

        if !label_matches {
            self.hide_section_title_immediately();
            let mut item =
                ToolbarItem::new(VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER);
            item.visibility_priority = ToolbarItemVisibilityPriority::Low;
            item.label = self.section_title.clone();
            item.tool_tip = self.section_title.clone();
            item.bordered = false;
            item.alpha_value = 0.0;
            self.section_title_toolbar_item = Some(item);
        }

        if let Some(item) = self.section_title_toolbar_item.clone() {
            if !self
                .toolbar
                .contains_identifier(VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER)
            {
                if let Some(flex_index) = self
                    .toolbar
                    .index_of_identifier(NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER)
                {
                    self.toolbar.insert_item(item, flex_index);
                } else {
                    return;
                }
            }
        }
        self.set_section_title_visible(true);
    }
}

impl ToolbarDelegate for VlcLibraryWindowToolbarDelegate {
    fn toolbar_item_for_identifier(
        &mut self,
        item_identifier: &str,
        _will_be_inserted_into_toolbar: bool,
    ) -> Option<ToolbarItem> {
        if item_identifier == VLC_LIBRARY_WINDOW_CLEAR_HISTORY_TOOLBAR_ITEM_IDENTIFIER {
            return Some(self.clear_history_toolbar_item());
        }
        if item_identifier == VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER {
            return self.section_title_toolbar_item.clone();
        }
        if item_identifier == VLC_LIBRARY_WINDOW_TRACKING_SEPARATOR_TOOLBAR_ITEM_IDENTIFIER {
            return Some(ToolbarItem::new(
                VLC_LIBRARY_WINDOW_TRACKING_SEPARATOR_TOOLBAR_ITEM_IDENTIFIER,
            ));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_flags_bitwise_semantics_and_constants() {
        let combined = VLCLibraryWindowToolbarDisplayFlagNavigationButtons
            | VLCLibraryWindowToolbarDisplayFlagSortOrderButton
            | VLCLibraryWindowToolbarDisplayFlagLibrarySearchBar;

        assert_eq!(combined.bits(), (1 << 0) | (1 << 2) | (1 << 3));
        assert!(combined.contains(VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS));
        assert!(combined.contains(VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON));
        assert!(!combined.contains(VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON));
        assert_eq!(
            VlcLibraryWindowToolbarDisplayFlags::from_bits(1 << 6),
            None
        );
        assert_eq!(
            VlcLibraryWindowToolbarDisplayFlags::from_bits_truncate((1 << 5) | (1 << 9)),
            VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON
        );
        assert_eq!(
            VLCLibraryWindowTrackingSeparatorToolbarItemIdentifier,
            "VLCLibraryWindowTrackingSeparatorToolbarItemIdentifier"
        );
    }

    #[test]
    fn apply_visibility_flags_inserts_and_hides_items_in_order() {
        let mut delegate = VlcLibraryWindowToolbarDelegate::new();
        if let Some(win) = delegate.library_window.as_mut() {
            win.filter_string = "concert".to_owned();
        }

        let flags = VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS
            | VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON
            | VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON
            | VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR
            | VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON;

        delegate.apply_visiblity_flags(flags);

        let ids: Vec<&str> = delegate
            .toolbar
            .items
            .iter()
            .map(|i| i.item_identifier.as_str())
            .collect();

        assert_eq!(
            ids,
            vec![
                "VLCIconToolbarItem",
                "NSToolbarToggleSidebarItemIdentifier",
                "VLCLibraryWindowTrackingSeparatorToolbarItemIdentifier",
                "VLCBackwardsToolbarItem",
                "VLCForwardsToolbarItem",
                "VLCLibraryViewModeToolbarItem",
                "VLCSortOrderToolbarItem",
                "NSToolbarFlexibleSpaceItemIdentifier",
                "VLCLibraryWindowClearHistoryToolbarItemIdentifier",
                "VLCLibrarySearchToolbarItem",
                "VLCTogglePlayQueueToolbarItem",
            ]
        );

        // Switching to BackButton only hides forwards and search (clearing filter).
        delegate.apply_visiblity_flags(VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON);
        assert!(delegate
            .toolbar
            .contains_identifier("VLCBackwardsToolbarItem"));
        assert!(!delegate
            .toolbar
            .contains_identifier("VLCForwardsToolbarItem"));
        assert!(!delegate
            .toolbar
            .contains_identifier("VLCLibrarySearchToolbarItem"));
        assert_eq!(
            delegate
                .library_window
                .as_ref()
                .map(|w| w.filter_string.as_str()),
            Some("")
        );
    }

    #[test]
    fn section_title_updates_and_toolbar_delegate_lookup() {
        let mut delegate = VlcLibraryWindowToolbarDelegate::new();
        let mut page = VlcLibraryPage {
            view_id: 42,
            attached_to_window: true,
            shows_page_title: true,
            content_scrolled: false,
        };

        delegate.update_section_title("Albums", Some(&page));
        assert!(!delegate.is_section_title_visible());

        page.content_scrolled = true;
        delegate.update_section_title("Albums", Some(&page));
        assert!(delegate.is_section_title_visible());
        assert_eq!(delegate.section_title(), "Albums");

        let item = delegate
            .toolbar_item_for_identifier(
                VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER,
                true,
            )
            .expect("section title item should be provided");
        assert_eq!(item.label, "Albums");

        delegate.renderer_control_action(Some("VLCRenderersToolbarItem")).unwrap();
        assert_eq!(delegate.renderer_menu_open_requests(), 1);
    }
}
