//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/playqueue/VLCPlayQueueMenuController.m`
//! (with companion interface types from `VLCPlayQueueMenuController.h`).
//!
//! Original copyright (C) 2002-2019 VLC authors and VideoLAN.
//! Upstream license: GPL-2.0-or-later (VLC project provenance:
//! LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::BTreeSet;

use crate::prelude::*;

/// Notification name equivalent to `NSTableViewSelectionDidChangeNotification`.
pub const NS_TABLE_VIEW_SELECTION_DID_CHANGE_NOTIFICATION: &str =
    "NSTableViewSelectionDidChangeNotification";

/// Sentinel equivalent to AppKit `NSTableView.selectedRow == -1`.
pub const NO_SELECTED_ROW: isize = -1;

/// Context menu target (`VLCPlayQueueContextMenuTarget`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayQueueContextMenuTarget {
    /// Context menu opened on a queue row (`VLCPlayQueueContextMenuTargetRow`).
    #[default]
    Row,
    /// Context menu opened on the empty table background (`VLCPlayQueueContextMenuTargetBackground`).
    Background,
}

/// Identifies each menu item owned by `VlcPlayQueueMenuController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayQueueMenuItemId {
    Play,
    Remove,
    RevealInFinder,
    Information,
    AddToPlaylist,
    AddFilesToPlayQueue,
    ClearPlayQueue,
    CreatePlaylistFromQueue,
    SortPlayQueue,
    Separator,
}

/// Selector/action bound to a menu item.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayQueueMenuAction {
    Play,
    Remove,
    RevealInFinder,
    ShowInformationPanel,
    AddToPlaylist,
    AddFilesToPlayQueue,
    ClearPlayQueue,
    CreatePlaylistFromQueue,
}

/// Sort menu entry inside the `Sort Play Queue` submenu.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayQueueSortingMenuItem {
    pub title: String,
    pub sort_key: String,
}

/// Submenu state owned by `VLCPlayQueueSortingMenuController`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayQueueSortingMenuController {
    pub play_queue_sorting_menu: Vec<PlayQueueSortingMenuItem>,
}

impl VlcPlayQueueSortingMenuController {
    pub fn new() -> Self {
        Self {
            play_queue_sorting_menu: vec![
                PlayQueueSortingMenuItem {
                    title: "Title".to_string(),
                    sort_key: "title".to_string(),
                },
                PlayQueueSortingMenuItem {
                    title: "Duration".to_string(),
                    sort_key: "duration".to_string(),
                },
            ],
        }
    }
}

/// Menu item representation mirroring `NSMenuItem` + `NSMenuItem+VLCAdditions`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayQueueMenuItem {
    pub id: PlayQueueMenuItemId,
    pub title: String,
    pub action: Option<PlayQueueMenuAction>,
    pub key_equivalent: String,
    pub system_symbol_name: Option<String>,
    pub enabled: bool,
    pub hidden: bool,
    pub is_separator: bool,
    pub submenu: Option<Vec<PlayQueueSortingMenuItem>>,
}

impl PlayQueueMenuItem {
    pub fn new(
        id: PlayQueueMenuItemId,
        title: impl Into<String>,
        action: Option<PlayQueueMenuAction>,
    ) -> Self {
        Self {
            id,
            title: title.into(),
            action,
            key_equivalent: String::new(),
            system_symbol_name: None,
            enabled: true,
            hidden: false,
            is_separator: false,
            submenu: None,
        }
    }

    pub fn separator() -> Self {
        Self {
            id: PlayQueueMenuItemId::Separator,
            title: String::new(),
            action: None,
            key_equivalent: String::new(),
            system_symbol_name: None,
            enabled: false,
            hidden: false,
            is_separator: true,
            submenu: None,
        }
    }

    pub fn vlc_set_action_image_with_system_symbol_name(&mut self, symbol_name: impl Into<String>) {
        self.system_symbol_name = Some(symbol_name.into());
    }
}

/// Lightweight menu container mirroring `NSMenu`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlayQueueMenu {
    pub item_array: Vec<PlayQueueMenuItemId>,
}

/// Representation of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
}

