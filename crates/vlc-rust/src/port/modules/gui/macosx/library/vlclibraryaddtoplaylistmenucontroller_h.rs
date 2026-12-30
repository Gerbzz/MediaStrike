//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryAddToPlaylistMenuController.h`
//! from `videolan/vlc`.
//!
//! Upstream file: `modules/gui/macosx/library/VLCLibraryAddToPlaylistMenuController.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Author: Serhii Bykov <esphynox@gmail.com>
//! Upstream license: GPL-2.0-or-later (ported within `vlc-rust` under project
//! LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use std::cmp::Ordering;

use crate::prelude::*;

/// Default title of the top-level menu item returned by
/// [`VLCLibraryAddToPlaylistMenuController::create_add_to_playlist_menu_item`].
pub const ADD_TO_PLAYLIST_MENU_TITLE: &str = "Add to Playlist";

/// SF Symbol name attached to the "Add to Playlist" menu item on macOS.
pub const ADD_TO_PLAYLIST_SYMBOL_NAME: &str = "text.badge.plus";

/// Title of the menu action that prompts for creating a new playlist.
pub const NEW_PLAYLIST_MENU_TITLE: &str = "New Playlist...";

/// Pure-Rust representation of forward-declared `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCMediaLibraryMediaItem {
    /// Unique media-library item identifier (`libraryID`).
    pub library_id: i64,
    /// Display title of the media item.
    pub title: String,
    /// Optional media resource locator.
    pub mrl: Option<String>,
    /// Playback duration in VLC ticks (`VLC_TICK_INVALID` if unknown).
    pub duration: VlcTick,
    /// Associated VLC metadata key/value fields.
    pub meta: VlcMeta,
}

impl Default for VLCMediaLibraryMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            title: String::new(),
            mrl: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl VLCMediaLibraryMediaItem {
    /// Creates a new media-library item with the given ID and title.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            mrl: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Builder helper to set the item's MRL.
    pub fn with_mrl(mut self, mrl: impl Into<String>) -> Self {
        self.mrl = Some(mrl.into());
        self
    }

    /// Builder helper to set the item's duration in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

/// Pure-Rust representation of forward-declared `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VLCLibraryRepresentedItem {
    /// Optional identifier or label describing the represented library node.
    pub label: String,
    /// Media items resolved from the represented library item.
    pub media_items: Vec<VLCMediaLibraryMediaItem>,
}

impl VLCLibraryRepresentedItem {
    /// Creates a represented item wrapping a list of media items.
    pub fn new(label: impl Into<String>, media_items: Vec<VLCMediaLibraryMediaItem>) -> Self {
        Self {
            label: label.into(),
            media_items,
        }
    }
}

/// Target media-library playlist descriptor used when populating the menu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaylistDescriptor {
    /// Unique playlist identifier in the media library.
    pub library_id: i64,
    /// Display name of the playlist.
    pub display_string: String,
    /// Whether the playlist is read-only (filtered out of "Add to Playlist").
    pub read_only: bool,
}

impl PlaylistDescriptor {
    /// Creates a new playlist descriptor.
    pub fn new(library_id: i64, display_string: impl Into<String>, read_only: bool) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            read_only,
        }
    }
}

/// Action semantics associated with a generated [`NSMenuItem`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistMenuAction {
    /// Opens the attached submenu (used by the top-level item).
    OpenSubmenu,
    /// Triggers creation of a new playlist from the current selection.
    CreateNewPlaylist,
    /// Appends the current selection to the specified writable playlist ID.
    AddToSelectedPlaylist { playlist_id: i64 },
}

/// Pure-Rust model of Cocoa `NSMenuItem` for the playlist menu contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NSMenuItem {
    /// Visible title of the menu item.
    pub title: String,
    /// Keyboard equivalent string (empty string by default in Cocoa).
    pub key_equivalent: String,
    /// Optional SF Symbol icon name (`vlc_setActionImageWithSystemSymbolName:`).
    pub system_symbol_name: Option<String>,
    /// True when this entry represents `NSMenuItem.separatorItem`.
    pub is_separator: bool,
    /// Action dispatched when the menu item is triggered.
    pub action: Option<PlaylistMenuAction>,
    /// Optional submenu attached via `setSubmenu:`.
    pub submenu: Option<NSMenu>,
    /// Optional represented playlist object ID.
    pub represented_playlist_id: Option<i64>,
}

