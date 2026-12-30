//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibrarySortingMenuController.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/library/VLCLibrarySortingMenuController.m`
//!   (and companion header `VLCLibrarySortingMenuController.h`)
//! - Copyright (C) 2019 VLC authors and VideoLAN (Felix Paul Kühne)
//! - License: GPL-2.0-or-later (with core media library definitions from
//!   `include/vlc_media_library.h` under LGPL-2.1-or-later)
//!
//! Provides the macOS media library sorting menu controller (`NSMenu` model,
//! menu item state synchronization, and sort key / sort order selection dispatch).

use std::fmt;

use crate::prelude::*;

/// Tag offset applied to sort-order menu items (`Ascending` = 100, `Descending` = 101).
pub const SORT_ORDER_TAG_OFFSET: isize = 100;

/// Localized display titles for the 13 library sorting criteria menu items,
/// ordered by `vlc_ml_sorting_criteria_t` tag (`0..13`).
pub const SORTING_CRITERIA_TITLES: [&str; 13] = [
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

/// Display titles for the two sort-order menu items (`Ascending` = 0, `Descending` = 1).
pub const SORTING_ORDER_TITLES: [&str; 2] = ["Ascending", "Descending"];

/// Media library sorting criteria (`enum vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum VlcMlSortingCriteria {
    #[default]
    Default = 0,
    Alpha = 1,
    Duration = 2,
    InsertionDate = 3,
    LastModificationDate = 4,
    ReleaseDate = 5,
    FileSize = 6,
    Artist = 7,
    PlayCount = 8,
    Album = 9,
    Filename = 10,
    TrackNumber = 11,
    Rating = 12,
    TrackNumberAlbumReleaseYear = 13,
}

impl VlcMlSortingCriteria {
    /// The 13 sorting criteria exposed in the macOS library sorting menu.
    pub const ALL_MENU_CRITERIA: [Self; 13] = [
        Self::Default,
        Self::Alpha,
        Self::Duration,
        Self::InsertionDate,
        Self::LastModificationDate,
        Self::ReleaseDate,
        Self::FileSize,
        Self::Artist,
        Self::PlayCount,
        Self::Album,
        Self::Filename,
        Self::TrackNumber,
        Self::Rating,
    ];

    /// Numeric menu item tag matching `enum vlc_ml_sorting_criteria_t`.
    pub const fn tag(self) -> isize {
        self as isize
    }

    /// Converts an integer menu item tag into a `VlcMlSortingCriteria`.
    pub fn from_tag(tag: isize) -> VlcResult<Self> {
        match tag {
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
                "invalid sorting criteria tag: {tag}"
            ))),
        }
    }

    /// Returns the menu title for criteria presented in the sorting menu.
    pub const fn menu_title(self) -> Option<&'static str> {
        let idx = self as usize;
        if idx < SORTING_CRITERIA_TITLES.len() {
            Some(SORTING_CRITERIA_TITLES[idx])
        } else {
            None
        }
    }
}

impl TryFrom<isize> for VlcMlSortingCriteria {
    type Error = VlcError;

    fn try_from(value: isize) -> Result<Self, Self::Error> {
        Self::from_tag(value)
    }
}

impl fmt::Display for VlcMlSortingCriteria {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.menu_title() {
            Some(title) => f.write_str(title),
            None => f.write_str("Track Number / Album / Release Year"),
        }
    }
}

/// Library sort direction corresponding to menu tags `100` and `101`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

impl SortOrder {
    /// Converts a boolean `descending` flag into `SortOrder`.
    pub const fn from_descending(descending: bool) -> Self {
        if descending {
            Self::Descending
        } else {
            Self::Ascending
        }
    }

    /// Returns `true` for descending order and `false` for ascending order.
    pub const fn is_descending(self) -> bool {
        matches!(self, Self::Descending)
    }

    /// Menu item tag (`100` for ascending, `101` for descending).
    pub const fn tag(self) -> isize {
        SORT_ORDER_TAG_OFFSET + (self.is_descending() as isize)
    }