/// Representation of `VLCInputItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputItem {
    pub uri: String,
    pub name: String,
    pub is_stream: bool,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl Default for VlcInputItem {
    fn default() -> Self {
        Self {
            uri: String::new(),
            name: String::new(),
            is_stream: false,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Representation of `VLCPlayQueueItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayQueueItem {
    pub input_item: VlcInputItem,
    pub media_library_item: Option<VlcMediaLibraryMediaItem>,
    pub path: Option<String>,
}

/// Representation of `VLCOpenInputMetadata`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcOpenInputMetadata {
    pub mrl: String,
    pub name: Option<String>,
}

/// Representation of `VLCLibraryAddToPlaylistMenuController`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryAddToPlaylistMenuController {
    pub represented_media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLibraryAddToPlaylistMenuController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create_add_to_playlist_menu_item(&self) -> PlayQueueMenuItem {
        PlayQueueMenuItem::new(
            PlayQueueMenuItemId::AddToPlaylist,
            "Add to Playlist",
            Some(PlayQueueMenuAction::AddToPlaylist),
        )
    }
}

/// Representation of `VLCInformationWindowController`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcInformationWindowController {
    pub represented_input_items: Vec<VlcInputItem>,
    pub is_window_visible: bool,
    pub toggle_count: usize,
}

impl VlcInformationWindowController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn toggle_window(&mut self) {
        self.is_window_visible = !self.is_window_visible;
        self.toggle_count += 1;
    }
}

/// Snapshot of an `NSTableView` bound to the menu controller.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayQueueTableView {
    pub id: u64,
    pub number_of_rows: usize,
    pub selected_row_indexes: BTreeSet<usize>,
    pub primary_selected_row: Option<usize>,
}

impl PlayQueueTableView {
    pub fn new(id: u64, number_of_rows: usize) -> Self {
        Self {
            id,
            number_of_rows,
            selected_row_indexes: BTreeSet::new(),
            primary_selected_row: None,
        }
    }

    /// Mirrors `NSTableView.selectedRow` (`-1` when empty).
    pub fn selected_row(&self) -> isize {
        if let Some(row) = self.primary_selected_row {
            if self.selected_row_indexes.contains(&row) {
                return row as isize;
            }
        }
        self.selected_row_indexes
            .iter()
            .next()
            .map(|&idx| idx as isize)
            .unwrap_or(NO_SELECTED_ROW)
    }

    /// Mirrors `NSTableView.numberOfSelectedRows`.
    pub fn number_of_selected_rows(&self) -> usize {
        self.selected_row_indexes.len()
    }

    pub fn set_selected_rows(&mut self, indexes: impl IntoIterator<Item = usize>) {
        self.selected_row_indexes = indexes
            .into_iter()
            .filter(|&idx| idx < self.number_of_rows)
            .collect();
        self.primary_selected_row = self.selected_row_indexes.iter().next().copied();
    }
}

/// Recorded notification registration events for `NSNotificationCenter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NotificationObserverEvent {
    Added { name: String, table_view_id: u64 },
    Removed { name: String, table_view_id: u64 },
}

/// Actions dispatched by `VlcPlayQueueMenuController` to `VLCPlayQueueController`,
/// `VLCLibraryController`, `VLCOpenWindowController`, and `NSWorkspace`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlayQueueControllerCommand {
    PlayItemAtIndex(usize),
    StartPlayQueue,
    RemoveItemsAtIndexes(BTreeSet<usize>),
    RevealInFinder { path: String },
    AddPlayQueueItems {
        files: Vec<VlcOpenInputMetadata>,
        at_position: isize,
        start_playback: bool,
    },
    ClearPlayQueue,
    ShowCreatePlaylistDialog {
        items: Vec<VlcPlayQueueItem>,
    },
}

/// Abstraction over `VLCPlayQueueModel`, `VLCPlayQueueController`, and macOS host services.
pub trait PlayQueueHost {
    fn play_queue_items(&self) -> &[VlcPlayQueueItem];

    fn play_queue_item_at_index(&self, index: usize) -> Option<&VlcPlayQueueItem> {
        self.play_queue_items().get(index)
    }

    fn play_item_at_index(&mut self, index: usize) -> VlcResult<()>;
    fn start_play_queue(&mut self) -> VlcResult<()>;
    fn remove_items_at_indexes(&mut self, indexes: &BTreeSet<usize>) -> VlcResult<()>;
    fn reveal_file_in_finder(&mut self, path: &str) -> VlcResult<()>;
    fn add_play_queue_items(
        &mut self,
        files: Vec<VlcOpenInputMetadata>,
        at_position: isize,
        start_playback: bool,
    ) -> VlcResult<()>;
    fn clear_play_queue(&mut self) -> VlcResult<()>;
    fn show_create_playlist_dialog_for_items(&mut self, items: &[VlcPlayQueueItem]) -> VlcResult<()>;
}

/// Deterministic in-memory `PlayQueueHost` matching upstream play queue semantics.
#[derive(Debug, Clone, Default)]
pub struct InMemoryPlayQueueHost {
    pub items: Vec<VlcPlayQueueItem>,
    pub commands: Vec<PlayQueueControllerCommand>,
}

impl InMemoryPlayQueueHost {
    pub fn new(items: Vec<VlcPlayQueueItem>) -> Self {
        Self {
            items,
            commands: Vec::new(),
        }
    }
}

impl PlayQueueHost for InMemoryPlayQueueHost {
    fn play_queue_items(&self) -> &[VlcPlayQueueItem] {
        &self.items
    }

    fn play_item_at_index(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "play queue index {index} out of bounds (len={})",
                self.items.len()
            )));
        }
        self.commands
            .push(PlayQueueControllerCommand::PlayItemAtIndex(index));
        Ok(())
    }

    fn start_play_queue(&mut self) -> VlcResult<()> {
        self.commands
            .push(PlayQueueControllerCommand::StartPlayQueue);
        Ok(())
    }

    fn remove_items_at_indexes(&mut self, indexes: &BTreeSet<usize>) -> VlcResult<()> {
        self.commands
            .push(PlayQueueControllerCommand::RemoveItemsAtIndexes(
                indexes.clone(),
            ));
        let mut idx = 0usize;
        self.items.retain(|_| {
            let keep = !indexes.contains(&idx);
            idx += 1;
            keep
        });
        Ok(())
    }

    fn reveal_file_in_finder(&mut self, path: &str) -> VlcResult<()> {
        self.commands
            .push(PlayQueueControllerCommand::RevealInFinder {
                path: path.to_string(),
            });
        Ok(())
    }

    fn add_play_queue_items(
        &mut self,
        files: Vec<VlcOpenInputMetadata>,
        at_position: isize,
        start_playback: bool,
    ) -> VlcResult<()> {
        self.commands
            .push(PlayQueueControllerCommand::AddPlayQueueItems {
                files: files.clone(),
                at_position,
                start_playback,
            });
        let insert_at = if at_position < 0 {
            self.items.len()
        } else {
            (at_position as usize).min(self.items.len())
        };
        let new_items: Vec<VlcPlayQueueItem> = files
            .into_iter()
            .map(|f| VlcPlayQueueItem {
                input_item: VlcInputItem {
                    uri: f.mrl.clone(),
                    name: f.name.unwrap_or_else(|| f.mrl.clone()),
                    is_stream: false,
                    duration: VLC_TICK_INVALID,
                    meta: VlcMeta::new(),
                },
                media_library_item: None,
                path: Some(f.mrl),
            })
            .collect();
        self.items.splice(insert_at..insert_at, new_items);
        Ok(())
    }

    fn clear_play_queue(&mut self) -> VlcResult<()> {
        self.commands
            .push(PlayQueueControllerCommand::ClearPlayQueue);
        self.items.clear();
        Ok(())
    }

    fn show_create_playlist_dialog_for_items(&mut self, items: &[VlcPlayQueueItem]) -> VlcResult<()> {
        self.commands
            .push(PlayQueueControllerCommand::ShowCreatePlaylistDialog {
                items: items.to_vec(),
            });
        Ok(())
    }
}

