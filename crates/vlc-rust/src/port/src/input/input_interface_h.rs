//! Pure-Rust port of `videolan/vlc` `src/input/input_interface.h`.
//!
//! Original C header:
//! - Upstream path: `src/input/input_interface.h`
//! - Copyright (C) 1998-2008 VLC authors and VideoLAN
//! - Author: Laurent Aimar `<fenrir@via.ecp.fr>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Declares input item metadata/EPG mutation helpers and stream-output resource
//! termination functions usable outside core input code.

use std::fmt;

use crate::prelude::*;

/// Item metadata status flag: item has been preparsed (`ITEM_PREPARSED`).
pub const ITEM_PREPARSED: u32 = 1;
/// Item metadata status flag: album art has been fetched (`ITEM_ART_FETCHED`).
pub const ITEM_ART_FETCHED: u32 = 2;
/// Item metadata status flag: album art lookup failed (`ITEM_ART_NOTFOUND`).
pub const ITEM_ART_NOTFOUND: u32 = 4;

/// Key-value extended description entry on a `VlcEpgEvent`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgDescriptionItem {
    pub key: String,
    pub value: String,
}

impl VlcEpgDescriptionItem {
    /// Creates a new key-value description item.
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

/// Electronic Program Guide event (`vlc_epg_event_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgEvent {
    /// Event start time in Unix epoch seconds (`i_start`).
    pub start: i64,
    /// Duration of the event in seconds (`i_duration`).
    pub duration: u32,
    /// Unique event identifier within the event set (`i_id`).
    pub id: u16,
    /// Event title (`psz_name`).
    pub name: Option<String>,
    /// Short synopsis (`psz_short_description`).
    pub short_description: Option<String>,
    /// Detailed description (`psz_description`).
    pub description: Option<String>,
    /// Ordered extended description key-value pairs (`description_items`).
    pub description_items: Vec<VlcEpgDescriptionItem>,
    /// Parental control rating; `0` when undefined (`i_rating`).
    pub rating: u8,
}

impl VlcEpgEvent {
    /// Creates a new EPG event (`vlc_epg_event_New`).
    pub fn new(id: u16, start: i64, duration: u32) -> Self {
        Self {
            start,
            duration,
            id,
            ..Self::default()
        }
    }

    /// Returns the event duration converted to `VlcTick`.
    pub const fn duration_ticks(&self) -> VlcTick {
        vlc_tick_from_sec(self.duration as i64)
    }
}

/// Electronic Program Guide table (`vlc_epg_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpg {
    /// Optional EPG table name (`psz_name`).
    pub name: Option<String>,
    /// Unique identifier for this table/event set (`i_id`).
    pub id: u32,
    /// Channel or program reference identifier (`i_source_id`).
    pub source_id: u16,
    /// Events contained in this table (`pp_event`).
    pub events: Vec<VlcEpgEvent>,
    /// Whether this table holds present/following status (`b_present`).
    pub present: bool,
    /// Index into `events` for the active current event (`p_current`).
    pub current_event_idx: Option<usize>,
}

impl VlcEpg {
    /// Creates a new EPG table (`vlc_epg_New`).
    pub fn new(id: u32, source_id: u16) -> Self {
        Self {
            id,
            source_id,
            ..Self::default()
        }
    }

    /// Appends an event to the table (`vlc_epg_AddEvent`).
    pub fn add_event(&mut self, event: VlcEpgEvent) {
        self.events.push(event);
    }

    /// Sets the current event to the entry whose `start` timestamp matches (`vlc_epg_SetCurrent`).
    pub fn set_current(&mut self, start: i64) {
        self.current_event_idx = self.events.iter().position(|evt| evt.start == start);
    }

    /// Returns a reference to the current event, if any.
    pub fn current_event(&self) -> Option<&VlcEpgEvent> {
        self.current_event_idx.and_then(|idx| self.events.get(idx))
    }
}