impl Default for NSMenuItem {
    fn default() -> Self {
        Self {
            title: String::new(),
            key_equivalent: String::new(),
            system_symbol_name: None,
            is_separator: false,
            action: None,
            submenu: None,
            represented_playlist_id: None,
        }
    }
}

impl NSMenuItem {
    /// Constructs a regular menu item with title, optional action, and key equivalent.
    pub fn new(
        title: impl Into<String>,
        action: Option<PlaylistMenuAction>,
        key_equivalent: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            key_equivalent: key_equivalent.into(),
            system_symbol_name: None,
            is_separator: false,
            action,
            submenu: None,
            represented_playlist_id: None,
        }
    }

    /// Constructs a menu separator item (`NSMenuItem.separatorItem`).
    pub fn separator() -> Self {
        Self {
            is_separator: true,
            ..Self::default()
        }
    }

    /// Attaches a submenu to this menu item (`setSubmenu:`).
    pub fn set_submenu(&mut self, submenu: NSMenu) {
        self.submenu = Some(submenu);
    }

    /// Sets the SF Symbol image name (`vlc_setActionImageWithSystemSymbolName:`).
    pub fn set_action_image_symbol(&mut self, symbol_name: impl Into<String>) {
        self.system_symbol_name = Some(symbol_name.into());
    }
}

/// Pure-Rust model of Cocoa `NSMenu`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NSMenu {
    /// Menu title.
    pub title: String,
    /// Ordered list of items currently in the menu.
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

    /// Appends a menu item (`addItem:`).
    pub fn add_item(&mut self, item: NSMenuItem) {
        self.items.push(item);
    }

    /// Removes all menu items (`removeAllItems`).
    pub fn remove_all_items(&mut self) {
        self.items.clear();
    }

    /// Returns the number of items in the menu.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the menu has no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Trait capturing the public Objective-C `@interface` contract of
/// `VLCLibraryAddToPlaylistMenuController`.
pub trait LibraryAddToPlaylistMenuControlling {
    /// Readonly accessor for `@property (readonly) NSMenu *addToPlaylistMenu`.
    fn add_to_playlist_menu(&self) -> &NSMenu;

    /// Getter for `@property (copy, nullable) NSArray<VLCLibraryRepresentedItem *> *representedItems`.
    fn represented_items(&self) -> Option<&[VLCLibraryRepresentedItem]>;

    /// Setter for `@property (copy, nullable) NSArray<VLCLibraryRepresentedItem *> *representedItems`.
    fn set_represented_items(&mut self, items: Option<Vec<VLCLibraryRepresentedItem>>);

    /// Getter for `@property (copy, nullable) NSArray<VLCMediaLibraryMediaItem *> *representedMediaItems`.
    fn represented_media_items(&self) -> Option<&[VLCMediaLibraryMediaItem]>;

    /// Setter for `@property (copy, nullable) NSArray<VLCMediaLibraryMediaItem *> *representedMediaItems`.
    fn set_represented_media_items(&mut self, items: Option<Vec<VLCMediaLibraryMediaItem>>);

    /// Port of `- (NSMenuItem *)createAddToPlaylistMenuItem`.
    fn create_add_to_playlist_menu_item(&self) -> NSMenuItem;
}

/// Pure-Rust port of `@interface VLCLibraryAddToPlaylistMenuController : NSObject`.
///
/// Manages the "Add to Playlist" submenu and tracks the selected represented
/// library items or explicit media items to be added to a playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryAddToPlaylistMenuController {
    add_to_playlist_menu: NSMenu,
    represented_items: Option<Vec<VLCLibraryRepresentedItem>>,
    represented_media_items: Option<Vec<VLCMediaLibraryMediaItem>>,
}

impl Default for VLCLibraryAddToPlaylistMenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryAddToPlaylistMenuController {
    /// Initializes a new controller with an empty `addToPlaylistMenu` and `nil`
    /// item selections.
    pub fn new() -> Self {
        Self {
            add_to_playlist_menu: NSMenu::new(""),
            represented_items: None,
            represented_media_items: None,
        }
    }

    /// Readonly accessor for `addToPlaylistMenu`.
    pub fn add_to_playlist_menu(&self) -> &NSMenu {
        &self.add_to_playlist_menu
    }

    /// Mutable accessor for updating `addToPlaylistMenu` items.
    pub fn add_to_playlist_menu_mut(&mut self) -> &mut NSMenu {
        &mut self.add_to_playlist_menu
    }