/// Pure-Rust controller matching `VLCPlayQueueMenuController`.
#[derive(Debug, Clone)]
pub struct VlcPlayQueueMenuController {
    pub play_queue_table_view: Option<PlayQueueTableView>,
    pub play_queue_menu: PlayQueueMenu,

    pub play_queue_sorting_menu_controller: VlcPlayQueueSortingMenuController,
    pub add_to_playlist_menu_controller: VlcLibraryAddToPlaylistMenuController,
    pub information_window_controller: Option<VlcInformationWindowController>,

    pub play_menu_item: PlayQueueMenuItem,
    pub remove_menu_item: PlayQueueMenuItem,
    pub information_menu_item: PlayQueueMenuItem,
    pub reveal_in_finder_menu_item: PlayQueueMenuItem,
    pub add_to_playlist_menu_item: PlayQueueMenuItem,
    pub add_files_to_play_queue_menu_item: PlayQueueMenuItem,
    pub clear_play_queue_menu_item: PlayQueueMenuItem,
    pub sort_menu_item: PlayQueueMenuItem,
    pub create_playlist_menu_item: PlayQueueMenuItem,
    pub separator_menu_item: PlayQueueMenuItem,

    pub items: Vec<PlayQueueMenuItemId>,
    pub multiple_selection_items: Vec<PlayQueueMenuItemId>,
    pub background_items: Vec<PlayQueueMenuItemId>,

    pub observer_events: Vec<NotificationObserverEvent>,
}