/// Input media item (`input_item_t`) metadata and EPG state accessed by `input_interface.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItem {
    /// Item URI or identifier.
    pub uri: String,
    /// Item display name.
    pub name: String,
    /// Associated key-value metadata (`p_meta`).
    pub meta: VlcMeta,
    /// Bitmask of `ITEM_PREPARSED`, `ITEM_ART_FETCHED`, and `ITEM_ART_NOTFOUND`.
    pub meta_status: u32,
    /// EPG tables attached to this item (`pp_epg`).
    pub epg: Vec<VlcEpg>,
    /// Index of the active present/following EPG table (`p_epg_table`).
    pub active_epg_idx: Option<usize>,
    /// Last received EPG clock timestamp (`i_epg_time`).
    pub epg_time: i64,
}

impl InputItem {
    /// Creates a new `InputItem` with the given URI and name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            ..Self::default()
        }
    }

    /// Returns `true` if `ITEM_PREPARSED` is set.
    pub const fn is_preparsed(&self) -> bool {
        (self.meta_status & ITEM_PREPARSED) != 0
    }

    /// Returns `true` if `ITEM_ART_FETCHED` is set.
    pub const fn is_art_fetched(&self) -> bool {
        (self.meta_status & ITEM_ART_FETCHED) != 0
    }

    /// Returns `true` if `ITEM_ART_NOTFOUND` is set.
    pub const fn is_art_not_found(&self) -> bool {
        (self.meta_status & ITEM_ART_NOTFOUND) != 0
    }

    /// Returns the currently active EPG table (`p_epg_table`), if any.
    pub fn active_epg(&self) -> Option<&VlcEpg> {
        self.active_epg_idx.and_then(|idx| self.epg.get(idx))
    }
}

/// Active stream output chain descriptor (`sout_stream_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutStream {
    /// Stream output pipeline chain string (e.g., `#standard{...}`).
    pub chain: String,
    /// Number of active elementary streams attached to this output.
    pub active_streams: usize,
}

impl SoutStream {
    /// Creates a new stream output instance for the given pipeline chain.
    pub fn new(chain: impl Into<String>) -> VlcResult<Self> {
        let chain = chain.into();
        if chain.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "sout chain description must not be empty".to_owned(),
            ));
        }
        Ok(Self {
            chain,
            active_streams: 0,
        })
    }
}

/// Shared input resources container (`input_resource_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputResource {
    /// Active stream output instance (`p_sout`).
    sout: Option<SoutStream>,
    /// Cached stream output MRL/chain configuration string (`psz_sout`).
    psz_sout: Option<String>,
    /// Count of stream output terminations performed.
    terminated_count: usize,
}

impl InputResource {
    /// Creates an empty `InputResource`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores a stream output instance and its chain string.
    pub fn set_sout(&mut self, sout: SoutStream) {
        self.psz_sout = Some(sout.chain.clone());
        self.sout = Some(sout);
    }

    /// Returns `true` if a stream output instance is currently held.
    pub const fn has_sout(&self) -> bool {
        self.sout.is_some()
    }

    /// Returns a reference to the active stream output, if any.
    pub const fn sout(&self) -> Option<&SoutStream> {
        self.sout.as_ref()
    }

    /// Returns the cached stream output chain string, if any.
    pub fn sout_chain(&self) -> Option<&str> {
        self.psz_sout.as_deref()
    }

    /// Returns the number of times `input_resource_terminate_sout` destroyed an active sout.
    pub const fn terminated_count(&self) -> usize {
        self.terminated_count
    }

    /// Destroys the active stream output (`DestroySout`).
    fn destroy_sout(&mut self) {
        if self.sout.take().is_some() {
            self.psz_sout = None;
            self.terminated_count += 1;
        }
    }
}

impl fmt::Display for InputResource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.sout {
            Some(sout) => write!(f, "InputResource(sout={:?})", sout.chain),
            None => write!(f, "InputResource(sout=none)"),
        }
    }
}

/// Marks the input item as preparsed (`input_item_SetPreparsed`).
pub fn input_item_set_preparsed(item: &mut InputItem) {
    let new_status = item.meta_status | ITEM_PREPARSED;
    if item.meta_status != new_status {
        item.meta_status = new_status;
    }
}

