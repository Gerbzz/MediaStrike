//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryTableViewDelegate.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//!
//! Upstream authors:
//! - Claudio Cambra `<developer@claudiocambra.com>`
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version (GPL-2.0-or-later / LGPL-2.1-or-later
//! provenance for associated VLC core and media-library headers).

use std::collections::HashMap;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Upstream string & identifier constants
// ---------------------------------------------------------------------------

/// Default cell view reuse identifier set by `-[VLCLibraryTableViewDelegate init]`.
pub const DEFAULT_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableViewCellIdentifier";

/// Leading-edge row action title for appending an item's media to the play queue.
pub const ACTION_TITLE_APPEND_TO_PLAY_QUEUE: &str = "Append to Play Queue";

/// Trailing-edge row action title when the library item is currently favorited.
pub const ACTION_TITLE_REMOVE_FROM_FAVORITES: &str = "Remove from Favorites";

/// Trailing-edge row action title when the library item is not currently favorited.
pub const ACTION_TITLE_ADD_TO_FAVORITES: &str = "Add to Favorites";

/// Trailing-edge mark-unplayed title for audio media (`VLC_ML_MEDIA_TYPE_AUDIO`).
pub const ACTION_TITLE_MARK_AS_UNHEARD: &str = "Mark as Unheard";

/// Trailing-edge mark-unplayed title for video media (`VLC_ML_MEDIA_TYPE_VIDEO`).
pub const ACTION_TITLE_MARK_AS_UNSEEN: &str = "Mark as Unseen";

/// Trailing-edge mark-unplayed title for unknown/other media types.
pub const ACTION_TITLE_MARK_AS_UNPLAYED: &str = "Mark as Unplayed";

// ---------------------------------------------------------------------------
// Media library & AppKit mirror types (`vlc_media_library.h`, `VLCLibraryDataTypes.h`)
// ---------------------------------------------------------------------------

/// Mirrors `vlc_ml_media_type_t` from `include/vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Mirrors `VLCMediaLibraryParentGroupType` from `VLCLibraryDataTypes.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    AudioLibrary = 8,
    RecentAudios = 9,
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    AllFavorites = 16,
}

/// Mirrors `NSTableRowActionEdge` used by `tableView:rowActionsForRow:edge:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableRowActionEdge {
    Leading,
    Trailing,
}

/// Mirrors `NSTableViewRowActionStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TableRowActionStyle {
    #[default]
    Regular,
    Destructive,
}

/// Semantic AppKit colors referenced by `VLCLibraryTableViewDelegate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableActionColor {
    /// `NSColor.VLCAccentColor`
    VlcAccent,
    /// `NSColor.systemRedColor`
    SystemRed,
    /// `NSColor.systemBlueColor`
    SystemBlue,
}

/// Mirrors `VLCMediaLibraryMediaItem` properties and `markAsUnplayed` behavior.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub media_type: VlcMlMediaType,
    pub last_played_date: i64,
    pub favorited: bool,
    pub duration: VlcTick,
}

impl LibraryMediaItem {
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        media_type: VlcMlMediaType,
        last_played_date: i64,
        favorited: bool,
    ) -> Self {
        Self {
            library_id,
            title: title.into(),
            media_type,
            last_played_date,
            favorited,
            duration: VLC_TICK_INVALID,
        }
    }

    /// Mirrors `-[VLCMediaLibraryMediaItem markAsUnplayed]`.
    /// Returns `Ok(())` (corresponding to `VLC_SUCCESS`) on valid library items.
    pub fn mark_as_unplayed(&mut self) -> VlcResult<()> {
        if self.library_id <= 0 {
            return Err(VlcError::InvalidArg(
                "cannot mark media item without positive library_id as unplayed".to_string(),
            ));
        }
        self.last_played_date = 0;
        Ok(())
    }
}

/// Mirrors non-media container items (`VLCMediaLibraryAlbum`, `Artist`, `Genre`, etc.)
/// implementing `VLCMediaLibraryItemProtocol`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryGroupItem {
    pub library_id: i64,
    pub display_string: String,
    pub favorited: bool,
    pub items: Vec<LibraryMediaItem>,
}

