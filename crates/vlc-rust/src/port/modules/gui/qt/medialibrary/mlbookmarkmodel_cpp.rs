//! Pure-Rust port of `videolan/vlc` (`modules/gui/qt/medialibrary/mlbookmarkmodel.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/medialibrary/mlbookmarkmodel.cpp` (and `mlbookmarkmodel.hpp`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later distribution)

use std::collections::HashMap;
use std::sync::Mutex;

use crate::prelude::*;

/// Custom data roles exposed by [`MlBookmarkModel`] (`MLBookmarkModel::BookmarkRoles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum BookmarkRole {
    /// `Qt::UserRole`
    Name = 0x0100,
    /// `Qt::UserRole + 1`
    Time = 0x0101,
    /// `Qt::UserRole + 2`
    Position = 0x0102,
    /// `Qt::UserRole + 3`
    Description = 0x0103,
}

/// Qt-compatible item data role abstraction for `data`, `set_data`, and `header_data`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ItemDataRole {
    Display,
    Edit,
    Bookmark(BookmarkRole),
    Other(i32),
}

impl From<BookmarkRole> for ItemDataRole {
    fn from(role: BookmarkRole) -> Self {
        Self::Bookmark(role)
    }
}

/// Header orientation (`Qt::Orientation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

/// Sort direction (`Qt::SortOrder`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SortOrder {
    Ascending,
    Descending,
}

/// Item interaction flags (`Qt::ItemFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(u32);

impl ItemFlags {
    pub const NONE: Self = Self(0);
    pub const SELECTABLE: Self = Self(1 << 0);
    pub const EDITABLE: Self = Self(1 << 1);
    pub const ENABLED: Self = Self(1 << 5);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }
}

/// Media library sorting criteria (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortCriteria {
    Default,
    Alpha,
    Duration,
    #[default]
    InsertionDate,
    LastModificationDate,
    ReleaseDate,
    FileSize,
    Artist,
    PlayCount,
    Album,
    FileName,
    TrackNumber,
    Rating,
    TrackNumberAlbumReleaseYear,
}

/// Player lifecycle states relevant to bookmark refreshes (`vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerState {
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Media library events handled by [`MlBookmarkModel::on_vlc_ml_event`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlEventType {
    BookmarksAdded,
    BookmarksDeleted,
    BookmarksUpdated,
    Other(u32),
}

/// Refresh mode (`MLBookmarkModel::RefreshOperation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RefreshOperation {
    Refresh,
    Clear,
}

/// Model index (`QModelIndex` equivalent).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: isize,
    pub column: isize,
}

impl ModelIndex {
    pub const fn new(row: isize, column: isize) -> Self {
        Self { row, column }
    }

    pub const fn invalid() -> Self {
        Self { row: -1, column: -1 }
    }

    pub const fn is_valid(self) -> bool {
        self.row >= 0 && self.column >= 0
    }
}

/// Typed cell/header payload (`QVariant` equivalent for bookmark model data).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum BookmarkValue {
    #[default]
    None,
    String(String),
    Float(f32),
}

impl BookmarkValue {
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Self::Float(v) => Some(*v),
            _ => None,
        }
    }
}

/// Single media bookmark entry (`vlc_ml_bookmark_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Bookmark {
    pub media_id: u64,
    /// Bookmark timestamp in milliseconds (`i_time`).
    pub time_ms: i64,
    pub name: String,
    pub description: String,
}

impl Bookmark {
    pub fn new(media_id: u64, time_ms: i64, name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            media_id,
            time_ms,
            name: name.into(),
            description: description.into(),
        }
    }
}

/// Format a millisecond duration using VLC Qt's `VLCDuration::fromMS(ms).formatHMS()`.
///
/// Sub-second durations (`0..1000` ms) are formatted as `"{ms} ms"` (matching the default
/// `SubSecondFormattedAsMS` flag in `modules/gui/qt/util/vlctick.cpp`). Durations `>= 1000` ms
/// truncate milliseconds toward zero and format as `MM:SS` or `HH:MM:SS`. Negative values
/// represent an invalid duration and yield `"--:--"`.
pub fn format_hms_from_ms(ms: i64) -> String {
    if ms < 0 {
        return "--:--".to_string();
    }
    if ms < 1_000 {
        return format!("{ms} ms");
    }

    let t_sec = ms / 1_000;
    let sec = t_sec % 60;
    let min = (t_sec / 60) % 60;
    let hour = t_sec / 3_600;

    if hour == 0 {
        format!("{min:02}:{sec:02}")
    } else {
        format!("{hour:02}:{min:02}:{sec:02}")
    }
}