    /// Returns the copied nullable `representedItems` slice, if set.
    pub fn represented_items(&self) -> Option<&[VLCLibraryRepresentedItem]> {
        self.represented_items.as_deref()
    }

    /// Sets `representedItems`, preserving Objective-C `(copy, nullable)` semantics.
    pub fn set_represented_items(&mut self, items: Option<Vec<VLCLibraryRepresentedItem>>) {
        self.represented_items = items;
    }

    /// Returns the copied nullable `representedMediaItems` slice, if set.
    pub fn represented_media_items(&self) -> Option<&[VLCMediaLibraryMediaItem]> {
        self.represented_media_items.as_deref()
    }

    /// Sets `representedMediaItems`, preserving Objective-C `(copy, nullable)` semantics.
    pub fn set_represented_media_items(&mut self, items: Option<Vec<VLCMediaLibraryMediaItem>>) {
        self.represented_media_items = items;
    }

    /// Port of `- (NSMenuItem *)createAddToPlaylistMenuItem`.
    ///
    /// Builds a menu item titled `"Add to Playlist"` with the `"text.badge.plus"`
    /// action symbol and attaches a snapshot of `addToPlaylistMenu` as its submenu.
    pub fn create_add_to_playlist_menu_item(&self) -> NSMenuItem {
        let mut item = NSMenuItem::new(
            ADD_TO_PLAYLIST_MENU_TITLE,
            Some(PlaylistMenuAction::OpenSubmenu),
            "",
        );
        item.set_submenu(self.add_to_playlist_menu.clone());
        item.set_action_image_symbol(ADD_TO_PLAYLIST_SYMBOL_NAME);
        item
    }

    /// Resolves the effective media items represented by this controller.
    ///
    /// Non-empty `representedMediaItems` takes precedence; otherwise media items
    /// are flattened from `representedItems` in order.
    pub fn selected_media_items(&self) -> Vec<VLCMediaLibraryMediaItem> {
        if let Some(media_items) = self
            .represented_media_items
            .as_deref()
            .filter(|items| !items.is_empty())
        {
            return media_items.to_vec();
        }

        let Some(represented_items) = &self.represented_items else {
            return Vec::new();
        };

        let capacity: usize = represented_items.iter().map(|r| r.media_items.len()).sum();
        let mut resolved = Vec::with_capacity(capacity);
        for represented in represented_items {
            resolved.extend(represented.media_items.iter().cloned());
        }
        resolved
    }

    /// Validates that at least one media item is selected for playlist operations.
    pub fn validate_selection(&self) -> VlcResult<Vec<VLCMediaLibraryMediaItem>> {
        let selected = self.selected_media_items();
        if selected.is_empty() {
            return Err(VlcError::NotFound(
                "no represented media items selected".to_string(),
            ));
        }
        Ok(selected)
    }

    /// Rebuilds `addToPlaylistMenu` on demand from the available playlists,
    /// keeping only writable playlists sorted case-insensitively by display name.
    pub fn rebuild_menu(&mut self, all_playlists: &[PlaylistDescriptor]) {
        self.add_to_playlist_menu.remove_all_items();

        let new_playlist_item = NSMenuItem::new(
            NEW_PLAYLIST_MENU_TITLE,
            Some(PlaylistMenuAction::CreateNewPlaylist),
            "",
        );
        self.add_to_playlist_menu.add_item(new_playlist_item);

        let mut writable: Vec<&PlaylistDescriptor> =
            all_playlists.iter().filter(|p| !p.read_only).collect();
        if writable.is_empty() {
            return;
        }

        writable.sort_by(|lhs, rhs| compare_case_insensitive(&lhs.display_string, &rhs.display_string));

        self.add_to_playlist_menu.add_item(NSMenuItem::separator());

        for playlist in writable {
            let mut item = NSMenuItem::new(
                playlist.display_string.clone(),
                Some(PlaylistMenuAction::AddToSelectedPlaylist {
                    playlist_id: playlist.library_id,
                }),
                "",
            );
            item.represented_playlist_id = Some(playlist.library_id);
            self.add_to_playlist_menu.add_item(item);
        }
    }
}

impl LibraryAddToPlaylistMenuControlling for VLCLibraryAddToPlaylistMenuController {
    fn add_to_playlist_menu(&self) -> &NSMenu {
        self.add_to_playlist_menu()
    }