impl LibraryGroupItem {
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        favorited: bool,
        items: Vec<LibraryMediaItem>,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            favorited,
            items,
        }
    }
}

/// Mirrors `id<VLCMediaLibraryItemProtocol>` requirements used by the delegate.
pub trait LibraryItem {
    fn library_id(&self) -> i64;
    fn is_favorited(&self) -> bool;
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()>;
    fn media_items(&self) -> Vec<LibraryMediaItem>;
    fn is_media_item(&self) -> bool;
    fn as_media_item(&self) -> Option<&LibraryMediaItem>;
    fn as_media_item_mut(&mut self) -> Option<&mut LibraryMediaItem>;
}

impl LibraryItem for LibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn is_favorited(&self) -> bool {
        self.favorited
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        if self.library_id <= 0 {
            return Err(VlcError::InvalidArg(
                "cannot update favorite status without positive library_id".to_string(),
            ));
        }
        self.favorited = favorite;
        Ok(())
    }

    fn media_items(&self) -> Vec<LibraryMediaItem> {
        vec![self.clone()]
    }

    fn is_media_item(&self) -> bool {
        true
    }

    fn as_media_item(&self) -> Option<&LibraryMediaItem> {
        Some(self)
    }

    fn as_media_item_mut(&mut self) -> Option<&mut LibraryMediaItem> {
        Some(self)
    }
}

impl LibraryItem for LibraryGroupItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn is_favorited(&self) -> bool {
        self.favorited
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        if self.library_id <= 0 {
            return Err(VlcError::InvalidArg(
                "cannot update favorite status without positive library_id".to_string(),
            ));
        }
        self.favorited = favorite;
        Ok(())
    }

    fn media_items(&self) -> Vec<LibraryMediaItem> {
        self.items.clone()
    }

    fn is_media_item(&self) -> bool {
        false
    }

    fn as_media_item(&self) -> Option<&LibraryMediaItem> {
        None
    }

    fn as_media_item_mut(&mut self) -> Option<&mut LibraryMediaItem> {
        None
    }
}

/// Unified library entry enum for storing heterogeneous `VLCMediaLibraryItemProtocol` items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryItemEntry {
    Media(LibraryMediaItem),
    Group(LibraryGroupItem),
}

impl LibraryItem for LibraryItemEntry {
    fn library_id(&self) -> i64 {
        match self {
            Self::Media(item) => item.library_id(),
            Self::Group(group) => group.library_id(),
        }
    }

    fn is_favorited(&self) -> bool {
        match self {
            Self::Media(item) => item.is_favorited(),
            Self::Group(group) => group.is_favorited(),
        }
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        match self {
            Self::Media(item) => item.set_favorite(favorite),
            Self::Group(group) => group.set_favorite(favorite),
        }
    }

    fn media_items(&self) -> Vec<LibraryMediaItem> {
        match self {
            Self::Media(item) => item.media_items(),
            Self::Group(group) => group.media_items(),
        }
    }

    fn is_media_item(&self) -> bool {
        match self {
            Self::Media(_) => true,
            Self::Group(_) => false,
        }
    }

    fn as_media_item(&self) -> Option<&LibraryMediaItem> {
        match self {
            Self::Media(item) => Some(item),
            Self::Group(_) => None,
        }
    }

    fn as_media_item_mut(&mut self) -> Option<&mut LibraryMediaItem> {
        match self {
            Self::Media(item) => Some(item),
            Self::Group(_) => None,
        }
    }
}

/// Mirrors `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRepresentedItem {
    pub library_id: i64,
    pub parent_type: VlcMlParentGroupType,
    pub parent_item_id: Option<i64>,
    pub position_in_parent: isize,
    pub is_media_item: bool,
    pub media_items: Vec<LibraryMediaItem>,
}