/// Sets or clears the `ITEM_ART_NOTFOUND` flag on the input item (`input_item_SetArtNotFound`).
pub fn input_item_set_art_not_found(item: &mut InputItem, not_found: bool) {
    if not_found {
        item.meta_status |= ITEM_ART_NOTFOUND;
    } else {
        item.meta_status &= !ITEM_ART_NOTFOUND;
    }
}

/// Sets or clears the `ITEM_ART_FETCHED` flag on the input item (`input_item_SetArtFetched`).
pub fn input_item_set_art_fetched(item: &mut InputItem, art_fetched: bool) {
    if art_fetched {
        item.meta_status |= ITEM_ART_FETCHED;
    } else {
        item.meta_status &= !ITEM_ART_FETCHED;
    }
}

/// Inserts or replaces an EPG table on the input item (`input_item_SetEpg`).
///
/// Matches an existing table by `(source_id, id)`. If found, replaces it in place
/// (clearing `active_epg_idx` if it pointed to the replaced entry). When
/// `current_source` is `true` and `update.present` is `true`, sets `active_epg_idx`
/// to the updated table.
pub fn input_item_set_epg(item: &mut InputItem, update: &VlcEpg, current_source: bool) {
    let epg = update.clone();
    let existing_idx = item
        .epg
        .iter()
        .position(|entry| entry.source_id == update.source_id && entry.id == update.id);

    let target_idx = match existing_idx {
        Some(idx) => {
            if item.active_epg_idx == Some(idx) {
                item.active_epg_idx = None;
            }
            item.epg[idx] = epg;
            idx
        }
        None => {
            item.epg.push(epg);
            item.epg.len() - 1
        }
    };

    if current_source && item.epg[target_idx].present {
        item.active_epg_idx = Some(target_idx);
    }
}

/// Selects the active present/following EPG table for `source_id` (`input_item_ChangeEPGSource`).
///
/// Clears `active_epg_idx` first, and if `source_id > 0`, selects the first EPG table
/// matching `source_id` whose `present` flag is `true`.
pub fn input_item_change_epg_source(item: &mut InputItem, source_id: i32) {
    item.active_epg_idx = None;
    if source_id > 0 {
        item.active_epg_idx = item
            .epg
            .iter()
            .position(|entry| i32::from(entry.source_id) == source_id && entry.present);
    }
}

/// Updates matching EPG events across all EPG tables on the item (`input_item_SetEpgEvent`).
///
/// For each EPG table, replaces the first event whose `id` matches `epg_evt.id`,
/// preserving `current_event_idx` if it pointed to that event.
pub fn input_item_set_epg_event(item: &mut InputItem, epg_evt: &VlcEpgEvent) {
    for table in &mut item.epg {
        if let Some(slot) = table.events.iter_mut().find(|evt| evt.id == epg_evt.id) {
            *slot = epg_evt.clone();
        }
    }
}

/// Updates the item's EPG clock timestamp (`input_item_SetEpgTime`).
pub fn input_item_set_epg_time(item: &mut InputItem, time: i64) {
    item.epg_time = time;
}

/// Marks the item's EPG as offline by clearing the active EPG source (`input_item_SetEpgOffline`).
pub fn input_item_set_epg_offline(item: &mut InputItem) {
    input_item_change_epg_source(item, -1);
}

