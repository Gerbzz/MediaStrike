//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlbookmarkmodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlbookmarkmodel.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (matching upstream Qt medialibrary module)
//!
//! Declares `MlBookmarkModel` (upstream `MLBookmarkModel`), the Qt list/table model
//! exposing per-media bookmarks from VLC's medialibrary and synchronizing with the
//! active `vlc_player_t` media item, playback state, and medialibrary bookmark events.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Qt standard display role (`Qt::DisplayRole`).
pub const QT_DISPLAY_ROLE: i32 = 0;
/// Qt standard edit role (`Qt::EditRole`).
pub const QT_EDIT_ROLE: i32 = 2;
/// Base role for custom model roles (`Qt::UserRole`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Item flag: item can be selected (`Qt::ItemIsSelectable`).
pub const ITEM_IS_SELECTABLE: u32 = 1 << 0;
/// Item flag: item can be edited (`Qt::ItemIsEditable`).
pub const ITEM_IS_EDITABLE: u32 = 1 << 1;
/// Item flag: item is enabled (`Qt::ItemIsEnabled`).
pub const ITEM_IS_ENABLED: u32 = 1 << 5;

/// Model roles exposed by [`MlBookmarkModel`] (`MLBookmarkModel::BookmarkRoles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum BookmarkRole {
    NameRole = QT_USER_ROLE,
    TimeRole = QT_USER_ROLE + 1,
    PositionRole = QT_USER_ROLE + 2,
    DescriptionRole = QT_USER_ROLE + 3,
}

impl BookmarkRole {
    /// Converts a raw integer role identifier to a [`BookmarkRole`], if valid.
    pub const fn from_raw(role: i32) -> Option<Self> {
        match role {
            x if x == Self::NameRole as i32 => Some(Self::NameRole),
            x if x == Self::TimeRole as i32 => Some(Self::TimeRole),
            x if x == Self::PositionRole as i32 => Some(Self::PositionRole),
            x if x == Self::DescriptionRole as i32 => Some(Self::DescriptionRole),
            _ => None,
        }
    }
}

/// Refresh mode passed to [`MlBookmarkModel::refresh`] (`MLBookmarkModel::RefreshOperation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RefreshOperation {
    Refresh,
    Clear,
}

/// Orientation for header queries (`Qt::Orientation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtOrientation {
    Horizontal,
    Vertical,
}

/// Sort order for [`MlBookmarkModel::sort`] (`Qt::SortOrder`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtSortOrder {
    AscendingOrder,
    DescendingOrder,
}

/// Sorting criteria matching `vlc_ml_sorting_criteria_t` used by bookmarks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlSortingCriteria {
    Default,
    Alpha,
    #[default]
    InsertionDate,
}

/// Player playback state matching `vlc_player_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Medialibrary event kind matching `vlc_ml_event_t::i_type` for bookmarks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlEventType {
    BookmarksAdded,
    BookmarksDeleted,
    BookmarksUpdated,
    Other(u32),
}

/// Medialibrary event payload (`MLEvent` / `vlc_ml_event_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlEvent {
    pub event_type: MlEventType,
    pub media_id: u64,
}

/// Model index corresponding to `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: isize,
    pub column: isize,
    pub valid: bool,
}

impl ModelIndex {
    /// Creates an invalid `ModelIndex` (`QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }

    /// Creates a valid `ModelIndex` for `(row, column)` when both are non-negative.
    pub const fn new(row: isize, column: isize) -> Self {
        Self {
            row,
            column,
            valid: row >= 0 && column >= 0,
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.valid && self.row >= 0 && self.column >= 0
    }
}

impl Default for ModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

/// Typed cell/role value corresponding to `QVariant` returns from `data` / `setData`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum BookmarkValue {
    #[default]
    Empty,
    Text(String),
    Position(f32),
}

impl BookmarkValue {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_position(&self) -> Option<f32> {
        match self {
            Self::Position(p) => Some(*p),
            _ => None,
        }
    }
}

/// Single medialibrary bookmark entry (`vlc_ml_bookmark_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlBookmark {
    pub media_id: u64,
    pub time_ms: i64,
    pub name: String,
    pub description: String,
    pub insertion_order: u64,
}