impl LibraryRepresentedItem {
    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:]`.
    pub fn new(item: &dyn LibraryItem, parent_type: VlcMlParentGroupType) -> Self {
        Self::with_parent(item, parent_type, None, -1)
    }

    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:parentItem:positionInParent:]`.
    pub fn with_parent(
        item: &dyn LibraryItem,
        parent_type: VlcMlParentGroupType,
        parent_item_id: Option<i64>,
        position_in_parent: isize,
    ) -> Self {
        Self {
            library_id: item.library_id(),
            parent_type,
            parent_item_id,
            position_in_parent,
            is_media_item: item.is_media_item(),
            media_items: item.media_items(),
        }
    }
}

/// Mirrors `@protocol VLCLibraryTableCellViewProtocol`.
pub trait LibraryTableCellViewProtocol {
    fn identifier(&self) -> &str;
    fn set_identifier(&mut self, identifier: String);
    fn represented_item(&self) -> Option<&LibraryRepresentedItem>;
    fn set_represented_item(&mut self, represented_item: LibraryRepresentedItem);
    fn is_library_table_cell_view(&self) -> bool;
    fn shows_mark_unplayed_button(&self) -> bool;
    fn set_shows_mark_unplayed_button(&mut self, shows: bool);
}

/// Mirrors `VLCLibraryTableCellView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryTableCellView {
    pub identifier: String,
    pub shows_mark_unplayed_button: bool,
    pub represented_item: Option<LibraryRepresentedItem>,
    pub is_library_table_cell_view: bool,
}

impl Default for LibraryTableCellView {
    fn default() -> Self {
        Self {
            identifier: String::new(),
            shows_mark_unplayed_button: false,
            represented_item: None,
            is_library_table_cell_view: true,
        }
    }
}

impl LibraryTableCellViewProtocol for LibraryTableCellView {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn set_identifier(&mut self, identifier: String) {
        self.identifier = identifier;
    }

    fn represented_item(&self) -> Option<&LibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    fn set_represented_item(&mut self, represented_item: LibraryRepresentedItem) {
        self.represented_item = Some(represented_item);
    }

    fn is_library_table_cell_view(&self) -> bool {
        self.is_library_table_cell_view
    }

    fn shows_mark_unplayed_button(&self) -> bool {
        self.shows_mark_unplayed_button
    }

    fn set_shows_mark_unplayed_button(&mut self, shows: bool) {
        self.shows_mark_unplayed_button = shows;
    }
}

/// Mirrors `@protocol VLCLibraryTableViewDataSource`.
pub trait LibraryTableViewDataSource {
    fn current_parent_type(&self) -> VlcMlParentGroupType;
    fn number_of_rows(&self) -> usize;
    fn library_item_at_row(&self, row: isize) -> Option<&dyn LibraryItem>;
    fn library_item_by_id_mut(&mut self, library_id: i64) -> Option<&mut dyn LibraryItem>;

    /// Optional selector `representedItemAtRow:forTableView:`.
    fn represented_item_at_row(&self, _row: isize) -> Option<LibraryRepresentedItem> {
        None
    }

    /// Resolves `+[VLCMediaLibraryMediaItem mediaItemForLibraryID:]`.
    fn media_item_for_library_id(&self, library_id: i64) -> Option<&LibraryMediaItem>;

    /// Mutable lookup for executing `-[VLCMediaLibraryMediaItem markAsUnplayed]`.
    fn media_item_for_library_id_mut(&mut self, library_id: i64) -> Option<&mut LibraryMediaItem>;
}

/// Concrete in-memory `VLCLibraryTableViewDataSource` implementation.
#[derive(Debug, Clone, Default)]
pub struct InMemoryLibraryDataSource {
    pub current_parent_type: VlcMlParentGroupType,
    pub rows: Vec<LibraryItemEntry>,
    pub custom_represented_items: HashMap<usize, LibraryRepresentedItem>,
    pub media_catalog: HashMap<i64, LibraryMediaItem>,
}