    /// Parses a sort-order menu item tag (`100` or `101`).
    pub fn from_tag(tag: isize) -> VlcResult<Self> {
        match tag {
            100 => Ok(Self::Ascending),
            101 => Ok(Self::Descending),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid sort order tag: {tag}"
            ))),
        }
    }

    /// Display title for this sort order.
    pub const fn title(self) -> &'static str {
        SORTING_ORDER_TITLES[self.is_descending() as usize]
    }
}

/// Visual selection state of an `NSMenuItem` (`NSControlStateValue`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlState {
    #[default]
    Off,
    On,
}

/// Selector target action bound to a sorting menu item.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SortingMenuAction {
    /// `@selector(selectSortKey:)`
    SelectSortKey,
    /// `@selector(selectSortOrder:)`
    SelectSortOrder,
}

/// Model of an `NSMenuItem` inside `VLCLibrarySortingMenuController`'s menu.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SortingMenuItem {
    pub title: String,
    pub action: Option<SortingMenuAction>,
    pub key_equivalent: String,
    pub tag: isize,
    pub state: ControlState,
    pub is_separator: bool,
}

impl SortingMenuItem {
    /// Creates a standard interactive menu item.
    pub fn new(
        title: impl Into<String>,
        action: Option<SortingMenuAction>,
        key_equivalent: impl Into<String>,
        tag: isize,
    ) -> Self {
        Self {
            title: title.into(),
            action,
            key_equivalent: key_equivalent.into(),
            tag,
            state: ControlState::Off,
            is_separator: false,
        }
    }

    /// Creates a menu separator item (`[NSMenuItem separatorItem]`).
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            action: None,
            key_equivalent: String::new(),
            tag: 0,
            state: ControlState::Off,
            is_separator: true,
        }
    }
}

/// Pure-Rust representation of `NSMenu` managed by `VLCLibrarySortingMenuController`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SortingMenu {
    items: Vec<SortingMenuItem>,
}

impl SortingMenu {
    /// Creates an empty menu.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Appends an item to the menu.
    pub fn add_item(&mut self, item: SortingMenuItem) {
        self.items.push(item);
    }

    /// Number of items in the menu (`numberOfItems`).
    pub fn number_of_items(&self) -> usize {
        self.items.len()
    }

    /// Read-only slice of all menu items.
    pub fn items(&self) -> &[SortingMenuItem] {
        &self.items
    }

    /// Returns the item at `index` (`itemAtIndex:`).
    pub fn item_at_index(&self, index: usize) -> Option<&SortingMenuItem> {
        self.items.get(index)
    }

    /// Returns a mutable reference to the item at `index`.
    pub fn item_at_index_mut(&mut self, index: usize) -> Option<&mut SortingMenuItem> {
        self.items.get_mut(index)
    }

    /// Returns the first non-separator item matching `tag` (`itemWithTag:`).
    pub fn item_with_tag(&self, tag: isize) -> Option<&SortingMenuItem> {
        self.items
            .iter()
            .find(|item| !item.is_separator && item.tag == tag)
    }

    /// Returns a mutable reference to the first non-separator item matching `tag`.
    pub fn item_with_tag_mut(&mut self, tag: isize) -> Option<&mut SortingMenuItem> {
        self.items
            .iter_mut()
            .find(|item| !item.is_separator && item.tag == tag)
    }
}

/// Contract expected from `VLCLibraryController` by `VLCLibrarySortingMenuController`.
pub trait LibrarySortingBackend {
    /// Whether the library is still in its initial unsorted state.
    fn is_unsorted(&self) -> bool;

    /// The last key used for sorting (`lastSortingCriteria`).
    fn last_sorting_criteria(&self) -> VlcMlSortingCriteria;

    /// The last order used for sorting (`descendingLibrarySorting`).
    fn is_descending_library_sorting(&self) -> bool;

    /// Applies a sort criterion and direction (`sortByCriteria:andDescending:`).
    fn sort_by_criteria(&mut self, criteria: VlcMlSortingCriteria, descending: bool);
}

/// Default in-memory library sorting state implementing [`LibrarySortingBackend`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibrarySortingState {
    pub unsorted: bool,
    pub last_sorting_criteria: VlcMlSortingCriteria,
    pub descending_library_sorting: bool,
}

