//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryAddToPlaylistMenuController.m`
//! (with declarations from `VLCLibraryAddToPlaylistMenuController.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryAddToPlaylistMenuController.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Serhii Bykov <esphynox@gmail.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (as distributed in MediaStrike)
//!
//! Implements the macOS library "Add to Playlist" submenu controller:
//! - Creates the `"Add to Playlist"` parent menu item with system symbol `"text.badge.plus"`.
//! - Dynamically rebuilds the submenu on `menu_needs_update` so newly created playlists appear
//!   without cache invalidation.
//! - Filters out read-only playlists and sorts writable playlists case-insensitively.
//! - Resolves selected media items (preferring `represented_media_items`, otherwise flattening
//!   `represented_items`) and dispatches `"New Playlist..."` or `"addToSelectedPlaylist"` actions.

use std::cmp::Ordering;

use crate::prelude::*;

/// Upstream localized string constants (`_NS(...)`) and UI symbol identifiers.
pub const TITLE_ADD_TO_PLAYLIST: &str = "Add to Playlist";
pub const TITLE_NEW_PLAYLIST: &str = "New Playlist...";
pub const SYMBOL_ADD_TO_PLAYLIST: &str = "text.badge.plus";

/// Mirror of `enum vlc_ml_playlist_type_t` (`<vlc_media_library.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlPlaylistType {
    #[default]
    All = 0,
    Manual = 1,
    Podcast = 2,
}

/// Mirror of `VLCMediaLibraryMediaItem` for pure-Rust menu controller dispatch.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub mrl: String,
    pub duration: VlcTick,
}

impl MediaLibraryMediaItem {
    pub fn new(library_id: i64, title: impl Into<String>, mrl: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            mrl: mrl.into(),
            duration: VLC_TICK_INVALID,
        }
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

/// Mirror of `VLCMediaLibraryPlaylist`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryPlaylist {
    pub library_id: i64,
    pub display_string: String,
    pub read_only: bool,
    pub playlist_type: VlcMlPlaylistType,
    pub media_items: Vec<MediaLibraryMediaItem>,
}

impl MediaLibraryPlaylist {
    pub fn new(library_id: i64, display_string: impl Into<String>, read_only: bool) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            read_only,
            playlist_type: VlcMlPlaylistType::Manual,
            media_items: Vec::new(),
        }
    }

    /// Appends media items to this playlist, mirroring `-[VLCMediaLibraryPlaylist appendMediaItems:]`.
    /// Read-only playlists reject appends with `VlcError::Unsupported`.
    pub fn append_media_items(&mut self, items: &[MediaLibraryMediaItem]) -> VlcResult<usize> {
        if self.read_only {
            return Err(VlcError::Unsupported(format!(
                "playlist '{}' is read-only",
                self.display_string
            )));
        }
        self.media_items.extend(items.iter().cloned());
        Ok(items.len())
    }
}

/// Mirror of the item referenced by `VLCLibraryRepresentedItem.item`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibraryAbstractItem {
    pub library_id: i64,
    pub display_string: String,
    pub media_items: Vec<MediaLibraryMediaItem>,
}

/// Mirror of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibraryRepresentedItem {
    pub item: LibraryAbstractItem,
}

impl LibraryRepresentedItem {
    pub fn from_media_items(
        library_id: i64,
        display_string: impl Into<String>,
        media_items: Vec<MediaLibraryMediaItem>,
    ) -> Self {
        Self {
            item: LibraryAbstractItem {
                library_id,
                display_string: display_string.into(),
                media_items,
            },
        }
    }
}

/// Selector target modeled after Cocoa `NSMenuItem` target/action pairs.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MenuAction {
    None,
    CreateNewPlaylist,
    AddToSelectedPlaylist,
}

/// Pure-Rust representation of `NSMenuItem` for `VLCLibraryAddToPlaylistMenuController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistMenuItem {
    pub is_separator: bool,
    pub title: String,
    pub action: MenuAction,
    pub key_equivalent: String,
    pub system_symbol_name: Option<String>,
    pub has_target: bool,
    pub submenu: Option<PlaylistMenu>,
    pub represented_playlist: Option<MediaLibraryPlaylist>,
}