impl InMemoryLibraryDataSource {
    pub fn new(current_parent_type: VlcMlParentGroupType) -> Self {
        Self {
            current_parent_type,
            rows: Vec::new(),
            custom_represented_items: HashMap::new(),
            media_catalog: HashMap::new(),
        }
    }

    pub fn push_media_item(&mut self, item: LibraryMediaItem) {
        self.media_catalog.insert(item.library_id, item.clone());
        self.rows.push(LibraryItemEntry::Media(item));
    }

    pub fn push_group_item(&mut self, group: LibraryGroupItem) {
        for media in &group.items {
            self.media_catalog.insert(media.library_id, media.clone());
        }
        self.rows.push(LibraryItemEntry::Group(group));
    }
}

impl LibraryTableViewDataSource for InMemoryLibraryDataSource {
    fn current_parent_type(&self) -> VlcMlParentGroupType {
        self.current_parent_type
    }

    fn number_of_rows(&self) -> usize {
        self.rows.len()
    }

    fn library_item_at_row(&self, row: isize) -> Option<&dyn LibraryItem> {
        if row < 0 {
            return None;
        }
        self.rows.get(row as usize).map(|entry| entry as &dyn LibraryItem)
    }

    fn library_item_by_id_mut(&mut self, library_id: i64) -> Option<&mut dyn LibraryItem> {
        for entry in &mut self.rows {
            if entry.library_id() == library_id {
                return Some(entry as &mut dyn LibraryItem);
            }
        }
        None
    }

    fn represented_item_at_row(&self, row: isize) -> Option<LibraryRepresentedItem> {
        if row < 0 {
            return None;
        }
        self.custom_represented_items.get(&(row as usize)).cloned()
    }

    fn media_item_for_library_id(&self, library_id: i64) -> Option<&LibraryMediaItem> {
        for entry in &self.rows {
            if let Some(media) = entry.as_media_item() {
                if media.library_id == library_id {
                    return Some(media);
                }
            }
        }
        self.media_catalog.get(&library_id)
    }

    fn media_item_for_library_id_mut(&mut self, library_id: i64) -> Option<&mut LibraryMediaItem> {
        for entry in &mut self.rows {
            if let Some(media) = entry.as_media_item_mut() {
                if media.library_id == library_id {
                    return Some(media);
                }
            }
        }
        self.media_catalog.get_mut(&library_id)
    }
}

/// Minimal `NSTableView` state required by `VLCLibraryTableViewDelegate`.
#[derive(Debug, Clone)]
pub struct LibraryTableView {
    pub number_of_rows: usize,
    pub conforms_to_library_data_source: bool,
    pub row_actions_visible: bool,
    reusable_views: HashMap<String, Vec<LibraryTableCellView>>,
}

impl Default for LibraryTableView {
    fn default() -> Self {
        Self {
            number_of_rows: 0,
            conforms_to_library_data_source: true,
            row_actions_visible: false,
            reusable_views: HashMap::new(),
        }
    }
}

impl LibraryTableView {
    pub fn new(number_of_rows: usize, conforms_to_library_data_source: bool) -> Self {
        Self {
            number_of_rows,
            conforms_to_library_data_source,
            row_actions_visible: false,
            reusable_views: HashMap::new(),
        }
    }

    /// Mirrors `-[NSTableView makeViewWithIdentifier:owner:]`.
    pub fn make_view_with_identifier(&mut self, identifier: &str) -> Option<LibraryTableCellView> {
        self.reusable_views.get_mut(identifier)?.pop()
    }

    /// Registers a recycled cell view for reuse by identifier.
    pub fn enqueue_reusable_view(&mut self, view: LibraryTableCellView) {
        self.reusable_views
            .entry(view.identifier.clone())
            .or_default()
            .push(view);
    }
}

/// Mirrors `VLCLibraryController` play-queue append operations used by row actions.
#[derive(Debug, Clone, Default)]
pub struct LibraryController {
    pub queued_items: Vec<(LibraryMediaItem, bool)>,
}