impl Default for LibrarySortingState {
    fn default() -> Self {
        Self {
            unsorted: true,
            last_sorting_criteria: VlcMlSortingCriteria::Default,
            descending_library_sorting: false,
        }
    }
}

impl LibrarySortingBackend for LibrarySortingState {
    fn is_unsorted(&self) -> bool {
        self.unsorted
    }

    fn last_sorting_criteria(&self) -> VlcMlSortingCriteria {
        self.last_sorting_criteria
    }

    fn is_descending_library_sorting(&self) -> bool {
        self.descending_library_sorting
    }

    fn sort_by_criteria(&mut self, criteria: VlcMlSortingCriteria, descending: bool) {
        self.unsorted = false;
        self.last_sorting_criteria = criteria;
        self.descending_library_sorting = descending;
    }
}

/// Controller for the macOS media library sorting menu (`VLCLibrarySortingMenuController`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibrarySortingMenuController<B = LibrarySortingState> {
    library_controller: B,
    library_sorting_menu: SortingMenu,
}

impl<B: Default> Default for VlcLibrarySortingMenuController<B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: Default> VlcLibrarySortingMenuController<B> {
    /// Initializes a controller with the default backend and builds the sorting menu.
    pub fn new() -> Self {
        Self::with_controller(B::default())
    }
}

impl<B> VlcLibrarySortingMenuController<B> {
    /// Initializes a controller with the supplied `VLCLibraryController` backend
    /// and constructs the sorting menu (`init` + `createMenu`).
    pub fn with_controller(library_controller: B) -> Self {
        let mut controller = Self {
            library_controller,
            library_sorting_menu: SortingMenu::new(),
        };
        controller.create_menu();
        controller
    }

    /// Returns a reference to the underlying `SortingMenu` (`librarySortingMenu`).
    pub fn library_sorting_menu(&self) -> &SortingMenu {
        &self.library_sorting_menu
    }

    /// Returns a reference to the underlying library controller backend.
    pub fn library_controller(&self) -> &B {
        &self.library_controller
    }

    /// Returns a mutable reference to the underlying library controller backend.
    pub fn library_controller_mut(&mut self) -> &mut B {
        &mut self.library_controller
    }

    /// Rebuilds `_librarySortingMenu` from scratch (`createMenu`).
    pub fn rebuild_menu(&mut self) {
        self.create_menu();
    }

    fn create_menu(&mut self) {
        let mut menu = SortingMenu::new();

        for (idx, &title) in SORTING_CRITERIA_TITLES.iter().enumerate() {
            let item = SortingMenuItem::new(
                title,
                Some(SortingMenuAction::SelectSortKey),
                "",
                idx as isize,
            );
            menu.add_item(item);
        }

        menu.add_item(SortingMenuItem::separator());

        for (idx, &title) in SORTING_ORDER_TITLES.iter().enumerate() {
            let item = SortingMenuItem::new(
                title,
                Some(SortingMenuAction::SelectSortOrder),
                "",
                (idx as isize) + SORT_ORDER_TAG_OFFSET,
            );
            menu.add_item(item);
        }

        self.library_sorting_menu = menu;
    }
}

impl<B: LibrarySortingBackend> VlcLibrarySortingMenuController<B> {
    /// Synchronizes menu item check states with the library controller (`menuNeedsUpdate:`).
    ///
    /// When the library is still unsorted, item states are left unchanged.
    pub fn menu_needs_update(&mut self) {
        if self.library_controller.is_unsorted() {
            return;
        }

        for item in &mut self.library_sorting_menu.items {
            item.state = ControlState::Off;
        }

        let criteria_tag = self.library_controller.last_sorting_criteria().tag();
        if let Some(item) = self.library_sorting_menu.item_with_tag_mut(criteria_tag) {
            item.state = ControlState::On;
        }

        let order_tag =
            SortOrder::from_descending(self.library_controller.is_descending_library_sorting())
                .tag();
        if let Some(item) = self.library_sorting_menu.item_with_tag_mut(order_tag) {
            item.state = ControlState::On;
        }
    }

