//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryMenuController.m`
//! (with public interface declarations from `VLCLibraryMenuController.h`).
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later / LGPL-2.1-or-later upstream provenance).

use crate::prelude::*;
use std::collections::HashSet;

/// User-defaults key for bookmarked folder locations (`VLCLibraryBookmarkedLocationsKey`).
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY: &str = "VLCLibraryBookmarkedLocations";
/// Notification name posted when bookmarked locations change (`VLCLibraryBookmarkedLocationsChanged`).
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED: &str = "VLCLibraryBookmarkedLocationsChanged";

/// Library segment types corresponding to `VLCLibrarySegmentType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcLibrarySegmentType {
    #[default]
    Unknown,
    Home,
    Video,
    Shows,
    Music,
    Browse,
    Streams,
    Playlists,
    Favorites,
    History,
    Groups,
    Other(u32),
}

/// Parent container group type corresponding to `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Playlist,
    Album,
    Artist,
    Show,
    Genre,
    Folder,
    Other(u32),
}

/// Media type corresponding to `vlc_ml_media_type_t` (`VLC_ML_MEDIA_TYPE_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Audio,
    Video,
    Other(u32),
}

/// Input item type corresponding to `input_item_type_e` (`ITEM_TYPE_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcInputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Log severity emitted by `msg_Info` / `msg_Warn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcLogLevel {
    Info,
    Warn,
}

/// Structured log message recorded by library menu actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLogRecord {
    pub level: VlcLogLevel,
    pub message: String,
}

/// Selector/action identifiers for menu items in `VLCLibraryMenuController`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcMenuAction {
    None,
    Play,
    AppendToPlayQueue,
    AddMedia,
    RevealInFinder,
    MoveToTrash,
    MarkUnplayed,
    ShowInformation,
    ToggleBookmark,
    AddToMediaLibrary,
    ToggleFavorite,
    AddFavorite,
    RemoveFavorite,
    AddToPlaylist,
    RemoveFromPlaylist,
    RenamePlaylist,
}

/// Stable identifier for each menu item slot in `_libraryMenu`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcMenuItemId {
    Play,
    Append,
    AddToPlaylist,
    RenamePlaylist,
    Favorite,
    Bookmark,
    AddToLibrary,
    Reveal,
    RemoveFromPlaylist,
    Delete,
    MarkUnplayed,
    Information,
    Separator,
    AddMedia,
}

/// State of a single `NSMenuItem` in `_libraryMenu`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMenuItemState {
    pub id: VlcMenuItemId,
    pub is_separator: bool,
    pub title: String,
    pub action: VlcMenuAction,
    pub system_symbol_name: Option<String>,
    pub hidden: bool,
}

impl VlcMenuItemState {
    fn new(
        id: VlcMenuItemId,
        title: &str,
        action: VlcMenuAction,
        symbol: &str,
    ) -> Self {
        Self {
            id,
            is_separator: false,
            title: title.to_string(),
            action,
            system_symbol_name: Some(symbol.to_string()),
            hidden: false,
        }
    }

    fn separator() -> Self {
        Self {
            id: VlcMenuItemId::Separator,
            is_separator: true,
            title: String::new(),
            action: VlcMenuAction::None,
            system_symbol_name: None,
            hidden: false,
        }
    }
}

/// Media library item payload modeled after `VLCMediaLibraryMediaItem`,
/// `VLCMediaLibraryPlaylist`, and generic `VLCMediaLibraryItemProtocol` items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcMediaLibraryItemKind {
    MediaItem {
        library_id: i64,
        media_type: VlcMlMediaType,
        last_played_date: i64,
        favorited: bool,
        file_backed: bool,
        media_item_count: usize,
    },
    Playlist {
        library_id: i64,
        mrl: String,
        number_of_media: usize,
        read_only: bool,
        favorited: bool,
        file_backed: bool,
    },
    Group {
        library_id: i64,
        favorited: bool,
        file_backed: bool,
        media_item_count: usize,
    },
}

impl VlcMediaLibraryItemKind {
    pub fn library_id(&self) -> i64 {
        match self {
            Self::MediaItem { library_id, .. }
            | Self::Playlist { library_id, .. }
            | Self::Group { library_id, .. } => *library_id,
        }
    }

    pub fn is_playlist(&self) -> bool {
        matches!(self, Self::Playlist { .. })
    }

    pub fn is_media_item(&self) -> bool {
        matches!(self, Self::MediaItem { .. })
    }

    pub fn favorited(&self) -> bool {
        match self {
            Self::MediaItem { favorited, .. }
            | Self::Playlist { favorited, .. }
            | Self::Group { favorited, .. } => *favorited,
        }
    }

    pub fn set_favorited(&mut self, value: bool) {
        match self {
            Self::MediaItem { favorited, .. }
            | Self::Playlist { favorited, .. }
            | Self::Group { favorited, .. } => *favorited = value,
        }
    }

    pub fn is_file_backed(&self) -> bool {
        match self {
            Self::MediaItem { file_backed, .. }
            | Self::Playlist { file_backed, .. }
            | Self::Group { file_backed, .. } => *file_backed,
        }
    }

    pub fn media_item_count(&self) -> usize {
        match self {
            Self::MediaItem { media_item_count, .. } => *media_item_count,
            Self::Playlist { number_of_media, .. } => *number_of_media,
            Self::Group { media_item_count, .. } => *media_item_count,
        }
    }
}

/// Represented media library item corresponding to `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItemKind,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub parent_playlist_id: Option<i64>,
    pub position_in_parent: Option<usize>,
}