impl LibraryController {
    /// Mirrors `-[VLCLibraryController appendItemToPlayQueue:playImmediately:]`.
    pub fn append_item_to_play_queue(
        &mut self,
        media_item: LibraryMediaItem,
        play_immediately: bool,
    ) -> VlcResult<()> {
        if media_item.library_id <= 0 {
            return Err(VlcError::InvalidArg(
                "cannot append media item without positive library_id".to_string(),
            ));
        }
        self.queued_items.push((media_item, play_immediately));
        Ok(())
    }
}

/// Typed action payload mirroring the Objective-C handler blocks created in
/// `tableView:rowActionsForRow:edge:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryRowActionKind {
    AppendToPlayQueue { media_items: Vec<LibraryMediaItem> },
    ToggleFavorite { library_id: i64, favorite: bool },
    MarkAsUnplayed { media_library_id: i64 },
}

/// Mirrors `NSTableViewRowAction` returned by `tableView:rowActionsForRow:edge:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableViewRowAction {
    pub style: TableRowActionStyle,
    pub title: String,
    pub background_color: TableActionColor,
    pub kind: LibraryRowActionKind,
}

impl TableViewRowAction {
    /// Executes the row action handler block against the provided library environment.
    pub fn execute(
        &self,
        data_source: &mut dyn LibraryTableViewDataSource,
        library_controller: &mut LibraryController,
        table_view: &mut LibraryTableView,
    ) -> VlcResult<()> {
        match &self.kind {
            LibraryRowActionKind::AppendToPlayQueue { media_items } => {
                for media_item in media_items {
                    library_controller.append_item_to_play_queue(media_item.clone(), false)?;
                }
                Ok(())
            }
            LibraryRowActionKind::ToggleFavorite {
                library_id,
                favorite,
            } => {
                let item = data_source
                    .library_item_by_id_mut(*library_id)
                    .ok_or_else(|| {
                        VlcError::NotFound(format!("library item {library_id} not found"))
                    })?;
                item.set_favorite(*favorite)
            }
            LibraryRowActionKind::MarkAsUnplayed { media_library_id } => {
                let media_item = data_source
                    .media_item_for_library_id_mut(*media_library_id)
                    .ok_or_else(|| {
                        VlcError::NotFound(format!("media item {media_library_id} not found"))
                    })?;
                media_item.mark_as_unplayed()?;
                table_view.row_actions_visible = false;
                Ok(())
            }
        }
    }
}

// ---------------------------------------------------------------------------
// VLCLibraryTableViewDelegate
// ---------------------------------------------------------------------------

/// Pure-Rust port of `VLCLibraryTableViewDelegate` (`<NSTableViewDelegate>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryTableViewDelegate {
    pub cell_view_identifier: String,
    pub shows_mark_unplayed_actions: bool,
}