/// Owned bookmark collection (`ml_unique_ptr<vlc_ml_bookmark_list_t>`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MlBookmarkList {
    pub items: Vec<MlBookmark>,
}

impl MlBookmarkList {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Reference-counted input media item (`input_item_t` / `InputItemPtr`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
}

/// Pure-Rust representation of `vlc_player_t` state tracked by `MlBookmarkModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerStateHandle {
    pub id: u64,
    pub current_time: VlcTick,
    pub length: VlcTick,
    pub state: PlayerState,
    pub current_media: Option<InputItem>,
    pub listener_id: Option<u64>,
}

impl PlayerStateHandle {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            current_time: VLC_TICK_INVALID,
            length: 0,
            state: PlayerState::Stopped,
            current_media: None,
            listener_id: None,
        }
    }
}

/// Pure-Rust representation of `PlayerController` linked to `MlBookmarkModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerControllerHandle {
    pub id: u64,
    pub player: Option<PlayerStateHandle>,
}

/// In-memory medialibrary store backing `MediaLib*` calls in pure Rust.
#[derive(Debug, Clone, Default)]
pub struct MediaLibHandle {
    pub id: u64,
    media_ids_by_uri: HashMap<String, u64>,
    bookmarks_by_media: HashMap<u64, Vec<MlBookmark>>,
    next_insertion_seq: u64,
    next_event_token: u64,
    active_event_tokens: Vec<u64>,
}

impl MediaLibHandle {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            media_ids_by_uri: HashMap::new(),
            bookmarks_by_media: HashMap::new(),
            next_insertion_seq: 0,
            next_event_token: 1,
            active_event_tokens: Vec::new(),
        }
    }

    /// Registers a media URI -> medialibrary media ID mapping (`vlc_ml_get_media_by_mrl`).
    pub fn register_media(&mut self, uri: impl Into<String>, media_id: u64) {
        self.media_ids_by_uri.insert(uri.into(), media_id);
    }

    /// Looks up a media ID by MRL/URI.
    pub fn media_id_by_mrl(&self, uri: &str) -> Option<u64> {
        self.media_ids_by_uri.get(uri).copied()
    }

    /// Adds a bookmark at `time_ms` for `media_id` (`vlc_ml_media_add_bookmark`).
    pub fn add_bookmark(
        &mut self,
        media_id: u64,
        time_ms: i64,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> VlcResult<()> {
        if media_id == 0 {
            return Err(VlcError::InvalidArg("media_id must be non-zero".into()));
        }
        let entries = self.bookmarks_by_media.entry(media_id).or_default();
        if let Some(existing) = entries.iter_mut().find(|b| b.time_ms == time_ms) {
            existing.name = name.into();
            existing.description = description.into();
            return Ok(());
        }
        self.next_insertion_seq = self.next_insertion_seq.saturating_add(1);
        entries.push(MlBookmark {
            media_id,
            time_ms,
            name: name.into(),
            description: description.into(),
            insertion_order: self.next_insertion_seq,
        });
        Ok(())
    }

    /// Updates a bookmark's name and/or description (`vlc_ml_media_update_bookmark`).
    pub fn update_bookmark(
        &mut self,
        media_id: u64,
        time_ms: i64,
        name: Option<&str>,
        description: Option<&str>,
    ) -> VlcResult<()> {
        let entries = self
            .bookmarks_by_media
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
        let bookmark = entries
            .iter_mut()
            .find(|b| b.time_ms == time_ms)
            .ok_or_else(|| VlcError::NotFound(format!("bookmark at {time_ms}ms")))?;
        if let Some(n) = name {
            bookmark.name = n.to_string();
        }
        if let Some(d) = description {
            bookmark.description = d.to_string();
        }
        Ok(())
    }

    /// Removes a bookmark at `time_ms` (`vlc_ml_media_remove_bookmark`).
    pub fn remove_bookmark(&mut self, media_id: u64, time_ms: i64) -> bool {
        let Some(entries) = self.bookmarks_by_media.get_mut(&media_id) else {
            return false;
        };
        let before = entries.len();
        entries.retain(|b| b.time_ms != time_ms);
        entries.len() != before
    }

    /// Removes all bookmarks for `media_id` (`vlc_ml_media_remove_all_bookmarks`).
    pub fn remove_all_bookmarks(&mut self, media_id: u64) {
        self.bookmarks_by_media.remove(&media_id);
    }

    /// Lists bookmarks sorted according to `sort` and `desc` (`vlc_ml_list_media_bookmarks`).
    pub fn list_bookmarks(
        &self,
        media_id: u64,
        sort: MlSortingCriteria,
        desc: bool,
    ) -> MlBookmarkList {
        let mut items = self
            .bookmarks_by_media
            .get(&media_id)
            .cloned()
            .unwrap_or_default();

        items.sort_by(|a, b| {
            let ord = match sort {
                MlSortingCriteria::Alpha => a.name.cmp(&b.name),
                MlSortingCriteria::Default => a.time_ms.cmp(&b.time_ms),
                MlSortingCriteria::InsertionDate => a.insertion_order.cmp(&b.insertion_order),
            };
            if desc { ord.reverse() } else { ord }
        });

        MlBookmarkList { items }
    }

    fn register_event_listener(&mut self) -> u64 {
        let token = self.next_event_token;
        self.next_event_token = self.next_event_token.saturating_add(1);
        self.active_event_tokens.push(token);
        token
    }

    fn unregister_event_listener(&mut self, token: u64) {
        self.active_event_tokens.retain(|&t| t != token);
    }
}

