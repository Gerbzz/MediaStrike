//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/playlist/playlist_model.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/playlist/playlist_model.hpp`
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (Copyright (C) 2019 VLC authors and VideoLAN)
//!
//! Provides the pure-Rust playlist list model (`PlaylistListModel`), its item roles
//! (`PlaylistRole`), duration wrapper (`VlcDuration`), item snapshot (`PlaylistItem`),
//! playlist handle (`Playlist`), and model change notifications without any Qt or
//! C FFI dependencies.

use std::collections::HashMap;
use std::ops::{Add, AddAssign, Sub, SubAssign};

use crate::prelude::*;

/// Qt `DisplayRole` constant (`Qt::DisplayRole = 0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `UserRole` constant (`Qt::UserRole = 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Item roles exposed by `PlaylistListModel` (mirrors `PlaylistListModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum PlaylistRole {
    /// Item display title (`Qt::DisplayRole`).
    TitleRole = QT_DISPLAY_ROLE,
    /// Concatenated searchable string (`Title\nArtist\nAlbum`, `Qt::UserRole`).
    FilterRole = QT_USER_ROLE,
    /// Track duration (`VlcDuration`).
    DurationRole = QT_USER_ROLE + 1,
    /// Whether this row is the currently active playlist item (`bool`).
    IsCurrentRole = QT_USER_ROLE + 2,
    /// Artist metadata string.
    ArtistRole = QT_USER_ROLE + 3,
    /// Album metadata string.
    AlbumRole = QT_USER_ROLE + 4,
    /// Artwork URL string.
    ArtworkRole = QT_USER_ROLE + 5,
    /// Media URL string.
    UrlRole = QT_USER_ROLE + 6,
    /// Whether the underlying input item has been preparsed (`bool`).
    PreparsedRole = QT_USER_ROLE + 7,
}

impl PlaylistRole {
    /// Converts a raw integer role ID into a `PlaylistRole`, if recognized.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            QT_DISPLAY_ROLE => Some(Self::TitleRole),
            x if x == QT_USER_ROLE => Some(Self::FilterRole),
            x if x == QT_USER_ROLE + 1 => Some(Self::DurationRole),
            x if x == QT_USER_ROLE + 2 => Some(Self::IsCurrentRole),
            x if x == QT_USER_ROLE + 3 => Some(Self::ArtistRole),
            x if x == QT_USER_ROLE + 4 => Some(Self::AlbumRole),
            x if x == QT_USER_ROLE + 5 => Some(Self::ArtworkRole),
            x if x == QT_USER_ROLE + 6 => Some(Self::UrlRole),
            x if x == QT_USER_ROLE + 7 => Some(Self::PreparsedRole),
            _ => None,
        }
    }

    /// Returns the QML role name matching `PlaylistListModel::roleNames()`.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::FilterRole => "filter",
            Self::PreparsedRole => "preparsed",
            Self::TitleRole => "title",
            Self::DurationRole => "duration",
            Self::IsCurrentRole => "isCurrent",
            Self::ArtistRole => "artist",
            Self::AlbumRole => "album",
            Self::ArtworkRole => "artwork",
            Self::UrlRole => "url",
        }
    }
}

/// Duration value wrapper mirroring `VLCDuration` from `util/vlctick.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl Default for VlcDuration {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VlcDuration {
    /// Creates an invalid/unset duration (`VLC_TICK_INVALID`).
    pub const fn invalid() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
            valid: false,
        }
    }

    /// Creates a duration from raw VLC ticks (`VlcTick`).
    ///
    /// Matches `VLCDuration(vlc_tick_t)` semantics where `VLC_TICK_INVALID`
    /// produces an invalid duration and non-invalid ticks produce a valid one.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        if ticks == VLC_TICK_INVALID {
            Self::invalid()
        } else {
            Self { ticks, valid: true }
        }
    }

    /// Creates a valid duration from milliseconds (0 ms yields `valid = true, ticks = 0`).
    pub const fn from_ms(ms: i64) -> Self {
        Self {
            ticks: vlc_tick_from_ms(ms),
            valid: true,
        }
    }

    /// Creates a valid duration from whole seconds.
    pub const fn from_sec(sec: i64) -> Self {
        Self {
            ticks: vlc_tick_from_sec(sec),
            valid: true,
        }
    }

    /// Returns `true` if this duration holds a valid value.
    pub const fn valid(self) -> bool {
        self.valid
    }

    /// Returns the underlying `VlcTick` value.
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Converts the duration to milliseconds.
    pub const fn as_milliseconds(self) -> i64 {
        if self.valid {
            ms_from_vlc_tick(self.ticks)
        } else {
            0
        }
    }

    /// Converts the duration to whole seconds.
    pub const fn as_seconds(self) -> i64 {
        if self.valid {
            sec_from_vlc_tick(self.ticks)
        } else {
            0
        }
    }

    /// Converts the duration to floating-point seconds.
    pub fn to_secf(self) -> f64 {
        if self.valid {
            self.ticks as f64 / CLOCK_FREQ as f64
        } else {
            0.0
        }
    }

    /// Sums a slice of durations, ignoring invalid entries unless all are invalid.
    pub fn sum(durations: &[VlcDuration]) -> Self {
        let mut total = Self::invalid();
        for &d in durations {
            total += d;
        }
        total
    }
}

