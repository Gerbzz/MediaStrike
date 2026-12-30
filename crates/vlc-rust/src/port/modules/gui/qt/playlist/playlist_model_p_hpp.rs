//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/playlist/playlist_model_p.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/playlist/playlist_model_p.hpp`
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later) for associated Qt model code.

use std::collections::VecDeque;
use std::ops::{Add, AddAssign, Sub, SubAssign};

use crate::prelude::*;

/// Opaque handle representing a core `vlc_playlist_t` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct PlaylistId(pub u64);

/// Opaque handle representing a `vlc_playlist_listener_id` registration.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct PlaylistListenerId(pub u64);

/// Opaque handle representing the owning `PlaylistListModel` (`q_ptr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct PlaylistModelHandle(pub usize);

/// Qt model data roles exposed by `PlaylistListModel::Roles` (`playlist_model.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum PlaylistRole {
    /// `Qt::DisplayRole` (0)
    TitleRole = 0,
    /// `Qt::UserRole` (0x0100)
    FilterRole = 0x0100,
    DurationRole = 0x0101,
    IsCurrentRole = 0x0102,
    ArtistRole = 0x0103,
    AlbumRole = 0x0104,
    ArtworkRole = 0x0105,
    UrlRole = 0x0106,
    PreparsedRole = 0x0107,
}

/// Duration value matching Qt `VLCDuration` (`util/vlctick.hpp` / `util/vlctick.cpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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
    /// Creates an invalid / unset duration (`VLCDuration()`).
    pub const fn invalid() -> Self {
        Self {
            ticks: 0,
            valid: false,
        }
    }

    /// Creates a valid duration from VLC microsecond ticks (`VLCDuration(vlc_tick_t)`).
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Creates a valid duration from milliseconds (`VLCDuration::fromMS`).
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    /// Returns `true` if this duration holds a valid value.
    pub const fn valid(self) -> bool {
        self.valid
    }

    /// Returns the raw `vlc_tick_t` value (`VLCTick::toVLCTick`).
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Returns whole seconds truncated toward zero (`asSeconds`).
    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }

    /// Returns whole milliseconds truncated toward zero (`asMilliseconds`).
    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }
}

impl Add for VlcDuration {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        if self.valid || rhs.valid {
            Self {
                ticks: self.ticks.saturating_add(rhs.ticks),
                valid: true,
            }
        } else {
            Self::invalid()
        }
    }
}

impl AddAssign for VlcDuration {
    fn add_assign(&mut self, rhs: Self) {
        self.valid |= rhs.valid;
        self.ticks = self.ticks.saturating_add(rhs.ticks);
    }
}

impl Sub for VlcDuration {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        if self.valid || rhs.valid {
            Self {
                ticks: self.ticks.saturating_sub(rhs.ticks),
                valid: true,
            }
        } else {
            Self::invalid()
        }
    }
}

impl SubAssign for VlcDuration {
    fn sub_assign(&mut self, rhs: Self) {
        self.valid |= rhs.valid;
        self.ticks = self.ticks.saturating_sub(rhs.ticks);
    }
}

/// Cached playlist item representation (`PlaylistItem` in `playlist_item.hpp`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaylistItem {
    pub id: u64,
    pub selected: bool,
    pub preparsed: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork: String,
    pub duration: VlcDuration,
    pub url: String,
    pub meta: VlcMeta,
}

impl PlaylistItem {
    /// Creates a new `PlaylistItem` with a title and duration.
    pub fn new(id: u64, title: impl Into<String>, duration: VlcDuration) -> Self {
        Self {
            id,
            title: title.into(),
            duration,
            ..Self::default()
        }
    }

    /// Returns the cached item duration (`PlaylistItem::getDuration`).
    pub const fn duration(&self) -> VlcDuration {
        self.duration
    }
}