impl PlaylistMenuItem {
    pub fn new(title: impl Into<String>, action: MenuAction, key_equivalent: impl Into<String>) -> Self {
        Self {
            is_separator: false,
            title: title.into(),
            action,
            key_equivalent: key_equivalent.into(),
            system_symbol_name: None,
            has_target: false,
            submenu: None,
            represented_playlist: None,
        }
    }

    pub fn separator_item() -> Self {
        Self {
            is_separator: true,
            title: String::new(),
            action: MenuAction::None,
            key_equivalent: String::new(),
            system_symbol_name: None,
            has_target: false,
            submenu: None,
            represented_playlist: None,
        }
    }

    pub fn set_submenu(&mut self, submenu: PlaylistMenu) {
        self.submenu = Some(submenu);
    }

    /// Mirrors `-[NSMenuItem vlc_setActionImageWithSystemSymbolName:]`.
    pub fn vlc_set_action_image_with_system_symbol_name(&mut self, symbol_name: impl Into<String>) {
        self.system_symbol_name = Some(symbol_name.into());
    }
}

/// Pure-Rust representation of `NSMenu`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistMenu {
    pub title: String,
    pub delegate_attached: bool,
    pub items: Vec<PlaylistMenuItem>,
}

impl PlaylistMenu {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            delegate_attached: false,
            items: Vec::new(),
        }
    }

    pub fn remove_all_items(&mut self) {
        self.items.clear();
    }

    pub fn add_item(&mut self, item: PlaylistMenuItem) {
        self.items.push(item);
    }
}

/// Abstraction over `VLCMain.sharedInstance.libraryController` and its `libraryModel`.
pub trait LibraryPlaylistBackend {
    /// Mirrors `-[VLCLibraryModel listOfPlaylistsOfType:]`.
    fn list_of_playlists_of_type(&self, playlist_type: VlcMlPlaylistType) -> Vec<MediaLibraryPlaylist>;

    /// Mirrors `-[VLCLibraryController showCreatePlaylistDialogForMediaItems:]`.
    fn show_create_playlist_dialog_for_media_items(
        &mut self,
        media_items: &[MediaLibraryMediaItem],
    ) -> VlcResult<()>;

    /// Mirrors `-[VLCMediaLibraryPlaylist appendMediaItems:]` persisted in the library model.
    fn append_media_items_to_playlist(
        &mut self,
        playlist_id: i64,
        media_items: &[MediaLibraryMediaItem],
    ) -> VlcResult<usize>;
}

/// In-memory default backend implementing `LibraryPlaylistBackend` for standalone use and testing.
#[derive(Debug, Default, Clone)]
pub struct InMemoryLibraryPlaylistBackend {
    pub playlists: Vec<MediaLibraryPlaylist>,
    pub dialog_requests: Vec<Vec<MediaLibraryMediaItem>>,
}

impl InMemoryLibraryPlaylistBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_playlist(&mut self, playlist: MediaLibraryPlaylist) {
        self.playlists.push(playlist);
    }
}

impl LibraryPlaylistBackend for InMemoryLibraryPlaylistBackend {
    fn list_of_playlists_of_type(&self, playlist_type: VlcMlPlaylistType) -> Vec<MediaLibraryPlaylist> {
        match playlist_type {
            VlcMlPlaylistType::All => self.playlists.clone(),
            other => self
                .playlists
                .iter()
                .filter(|p| p.playlist_type == other)
                .cloned()
                .collect(),
        }
    }

    fn show_create_playlist_dialog_for_media_items(
        &mut self,
        media_items: &[MediaLibraryMediaItem],
    ) -> VlcResult<()> {
        if media_items.is_empty() {
            return Err(VlcError::InvalidArg("media_items must not be empty".to_owned()));
        }
        self.dialog_requests.push(media_items.to_vec());
        Ok(())
    }