    /// Handles selection of a sorting criterion (`selectSortKey:`).
    ///
    /// Preserves upstream behavior: when currently unsorted, selects ascending
    /// (`descending = false`); once sorted, switching key uses `descending = true`.
    pub fn select_sort_key(&mut self, criteria: VlcMlSortingCriteria) {
        let descending = !self.library_controller.is_unsorted();
        self.library_controller.sort_by_criteria(criteria, descending);
    }

    /// Handles selection of a sorting criterion from a menu item tag (`selectSortKey:`).
    pub fn select_sort_key_by_tag(&mut self, tag: isize) -> VlcResult<()> {
        let criteria = VlcMlSortingCriteria::from_tag(tag)?;
        self.select_sort_key(criteria);
        Ok(())
    }

    /// Handles selection of a sort direction (`selectSortOrder:`).
    ///
    /// When currently unsorted, defaults the criterion to [`VlcMlSortingCriteria::Default`];
    /// otherwise preserves `last_sorting_criteria`.
    pub fn select_sort_order(&mut self, descending: bool) {
        let criteria = if self.library_controller.is_unsorted() {
            VlcMlSortingCriteria::Default
        } else {
            self.library_controller.last_sorting_criteria()
        };
        self.library_controller.sort_by_criteria(criteria, descending);
    }

    /// Handles selection of a sort direction from a menu item tag (`100` or `101`).
    pub fn select_sort_order_by_tag(&mut self, tag: isize) -> VlcResult<()> {
        let order = SortOrder::from_tag(tag)?;
        self.select_sort_order(order.is_descending());
        Ok(())
    }