impl Add for VlcDuration {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        match (self.valid, rhs.valid) {
            (false, false) => Self::invalid(),
            (true, false) => self,
            (false, true) => rhs,
            (true, true) => Self {
                ticks: self.ticks.saturating_add(rhs.ticks),
                valid: true,
            },
        }
    }
}

impl AddAssign for VlcDuration {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl Sub for VlcDuration {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        match (self.valid, rhs.valid) {
            (true, true) => Self {
                ticks: self.ticks.saturating_sub(rhs.ticks),
                valid: true,
            },
            (true, false) => self,
            (false, _) => Self::invalid(),
        }
    }
}

impl SubAssign for VlcDuration {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

/// Cached playlist item wrapper mirroring `PlaylistItem` (`playlist_item.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    /// Non-zero unique handle identifier (`0` represents a null item).
    pub id: u64,
    /// Selection flag cached by the UI model.
    pub selected: bool,
    /// Whether input item preparsing has completed.
    pub preparsed: bool,
    /// Cached track title.
    pub title: String,
    /// Cached artist name.
    pub artist: String,
    /// Cached album title.
    pub album: String,
    /// Cached artwork URL.
    pub artwork: String,
    /// Cached duration.
    pub duration: VlcDuration,
    /// Cached media URL.
    pub url: String,
    /// Additional synchronized metadata map.
    pub meta: VlcMeta,
}

impl Default for PlaylistItem {
    fn default() -> Self {
        Self {
            id: 0,
            selected: false,
            preparsed: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            artwork: String::new(),
            duration: VlcDuration::invalid(),
            url: String::new(),
            meta: VlcMeta::new(),
        }
    }
}

impl PlaylistItem {
    /// Creates a new `PlaylistItem` with the given identifier and title.
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            ..Self::default()
        }
    }

    /// Returns `true` if this wrapper refers to a valid (non-null) item.
    pub const fn is_valid(&self) -> bool {
        self.id != 0
    }

    /// Returns whether the item has been preparsed.
    pub const fn is_preparsed(&self) -> bool {
        self.preparsed
    }

    /// Returns whether the item is currently selected.
    pub const fn is_selected(&self) -> bool {
        self.selected
    }

    /// Updates the selection flag.
    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }

    /// Returns the cached title.
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Returns the cached artist.
    pub fn get_artist(&self) -> &str {
        &self.artist
    }

    /// Returns the cached album.
    pub fn get_album(&self) -> &str {
        &self.album
    }

    /// Returns the cached artwork URL.
    pub fn get_artwork(&self) -> &str {
        &self.artwork
    }

    /// Returns the cached duration.
    pub const fn get_duration(&self) -> VlcDuration {
        self.duration
    }

    /// Returns the cached media URL.
    pub fn get_url(&self) -> &str {
        &self.url
    }

    /// Synchronizes title/artist/album/artwork fields from `self.meta` when present.
    pub fn sync_from_meta(&mut self) {
        if let Some(title) = self.meta.get("title") {
            self.title = title.to_owned();
        }
        if let Some(artist) = self.meta.get("artist") {
            self.artist = artist.to_owned();
        }
        if let Some(album) = self.meta.get("album") {
            self.album = album.to_owned();
        }
        if let Some(artwork) = self.meta.get("artwork") {
            self.artwork = artwork.to_owned();
        }
    }
}