/// Abstraction over VLC's medialibrary bookmark & media lookup C API (`vlc_ml_*`).
pub trait MediaLibraryBackend {
    fn get_media_id_by_mrl(&self, mrl: &str) -> Option<u64>;
    fn media_exists(&self, media_id: u64) -> bool;
    fn list_media_bookmarks(
        &self,
        media_id: u64,
        sort: SortCriteria,
        desc: bool,
    ) -> Vec<Bookmark>;
    fn add_bookmark(&mut self, media_id: u64, time_ms: i64) -> VlcResult<()>;
    fn update_bookmark(
        &mut self,
        media_id: u64,
        time_ms: i64,
        name: Option<&str>,
        description: Option<&str>,
    ) -> VlcResult<()>;
    fn remove_bookmark(&mut self, media_id: u64, time_ms: i64) -> VlcResult<()>;
    fn remove_all_bookmarks(&mut self, media_id: u64) -> VlcResult<()>;
}

/// Abstraction over VLC's player C API (`vlc_player_*`).
pub trait PlayerBackend {
    fn current_time(&self) -> VlcTick;
    fn set_time(&mut self, time: VlcTick);
    fn length(&self) -> VlcTick;
    fn current_media_uri(&self) -> Option<String>;
}

/// In-memory [`MediaLibraryBackend`] implementation for standalone use and testing.
#[derive(Debug, Default, Clone)]
pub struct InMemoryMediaLibrary {
    media_by_mrl: HashMap<String, u64>,
    bookmarks_by_media: HashMap<u64, Vec<Bookmark>>,
}

impl InMemoryMediaLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_media(&mut self, media_id: u64, mrl: impl Into<String>) {
        self.media_by_mrl.insert(mrl.into(), media_id);
        self.bookmarks_by_media.entry(media_id).or_default();
    }
}

impl MediaLibraryBackend for InMemoryMediaLibrary {
    fn get_media_id_by_mrl(&self, mrl: &str) -> Option<u64> {
        self.media_by_mrl.get(mrl).copied()
    }

    fn media_exists(&self, media_id: u64) -> bool {
        media_id != 0 && self.bookmarks_by_media.contains_key(&media_id)
    }

    fn list_media_bookmarks(
        &self,
        media_id: u64,
        sort: SortCriteria,
        desc: bool,
    ) -> Vec<Bookmark> {
        let Some(items) = self.bookmarks_by_media.get(&media_id) else {
            return Vec::new();
        };

        let mut list = items.clone();
        match sort {
            SortCriteria::Alpha => {
                list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            }
            SortCriteria::Default => {
                list.sort_by_key(|b| b.time_ms);
            }
            _ => {
                // InsertionDate and unsupported criteria keep insertion order.
            }
        }
        if desc {
            list.reverse();
        }
        list
    }

    fn add_bookmark(&mut self, media_id: u64, time_ms: i64) -> VlcResult<()> {
        if !self.media_exists(media_id) {
            return Err(VlcError::NotFound(format!("media {media_id}")));
        }
        let entries = self.bookmarks_by_media.entry(media_id).or_default();
        if entries.iter().any(|b| b.time_ms == time_ms) {
            return Ok(());
        }
        entries.push(Bookmark::new(media_id, time_ms, "", ""));
        Ok(())
    }

    fn update_bookmark(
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

        if let Some(new_name) = name {
            bookmark.name = new_name.to_string();
        }
        if let Some(new_desc) = description {
            bookmark.description = new_desc.to_string();
        }
        Ok(())
    }

    fn remove_bookmark(&mut self, media_id: u64, time_ms: i64) -> VlcResult<()> {
        let entries = self
            .bookmarks_by_media
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
        entries.retain(|b| b.time_ms != time_ms);
        Ok(())
    }

