//! Pure-Rust port of `modules/gui/macosx/library/VLCLibrarySortingMenuController.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source path: `modules/gui/macosx/library/VLCLibrarySortingMenuController.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream COPYING / COPYING.LIB)

use crate::prelude::*;

/// Tag offset applied to sort-order (`Ascending` / `Descending`) menu items.
pub const SORT_ORDER_TAG_OFFSET: isize = 100;

/// Ordered display titles for the sorting-criteria items (`tags 0..=12`).
pub const SORT_CRITERIA_TITLES: [&str; 13] = [
    "Default",
    "Alphabetically",
    "Duration",
    "Insertion Date",
    "Last Modification Date",
    "Release Date",
    "File Size",
    "Artist",
    "Play Count",
    "Album",
    "Filename",
    "Track Number",
    "Rating",
];

/// Ordered display titles for the sort-order items (`tags 100..=101`).
pub const SORT_ORDER_TITLES: [&str; 2] = ["Ascending", "Descending"];

/// Pure-Rust representation of Cocoa `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum NSControlStateValue {
    #[default]
    Off = 0,
    On = 1,
    Mixed = -1,
}

/// Mirror of `enum vlc_ml_sorting_criteria_t` from `include/vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlSortingCriteria {
    /// Default sorting (`VLC_ML_SORTING_DEFAULT`).
    #[default]
    Default = 0,
    /// Alphabetical order (`VLC_ML_SORTING_ALPHA`).
    Alpha = 1,
    /// Media duration (`VLC_ML_SORTING_DURATION`).
    Duration = 2,
    /// Insertion timestamp (`VLC_ML_SORTING_INSERTIONDATE`).
    InsertionDate = 3,
    /// Last modification timestamp (`VLC_ML_SORTING_LASTMODIFICATIONDATE`).
    LastModificationDate = 4,
    /// Release date (`VLC_ML_SORTING_RELEASEDATE`).
    ReleaseDate = 5,
    /// File size (`VLC_ML_SORTING_FILESIZE`).
    FileSize = 6,
    /// Artist name (`VLC_ML_SORTING_ARTIST`).
    Artist = 7,
    /// Play count (`VLC_ML_SORTING_PLAYCOUNT`).
    PlayCount = 8,
    /// Album name (`VLC_ML_SORTING_ALBUM`).
    Album = 9,
    /// Filename (`VLC_ML_SORTING_FILENAME`).
    Filename = 10,
    /// Track number (`VLC_ML_SORTING_TRACKNUMBER`).
    TrackNumber = 11,
    /// User rating (`VLC_ML_SORTING_RATING`).
    Rating = 12,
    /// Track number, album, and release year (`VLC_ML_SORTING_TRACKNUMBER_ALBUM_RELEASE_YEAR`).
    TrackNumberAlbumReleaseYear = 13,
}

impl VlcMlSortingCriteria {
    /// Returns the menu item tag associated with this sorting criterion.
    pub const fn tag(self) -> isize {
        self as u32 as isize
    }

    /// Returns the display title used in `librarySortingMenu`, if exposed in the menu.
    pub fn menu_title(self) -> Option<&'static str> {
        SORT_CRITERIA_TITLES.get(self as usize).copied()
    }
}

impl TryFrom<u32> for VlcMlSortingCriteria {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Default),
            1 => Ok(Self::Alpha),
            2 => Ok(Self::Duration),
            3 => Ok(Self::InsertionDate),
            4 => Ok(Self::LastModificationDate),
            5 => Ok(Self::ReleaseDate),
            6 => Ok(Self::FileSize),
            7 => Ok(Self::Artist),
            8 => Ok(Self::PlayCount),
            9 => Ok(Self::Album),
            10 => Ok(Self::Filename),
            11 => Ok(Self::TrackNumber),
            12 => Ok(Self::Rating),
            13 => Ok(Self::TrackNumberAlbumReleaseYear),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_ml_sorting_criteria_t value: {value}"
            ))),
        }
    }
}