    fn append_media_items_to_playlist(
        &mut self,
        playlist_id: i64,
        media_items: &[MediaLibraryMediaItem],
    ) -> VlcResult<usize> {
        let Some(playlist) = self
            .playlists
            .iter_mut()
            .find(|p| p.library_id == playlist_id)
        else {
            return Err(VlcError::NotFound(format!("playlist id {playlist_id}")));
        };
        playlist.append_media_items(media_items)
    }
}

/// Case-insensitive comparison matching Cocoa's `-[NSString caseInsensitiveCompare:]`
/// for Unicode/ASCII playlist display names with deterministic tie-breaking.
fn case_insensitive_compare(lhs: &str, rhs: &str) -> Ordering {
    let lhs_lower = lhs.to_lowercase();
    let rhs_lower = rhs.to_lowercase();
    match lhs_lower.cmp(&rhs_lower) {
        Ordering::Equal => lhs.cmp(rhs),
        ord => ord,
    }
}

/// Pure-Rust port of `VLCLibraryAddToPlaylistMenuController`.
#[derive(Debug, Clone)]
pub struct LibraryAddToPlaylistMenuController {
    pub add_to_playlist_menu: PlaylistMenu,
    pub represented_items: Vec<LibraryRepresentedItem>,
    pub represented_media_items: Vec<MediaLibraryMediaItem>,
}

impl Default for LibraryAddToPlaylistMenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryAddToPlaylistMenuController {
    /// Mirrors `-[VLCLibraryAddToPlaylistMenuController init]`.
    pub fn new() -> Self {
        let mut add_to_playlist_menu = PlaylistMenu::new("");
        add_to_playlist_menu.delegate_attached = true;
        Self {
            add_to_playlist_menu,
            represented_items: Vec::new(),
            represented_media_items: Vec::new(),
        }
    }

    /// Mirrors `-[VLCLibraryAddToPlaylistMenuController createAddToPlaylistMenuItem]`.
    pub fn create_add_to_playlist_menu_item(&self) -> PlaylistMenuItem {
        let mut item = PlaylistMenuItem::new(TITLE_ADD_TO_PLAYLIST, MenuAction::None, "");
        item.set_submenu(self.add_to_playlist_menu.clone());
        item.vlc_set_action_image_with_system_symbol_name(SYMBOL_ADD_TO_PLAYLIST);
        item
    }

    /// Mirrors `-[VLCLibraryAddToPlaylistMenuController writablePlaylists]`.
    ///
    /// Queries `VLC_ML_PLAYLIST_TYPE_ALL` from the library model, returns `None` when no
    /// playlists exist, filters out `read_only` playlists, and sorts the remaining ones
    /// using case-insensitive comparison on `display_string`.
    pub fn writable_playlists<B: LibraryPlaylistBackend>(
        &self,
        backend: &B,
    ) -> Option<Vec<MediaLibraryPlaylist>> {
        let all_playlists = backend.list_of_playlists_of_type(VlcMlPlaylistType::All);
        if all_playlists.is_empty() {
            return None;
        }

        let mut writable: Vec<MediaLibraryPlaylist> = all_playlists
            .into_iter()
            .filter(|playlist| !playlist.read_only)
            .collect();

        writable.sort_by(|lhs, rhs| {
            case_insensitive_compare(&lhs.display_string, &rhs.display_string)
        });

        Some(writable)
    }

    /// Mirrors `-[VLCLibraryAddToPlaylistMenuController selectedMediaItems]`.
    ///
    /// Returns `represented_media_items` directly when non-empty; otherwise flattens
    /// `represented_item.item.media_items` across `represented_items`.
    pub fn selected_media_items(&self) -> Vec<MediaLibraryMediaItem> {
        if !self.represented_media_items.is_empty() {
            return self.represented_media_items.clone();
        }

        let mut media_items = Vec::with_capacity(self.represented_items.len());
        for represented_item in &self.represented_items {
            media_items.extend(represented_item.item.media_items.iter().cloned());
        }
        media_items
    }