/// Input item summary corresponding to `VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItemInfo {
    pub id: u64,
    pub mrl: String,
    pub input_type: VlcInputItemType,
    pub is_stream: bool,
}

/// Recent media entry used to determine played status outside the History segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRecentMediaSummary {
    pub library_id: i64,
    pub last_played_date: i64,
}

/// Context queried by `VLCLibraryMenuController::update_menu_items`.
pub trait VlcLibraryContextProvider {
    fn library_segment_type(&self) -> VlcLibrarySegmentType;
    fn recent_video_media(&self) -> &[VlcRecentMediaSummary];
    fn recent_audio_media(&self) -> &[VlcRecentMediaSummary];
}

/// Lazy state for `VLCInformationWindowController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInformationWindowState {
    pub visible: bool,
    pub represented_items: Vec<VlcLibraryRepresentedItem>,
    pub represented_input_items: Vec<VlcInputItemInfo>,
}

/// Host callbacks invoked by `VLCLibraryMenuController` actions.
pub trait VlcLibraryActionHost {
    fn play_represented_item(&mut self, item: &VlcLibraryRepresentedItem) -> VlcResult<()>;
    fn queue_represented_item(&mut self, item: &VlcLibraryRepresentedItem) -> VlcResult<()>;
    fn add_input_item_to_play_queue(
        &mut self,
        input_item: &VlcInputItemInfo,
        position: i32,
        start_playback: bool,
    ) -> VlcResult<()>;
    fn remove_media_items_from_playlist(
        &mut self,
        playlist_id: i64,
        positions: &[usize],
    ) -> VlcResult<()>;
    fn show_rename_playlist_dialog(&mut self, playlist_id: i64) -> VlcResult<()>;
    fn add_folder_with_file_url(&mut self, folder_url: &str) -> VlcResult<()>;
    fn reveal_represented_item_in_finder(
        &mut self,
        item: &VlcLibraryRepresentedItem,
    ) -> VlcResult<()>;
    fn reveal_input_item_in_finder(&mut self, input_item: &VlcInputItemInfo) -> VlcResult<()>;
    fn move_represented_item_to_trash(&mut self, item: &VlcLibraryRepresentedItem) -> VlcResult<()>;
    fn move_input_item_to_trash(&mut self, input_item: &VlcInputItemInfo) -> VlcResult<()>;
    fn set_represented_item_favorite(
        &mut self,
        item: &mut VlcLibraryRepresentedItem,
        favorite: bool,
    ) -> VlcResult<()>;
    fn mark_media_item_unplayed(
        &mut self,
        item: &mut VlcLibraryRepresentedItem,
    ) -> VlcResult<()>;
    fn toggle_bookmark_for_mrl(&mut self, mrl: &str) -> VlcResult<bool>;
    fn log(&mut self, level: VlcLogLevel, message: String);
}

/// Recorded operation for the default in-memory `VlcLibraryMemoryHost`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcRecordedAction {
    PlayItem(i64),
    QueueItem(i64),
    AddInputItem { id: u64, position: i32, start_playback: bool },
    RemoveFromPlaylist { playlist_id: i64, positions: Vec<usize> },
    RenamePlaylistDialog(i64),
    AddFolderUrl(String),
    RevealItemInFinder(i64),
    RevealInputInFinder(u64),
    TrashItem(i64),
    TrashInput(u64),
    SetFavorite { library_id: i64, favorite: bool },
    MarkUnplayed(i64),
    BookmarkedLocationsChanged(String),
}

/// Self-contained in-memory implementation of both `VlcLibraryContextProvider` and
/// `VlcLibraryActionHost` useful for headless integrations and deterministic tests.
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryMemoryHost {
    pub segment_type: VlcLibrarySegmentType,
    pub recent_video: Vec<VlcRecentMediaSummary>,
    pub recent_audio: Vec<VlcRecentMediaSummary>,
    pub bookmarked_locations: Vec<String>,
    pub invalid_folder_urls: HashSet<String>,
    pub recorded_actions: Vec<VlcRecordedAction>,
    pub logs: Vec<VlcLogRecord>,
}

impl VlcLibraryContextProvider for VlcLibraryMemoryHost {
    fn library_segment_type(&self) -> VlcLibrarySegmentType {
        self.segment_type
    }

    fn recent_video_media(&self) -> &[VlcRecentMediaSummary] {
        &self.recent_video
    }

    fn recent_audio_media(&self) -> &[VlcRecentMediaSummary] {
        &self.recent_audio
    }
}

impl VlcLibraryActionHost for VlcLibraryMemoryHost {
    fn play_represented_item(&mut self, item: &VlcLibraryRepresentedItem) -> VlcResult<()> {
        self.recorded_actions.push(VlcRecordedAction::PlayItem(item.item.library_id()));
        Ok(())
    }

    fn queue_represented_item(&mut self, item: &VlcLibraryRepresentedItem) -> VlcResult<()> {
        self.recorded_actions.push(VlcRecordedAction::QueueItem(item.item.library_id()));
        Ok(())
    }

    fn add_input_item_to_play_queue(
        &mut self,
        input_item: &VlcInputItemInfo,
        position: i32,
        start_playback: bool,
    ) -> VlcResult<()> {
        self.recorded_actions.push(VlcRecordedAction::AddInputItem {
            id: input_item.id,
            position,
            start_playback,
        });
        Ok(())
    }

    fn remove_media_items_from_playlist(
        &mut self,
        playlist_id: i64,
        positions: &[usize],
    ) -> VlcResult<()> {
        self.recorded_actions.push(VlcRecordedAction::RemoveFromPlaylist {
            playlist_id,
            positions: positions.to_vec(),
        });
        Ok(())
    }