    fn remove_all_bookmarks(&mut self, media_id: u64) -> VlcResult<()> {
        let entries = self
            .bookmarks_by_media
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
        entries.clear();
        Ok(())
    }
}

/// In-memory [`PlayerBackend`] implementation for standalone use and testing.
#[derive(Debug, Default, Clone)]
pub struct InMemoryPlayer {
    pub current_time: VlcTick,
    pub length: VlcTick,
    pub current_uri: Option<String>,
}

impl InMemoryPlayer {
    pub fn new(length: VlcTick, current_uri: Option<String>) -> Self {
        Self {
            current_time: VLC_TICK_INVALID,
            length,
            current_uri,
        }
    }
}

impl PlayerBackend for InMemoryPlayer {
    fn current_time(&self) -> VlcTick {
        self.current_time
    }

    fn set_time(&mut self, time: VlcTick) {
        self.current_time = time;
    }

    fn length(&self) -> VlcTick {
        self.length
    }

    fn current_media_uri(&self) -> Option<String> {
        self.current_uri.clone()
    }
}

#[derive(Debug, Default)]
struct MediaSyncState {
    revision: u64,
    current_item_uri: Option<String>,
}

/// Pure-Rust port of `MLBookmarkModel` (`modules/gui/qt/medialibrary/mlbookmarkmodel.cpp`).
#[derive(Debug)]
pub struct MlBookmarkModel {
    bookmarks: Vec<Bookmark>,
    current_media_id: u64,
    sync_state: Mutex<MediaSyncState>,
    sort: SortCriteria,
    desc: bool,
    listener_attached: bool,
}

impl Default for MlBookmarkModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MlBookmarkModel {
    pub const COLUMN_COUNT: usize = 3;

    pub fn new() -> Self {
        Self {
            bookmarks: Vec::new(),
            current_media_id: 0,
            sync_state: Mutex::new(MediaSyncState::default()),
            sort: SortCriteria::InsertionDate,
            desc: false,
            listener_attached: false,
        }
    }

    pub fn bookmarks(&self) -> &[Bookmark] {
        &self.bookmarks
    }

    pub fn current_media_id(&self) -> u64 {
        self.current_media_id
    }

    pub fn sort_criteria(&self) -> SortCriteria {
        self.sort
    }

    pub fn sort_descending(&self) -> bool {
        self.desc
    }

    pub fn revision(&self) -> u64 {
        self.sync_state
            .lock()
            .map(|guard| guard.revision)
            .unwrap_or(0)
    }

    pub fn is_listener_attached(&self) -> bool {
        self.listener_attached
    }

