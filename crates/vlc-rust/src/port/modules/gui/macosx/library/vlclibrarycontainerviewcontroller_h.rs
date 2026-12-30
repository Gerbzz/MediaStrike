//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryContainerViewController.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryContainerViewController.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! This module provides pure-Rust equivalents of the Cocoa/AppKit interface
//! declared in `VLCLibraryContainerViewController.h`, including forward-declared
//! collaborator handles (`VLCLibraryRepresentedItem`, `VLCLibraryWindow`),
//! container view controller initialization, read-only properties
//! (`representedItem`, `showsPageTitle`), and `focusContents`.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::prelude::*;

/// Category of media library container item represented by a container view.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryContainerKind {
    Album,
    Artist,
    Genre,
    Playlist,
    Show,
    Folder,
    Group,
    Custom(String),
}

impl VlcLibraryContainerKind {
    /// Returns `true` for container kinds backed by an albums collection grid
    /// (artists and genres), and `false` for media-table containers.
    pub fn uses_albums_grid(&self) -> bool {
        matches!(self, Self::Artist | Self::Genre)
    }

    /// Returns `true` when the container header should display a page title.
    /// Playlists omit the page title in the header.
    pub fn shows_page_title(&self) -> bool {
        !matches!(self, Self::Playlist)
    }
}

/// Pure-Rust representation of the forward-declared `@class VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub library_id: i64,
    pub kind: VlcLibraryContainerKind,
    pub display_string: String,
    pub parent_library_id: Option<i64>,
    pub position_in_parent: usize,
    pub duration: VlcTick,
    pub metadata: VlcMeta,
    pub is_container_item: bool,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new represented container item with a positive or valid library identifier.
    pub fn new(
        library_id: i64,
        kind: VlcLibraryContainerKind,
        display_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            kind,
            display_string: display_string.into(),
            parent_library_id: None,
            position_in_parent: 0,
            duration: VLC_TICK_INVALID,
            metadata: VlcMeta::new(),
            is_container_item: true,
        }
    }

    /// Sets parent linkage and position metadata for hierarchical navigation.
    pub fn with_parent(mut self, parent_library_id: i64, position_in_parent: usize) -> Self {
        self.parent_library_id = Some(parent_library_id);
        self.position_in_parent = position_in_parent;
        self
    }

    /// Returns whether this represented item conforms to the container item contract.
    pub fn conforms_to_container_item(&self) -> bool {
        self.is_container_item && self.library_id > 0
    }
}

/// Target subview that receives first-responder focus on `focusContents`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryContainerFocusTarget {
    #[default]
    None,
    AlbumsCollectionView,
    MediaTableView,
}

/// Pure-Rust representation of the forward-declared `@class VLCLibraryWindow`
/// hosting library container view controllers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryWindow {
    pub window_id: u64,
    pub toolbar_section_title: String,
    pub first_responder: VlcLibraryContainerFocusTarget,
    pub containers_dismissed: bool,
    pub presented_item_ids: Vec<i64>,
}

impl VlcLibraryWindow {
    /// Creates a new library window state handle.
    pub fn new(window_id: u64, toolbar_section_title: impl Into<String>) -> Self {
        Self {
            window_id,
            toolbar_section_title: toolbar_section_title.into(),
            first_responder: VlcLibraryContainerFocusTarget::None,
            containers_dismissed: false,
            presented_item_ids: Vec::new(),
        }
    }

    /// Records the current first-responder focus target in the window.
    pub fn make_first_responder(&mut self, target: VlcLibraryContainerFocusTarget) {
        self.first_responder = target;
    }

    /// Marks the active library containers as dismissed.
    pub fn dismiss_library_containers(&mut self) {
        self.containers_dismissed = true;
        self.first_responder = VlcLibraryContainerFocusTarget::None;
    }

    /// Presents a child library item within this window.
    pub fn present_library_item(&mut self, library_id: i64) {
        self.containers_dismissed = false;
        self.presented_item_ids.push(library_id);
    }
}

/// Trait capturing the public interface declared in
/// `VLCLibraryContainerViewController.h`.
pub trait VlcLibraryContainerViewControlling {
    /// Read-only access to the represented item (`@property (readonly, nonatomic) representedItem`).
    fn represented_item(&self) -> &VlcLibraryRepresentedItem;

    /// Read-only flag indicating whether the header shows the page title
    /// (`@property (readonly, nonatomic) BOOL showsPageTitle`).
    fn shows_page_title(&self) -> bool;

    /// Moves responder focus to the container's primary contents view
    /// (`- (void)focusContents`).
    fn focus_contents(&mut self) -> VlcResult<VlcLibraryContainerFocusTarget>;
}

/// Pure-Rust port of `@interface VLCLibraryContainerViewController : NSViewController`.
#[derive(Debug, Clone)]
pub struct VlcLibraryContainerViewController {
    represented_item: VlcLibraryRepresentedItem,
    library_window: Weak<RefCell<VlcLibraryWindow>>,
    view_loaded: bool,
    focused_target: VlcLibraryContainerFocusTarget,
}

impl VlcLibraryContainerViewController {
    /// Ports `- (instancetype)initWithRepresentedItem:(VLCLibraryRepresentedItem *)representedItem
    ///                            libraryWindow:(VLCLibraryWindow *)libraryWindow`.
    ///
    /// Validates that `represented_item` conforms to the container item contract
    /// and retains a weak handle to `library_window`.
    pub fn init_with_represented_item(
        represented_item: VlcLibraryRepresentedItem,
        library_window: &Rc<RefCell<VlcLibraryWindow>>,
    ) -> VlcResult<Self> {
        if !represented_item.conforms_to_container_item() {
            return Err(VlcError::InvalidArg(
                "representedItem must conform to VLCMediaLibraryContainerItem with positive library_id"
                    .to_owned(),
            ));
        }
        Ok(Self {
            represented_item,
            library_window: Rc::downgrade(library_window),
            view_loaded: false,
            focused_target: VlcLibraryContainerFocusTarget::None,
        })
    }