/// Lightweight playlist handle mirroring `Playlist` (`playlist_common.hpp`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Playlist {
    /// Optional non-zero identifier of the underlying `vlc_playlist_t`.
    pub id: Option<u64>,
    /// Initial snapshot of items associated with this playlist handle.
    pub items: Vec<PlaylistItem>,
    /// Current active item index (`-1` when none).
    pub current_index: isize,
}

impl Playlist {
    /// Creates an empty, unattached `Playlist` handle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `Playlist` handle with a numeric playlist ID.
    pub fn with_id(id: u64) -> Self {
        Self {
            id: Some(id),
            items: Vec::new(),
            current_index: -1,
        }
    }

    /// Creates a `Playlist` handle pre-populated with items and optional current index.
    pub fn from_items(id: u64, items: Vec<PlaylistItem>, current_index: isize) -> Self {
        Self {
            id: Some(id),
            items,
            current_index,
        }
    }
}

/// Row/column index mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: isize,
    pub column: isize,
    pub valid: bool,
}

impl ModelIndex {
    /// Creates a valid `ModelIndex` at `(row, column)`.
    pub const fn new(row: isize, column: isize) -> Self {
        Self {
            row,
            column,
            valid: row >= 0 && column >= 0,
        }
    }

    /// Creates an invalid `ModelIndex`.
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }

    /// Returns the row index.
    pub const fn row(self) -> isize {
        self.row
    }
}

/// Typed return value from `PlaylistListModel::data()` (mirrors `QVariant`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistRoleData {
    Empty,
    Text(String),
    Duration(VlcDuration),
    Bool(bool),
}

impl PlaylistRoleData {
    /// Converts this role value into a `crate::prelude::VlcValue`.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Empty => VlcValue::Void,
            Self::Text(s) => VlcValue::String(s.clone()),
            Self::Duration(d) => VlcValue::Int(d.to_vlc_tick()),
            Self::Bool(b) => VlcValue::Bool(*b),
        }
    }
}

/// Signals emitted by `PlaylistListModel` mirroring the Qt `signals:` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistSignal {
    PlaylistChanged(Option<u64>),
    CurrentIndexChanged(isize),
    CountChanged(usize),
    DataChanged {
        first_row: usize,
        last_row: usize,
        roles: Vec<PlaylistRole>,
    },
}

/// Private state backing `PlaylistListModel` (mirrors `PlaylistListModelPrivate`).
#[derive(Debug, Clone, Default)]
struct PlaylistListModelPrivate {
    playlist: Option<Playlist>,
    items: Vec<PlaylistItem>,
    current: isize,
    duration: VlcDuration,
    signals: Vec<PlaylistSignal>,
}

impl PlaylistListModelPrivate {
    fn new() -> Self {
        Self {
            playlist: None,
            items: Vec::new(),
            current: -1,
            duration: VlcDuration::invalid(),
            signals: Vec::new(),
        }
    }

    fn recompute_duration(&mut self) {
        let mut total = VlcDuration::invalid();
        for item in &self.items {
            total += item.get_duration();
        }
        self.duration = total;
    }

    fn on_items_reset(&mut self, new_content: Vec<PlaylistItem>) {
        self.items = new_content;
        self.recompute_duration();
        if self.current >= self.items.len() as isize {
            self.current = -1;
        }
        let count = self.items.len();
        self.signals.push(PlaylistSignal::CountChanged(count));
    }