    fn show_rename_playlist_dialog(&mut self, playlist_id: i64) -> VlcResult<()> {
        self.recorded_actions
            .push(VlcRecordedAction::RenamePlaylistDialog(playlist_id));
        Ok(())
    }

    fn add_folder_with_file_url(&mut self, folder_url: &str) -> VlcResult<()> {
        if self.invalid_folder_urls.contains(folder_url) {
            return Err(VlcError::Generic(format!("cannot add folder: {folder_url}")));
        }
        self.recorded_actions
            .push(VlcRecordedAction::AddFolderUrl(folder_url.to_string()));
        Ok(())
    }

    fn reveal_represented_item_in_finder(
        &mut self,
        item: &VlcLibraryRepresentedItem,
    ) -> VlcResult<()> {
        self.recorded_actions
            .push(VlcRecordedAction::RevealItemInFinder(item.item.library_id()));
        Ok(())
    }

    fn reveal_input_item_in_finder(&mut self, input_item: &VlcInputItemInfo) -> VlcResult<()> {
        self.recorded_actions
            .push(VlcRecordedAction::RevealInputInFinder(input_item.id));
        Ok(())
    }

    fn move_represented_item_to_trash(&mut self, item: &VlcLibraryRepresentedItem) -> VlcResult<()> {
        self.recorded_actions
            .push(VlcRecordedAction::TrashItem(item.item.library_id()));
        Ok(())
    }

    fn move_input_item_to_trash(&mut self, input_item: &VlcInputItemInfo) -> VlcResult<()> {
        self.recorded_actions
            .push(VlcRecordedAction::TrashInput(input_item.id));
        Ok(())
    }

    fn set_represented_item_favorite(
        &mut self,
        item: &mut VlcLibraryRepresentedItem,
        favorite: bool,
    ) -> VlcResult<()> {
        item.item.set_favorited(favorite);
        self.recorded_actions.push(VlcRecordedAction::SetFavorite {
            library_id: item.item.library_id(),
            favorite,
        });
        Ok(())
    }

    fn mark_media_item_unplayed(
        &mut self,
        item: &mut VlcLibraryRepresentedItem,
    ) -> VlcResult<()> {
        if let VlcMediaLibraryItemKind::MediaItem { last_played_date, .. } = &mut item.item {
            *last_played_date = 0;
        }
        self.recorded_actions
            .push(VlcRecordedAction::MarkUnplayed(item.item.library_id()));
        Ok(())
    }

    fn toggle_bookmark_for_mrl(&mut self, mrl: &str) -> VlcResult<bool> {
        let added = if let Some(pos) = self.bookmarked_locations.iter().position(|x| x == mrl) {
            self.bookmarked_locations.remove(pos);
            false
        } else {
            self.bookmarked_locations.push(mrl.to_string());
            true
        };
        self.recorded_actions
            .push(VlcRecordedAction::BookmarkedLocationsChanged(mrl.to_string()));
        Ok(added)
    }

    fn log(&mut self, level: VlcLogLevel, message: String) {
        self.logs.push(VlcLogRecord { level, message });
    }
}

/// Pure-Rust controller matching `VLCLibraryMenuController`.
#[derive(Debug, Clone)]
pub struct VlcLibraryMenuController {
    library_menu: Vec<VlcMenuItemState>,
    represented_items: Vec<VlcLibraryRepresentedItem>,
    represented_input_items: Vec<VlcInputItemInfo>,
    add_to_playlist_represented_items: Vec<VlcLibraryRepresentedItem>,
    information_window_controller: Option<VlcInformationWindowState>,

    media_item_requiring_menu_items: HashSet<VlcMenuItemId>,
    played_media_item_requiring_menu_items: HashSet<VlcMenuItemId>,
    input_item_requiring_menu_items: HashSet<VlcMenuItemId>,
    local_input_item_requiring_menu_items: HashSet<VlcMenuItemId>,
    folder_input_item_requiring_menu_items: HashSet<VlcMenuItemId>,
}

impl Default for VlcLibraryMenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryMenuController {
    /// Constructs a new controller and initializes `_libraryMenu` and item groups.
    pub fn new() -> Self {
        let mut controller = Self {
            library_menu: Vec::new(),
            represented_items: Vec::new(),
            represented_input_items: Vec::new(),
            add_to_playlist_represented_items: Vec::new(),
            information_window_controller: None,
            media_item_requiring_menu_items: HashSet::new(),
            played_media_item_requiring_menu_items: HashSet::new(),
            input_item_requiring_menu_items: HashSet::new(),
            local_input_item_requiring_menu_items: HashSet::new(),
            folder_input_item_requiring_menu_items: HashSet::new(),
        };
        controller.create_library_menu();
        controller
    }