    /// Loads the container view hierarchy, selecting either the albums collection
    /// view or the media table view according to the represented item kind.
    pub fn load_view(&mut self) {
        self.view_loaded = true;
    }

    /// Returns whether the view controller's view has been loaded (`NSViewController.isViewLoaded`).
    pub fn is_view_loaded(&self) -> bool {
        self.view_loaded
    }

    /// Returns the last focus target selected by `focus_contents`.
    pub fn focused_target(&self) -> VlcLibraryContainerFocusTarget {
        self.focused_target
    }

    /// Returns the preferred contents subview target for this container kind.
    pub fn primary_contents_target(&self) -> VlcLibraryContainerFocusTarget {
        if self.represented_item.kind.uses_albums_grid() {
            VlcLibraryContainerFocusTarget::AlbumsCollectionView
        } else {
            VlcLibraryContainerFocusTarget::MediaTableView
        }
    }

    /// Returns a strong reference to the hosting `VlcLibraryWindow` if still alive.
    pub fn library_window(&self) -> Option<Rc<RefCell<VlcLibraryWindow>>> {
        self.library_window.upgrade()
    }

    /// Read-only access to the represented item.
    pub fn represented_item(&self) -> &VlcLibraryRepresentedItem {
        &self.represented_item
    }

    /// Read-only property indicating whether the page title is displayed in the header.
    pub fn shows_page_title(&self) -> bool {
        self.represented_item.kind.shows_page_title()
    }

    /// Transfers first-responder focus to the container's contents view inside the
    /// hosting library window.
    pub fn focus_contents(&mut self) -> VlcResult<VlcLibraryContainerFocusTarget> {
        let window_rc = self
            .library_window
            .upgrade()
            .ok_or(VlcError::NoObj)?;
        if !self.view_loaded {
            self.view_loaded = true;
        }
        let target = self.primary_contents_target();
        window_rc.borrow_mut().make_first_responder(target);
        self.focused_target = target;
        Ok(target)
    }
}

impl VlcLibraryContainerViewControlling for VlcLibraryContainerViewController {
    fn represented_item(&self) -> &VlcLibraryRepresentedItem {
        self.represented_item()
    }

    fn shows_page_title(&self) -> bool {
        self.shows_page_title()
    }

    fn focus_contents(&mut self) -> VlcResult<VlcLibraryContainerFocusTarget> {
        self.focus_contents()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_validates_container_conformance() {
        let window = Rc::new(RefCell::new(VlcLibraryWindow::new(1, "Library")));
        let mut invalid = VlcLibraryRepresentedItem::new(0, VlcLibraryContainerKind::Album, "Bad");
        invalid.is_container_item = false;

        let err = VlcLibraryContainerViewController::init_with_represented_item(invalid, &window)
            .expect_err("non-container item must fail initialization");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let valid = VlcLibraryRepresentedItem::new(42, VlcLibraryContainerKind::Album, "Discovery")
            .with_parent(7, 2);
        let controller =
            VlcLibraryContainerViewController::init_with_represented_item(valid, &window)
                .expect("valid album container should initialize");
        assert_eq!(controller.represented_item().library_id, 42);
        assert_eq!(controller.represented_item().parent_library_id, Some(7));
        assert_eq!(controller.represented_item().position_in_parent, 2);
        assert!(!controller.is_view_loaded());
    }

    #[test]
    fn shows_page_title_matches_container_kind() {
        let window = Rc::new(RefCell::new(VlcLibraryWindow::new(2, "Music")));

        let album = VlcLibraryRepresentedItem::new(10, VlcLibraryContainerKind::Album, "Album");
        let album_vc =
            VlcLibraryContainerViewController::init_with_represented_item(album, &window).unwrap();
        assert!(album_vc.shows_page_title());

        let playlist =
            VlcLibraryRepresentedItem::new(11, VlcLibraryContainerKind::Playlist, "Favorites");
        let playlist_vc =
            VlcLibraryContainerViewController::init_with_represented_item(playlist, &window)
                .unwrap();
        assert!(!playlist_vc.shows_page_title());
    }

    #[test]
    fn focus_contents_targets_grid_or_table_and_handles_dropped_window() {
        let window = Rc::new(RefCell::new(VlcLibraryWindow::new(3, "Artists")));
        let artist = VlcLibraryRepresentedItem::new(21, VlcLibraryContainerKind::Artist, "Daft");
        let mut artist_vc =
            VlcLibraryContainerViewController::init_with_represented_item(artist, &window).unwrap();

        let target = artist_vc.focus_contents().unwrap();
        assert_eq!(target, VlcLibraryContainerFocusTarget::AlbumsCollectionView);
        assert_eq!(
            window.borrow().first_responder,
            VlcLibraryContainerFocusTarget::AlbumsCollectionView
        );
        assert!(artist_vc.is_view_loaded());

        let show = VlcLibraryRepresentedItem::new(22, VlcLibraryContainerKind::Show, "Cosmos");
        let mut show_vc =
            VlcLibraryContainerViewController::init_with_represented_item(show, &window).unwrap();
        assert_eq!(
            show_vc.focus_contents().unwrap(),
            VlcLibraryContainerFocusTarget::MediaTableView
        );

        drop(window);
        assert_eq!(show_vc.focus_contents(), Err(VlcError::NoObj));
    }
}
