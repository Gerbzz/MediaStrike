//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/playqueue/VLCPlayQueueSortingMenuController.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/playqueue/VLCPlayQueueSortingMenuController.m`
//! - Copyright (C) 2002-2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne <fkuehne # videolan dot org>
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later /
//!   GPL-2.0-or-later VLC upstream provenance)

use crate::prelude::{VlcError, VlcResult};

/// Tag offset applied to sort-order menu items (`tag = order + 100`).
pub const SORT_ORDER_TAG_OFFSET: isize = 100;

/// Playlist sort key (`enum vlc_playlist_sort_key` in `include/vlc_playlist.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(isize)]
pub enum VlcPlaylistSortKey {
    #[default]
    Title = 0,
    Duration = 1,
    Artist = 2,
    Album = 3,
    AlbumArtist = 4,
    Genre = 5,
    Date = 6,
    TrackNumber = 7,
    DiscNumber = 8,
    Url = 9,
    Rating = 10,
    FileSize = 11,
    FileModified = 12,
}

impl VlcPlaylistSortKey {
    /// Converts a menu item tag (`0..=12`) into a [`VlcPlaylistSortKey`].
    pub const fn from_tag(tag: isize) -> Option<Self> {
        match tag {
            0 => Some(Self::Title),
            1 => Some(Self::Duration),
            2 => Some(Self::Artist),
            3 => Some(Self::Album),
            4 => Some(Self::AlbumArtist),
            5 => Some(Self::Genre),
            6 => Some(Self::Date),
            7 => Some(Self::TrackNumber),
            8 => Some(Self::DiscNumber),
            9 => Some(Self::Url),
            10 => Some(Self::Rating),
            11 => Some(Self::FileSize),
            12 => Some(Self::FileModified),
            _ => None,
        }
    }

    /// Returns the integer tag corresponding to this sort key.
    pub const fn as_tag(self) -> isize {
        self as isize
    }
}

impl TryFrom<isize> for VlcPlaylistSortKey {
    type Error = VlcError;

    fn try_from(tag: isize) -> Result<Self, Self::Error> {
        Self::from_tag(tag)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid playlist sort key tag: {tag}")))
    }
}

/// Playlist sort order (`enum vlc_playlist_sort_order` in `include/vlc_playlist.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(isize)]
pub enum VlcPlaylistSortOrder {
    #[default]
    Ascending = 0,
    Descending = 1,
}

impl VlcPlaylistSortOrder {
    /// Converts an un-offset order value (`0..=1`) into a [`VlcPlaylistSortOrder`].
    pub const fn from_raw(raw: isize) -> Option<Self> {
        match raw {
            0 => Some(Self::Ascending),
            1 => Some(Self::Descending),
            _ => None,
        }
    }

    /// Converts an `NSMenuItem` tag (`100..=101`) into a [`VlcPlaylistSortOrder`].
    pub const fn from_menu_tag(tag: isize) -> Option<Self> {
        match tag.checked_sub(SORT_ORDER_TAG_OFFSET) {
            Some(raw) => Self::from_raw(raw),
            None => None,
        }
    }

    /// Returns the `NSMenuItem` tag (`order + SORT_ORDER_TAG_OFFSET`).
    pub const fn to_menu_tag(self) -> isize {
        (self as isize) + SORT_ORDER_TAG_OFFSET
    }
}

impl TryFrom<isize> for VlcPlaylistSortOrder {
    type Error = VlcError;

    fn try_from(raw: isize) -> Result<Self, Self::Error> {
        Self::from_raw(raw)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid playlist sort order: {raw}")))
    }
}

/// Ordered menu labels for sort keys matching `createMenu` in `VLCPlayQueueSortingMenuController.m`.
pub const SORT_KEY_MENU_TITLES: [&str; 11] = [
    "Title",
    "Duration",
    "Artist",
    "Album",
    "Album Artist",
    "Genre",
    "Date",
    "Track Number",
    "Disc Number",
    "URL",
    "Rating",
];