    fn create_library_menu(&mut self) {
        let play_item = VlcMenuItemState::new(
            VlcMenuItemId::Play,
            "Play",
            VlcMenuAction::Play,
            "play.fill",
        );
        let append_item = VlcMenuItemState::new(
            VlcMenuItemId::Append,
            "Append to Play Queue",
            VlcMenuAction::AppendToPlayQueue,
            "text.line.last.and.arrowtriangle.forward",
        );
        let add_item = VlcMenuItemState::new(
            VlcMenuItemId::AddMedia,
            "Add Media Folder...",
            VlcMenuAction::AddMedia,
            "folder.badge.plus",
        );
        let reveal_item = VlcMenuItemState::new(
            VlcMenuItemId::Reveal,
            "Reveal in Finder",
            VlcMenuAction::RevealInFinder,
            "folder",
        );
        let delete_item = VlcMenuItemState::new(
            VlcMenuItemId::Delete,
            "Move to Trash",
            VlcMenuAction::MoveToTrash,
            "trash",
        );
        let mark_unplayed_item = VlcMenuItemState::new(
            VlcMenuItemId::MarkUnplayed,
            "Mark as Unplayed",
            VlcMenuAction::MarkUnplayed,
            "eye.slash",
        );
        let information_item = VlcMenuItemState::new(
            VlcMenuItemId::Information,
            "Information...",
            VlcMenuAction::ShowInformation,
            "info.circle",
        );
        let bookmark_item = VlcMenuItemState::new(
            VlcMenuItemId::Bookmark,
            "Toggle Bookmark",
            VlcMenuAction::ToggleBookmark,
            "bookmark",
        );
        let add_to_library_item = VlcMenuItemState::new(
            VlcMenuItemId::AddToLibrary,
            "Add to Media Library",
            VlcMenuAction::AddToMediaLibrary,
            "plus.rectangle.on.folder",
        );
        let favorite_item = VlcMenuItemState::new(
            VlcMenuItemId::Favorite,
            "Toggle Favorite",
            VlcMenuAction::ToggleFavorite,
            "heart",
        );
        let add_to_playlist_item = VlcMenuItemState::new(
            VlcMenuItemId::AddToPlaylist,
            "Add to Playlist",
            VlcMenuAction::AddToPlaylist,
            "text.badge.plus",
        );
        let remove_from_playlist_item = VlcMenuItemState::new(
            VlcMenuItemId::RemoveFromPlaylist,
            "Remove from Playlist",
            VlcMenuAction::RemoveFromPlaylist,
            "minus.circle",
        );
        let rename_playlist_item = VlcMenuItemState::new(
            VlcMenuItemId::RenamePlaylist,
            "Rename playlist",
            VlcMenuAction::RenamePlaylist,
            "pencil",
        );

        self.library_menu = vec![
            play_item,
            append_item,
            add_to_playlist_item,
            rename_playlist_item,
            favorite_item,
            bookmark_item,
            add_to_library_item,
            reveal_item,
            remove_from_playlist_item,
            delete_item,
            mark_unplayed_item,
            information_item,
            VlcMenuItemState::separator(),
            add_item,
        ];

        self.media_item_requiring_menu_items = [
            VlcMenuItemId::Play,
            VlcMenuItemId::Append,
            VlcMenuItemId::AddToPlaylist,
            VlcMenuItemId::Favorite,
            VlcMenuItemId::Reveal,
            VlcMenuItemId::Delete,
            VlcMenuItemId::Information,
        ]
        .into_iter()
        .collect();

        self.played_media_item_requiring_menu_items =
            [VlcMenuItemId::MarkUnplayed].into_iter().collect();

        self.input_item_requiring_menu_items =
            [VlcMenuItemId::Play, VlcMenuItemId::Append].into_iter().collect();

        self.local_input_item_requiring_menu_items =
            [VlcMenuItemId::Reveal, VlcMenuItemId::Delete].into_iter().collect();

        self.folder_input_item_requiring_menu_items =
            [VlcMenuItemId::Bookmark, VlcMenuItemId::AddToLibrary]
                .into_iter()
                .collect();
    }

    pub fn library_menu(&self) -> &[VlcMenuItemState] {
        &self.library_menu
    }

    pub fn menu_item(&self, id: VlcMenuItemId) -> Option<&VlcMenuItemState> {
        self.library_menu.iter().find(|item| item.id == id)
    }

    fn menu_item_mut(&mut self, id: VlcMenuItemId) -> Option<&mut VlcMenuItemState> {
        self.library_menu.iter_mut().find(|item| item.id == id)
    }

    pub fn represented_items(&self) -> &[VlcLibraryRepresentedItem] {
        &self.represented_items
    }

    pub fn represented_input_items(&self) -> &[VlcInputItemInfo] {
        &self.represented_input_items
    }

    pub fn add_to_playlist_represented_items(&self) -> &[VlcLibraryRepresentedItem] {
        &self.add_to_playlist_represented_items
    }

    pub fn information_window_state(&self) -> Option<&VlcInformationWindowState> {
        self.information_window_controller.as_ref()
    }

    fn set_menu_items_hidden(&mut self, group: &HashSet<VlcMenuItemId>, hidden: bool) {
        for item in &mut self.library_menu {
            if group.contains(&item.id) {
                item.hidden = hidden;
            }
        }
    }

    fn set_item_hidden(&mut self, id: VlcMenuItemId, hidden: bool) {
        if let Some(item) = self.menu_item_mut(id) {
            item.hidden = hidden;
        }
    }

    /// Mirrors `-representedItemHasInformationTarget:`.
    pub fn represented_item_has_information_target(
        &self,
        represented_item: &VlcLibraryRepresentedItem,
    ) -> bool {
        match &represented_item.item {
            VlcMediaLibraryItemKind::Playlist { number_of_media, .. } => *number_of_media > 0,
            other => other.media_item_count() > 0,
        }
    }

    /// Mirrors `-representedItemsCanBeRevealedInFinder`.
    pub fn represented_items_can_be_revealed_in_finder(&self) -> bool {
        for represented_item in &self.represented_items {
            if let VlcMediaLibraryItemKind::Playlist { mrl, .. } = &represented_item.item {
                if mrl.is_empty() {
                    return false;
                }
            }
        }
        !self.represented_items.is_empty()
    }