impl Default for VlcPlayQueueMenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlayQueueMenuController {
    /// Mirrors `-[VLCPlayQueueMenuController init]` + `-[VLCPlayQueueMenuController createMenu]`.
    pub fn new() -> Self {
        let mut play_menu_item = PlayQueueMenuItem::new(
            PlayQueueMenuItemId::Play,
            "Play",
            Some(PlayQueueMenuAction::Play),
        );
        play_menu_item.vlc_set_action_image_with_system_symbol_name("play.fill");

        let mut remove_menu_item = PlayQueueMenuItem::new(
            PlayQueueMenuItemId::Remove,
            "Remove from Play Queue",
            Some(PlayQueueMenuAction::Remove),
        );
        remove_menu_item.vlc_set_action_image_with_system_symbol_name("minus.circle");

        let mut reveal_in_finder_menu_item = PlayQueueMenuItem::new(
            PlayQueueMenuItemId::RevealInFinder,
            "Reveal in Finder",
            Some(PlayQueueMenuAction::RevealInFinder),
        );
        reveal_in_finder_menu_item.vlc_set_action_image_with_system_symbol_name("folder");

        let mut information_menu_item = PlayQueueMenuItem::new(
            PlayQueueMenuItemId::Information,
            "Information...",
            Some(PlayQueueMenuAction::ShowInformationPanel),
        );
        information_menu_item.vlc_set_action_image_with_system_symbol_name("info.circle");

        let add_to_playlist_menu_controller = VlcLibraryAddToPlaylistMenuController::new();
        let add_to_playlist_menu_item =
            add_to_playlist_menu_controller.create_add_to_playlist_menu_item();

        let mut add_files_to_play_queue_menu_item = PlayQueueMenuItem::new(
            PlayQueueMenuItemId::AddFilesToPlayQueue,
            "Add File...",
            Some(PlayQueueMenuAction::AddFilesToPlayQueue),
        );
        add_files_to_play_queue_menu_item
            .vlc_set_action_image_with_system_symbol_name("plus.circle");

        let mut clear_play_queue_menu_item = PlayQueueMenuItem::new(
            PlayQueueMenuItemId::ClearPlayQueue,
            "Clear Play Queue",
            Some(PlayQueueMenuAction::ClearPlayQueue),
        );
        clear_play_queue_menu_item.vlc_set_action_image_with_system_symbol_name("xmark.circle");

        let mut create_playlist_menu_item = PlayQueueMenuItem::new(
            PlayQueueMenuItemId::CreatePlaylistFromQueue,
            "Create Playlist from Queue",
            Some(PlayQueueMenuAction::CreatePlaylistFromQueue),
        );
        create_playlist_menu_item
            .vlc_set_action_image_with_system_symbol_name("music.note.list");

        let play_queue_sorting_menu_controller = VlcPlayQueueSortingMenuController::new();
        let mut sort_menu_item =
            PlayQueueMenuItem::new(PlayQueueMenuItemId::SortPlayQueue, "Sort Play Queue", None);
        sort_menu_item.submenu = Some(
            play_queue_sorting_menu_controller
                .play_queue_sorting_menu
                .clone(),
        );
        sort_menu_item.vlc_set_action_image_with_system_symbol_name("arrow.up.arrow.down");

        let separator_menu_item = PlayQueueMenuItem::separator();

        let items = vec![
            PlayQueueMenuItemId::Play,
            PlayQueueMenuItemId::Remove,
            PlayQueueMenuItemId::RevealInFinder,
            PlayQueueMenuItemId::Information,
            PlayQueueMenuItemId::AddToPlaylist,
            PlayQueueMenuItemId::Separator,
            PlayQueueMenuItemId::AddFilesToPlayQueue,
            PlayQueueMenuItemId::ClearPlayQueue,
            PlayQueueMenuItemId::SortPlayQueue,
        ];

        let multiple_selection_items = vec![
            PlayQueueMenuItemId::Remove,
            PlayQueueMenuItemId::AddToPlaylist,
            PlayQueueMenuItemId::Separator,
            PlayQueueMenuItemId::AddFilesToPlayQueue,
            PlayQueueMenuItemId::ClearPlayQueue,
            PlayQueueMenuItemId::SortPlayQueue,
        ];

        let background_items = vec![
            PlayQueueMenuItemId::AddFilesToPlayQueue,
            PlayQueueMenuItemId::ClearPlayQueue,
            PlayQueueMenuItemId::CreatePlaylistFromQueue,
            PlayQueueMenuItemId::SortPlayQueue,
        ];

        let play_queue_menu = PlayQueueMenu {
            item_array: items.clone(),
        };

        Self {
            play_queue_table_view: None,
            play_queue_menu,
            play_queue_sorting_menu_controller,
            add_to_playlist_menu_controller,
            information_window_controller: None,
            play_menu_item,
            remove_menu_item,
            information_menu_item,
            reveal_in_finder_menu_item,
            add_to_playlist_menu_item,
            add_files_to_play_queue_menu_item,
            clear_play_queue_menu_item,
            sort_menu_item,
            create_playlist_menu_item,
            separator_menu_item,
            items,
            multiple_selection_items,
            background_items,
            observer_events: Vec::new(),
        }
    }

    /// Mirrors `-[VLCPlayQueueMenuController setPlayQueueTableView:]`.
    pub fn set_play_queue_table_view(&mut self, table_view: PlayQueueTableView) {
        if let Some(previous) = &self.play_queue_table_view {
            self.observer_events.push(NotificationObserverEvent::Removed {
                name: NS_TABLE_VIEW_SELECTION_DID_CHANGE_NOTIFICATION.to_string(),
                table_view_id: previous.id,
            });
        }

        let new_id = table_view.id;
        self.play_queue_table_view = Some(table_view);
        self.observer_events.push(NotificationObserverEvent::Added {
            name: NS_TABLE_VIEW_SELECTION_DID_CHANGE_NOTIFICATION.to_string(),
            table_view_id: new_id,
        });
    }

    /// Returns a reference to a menu item by ID.
    pub fn menu_item(&self, id: PlayQueueMenuItemId) -> &PlayQueueMenuItem {
        match id {
            PlayQueueMenuItemId::Play => &self.play_menu_item,
            PlayQueueMenuItemId::Remove => &self.remove_menu_item,
            PlayQueueMenuItemId::RevealInFinder => &self.reveal_in_finder_menu_item,
            PlayQueueMenuItemId::Information => &self.information_menu_item,
            PlayQueueMenuItemId::AddToPlaylist => &self.add_to_playlist_menu_item,
            PlayQueueMenuItemId::AddFilesToPlayQueue => &self.add_files_to_play_queue_menu_item,
            PlayQueueMenuItemId::ClearPlayQueue => &self.clear_play_queue_menu_item,
            PlayQueueMenuItemId::CreatePlaylistFromQueue => &self.create_playlist_menu_item,
            PlayQueueMenuItemId::SortPlayQueue => &self.sort_menu_item,
            PlayQueueMenuItemId::Separator => &self.separator_menu_item,
        }
    }