impl TryFrom<isize> for VlcMlSortingCriteria {
    type Error = VlcError;

    fn try_from(value: isize) -> VlcResult<Self> {
        let raw = u32::try_from(value).map_err(|_| {
            VlcError::InvalidArg(format!("negative sorting criteria tag: {value}"))
        })?;
        Self::try_from(raw)
    }
}

/// Sort direction selectable from `VLCLibrarySortingMenuController.librarySortingMenu`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCLibrarySortOrder {
    #[default]
    Ascending = 0,
    Descending = 1,
}

impl VLCLibrarySortOrder {
    /// Returns the menu item tag (`100` for ascending, `101` for descending).
    pub const fn tag(self) -> isize {
        SORT_ORDER_TAG_OFFSET + (self as isize)
    }

    /// Returns `true` when sorting is descending.
    pub const fn is_descending(self) -> bool {
        matches!(self, Self::Descending)
    }

    /// Converts a boolean descending flag to [`VLCLibrarySortOrder`].
    pub const fn from_descending(descending: bool) -> Self {
        if descending {
            Self::Descending
        } else {
            Self::Ascending
        }
    }

    /// Parses a menu item tag (`100` or `101`) into a [`VLCLibrarySortOrder`].
    pub fn from_tag(tag: isize) -> VlcResult<Self> {
        match tag - SORT_ORDER_TAG_OFFSET {
            0 => Ok(Self::Ascending),
            1 => Ok(Self::Descending),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid sort order tag: {tag}"
            ))),
        }
    }
}

/// Selector actions bound on `librarySortingMenu` items.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VLCLibrarySortingMenuAction {
    /// `@selector(selectSortKey:)`
    SelectSortKey,
    /// `@selector(selectSortOrder:)`
    SelectSortOrder,
}

/// Pure-Rust representation of a Cocoa `NSMenuItem` inside `librarySortingMenu`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NSMenuItem {
    /// Localized/display title of the menu item.
    pub title: String,
    /// Optional action selector targeting `VLCLibrarySortingMenuController`.
    pub action: Option<VLCLibrarySortingMenuAction>,
    /// Keyboard equivalent string (empty by default).
    pub key_equivalent: String,
    /// Integer tag identifying a sorting criterion (`0..=12`) or order (`100..=101`).
    pub tag: isize,
    /// Checkmark / control state (`Off`, `On`, or `Mixed`).
    pub state: NSControlStateValue,
    /// Whether this item represents `[NSMenuItem separatorItem]`.
    pub is_separator: bool,
    /// Whether the item is enabled.
    pub enabled: bool,
}

impl Default for NSMenuItem {
    fn default() -> Self {
        Self {
            title: String::new(),
            action: None,
            key_equivalent: String::new(),
            tag: 0,
            state: NSControlStateValue::Off,
            is_separator: false,
            enabled: true,
        }
    }
}

impl NSMenuItem {
    /// Creates an actionable menu item with the given title, selector, and tag.
    pub fn new(
        title: impl Into<String>,
        action: VLCLibrarySortingMenuAction,
        tag: isize,
    ) -> Self {
        Self {
            title: title.into(),
            action: Some(action),
            key_equivalent: String::new(),
            tag,
            state: NSControlStateValue::Off,
            is_separator: false,
            enabled: true,
        }
    }

