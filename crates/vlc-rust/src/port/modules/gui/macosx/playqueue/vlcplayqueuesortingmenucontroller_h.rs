//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/playqueue/VLCPlayQueueSortingMenuController.h`.
//!
//! Upstream source: `modules/gui/macosx/playqueue/VLCPlayQueueSortingMenuController.h`
//! Copyright (C) 2002-2019 VLC authors and VideoLAN
//! Author: Felix Paul Kühne <fkuehne # videolan dot org>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Declares `VlcPlayQueueSortingMenuController` (mirroring the Objective-C
//! `@interface VLCPlayQueueSortingMenuController : NSObject`) with its
//! read-only `play_queue_sorting_menu` (`@property (readonly) NSMenu *playQueueSortingMenu`)
//! and supporting pure-Rust Cocoa menu / playlist sorting interface types.

use crate::prelude::*;

/// Tag offset added to `VlcPlaylistSortOrder` menu items in the sorting menu.
pub const SORT_ORDER_TAG_OFFSET: isize = 100;

/// Playlist sort keys exposed in the macOS play queue sorting menu,
/// mirroring `enum vlc_playlist_sort_key` from `include/vlc_playlist.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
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
}

impl VlcPlaylistSortKey {
    /// Ordered list of sort keys displayed in the play queue sorting menu.
    pub const ALL: [Self; 11] = [
        Self::Title,
        Self::Duration,
        Self::Artist,
        Self::Album,
        Self::AlbumArtist,
        Self::Genre,
        Self::Date,
        Self::TrackNumber,
        Self::DiscNumber,
        Self::Url,
        Self::Rating,
    ];

    /// Returns the human-readable menu item title matching `_NS(...)`.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Duration => "Duration",
            Self::Artist => "Artist",
            Self::Album => "Album",
            Self::AlbumArtist => "Album Artist",
            Self::Genre => "Genre",
            Self::Date => "Date",
            Self::TrackNumber => "Track Number",
            Self::DiscNumber => "Disc Number",
            Self::Url => "URL",
            Self::Rating => "Rating",
        }
    }

    /// Returns the Cocoa `NSMenuItem.tag` associated with this sort key.
    pub const fn tag(self) -> isize {
        self as isize
    }

    /// Converts a menu item tag back into a `VlcPlaylistSortKey`.
    pub fn from_tag(tag: isize) -> VlcResult<Self> {
        match tag {
            0 => Ok(Self::Title),
            1 => Ok(Self::Duration),
            2 => Ok(Self::Artist),
            3 => Ok(Self::Album),
            4 => Ok(Self::AlbumArtist),
            5 => Ok(Self::Genre),
            6 => Ok(Self::Date),
            7 => Ok(Self::TrackNumber),
            8 => Ok(Self::DiscNumber),
            9 => Ok(Self::Url),
            10 => Ok(Self::Rating),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid play queue sort key tag: {tag}"
            ))),
        }
    }
}

/// Playlist sort direction mirroring `enum vlc_playlist_sort_order` from
/// `include/vlc_playlist.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcPlaylistSortOrder {
    #[default]
    Ascending = 0,
    Descending = 1,
}

impl VlcPlaylistSortOrder {
    /// Ordered list of sort directions displayed in the play queue sorting menu.
    pub const ALL: [Self; 2] = [Self::Ascending, Self::Descending];

    /// Returns the human-readable menu item title matching `_NS(...)`.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Ascending => "Ascending",
            Self::Descending => "Descending",
        }
    }

    /// Returns the Cocoa `NSMenuItem.tag` associated with this sort order.
    pub const fn tag(self) -> isize {
        (self as isize) + SORT_ORDER_TAG_OFFSET
    }

    /// Converts a menu item tag (including `SORT_ORDER_TAG_OFFSET`) into a `VlcPlaylistSortOrder`.
    pub fn from_tag(tag: isize) -> VlcResult<Self> {
        match tag - SORT_ORDER_TAG_OFFSET {
            0 => Ok(Self::Ascending),
            1 => Ok(Self::Descending),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid play queue sort order tag: {tag}"
            ))),
        }
    }
}