/// Model-change notifications emitted to the owning `PlaylistListModel` (`q_ptr`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelNotification {
    BeginResetModel,
    EndResetModel,
    BeginInsertRows {
        first: usize,
        last: usize,
    },
    EndInsertRows,
    BeginMoveRows {
        source_first: usize,
        source_last: usize,
        destination_row: usize,
    },
    EndMoveRows,
    BeginRemoveRows {
        first: usize,
        last: usize,
    },
    EndRemoveRows,
    DataChanged {
        first: usize,
        last: usize,
        roles: Vec<PlaylistRole>,
    },
    CountChanged(usize),
    CurrentIndexChanged(isize),
    ListenerDetached {
        playlist: PlaylistId,
        listener: PlaylistListenerId,
    },
}

type QueuedTask = Box<dyn FnOnce(&mut PlaylistListModelPrivate)>;

/// Pure-Rust port of `vlc::playlist::PlaylistListModelPrivate`.
///
/// Mirrors the non-copyable (`Q_DISABLE_COPY`) private pimpl state of
/// `PlaylistListModel`: holds the UI-thread item cache, current item index,
/// accumulated duration, playlist/listener handles, queued async callbacks,
/// and emitted model notifications.
pub struct PlaylistListModelPrivate {
    pub q_ptr: PlaylistModelHandle,
    pub m_playlist: Option<PlaylistId>,
    pub m_listener: Option<PlaylistListenerId>,
    /// UI-thread item list (`QVector<PlaylistItem> m_items`).
    pub m_items: Vec<PlaylistItem>,
    /// Current playing index, or `-1` when unset (`ssize_t m_current = -1`).
    pub m_current: isize,
    /// Accumulated playlist duration (`VLCDuration m_duration`).
    pub m_duration: VlcDuration,
    queued_calls: VecDeque<QueuedTask>,
    notifications: Vec<ModelNotification>,
}

impl PlaylistListModelPrivate {
    /// Constructs a new `PlaylistListModelPrivate` bound to `playlist_list` (`q_ptr`).
    pub fn new(playlist_list: PlaylistModelHandle) -> Self {
        Self {
            q_ptr: playlist_list,
            m_playlist: None,
            m_listener: None,
            m_items: Vec::new(),
            m_current: -1,
            m_duration: VlcDuration::default(),
            queued_calls: VecDeque::new(),
            notifications: Vec::new(),
        }
    }

    /// Returns the owning model handle (`Q_Q(PlaylistListModel)`).
    pub const fn q_func(&self) -> PlaylistModelHandle {
        self.q_ptr
    }

    /// Attaches a playlist handle and listener ID to this private model.
    pub fn attach_playlist(&mut self, playlist: PlaylistId, listener: PlaylistListenerId) {
        self.detach_playlist();
        self.m_playlist = Some(playlist);
        self.m_listener = Some(listener);
    }

    /// Detaches any active playlist listener, mirroring `~PlaylistListModelPrivate()`.
    pub fn detach_playlist(&mut self) {
        if let (Some(playlist), Some(listener)) = (self.m_playlist.take(), self.m_listener.take()) {
            self.notifications
                .push(ModelNotification::ListenerDetached { playlist, listener });
        } else {
            self.m_playlist = None;
            self.m_listener = None;
        }
    }

    /// Enqueues `fun` to run on the object/UI thread (`callAsync` via `Qt::QueuedConnection`).
    pub fn call_async<F>(&mut self, fun: F)
    where
        F: FnOnce(&mut Self) + 'static,
    {
        self.queued_calls.push_back(Box::new(fun));
    }

    /// Number of pending queued callbacks waiting to execute on the UI thread.
    pub fn pending_async_count(&self) -> usize {
        self.queued_calls.len()
    }

    /// Executes all currently queued async callbacks in FIFO order.
    ///
    /// Returns the number of callbacks executed.
    pub fn flush_async(&mut self) -> usize {
        let mut executed = 0usize;
        while let Some(task) = self.queued_calls.pop_front() {
            task(self);
            executed += 1;
        }
        executed
    }