    /// Returns currently active menu items in display order.
    pub fn active_menu_items(&self) -> Vec<&PlayQueueMenuItem> {
        self.play_queue_menu
            .item_array
            .iter()
            .map(|&id| self.menu_item(id))
            .collect()
    }

    /// Mirrors `-[VLCPlayQueueMenuController selectedMediaLibraryItems]`.
    pub fn selected_media_library_items(
        &self,
        host: &dyn PlayQueueHost,
    ) -> Vec<VlcMediaLibraryMediaItem> {
        let Some(table_view) = &self.play_queue_table_view else {
            return Vec::new();
        };
        let mut media_items = Vec::with_capacity(table_view.selected_row_indexes.len());
        for &idx in &table_view.selected_row_indexes {
            if let Some(item) = host.play_queue_item_at_index(idx) {
                if let Some(media_library_item) = &item.media_library_item {
                    media_items.push(media_library_item.clone());
                }
            }
        }
        media_items
    }

    /// Mirrors `-[VLCPlayQueueMenuController updateAddToPlaylistMenuItem]`.
    pub fn update_add_to_playlist_menu_item(&mut self, host: &dyn PlayQueueHost) {
        let media_items = self.selected_media_library_items(host);
        let has_items = !media_items.is_empty();
        self.add_to_playlist_menu_controller.represented_media_items = media_items;
        self.add_to_playlist_menu_item.enabled = has_items;
    }

    /// Mirrors `-[VLCPlayQueueMenuController updateStreamSpecificMenuItems]`.
    pub fn update_stream_specific_menu_items(&mut self, host: &dyn PlayQueueHost) {
        let mut has_stream = false;
        if let Some(table_view) = &self.play_queue_table_view {
            for &idx in &table_view.selected_row_indexes {
                if let Some(item) = host.play_queue_item_at_index(idx) {
                    if item.input_item.is_stream {
                        has_stream = true;
                        break;
                    }
                }
            }
        }
        self.information_menu_item.hidden = has_stream;
        self.reveal_in_finder_menu_item.hidden = has_stream;
    }

    /// Mirrors `-[VLCPlayQueueMenuController prepareForContextMenuTarget:]`.
    pub fn prepare_for_context_menu_target(
        &mut self,
        target: VlcPlayQueueContextMenuTarget,
        host: &dyn PlayQueueHost,
    ) {
        if target == VlcPlayQueueContextMenuTarget::Row {
            self.update_add_to_playlist_menu_item(host);
            self.update_stream_specific_menu_items(host);
            let multiple_selection = self
                .play_queue_table_view
                .as_ref()
                .map(|tv| tv.selected_row_indexes.len() > 1)
                .unwrap_or(false);
            self.play_queue_menu.item_array = if multiple_selection {
                self.multiple_selection_items.clone()
            } else {
                self.items.clone()
            };
        } else {
            self.add_to_playlist_menu_controller
                .represented_media_items
                .clear();
            self.information_menu_item.hidden = false;
            self.reveal_in_finder_menu_item.hidden = false;
            self.play_queue_menu.item_array = self.background_items.clone();
        }
    }

    /// Mirrors `-[VLCPlayQueueMenuController play:]`.
    pub fn play(&self, host: &mut dyn PlayQueueHost) -> VlcResult<()> {
        let selected_row = self
            .play_queue_table_view
            .as_ref()
            .map(|tv| tv.selected_row())
            .unwrap_or(NO_SELECTED_ROW);
        if selected_row != NO_SELECTED_ROW {
            host.play_item_at_index(selected_row as usize)
        } else {
            host.start_play_queue()
        }
    }

    /// Mirrors `-[VLCPlayQueueMenuController remove:]`.
    pub fn remove(&self, host: &mut dyn PlayQueueHost) -> VlcResult<()> {
        let indexes = self
            .play_queue_table_view
            .as_ref()
            .map(|tv| tv.selected_row_indexes.clone())
            .unwrap_or_default();
        host.remove_items_at_indexes(&indexes)
    }

    /// Mirrors `-[VLCPlayQueueMenuController showInformationPanel:]`.
    pub fn show_information_panel(&mut self, host: &dyn PlayQueueHost) {
        if self.information_window_controller.is_none() {
            self.information_window_controller = Some(VlcInformationWindowController::new());
        }

        let mut input_items = Vec::new();
        if let Some(table_view) = &self.play_queue_table_view {
            for &idx in &table_view.selected_row_indexes {
                if let Some(item) = host.play_queue_item_at_index(idx) {
                    input_items.push(item.input_item.clone());
                }
            }
        }

        if let Some(info_controller) = &mut self.information_window_controller {
            info_controller.represented_input_items = input_items;
            info_controller.toggle_window();
        }
    }