/// Pair of sort key and sort order mirroring `struct vlc_playlist_sort_criterion`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcPlaylistSortCriterion {
    pub key: VlcPlaylistSortKey,
    pub order: VlcPlaylistSortOrder,
}

impl VlcPlaylistSortCriterion {
    pub const fn new(key: VlcPlaylistSortKey, order: VlcPlaylistSortOrder) -> Self {
        Self { key, order }
    }
}

/// Pure-Rust representation of AppKit's `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum NsControlStateValue {
    Mixed = -1,
    #[default]
    Off = 0,
    On = 1,
}

/// Pure-Rust representation of an AppKit `NSMenuItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsMenuItem {
    pub title: String,
    pub action: Option<String>,
    pub key_equivalent: String,
    pub tag: isize,
    pub state: NsControlStateValue,
    pub is_separator: bool,
    pub enabled: bool,
}

impl NsMenuItem {
    /// Creates an actionable menu item mirroring
    /// `-[NSMenuItem initWithTitle:action:keyEquivalent:]`.
    pub fn new(
        title: impl Into<String>,
        action: Option<&str>,
        key_equivalent: impl Into<String>,
        tag: isize,
    ) -> Self {
        Self {
            title: title.into(),
            action: action.map(str::to_owned),
            key_equivalent: key_equivalent.into(),
            tag,
            state: NsControlStateValue::Off,
            is_separator: false,
            enabled: true,
        }
    }

