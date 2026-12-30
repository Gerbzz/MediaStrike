//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeBrowseCarouselView.m`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN (upstream original).
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later)
//! / LGPL-2.1-or-later, matching upstream `videolan/vlc` provenance.

use crate::prelude::*;

/// Index path identifying an item within a sectioned collection view (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CollectionIndexPath {
    /// Zero-based section index (`NSIndexPath.section`).
    pub section: isize,
    /// Zero-based item index within the section (`NSIndexPath.item`).
    pub item: isize,
}

impl CollectionIndexPath {
    /// Creates a new collection index path for `(section, item)`.
    pub const fn new(section: isize, item: isize) -> Self {
        Self { section, item }
    }
}

/// Pointer/menu input event metadata corresponding to `NSEvent`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselInputEvent {
    /// Event timestamp in VLC ticks.
    pub timestamp: VlcTick,
    /// Window-relative X coordinate.
    pub location_x: f64,
    /// Window-relative Y coordinate.
    pub location_y: f64,
    /// Mouse button number (e.g. `0` primary, `1` secondary).
    pub button_number: i32,
}

/// Button-backed carousel item view (`VLCLibraryHomeViewBrowseCarouselItemView`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BrowseCarouselItemView {
    /// Media Resource Locator associated with this browse item.
    pub mrl: String,
    /// Read-only subtitle shown for the item.
    subtitle: String,
    /// Number of times `performClick:` was triggered on this item view.
    click_count: usize,
    /// Identifier of the sender that most recently triggered `performClick:`.
    last_sender_id: Option<u64>,
}

impl BrowseCarouselItemView {
    /// Creates a browse carousel item view with an MRL and subtitle.
    pub fn new(mrl: impl Into<String>, subtitle: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            subtitle: subtitle.into(),
            click_count: 0,
            last_sender_id: None,
        }
    }

    /// Returns the item's subtitle (`VLCLibraryHomeViewBrowseCarouselItemView.subtitle`).
    pub fn subtitle(&self) -> &str {
        &self.subtitle
    }

    /// Returns how many times `perform_click` has been invoked.
    pub fn click_count(&self) -> usize {
        self.click_count
    }

    /// Returns the sender identifier from the most recent `perform_click` call.
    pub fn last_sender_id(&self) -> Option<u64> {
        self.last_sender_id
    }

    /// Simulates `[NSButton performClick:sender]`.
    pub fn perform_click(&mut self, sender_id: u64) {
        self.click_count = self.click_count.saturating_add(1);
        self.last_sender_id = Some(sender_id);
    }
}

/// Collection view item container (`NSCollectionViewItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BrowseCarouselCollectionItem {
    /// Root view owned by the collection view item (`NSCollectionViewItem.view`).
    pub view: Option<BrowseCarouselItemView>,
}

impl BrowseCarouselCollectionItem {
    /// Wraps a [`BrowseCarouselItemView`] in a collection view item.
    pub fn with_view(view: BrowseCarouselItemView) -> Self {
        Self { view: Some(view) }
    }

    /// Creates an empty collection view item whose `view` is `None`.
    pub const fn empty() -> Self {
        Self { view: None }
    }
}

/// Carousel interaction overrides defined by `VLCCarouselView` / `VLCLibraryCarouselView`.
pub trait LibraryCarouselView {
    /// Activates the item at `index_path`, returning `true` if a click was dispatched.
    fn activate_item_at_index_path(&mut self, index_path: Option<CollectionIndexPath>) -> bool;

    /// Handles a context-menu request for `index_path`, returning `true` if handled.
    fn request_context_menu_for_item_at_index_path(
        &self,
        index_path: Option<CollectionIndexPath>,
        event: Option<&CarouselInputEvent>,
    ) -> bool;
}

/// Home-library browse carousel view (`VLCLibraryHomeBrowseCarouselView`).
///
/// Subclass of `VLCLibraryCarouselView` that activates browse items by invoking
/// `performClick:` on `VLCLibraryHomeViewBrowseCarouselItemView` and disables
/// item context menus.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryHomeBrowseCarouselView {
    id: u64,
    leading_item_inset: f64,
    sections: Vec<Vec<BrowseCarouselCollectionItem>>,
}