    fn on_items_added(&mut self, added: Vec<PlaylistItem>, index: usize) -> VlcResult<()> {
        if index > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds for {} items",
                self.items.len()
            )));
        }
        let added_len = added.len();
        for item in &added {
            self.duration += item.get_duration();
        }
        self.items.splice(index..index, added);
        if self.current >= index as isize {
            self.current += added_len as isize;
        }
        self.signals
            .push(PlaylistSignal::CountChanged(self.items.len()));
        Ok(())
    }

    fn on_items_removed(&mut self, index: usize, count: usize) -> VlcResult<()> {
        let end = index.checked_add(count).ok_or_else(|| {
            VlcError::InvalidArg("removal range overflow".to_string())
        })?;
        if end > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "removal range {index}..{end} out of bounds for {} items",
                self.items.len()
            )));
        }

        for item in &self.items[index..end] {
            self.duration -= item.get_duration();
        }
        self.items.drain(index..end);

        // If duration reached 0 while still marked valid, recompute from remaining items
        // in case all valid-duration items were removed.
        if self.duration.to_vlc_tick() == 0 && self.duration.valid() {
            self.recompute_duration();
        }

        if self.current >= index as isize {
            if self.current < end as isize {
                self.current = -1;
                self.signals.push(PlaylistSignal::CurrentIndexChanged(-1));
            } else {
                self.current -= count as isize;
                self.signals
                    .push(PlaylistSignal::CurrentIndexChanged(self.current));
            }
        }

        self.signals
            .push(PlaylistSignal::CountChanged(self.items.len()));
        Ok(())
    }

    fn notify_items_changed(&mut self, idx: usize, count: usize, roles: Vec<PlaylistRole>) {
        if count == 0 || idx >= self.items.len() {
            return;
        }
        let last_row = (idx + count - 1).min(self.items.len() - 1);
        self.signals.push(PlaylistSignal::DataChanged {
            first_row: idx,
            last_row,
            roles,
        });
    }

    fn on_current_item_changed(&mut self, index: isize) {
        let old_current = self.current;
        self.current = index;
        if old_current >= 0 {
            self.notify_items_changed(old_current as usize, 1, vec![PlaylistRole::IsCurrentRole]);
        }
        if index >= 0 {
            self.notify_items_changed(index as usize, 1, vec![PlaylistRole::IsCurrentRole]);
        }
        self.signals.push(PlaylistSignal::CurrentIndexChanged(index));
    }
}

/// Qt-compatible list model for the VLC play queue (mirrors `vlc::playlist::PlaylistListModel`).
#[derive(Debug, Clone, Default)]
pub struct PlaylistListModel {
    d: PlaylistListModelPrivate,
}

impl PlaylistListModel {
    /// Constructs an unattached `PlaylistListModel` (`PlaylistListModel(QObject *parent = nullptr)`).
    pub fn new() -> Self {
        Self {
            d: PlaylistListModelPrivate::new(),
        }
    }

    /// Constructs a `PlaylistListModel` bound to an existing `Playlist`.
    pub fn with_playlist(playlist: Playlist) -> Self {
        let mut model = Self::new();
        model.set_playlist(Some(playlist));
        model
    }

