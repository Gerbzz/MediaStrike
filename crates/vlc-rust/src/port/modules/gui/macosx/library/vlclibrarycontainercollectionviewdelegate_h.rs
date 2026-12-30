//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/library/VLCLibraryContainerCollectionViewDelegate.h`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra `<developer@claudiocambra.com>`
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! Preserves upstream GPL-2.0-or-later / LGPL-2.1-or-later provenance for
//! MediaStrike `vlc-rust`.
//!
//! Upstream declaration summary:
//! `VLCLibraryContainerCollectionViewDelegate` subclasses
//! `VLCLibraryCollectionViewDelegate` for collection view grids that support
//! drilling into library container items via click gestures or Return/Enter
//! keyboard activation.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::BTreeSet;

/// ASCII carriage return character (`NSCarriageReturnCharacter` = `0x000D`).
pub const NS_CARRIAGE_RETURN_CHAR: char = '\r';

/// AppKit numpad enter character (`NSEnterCharacter` = `0x0003`).
pub const NS_ENTER_CHAR: char = '\u{0003}';

/// Pure-Rust representation of `NSSize` / `CGSize` inherited from
/// `VLCLibraryCollectionViewDelegate`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    /// Equivalent to `NSZeroSize` / `CGSizeZero`.
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Equivalent to `VLCUIUnits.defaultMediaItemCollectionViewItemSize` (`214 x 258` pt).
    pub const DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE: Self = Self {
        width: 214.0,
        height: 258.0,
    };

    /// Creates a new [`Size`] with the given dimensions.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` when either dimension is zero or negative.
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

impl Default for Size {
    fn default() -> Self {
        Self::ZERO
    }
}

/// Port of `VLCLibraryCollectionViewItemAspectRatio` from `views/VLCUIUnits.h`.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem = 0,
    VideoItem = 1,
}

/// Pure-Rust representation of `NSIndexPath` for a sectioned collection view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates an [`IndexPath`] for the specified `section` and `item`.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Pure-Rust representation of AppKit `NSEventModifierFlags` relevant to
/// container keyboard and click activation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ModifierFlags(pub u32);

impl ModifierFlags {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(1 << 17);
    pub const CONTROL: Self = Self(1 << 18);
    pub const OPTION: Self = Self(1 << 19);
    pub const COMMAND: Self = Self(1 << 20);

    /// Combined mask of modifiers checked in `handleKeyDown:` and gesture
    /// recognition (`Control | Command | Shift | Option`).
    pub const RELEVANT_MASK: Self = Self(
        Self::CONTROL.0 | Self::COMMAND.0 | Self::SHIFT.0 | Self::OPTION.0,
    );

    /// Returns `true` if any of Control, Command, Shift, or Option is active.
    pub const fn has_disallowed_modifiers(self) -> bool {
        (self.0 & Self::RELEVANT_MASK.0) != 0
    }
}

/// Pure-Rust representation of `NSEvent` for key-down handling.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct KeyEvent {
    pub characters_ignoring_modifiers: String,
    pub modifier_flags: ModifierFlags,
}

impl KeyEvent {
    /// Creates a new [`KeyEvent`].
    pub fn new(characters_ignoring_modifiers: impl Into<String>, modifier_flags: ModifierFlags) -> Self {
        Self {
            characters_ignoring_modifiers: characters_ignoring_modifiers.into(),
            modifier_flags,
        }
    }

    /// Returns `true` when the event represents a single unmodified Return or Enter key.
    pub fn is_unmodified_enter_or_return(&self) -> bool {
        if self.modifier_flags.has_disallowed_modifiers() {
            return false;
        }
        let mut chars = self.characters_ignoring_modifiers.chars();
        match (chars.next(), chars.next()) {
            (Some(ch), None) => ch == NS_CARRIAGE_RETURN_CHAR || ch == NS_ENTER_CHAR,
            _ => false,
        }
    }
}

/// Descriptor for an item inside a collection view section, modeling whether it
/// conforms to `VLCMediaLibraryContainerItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CollectionViewLibraryItem {
    pub library_id: i64,
    pub display_string: String,
    pub is_container: bool,
}

impl CollectionViewLibraryItem {
    /// Creates a media (non-container) item.
    pub fn media(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            is_container: false,
        }
    }

    /// Creates a drillable container item (`VLCMediaLibraryContainerItem`).
    pub fn container(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            is_container: true,
        }
    }
}