    /// Mirrors `-[VLCPlayQueueMenuController revealInFinder:]`.
    pub fn reveal_in_finder(&self, host: &mut dyn PlayQueueHost) -> VlcResult<()> {
        let selected_row = self
            .play_queue_table_view
            .as_ref()
            .map(|tv| tv.selected_row())
            .unwrap_or(NO_SELECTED_ROW);
        if selected_row == NO_SELECTED_ROW {
            return Ok(());
        }

        let path = host
            .play_queue_item_at_index(selected_row as usize)
            .and_then(|item| item.path.clone());

        if let Some(path) = path {
            host.reveal_file_in_finder(&path)?;
        }
        Ok(())
    }

    /// Mirrors `-[VLCPlayQueueMenuController addFilesToPlayQueue:]` with the file-open result.
    pub fn add_files_to_play_queue(
        &self,
        host: &mut dyn PlayQueueHost,
        files: Vec<VlcOpenInputMetadata>,
    ) -> VlcResult<()> {
        let selected_row = self
            .play_queue_table_view
            .as_ref()
            .map(|tv| tv.selected_row())
            .unwrap_or(NO_SELECTED_ROW);
        host.add_play_queue_items(files, selected_row, false)
    }

    /// Mirrors `-[VLCPlayQueueMenuController clearPlayQueue:]`.
    pub fn clear_play_queue(&self, host: &mut dyn PlayQueueHost) -> VlcResult<()> {
        host.clear_play_queue()
    }

    /// Mirrors `-[VLCPlayQueueMenuController createPlaylistFromQueue:]`.
    pub fn create_playlist_from_queue(&self, host: &mut dyn PlayQueueHost) -> VlcResult<()> {
        let items = host.play_queue_items().to_vec();
        host.show_create_playlist_dialog_for_items(&items)
    }

    /// Mirrors `-[VLCPlayQueueMenuController validateMenuItem:]`.
    pub fn validate_menu_item(&self, item_id: PlayQueueMenuItemId) -> bool {
        let number_of_rows = self
            .play_queue_table_view
            .as_ref()
            .map(|tv| tv.number_of_rows)
            .unwrap_or(0);
        let number_of_selected_rows = self
            .play_queue_table_view
            .as_ref()
            .map(|tv| tv.number_of_selected_rows())
            .unwrap_or(0);

        match item_id {
            PlayQueueMenuItemId::AddFilesToPlayQueue => true,
            PlayQueueMenuItemId::ClearPlayQueue => number_of_rows > 0,
            PlayQueueMenuItemId::CreatePlaylistFromQueue => number_of_rows > 0,
            PlayQueueMenuItemId::AddToPlaylist => {
                !self
                    .add_to_playlist_menu_controller
                    .represented_media_items
                    .is_empty()
            }
            PlayQueueMenuItemId::Remove
            | PlayQueueMenuItemId::Play
            | PlayQueueMenuItemId::Information => number_of_selected_rows > 0,
            PlayQueueMenuItemId::RevealInFinder => number_of_selected_rows == 1,
            PlayQueueMenuItemId::SortPlayQueue | PlayQueueMenuItemId::Separator => false,
        }
    }