    /// Activates a menu item by index and dispatches its configured action.
    pub fn activate_menu_item(&mut self, index: usize) -> VlcResult<()> {
        let (action, tag, is_separator) = match self.library_sorting_menu.item_at_index(index) {
            Some(item) => (item.action, item.tag, item.is_separator),
            None => {
                return Err(VlcError::InvalidArg(format!(
                    "menu item index out of range: {index}"
                )));
            }
        };

        if is_separator {
            return Err(VlcError::InvalidArg(
                "cannot activate separator menu item".to_string(),
            ));
        }

        match action {
            Some(SortingMenuAction::SelectSortKey) => self.select_sort_key_by_tag(tag),
            Some(SortingMenuAction::SelectSortOrder) => self.select_sort_order_by_tag(tag),
            None => Err(VlcError::Unsupported(
                "menu item has no bound action".to_string(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_construction_matches_upstream_layout() {
        let controller: VlcLibrarySortingMenuController = VlcLibrarySortingMenuController::new();
        let menu = controller.library_sorting_menu();

        assert_eq!(menu.number_of_items(), 16);

        for (idx, expected_title) in SORTING_CRITERIA_TITLES.iter().enumerate() {
            let item = menu.item_at_index(idx).expect("criteria item");
            assert!(!item.is_separator);
            assert_eq!(item.title, *expected_title);
            assert_eq!(item.action, Some(SortingMenuAction::SelectSortKey));
            assert_eq!(item.key_equivalent, "");
            assert_eq!(item.tag, idx as isize);
            assert_eq!(item.state, ControlState::Off);
        }

        let sep = menu.item_at_index(13).expect("separator item");
        assert!(sep.is_separator);
        assert_eq!(sep.action, None);

        let asc = menu.item_at_index(14).expect("ascending item");
        assert!(!asc.is_separator);
        assert_eq!(asc.title, "Ascending");
        assert_eq!(asc.action, Some(SortingMenuAction::SelectSortOrder));
        assert_eq!(asc.tag, 100);

        let desc = menu.item_at_index(15).expect("descending item");
        assert!(!desc.is_separator);
        assert_eq!(desc.title, "Descending");
        assert_eq!(desc.action, Some(SortingMenuAction::SelectSortOrder));
        assert_eq!(desc.tag, 101);
    }

    #[test]
    fn menu_needs_update_respects_unsorted_and_marks_active_items() {
        let mut controller: VlcLibrarySortingMenuController = VlcLibrarySortingMenuController::new();

        // While unsorted, menu_needs_update is a no-op and keeps all items Off.
        controller.menu_needs_update();
        assert!(
            controller
                .library_sorting_menu()
                .items()
                .iter()
                .all(|i| i.state == ControlState::Off)
        );

        // Sort by Artist descending, then update menu states.
        controller
            .library_controller_mut()
            .sort_by_criteria(VlcMlSortingCriteria::Artist, true);
        controller.menu_needs_update();

        let menu = controller.library_sorting_menu();
        assert_eq!(menu.item_with_tag(7).unwrap().state, ControlState::On);
        assert_eq!(menu.item_with_tag(101).unwrap().state, ControlState::On);
        assert_eq!(menu.item_with_tag(0).unwrap().state, ControlState::Off);
        assert_eq!(menu.item_with_tag(100).unwrap().state, ControlState::Off);

        // Switch to Default ascending and verify prior selections are cleared.
        controller
            .library_controller_mut()
            .sort_by_criteria(VlcMlSortingCriteria::Default, false);
        controller.menu_needs_update();

        let menu = controller.library_sorting_menu();
        assert_eq!(menu.item_with_tag(0).unwrap().state, ControlState::On);
        assert_eq!(menu.item_with_tag(100).unwrap().state, ControlState::On);
        assert_eq!(menu.item_with_tag(7).unwrap().state, ControlState::Off);
        assert_eq!(menu.item_with_tag(101).unwrap().state, ControlState::Off);
    }

    #[test]
    fn select_sort_key_and_order_follow_upstream_state_machine() {
        // Branch 1: selectSortKey while unsorted -> descending = false
        let mut ctrl1: VlcLibrarySortingMenuController = VlcLibrarySortingMenuController::new();
        ctrl1.activate_menu_item(2).unwrap(); // Duration
        assert!(!ctrl1.library_controller().is_unsorted());
        assert_eq!(
            ctrl1.library_controller().last_sorting_criteria(),
            VlcMlSortingCriteria::Duration
        );
        assert!(!ctrl1.library_controller().is_descending_library_sorting());

        // Subsequent selectSortKey while already sorted -> descending = true (per upstream)
        ctrl1.activate_menu_item(12).unwrap(); // Rating
        assert_eq!(
            ctrl1.library_controller().last_sorting_criteria(),
            VlcMlSortingCriteria::Rating
        );
        assert!(ctrl1.library_controller().is_descending_library_sorting());

        // Subsequent selectSortOrder while sorted -> retains last_sorting_criteria
        ctrl1.activate_menu_item(14).unwrap(); // Ascending (tag 100)
        assert_eq!(
            ctrl1.library_controller().last_sorting_criteria(),
            VlcMlSortingCriteria::Rating
        );
        assert!(!ctrl1.library_controller().is_descending_library_sorting());

        // Branch 2: selectSortOrder while unsorted -> criteria = Default
        let mut ctrl2: VlcLibrarySortingMenuController = VlcLibrarySortingMenuController::new();
        ctrl2.activate_menu_item(15).unwrap(); // Descending (tag 101)
        assert!(!ctrl2.library_controller().is_unsorted());
        assert_eq!(
            ctrl2.library_controller().last_sorting_criteria(),
            VlcMlSortingCriteria::Default
        );
        assert!(ctrl2.library_controller().is_descending_library_sorting());
    }

    #[test]
    fn invalid_tags_and_non_interactive_items_return_errors() {
        let mut controller: VlcLibrarySortingMenuController = VlcLibrarySortingMenuController::new();

        assert!(VlcMlSortingCriteria::from_tag(-1).is_err());
        assert!(VlcMlSortingCriteria::from_tag(14).is_err());
        assert!(SortOrder::from_tag(99).is_err());
        assert!(SortOrder::from_tag(102).is_err());

        assert!(controller.select_sort_key_by_tag(42).is_err());
        assert!(controller.select_sort_order_by_tag(0).is_err());
        assert!(controller.activate_menu_item(13).is_err()); // Separator
        assert!(controller.activate_menu_item(99).is_err()); // Out of bounds
        assert!(controller.library_controller().is_unsorted());
    }
}