    /// Replaces the entire item list and recalculates total duration (`onItemsReset`).
    pub fn on_items_reset(&mut self, items: Vec<PlaylistItem>) {
        self.notifications.push(ModelNotification::BeginResetModel);
        self.m_items = items;
        self.notifications.push(ModelNotification::EndResetModel);

        self.m_duration = VlcDuration::invalid();
        for item in &self.m_items {
            self.m_duration += item.duration();
        }

        self.notifications
            .push(ModelNotification::CountChanged(self.m_items.len()));
    }

    /// Inserts `added` items starting at `index` and updates duration (`onItemsAdded`).
    pub fn on_items_added(&mut self, added: Vec<PlaylistItem>, index: usize) -> VlcResult<()> {
        if index > self.m_items.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds for len {}",
                self.m_items.len()
            )));
        }

        let count = added.len();
        if count == 0 {
            self.notifications
                .push(ModelNotification::CountChanged(self.m_items.len()));
            return Ok(());
        }

        let last = index + count - 1;
        self.notifications
            .push(ModelNotification::BeginInsertRows { first: index, last });
        for item in &added {
            self.m_duration += item.duration();
        }
        self.m_items.splice(index..index, added);
        self.notifications.push(ModelNotification::EndInsertRows);
        self.notifications
            .push(ModelNotification::CountChanged(self.m_items.len()));
        Ok(())
    }

    /// Moves `count` items from `index` so the moved slice begins at `target` (`onItemsMoved`).
    pub fn on_items_moved(&mut self, index: usize, count: usize, target: usize) -> VlcResult<()> {
        if count == 0 {
            return Ok(());
        }
        let len = self.m_items.len();
        let src_end = index
            .checked_add(count)
            .ok_or_else(|| VlcError::InvalidArg("source range overflow".into()))?;
        let dst_end = target
            .checked_add(count)
            .ok_or_else(|| VlcError::InvalidArg("target range overflow".into()))?;
        if src_end > len || dst_end > len {
            return Err(VlcError::InvalidArg(format!(
                "move range index={index}, count={count}, target={target} out of bounds for len {len}"
            )));
        }

        // Qt interprets the target index as the insertion position *before* the move,
        // whereas VLC's playlist core passes the slice start index *after* the move.
        let qt_target = if target > index {
            target + count
        } else {
            target
        };

        self.notifications.push(ModelNotification::BeginMoveRows {
            source_first: index,
            source_last: src_end - 1,
            destination_row: qt_target,
        });

        if index < target {
            self.m_items[index..dst_end].rotate_left(count);
        } else if target < index {
            self.m_items[target..src_end].rotate_right(count);
        }

        self.notifications.push(ModelNotification::EndMoveRows);
        Ok(())
    }

    /// Removes `count` items starting at `index` and updates duration (`onItemsRemoved`).
    pub fn on_items_removed(&mut self, index: usize, count: usize) -> VlcResult<()> {
        if count == 0 {
            return Ok(());
        }
        let end = index
            .checked_add(count)
            .ok_or_else(|| VlcError::InvalidArg("remove range overflow".into()))?;
        if end > self.m_items.len() {
            return Err(VlcError::InvalidArg(format!(
                "remove range {index}..{end} out of bounds for len {}",
                self.m_items.len()
            )));
        }

        for item in &self.m_items[index..end] {
            self.m_duration -= item.duration();
        }

        self.notifications.push(ModelNotification::BeginRemoveRows {
            first: index,
            last: end - 1,
        });
        self.m_items.drain(index..end);
        self.notifications.push(ModelNotification::EndRemoveRows);

        // Recompute validity if removing valid items brought total ticks back to 0.
        if self.m_duration.to_vlc_tick() == 0 && self.m_duration.valid() {
            self.m_duration = VlcDuration::invalid();
            for item in &self.m_items {
                self.m_duration += item.duration();
            }
        }

        self.notifications
            .push(ModelNotification::CountChanged(self.m_items.len()));
        Ok(())
    }

    /// Emits `dataChanged` for `[index, index + count - 1]` with `roles` (`notifyItemsChanged`).
    pub fn notify_items_changed(
        &mut self,
        index: isize,
        count: isize,
        roles: &[PlaylistRole],
    ) -> VlcResult<()> {
        if index < 0 || count <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid notify range index={index}, count={count}"
            )));
        }
        let first = index as usize;
        let last = first
            .checked_add((count - 1) as usize)
            .ok_or_else(|| VlcError::InvalidArg("notify range overflow".into()))?;
        if last >= self.m_items.len() {
            return Err(VlcError::InvalidArg(format!(
                "notify range {first}..={last} out of bounds for len {}",
                self.m_items.len()
            )));
        }

        self.notifications.push(ModelNotification::DataChanged {
            first,
            last,
            roles: roles.to_vec(),
        });
        Ok(())
    }

    /// Updates cached metadata for items starting at `index` (`on_playlist_items_updated`).
    pub fn on_items_updated(&mut self, index: usize, updated: Vec<PlaylistItem>) -> VlcResult<()> {
        let count = updated.len();
        if count == 0 {
            return Ok(());
        }
        let end = index
            .checked_add(count)
            .ok_or_else(|| VlcError::InvalidArg("update range overflow".into()))?;
        if end > self.m_items.len() {
            return Err(VlcError::InvalidArg(format!(
                "update range {index}..{end} out of bounds for len {}",
                self.m_items.len()
            )));
        }

        for (offset, item) in updated.into_iter().enumerate() {
            self.m_items[index + offset] = item;
        }
        self.notify_items_changed(index as isize, count as isize, &[])
    }

    /// Updates `m_current` and emits `IsCurrentRole` and `CurrentIndexChanged`.
    pub fn on_current_item_changed(&mut self, index: isize) -> VlcResult<()> {
        if index < -1 || (index >= 0 && (index as usize) >= self.m_items.len()) {
            return Err(VlcError::InvalidArg(format!(
                "current index {index} out of bounds for len {}",
                self.m_items.len()
            )));
        }
        let old_current = self.m_current;
        self.m_current = index;
        if old_current != -1 && (old_current as usize) < self.m_items.len() {
            self.notify_items_changed(old_current, 1, &[PlaylistRole::IsCurrentRole])?;
        }
        if index != -1 {
            self.notify_items_changed(index, 1, &[PlaylistRole::IsCurrentRole])?;
        }
        self.notifications
            .push(ModelNotification::CurrentIndexChanged(index));
        Ok(())
    }

    /// Drains and returns all recorded `ModelNotification` events.
    pub fn take_notifications(&mut self) -> Vec<ModelNotification> {
        std::mem::take(&mut self.notifications)
    }
}