    /// Mirrors `-setRepresentedItems:`.
    pub fn set_represented_items(
        &mut self,
        items: Vec<VlcLibraryRepresentedItem>,
        context: &dyn VlcLibraryContextProvider,
    ) {
        self.represented_items = items.clone();
        self.represented_input_items.clear();
        self.add_to_playlist_represented_items = items;
        self.update_menu_items(context);
    }

    /// Mirrors `-setRepresentedInputItems:`.
    pub fn set_represented_input_items(
        &mut self,
        input_items: Vec<VlcInputItemInfo>,
        context: &dyn VlcLibraryContextProvider,
    ) {
        self.represented_input_items = input_items;
        self.represented_items.clear();
        self.add_to_playlist_represented_items.clear();
        self.update_menu_items(context);
    }

    /// Mirrors `-updateMenuItems`.
    pub fn update_menu_items(&mut self, context: &dyn VlcLibraryContextProvider) {
        let segment_type = context.library_segment_type();
        let is_favorites_segment = segment_type == VlcLibrarySegmentType::Favorites;

        self.set_item_hidden(VlcMenuItemId::RemoveFromPlaylist, true);
        self.set_item_hidden(VlcMenuItemId::RenamePlaylist, true);
        let played_group = self.played_media_item_requiring_menu_items.clone();
        self.set_menu_items_hidden(&played_group, true);

        let input_group = self.input_item_requiring_menu_items.clone();
        let local_input_group = self.local_input_item_requiring_menu_items.clone();
        let folder_input_group = self.folder_input_item_requiring_menu_items.clone();
        let media_group = self.media_item_requiring_menu_items.clone();

        // No represented items (right-click on empty space) - media actions are disabled.
        if self.represented_items.is_empty() && self.represented_input_items.is_empty() {
            self.set_menu_items_hidden(&input_group, true);
            self.set_menu_items_hidden(&local_input_group, true);
            self.set_menu_items_hidden(&folder_input_group, true);
            self.set_menu_items_hidden(&media_group, false);
            self.set_item_hidden(VlcMenuItemId::Reveal, false);
            self.set_item_hidden(VlcMenuItemId::Favorite, is_favorites_segment);
            return;
        }

        if !self.represented_items.is_empty() {
            self.set_menu_items_hidden(&input_group, true);
            self.set_menu_items_hidden(&local_input_group, true);
            self.set_menu_items_hidden(&folder_input_group, true);
            self.set_menu_items_hidden(&media_group, false);

            let reveal_allowed = self.represented_items_can_be_revealed_in_finder();
            self.set_item_hidden(VlcMenuItemId::Reveal, !reveal_allowed);

            let all_in_playlist = self.represented_items.iter().all(|item| {
                item.parent_type == VlcMediaLibraryParentGroupType::Playlist
                    && item.item.is_media_item()
                    && item.parent_playlist_id.is_some()
                    && item.position_in_parent.is_some()
            });
            self.set_item_hidden(VlcMenuItemId::RemoveFromPlaylist, !all_in_playlist);

            if self.represented_items.len() == 1 {
                if let VlcMediaLibraryItemKind::Playlist { read_only, .. } =
                    &self.represented_items[0].item
                {
                    self.set_item_hidden(VlcMenuItemId::RenamePlaylist, *read_only);
                }
            }

            let is_history_segment = segment_type == VlcLibrarySegmentType::History;
            let recent_videos = if is_history_segment {
                &[][..]
            } else {
                context.recent_video_media()
            };
            let recent_audio = if is_history_segment {
                &[][..]
            } else {
                context.recent_audio_media()
            };

            let mut can_mark_unplayed = true;
            let mut all_audio = true;
            let mut all_video = true;

            for rep_item in &self.represented_items {
                let VlcMediaLibraryItemKind::MediaItem {
                    library_id,
                    media_type,
                    last_played_date,
                    ..
                } = &rep_item.item
                else {
                    can_mark_unplayed = false;
                    break;
                };

                let played = if is_history_segment {
                    *last_played_date > 0
                } else {
                    recent_videos
                        .iter()
                        .chain(recent_audio.iter())
                        .any(|recent| {
                            recent.library_id == *library_id && recent.last_played_date > 0
                        })
                };

                if !played {
                    can_mark_unplayed = false;
                    break;
                }

                all_audio &= *media_type == VlcMlMediaType::Audio;
                all_video &= *media_type == VlcMlMediaType::Video;
            }

            if let Some(mark_item) = self.menu_item_mut(VlcMenuItemId::MarkUnplayed) {
                mark_item.title = if all_audio {
                    "Mark as Unheard".to_string()
                } else if all_video {
                    "Mark as Unseen".to_string()
                } else {
                    "Mark as Unplayed".to_string()
                };
            }
            self.set_menu_items_hidden(&played_group, !can_mark_unplayed);

            let any_unfavorited = self
                .represented_items
                .iter()
                .any(|rep_item| !rep_item.item.favorited());
            if let Some(fav_item) = self.menu_item_mut(VlcMenuItemId::Favorite) {
                fav_item.title = if any_unfavorited {
                    "Add to Favorites".to_string()
                } else {
                    "Remove from Favorites".to_string()
                };
                fav_item.action = if any_unfavorited {
                    VlcMenuAction::AddFavorite
                } else {
                    VlcMenuAction::RemoveFavorite
                };
                fav_item.system_symbol_name = Some(if any_unfavorited {
                    "heart".to_string()
                } else {
                    "heart.slash".to_string()
                });
                fav_item.hidden = is_favorites_segment;
            }

            let mut has_file_backed = false;
            let mut has_non_file_backed = false;
            for rep_item in &self.represented_items {
                if rep_item.item.is_file_backed() {
                    has_file_backed = true;
                } else {
                    has_non_file_backed = true;
                }
                if has_file_backed && has_non_file_backed {
                    break;
                }
            }

            if let Some(delete_item) = self.menu_item_mut(VlcMenuItemId::Delete) {
                delete_item.title = if has_file_backed && has_non_file_backed {
                    "Move to Trash / Delete from Library".to_string()
                } else if has_file_backed {
                    "Move to Trash".to_string()
                } else {
                    "Delete from Library".to_string()
                };
            }
        } else if !self.represented_input_items.is_empty() {
            self.set_menu_items_hidden(&media_group, true);
            self.set_item_hidden(VlcMenuItemId::RemoveFromPlaylist, true);
            self.set_menu_items_hidden(&input_group, false);
            self.set_item_hidden(VlcMenuItemId::Favorite, true);

            let any_stream = self.represented_input_items.iter().any(|item| item.is_stream);
            let bookmarkable = self.represented_input_items.len() == 1
                && self.represented_input_items[0].input_type == VlcInputItemType::Directory;

            self.set_menu_items_hidden(&local_input_group, any_stream);
            self.set_menu_items_hidden(&folder_input_group, !bookmarkable);
        }
    }