impl VlcLibraryHomeBrowseCarouselView {
    /// Creates an empty `VlcLibraryHomeBrowseCarouselView` with the given sender ID.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            leading_item_inset: 0.0,
            sections: Vec::new(),
        }
    }

    /// Creates a `VlcLibraryHomeBrowseCarouselView` pre-populated with sections.
    pub fn with_sections(id: u64, sections: Vec<Vec<BrowseCarouselCollectionItem>>) -> Self {
        Self {
            id,
            leading_item_inset: 0.0,
            sections,
        }
    }

    /// Returns this view's sender identifier.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the leading item inset inherited from `VLCCarouselView`.
    pub const fn leading_item_inset(&self) -> f64 {
        self.leading_item_inset
    }

    /// Updates the leading item inset inherited from `VLCCarouselView`.
    pub fn set_leading_item_inset(&mut self, inset: f64) {
        self.leading_item_inset = inset;
    }

    /// Returns the number of sections (`self.numberOfSections`).
    pub fn number_of_sections(&self) -> usize {
        self.sections.len()
    }

    /// Returns the number of items in `section` (`[self numberOfItemsInSection:section]`).
    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        self.sections.get(section).map_or(0, Vec::len)
    }

    /// Replaces or appends items for `section`, extending empty intermediate sections if needed.
    pub fn set_section_items(
        &mut self,
        section: usize,
        items: Vec<BrowseCarouselCollectionItem>,
    ) {
        if section >= self.sections.len() {
            self.sections.resize_with(section + 1, Vec::new);
        }
        self.sections[section] = items;
    }

    /// Returns an immutable reference to the item at `index_path` (`[self itemAtIndexPath:]`).
    pub fn item_at_index_path(
        &self,
        index_path: CollectionIndexPath,
    ) -> Option<&BrowseCarouselCollectionItem> {
        let section = usize::try_from(index_path.section).ok()?;
        let item = usize::try_from(index_path.item).ok()?;
        self.sections.get(section)?.get(item)
    }

    /// Returns a mutable reference to the item at `index_path`.
    pub fn item_at_index_path_mut(
        &mut self,
        index_path: CollectionIndexPath,
    ) -> Option<&mut BrowseCarouselCollectionItem> {
        let section = usize::try_from(index_path.section).ok()?;
        let item = usize::try_from(index_path.item).ok()?;
        self.sections.get_mut(section)?.get_mut(item)
    }

    /// Port of `- (void)activateItemAtIndexPath:(NSIndexPath *)indexPath`.
    ///
    /// Validates that `index_path` is present, targets section `0` when at least one
    /// section exists, and has a non-negative item index within section `0`'s bounds
    /// (matching the upstream `(NSUInteger)indexPath.item >= (NSUInteger)[self numberOfItemsInSection:0]`
    /// check), then invokes `perform_click` on the item's `BrowseCarouselItemView`.
    pub fn activate_item_at_index_path(&mut self, index_path: Option<CollectionIndexPath>) -> bool {
        let Some(index_path) = index_path else {
            return false;
        };
        if index_path.section != 0 || self.number_of_sections() == 0 {
            return false;
        }
        let Ok(item_index) = usize::try_from(index_path.item) else {
            return false;
        };
        if item_index >= self.number_of_items_in_section(0) {
            return false;
        }

        let sender_id = self.id;
        let Some(item) = self.item_at_index_path_mut(index_path) else {
            return false;
        };
        let Some(view) = item.view.as_mut() else {
            return false;
        };
        view.perform_click(sender_id);
        true
    }

    /// Port of `- (BOOL)requestContextMenuForItemAtIndexPath:event:`.
    ///
    /// Browse carousel items do not expose a context menu and always return `false` (`NO`).
    pub fn request_context_menu_for_item_at_index_path(
        &self,
        _index_path: Option<CollectionIndexPath>,
        _event: Option<&CarouselInputEvent>,
    ) -> bool {
        false
    }
}