/// Ordered menu labels for sort orders matching `createMenu` in `VLCPlayQueueSortingMenuController.m`.
pub const SORT_ORDER_MENU_TITLES: [&str; 2] = ["Ascending", "Descending"];

/// Cocoa `NSControlStateValue` representation used on menu items.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlStateValue {
    #[default]
    Off = 0,
    On = 1,
}

/// Selector action bound to a sorting menu item.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SortingMenuAction {
    SelectSortKey,
    SelectSortOrder,
}

/// Representation of an `NSMenuItem` in the play queue sorting menu.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SortingMenuItem {
    pub title: String,
    pub action: Option<SortingMenuAction>,
    pub key_equivalent: String,
    pub tag: isize,
    pub state: ControlStateValue,
    pub is_separator: bool,
}

impl SortingMenuItem {
    /// Creates an actionable menu item (`initWithTitle:action:keyEquivalent:`).
    pub fn new(
        title: impl Into<String>,
        action: SortingMenuAction,
        key_equivalent: impl Into<String>,
        tag: isize,
    ) -> Self {
        Self {
            title: title.into(),
            action: Some(action),
            key_equivalent: key_equivalent.into(),
            tag,
            state: ControlStateValue::Off,
            is_separator: false,
        }
    }

    /// Creates a separator item (`[NSMenuItem separatorItem]`).
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            action: None,
            key_equivalent: String::new(),
            tag: -1,
            state: ControlStateValue::Off,
            is_separator: true,
        }
    }
}

/// Representation of an `NSMenu` holding sorting keys, separator, and sort orders.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SortingMenu {
    items: Vec<SortingMenuItem>,
}

impl SortingMenu {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn add_item(&mut self, item: SortingMenuItem) {
        self.items.push(item);
    }

    pub fn number_of_items(&self) -> usize {
        self.items.len()
    }

    pub fn items(&self) -> &[SortingMenuItem] {
        &self.items
    }

    pub fn item_at_index(&self, index: usize) -> Option<&SortingMenuItem> {
        self.items.get(index)
    }

    pub fn item_at_index_mut(&mut self, index: usize) -> Option<&mut SortingMenuItem> {
        self.items.get_mut(index)
    }

    pub fn item_with_tag(&self, tag: isize) -> Option<&SortingMenuItem> {
        self.items
            .iter()
            .find(|item| !item.is_separator && item.tag == tag)
    }

    pub fn item_with_tag_mut(&mut self, tag: isize) -> Option<&mut SortingMenuItem> {
        self.items
            .iter_mut()
            .find(|item| !item.is_separator && item.tag == tag)
    }
}

/// Interface required from `VLCPlayQueueController` by `VLCPlayQueueSortingMenuController`.
pub trait PlayQueueSortingTarget {
    fn is_unsorted(&self) -> bool;
    fn last_sort_key(&self) -> VlcPlaylistSortKey;
    fn last_sort_order(&self) -> VlcPlaylistSortOrder;
    fn sort_by_key_and_order(
        &mut self,
        sort_key: VlcPlaylistSortKey,
        sort_order: VlcPlaylistSortOrder,
    ) -> VlcResult<()>;
}

/// Standalone play-queue sorting state implementing [`PlayQueueSortingTarget`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayQueueControllerState {
    pub unsorted: bool,
    pub last_sort_key: VlcPlaylistSortKey,
    pub last_sort_order: VlcPlaylistSortOrder,
}

impl Default for PlayQueueControllerState {
    fn default() -> Self {
        Self {
            unsorted: true,
            last_sort_key: VlcPlaylistSortKey::Title,
            last_sort_order: VlcPlaylistSortOrder::Ascending,
        }
    }
}

impl PlayQueueSortingTarget for PlayQueueControllerState {
    fn is_unsorted(&self) -> bool {
        self.unsorted
    }

    fn last_sort_key(&self) -> VlcPlaylistSortKey {
        self.last_sort_key
    }