/// Deletes the current stream output in `resource` (`input_resource_TerminateSout`).
pub fn input_resource_terminate_sout(resource: &mut InputResource) {
    resource.destroy_sout();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_status_flags_set_and_clear_independently() {
        let mut item = InputItem::new("file:///movie.mkv", "Movie");
        assert_eq!(item.meta_status, 0);

        input_item_set_preparsed(&mut item);
        assert!(item.is_preparsed());
        assert!(!item.is_art_fetched());
        assert!(!item.is_art_not_found());

        input_item_set_art_not_found(&mut item, true);
        assert!(item.is_preparsed());
        assert!(item.is_art_not_found());

        input_item_set_art_fetched(&mut item, true);
        input_item_set_art_not_found(&mut item, false);
        assert!(item.is_preparsed());
        assert!(item.is_art_fetched());
        assert!(!item.is_art_not_found());

        input_item_set_art_fetched(&mut item, false);
        assert_eq!(item.meta_status, ITEM_PREPARSED);
    }

    #[test]
    fn epg_set_replace_source_switch_and_offline() {
        let mut item = InputItem::new("dvb://", "Live TV");

        let mut epg_a = VlcEpg::new(0x4E, 101);
        epg_a.present = true;
        epg_a.name = Some("Service 101".to_owned());
        epg_a.add_event(VlcEpgEvent::new(1, 1_700_000_000, 1800));
        epg_a.set_current(1_700_000_000);

        input_item_set_epg(&mut item, &epg_a, true);
        assert_eq!(item.epg.len(), 1);
        assert_eq!(item.active_epg().map(|e| e.source_id), Some(101));

        let mut epg_b = VlcEpg::new(0x4E, 202);
        epg_b.present = true;
        input_item_set_epg(&mut item, &epg_b, false);
        assert_eq!(item.epg.len(), 2);
        assert_eq!(item.active_epg().map(|e| e.source_id), Some(101));

        // Replacing table (101, 0x4E) with present = false clears active_epg_idx.
        let mut epg_a_updated = VlcEpg::new(0x4E, 101);
        epg_a_updated.present = false;
        input_item_set_epg(&mut item, &epg_a_updated, true);
        assert_eq!(item.epg.len(), 2);
        assert!(item.active_epg().is_none());

        input_item_change_epg_source(&mut item, 202);
        assert_eq!(item.active_epg().map(|e| e.source_id), Some(202));

        input_item_set_epg_offline(&mut item);
        assert!(item.active_epg().is_none());
    }

    #[test]
    fn epg_event_update_and_time() {
        let mut item = InputItem::new("dvb://", "Channel");

        let mut present_tbl = VlcEpg::new(1, 10);
        present_tbl.present = true;
        let mut evt1 = VlcEpgEvent::new(42, 1000, 3600);
        evt1.name = Some("Initial Title".to_owned());
        present_tbl.add_event(evt1);
        present_tbl.add_event(VlcEpgEvent::new(43, 4600, 1800));
        present_tbl.set_current(1000);

        let mut sched_tbl = VlcEpg::new(2, 10);
        sched_tbl.add_event(VlcEpgEvent::new(42, 1000, 3600));

        input_item_set_epg(&mut item, &present_tbl, true);
        input_item_set_epg(&mut item, &sched_tbl, false);

        let mut updated_evt = VlcEpgEvent::new(42, 1000, 3600);
        updated_evt.name = Some("Updated Title".to_owned());
        updated_evt.rating = 12;
        input_item_set_epg_event(&mut item, &updated_evt);

        assert_eq!(
            item.epg[0].current_event().and_then(|e| e.name.as_deref()),
            Some("Updated Title")
        );
        assert_eq!(item.epg[0].events[0].rating, 12);
        assert_eq!(item.epg[0].events[1].id, 43);
        assert_eq!(
            item.epg[1].events[0].name.as_deref(),
            Some("Updated Title")
        );

        input_item_set_epg_time(&mut item, 1_700_000_500);
        assert_eq!(item.epg_time, 1_700_000_500);
    }

    #[test]
    fn resource_terminate_sout_clears_active_stream_and_is_idempotent() {
        let mut resource = InputResource::new();
        assert!(!resource.has_sout());

        assert!(SoutStream::new("   ").is_err());

        let sout = SoutStream::new("#transcode{vcodec=h264}:std{access=http}").unwrap();
        resource.set_sout(sout);
        assert!(resource.has_sout());
        assert_eq!(
            resource.sout_chain(),
            Some("#transcode{vcodec=h264}:std{access=http}")
        );

        input_resource_terminate_sout(&mut resource);
        assert!(!resource.has_sout());
        assert!(resource.sout().is_none());
        assert!(resource.sout_chain().is_none());
        assert_eq!(resource.terminated_count(), 1);

        // Terminating again with no sout held must be a safe no-op.
        input_resource_terminate_sout(&mut resource);
        assert_eq!(resource.terminated_count(), 1);
    }
}