    /// Creates a separator item (`[NSMenuItem separatorItem]`).
    pub fn separator() -> Self {
        Self {
            is_separator: true,
            enabled: false,
            tag: -1,
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of Cocoa `NSMenu` for `@property (readonly) NSMenu *librarySortingMenu`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct NSMenu {
    /// Menu title (empty string by default in `VLCLibrarySortingMenuController`).
    pub title: String,
    /// Ordered menu items.
    pub items: Vec<NSMenuItem>,
}

impl NSMenu {
    /// Creates an empty menu with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
        }
    }

    /// Appends a single menu item (`addItem:`).
    pub fn add_item(&mut self, item: NSMenuItem) {
        self.items.push(item);
    }

    /// Appends multiple menu items in order.
    pub fn add_items(&mut self, items: impl IntoIterator<Item = NSMenuItem>) {
        self.items.extend(items);
    }

    /// Returns the number of items (`numberOfItems`).
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when the menu has no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns a reference to the item at `index` (`itemAtIndex:`).
    pub fn item_at_index(&self, index: usize) -> Option<&NSMenuItem> {
        self.items.get(index)
    }

    /// Returns a mutable reference to the item at `index`.
    pub fn item_at_index_mut(&mut self, index: usize) -> Option<&mut NSMenuItem> {
        self.items.get_mut(index)
    }

    /// Finds the first non-separator item with matching `tag` (`itemWithTag:`).
    pub fn item_with_tag(&self, tag: isize) -> Option<&NSMenuItem> {
        self.items
            .iter()
            .find(|item| !item.is_separator && item.tag == tag)
    }

    /// Finds a mutable reference to the first non-separator item with matching `tag`.
    pub fn item_with_tag_mut(&mut self, tag: isize) -> Option<&mut NSMenuItem> {
        self.items
            .iter_mut()
            .find(|item| !item.is_separator && item.tag == tag)
    }
}

/// Snapshot of the library controller's sorting state synchronized with `librarySortingMenu`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VLCLibrarySortingState {
    /// Whether the library is currently unsorted (`_libraryController.unsorted`).
    pub unsorted: bool,
    /// Last applied sorting criterion (`_libraryController.lastSortingCriteria`).
    pub last_sorting_criteria: VlcMlSortingCriteria,
    /// Whether the last applied sort order was descending (`_libraryController.descendingLibrarySorting`).
    pub descending_library_sorting: bool,
}

impl Default for VLCLibrarySortingState {
    fn default() -> Self {
        Self {
            unsorted: true,
            last_sorting_criteria: VlcMlSortingCriteria::Default,
            descending_library_sorting: false,
        }
    }
}

/// Public Objective-C `@interface` contract of `VLCLibrarySortingMenuController`.
pub trait LibrarySortingMenuControlling {
    /// `@property (readonly) NSMenu *librarySortingMenu;`
    fn library_sorting_menu(&self) -> &NSMenu;
}

/// Pure-Rust port of `@interface VLCLibrarySortingMenuController : NSObject`.
///
/// Builds and maintains the macOS library sorting `NSMenu` containing the
/// `vlc_ml_sorting_criteria_t` keys, a separator, and Ascending/Descending
/// order items.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibrarySortingMenuController {
    library_sorting_menu: NSMenu,
    sorting_state: VLCLibrarySortingState,
}

impl Default for VLCLibrarySortingMenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibrarySortingMenuController {
    /// Initializes a new `VLCLibrarySortingMenuController` and constructs `librarySortingMenu`.
    pub fn new() -> Self {
        Self {
            library_sorting_menu: Self::create_menu(),
            sorting_state: VLCLibrarySortingState::default(),
        }
    }

    fn create_menu() -> NSMenu {
        let mut menu = NSMenu::new("");

        for (idx, &title) in SORT_CRITERIA_TITLES.iter().enumerate() {
            menu.add_item(NSMenuItem::new(
                title,
                VLCLibrarySortingMenuAction::SelectSortKey,
                idx as isize,
            ));
        }

        menu.add_item(NSMenuItem::separator());

        for (idx, &title) in SORT_ORDER_TITLES.iter().enumerate() {
            menu.add_item(NSMenuItem::new(
                title,
                VLCLibrarySortingMenuAction::SelectSortOrder,
                SORT_ORDER_TAG_OFFSET + (idx as isize),
            ));
        }

        menu
    }

    /// Readonly accessor for `@property (readonly) NSMenu *librarySortingMenu`.
    pub fn library_sorting_menu(&self) -> &NSMenu {
        &self.library_sorting_menu
    }