/// Thread-shared current media state protected by `m_mutex` in `MLBookmarkModel`.
#[derive(Debug, Default)]
struct SharedMediaState {
    revision: u64,
    current_item: Option<Arc<InputItem>>,
}

/// Formats millisecond durations into `HH:MM:SS` or `MM:SS` matching `VLCDuration::formatHMS()`.
fn format_hms_ms(ms: i64) -> String {
    let clamped_ms = ms.max(0);
    let total_secs = sec_from_vlc_tick(vlc_tick_from_ms(clamped_ms));
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Pure-Rust port of `MLBookmarkModel` (`modules/gui/qt/medialibrary/mlbookmarkmodel.hpp`).
pub struct MlBookmarkModel {
    m_media_lib: Option<MediaLibHandle>,
    m_player: Option<PlayerStateHandle>,
    m_listener: Option<u64>,
    m_player_controller: Option<PlayerControllerHandle>,

    m_bookmarks: Option<MlBookmarkList>,
    m_current_media_id: u64,

    m_mutex: Mutex<SharedMediaState>,

    m_sort: MlSortingCriteria,
    m_desc: bool,

    m_ml_event_handle: Option<u64>,
    next_player_listener_id: u64,
}

impl Default for MlBookmarkModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MlBookmarkModel {
    /// Constructs a new [`MlBookmarkModel`].
    pub fn new() -> Self {
        Self {
            m_media_lib: None,
            m_player: None,
            m_listener: None,
            m_player_controller: None,
            m_bookmarks: None,
            m_current_media_id: 0,
            m_mutex: Mutex::new(SharedMediaState::default()),
            m_sort: MlSortingCriteria::InsertionDate,
            m_desc: false,
            m_ml_event_handle: None,
            next_player_listener_id: 1,
        }
    }

    /// Returns the QML/model role name mapping (`MLBookmarkModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        HashMap::from([
            (BookmarkRole::NameRole as i32, "name"),
            (BookmarkRole::TimeRole as i32, "time"),
            (BookmarkRole::PositionRole as i32, "position"),
            (BookmarkRole::DescriptionRole as i32, "description"),
        ])
    }

    /// Maps a table column index to its corresponding [`BookmarkRole`] (`columnToRole`).
    pub fn column_to_role(&self, column: i32) -> Option<BookmarkRole> {
        match column {
            0 => Some(BookmarkRole::NameRole),
            1 => Some(BookmarkRole::TimeRole),
            2 => Some(BookmarkRole::DescriptionRole),
            _ => None,
        }
    }

    /// Returns data for `index` and `role` (`MLBookmarkModel::data`).
    pub fn data(&self, index: &ModelIndex, mut role: i32) -> BookmarkValue {
        if !index.is_valid() {
            return BookmarkValue::Empty;
        }
        let Some(player) = self.m_player.as_ref() else {
            return BookmarkValue::Empty;
        };
        let Some(bookmarks) = self.m_bookmarks.as_ref() else {
            return BookmarkValue::Empty;
        };
        let row = index.row as usize;
        if row >= bookmarks.items.len() {
            return BookmarkValue::Empty;
        }

        let bookmark = &bookmarks.items[row];
        if role == QT_DISPLAY_ROLE || role == QT_EDIT_ROLE {
            match self.column_to_role(index.column as i32) {
                Some(mapped) => role = mapped as i32,
                None => return BookmarkValue::Empty,
            }
        }

        match BookmarkRole::from_raw(role) {
            Some(BookmarkRole::NameRole) => BookmarkValue::Text(bookmark.name.clone()),
            Some(BookmarkRole::TimeRole) => BookmarkValue::Text(format_hms_ms(bookmark.time_ms)),
            Some(BookmarkRole::PositionRole) => {
                if player.length <= 0 {
                    BookmarkValue::Empty
                } else {
                    let pos =
                        vlc_tick_from_ms(bookmark.time_ms) as f32 / player.length as f32;
                    BookmarkValue::Position(pos)
                }
            }
            Some(BookmarkRole::DescriptionRole) => {
                BookmarkValue::Text(bookmark.description.clone())
            }
            None => BookmarkValue::Empty,
        }
    }

    /// Updates bookmark name or description for `index` (`MLBookmarkModel::setData`).
    pub fn set_data(
        &mut self,
        index: &ModelIndex,
        value: BookmarkValue,
        mut role: i32,
    ) -> bool {
        if !index.is_valid() {
            return false;
        }
        if role == QT_EDIT_ROLE {
            match self.column_to_role(index.column as i32) {
                Some(mapped) => role = mapped as i32,
                None => return false,
            }
        }
        let parsed_role = BookmarkRole::from_raw(role);
        if parsed_role != Some(BookmarkRole::NameRole)
            && parsed_role != Some(BookmarkRole::DescriptionRole)
        {
            return false;
        }
        let Some(new_text) = value.as_text() else {
            return false;
        };

        let row = index.row as usize;
        let update_name = index.column == 0;
        let Some(bookmarks) = self.m_bookmarks.as_mut() else {
            return false;
        };
        if row >= bookmarks.items.len() {
            return false;
        }

        let Some(ml) = self.m_media_lib.as_mut() else {
            return false;
        };

        let media_id = bookmarks.items[row].media_id;
        let bookmark_time = bookmarks.items[row].time_ms;
        let res = if update_name {
            ml.update_bookmark(media_id, bookmark_time, Some(new_text), None)
        } else {
            ml.update_bookmark(media_id, bookmark_time, None, Some(new_text))
        };

        if res.is_err() || self.m_current_media_id != media_id {
            return false;
        }

        if update_name {
            bookmarks.items[row].name = new_text.to_string();
        } else {
            bookmarks.items[row].description = new_text.to_string();
        }
        true
    }

    /// Returns item flags for `index` (`MLBookmarkModel::flags`).
    pub fn flags(&self, index: &ModelIndex) -> u32 {
        let mut f = if index.is_valid() {
            ITEM_IS_SELECTABLE | ITEM_IS_ENABLED
        } else {
            0
        };
        if index.is_valid() && index.column != 1 {
            f |= ITEM_IS_EDITABLE;
        }
        f
    }

    /// Number of bookmark rows (`MLBookmarkModel::rowCount`).
    pub fn row_count(&self, _index: Option<&ModelIndex>) -> usize {
        self.m_bookmarks.as_ref().map_or(0, |b| b.len())
    }

    /// Number of columns (`MLBookmarkModel::columnCount` == 3: Name, Time, Description).
    pub fn column_count(&self, _index: Option<&ModelIndex>) -> usize {
        3
    }

    /// Creates a model index for `(row, column)` (`MLBookmarkModel::index`).
    pub fn index(&self, row: isize, column: isize, _parent: Option<&ModelIndex>) -> ModelIndex {
        ModelIndex::new(row, column)
    }

    /// Flat list model has no parent items (`MLBookmarkModel::parent`).
    pub fn parent(&self, _index: &ModelIndex) -> ModelIndex {
        ModelIndex::invalid()
    }

    /// Returns horizontal column headers (`MLBookmarkModel::headerData`).
    pub fn header_data(
        &self,
        section: i32,
        orientation: QtOrientation,
        role: i32,
    ) -> Option<&'static str> {
        if role != QT_DISPLAY_ROLE || orientation == QtOrientation::Vertical {
            return None;
        }
        match section {
            0 => Some("Name"),
            1 => Some("Time"),
            2 => Some("Description"),
            _ => None,
        }
    }

    /// Sorts bookmarks by column (`MLBookmarkModel::sort`).
    pub fn sort(&mut self, column: i32, order: QtSortOrder) {
        match column {
            0 => self.m_sort = MlSortingCriteria::Alpha,
            1 => self.m_sort = MlSortingCriteria::Default,
            2 => return, // Upstream ignores sorting by description
            _ => self.m_sort = MlSortingCriteria::InsertionDate,
        }
        self.m_desc = order == QtSortOrder::DescendingOrder;
        self.refresh(RefreshOperation::Refresh);
    }

    pub fn player(&self) -> Option<&PlayerStateHandle> {
        self.m_player.as_ref()
    }

    pub fn player_mut(&mut self) -> Option<&mut PlayerStateHandle> {
        self.m_player.as_mut()
    }

    /// Attaches a `vlc_player_t` handle (`MLBookmarkModel::setPlayer(vlc_player_t*)`).
    pub fn set_player(&mut self, mut player: Option<PlayerStateHandle>) {
        if self.m_player.as_ref().map(|p| p.id) == player.as_ref().map(|p| p.id)
            && self.m_player.is_some() == player.is_some()
        {
            return;
        }
        if let Some(prev) = self.m_player.as_mut()
            && self.m_listener.take().is_some()
        {
            prev.listener_id = None;
        }
        if let Some(p) = player.as_mut() {
            p.listener_id = None;
        }
        self.m_player = player;
        if self.m_player.is_some() && self.m_media_lib.is_some() {
            self.init_model();
        }
    }

    pub fn player_controller(&self) -> Option<&PlayerControllerHandle> {
        self.m_player_controller.as_ref()
    }

    /// Attaches a `PlayerController` handle (`MLBookmarkModel::setPlayer(PlayerController*)`).
    pub fn set_player_controller(&mut self, controller: Option<PlayerControllerHandle>) {
        if self.m_player_controller.as_ref().map(|c| c.id)
            == controller.as_ref().map(|c| c.id)
            && self.m_player_controller.is_some() == controller.is_some()
        {
            return;
        }
        let inner_player = controller.as_ref().and_then(|c| c.player.clone());
        self.m_player_controller = controller;
        self.set_player(inner_player);
    }

    pub fn ml(&self) -> Option<&MediaLibHandle> {
        self.m_media_lib.as_ref()
    }

    pub fn ml_mut(&mut self) -> Option<&mut MediaLibHandle> {
        self.m_media_lib.as_mut()
    }

    /// Attaches a `MediaLib` handle (`MLBookmarkModel::setMl`).
    pub fn set_ml(&mut self, medialib: Option<MediaLibHandle>) {
        if self.m_media_lib.as_ref().map(|m| m.id) == medialib.as_ref().map(|m| m.id)
            && self.m_media_lib.is_some() == medialib.is_some()
        {
            return;
        }
        if let (Some(prev_ml), Some(token)) =
            (self.m_media_lib.as_mut(), self.m_ml_event_handle.take())
        {
            prev_ml.unregister_event_listener(token);
        }
        self.m_media_lib = medialib;
        if self.m_player.is_some() && self.m_media_lib.is_some() {
            self.init_model();
        }
    }

    /// Adds a bookmark at the player's current playback timestamp (`MLBookmarkModel::add`).
    pub fn add(&mut self) {
        if self.m_current_media_id == 0 {
            return;
        }
        let Some(player) = self.m_player.as_ref() else {
            return;
        };
        let current_time = player.current_time;
        let time_ms = ms_from_vlc_tick(current_time);
        let default_name = format!("Bookmark at {}", format_hms_ms(time_ms));
        let media_id = self.m_current_media_id;

        if let Some(ml) = self.m_media_lib.as_mut() {
            let _ = ml.add_bookmark(media_id, time_ms, default_name, String::new());
        }
        self.refresh(RefreshOperation::Refresh);
    }

    /// Removes bookmarks at the provided model indexes (`MLBookmarkModel::remove`).
    pub fn remove(&mut self, indexes: &[ModelIndex]) {
        if self.m_current_media_id == 0 {
            return;
        }
        let Some(bookmarks) = self.m_bookmarks.as_ref() else {
            return;
        };

        let mut times = Vec::new();
        for idx in indexes {
            if !idx.is_valid() {
                continue;
            }
            let row = idx.row as usize;
            if row < bookmarks.items.len() {
                times.push(bookmarks.items[row].time_ms);
            }
        }

        let media_id = self.m_current_media_id;
        if let Some(ml) = self.m_media_lib.as_mut() {
            for t in times {
                ml.remove_bookmark(media_id, t);
            }
        }
        self.refresh(RefreshOperation::Refresh);
    }

    /// Removes all bookmarks for the current media (`MLBookmarkModel::clear`).
    pub fn clear(&mut self) {
        if self.m_current_media_id == 0 {
            return;
        }
        let media_id = self.m_current_media_id;
        if let Some(ml) = self.m_media_lib.as_mut() {
            ml.remove_all_bookmarks(media_id);
        }
        self.m_bookmarks = None;
    }

    /// Seeks the player to the bookmark at `index` (`MLBookmarkModel::select`).
    pub fn select(&mut self, index: &ModelIndex) -> VlcResult<()> {
        if !index.is_valid() {
            return Err(VlcError::InvalidArg("invalid model index".into()));
        }
        let bookmarks = self
            .m_bookmarks
            .as_ref()
            .ok_or_else(|| VlcError::NotFound("no bookmarks loaded".into()))?;
        let row = index.row as usize;
        let bookmark = bookmarks
            .items
            .get(row)
            .ok_or_else(|| VlcError::NotFound("bookmark row out of range".into()))?;
        let player = self
            .m_player
            .as_mut()
            .ok_or(VlcError::NoObj)?;
        player.current_time = vlc_tick_from_ms(bookmark.time_ms);
        Ok(())
    }

    /// Handles player current media change, bumping revision under `m_mutex`
    /// (`MLBookmarkModel::onCurrentMediaChanged`).
    pub fn on_current_media_changed(&mut self, media: Option<InputItem>) -> u64 {
        let media_uri = media.as_ref().map(|m| m.uri.clone()).unwrap_or_default();
        let revision = {
            let mut guard = match self.m_mutex.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.current_item = media.map(Arc::new);
            guard.revision = guard.revision.saturating_add(1);
            guard.revision
        };
        self.update_media_id(revision, &media_uri);
        revision
    }

    /// Handles player state change (`MLBookmarkModel::onPlaybackStateChanged`).
    pub fn on_playback_state_changed(&mut self, state: PlayerState) {
        if self.m_current_media_id == 0 {
            return;
        }
        match state {
            PlayerState::Started => self.refresh(RefreshOperation::Refresh),
            PlayerState::Stopping => self.refresh(RefreshOperation::Clear),
            _ => {}
        }
    }

    /// Updates player length and refreshes normalized bookmark positions (`playerLengthChanged`).
    pub fn player_length_changed(&mut self, new_length: VlcTick) {
        if let Some(player) = self.m_player.as_mut() {
            player.length = new_length;
        }
        self.refresh(RefreshOperation::Refresh);
    }

    /// Resolves `media_uri` to a medialibrary media ID if `revision` is still current
    /// (`MLBookmarkModel::updateMediaId`).
    pub fn update_media_id(&mut self, revision: u64, media_uri: &str) -> bool {
        if media_uri.is_empty() {
            self.m_current_media_id = 0;
            self.refresh(RefreshOperation::Clear);
            return false;
        }

        let valid = {
            let guard = match self.m_mutex.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.revision == revision
        };
        if !valid {
            return false;
        }

        let Some(ml) = self.m_media_lib.as_ref() else {
            return false;
        };

        let new_ml_id = ml.media_id_by_mrl(media_uri).unwrap_or(0);
        let new_bookmarks = if new_ml_id != 0 {
            Some(ml.list_bookmarks(new_ml_id, self.m_sort, self.m_desc))
        } else {
            None
        };

        self.m_bookmarks = new_bookmarks;
        self.m_current_media_id = new_ml_id;
        self.refresh(RefreshOperation::Refresh);
        true
    }

    /// Handles a medialibrary bookmark event (`MLBookmarkModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) {
        match event.event_type {
            MlEventType::BookmarksAdded
            | MlEventType::BookmarksDeleted
            | MlEventType::BookmarksUpdated => self.refresh(RefreshOperation::Refresh),
            MlEventType::Other(_) => {}
        }
    }

    /// Returns the active sorting criteria and descending flag.
    pub fn sort_state(&self) -> (MlSortingCriteria, bool) {
        (self.m_sort, self.m_desc)
    }

    /// Returns the current medialibrary media ID, or `0` if none.
    pub fn current_media_id(&self) -> u64 {
        self.m_current_media_id
    }

    /// Initializes player listener, initial media URI, and ML event callback (`initModel`).
    fn init_model(&mut self) {
        let (revision, uri) = {
            let mut guard = match self.m_mutex.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if let Some(player) = self.m_player.as_mut() {
                let id = self.next_player_listener_id;
                self.next_player_listener_id = self.next_player_listener_id.saturating_add(1);
                player.listener_id = Some(id);
                self.m_listener = Some(id);
                guard.current_item = player.current_media.clone().map(Arc::new);
            }
            let uri = guard
                .current_item
                .as_ref()
                .map(|m| m.uri.clone())
                .unwrap_or_default();
            (guard.revision, uri)
        };

        self.update_media_id(revision, &uri);

        if self.m_ml_event_handle.is_none()
            && let Some(ml) = self.m_media_lib.as_mut()
        {
            self.m_ml_event_handle = Some(ml.register_event_listener());
        }
    }

    /// Refreshes or clears the cached bookmark list (`MLBookmarkModel::refresh`).
    fn refresh(&mut self, force_clear: RefreshOperation) {
        if self.m_current_media_id == 0 || force_clear == RefreshOperation::Clear {
            self.m_bookmarks = None;
            return;
        }
        if let Some(ml) = self.m_media_lib.as_ref() {
            self.m_bookmarks = Some(ml.list_bookmarks(
                self.m_current_media_id,
                self.m_sort,
                self.m_desc,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_model() -> MlBookmarkModel {
        let mut ml = MediaLibHandle::new(1);
        ml.register_media("file:///movie.mkv", 42);
        ml.add_bookmark(42, 15_000, "Intro", "Opening titles").unwrap();
        ml.add_bookmark(42, 90_000, "Act One", "First scene").unwrap();

        let mut player = PlayerStateHandle::new(7);
        player.length = vlc_tick_from_sec(180);
        player.current_time = vlc_tick_from_sec(45);
        player.current_media = Some(InputItem {
            uri: "file:///movie.mkv".into(),
            name: "movie.mkv".into(),
            duration: vlc_tick_from_sec(180),
        });

        let mut model = MlBookmarkModel::new();
        model.set_ml(Some(ml));
        model.set_player(Some(player));
        model
    }

    #[test]
    fn roles_columns_headers_and_flags_match_upstream() {
        let model = setup_model();
        let roles = model.role_names();
        assert_eq!(roles.get(&(BookmarkRole::NameRole as i32)), Some(&"name"));
        assert_eq!(roles.get(&(BookmarkRole::TimeRole as i32)), Some(&"time"));
        assert_eq!(
            roles.get(&(BookmarkRole::PositionRole as i32)),
            Some(&"position")
        );
        assert_eq!(
            roles.get(&(BookmarkRole::DescriptionRole as i32)),
            Some(&"description")
        );

        assert_eq!(model.column_count(None), 3);
        assert_eq!(model.row_count(None), 2);
        assert_eq!(
            model.header_data(0, QtOrientation::Horizontal, QT_DISPLAY_ROLE),
            Some("Name")
        );
        assert_eq!(
            model.header_data(1, QtOrientation::Horizontal, QT_DISPLAY_ROLE),
            Some("Time")
        );
        assert_eq!(
            model.header_data(2, QtOrientation::Horizontal, QT_DISPLAY_ROLE),
            Some("Description")
        );
        assert_eq!(
            model.header_data(0, QtOrientation::Vertical, QT_DISPLAY_ROLE),
            None
        );

        assert_ne!(model.flags(&model.index(0, 0, None)) & ITEM_IS_EDITABLE, 0);
        assert_eq!(model.flags(&model.index(0, 1, None)) & ITEM_IS_EDITABLE, 0);
        assert_ne!(model.flags(&model.index(0, 2, None)) & ITEM_IS_EDITABLE, 0);
        assert!(!model.parent(&model.index(0, 0, None)).is_valid());
    }

    #[test]
    fn data_position_edit_and_select_seek_player() {
        let mut model = setup_model();
        let name_idx = model.index(0, 0, None);
        let time_idx = model.index(1, 1, None);
        let desc_idx = model.index(0, 2, None);

        assert_eq!(
            model.data(&name_idx, QT_DISPLAY_ROLE),
            BookmarkValue::Text("Intro".into())
        );
        assert_eq!(
            model.data(&time_idx, QT_DISPLAY_ROLE),
            BookmarkValue::Text("01:30".into())
        );
        let pos = model
            .data(&time_idx, BookmarkRole::PositionRole as i32)
            .as_position()
            .unwrap();
        assert!((pos - 0.5).abs() < 1e-5);

        assert!(model.set_data(
            &name_idx,
            BookmarkValue::Text("Cold Open".into()),
            QT_EDIT_ROLE
        ));
        assert!(model.set_data(
            &desc_idx,
            BookmarkValue::Text("Revised notes".into()),
            BookmarkRole::DescriptionRole as i32
        ));
        assert!(!model.set_data(
            &time_idx,
            BookmarkValue::Text("00:00".into()),
            QT_EDIT_ROLE
        ));
        assert_eq!(
            model.data(&name_idx, BookmarkRole::NameRole as i32),
            BookmarkValue::Text("Cold Open".into())
        );

        model.select(&time_idx).unwrap();
        assert_eq!(model.player().unwrap().current_time, vlc_tick_from_sec(90));
    }

    #[test]
    fn add_sort_remove_and_clear_bookmarks() {
        let mut model = setup_model();
        model.add();
        assert_eq!(model.row_count(None), 3);
        let added_idx = model.index(2, 0, None);
        assert_eq!(
            model.data(&added_idx, BookmarkRole::NameRole as i32),
            BookmarkValue::Text("Bookmark at 00:45".into())
        );

        model.sort(0, QtSortOrder::DescendingOrder);
        assert_eq!(model.sort_state(), (MlSortingCriteria::Alpha, true));
        assert_eq!(
            model.data(&model.index(0, 0, None), BookmarkRole::NameRole as i32),
            BookmarkValue::Text("Intro".into())
        );

        // Column 2 (Description) sort is ignored per upstream behavior
        model.sort(2, QtSortOrder::AscendingOrder);
        assert_eq!(model.sort_state(), (MlSortingCriteria::Alpha, true));

        model.remove(&[model.index(0, 0, None)]);
        assert_eq!(model.row_count(None), 2);

        model.clear();
        assert_eq!(model.row_count(None), 0);
    }

    #[test]
    fn revision_guard_playback_state_and_ml_events() {
        let mut model = setup_model();
        assert_eq!(model.current_media_id(), 42);

        model.on_playback_state_changed(PlayerState::Stopping);
        assert_eq!(model.row_count(None), 0);

        model.on_playback_state_changed(PlayerState::Started);
        assert_eq!(model.row_count(None), 2);

        let rev = model.on_current_media_changed(None);
        assert_eq!(rev, 1);
        assert_eq!(model.current_media_id(), 0);
        assert_eq!(model.row_count(None), 0);

        // Stale revision must be ignored
        assert!(!model.update_media_id(0, "file:///movie.mkv"));
        assert_eq!(model.current_media_id(), 0);

        // Matching revision restores media and handles ML update events
        assert!(model.update_media_id(rev, "file:///movie.mkv"));
        assert_eq!(model.row_count(None), 2);
        model.on_vlc_ml_event(&MlEvent {
            event_type: MlEventType::BookmarksUpdated,
            media_id: 42,
        });
        assert_eq!(model.row_count(None), 2);
    }
}