    fn last_sort_order(&self) -> VlcPlaylistSortOrder {
        self.last_sort_order
    }

    fn sort_by_key_and_order(
        &mut self,
        sort_key: VlcPlaylistSortKey,
        sort_order: VlcPlaylistSortOrder,
    ) -> VlcResult<()> {
        self.unsorted = false;
        self.last_sort_key = sort_key;
        self.last_sort_order = sort_order;
        Ok(())
    }
}

/// Pure-Rust controller corresponding to `VLCPlayQueueSortingMenuController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayQueueSortingMenuController {
    play_queue_sorting_menu: SortingMenu,
}

impl Default for VlcPlayQueueSortingMenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlayQueueSortingMenuController {
    /// Initializes the controller and constructs `playQueueSortingMenu` (`init` -> `createMenu`).
    pub fn new() -> Self {
        let mut controller = Self {
            play_queue_sorting_menu: SortingMenu::new(),
        };
        controller.create_menu();
        controller
    }

    /// Returns the constructed sorting menu (`@property (readonly) NSMenu *playQueueSortingMenu`).
    pub fn play_queue_sorting_menu(&self) -> &SortingMenu {
        &self.play_queue_sorting_menu
    }

    /// Builds or rebuilds the sorting menu items matching `createMenu`.
    pub fn create_menu(&mut self) {
        let mut menu = SortingMenu::new();

        for (idx, title) in SORT_KEY_MENU_TITLES.iter().enumerate() {
            menu.add_item(SortingMenuItem::new(
                *title,
                SortingMenuAction::SelectSortKey,
                "",
                idx as isize,
            ));
        }

        menu.add_item(SortingMenuItem::separator());

        for (idx, title) in SORT_ORDER_MENU_TITLES.iter().enumerate() {
            menu.add_item(SortingMenuItem::new(
                *title,
                SortingMenuAction::SelectSortOrder,
                "",
                (idx as isize) + SORT_ORDER_TAG_OFFSET,
            ));
        }

        self.play_queue_sorting_menu = menu;
    }

    /// Updates menu checkmarks prior to display (`NSMenuDelegate -menuNeedsUpdate:`).
    pub fn menu_needs_update<C: PlayQueueSortingTarget>(&mut self, play_queue_controller: &C) {
        if play_queue_controller.is_unsorted() {
            return;
        }

        let count = self.play_queue_sorting_menu.number_of_items();
        for x in 0..count {
            if let Some(menu_item) = self.play_queue_sorting_menu.item_at_index_mut(x) {
                menu_item.state = ControlStateValue::Off;
            }
        }

        let key_tag = play_queue_controller.last_sort_key().as_tag();
        if let Some(menu_item) = self.play_queue_sorting_menu.item_with_tag_mut(key_tag) {
            menu_item.state = ControlStateValue::On;
        }

        let order_tag = play_queue_controller.last_sort_order().to_menu_tag();
        if let Some(menu_item) = self.play_queue_sorting_menu.item_with_tag_mut(order_tag) {
            menu_item.state = ControlStateValue::On;
        }
    }

    /// Handles selection of a sort-key menu item (`selectSortKey:`).
    pub fn select_sort_key<C: PlayQueueSortingTarget>(
        &self,
        play_queue_controller: &mut C,
        sender_tag: isize,
    ) -> VlcResult<()> {
        let sort_key = VlcPlaylistSortKey::try_from(sender_tag)?;
        let sort_order = if play_queue_controller.is_unsorted() {
            // We don't have an order and the user can only do a single selection - pick ascending.
            VlcPlaylistSortOrder::Ascending
        } else {
            play_queue_controller.last_sort_order()
        };

        play_queue_controller.sort_by_key_and_order(sort_key, sort_order)
    }