    /// Creates a separator menu item mirroring `+[NSMenuItem separatorItem]`.
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            action: None,
            key_equivalent: String::new(),
            tag: -1,
            state: NsControlStateValue::Off,
            is_separator: true,
            enabled: false,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSMenu`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsMenu {
    items: Vec<NsMenuItem>,
}

impl NsMenu {
    /// Creates an empty menu mirroring `[[NSMenu alloc] init]`.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Appends a menu item mirroring `-[NSMenu addItem:]`.
    pub fn add_item(&mut self, item: NsMenuItem) {
        self.items.push(item);
    }

    /// Returns the total item count mirroring `NSMenu.numberOfItems`.
    pub fn number_of_items(&self) -> usize {
        self.items.len()
    }

    /// Returns an immutable slice of all items in the menu.
    pub fn items(&self) -> &[NsMenuItem] {
        &self.items
    }

    /// Returns the item at `index` mirroring `-[NSMenu itemAtIndex:]`.
    pub fn item_at_index(&self, index: usize) -> Option<&NsMenuItem> {
        self.items.get(index)
    }

    /// Returns a mutable reference to the item at `index`.
    pub fn item_at_index_mut(&mut self, index: usize) -> Option<&mut NsMenuItem> {
        self.items.get_mut(index)
    }

    /// Finds the first non-separator item matching `tag` mirroring `-[NSMenu itemWithTag:]`.
    pub fn item_with_tag(&self, tag: isize) -> Option<&NsMenuItem> {
        self.items
            .iter()
            .find(|item| !item.is_separator && item.tag == tag)
    }

    /// Finds a mutable reference to the first non-separator item matching `tag`.
    pub fn item_with_tag_mut(&mut self, tag: isize) -> Option<&mut NsMenuItem> {
        self.items
            .iter_mut()
            .find(|item| !item.is_separator && item.tag == tag)
    }
}

/// Interface contract for the play queue controller consumed by
/// `VlcPlayQueueSortingMenuController`.
pub trait VlcPlayQueueSortingTarget {
    /// Returns `true` when the play queue has not been sorted yet.
    fn is_unsorted(&self) -> bool;

    /// Returns the most recently applied sort key.
    fn last_sort_key(&self) -> VlcPlaylistSortKey;

    /// Returns the most recently applied sort order.
    fn last_sort_order(&self) -> VlcPlaylistSortOrder;

    /// Applies sorting by `key` and `order`.
    fn sort_by(&mut self, key: VlcPlaylistSortKey, order: VlcPlaylistSortOrder) -> VlcResult<()>;
}

/// Pure-Rust port of `@interface VLCPlayQueueSortingMenuController : NSObject`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayQueueSortingMenuController {
    play_queue_sorting_menu: NsMenu,
}

impl Default for VlcPlayQueueSortingMenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlayQueueSortingMenuController {
    /// Constructs a new controller and populates `play_queue_sorting_menu`.
    pub fn new() -> Self {
        let mut menu = NsMenu::new();

        for key in VlcPlaylistSortKey::ALL {
            menu.add_item(NsMenuItem::new(
                key.title(),
                Some("selectSortKey:"),
                "",
                key.tag(),
            ));
        }

        menu.add_item(NsMenuItem::separator());

        for order in VlcPlaylistSortOrder::ALL {
            menu.add_item(NsMenuItem::new(
                order.title(),
                Some("selectSortOrder:"),
                "",
                order.tag(),
            ));
        }

        Self {
            play_queue_sorting_menu: menu,
        }
    }

    /// Read-only accessor mirroring `@property (readonly) NSMenu *playQueueSortingMenu;`.
    pub fn play_queue_sorting_menu(&self) -> &NsMenu {
        &self.play_queue_sorting_menu
    }

    /// Synchronizes item checkmarks with the active sort state, mirroring
    /// `-[VLCPlayQueueSortingMenuController menuNeedsUpdate:]`.
    pub fn menu_needs_update(&mut self, target: &dyn VlcPlayQueueSortingTarget) {
        if target.is_unsorted() {
            return;
        }

        let count = self.play_queue_sorting_menu.number_of_items();
        for idx in 0..count {
            if let Some(item) = self.play_queue_sorting_menu.item_at_index_mut(idx) {
                item.state = NsControlStateValue::Off;
            }
        }

        let key_tag = target.last_sort_key().tag();
        if let Some(item) = self.play_queue_sorting_menu.item_with_tag_mut(key_tag) {
            item.state = NsControlStateValue::On;
        }

        let order_tag = target.last_sort_order().tag();
        if let Some(item) = self.play_queue_sorting_menu.item_with_tag_mut(order_tag) {
            item.state = NsControlStateValue::On;
        }
    }

    /// Handles `selectSortKey:` for a menu item with `tag`.
    pub fn select_sort_key(
        &self,
        tag: isize,
        target: &mut dyn VlcPlayQueueSortingTarget,
    ) -> VlcResult<VlcPlaylistSortCriterion> {
        let sort_key = VlcPlaylistSortKey::from_tag(tag)?;
        let sort_order = if target.is_unsorted() {
            VlcPlaylistSortOrder::Ascending
        } else {
            target.last_sort_order()
        };
        target.sort_by(sort_key, sort_order)?;
        Ok(VlcPlaylistSortCriterion::new(sort_key, sort_order))
    }

    /// Handles `selectSortOrder:` for a menu item with `tag`.
    pub fn select_sort_order(
        &self,
        tag: isize,
        target: &mut dyn VlcPlayQueueSortingTarget,
    ) -> VlcResult<VlcPlaylistSortCriterion> {
        let sort_order = VlcPlaylistSortOrder::from_tag(tag)?;
        let sort_key = if target.is_unsorted() {
            VlcPlaylistSortKey::Title
        } else {
            target.last_sort_key()
        };
        target.sort_by(sort_key, sort_order)?;
        Ok(VlcPlaylistSortCriterion::new(sort_key, sort_order))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockPlayQueueTarget {
        unsorted: bool,
        last_key: VlcPlaylistSortKey,
        last_order: VlcPlaylistSortOrder,
        sort_calls: Vec<VlcPlaylistSortCriterion>,
    }

    impl VlcPlayQueueSortingTarget for MockPlayQueueTarget {
        fn is_unsorted(&self) -> bool {
            self.unsorted
        }

        fn last_sort_key(&self) -> VlcPlaylistSortKey {
            self.last_key
        }

        fn last_sort_order(&self) -> VlcPlaylistSortOrder {
            self.last_order
        }

        fn sort_by(
            &mut self,
            key: VlcPlaylistSortKey,
            order: VlcPlaylistSortOrder,
        ) -> VlcResult<()> {
            self.unsorted = false;
            self.last_key = key;
            self.last_order = order;
            self.sort_calls.push(VlcPlaylistSortCriterion::new(key, order));
            Ok(())
        }
    }

    #[test]
    fn menu_layout_matches_upstream_items_and_tags() {
        let controller = VlcPlayQueueSortingMenuController::new();
        let menu = controller.play_queue_sorting_menu();

        // 11 sort keys + 1 separator + 2 sort orders = 14 items
        assert_eq!(menu.number_of_items(), 14);
        assert_eq!(menu.item_at_index(0).unwrap().title, "Title");
        assert_eq!(menu.item_at_index(0).unwrap().tag, 0);
        assert_eq!(menu.item_at_index(10).unwrap().title, "Rating");
        assert_eq!(menu.item_at_index(10).unwrap().tag, 10);
        assert!(menu.item_at_index(11).unwrap().is_separator);
        assert_eq!(menu.item_at_index(12).unwrap().title, "Ascending");
        assert_eq!(menu.item_at_index(12).unwrap().tag, 100);
        assert_eq!(menu.item_at_index(13).unwrap().title, "Descending");
        assert_eq!(menu.item_at_index(13).unwrap().tag, 101);
    }

    #[test]
    fn menu_needs_update_marks_active_key_and_order_only_when_sorted() {
        let mut controller = VlcPlayQueueSortingMenuController::new();
        let mut target = MockPlayQueueTarget {
            unsorted: true,
            last_key: VlcPlaylistSortKey::Artist,
            last_order: VlcPlaylistSortOrder::Descending,
            sort_calls: Vec::new(),
        };

        controller.menu_needs_update(&target);
        assert!(controller
            .play_queue_sorting_menu()
            .items()
            .iter()
            .all(|item| item.state == NsControlStateValue::Off));

        target.unsorted = false;
        controller.menu_needs_update(&target);

        let menu = controller.play_queue_sorting_menu();
        assert_eq!(
            menu.item_with_tag(VlcPlaylistSortKey::Artist.tag())
                .unwrap()
                .state,
            NsControlStateValue::On
        );
        assert_eq!(
            menu.item_with_tag(VlcPlaylistSortOrder::Descending.tag())
                .unwrap()
                .state,
            NsControlStateValue::On
        );
        assert_eq!(
            menu.item_with_tag(VlcPlaylistSortKey::Title.tag())
                .unwrap()
                .state,
            NsControlStateValue::Off
        );
    }

    #[test]
    fn selecting_key_or_order_handles_unsorted_defaults_and_preserves_existing_axis() {
        let controller = VlcPlayQueueSortingMenuController::new();
        let mut target = MockPlayQueueTarget {
            unsorted: true,
            last_key: VlcPlaylistSortKey::Rating,
            last_order: VlcPlaylistSortOrder::Descending,
            sort_calls: Vec::new(),
        };

        // Selecting a sort key while unsorted defaults order to Ascending.
        let first = controller
            .select_sort_key(VlcPlaylistSortKey::Duration.tag(), &mut target)
            .unwrap();
        assert_eq!(
            first,
            VlcPlaylistSortCriterion::new(
                VlcPlaylistSortKey::Duration,
                VlcPlaylistSortOrder::Ascending
            )
        );

        // Selecting Descending now preserves the active Duration key.
        let second = controller
            .select_sort_order(VlcPlaylistSortOrder::Descending.tag(), &mut target)
            .unwrap();
        assert_eq!(
            second,
            VlcPlaylistSortCriterion::new(
                VlcPlaylistSortKey::Duration,
                VlcPlaylistSortOrder::Descending
            )
        );

        // Selecting sort order while unsorted defaults key to Title.
        target.unsorted = true;
        let third = controller
            .select_sort_order(VlcPlaylistSortOrder::Descending.tag(), &mut target)
            .unwrap();
        assert_eq!(
            third,
            VlcPlaylistSortCriterion::new(
                VlcPlaylistSortKey::Title,
                VlcPlaylistSortOrder::Descending
            )
        );
    }

    #[test]
    fn invalid_tags_return_invalid_arg_error() {
        let controller = VlcPlayQueueSortingMenuController::new();
        let mut target = MockPlayQueueTarget::default();

        assert!(matches!(
            controller.select_sort_key(99, &mut target),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            controller.select_sort_order(50, &mut target),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(target.sort_calls.is_empty());
    }
}