impl Drop for PlaylistListModelPrivate {
    fn drop(&mut self) {
        self.detach_playlist();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, title: &str, ms: Option<i64>) -> PlaylistItem {
        let dur = ms.map_or_else(VlcDuration::invalid, VlcDuration::from_ms);
        PlaylistItem::new(id, title, dur)
    }

    #[test]
    fn reset_add_and_remove_tracks_items_and_duration() {
        let mut priv_model = PlaylistListModelPrivate::new(PlaylistModelHandle(42));
        assert_eq!(priv_model.m_current, -1);
        assert!(!priv_model.m_duration.valid());

        priv_model.on_items_reset(vec![
            item(1, "Track 1", Some(1_000)),
            item(2, "Track 2", Some(2_500)),
        ]);
        assert_eq!(priv_model.m_items.len(), 2);
        assert!(priv_model.m_duration.valid());
        assert_eq!(priv_model.m_duration.as_milliseconds(), 3_500);

        priv_model
            .on_items_added(vec![item(3, "Track 1.5", Some(500))], 1)
            .expect("valid insert");
        assert_eq!(priv_model.m_items.len(), 3);
        assert_eq!(priv_model.m_items[1].title, "Track 1.5");
        assert_eq!(priv_model.m_duration.as_milliseconds(), 4_000);

        // Removing all timed items leaves invalid duration when empty.
        priv_model.on_items_removed(0, 3).expect("valid remove");
        assert!(priv_model.m_items.is_empty());
        assert!(!priv_model.m_duration.valid());
        assert_eq!(priv_model.m_duration.to_vlc_tick(), 0);
    }