    /// Handles selection of a sort-order menu item (`selectSortOrder:`).
    pub fn select_sort_order<C: PlayQueueSortingTarget>(
        &self,
        play_queue_controller: &mut C,
        sender_tag: isize,
    ) -> VlcResult<()> {
        let sort_order = VlcPlaylistSortOrder::from_menu_tag(sender_tag).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "invalid playlist sort order menu tag: {sender_tag}"
            ))
        })?;
        let sort_key = if play_queue_controller.is_unsorted() {
            // We don't have a key and the user can only do a single selection - pick title.
            VlcPlaylistSortKey::Title
        } else {
            play_queue_controller.last_sort_key()
        };

        play_queue_controller.sort_by_key_and_order(sort_key, sort_order)
    }

    /// Dispatches activation of the menu item at `index`.
    pub fn activate_menu_item<C: PlayQueueSortingTarget>(
        &self,
        play_queue_controller: &mut C,
        index: usize,
    ) -> VlcResult<()> {
        let item = self
            .play_queue_sorting_menu
            .item_at_index(index)
            .ok_or_else(|| {
                VlcError::NotFound(format!("sorting menu item index out of range: {index}"))
            })?;

        match item.action {
            Some(SortingMenuAction::SelectSortKey) => {
                self.select_sort_key(play_queue_controller, item.tag)
            }
            Some(SortingMenuAction::SelectSortOrder) => {
                self.select_sort_order(play_queue_controller, item.tag)
            }
            None => Err(VlcError::InvalidArg(
                "cannot activate separator menu item".to_string(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_menu_populates_keys_separator_and_orders() {
        let controller = VlcPlayQueueSortingMenuController::new();
        let menu = controller.play_queue_sorting_menu();

        assert_eq!(menu.number_of_items(), 14);

        for (idx, expected_title) in SORT_KEY_MENU_TITLES.iter().enumerate() {
            let item = menu.item_at_index(idx).expect("sort key item");
            assert_eq!(item.title, *expected_title);
            assert_eq!(item.action, Some(SortingMenuAction::SelectSortKey));
            assert_eq!(item.tag, idx as isize);
            assert_eq!(item.state, ControlStateValue::Off);
            assert!(!item.is_separator);
        }

        let sep = menu.item_at_index(11).expect("separator");
        assert!(sep.is_separator);
        assert_eq!(sep.action, None);

        let asc = menu.item_at_index(12).expect("ascending");
        assert_eq!(asc.title, "Ascending");
        assert_eq!(asc.action, Some(SortingMenuAction::SelectSortOrder));
        assert_eq!(asc.tag, 100);

        let desc = menu.item_at_index(13).expect("descending");
        assert_eq!(desc.title, "Descending");
        assert_eq!(desc.action, Some(SortingMenuAction::SelectSortOrder));
        assert_eq!(desc.tag, 101);
    }

    #[test]
    fn menu_needs_update_is_noop_when_unsorted() {
        let mut menu_ctrl = VlcPlayQueueSortingMenuController::new();
        let pq = PlayQueueControllerState {
            unsorted: true,
            last_sort_key: VlcPlaylistSortKey::Artist,
            last_sort_order: VlcPlaylistSortOrder::Descending,
        };

        menu_ctrl.menu_needs_update(&pq);

        for item in menu_ctrl.play_queue_sorting_menu().items() {
            assert_eq!(item.state, ControlStateValue::Off);
        }
    }

    #[test]
    fn menu_needs_update_marks_active_key_and_order() {
        let mut menu_ctrl = VlcPlayQueueSortingMenuController::new();
        let mut pq = PlayQueueControllerState {
            unsorted: false,
            last_sort_key: VlcPlaylistSortKey::Artist,
            last_sort_order: VlcPlaylistSortOrder::Descending,
        };

        menu_ctrl.menu_needs_update(&pq);
        assert_eq!(
            menu_ctrl
                .play_queue_sorting_menu()
                .item_with_tag(VlcPlaylistSortKey::Artist.as_tag())
                .unwrap()
                .state,
            ControlStateValue::On
        );
        assert_eq!(
            menu_ctrl
                .play_queue_sorting_menu()
                .item_with_tag(VlcPlaylistSortOrder::Descending.to_menu_tag())
                .unwrap()
                .state,
            ControlStateValue::On
        );

        // Changing sort criteria must clear previously checked items.
        pq.last_sort_key = VlcPlaylistSortKey::Rating;
        pq.last_sort_order = VlcPlaylistSortOrder::Ascending;
        menu_ctrl.menu_needs_update(&pq);

        let on_count = menu_ctrl
            .play_queue_sorting_menu()
            .items()
            .iter()
            .filter(|i| i.state == ControlStateValue::On)
            .count();
        assert_eq!(on_count, 2);
        assert_eq!(
            menu_ctrl
                .play_queue_sorting_menu()
                .item_with_tag(VlcPlaylistSortKey::Artist.as_tag())
                .unwrap()
                .state,
            ControlStateValue::Off
        );
        assert_eq!(
            menu_ctrl
                .play_queue_sorting_menu()
                .item_with_tag(VlcPlaylistSortKey::Rating.as_tag())
                .unwrap()
                .state,
            ControlStateValue::On
        );
        assert_eq!(
            menu_ctrl
                .play_queue_sorting_menu()
                .item_with_tag(VlcPlaylistSortOrder::Ascending.to_menu_tag())
                .unwrap()
                .state,
            ControlStateValue::On
        );
    }

    #[test]
    fn select_sort_key_and_order_handle_unsorted_and_sorted_states() {
        let menu_ctrl = VlcPlayQueueSortingMenuController::new();
        let mut pq = PlayQueueControllerState::default();

        // Unsorted -> selectSortKey defaults order to Ascending.
        menu_ctrl
            .select_sort_key(&mut pq, VlcPlaylistSortKey::Album.as_tag())
            .expect("select sort key");
        assert!(!pq.unsorted);
        assert_eq!(pq.last_sort_key, VlcPlaylistSortKey::Album);
        assert_eq!(pq.last_sort_order, VlcPlaylistSortOrder::Ascending);

        // Sorted -> selectSortOrder preserves last_sort_key.
        menu_ctrl
            .select_sort_order(&mut pq, VlcPlaylistSortOrder::Descending.to_menu_tag())
            .expect("select sort order");
        assert_eq!(pq.last_sort_key, VlcPlaylistSortKey::Album);
        assert_eq!(pq.last_sort_order, VlcPlaylistSortOrder::Descending);

        // Sorted -> selectSortKey preserves last_sort_order.
        menu_ctrl
            .select_sort_key(&mut pq, VlcPlaylistSortKey::Duration.as_tag())
            .expect("select sort key while sorted");
        assert_eq!(pq.last_sort_key, VlcPlaylistSortKey::Duration);
        assert_eq!(pq.last_sort_order, VlcPlaylistSortOrder::Descending);

        // Unsorted -> selectSortOrder defaults key to Title.
        let mut unsorted_pq = PlayQueueControllerState::default();
        menu_ctrl
            .activate_menu_item(&mut unsorted_pq, 13)
            .expect("activate descending item");
        assert!(!unsorted_pq.unsorted);
        assert_eq!(unsorted_pq.last_sort_key, VlcPlaylistSortKey::Title);
        assert_eq!(
            unsorted_pq.last_sort_order,
            VlcPlaylistSortOrder::Descending
        );
    }

    #[test]
    fn invalid_tags_and_separator_activation_return_errors() {
        let menu_ctrl = VlcPlayQueueSortingMenuController::new();
        let mut pq = PlayQueueControllerState::default();

        assert!(matches!(
            menu_ctrl.select_sort_key(&mut pq, -1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            menu_ctrl.select_sort_order(&mut pq, 99),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            menu_ctrl.select_sort_order(&mut pq, 102),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            menu_ctrl.activate_menu_item(&mut pq, 11),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            menu_ctrl.activate_menu_item(&mut pq, 99),
            Err(VlcError::NotFound(_))
        ));
    }
}