impl Default for VLCLibraryTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryTableViewDelegate {
    /// Mirrors `-[VLCLibraryTableViewDelegate init]`.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: DEFAULT_CELL_VIEW_IDENTIFIER.to_string(),
            shows_mark_unplayed_actions: false,
        }
    }

    /// Mirrors `-[VLCLibraryTableViewDelegate makeCellView]`.
    pub fn make_cell_view(&self) -> LibraryTableCellView {
        LibraryTableCellView {
            identifier: self.cell_view_identifier.clone(),
            shows_mark_unplayed_button: false,
            represented_item: None,
            is_library_table_cell_view: true,
        }
    }

    /// Mirrors `-[VLCLibraryTableViewDelegate configureCellView:]`.
    pub fn configure_cell_view(&self, cell_view: &mut dyn LibraryTableCellViewProtocol) {
        if cell_view.is_library_table_cell_view() {
            cell_view.set_shows_mark_unplayed_button(self.shows_mark_unplayed_actions);
        }
    }

    /// Mirrors `-[VLCLibraryTableViewDelegate tableView:viewForTableColumn:row:]`.
    pub fn table_view_view_for_row(
        &self,
        table_view: &mut LibraryTableView,
        data_source: Option<&dyn LibraryTableViewDataSource>,
        row: isize,
    ) -> Option<LibraryTableCellView> {
        if !table_view.conforms_to_library_data_source {
            return None;
        }
        let vlc_data_source = data_source?;

        let mut cell_view = match table_view.make_view_with_identifier(&self.cell_view_identifier) {
            Some(reused) => reused,
            None => {
                let mut created = self.make_cell_view();
                created.set_identifier(self.cell_view_identifier.clone());
                created
            }
        };

        self.configure_cell_view(&mut cell_view);

        if let Some(library_item) = vlc_data_source.library_item_at_row(row) {
            let represented_item = vlc_data_source
                .represented_item_at_row(row)
                .unwrap_or_else(|| {
                    LibraryRepresentedItem::new(library_item, vlc_data_source.current_parent_type())
                });
            cell_view.set_represented_item(represented_item);
        }

        Some(cell_view)
    }

    /// Mirrors `-[VLCLibraryTableViewDelegate tableView:rowActionsForRow:edge:]`.
    pub fn table_view_row_actions_for_row(
        &self,
        table_view: &LibraryTableView,
        data_source: Option<&dyn LibraryTableViewDataSource>,
        row: isize,
        edge: TableRowActionEdge,
    ) -> Vec<TableViewRowAction> {
        if row < 0
            || (row as usize) >= table_view.number_of_rows
            || !table_view.conforms_to_library_data_source
        {
            return Vec::new();
        }

        let Some(vlc_data_source) = data_source else {
            return Vec::new();
        };

        let Some(library_item) = vlc_data_source.library_item_at_row(row) else {
            return Vec::new();
        };

        match edge {
            TableRowActionEdge::Leading => {
                let append_to_play_queue_action = TableViewRowAction {
                    style: TableRowActionStyle::Regular,
                    title: ACTION_TITLE_APPEND_TO_PLAY_QUEUE.to_string(),
                    background_color: TableActionColor::VlcAccent,
                    kind: LibraryRowActionKind::AppendToPlayQueue {
                        media_items: library_item.media_items(),
                    },
                };
                vec![append_to_play_queue_action]
            }
            TableRowActionEdge::Trailing => {
                let is_favorited = library_item.is_favorited();
                let display_string = if is_favorited {
                    ACTION_TITLE_REMOVE_FROM_FAVORITES
                } else {
                    ACTION_TITLE_ADD_TO_FAVORITES
                };

                let favorite_action = TableViewRowAction {
                    style: TableRowActionStyle::Regular,
                    title: display_string.to_string(),
                    background_color: if is_favorited {
                        TableActionColor::SystemRed
                    } else {
                        TableActionColor::SystemBlue
                    },
                    kind: LibraryRowActionKind::ToggleFavorite {
                        library_id: library_item.library_id(),
                        favorite: !is_favorited,
                    },
                };

                if !self.shows_mark_unplayed_actions {
                    return vec![favorite_action];
                }

                let media_item = if library_item.is_media_item() {
                    vlc_data_source.media_item_for_library_id(library_item.library_id())
                } else {
                    None
                };

                let Some(media_item) = media_item else {
                    return vec![favorite_action];
                };

                if media_item.last_played_date <= 0 {
                    return vec![favorite_action];
                }

                let mark_unplayed_title = match media_item.media_type {
                    VlcMlMediaType::Audio => ACTION_TITLE_MARK_AS_UNHEARD,
                    VlcMlMediaType::Video => ACTION_TITLE_MARK_AS_UNSEEN,
                    VlcMlMediaType::Unknown => ACTION_TITLE_MARK_AS_UNPLAYED,
                };

                let mark_unplayed_action = TableViewRowAction {
                    style: TableRowActionStyle::Regular,
                    title: mark_unplayed_title.to_string(),
                    background_color: TableActionColor::VlcAccent,
                    kind: LibraryRowActionKind::MarkAsUnplayed {
                        media_library_id: media_item.library_id,
                    },
                };

                vec![favorite_action, mark_unplayed_action]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_view_for_row_configures_cell_and_represented_item() {
        let mut delegate = VLCLibraryTableViewDelegate::new();
        assert_eq!(delegate.cell_view_identifier, DEFAULT_CELL_VIEW_IDENTIFIER);
        delegate.shows_mark_unplayed_actions = true;

        let mut ds = InMemoryLibraryDataSource::new(VlcMlParentGroupType::VideoLibrary);
        ds.push_media_item(LibraryMediaItem::new(
            42,
            "Sample Video",
            VlcMlMediaType::Video,
            1_700_000_000,
            false,
        ));
        ds.push_media_item(LibraryMediaItem::new(
            43,
            "Custom Row",
            VlcMlMediaType::Audio,
            0,
            true,
        ));
        ds.custom_represented_items.insert(
            1,
            LibraryRepresentedItem {
                library_id: 43,
                parent_type: VlcMlParentGroupType::Playlist,
                parent_item_id: Some(99),
                position_in_parent: 7,
                is_media_item: true,
                media_items: Vec::new(),
            },
        );

        let mut non_conforming_tv = LibraryTableView::new(2, false);
        assert!(delegate
            .table_view_view_for_row(&mut non_conforming_tv, Some(&ds), 0)
            .is_none());

        let mut tv = LibraryTableView::new(2, true);
        let cell0 = delegate
            .table_view_view_for_row(&mut tv, Some(&ds), 0)
            .expect("cell view should be returned for conforming data source");
        assert_eq!(cell0.identifier, DEFAULT_CELL_VIEW_IDENTIFIER);
        assert!(cell0.shows_mark_unplayed_button);
        let rep0 = cell0.represented_item.expect("row 0 represented item");
        assert_eq!(rep0.library_id, 42);
        assert_eq!(rep0.parent_type, VlcMlParentGroupType::VideoLibrary);

        let cell1 = delegate
            .table_view_view_for_row(&mut tv, Some(&ds), 1)
            .expect("row 1 cell view");
        let rep1 = cell1.represented_item.expect("row 1 custom represented item");
        assert_eq!(rep1.parent_type, VlcMlParentGroupType::Playlist);
        assert_eq!(rep1.parent_item_id, Some(99));
        assert_eq!(rep1.position_in_parent, 7);
    }

    #[test]
    fn test_leading_row_action_appends_all_media_items_to_play_queue() {
        let delegate = VLCLibraryTableViewDelegate::new();
        let mut ds = InMemoryLibraryDataSource::new(VlcMlParentGroupType::Album);
        let track1 = LibraryMediaItem::new(101, "Track 1", VlcMlMediaType::Audio, 0, false);
        let track2 = LibraryMediaItem::new(102, "Track 2", VlcMlMediaType::Audio, 0, false);
        ds.push_group_item(LibraryGroupItem::new(
            10,
            "Album A",
            false,
            vec![track1.clone(), track2.clone()],
        ));

        let mut tv = LibraryTableView::new(1, true);
        assert!(delegate
            .table_view_row_actions_for_row(&tv, Some(&ds), -1, TableRowActionEdge::Leading)
            .is_empty());
        assert!(delegate
            .table_view_row_actions_for_row(&tv, Some(&ds), 1, TableRowActionEdge::Leading)
            .is_empty());

        let actions = delegate.table_view_row_actions_for_row(
            &tv,
            Some(&ds),
            0,
            TableRowActionEdge::Leading,
        );
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, ACTION_TITLE_APPEND_TO_PLAY_QUEUE);
        assert_eq!(actions[0].background_color, TableActionColor::VlcAccent);

        let mut controller = LibraryController::default();
        actions[0]
            .execute(&mut ds, &mut controller, &mut tv)
            .expect("append to play queue succeeds");
        assert_eq!(controller.queued_items.len(), 2);
        assert_eq!(controller.queued_items[0], (track1, false));
        assert_eq!(controller.queued_items[1], (track2, false));
    }

    #[test]
    fn test_trailing_row_actions_favorite_and_mark_unplayed_variants() {
        let mut delegate = VLCLibraryTableViewDelegate::new();
        delegate.shows_mark_unplayed_actions = true;

        let mut ds = InMemoryLibraryDataSource::new(VlcMlParentGroupType::AllFavorites);
        ds.push_media_item(LibraryMediaItem::new(
            201,
            "Podcast",
            VlcMlMediaType::Audio,
            500,
            false,
        ));
        ds.push_media_item(LibraryMediaItem::new(
            202,
            "Movie",
            VlcMlMediaType::Video,
            900,
            true,
        ));
        ds.push_media_item(LibraryMediaItem::new(
            203,
            "Unknown Media",
            VlcMlMediaType::Unknown,
            100,
            false,
        ));
        ds.push_media_item(LibraryMediaItem::new(
            204,
            "Never Played",
            VlcMlMediaType::Video,
            0,
            false,
        ));
        ds.push_group_item(LibraryGroupItem::new(205, "Folder", false, Vec::new()));

        let mut tv = LibraryTableView::new(5, true);
        tv.row_actions_visible = true;
        let mut controller = LibraryController::default();

        // Audio played item: Add to Favorites (blue) + Mark as Unheard (accent)
        let audio_actions = delegate.table_view_row_actions_for_row(
            &tv,
            Some(&ds),
            0,
            TableRowActionEdge::Trailing,
        );
        assert_eq!(audio_actions.len(), 2);
        assert_eq!(audio_actions[0].title, ACTION_TITLE_ADD_TO_FAVORITES);
        assert_eq!(audio_actions[0].background_color, TableActionColor::SystemBlue);
        assert_eq!(audio_actions[1].title, ACTION_TITLE_MARK_AS_UNHEARD);
        assert_eq!(audio_actions[1].background_color, TableActionColor::VlcAccent);

        // Execute favorite toggle and mark unplayed
        audio_actions[0]
            .execute(&mut ds, &mut controller, &mut tv)
            .expect("toggle favorite succeeds");
        assert!(ds.library_item_at_row(0).unwrap().is_favorited());

        audio_actions[1]
            .execute(&mut ds, &mut controller, &mut tv)
            .expect("mark unheard succeeds");
        assert_eq!(ds.media_item_for_library_id(201).unwrap().last_played_date, 0);
        assert!(!tv.row_actions_visible);

        // Video played favorited item: Remove from Favorites (red) + Mark as Unseen
        let video_actions = delegate.table_view_row_actions_for_row(
            &tv,
            Some(&ds),
            1,
            TableRowActionEdge::Trailing,
        );
        assert_eq!(video_actions.len(), 2);
        assert_eq!(video_actions[0].title, ACTION_TITLE_REMOVE_FROM_FAVORITES);
        assert_eq!(video_actions[0].background_color, TableActionColor::SystemRed);
        assert_eq!(video_actions[1].title, ACTION_TITLE_MARK_AS_UNSEEN);

        // Unknown played item: Mark as Unplayed
        let unknown_actions = delegate.table_view_row_actions_for_row(
            &tv,
            Some(&ds),
            2,
            TableRowActionEdge::Trailing,
        );
        assert_eq!(unknown_actions.len(), 2);
        assert_eq!(unknown_actions[1].title, ACTION_TITLE_MARK_AS_UNPLAYED);

        // Never played item and non-media group item: only favorite action
        let unplayed_actions = delegate.table_view_row_actions_for_row(
            &tv,
            Some(&ds),
            3,
            TableRowActionEdge::Trailing,
        );
        assert_eq!(unplayed_actions.len(), 1);

        let group_actions = delegate.table_view_row_actions_for_row(
            &tv,
            Some(&ds),
            4,
            TableRowActionEdge::Trailing,
        );
        assert_eq!(group_actions.len(), 1);

        // When shows_mark_unplayed_actions is false, only favorite action is returned
        delegate.shows_mark_unplayed_actions = false;
        let disabled_actions = delegate.table_view_row_actions_for_row(
            &tv,
            Some(&ds),
            1,
            TableRowActionEdge::Trailing,
        );
        assert_eq!(disabled_actions.len(), 1);
    }
}