    #[test]
    fn move_items_rotates_forward_and_backward_with_qt_target() {
        let mut priv_model = PlaylistListModelPrivate::new(PlaylistModelHandle(1));
        priv_model.on_items_reset(vec![
            item(0, "A", None),
            item(1, "B", None),
            item(2, "C", None),
            item(3, "D", None),
            item(4, "E", None),
        ]);
        let _ = priv_model.take_notifications();

        // Forward move: slice [B, C] (index=1, count=2) moved to target=3 -> [A, D, E, B, C]
        priv_model.on_items_moved(1, 2, 3).expect("forward move");
        let titles: Vec<&str> = priv_model.m_items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, vec!["A", "D", "E", "B", "C"]);
        let notes = priv_model.take_notifications();
        assert_eq!(
            notes[0],
            ModelNotification::BeginMoveRows {
                source_first: 1,
                source_last: 2,
                destination_row: 5,
            }
        );

        // Backward move: slice [B, C] (index=3, count=2) moved to target=1 -> [A, B, C, D, E]
        priv_model.on_items_moved(3, 2, 1).expect("backward move");
        let titles: Vec<&str> = priv_model.m_items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, vec!["A", "B", "C", "D", "E"]);
        let notes = priv_model.take_notifications();
        assert_eq!(
            notes[0],
            ModelNotification::BeginMoveRows {
                source_first: 3,
                source_last: 4,
                destination_row: 1,
            }
        );
    }

    #[test]
    fn call_async_and_current_item_notifications_run_in_order() {
        let mut priv_model = PlaylistListModelPrivate::new(PlaylistModelHandle(7));
        priv_model.attach_playlist(PlaylistId(99), PlaylistListenerId(5));
        priv_model.on_items_reset(vec![item(1, "One", Some(100)), item(2, "Two", Some(200))]);
        let _ = priv_model.take_notifications();

        priv_model.call_async(|m| {
            m.on_current_item_changed(0).expect("set current 0");
        });
        priv_model.call_async(|m| {
            m.on_current_item_changed(1).expect("set current 1");
        });
        assert_eq!(priv_model.pending_async_count(), 2);

        let ran = priv_model.flush_async();
        assert_eq!(ran, 2);
        assert_eq!(priv_model.m_current, 1);

        let notes = priv_model.take_notifications();
        assert_eq!(
            notes,
            vec![
                ModelNotification::DataChanged {
                    first: 0,
                    last: 0,
                    roles: vec![PlaylistRole::IsCurrentRole],
                },
                ModelNotification::CurrentIndexChanged(0),
                ModelNotification::DataChanged {
                    first: 0,
                    last: 0,
                    roles: vec![PlaylistRole::IsCurrentRole],
                },
                ModelNotification::DataChanged {
                    first: 1,
                    last: 1,
                    roles: vec![PlaylistRole::IsCurrentRole],
                },
                ModelNotification::CurrentIndexChanged(1),
            ]
        );
    }

    #[test]
    fn bounds_checks_reject_invalid_ranges() {
        let mut priv_model = PlaylistListModelPrivate::new(PlaylistModelHandle(9));
        priv_model.on_items_reset(vec![item(1, "Only", Some(500))]);

        assert!(priv_model.on_items_added(vec![item(2, "X", None)], 2).is_err());
        assert!(priv_model.on_items_moved(0, 1, 1).is_err());
        assert!(priv_model.on_items_removed(0, 2).is_err());
        assert!(priv_model.notify_items_changed(-1, 1, &[]).is_err());
        assert!(priv_model.notify_items_changed(0, 2, &[]).is_err());
        assert!(priv_model.on_current_item_changed(1).is_err());
    }
}