    /// Mirrors `-validateMenuItem:`.
    pub fn validate_menu_item(&self, id: VlcMenuItemId) -> bool {
        let Some(menu_item) = self.menu_item(id) else {
            return false;
        };

        // Add media action is always available; every other action needs a represented item.
        if menu_item.action == VlcMenuAction::AddMedia {
            return true;
        }

        if self.represented_items.is_empty() && self.represented_input_items.is_empty() {
            return false;
        }

        if id == VlcMenuItemId::Information {
            return self
                .represented_items
                .iter()
                .any(|item| self.represented_item_has_information_target(item));
        }

        if id == VlcMenuItemId::Reveal && !self.represented_items.is_empty() {
            return self.represented_items_can_be_revealed_in_finder();
        }

        true
    }

    /// Mirrors `-addInputItemToPlayQueue:playImmediately:`.
    pub fn add_input_item_to_play_queue(
        &self,
        input_item: &VlcInputItemInfo,
        play_immediately: bool,
        host: &mut dyn VlcLibraryActionHost,
    ) -> VlcResult<()> {
        host.add_input_item_to_play_queue(input_item, -1, play_immediately)
    }

    /// Mirrors `-play:`.
    pub fn play(&self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        if let Some((first, rest)) = self.represented_items.split_first() {
            host.play_represented_item(first)?;
            for item in rest {
                host.queue_represented_item(item)?;
            }
        } else if let Some((first, rest)) = self.represented_input_items.split_first() {
            self.add_input_item_to_play_queue(first, true, host)?;
            for input_item in rest {
                self.add_input_item_to_play_queue(input_item, false, host)?;
            }
        }
        Ok(())
    }

    /// Mirrors `-appendToPlayQueue:`.
    pub fn append_to_play_queue(&self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        if !self.represented_items.is_empty() {
            for item in &self.represented_items {
                host.queue_represented_item(item)?;
            }
        } else if !self.represented_input_items.is_empty() {
            for input_item in &self.represented_input_items {
                self.add_input_item_to_play_queue(input_item, false, host)?;
            }
        }
        Ok(())
    }

    /// Mirrors `-removeFromPlaylist:`.
    pub fn remove_from_playlist(&self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        let Some(first) = self.represented_items.first() else {
            return Ok(());
        };
        if first.parent_type != VlcMediaLibraryParentGroupType::Playlist {
            return Ok(());
        }
        let Some(playlist_id) = first.parent_playlist_id else {
            return Ok(());
        };

        let positions: Vec<usize> = self
            .represented_items
            .iter()
            .filter_map(|item| item.position_in_parent)
            .collect();

        host.remove_media_items_from_playlist(playlist_id, &positions)
    }

    /// Mirrors `-renamePlaylist:`.
    pub fn rename_playlist(&self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        if self.represented_items.len() != 1 {
            return Ok(());
        }
        if let VlcMediaLibraryItemKind::Playlist { library_id, .. } =
            &self.represented_items[0].item
        {
            host.show_rename_playlist_dialog(*library_id)?;
        }
        Ok(())
    }

    /// Mirrors `-addMedia:` after `NSOpenPanel` folder selection.
    pub fn add_media(
        &self,
        selected_folder_urls: &[String],
        host: &mut dyn VlcLibraryActionHost,
    ) -> VlcResult<()> {
        for url in selected_folder_urls {
            host.add_folder_with_file_url(url)?;
        }
        Ok(())
    }

    /// Mirrors `-revealInFinder:`.
    pub fn reveal_in_finder(&self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        if let Some(first) = self.represented_items.first() {
            host.reveal_represented_item_in_finder(first)?;
        } else if let Some(first) = self.represented_input_items.first() {
            host.reveal_input_item_in_finder(first)?;
        }
        Ok(())
    }

    /// Mirrors `-moveToTrash:`.
    pub fn move_to_trash(&self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        if !self.represented_items.is_empty() {
            for item in &self.represented_items {
                host.move_represented_item_to_trash(item)?;
            }
        } else if !self.represented_input_items.is_empty() {
            for input_item in &self.represented_input_items {
                host.move_input_item_to_trash(input_item)?;
            }
        }
        Ok(())
    }