    /// Port of `MLBookmarkModel::roleNames()`.
    pub fn role_names() -> HashMap<BookmarkRole, &'static str> {
        HashMap::from([
            (BookmarkRole::Name, "name"),
            (BookmarkRole::Time, "time"),
            (BookmarkRole::Position, "position"),
            (BookmarkRole::Description, "description"),
        ])
    }

    /// Port of `MLBookmarkModel::columnToRole(int column)`.
    pub fn column_to_role(column: isize) -> Option<BookmarkRole> {
        match column {
            0 => Some(BookmarkRole::Name),
            1 => Some(BookmarkRole::Time),
            2 => Some(BookmarkRole::Description),
            _ => None,
        }
    }

    /// Port of `MLBookmarkModel::data(const QModelIndex &index, int role)`.
    pub fn data(
        &self,
        player: Option<&dyn PlayerBackend>,
        index: ModelIndex,
        role: ItemDataRole,
    ) -> BookmarkValue {
        let Some(player) = player else {
            return BookmarkValue::None;
        };
        if !index.is_valid() {
            return BookmarkValue::None;
        }
        let row = index.row as usize;
        if row >= self.bookmarks.len() {
            return BookmarkValue::None;
        }

        let bookmark = &self.bookmarks[row];
        let resolved_role = match role {
            ItemDataRole::Display | ItemDataRole::Edit => match Self::column_to_role(index.column) {
                Some(r) => ItemDataRole::Bookmark(r),
                None => return BookmarkValue::None,
            },
            other => other,
        };

        match resolved_role {
            ItemDataRole::Bookmark(BookmarkRole::Name) => {
                BookmarkValue::String(bookmark.name.clone())
            }
            ItemDataRole::Bookmark(BookmarkRole::Time) => {
                BookmarkValue::String(format_hms_from_ms(bookmark.time_ms))
            }
            ItemDataRole::Bookmark(BookmarkRole::Position) => {
                let len = player.length();
                if len == 0 {
                    BookmarkValue::None
                } else {
                    BookmarkValue::Float(vlc_tick_from_ms(bookmark.time_ms) as f32 / len as f32)
                }
            }
            ItemDataRole::Bookmark(BookmarkRole::Description) => {
                BookmarkValue::String(bookmark.description.clone())
            }
            _ => BookmarkValue::None,
        }
    }

    /// Port of `MLBookmarkModel::setData(const QModelIndex &index, const QVariant &value, int role)`.
    pub fn set_data(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        index: ModelIndex,
        value: BookmarkValue,
        role: ItemDataRole,
    ) -> bool {
        if !index.is_valid() {
            return false;
        }
        let resolved_role = match role {
            ItemDataRole::Edit => match Self::column_to_role(index.column) {
                Some(r) => ItemDataRole::Bookmark(r),
                None => return false,
            },
            other => other,
        };

        let is_name_role = resolved_role == ItemDataRole::Bookmark(BookmarkRole::Name);
        let is_desc_role = resolved_role == ItemDataRole::Bookmark(BookmarkRole::Description);
        if !is_name_role && !is_desc_role {
            return false;
        }

        let Some(new_str) = value.as_str() else {
            return false;
        };

        let row = index.row as usize;
        if row >= self.bookmarks.len() {
            return false;
        }

        let update_name = index.column == 0;
        let media_id = self.bookmarks[row].media_id;
        let bookmark_time = self.bookmarks[row].time_ms;

        let res = if update_name {
            ml.update_bookmark(media_id, bookmark_time, Some(new_str), None)
        } else {
            ml.update_bookmark(media_id, bookmark_time, None, Some(new_str))
        };

        if res.is_err() {
            return false;
        }

        if self.current_media_id == media_id {
            if update_name {
                self.bookmarks[row].name = new_str.to_string();
            } else {
                self.bookmarks[row].description = new_str.to_string();
            }
        }
        true
    }

    /// Port of `MLBookmarkModel::flags(const QModelIndex &index)`.
    pub fn flags(&self, index: ModelIndex) -> ItemFlags {
        let mut flags = if index.is_valid() {
            ItemFlags::ENABLED.union(ItemFlags::SELECTABLE)
        } else {
            ItemFlags::NONE
        };
        if index.column != 1 {
            flags = flags.union(ItemFlags::EDITABLE);
        }
        flags
    }

    /// Port of `MLBookmarkModel::rowCount()`.
    pub fn row_count(&self) -> usize {
        self.bookmarks.len()
    }

    /// Port of `MLBookmarkModel::columnCount()`.
    pub fn column_count(&self) -> usize {
        Self::COLUMN_COUNT
    }

    /// Port of `MLBookmarkModel::index(int row, int column)`.
    pub fn index(&self, row: isize, column: isize) -> ModelIndex {
        ModelIndex::new(row, column)
    }

    /// Port of `MLBookmarkModel::parent(const QModelIndex &)`.
    pub fn parent(&self, _index: ModelIndex) -> ModelIndex {
        ModelIndex::invalid()
    }

    /// Port of `MLBookmarkModel::headerData(int section, Qt::Orientation orientation, int role)`.
    pub fn header_data(
        section: isize,
        orientation: Orientation,
        role: ItemDataRole,
    ) -> BookmarkValue {
        if role != ItemDataRole::Display || orientation == Orientation::Vertical {
            return BookmarkValue::None;
        }
        match section {
            0 => BookmarkValue::String("Name".to_string()),
            1 => BookmarkValue::String("Time".to_string()),
            2 => BookmarkValue::String("Description".to_string()),
            _ => BookmarkValue::None,
        }
    }

    /// Port of `MLBookmarkModel::sort(int column, Qt::SortOrder order)`.
    pub fn sort(&mut self, ml: &dyn MediaLibraryBackend, column: isize, order: SortOrder) {
        match column {
            0 => self.sort = SortCriteria::Alpha,
            // For bookmarks, default sort order is their time in the media
            1 => self.sort = SortCriteria::Default,
            // We don't support ordering by description, just ignore it
            2 => return,
            // In all other cases, just list the items as they are inserted
            _ => self.sort = SortCriteria::InsertionDate,
        }
        self.desc = order == SortOrder::Descending;
        self.refresh(ml, RefreshOperation::Refresh);
    }

    /// Port of `MLBookmarkModel::add()`.
    pub fn add(&mut self, player: &dyn PlayerBackend, ml: &mut dyn MediaLibraryBackend) {
        let current_time = player.current_time();
        if self.current_media_id == 0 {
            return;
        }

        let media_id = self.current_media_id;
        let time_ms = ms_from_vlc_tick(current_time);
        let _ = ml.add_bookmark(media_id, time_ms);

        if ml.media_exists(media_id) {
            let name = format!("Bookmark at {}", format_hms_from_ms(time_ms));
            let _ = ml.update_bookmark(media_id, time_ms, Some(&name), None);
        }

        self.refresh(ml, RefreshOperation::Refresh);
    }

    /// Port of `MLBookmarkModel::remove(const QModelIndexList &indexes)`.
    pub fn remove(&mut self, ml: &mut dyn MediaLibraryBackend, indexes: &[ModelIndex]) {
        if self.current_media_id == 0 {
            return;
        }

        let mut bookmark_time_list = Vec::new();
        for idx in indexes {
            if !idx.is_valid() {
                continue;
            }
            let row = idx.row as usize;
            if row >= self.bookmarks.len() {
                continue;
            }
            bookmark_time_list.push(self.bookmarks[row].time_ms);
        }

        for bookmark_time in bookmark_time_list {
            let _ = ml.remove_bookmark(self.current_media_id, bookmark_time);
        }

        self.refresh(ml, RefreshOperation::Refresh);
    }

    /// Port of `MLBookmarkModel::clear()`.
    pub fn clear(&mut self, ml: &mut dyn MediaLibraryBackend) {
        if self.current_media_id == 0 {
            return;
        }

        let _ = ml.remove_all_bookmarks(self.current_media_id);
        self.bookmarks.clear();
    }

    /// Port of `MLBookmarkModel::select(const QModelIndex &index)`.
    pub fn select(&self, player: &mut dyn PlayerBackend, index: ModelIndex) {
        if !index.is_valid() {
            return;
        }
        let row = index.row as usize;
        let Some(bookmark) = self.bookmarks.get(row) else {
            return;
        };
        player.set_time(vlc_tick_from_ms(bookmark.time_ms));
    }

    /// Port of `MLBookmarkModel::onCurrentMediaChanged(...)`.
    pub fn on_current_media_changed(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        media_uri: Option<&str>,
    ) {
        let (revision, uri) = {
            let mut state = match self.sync_state.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            state.revision = state.revision.saturating_add(1);
            state.current_item_uri = media_uri.map(ToString::to_string);
            (state.revision, state.current_item_uri.clone().unwrap_or_default())
        };

        let is_latest = self
            .sync_state
            .lock()
            .map(|state| state.revision == revision)
            .unwrap_or(false);
        if is_latest {
            self.update_media_id(ml, revision, &uri);
        }
    }

    /// Port of `MLBookmarkModel::onPlaybackStateChanged(...)`.
    pub fn on_playback_state_changed(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        state: PlayerState,
    ) {
        if self.current_media_id == 0 {
            return;
        }
        match state {
            PlayerState::Started => self.refresh(ml, RefreshOperation::Refresh),
            PlayerState::Stopping => self.refresh(ml, RefreshOperation::Clear),
            _ => {}
        }
    }

    /// Port of `MLBookmarkModel::playerLengthChanged()`.
    pub fn player_length_changed(&mut self, ml: &dyn MediaLibraryBackend) {
        self.refresh(ml, RefreshOperation::Refresh);
    }

    /// Port of `MLBookmarkModel::updateMediaId(uint64_t revision, const QString &mediaUri)`.
    pub fn update_media_id(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        revision: u64,
        media_uri: &str,
    ) {
        if media_uri.is_empty() {
            self.refresh(ml, RefreshOperation::Clear);
            return;
        }

        let new_ml_id = ml.get_media_id_by_mrl(media_uri).unwrap_or(0);
        let new_bookmarks = ml.list_media_bookmarks(new_ml_id, self.sort, self.desc);

        let valid = self
            .sync_state
            .lock()
            .map(|state| state.revision == revision)
            .unwrap_or(false);
        if valid {
            self.bookmarks = new_bookmarks;
            self.current_media_id = new_ml_id;
            self.refresh(ml, RefreshOperation::Refresh);
        }
    }

    /// Port of `MLBookmarkModel::refresh(RefreshOperation forceClear)`.
    pub fn refresh(&mut self, ml: &dyn MediaLibraryBackend, force_clear: RefreshOperation) {
        if self.current_media_id == 0 || force_clear == RefreshOperation::Clear {
            self.bookmarks.clear();
        } else {
            self.bookmarks = ml.list_media_bookmarks(self.current_media_id, self.sort, self.desc);
        }
    }

    /// Port of `MLBookmarkModel::initModel()`.
    pub fn init_model(&mut self, player: &dyn PlayerBackend, ml: &dyn MediaLibraryBackend) {
        let uri = {
            let mut state = match self.sync_state.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            self.listener_attached = true;
            state.current_item_uri = player.current_media_uri();
            state.current_item_uri.clone().unwrap_or_default()
        };
        let revision = self.revision();
        self.update_media_id(ml, revision, &uri);
    }

    /// Port of `MLBookmarkModel::onVlcMlEvent(const MLEvent &event)`.
    pub fn on_vlc_ml_event(&mut self, ml: &dyn MediaLibraryBackend, event: MlEventType) {
        match event {
            MlEventType::BookmarksAdded
            | MlEventType::BookmarksDeleted
            | MlEventType::BookmarksUpdated => {
                self.refresh(ml, RefreshOperation::Refresh);
            }
            MlEventType::Other(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_hms_and_metadata_roles_and_headers() {
        assert_eq!(format_hms_from_ms(-1), "--:--");
        assert_eq!(format_hms_from_ms(450), "450 ms");
        assert_eq!(format_hms_from_ms(65_000), "01:05");
        assert_eq!(format_hms_from_ms(3_661_000), "01:01:01");

        let roles = MlBookmarkModel::role_names();
        assert_eq!(roles.get(&BookmarkRole::Name), Some(&"name"));
        assert_eq!(roles.get(&BookmarkRole::Time), Some(&"time"));
        assert_eq!(roles.get(&BookmarkRole::Position), Some(&"position"));
        assert_eq!(roles.get(&BookmarkRole::Description), Some(&"description"));

        assert_eq!(MlBookmarkModel::column_to_role(0), Some(BookmarkRole::Name));
        assert_eq!(MlBookmarkModel::column_to_role(1), Some(BookmarkRole::Time));
        assert_eq!(
            MlBookmarkModel::column_to_role(2),
            Some(BookmarkRole::Description)
        );
        assert_eq!(MlBookmarkModel::column_to_role(99), None);

        assert_eq!(
            MlBookmarkModel::header_data(0, Orientation::Horizontal, ItemDataRole::Display),
            BookmarkValue::String("Name".to_string())
        );
        assert_eq!(
            MlBookmarkModel::header_data(1, Orientation::Horizontal, ItemDataRole::Display),
            BookmarkValue::String("Time".to_string())
        );
        assert_eq!(
            MlBookmarkModel::header_data(2, Orientation::Horizontal, ItemDataRole::Display),
            BookmarkValue::String("Description".to_string())
        );
        assert_eq!(
            MlBookmarkModel::header_data(0, Orientation::Vertical, ItemDataRole::Display),
            BookmarkValue::None
        );
    }

    #[test]
    fn bookmark_crud_sort_and_player_seek() {
        let mut ml = InMemoryMediaLibrary::new();
        ml.register_media(42, "file:///movie.mkv");

        let mut player = InMemoryPlayer::new(
            vlc_tick_from_sec(100),
            Some("file:///movie.mkv".to_string()),
        );

        let mut model = MlBookmarkModel::new();
        model.init_model(&player, &ml);
        assert!(model.is_listener_attached());
        assert_eq!(model.current_media_id(), 42);
        assert_eq!(model.row_count(), 0);
        assert_eq!(model.column_count(), 3);

        player.current_time = vlc_tick_from_sec(25);
        model.add(&player, &mut ml);
        player.current_time = vlc_tick_from_sec(10);
        model.add(&player, &mut ml);
        assert_eq!(model.row_count(), 2);

        // Sort by Time (column 1) ascending -> 10s first, then 25s
        model.sort(&ml, 1, SortOrder::Ascending);
        assert_eq!(model.sort_criteria(), SortCriteria::Default);
        assert_eq!(
            model.data(Some(&player), model.index(0, 1), ItemDataRole::Display),
            BookmarkValue::String("00:10".to_string())
        );
        assert_eq!(
            model.data(
                Some(&player),
                model.index(0, 0),
                ItemDataRole::Bookmark(BookmarkRole::Position)
            ),
            BookmarkValue::Float(0.10)
        );

        // Edit name (col 0) and description (col 2); col 1 is not editable
        assert!(model.flags(model.index(0, 0)).contains(ItemFlags::EDITABLE));
        assert!(!model.flags(model.index(0, 1)).contains(ItemFlags::EDITABLE));
        assert!(model.set_data(
            &mut ml,
            model.index(0, 0),
            BookmarkValue::String("Intro".to_string()),
            ItemDataRole::Edit
        ));
        assert!(model.set_data(
            &mut ml,
            model.index(0, 2),
            BookmarkValue::String("Opening scene".to_string()),
            ItemDataRole::Edit
        ));
        assert!(!model.set_data(
            &mut ml,
            model.index(0, 1),
            BookmarkValue::String("00:00".to_string()),
            ItemDataRole::Edit
        ));
        assert_eq!(
            model.data(Some(&player), model.index(0, 0), ItemDataRole::Display),
            BookmarkValue::String("Intro".to_string())
        );
        assert_eq!(
            model.data(Some(&player), model.index(0, 2), ItemDataRole::Display),
            BookmarkValue::String("Opening scene".to_string())
        );

        // Column 2 sort must be ignored without altering current sort criteria
        model.sort(&ml, 2, SortOrder::Descending);
        assert_eq!(model.sort_criteria(), SortCriteria::Default);

        // Select row 1 (25s) -> seeks player
        model.select(&mut player, model.index(1, 0));
        assert_eq!(player.current_time(), vlc_tick_from_sec(25));

        // Remove row 0, then clear remaining
        model.remove(&mut ml, &[model.index(0, 0)]);
        assert_eq!(model.row_count(), 1);
        model.clear(&mut ml);
        assert_eq!(model.row_count(), 0);
    }

    #[test]
    fn media_change_playback_state_and_ml_events() {
        let mut ml = InMemoryMediaLibrary::new();
        ml.register_media(7, "file:///track.mp3");
        ml.add_bookmark(7, 5_000).unwrap();
        ml.update_bookmark(7, 5_000, Some("Chorus"), None).unwrap();

        let mut model = MlBookmarkModel::new();
        model.on_current_media_changed(&ml, Some("file:///track.mp3"));
        assert_eq!(model.current_media_id(), 7);
        assert_eq!(model.revision(), 1);
        assert_eq!(model.row_count(), 1);

        // Stale revision update is ignored
        ml.register_media(9, "file:///other.mp3");
        model.update_media_id(&ml, 0, "file:///other.mp3");
        assert_eq!(model.current_media_id(), 7);

        // Stopping clears cached rows; Started refreshes from ML
        model.on_playback_state_changed(&ml, PlayerState::Stopping);
        assert_eq!(model.row_count(), 0);
        model.on_playback_state_changed(&ml, PlayerState::Started);
        assert_eq!(model.row_count(), 1);

        // External ML addition triggers refresh on BookmarksAdded event
        ml.add_bookmark(7, 12_000).unwrap();
        model.on_vlc_ml_event(&ml, MlEventType::BookmarksAdded);
        assert_eq!(model.row_count(), 2);

        // Empty media URI clears bookmarks
        model.on_current_media_changed(&ml, Some(""));
        assert_eq!(model.row_count(), 0);
    }
}