    /// Mirrors `-[VLCLibraryAddToPlaylistMenuController menuNeedsUpdate:]`.
    ///
    /// Rebuilt on demand so newly created playlists appear without cache invalidation.
    pub fn menu_needs_update<B: LibraryPlaylistBackend>(
        &mut self,
        backend: &B,
    ) {
        self.add_to_playlist_menu.remove_all_items();

        let mut new_playlist_item =
            PlaylistMenuItem::new(TITLE_NEW_PLAYLIST, MenuAction::CreateNewPlaylist, "");
        new_playlist_item.has_target = true;
        self.add_to_playlist_menu.add_item(new_playlist_item);

        let playlists = match self.writable_playlists(backend) {
            Some(list) if !list.is_empty() => list,
            _ => return,
        };

        self.add_to_playlist_menu
            .add_item(PlaylistMenuItem::separator_item());

        for playlist in playlists {
            let mut item = PlaylistMenuItem::new(
                playlist.display_string.clone(),
                MenuAction::AddToSelectedPlaylist,
                "",
            );
            item.has_target = true;
            item.represented_playlist = Some(playlist);
            self.add_to_playlist_menu.add_item(item);
        }
    }

    /// Mirrors `-[VLCLibraryAddToPlaylistMenuController createNewPlaylist:]`.
    pub fn create_new_playlist<B: LibraryPlaylistBackend>(
        &self,
        backend: &mut B,
        _sender: &PlaylistMenuItem,
    ) -> VlcResult<bool> {
        let media_items = self.selected_media_items();
        if media_items.is_empty() {
            return Ok(false);
        }

        backend.show_create_playlist_dialog_for_media_items(&media_items)?;
        Ok(true)
    }