    fn represented_items(&self) -> Option<&[VLCLibraryRepresentedItem]> {
        self.represented_items()
    }

    fn set_represented_items(&mut self, items: Option<Vec<VLCLibraryRepresentedItem>>) {
        self.set_represented_items(items);
    }

    fn represented_media_items(&self) -> Option<&[VLCMediaLibraryMediaItem]> {
        self.represented_media_items()
    }

    fn set_represented_media_items(&mut self, items: Option<Vec<VLCMediaLibraryMediaItem>>) {
        self.set_represented_media_items(items);
    }

    fn create_add_to_playlist_menu_item(&self) -> NSMenuItem {
        self.create_add_to_playlist_menu_item()
    }
}

fn compare_case_insensitive(lhs: &str, rhs: &str) -> Ordering {
    lhs.to_lowercase()
        .cmp(&rhs.to_lowercase())
        .then_with(|| lhs.cmp(rhs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_and_create_menu_item() {
        let controller = VLCLibraryAddToPlaylistMenuController::new();
        assert!(controller.add_to_playlist_menu().is_empty());
        assert!(controller.represented_items().is_none());
        assert!(controller.represented_media_items().is_none());

        let item = controller.create_add_to_playlist_menu_item();
        assert_eq!(item.title, ADD_TO_PLAYLIST_MENU_TITLE);
        assert_eq!(item.key_equivalent, "");
        assert_eq!(
            item.system_symbol_name.as_deref(),
            Some(ADD_TO_PLAYLIST_SYMBOL_NAME)
        );
        assert_eq!(item.action, Some(PlaylistMenuAction::OpenSubmenu));
        assert_eq!(item.submenu.as_ref(), Some(controller.add_to_playlist_menu()));
    }

    #[test]
    fn selection_precedence_prefers_non_empty_media_items() {
        let mut controller = VLCLibraryAddToPlaylistMenuController::new();
        assert_eq!(
            controller.validate_selection(),
            Err(VlcError::NotFound(
                "no represented media items selected".to_string()
            ))
        );

        let item_a = VLCMediaLibraryMediaItem::new(1, "Track A")
            .with_mrl("file:///a.mp3")
            .with_duration(vlc_tick_from_sec(120));
        let item_b = VLCMediaLibraryMediaItem::new(2, "Track B");

        controller.set_represented_items(Some(vec![VLCLibraryRepresentedItem::new(
            "Album",
            vec![item_a.clone()],
        )]));
        assert_eq!(controller.selected_media_items(), vec![item_a]);

        controller.set_represented_media_items(Some(vec![item_b.clone()]));
        assert_eq!(controller.selected_media_items(), vec![item_b.clone()]);
        assert_eq!(controller.validate_selection(), Ok(vec![item_b]));

        // Empty explicit media-items slice falls back to represented_items.
        controller.set_represented_media_items(Some(Vec::new()));
        assert_eq!(controller.selected_media_items().len(), 1);
    }

    #[test]
    fn rebuild_menu_filters_read_only_and_sorts_case_insensitively() {
        let mut controller = VLCLibraryAddToPlaylistMenuController::new();
        let playlists = vec![
            PlaylistDescriptor::new(10, "zeta", false),
            PlaylistDescriptor::new(11, "System Smart", true),
            PlaylistDescriptor::new(12, "Alpha", false),
            PlaylistDescriptor::new(13, "beta", false),
        ];

        controller.rebuild_menu(&playlists);

        let items = &controller.add_to_playlist_menu().items;
        assert_eq!(items.len(), 5);
        assert_eq!(items[0].title, NEW_PLAYLIST_MENU_TITLE);
        assert_eq!(items[0].action, Some(PlaylistMenuAction::CreateNewPlaylist));
        assert!(items[1].is_separator);
        assert_eq!(items[2].title, "Alpha");
        assert_eq!(items[2].represented_playlist_id, Some(12));
        assert_eq!(items[3].title, "beta");
        assert_eq!(items[3].represented_playlist_id, Some(13));
        assert_eq!(items[4].title, "zeta");
        assert_eq!(items[4].represented_playlist_id, Some(10));

        // When only read-only playlists exist, no separator is added.
        controller.rebuild_menu(&[PlaylistDescriptor::new(11, "System Smart", true)]);
        assert_eq!(controller.add_to_playlist_menu().len(), 1);
    }
}