    /// Mirrors `-showInformation:`.
    pub fn show_information(&mut self) {
        let info_window = self
            .information_window_controller
            .get_or_insert_with(VlcInformationWindowState::default);

        if !self.represented_items.is_empty() {
            info_window.represented_items = self.represented_items.clone();
        } else if !self.represented_input_items.is_empty() {
            info_window.represented_input_items = self.represented_input_items.clone();
        }

        info_window.visible = !info_window.visible;
    }

    /// Mirrors `-addFavorite:`.
    pub fn add_favorite(&mut self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        self.set_items_favorite(true, host)
    }

    /// Mirrors `-removeFavorite:`.
    pub fn remove_favorite(&mut self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        self.set_items_favorite(false, host)
    }

    /// Mirrors `-setItemsFavorite:`.
    pub fn set_items_favorite(
        &mut self,
        favorite: bool,
        host: &mut dyn VlcLibraryActionHost,
    ) -> VlcResult<()> {
        for item in &mut self.represented_items {
            host.set_represented_item_favorite(item, favorite)?;
        }
        Ok(())
    }

    /// Mirrors `-addToMediaLibrary:`.
    pub fn add_to_media_library(&self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        if self.represented_input_items.is_empty() {
            return Ok(());
        }

        for input_item in &self.represented_input_items {
            if input_item.input_type != VlcInputItemType::Directory {
                continue;
            }

            if !is_valid_url_string(&input_item.mrl) {
                host.log(
                    VlcLogLevel::Warn,
                    format!("Invalid URL for folder: {}", input_item.mrl),
                );
                continue;
            }

            match host.add_folder_with_file_url(&input_item.mrl) {
                Ok(()) => host.log(
                    VlcLogLevel::Info,
                    format!("Added folder to media library: {}", input_item.mrl),
                ),
                Err(err) => host.log(
                    VlcLogLevel::Warn,
                    format!(
                        "Failed to add folder to media library: {} ({err})",
                        input_item.mrl
                    ),
                ),
            }
        }
        Ok(())
    }

    /// Mirrors `-toggleBookmark:`.
    pub fn toggle_bookmark(&self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        if self.represented_input_items.len() != 1
            || self.represented_input_items[0].input_type != VlcInputItemType::Directory
        {
            return Ok(());
        }

        let mrl = &self.represented_input_items[0].mrl;
        let _ = host.toggle_bookmark_for_mrl(mrl)?;
        Ok(())
    }

    /// Mirrors `-markUnplayed:`.
    pub fn mark_unplayed(&mut self, host: &mut dyn VlcLibraryActionHost) -> VlcResult<()> {
        for item in &mut self.represented_items {
            if item.item.is_media_item() {
                host.mark_media_item_unplayed(item)?;
            }
        }
        Ok(())
    }
}