    /// Mirrors `-[VLCLibraryAddToPlaylistMenuController addToSelectedPlaylist:]`.
    pub fn add_to_selected_playlist<B: LibraryPlaylistBackend>(
        &self,
        backend: &mut B,
        sender: &mut PlaylistMenuItem,
    ) -> VlcResult<usize> {
        let Some(playlist) = sender.represented_playlist.as_mut() else {
            return Ok(0);
        };

        let media_items = self.selected_media_items();
        let added = backend.append_media_items_to_playlist(playlist.library_id, &media_items)?;
        let _ = playlist.append_media_items(&media_items);
        Ok(added)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_add_to_playlist_menu_item() {
        let controller = LibraryAddToPlaylistMenuController::new();
        assert!(controller.add_to_playlist_menu.delegate_attached);
        assert_eq!(controller.add_to_playlist_menu.title, "");

        let item = controller.create_add_to_playlist_menu_item();
        assert_eq!(item.title, "Add to Playlist");
        assert_eq!(item.action, MenuAction::None);
        assert_eq!(item.key_equivalent, "");
        assert_eq!(item.system_symbol_name.as_deref(), Some("text.badge.plus"));
        assert!(item.submenu.is_some());
    }

    #[test]
    fn test_writable_playlists_filters_readonly_and_sorts_case_insensitively() {
        let controller = LibraryAddToPlaylistMenuController::new();
        let mut backend = InMemoryLibraryPlaylistBackend::new();

        assert!(controller.writable_playlists(&backend).is_none());

        backend.add_playlist(MediaLibraryPlaylist::new(1, "rock", false));
        backend.add_playlist(MediaLibraryPlaylist::new(2, "Smart Favorites", true));
        backend.add_playlist(MediaLibraryPlaylist::new(3, "ambient", false));
        backend.add_playlist(MediaLibraryPlaylist::new(4, "Jazz", false));

        let writable = controller
            .writable_playlists(&backend)
            .expect("non-empty playlist store should yield Some");
        let names: Vec<&str> = writable.iter().map(|p| p.display_string.as_str()).collect();
        assert_eq!(names, vec!["ambient", "Jazz", "rock"]);
    }

    #[test]
    fn test_selected_media_items_precedence_and_flattening() {
        let mut controller = LibraryAddToPlaylistMenuController::new();
        let m1 = MediaLibraryMediaItem::new(10, "Track 1", "file:///t1.flac")
            .with_duration(vlc_tick_from_sec(180));
        let m2 = MediaLibraryMediaItem::new(11, "Track 2", "file:///t2.flac")
            .with_duration(vlc_tick_from_sec(200));
        let m3 = MediaLibraryMediaItem::new(12, "Direct Track", "file:///t3.flac");

        controller.represented_items = vec![
            LibraryRepresentedItem::from_media_items(100, "Album A", vec![m1.clone()]),
            LibraryRepresentedItem::from_media_items(101, "Album B", vec![m2.clone()]),
        ];

        assert_eq!(controller.selected_media_items(), vec![m1.clone(), m2.clone()]);

        controller.represented_media_items = vec![m3.clone()];
        assert_eq!(controller.selected_media_items(), vec![m3]);
    }

    #[test]
    fn test_menu_needs_update_rebuilds_on_demand() {
        let mut controller = LibraryAddToPlaylistMenuController::new();
        let mut backend = InMemoryLibraryPlaylistBackend::new();

        // Only a read-only playlist exists -> menu contains only "New Playlist..."
        backend.add_playlist(MediaLibraryPlaylist::new(1, "Read Only", true));
        controller.menu_needs_update(&backend);
        assert_eq!(controller.add_to_playlist_menu.items.len(), 1);
        assert_eq!(controller.add_to_playlist_menu.items[0].title, "New Playlist...");
        assert_eq!(
            controller.add_to_playlist_menu.items[0].action,
            MenuAction::CreateNewPlaylist
        );
        assert!(controller.add_to_playlist_menu.items[0].has_target);

        // Add writable playlists -> menu rebuilds with separator + sorted items
        backend.add_playlist(MediaLibraryPlaylist::new(2, "Workout", false));
        backend.add_playlist(MediaLibraryPlaylist::new(3, "chill", false));
        controller.menu_needs_update(&backend);

        assert_eq!(controller.add_to_playlist_menu.items.len(), 4);
        assert_eq!(controller.add_to_playlist_menu.items[0].title, "New Playlist...");
        assert!(controller.add_to_playlist_menu.items[1].is_separator);
        assert_eq!(controller.add_to_playlist_menu.items[2].title, "chill");
        assert_eq!(
            controller.add_to_playlist_menu.items[2].action,
            MenuAction::AddToSelectedPlaylist
        );
        assert_eq!(controller.add_to_playlist_menu.items[3].title, "Workout");
    }

    #[test]
    fn test_create_new_and_add_to_selected_playlist_actions() {
        let mut controller = LibraryAddToPlaylistMenuController::new();
        let mut backend = InMemoryLibraryPlaylistBackend::new();
        backend.add_playlist(MediaLibraryPlaylist::new(42, "Roadtrip", false));
        controller.menu_needs_update(&backend);

        let new_item = controller.add_to_playlist_menu.items[0].clone();
        // Empty selection does not open create playlist dialog.
        assert!(!controller.create_new_playlist(&mut backend, &new_item).unwrap());
        assert!(backend.dialog_requests.is_empty());

        let m1 = MediaLibraryMediaItem::new(7, "Song A", "file:///a.mp3");
        controller.represented_media_items = vec![m1.clone()];

        assert!(controller.create_new_playlist(&mut backend, &new_item).unwrap());
        assert_eq!(backend.dialog_requests.len(), 1);
        assert_eq!(backend.dialog_requests[0], vec![m1.clone()]);

        // Item without represented playlist returns 0 without error.
        let mut unrelated = PlaylistMenuItem::new("Other", MenuAction::None, "");
        assert_eq!(
            controller
                .add_to_selected_playlist(&mut backend, &mut unrelated)
                .unwrap(),
            0
        );

        // Valid playlist menu item appends selected media items.
        let mut playlist_item = controller.add_to_playlist_menu.items[2].clone();
        let added = controller
            .add_to_selected_playlist(&mut backend, &mut playlist_item)
            .unwrap();
        assert_eq!(added, 1);
        assert_eq!(backend.playlists[0].media_items, vec![m1]);
    }
}