    /// Returns the role ID-to-name mapping (`PlaylistListModel::roleNames()`).
    pub fn role_names() -> HashMap<i32, &'static str> {
        let roles = [
            PlaylistRole::FilterRole,
            PlaylistRole::PreparsedRole,
            PlaylistRole::TitleRole,
            PlaylistRole::DurationRole,
            PlaylistRole::IsCurrentRole,
            PlaylistRole::ArtistRole,
            PlaylistRole::AlbumRole,
            PlaylistRole::ArtworkRole,
            PlaylistRole::UrlRole,
        ];
        roles
            .into_iter()
            .map(|r| (r as i32, r.role_name()))
            .collect()
    }

    /// Returns the number of rows in the model (`rowCount`).
    ///
    /// Returns `0` when no playlist is attached or when `parent` is a valid child index.
    pub fn row_count(&self, parent: Option<&ModelIndex>) -> usize {
        if let Some(p) = parent {
            if p.valid {
                return 0;
            }
        }
        if self.d.playlist.is_none() {
            return 0;
        }
        self.d.items.len()
    }

    /// Returns the aggregate duration of all valid items in the playlist (`getDuration`).
    pub const fn get_duration(&self) -> VlcDuration {
        self.d.duration
    }

    /// Retrieves role data for `index` and `role` (`data(const QModelIndex&, int)`).
    pub fn data(&self, index: &ModelIndex, role: i32) -> PlaylistRoleData {
        if self.d.playlist.is_none() {
            return PlaylistRoleData::Empty;
        }
        let row = index.row();
        if row < 0 || (row as usize) >= self.d.items.len() {
            return PlaylistRoleData::Empty;
        }
        let row_idx = row as usize;
        let item = &self.d.items[row_idx];

        match PlaylistRole::from_i32(role) {
            Some(PlaylistRole::FilterRole) => PlaylistRoleData::Text(format!(
                "{}\n{}\n{}",
                item.get_title(),
                item.get_artist(),
                item.get_album()
            )),
            Some(PlaylistRole::TitleRole) => PlaylistRoleData::Text(item.get_title().to_owned()),
            Some(PlaylistRole::IsCurrentRole) => {
                PlaylistRoleData::Bool(row == self.d.current)
            }
            Some(PlaylistRole::DurationRole) => PlaylistRoleData::Duration(item.get_duration()),
            Some(PlaylistRole::ArtistRole) => PlaylistRoleData::Text(item.get_artist().to_owned()),
            Some(PlaylistRole::AlbumRole) => PlaylistRoleData::Text(item.get_album().to_owned()),
            Some(PlaylistRole::ArtworkRole) => {
                PlaylistRoleData::Text(item.get_artwork().to_owned())
            }
            Some(PlaylistRole::UrlRole) => PlaylistRoleData::Text(item.get_url().to_owned()),
            Some(PlaylistRole::PreparsedRole) => PlaylistRoleData::Bool(item.is_preparsed()),
            None => PlaylistRoleData::Empty,
        }
    }

    /// Returns a reference to the item at `index` (`itemAt(int index)`).
    pub fn item_at(&self, index: usize) -> VlcResult<&PlaylistItem> {
        self.d.items.get(index).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "playlist item index {index} out of bounds (count = {})",
                self.d.items.len()
            ))
        })
    }

    /// Removes the items at the specified indexes (`removeItems`).
    pub fn remove_items(&mut self, indexes: &[usize]) -> VlcResult<()> {
        if self.d.playlist.is_none() || indexes.is_empty() {
            return Ok(());
        }

        let len = self.d.items.len();
        let mut sorted = indexes.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        if let Some(&bad) = sorted.iter().find(|&&idx| idx >= len) {
            return Err(VlcError::InvalidArg(format!(
                "remove index {bad} out of bounds (count = {len})"
            )));
        }

        // Remove from highest index down to keep lower indices stable.
        for idx in sorted.into_iter().rev() {
            self.d.on_items_removed(idx, 1)?;
        }
        Ok(())
    }

    /// Computes the post-move target index given sorted source indexes and a pre-move target.
    ///
    /// Mirrors `getMovePostTarget` in `playlist_model.cpp`.
    pub fn get_move_post_target(sorted_indexes_to_move: &[usize], pre_target: usize) -> usize {
        let mut post_target = pre_target;
        for &index in sorted_indexes_to_move {
            if index >= pre_target {
                break;
            }
            post_target = post_target.saturating_sub(1);
        }
        post_target
    }

    /// Moves items specified by `indexes` to `pre_target` interpreted *before* the move (`moveItemsPre`).
    pub fn move_items_pre(&mut self, indexes: &[usize], pre_target: usize) -> VlcResult<()> {
        self.move_items(indexes, pre_target, true)
    }

    /// Moves items specified by `indexes` to `post_target` interpreted *after* the move (`moveItemsPost`).
    pub fn move_items_post(&mut self, indexes: &[usize], post_target: usize) -> VlcResult<()> {
        self.move_items(indexes, post_target, false)
    }

    /// Shared move helper (`PlaylistListModel::moveItems`).
    fn move_items(&mut self, indexes: &[usize], target: usize, is_pre_target: bool) -> VlcResult<()> {
        if self.d.playlist.is_none() || indexes.is_empty() {
            return Ok(());
        }

        let len = self.d.items.len();
        let mut sorted = indexes.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        if let Some(&bad) = sorted.iter().find(|&&idx| idx >= len) {
            return Err(VlcError::InvalidArg(format!(
                "move index {bad} out of bounds (count = {len})"
            )));
        }

        let post_target = if is_pre_target {
            Self::get_move_post_target(&sorted, target)
        } else {
            target
        };

        let current_id = if self.d.current >= 0 && (self.d.current as usize) < len {
            Some(self.d.items[self.d.current as usize].id)
        } else {
            None
        };

        let mut is_moved = vec![false; len];
        for &idx in &sorted {
            is_moved[idx] = true;
        }

        let mut moved = Vec::with_capacity(sorted.len());
        let mut remaining = Vec::with_capacity(len - sorted.len());
        for (idx, item) in self.d.items.drain(..).enumerate() {
            if is_moved[idx] {
                moved.push(item);
            } else {
                remaining.push(item);
            }
        }

        let insert_at = post_target.min(remaining.len());
        remaining.splice(insert_at..insert_at, moved);
        self.d.items = remaining;

        if let Some(cid) = current_id {
            if let Some(new_pos) = self.d.items.iter().position(|item| item.id == cid) {
                if new_pos as isize != self.d.current {
                    self.d.on_current_item_changed(new_pos as isize);
                }
            }
        }

        self.d
            .notify_items_changed(0, self.d.items.len(), Vec::new());
        Ok(())
    }

    /// Returns the currently active item index (`-1` if none) (`getCurrentIndex`).
    pub const fn get_current_index(&self) -> isize {
        self.d.current
    }

    /// Returns valid `PlaylistItem` clones for the requested `indexes` (`getItemsForIndexes`).
    pub fn get_items_for_indexes(&self, indexes: &[isize]) -> Vec<PlaylistItem> {
        let mut out = Vec::new();
        let len = self.d.items.len() as isize;
        for &index in indexes {
            if index < 0 || index >= len {
                continue;
            }
            let item = &self.d.items[index as usize];
            if item.is_valid() {
                out.push(item.clone());
            }
        }
        out
    }

    /// Returns the currently attached `Playlist` handle, if any (`getPlaylist`).
    pub fn get_playlist(&self) -> Option<Playlist> {
        self.d.playlist.as_ref().map(|p| Playlist {
            id: p.id,
            items: self.d.items.clone(),
            current_index: self.d.current,
        })
    }

    /// Attaches or detaches the underlying `Playlist` (`setPlaylist`).
    pub fn set_playlist(&mut self, playlist: Option<Playlist>) {
        let playlist_id = playlist.as_ref().and_then(|p| p.id);
        self.d.playlist = playlist.clone();
        if let Some(pl) = playlist {
            let current = pl.current_index;
            self.d.on_items_reset(pl.items);
            self.d.on_current_item_changed(current);
        } else {
            self.d.on_items_reset(Vec::new());
            self.d.on_current_item_changed(-1);
        }
        self.d
            .signals
            .push(PlaylistSignal::PlaylistChanged(playlist_id));
    }

    /// Appends or inserts items at `index` (mirrors `onItemsAdded`).
    pub fn insert_items(&mut self, index: usize, items: Vec<PlaylistItem>) -> VlcResult<()> {
        if self.d.playlist.is_none() {
            return Err(VlcError::NoObj);
        }
        self.d.on_items_added(items, index)
    }

    /// Replaces metadata for items starting at `index` (mirrors `on_playlist_items_updated`).
    pub fn update_items(&mut self, index: usize, updated: Vec<PlaylistItem>) -> VlcResult<()> {
        let end = index
            .checked_add(updated.len())
            .ok_or_else(|| VlcError::InvalidArg("update range overflow".to_string()))?;
        if end > self.d.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "update range {index}..{end} out of bounds (count = {})",
                self.d.items.len()
            )));
        }
        let count = updated.len();
        for (offset, item) in updated.into_iter().enumerate() {
            self.d.items[index + offset] = item;
        }
        self.d.recompute_duration();
        self.d.notify_items_changed(index, count, Vec::new());
        Ok(())
    }

    /// Updates the current active item index and emits `CurrentIndexChanged` / `IsCurrentRole`.
    pub fn set_current_index(&mut self, index: isize) -> VlcResult<()> {
        if index < -1 || index >= self.d.items.len() as isize {
            return Err(VlcError::InvalidArg(format!(
                "current index {index} out of bounds (count = {})",
                self.d.items.len()
            )));
        }
        self.d.on_current_item_changed(index);
        Ok(())
    }

    /// Drains and returns all queued signals emitted since the last call.
    pub fn take_signals(&mut self) -> Vec<PlaylistSignal> {
        std::mem::take(&mut self.d.signals)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_item(id: u64, title: &str, artist: &str, album: &str, ms: i64) -> PlaylistItem {
        PlaylistItem {
            id,
            selected: false,
            preparsed: true,
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
            artwork: format!("https://example.invalid/art/{id}.png"),
            duration: VlcDuration::from_ms(ms),
            url: format!("file:///media/{id}.flac"),
            meta: VlcMeta::new(),
        }
    }

    #[test]
    fn test_roles_and_data_lookup() {
        let role_names = PlaylistListModel::role_names();
        assert_eq!(role_names.get(&(PlaylistRole::TitleRole as i32)), Some(&"title"));
        assert_eq!(role_names.get(&(PlaylistRole::FilterRole as i32)), Some(&"filter"));
        assert_eq!(role_names.get(&(PlaylistRole::PreparsedRole as i32)), Some(&"preparsed"));
        assert_eq!(role_names.len(), 9);

        let items = vec![
            make_item(1, "Track One", "Artist A", "Album X", 120_000),
            make_item(2, "Track Two", "Artist B", "Album Y", 90_000),
        ];
        let model = PlaylistListModel::with_playlist(Playlist::from_items(42, items, 1));

        assert_eq!(model.row_count(None), 2);
        assert_eq!(model.get_current_index(), 1);
        assert_eq!(model.get_duration(), VlcDuration::from_ms(210_000));

        let idx0 = ModelIndex::new(0, 0);
        let idx1 = ModelIndex::new(1, 0);
        assert_eq!(
            model.data(&idx0, PlaylistRole::TitleRole as i32),
            PlaylistRoleData::Text("Track One".to_string())
        );
        assert_eq!(
            model.data(&idx0, PlaylistRole::FilterRole as i32),
            PlaylistRoleData::Text("Track One\nArtist A\nAlbum X".to_string())
        );
        assert_eq!(
            model.data(&idx0, PlaylistRole::IsCurrentRole as i32),
            PlaylistRoleData::Bool(false)
        );
        assert_eq!(
            model.data(&idx1, PlaylistRole::IsCurrentRole as i32),
            PlaylistRoleData::Bool(true)
        );
    }

    #[test]
    fn test_move_items_pre_and_post_targets() {
        assert_eq!(PlaylistListModel::get_move_post_target(&[1, 2], 4), 2);
        assert_eq!(PlaylistListModel::get_move_post_target(&[3], 1), 1);

        let items = vec![
            make_item(10, "A", "", "", 1_000),
            make_item(20, "B", "", "", 2_000),
            make_item(30, "C", "", "", 3_000),
            make_item(40, "D", "", "", 4_000),
        ];
        let mut model = PlaylistListModel::with_playlist(Playlist::from_items(7, items, 1));

        // Move item 1 ("B", currently active) before index 4 -> lands at index 3.
        model.move_items_pre(&[1], 4).unwrap();
        let titles: Vec<&str> = (0..4)
            .map(|i| model.item_at(i).unwrap().get_title())
            .collect();
        assert_eq!(titles, vec!["A", "C", "D", "B"]);
        assert_eq!(model.get_current_index(), 3);

        // Move item 3 ("B") to post-target 0 -> lands at index 0.
        model.move_items_post(&[3], 0).unwrap();
        let titles: Vec<&str> = (0..4)
            .map(|i| model.item_at(i).unwrap().get_title())
            .collect();
        assert_eq!(titles, vec!["B", "A", "C", "D"]);
        assert_eq!(model.get_current_index(), 0);
    }

    #[test]
    fn test_remove_items_and_duration_recompute() {
        let mut items = vec![
            make_item(1, "Keep Invalid", "", "", 0),
            make_item(2, "Short", "", "", 5_000),
            make_item(3, "Long", "", "", 15_000),
        ];
        items[0].duration = VlcDuration::invalid();

        let mut model = PlaylistListModel::with_playlist(Playlist::from_items(9, items, 2));
        assert_eq!(model.get_duration(), VlcDuration::from_ms(20_000));

        // Removing both valid-duration items resets duration back to invalid.
        model.remove_items(&[1, 2]).unwrap();
        assert_eq!(model.row_count(None), 1);
        assert!(!model.get_duration().valid());
        assert_eq!(model.get_current_index(), -1);
    }

    #[test]
    fn test_get_items_for_indexes_and_bounds_errors() {
        let items = vec![
            make_item(100, "First", "", "", 1_000),
            PlaylistItem::default(), // id = 0 (invalid/null item)
            make_item(200, "Third", "", "", 2_000),
        ];
        let mut model = PlaylistListModel::with_playlist(Playlist::from_items(3, items, -1));

        let picked = model.get_items_for_indexes(&[-1, 0, 1, 2, 99]);
        assert_eq!(picked.len(), 2);
        assert_eq!(picked[0].id, 100);
        assert_eq!(picked[1].id, 200);

        assert!(model.remove_items(&[5]).is_err());
        assert!(model.move_items_pre(&[5], 0).is_err());
        assert!(model.item_at(3).is_err());
    }
}