/// Pure-Rust state representing an `NSCollectionView` hosted inside an
/// optional `VLCLibraryWindow` with sectioned items and selection state.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CollectionViewState {
    pub identifier: String,
    pub sections: Vec<Vec<CollectionViewLibraryItem>>,
    pub selection_index_paths: BTreeSet<IndexPath>,
    pub has_library_window: bool,
    pub has_library_data_source: bool,
    pub click_gesture_attached: bool,
    pub opened_containers: Vec<(IndexPath, i64)>,
}

impl CollectionViewState {
    /// Creates a new [`CollectionViewState`] attached to a library window and data source.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            sections: Vec::new(),
            selection_index_paths: BTreeSet::new(),
            has_library_window: true,
            has_library_data_source: true,
            click_gesture_attached: false,
            opened_containers: Vec::new(),
        }
    }

    /// Returns the number of sections in the collection view.
    pub fn number_of_sections(&self) -> usize {
        self.sections.len()
    }

    /// Returns the number of items in `section`, or `0` if out of bounds.
    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        self.sections.get(section).map_or(0, Vec::len)
    }

    /// Returns the item at `index_path` if in bounds and a library data source is attached.
    pub fn item_at_index_path(&self, index_path: IndexPath) -> Option<&CollectionViewLibraryItem> {
        if !self.has_library_data_source {
            return None;
        }
        self.sections.get(index_path.section)?.get(index_path.item)
    }

    /// Returns the container item at `index_path` if it is a valid `VLCMediaLibraryContainerItem`.
    pub fn container_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> Option<&CollectionViewLibraryItem> {
        let item = self.item_at_index_path(index_path)?;
        if item.is_container {
            Some(item)
        } else {
            None
        }
    }
}

/// Public interface contract declared by
/// `VLCLibraryContainerCollectionViewDelegate.h` (including inherited
/// `VLCLibraryCollectionViewDelegate` customization points).
pub trait LibraryContainerCollectionViewDelegate {
    /// Port of `- (instancetype)initWithCollectionView:(NSCollectionView *)collectionView;`.
    fn init_with_collection_view(collection_view: &mut CollectionViewState) -> Self;

    /// Port of `- (BOOL)collectionView:(NSCollectionView *)collectionView handleKeyDown:(NSEvent *)event;`.
    fn handle_key_down(&self, collection_view: &mut CollectionViewState, event: &KeyEvent) -> bool;

    /// Port of `- (BOOL)collectionView:(NSCollectionView *)collectionView openContainerAtIndexPath:(NSIndexPath *)indexPath;`.
    fn open_container_at_index_path(
        &self,
        collection_view: &mut CollectionViewState,
        index_path: IndexPath,
    ) -> bool;

    /// Port of inherited `- (BOOL)collectionView:(NSCollectionView *)collectionView showsInlineDetailsForItemAtIndexPath:(NSIndexPath *)indexPath;`.
    fn shows_inline_details_for_item_at_index_path(
        &self,
        collection_view: &CollectionViewState,
        index_path: IndexPath,
    ) -> bool;
}

/// Pure-Rust port of `@interface VLCLibraryContainerCollectionViewDelegate : VLCLibraryCollectionViewDelegate`.
///
/// Installed on collection view grids that support drilling into library containers.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryContainerCollectionViewDelegate {
    /// Inherited `@property (readwrite, assign) BOOL dynamicItemSizing;`.
    pub dynamic_item_sizing: bool,
    /// Inherited `@property (readwrite, assign) NSSize staticItemSize;`.
    pub static_item_size: Size,
    /// Inherited `@property (readwrite, assign) VLCLibraryCollectionViewItemAspectRatio itemsAspectRatio;`.
    pub items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
}

impl Default for VlcLibraryContainerCollectionViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryContainerCollectionViewDelegate {
    /// Creates a new delegate instance with VLC's default superclass sizing configuration.
    pub const fn new() -> Self {
        Self {
            dynamic_item_sizing: true,
            static_item_size: Size::DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE,
            items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio::DefaultItem,
        }
    }
}

impl LibraryContainerCollectionViewDelegate for VlcLibraryContainerCollectionViewDelegate {
    fn init_with_collection_view(collection_view: &mut CollectionViewState) -> Self {
        collection_view.click_gesture_attached = true;
        Self::new()
    }