impl LibraryCarouselView for VlcLibraryHomeBrowseCarouselView {
    fn activate_item_at_index_path(&mut self, index_path: Option<CollectionIndexPath>) -> bool {
        VlcLibraryHomeBrowseCarouselView::activate_item_at_index_path(self, index_path)
    }

    fn request_context_menu_for_item_at_index_path(
        &self,
        index_path: Option<CollectionIndexPath>,
        event: Option<&CarouselInputEvent>,
    ) -> bool {
        VlcLibraryHomeBrowseCarouselView::request_context_menu_for_item_at_index_path(
            self,
            index_path,
            event,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_carousel() -> VlcLibraryHomeBrowseCarouselView {
        let items = vec![
            BrowseCarouselCollectionItem::with_view(BrowseCarouselItemView::new(
                "file:///movies/first.mkv",
                "First",
            )),
            BrowseCarouselCollectionItem::with_view(BrowseCarouselItemView::new(
                "file:///movies/second.mkv",
                "Second",
            )),
        ];
        VlcLibraryHomeBrowseCarouselView::with_sections(42, vec![items])
    }

    #[test]
    fn activate_valid_item_performs_click_with_self_sender() {
        let mut carousel = sample_carousel();
        let activated = carousel.activate_item_at_index_path(Some(CollectionIndexPath::new(0, 1)));
        assert!(activated);

        let first = carousel
            .item_at_index_path(CollectionIndexPath::new(0, 0))
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        let second = carousel
            .item_at_index_path(CollectionIndexPath::new(0, 1))
            .unwrap()
            .view
            .as_ref()
            .unwrap();

        assert_eq!(first.click_count(), 0);
        assert_eq!(first.last_sender_id(), None);
        assert_eq!(second.click_count(), 1);
        assert_eq!(second.last_sender_id(), Some(42));
        assert_eq!(second.subtitle(), "Second");
    }

    #[test]
    fn activate_rejects_invalid_and_out_of_bounds_index_paths() {
        let mut empty = VlcLibraryHomeBrowseCarouselView::new(7);
        assert!(!empty.activate_item_at_index_path(Some(CollectionIndexPath::new(0, 0))));

        let mut carousel = sample_carousel();
        carousel.set_section_items(
            1,
            vec![BrowseCarouselCollectionItem::with_view(
                BrowseCarouselItemView::new("file:///other.mkv", "Other"),
            )],
        );

        assert!(!carousel.activate_item_at_index_path(None));
        assert!(!carousel.activate_item_at_index_path(Some(CollectionIndexPath::new(1, 0))));
        assert!(!carousel.activate_item_at_index_path(Some(CollectionIndexPath::new(-1, 0))));
        assert!(!carousel.activate_item_at_index_path(Some(CollectionIndexPath::new(0, -1))));
        assert!(!carousel.activate_item_at_index_path(Some(CollectionIndexPath::new(0, 2))));

        assert_eq!(
            carousel
                .item_at_index_path(CollectionIndexPath::new(1, 0))
                .unwrap()
                .view
                .as_ref()
                .unwrap()
                .click_count(),
            0
        );
    }

    #[test]
    fn activate_handles_item_without_view_gracefully() {
        let mut carousel = VlcLibraryHomeBrowseCarouselView::with_sections(
            99,
            vec![vec![BrowseCarouselCollectionItem::empty()]],
        );
        assert!(!carousel.activate_item_at_index_path(Some(CollectionIndexPath::new(0, 0))));
    }

    #[test]
    fn request_context_menu_always_returns_false() {
        let carousel = sample_carousel();
        let event = CarouselInputEvent {
            timestamp: vlc_tick_from_ms(250),
            location_x: 120.0,
            location_y: 48.0,
            button_number: 1,
        };
        assert!(!carousel.request_context_menu_for_item_at_index_path(
            Some(CollectionIndexPath::new(0, 0)),
            Some(&event),
        ));

        let view_trait: &dyn LibraryCarouselView = &carousel;
        assert!(!view_trait.request_context_menu_for_item_at_index_path(None, None));
    }
}