    /// Returns the controller's last observed library sorting state.
    pub fn sorting_state(&self) -> &VLCLibrarySortingState {
        &self.sorting_state
    }

    /// Updates menu item checkmark states before display (`menuNeedsUpdate:`).
    ///
    /// When `state.unsorted` is `true`, item states are left untouched.
    /// Otherwise all item states are cleared to [`NSControlStateValue::Off`] and
    /// the active criterion and sort-order items are marked [`NSControlStateValue::On`].
    pub fn menu_needs_update(&mut self, state: VLCLibrarySortingState) {
        self.sorting_state = state;
        if state.unsorted {
            return;
        }

        for item in &mut self.library_sorting_menu.items {
            item.state = NSControlStateValue::Off;
        }

        let criteria_tag = state.last_sorting_criteria.tag();
        if let Some(item) = self.library_sorting_menu.item_with_tag_mut(criteria_tag) {
            item.state = NSControlStateValue::On;
        }

        let order_tag =
            VLCLibrarySortOrder::from_descending(state.descending_library_sorting).tag();
        if let Some(item) = self.library_sorting_menu.item_with_tag_mut(order_tag) {
            item.state = NSControlStateValue::On;
        }
    }

    /// Applies a sort-key menu selection (`selectSortKey:`) from an item tag.
    pub fn select_sort_key(&mut self, tag: isize) -> VlcResult<(VlcMlSortingCriteria, bool)> {
        let criteria = VlcMlSortingCriteria::try_from(tag)?;
        let descending = !self.sorting_state.unsorted;
        self.sorting_state = VLCLibrarySortingState {
            unsorted: false,
            last_sorting_criteria: criteria,
            descending_library_sorting: descending,
        };
        Ok((criteria, descending))
    }

    /// Applies a sort-order menu selection (`selectSortOrder:`) from an item tag.
    pub fn select_sort_order(&mut self, tag: isize) -> VlcResult<(VlcMlSortingCriteria, bool)> {
        let order = VLCLibrarySortOrder::from_tag(tag)?;
        let descending = order.is_descending();
        let criteria = if self.sorting_state.unsorted {
            VlcMlSortingCriteria::Default
        } else {
            self.sorting_state.last_sorting_criteria
        };
        self.sorting_state = VLCLibrarySortingState {
            unsorted: false,
            last_sorting_criteria: criteria,
            descending_library_sorting: descending,
        };
        Ok((criteria, descending))
    }
}