    fn handle_key_down(&self, collection_view: &mut CollectionViewState, event: &KeyEvent) -> bool {
        if collection_view.selection_index_paths.len() != 1
            || !event.is_unmodified_enter_or_return()
        {
            return false;
        }
        let Some(&selected_index_path) = collection_view.selection_index_paths.iter().next() else {
            return false;
        };
        self.open_container_at_index_path(collection_view, selected_index_path)
    }

    fn open_container_at_index_path(
        &self,
        collection_view: &mut CollectionViewState,
        index_path: IndexPath,
    ) -> bool {
        if !collection_view.has_library_window {
            return false;
        }
        let Some(container_id) = collection_view
            .container_at_index_path(index_path)
            .map(|item| item.library_id)
        else {
            return false;
        };
        collection_view
            .opened_containers
            .push((index_path, container_id));
        true
    }

    fn shows_inline_details_for_item_at_index_path(
        &self,
        collection_view: &CollectionViewState,
        index_path: IndexPath,
    ) -> bool {
        collection_view.container_at_index_path(index_path).is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_collection_view() -> CollectionViewState {
        let mut view = CollectionViewState::new("libraryGrid");
        view.sections.push(vec![
            CollectionViewLibraryItem::container(10, "Album Folder"),
            CollectionViewLibraryItem::media(20, "Single Track"),
        ]);
        view
    }

    #[test]
    fn init_with_collection_view_attaches_gesture_and_defaults() {
        let mut view = sample_collection_view();
        let delegate = VlcLibraryContainerCollectionViewDelegate::init_with_collection_view(&mut view);

        assert!(view.click_gesture_attached);
        assert!(delegate.dynamic_item_sizing);
        assert_eq!(
            delegate.static_item_size,
            Size::DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE
        );
        assert_eq!(
            delegate.items_aspect_ratio,
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem
        );
    }

    #[test]
    fn open_container_requires_library_window_and_container_item() {
        let mut view = sample_collection_view();
        let delegate = VlcLibraryContainerCollectionViewDelegate::init_with_collection_view(&mut view);

        assert!(delegate.open_container_at_index_path(&mut view, IndexPath::new(0, 0)));
        assert_eq!(view.opened_containers, vec![(IndexPath::new(0, 0), 10)]);

        // Non-container item cannot be opened as a container.
        assert!(!delegate.open_container_at_index_path(&mut view, IndexPath::new(0, 1)));
        // Out-of-bounds index path cannot be opened.
        assert!(!delegate.open_container_at_index_path(&mut view, IndexPath::new(0, 9)));

        // Missing VLCLibraryWindow prevents opening.
        view.has_library_window = false;
        assert!(!delegate.open_container_at_index_path(&mut view, IndexPath::new(0, 0)));
    }

    #[test]
    fn handle_key_down_opens_single_selected_container_on_unmodified_return_or_enter() {
        let mut view = sample_collection_view();
        let delegate = VlcLibraryContainerCollectionViewDelegate::init_with_collection_view(&mut view);
        view.selection_index_paths.insert(IndexPath::new(0, 0));

        let return_key = KeyEvent::new("\r", ModifierFlags::NONE);
        assert!(delegate.handle_key_down(&mut view, &return_key));

        let enter_key = KeyEvent::new("\u{0003}", ModifierFlags::NONE);
        assert!(delegate.handle_key_down(&mut view, &enter_key));

        // Disallowed modifier or other key does not trigger container activation.
        let cmd_return = KeyEvent::new("\r", ModifierFlags::COMMAND);
        assert!(!delegate.handle_key_down(&mut view, &cmd_return));

        let space_key = KeyEvent::new(" ", ModifierFlags::NONE);
        assert!(!delegate.handle_key_down(&mut view, &space_key));

        // Multi-selection is ignored.
        view.selection_index_paths.insert(IndexPath::new(0, 1));
        assert!(!delegate.handle_key_down(&mut view, &return_key));
        assert_eq!(view.opened_containers.len(), 2);
    }

    #[test]
    fn shows_inline_details_false_for_containers_and_true_for_media_items() {
        let mut view = sample_collection_view();
        let delegate = VlcLibraryContainerCollectionViewDelegate::init_with_collection_view(&mut view);

        assert!(!delegate.shows_inline_details_for_item_at_index_path(&view, IndexPath::new(0, 0)));
        assert!(delegate.shows_inline_details_for_item_at_index_path(&view, IndexPath::new(0, 1)));
    }
}