    /// Mirrors `-[VLCPlayQueueMenuController tableViewSelectionDidChange:]`.
    pub fn table_view_selection_did_change(
        &mut self,
        table_view: &PlayQueueTableView,
        host: &dyn PlayQueueHost,
    ) {
        let Some(current) = &self.play_queue_table_view else {
            return;
        };
        if table_view.id != current.id {
            return;
        }

        // Keep local snapshot synchronized with the notifying table view.
        self.play_queue_table_view = Some(table_view.clone());

        let multiple_selection = table_view.selected_row_indexes.len() > 1;
        if multiple_selection {
            self.play_queue_menu.item_array = self.multiple_selection_items.clone();
        } else {
            self.play_queue_menu.item_array = self.items.clone();
        }
        self.update_add_to_playlist_menu_item(host);
        self.update_stream_specific_menu_items(host);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_local_item(id: i64, title: &str, path: &str) -> VlcPlayQueueItem {
        let mut meta = VlcMeta::new();
        meta.set("title", title);
        VlcPlayQueueItem {
            input_item: VlcInputItem {
                uri: format!("file://{path}"),
                name: title.to_string(),
                is_stream: false,
                duration: vlc_tick_from_sec(180),
                meta,
            },
            media_library_item: Some(VlcMediaLibraryMediaItem {
                library_id: id,
                title: title.to_string(),
            }),
            path: Some(path.to_string()),
        }
    }

    fn sample_stream_item(title: &str, url: &str) -> VlcPlayQueueItem {
        VlcPlayQueueItem {
            input_item: VlcInputItem {
                uri: url.to_string(),
                name: title.to_string(),
                is_stream: true,
                duration: VLC_TICK_INVALID,
                meta: VlcMeta::new(),
            },
            media_library_item: None,
            path: None,
        }
    }

    #[test]
    fn create_menu_initializes_items_symbols_and_layouts() {
        let controller = VlcPlayQueueMenuController::new();

        assert_eq!(controller.play_menu_item.title, "Play");
        assert_eq!(
            controller.play_menu_item.system_symbol_name.as_deref(),
            Some("play.fill")
        );
        assert_eq!(
            controller.remove_menu_item.system_symbol_name.as_deref(),
            Some("minus.circle")
        );
        assert_eq!(
            controller.reveal_in_finder_menu_item.system_symbol_name.as_deref(),
            Some("folder")
        );
        assert_eq!(
            controller.information_menu_item.system_symbol_name.as_deref(),
            Some("info.circle")
        );
        assert_eq!(
            controller
                .add_files_to_play_queue_menu_item
                .system_symbol_name
                .as_deref(),
            Some("plus.circle")
        );
        assert_eq!(
            controller
                .clear_play_queue_menu_item
                .system_symbol_name
                .as_deref(),
            Some("xmark.circle")
        );
        assert_eq!(
            controller
                .create_playlist_menu_item
                .system_symbol_name
                .as_deref(),
            Some("music.note.list")
        );
        assert_eq!(
            controller.sort_menu_item.system_symbol_name.as_deref(),
            Some("arrow.up.arrow.down")
        );
        assert!(controller.sort_menu_item.submenu.is_some());

        assert_eq!(controller.items.len(), 9);
        assert_eq!(controller.multiple_selection_items.len(), 6);
        assert_eq!(controller.background_items.len(), 4);
        assert_eq!(controller.play_queue_menu.item_array, controller.items);
    }

    #[test]
    fn prepare_context_menu_handles_row_stream_multiple_and_background() {
        let mut controller = VlcPlayQueueMenuController::new();
        let host = InMemoryPlayQueueHost::new(vec![
            sample_local_item(1, "Track 1", "/Music/track1.flac"),
            sample_stream_item("Live Radio", "https://stream.example.org/radio"),
        ]);

        let mut tv = PlayQueueTableView::new(42, 2);
        tv.set_selected_rows([1]);
        controller.set_play_queue_table_view(tv);

        controller.prepare_for_context_menu_target(VlcPlayQueueContextMenuTarget::Row, &host);
        assert_eq!(controller.play_queue_menu.item_array, controller.items);
        assert!(controller.information_menu_item.hidden);
        assert!(controller.reveal_in_finder_menu_item.hidden);
        assert!(!controller.add_to_playlist_menu_item.enabled);

        let mut tv_multi = PlayQueueTableView::new(42, 2);
        tv_multi.set_selected_rows([0, 1]);
        controller.table_view_selection_did_change(&tv_multi, &host);
        assert_eq!(
            controller.play_queue_menu.item_array,
            controller.multiple_selection_items
        );
        assert!(controller.add_to_playlist_menu_item.enabled);
        assert_eq!(
            controller
                .add_to_playlist_menu_controller
                .represented_media_items
                .len(),
            1
        );

        controller
            .prepare_for_context_menu_target(VlcPlayQueueContextMenuTarget::Background, &host);
        assert_eq!(
            controller.play_queue_menu.item_array,
            controller.background_items
        );
        assert!(!controller.information_menu_item.hidden);
        assert!(!controller.reveal_in_finder_menu_item.hidden);
        assert!(
            controller
                .add_to_playlist_menu_controller
                .represented_media_items
                .is_empty()
        );
    }

    #[test]
    fn validate_menu_item_matches_upstream_rules() {
        let mut controller = VlcPlayQueueMenuController::new();
        let host = InMemoryPlayQueueHost::new(vec![
            sample_local_item(10, "A", "/a.mp3"),
            sample_local_item(11, "B", "/b.mp3"),
        ]);

        // Empty table view (no rows, no selection).
        controller.set_play_queue_table_view(PlayQueueTableView::new(1, 0));
        assert!(controller.validate_menu_item(PlayQueueMenuItemId::AddFilesToPlayQueue));
        assert!(!controller.validate_menu_item(PlayQueueMenuItemId::ClearPlayQueue));
        assert!(!controller.validate_menu_item(PlayQueueMenuItemId::CreatePlaylistFromQueue));
        assert!(!controller.validate_menu_item(PlayQueueMenuItemId::Play));
        assert!(!controller.validate_menu_item(PlayQueueMenuItemId::RevealInFinder));
        assert!(!controller.validate_menu_item(PlayQueueMenuItemId::SortPlayQueue));
        assert!(!controller.validate_menu_item(PlayQueueMenuItemId::Separator));

        // 2 rows, 1 selected with media library item.
        let mut tv_one = PlayQueueTableView::new(1, 2);
        tv_one.set_selected_rows([0]);
        controller.table_view_selection_did_change(&tv_one, &host);
        assert!(controller.validate_menu_item(PlayQueueMenuItemId::ClearPlayQueue));
        assert!(controller.validate_menu_item(PlayQueueMenuItemId::CreatePlaylistFromQueue));
        assert!(controller.validate_menu_item(PlayQueueMenuItemId::AddToPlaylist));
        assert!(controller.validate_menu_item(PlayQueueMenuItemId::Play));
        assert!(controller.validate_menu_item(PlayQueueMenuItemId::Remove));
        assert!(controller.validate_menu_item(PlayQueueMenuItemId::Information));
        assert!(controller.validate_menu_item(PlayQueueMenuItemId::RevealInFinder));

        // 2 rows selected -> RevealInFinder disabled, others active.
        let mut tv_two = PlayQueueTableView::new(1, 2);
        tv_two.set_selected_rows([0, 1]);
        controller.table_view_selection_did_change(&tv_two, &host);
        assert!(!controller.validate_menu_item(PlayQueueMenuItemId::RevealInFinder));
        assert!(controller.validate_menu_item(PlayQueueMenuItemId::Remove));
    }

    #[test]
    fn selection_notification_ignores_unrelated_table_views_and_tracks_observers() {
        let mut controller = VlcPlayQueueMenuController::new();
        let host = InMemoryPlayQueueHost::new(vec![
            sample_local_item(1, "One", "/1.mkv"),
            sample_local_item(2, "Two", "/2.mkv"),
        ]);

        controller.set_play_queue_table_view(PlayQueueTableView::new(100, 2));
        controller.set_play_queue_table_view(PlayQueueTableView::new(200, 2));
        assert_eq!(
            controller.observer_events,
            vec![
                NotificationObserverEvent::Added {
                    name: NS_TABLE_VIEW_SELECTION_DID_CHANGE_NOTIFICATION.to_string(),
                    table_view_id: 100,
                },
                NotificationObserverEvent::Removed {
                    name: NS_TABLE_VIEW_SELECTION_DID_CHANGE_NOTIFICATION.to_string(),
                    table_view_id: 100,
                },
                NotificationObserverEvent::Added {
                    name: NS_TABLE_VIEW_SELECTION_DID_CHANGE_NOTIFICATION.to_string(),
                    table_view_id: 200,
                },
            ]
        );

        let mut foreign_tv = PlayQueueTableView::new(999, 2);
        foreign_tv.set_selected_rows([0, 1]);
        controller.table_view_selection_did_change(&foreign_tv, &host);
        assert_eq!(controller.play_queue_menu.item_array, controller.items);
    }

    #[test]
    fn actions_dispatch_expected_controller_commands() {
        let mut controller = VlcPlayQueueMenuController::new();
        let mut host = InMemoryPlayQueueHost::new(vec![
            sample_local_item(1, "One", "/media/one.mp4"),
            sample_local_item(2, "Two", "/media/two.mp4"),
        ]);

        // No selection -> start_play_queue; reveal_in_finder is a no-op.
        controller.set_play_queue_table_view(PlayQueueTableView::new(7, 2));
        controller.play(&mut host).unwrap();
        controller.reveal_in_finder(&mut host).unwrap();

        // Select row 1 -> play item 1, reveal path, show info, add files, create playlist, remove, clear.
        let mut tv = PlayQueueTableView::new(7, 2);
        tv.set_selected_rows([1]);
        controller.table_view_selection_did_change(&tv, &host);

        controller.play(&mut host).unwrap();
        controller.reveal_in_finder(&mut host).unwrap();
        controller.show_information_panel(&host);
        assert_eq!(
            controller
                .information_window_controller
                .as_ref()
                .map(|w| (w.represented_input_items.len(), w.is_window_visible)),
            Some((1, true))
        );

        controller
            .add_files_to_play_queue(
                &mut host,
                vec![VlcOpenInputMetadata {
                    mrl: "/media/inserted.mp4".to_string(),
                    name: Some("Inserted".to_string()),
                }],
            )
            .unwrap();
        controller.create_playlist_from_queue(&mut host).unwrap();
        controller.remove(&mut host).unwrap();
        controller.clear_play_queue(&mut host).unwrap();

        assert_eq!(
            host.commands,
            vec![
                PlayQueueControllerCommand::StartPlayQueue,
                PlayQueueControllerCommand::PlayItemAtIndex(1),
                PlayQueueControllerCommand::RevealInFinder {
                    path: "/media/two.mp4".to_string(),
                },
                PlayQueueControllerCommand::AddPlayQueueItems {
                    files: vec![VlcOpenInputMetadata {
                        mrl: "/media/inserted.mp4".to_string(),
                        name: Some("Inserted".to_string()),
                    }],
                    at_position: 1,
                    start_playback: false,
                },
                PlayQueueControllerCommand::ShowCreatePlaylistDialog {
                    items: vec![
                        sample_local_item(1, "One", "/media/one.mp4"),
                        VlcPlayQueueItem {
                            input_item: VlcInputItem {
                                uri: "/media/inserted.mp4".to_string(),
                                name: "Inserted".to_string(),
                                is_stream: false,
                                duration: VLC_TICK_INVALID,
                                meta: VlcMeta::new(),
                            },
                            media_library_item: None,
                            path: Some("/media/inserted.mp4".to_string()),
                        },
                        sample_local_item(2, "Two", "/media/two.mp4"),
                    ],
                },
                PlayQueueControllerCommand::RemoveItemsAtIndexes(BTreeSet::from([1])),
                PlayQueueControllerCommand::ClearPlayQueue,
            ]
        );
    }
}