impl LibrarySortingMenuControlling for VLCLibrarySortingMenuController {
    fn library_sorting_menu(&self) -> &NSMenu {
        &self.library_sorting_menu
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_expected_sorting_menu_structure() {
        let controller = VLCLibrarySortingMenuController::new();
        let menu = controller.library_sorting_menu();

        // 13 sorting criteria + 1 separator + 2 sort order items
        assert_eq!(menu.len(), 16);
        assert_eq!(menu.item_at_index(0).unwrap().title, "Default");
        assert_eq!(menu.item_at_index(0).unwrap().tag, 0);
        assert_eq!(menu.item_at_index(12).unwrap().title, "Rating");
        assert_eq!(menu.item_at_index(12).unwrap().tag, 12);
        assert!(menu.item_at_index(13).unwrap().is_separator);

        let asc = menu.item_at_index(14).unwrap();
        assert_eq!(asc.title, "Ascending");
        assert_eq!(asc.tag, 100);
        assert_eq!(asc.action, Some(VLCLibrarySortingMenuAction::SelectSortOrder));

        let desc = menu.item_at_index(15).unwrap();
        assert_eq!(desc.title, "Descending");
        assert_eq!(desc.tag, 101);
        assert_eq!(desc.action, Some(VLCLibrarySortingMenuAction::SelectSortOrder));
    }

    #[test]
    fn sorting_criteria_and_order_tag_conversions() {
        assert_eq!(VlcMlSortingCriteria::try_from(0u32), Ok(VlcMlSortingCriteria::Default));
        assert_eq!(VlcMlSortingCriteria::try_from(12isize), Ok(VlcMlSortingCriteria::Rating));
        assert_eq!(
            VlcMlSortingCriteria::try_from(13u32),
            Ok(VlcMlSortingCriteria::TrackNumberAlbumReleaseYear)
        );
        assert!(VlcMlSortingCriteria::try_from(99u32).is_err());
        assert!(VlcMlSortingCriteria::try_from(-1isize).is_err());

        assert_eq!(VLCLibrarySortOrder::from_tag(100), Ok(VLCLibrarySortOrder::Ascending));
        assert_eq!(VLCLibrarySortOrder::from_tag(101), Ok(VLCLibrarySortOrder::Descending));
        assert!(VLCLibrarySortOrder::from_tag(102).is_err());
    }

    #[test]
    fn menu_needs_update_marks_active_criterion_and_direction() {
        let mut controller = VLCLibrarySortingMenuController::new();

        // Unsorted state leaves all items Off.
        controller.menu_needs_update(VLCLibrarySortingState {
            unsorted: true,
            last_sorting_criteria: VlcMlSortingCriteria::Alpha,
            descending_library_sorting: true,
        });
        assert!(controller
            .library_sorting_menu()
            .items
            .iter()
            .all(|item| item.state == NSControlStateValue::Off));

        // Sorted by Duration Descending marks tag 2 and tag 101 On.
        controller.menu_needs_update(VLCLibrarySortingState {
            unsorted: false,
            last_sorting_criteria: VlcMlSortingCriteria::Duration,
            descending_library_sorting: true,
        });
        assert_eq!(
            controller.library_sorting_menu().item_with_tag(2).unwrap().state,
            NSControlStateValue::On
        );
        assert_eq!(
            controller.library_sorting_menu().item_with_tag(101).unwrap().state,
            NSControlStateValue::On
        );
        assert_eq!(
            controller.library_sorting_menu().item_with_tag(100).unwrap().state,
            NSControlStateValue::Off
        );

        // Updating to Artist Ascending clears prior checkmarks.
        controller.menu_needs_update(VLCLibrarySortingState {
            unsorted: false,
            last_sorting_criteria: VlcMlSortingCriteria::Artist,
            descending_library_sorting: false,
        });
        assert_eq!(
            controller.library_sorting_menu().item_with_tag(2).unwrap().state,
            NSControlStateValue::Off
        );
        assert_eq!(
            controller.library_sorting_menu().item_with_tag(7).unwrap().state,
            NSControlStateValue::On
        );
        assert_eq!(
            controller.library_sorting_menu().item_with_tag(100).unwrap().state,
            NSControlStateValue::On
        );
        assert_eq!(
            controller.library_sorting_menu().item_with_tag(101).unwrap().state,
            NSControlStateValue::Off
        );
    }

    #[test]
    fn select_sort_key_and_order_update_state_and_validate_tags() {
        let mut controller = VLCLibrarySortingMenuController::new();

        // First selection from unsorted picks Ascending (descending = false).
        let res = controller.select_sort_key(VlcMlSortingCriteria::Album.tag());
        assert_eq!(res, Ok((VlcMlSortingCriteria::Album, false)));

        // Subsequent sort-order selection preserves the active criterion.
        let res = controller.select_sort_order(VLCLibrarySortOrder::Descending.tag());
        assert_eq!(res, Ok((VlcMlSortingCriteria::Album, true)));

        // Subsequent sort-key selection when already sorted toggles descending = true.
        let res = controller.select_sort_key(VlcMlSortingCriteria::FileSize.tag());
        assert_eq!(res, Ok((VlcMlSortingCriteria::FileSize, true)));

        // Invalid tags fail cleanly.
        assert!(controller.select_sort_key(42).is_err());
        assert!(controller.select_sort_order(99).is_err());
    }
}