/// Validates RFC-3986-style URL strings (matching `[NSURL URLWithString:] != nil`
/// rejection of empty strings, whitespace, or missing schemes).
fn is_valid_url_string(s: &str) -> bool {
    if s.is_empty() || s.chars().any(char::is_whitespace) {
        return false;
    }
    if let Some((scheme, rest)) = s.split_once("://") {
        !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
            && !rest.is_empty()
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media_rep(
        id: i64,
        media_type: VlcMlMediaType,
        last_played_date: i64,
        favorited: bool,
        file_backed: bool,
    ) -> VlcLibraryRepresentedItem {
        VlcLibraryRepresentedItem {
            item: VlcMediaLibraryItemKind::MediaItem {
                library_id: id,
                media_type,
                last_played_date,
                favorited,
                file_backed,
                media_item_count: 1,
            },
            parent_type: VlcMediaLibraryParentGroupType::Unknown,
            parent_playlist_id: None,
            position_in_parent: None,
        }
    }

    #[test]
    fn empty_selection_disables_non_add_media_and_updates_visibility() {
        let mut ctrl = VlcLibraryMenuController::new();
        let mut host = VlcLibraryMemoryHost {
            segment_type: VlcLibrarySegmentType::Favorites,
            ..Default::default()
        };
        ctrl.update_menu_items(&host);

        assert!(ctrl.validate_menu_item(VlcMenuItemId::AddMedia));
        assert!(!ctrl.validate_menu_item(VlcMenuItemId::Play));
        assert!(!ctrl.validate_menu_item(VlcMenuItemId::Information));
        assert!(ctrl.menu_item(VlcMenuItemId::Favorite).unwrap().hidden);
        assert!(!ctrl.menu_item(VlcMenuItemId::Reveal).unwrap().hidden);
        assert!(ctrl.menu_item(VlcMenuItemId::Bookmark).unwrap().hidden);

        host.segment_type = VlcLibrarySegmentType::Video;
        ctrl.update_menu_items(&host);
        assert!(!ctrl.menu_item(VlcMenuItemId::Favorite).unwrap().hidden);
    }

    #[test]
    fn media_items_update_mark_unplayed_favorites_delete_and_playlist_items() {
        let mut ctrl = VlcLibraryMenuController::new();
        let host = VlcLibraryMemoryHost {
            segment_type: VlcLibrarySegmentType::History,
            ..Default::default()
        };

        let mut item1 = media_rep(10, VlcMlMediaType::Audio, 123, false, true);
        item1.parent_type = VlcMediaLibraryParentGroupType::Playlist;
        item1.parent_playlist_id = Some(99);
        item1.position_in_parent = Some(2);

        let mut item2 = media_rep(11, VlcMlMediaType::Audio, 456, true, false);
        item2.parent_type = VlcMediaLibraryParentGroupType::Playlist;
        item2.parent_playlist_id = Some(99);
        item2.position_in_parent = Some(5);

        ctrl.set_represented_items(vec![item1, item2], &host);

        let mark = ctrl.menu_item(VlcMenuItemId::MarkUnplayed).unwrap();
        assert!(!mark.hidden);
        assert_eq!(mark.title, "Mark as Unheard");

        let fav = ctrl.menu_item(VlcMenuItemId::Favorite).unwrap();
        assert_eq!(fav.title, "Add to Favorites");
        assert_eq!(fav.action, VlcMenuAction::AddFavorite);
        assert_eq!(fav.system_symbol_name.as_deref(), Some("heart"));

        let del = ctrl.menu_item(VlcMenuItemId::Delete).unwrap();
        assert_eq!(del.title, "Move to Trash / Delete from Library");

        let rm_pl = ctrl.menu_item(VlcMenuItemId::RemoveFromPlaylist).unwrap();
        assert!(!rm_pl.hidden);
    }

    #[test]
    fn playlist_validation_and_actions_behave_as_upstream() {
        let mut ctrl = VlcLibraryMenuController::new();
        let mut host = VlcLibraryMemoryHost::default();

        let empty_playlist = VlcLibraryRepresentedItem {
            item: VlcMediaLibraryItemKind::Playlist {
                library_id: 5,
                mrl: String::new(),
                number_of_media: 0,
                read_only: false,
                favorited: false,
                file_backed: false,
            },
            parent_type: VlcMediaLibraryParentGroupType::Unknown,
            parent_playlist_id: None,
            position_in_parent: None,
        };
        ctrl.set_represented_items(vec![empty_playlist], &host);

        assert!(!ctrl.validate_menu_item(VlcMenuItemId::Information));
        assert!(!ctrl.validate_menu_item(VlcMenuItemId::Reveal));
        assert!(ctrl.menu_item(VlcMenuItemId::Reveal).unwrap().hidden);
        assert!(!ctrl.menu_item(VlcMenuItemId::RenamePlaylist).unwrap().hidden);

        ctrl.rename_playlist(&mut host).unwrap();
        ctrl.show_information();
        assert!(ctrl.information_window_state().unwrap().visible);
        assert_eq!(
            host.recorded_actions,
            vec![VlcRecordedAction::RenamePlaylistDialog(5)]
        );
    }

    #[test]
    fn input_items_folder_bookmarks_and_library_ingest() {
        let mut ctrl = VlcLibraryMenuController::new();
        let mut host = VlcLibraryMemoryHost::default();
        host.invalid_folder_urls
            .insert("file:///bad/folder".to_string());

        let folder = VlcInputItemInfo {
            id: 1,
            mrl: "file:///Users/test/Music".to_string(),
            input_type: VlcInputItemType::Directory,
            is_stream: false,
        };

        ctrl.set_represented_input_items(vec![folder.clone()], &host);
        assert!(!ctrl.menu_item(VlcMenuItemId::Bookmark).unwrap().hidden);
        assert!(!ctrl.menu_item(VlcMenuItemId::AddToLibrary).unwrap().hidden);
        assert!(!ctrl.menu_item(VlcMenuItemId::Reveal).unwrap().hidden);
        assert!(ctrl.menu_item(VlcMenuItemId::Favorite).unwrap().hidden);

        ctrl.toggle_bookmark(&mut host).unwrap();
        assert_eq!(host.bookmarked_locations, vec!["file:///Users/test/Music"]);
        ctrl.toggle_bookmark(&mut host).unwrap();
        assert!(host.bookmarked_locations.is_empty());

        ctrl.set_represented_input_items(
            vec![
                folder,
                VlcInputItemInfo {
                    id: 2,
                    mrl: "not a url".to_string(),
                    input_type: VlcInputItemType::Directory,
                    is_stream: false,
                },
                VlcInputItemInfo {
                    id: 3,
                    mrl: "file:///bad/folder".to_string(),
                    input_type: VlcInputItemType::Directory,
                    is_stream: false,
                },
            ],
            &host,
        );
        assert!(ctrl.menu_item(VlcMenuItemId::Bookmark).unwrap().hidden);

        ctrl.add_to_media_library(&mut host).unwrap();
        assert_eq!(host.logs.len(), 3);
        assert_eq!(host.logs[0].level, VlcLogLevel::Info);
        assert_eq!(host.logs[1].level, VlcLogLevel::Warn);
        assert_eq!(host.logs[2].level, VlcLogLevel::Warn);
    }

    #[test]
    fn play_and_remove_from_playlist_actions() {
        let mut ctrl = VlcLibraryMenuController::new();
        let mut host = VlcLibraryMemoryHost::default();

        let mut i1 = media_rep(101, VlcMlMediaType::Video, 10, false, true);
        i1.parent_type = VlcMediaLibraryParentGroupType::Playlist;
        i1.parent_playlist_id = Some(42);
        i1.position_in_parent = Some(0);

        let mut i2 = media_rep(102, VlcMlMediaType::Video, 20, false, true);
        i2.parent_type = VlcMediaLibraryParentGroupType::Playlist;
        i2.parent_playlist_id = Some(42);
        i2.position_in_parent = Some(3);

        ctrl.set_represented_items(vec![i1, i2], &host);
        ctrl.play(&mut host).unwrap();
        ctrl.remove_from_playlist(&mut host).unwrap();

        assert_eq!(
            host.recorded_actions,
            vec![
                VlcRecordedAction::PlayItem(101),
                VlcRecordedAction::QueueItem(102),
                VlcRecordedAction::RemoveFromPlaylist {
                    playlist_id: 42,
                    positions: vec![0, 3],
                },
            ]
        );
    }
}
