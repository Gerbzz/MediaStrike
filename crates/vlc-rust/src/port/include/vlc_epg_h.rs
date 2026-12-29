//! Pure-Rust port of `videolan/vlc` header `include/vlc_epg.h` (Electronic Program Guide).
//!
//! Upstream source: `include/vlc_epg.h` (and companion semantics from `src/misc/epg.c`).
//! Copyright (C) 2007 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version.

use crate::prelude::*;

/// Single extended-description key/value item on an EPG event,
/// stored in transmission order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgDescriptionItem {
    pub psz_key: String,
    pub psz_value: String,
}

impl VlcEpgDescriptionItem {
    /// Creates a new description item from key and value strings.
    pub fn new(psz_key: impl Into<String>, psz_value: impl Into<String>) -> Self {
        Self {
            psz_key: psz_key.into(),
            psz_value: psz_value.into(),
        }
    }
}

/// Electronic Program Guide event (`vlc_epg_event_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct vlc_epg_event_t {
    /// Event start time, interpreted as a Unix epoch timestamp (like `time()`).
    pub i_start: i64,
    /// Duration of the event in seconds.
    pub i_duration: u32,
    /// Unique event id within the event set.
    pub i_id: u16,
    /// Event title / name.
    pub psz_name: Option<String>,
    /// Short event synopsis.
    pub psz_short_description: Option<String>,
    /// Extended event description.
    pub psz_description: Option<String>,
    /// Description items in transmission order.
    pub description_items: Vec<VlcEpgDescriptionItem>,
    /// Parental control rating; `0` when undefined.
    pub i_rating: u8,
}

/// Idiomatic Rust alias for [`vlc_epg_event_t`].
pub type VlcEpgEvent = vlc_epg_event_t;

impl vlc_epg_event_t {
    /// Creates a new `vlc_epg_event_t` with `i_id`, `i_start` (epoch seconds),
    /// and `i_duration` (seconds).
    pub fn new(i_id: u16, i_start: i64, i_duration: u32) -> Self {
        Self {
            i_start,
            i_duration,
            i_id,
            psz_name: None,
            psz_short_description: None,
            psz_description: None,
            description_items: Vec::new(),
            i_rating: 0,
        }
    }

    /// Returns a deep duplicate of this event.
    pub fn duplicate(&self) -> Self {
        self.clone()
    }

    /// Appends an extended description key/value pair in transmission order.
    pub fn add_description_item(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.description_items
            .push(VlcEpgDescriptionItem::new(key, value));
    }

    /// Returns the number of extended description items (`i_description_items` in C).
    pub fn description_item_count(&self) -> usize {
        self.description_items.len()
    }

    /// Computes the event end timestamp in epoch seconds, returning `None` on overflow.
    pub fn end_time(&self) -> Option<i64> {
        self.i_start.checked_add(i64::from(self.i_duration))
    }

    /// Converts `i_duration` to a [`VlcTick`] duration.
    pub const fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.i_duration as i64)
    }
}

/// Electronic Program Guide table / event set (`vlc_epg_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct vlc_epg_t {
    /// Optional EPG / channel name.
    pub psz_name: Option<String>,
    /// Unique identifier for this table / event set (partial sets).
    pub i_id: u32,
    /// Channel / program reference id this EPG relates to.
    pub i_source_id: u16,
    /// Events kept sorted by ascending `i_start`, with at most one event per `i_start`.
    pub events: Vec<vlc_epg_event_t>,
    /// Contains present/following or similar, and sets below.
    pub b_present: bool,
    /// Safe index into `events` representing `p_current` (`None` == `NULL`).
    current_index: Option<usize>,
}

/// Idiomatic Rust alias for [`vlc_epg_t`].
pub type VlcEpg = vlc_epg_t;

impl vlc_epg_t {
    /// Creates a new `vlc_epg_t` for table id `i_id` and program number `i_source_id`.
    pub fn new(i_id: u32, i_source_id: u16) -> Self {
        Self {
            psz_name: None,
            i_id,
            i_source_id,
            events: Vec::new(),
            b_present: false,
            current_index: None,
        }
    }

    /// Returns the number of events (`i_event` in C).
    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// Returns a slice of all events sorted by start time.
    pub fn events(&self) -> &[vlc_epg_event_t] {
        &self.events
    }

    /// Returns a reference to the current event (`p_current` in C), if set.
    pub fn current(&self) -> Option<&vlc_epg_event_t> {
        self.current_index.and_then(|idx| self.events.get(idx))
    }

    /// Returns a mutable reference to the current event, if set.
    pub fn current_mut(&mut self) -> Option<&mut vlc_epg_event_t> {
        self.current_index
            .and_then(|idx| self.events.get_mut(idx))
    }

    /// Returns the index of the current event within `events`, if set.
    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    /// Appends or inserts `evt` in ascending `i_start` order.
    ///
    /// If an event with the exact same `i_start` already exists, it is replaced
    /// in place (preserving `current` if it pointed to that slot). When inserting
    /// before the current event, `current_index` is shifted so it keeps pointing
    /// to the same event.
    pub fn add_event(&mut self, evt: vlc_epg_event_t) -> bool {
        if self
            .events
            .last()
            .is_some_and(|last| last.i_start < evt.i_start)
            || self.events.is_empty()
        {
            self.events.push(evt);
            return true;
        }

        let pos = self.events.partition_point(|e| e.i_start < evt.i_start);
        if pos < self.events.len() && self.events[pos].i_start == evt.i_start {
            self.events[pos] = evt;
        } else {
            self.events.insert(pos, evt);
            if let Some(cur) = self.current_index {
                if cur >= pos {
                    self.current_index = Some(cur + 1);
                }
            }
        }
        true
    }

    /// Sets the current event to the entry matching `i_start`.
    ///
    /// Clears `current` if `i_start < 0` or if no event matches `i_start`.
    pub fn set_current(&mut self, i_start: i64) {
        self.current_index = None;
        if i_start < 0 {
            return;
        }
        if let Ok(idx) = self.events.binary_search_by_key(&i_start, |e| e.i_start) {
            self.current_index = Some(idx);
        }
    }

    /// Returns a deep duplicate of this EPG and its associated events,
    /// preserving `current` selection.
    pub fn duplicate(&self) -> Self {
        self.clone()
    }
}

/// Creates a new `vlc_epg_event_t`.
///
/// * `i_id` - unique event id
/// * `i_start` - start time in epoch seconds
/// * `i_duration` - event duration in seconds
pub fn vlc_epg_event_New(i_id: u16, i_start: i64, i_duration: u32) -> vlc_epg_event_t {
    vlc_epg_event_t::new(i_id, i_start, i_duration)
}

/// Releases a `vlc_epg_event_t`.
pub fn vlc_epg_event_Delete(p_event: vlc_epg_event_t) {
    drop(p_event);
}

/// Returns a `vlc_epg_event_t` duplicated from `p_src`.
pub fn vlc_epg_event_Duplicate(p_src: &vlc_epg_event_t) -> vlc_epg_event_t {
    p_src.duplicate()
}

/// Creates a new `vlc_epg_t`.
///
/// * `i_id` - computed unique id depending on standard (table id, eit number)
/// * `i_source_id` - associated program number
pub fn vlc_epg_New(i_id: u32, i_source_id: u16) -> vlc_epg_t {
    vlc_epg_t::new(i_id, i_source_id)
}

/// Releases a `vlc_epg_t`.
pub fn vlc_epg_Delete(p_epg: vlc_epg_t) {
    drop(p_epg);
}

/// Inserts a `vlc_epg_event_t` into `p_epg`, taking ownership of `p_evt`.
pub fn vlc_epg_AddEvent(p_epg: &mut vlc_epg_t, p_evt: vlc_epg_event_t) -> bool {
    p_epg.add_event(p_evt)
}

/// Sets the current event of `p_epg` given a start time.
pub fn vlc_epg_SetCurrent(p_epg: &mut vlc_epg_t, i_start: i64) {
    p_epg.set_current(i_start);
}

/// Returns a duplicated `p_src` and its associated events.
pub fn vlc_epg_Duplicate(p_src: &vlc_epg_t) -> vlc_epg_t {
    p_src.duplicate()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_creation_and_duplication() {
        let mut evt = vlc_epg_event_New(42, 1_700_000_000, 3600);
        evt.psz_name = Some("Evening News".to_string());
        evt.psz_short_description = Some("Daily headlines".to_string());
        evt.psz_description = Some("Full broadcast coverage.".to_string());
        evt.add_description_item("Presenter", "Jane Doe");
        evt.add_description_item("Genre", "News");
        evt.i_rating = 12;

        let dup = vlc_epg_event_Duplicate(&evt);
        assert_eq!(dup, evt);
        assert_eq!(dup.description_item_count(), 2);
        assert_eq!(dup.end_time(), Some(1_700_003_600));
        assert_eq!(dup.duration_tick(), vlc_tick_from_sec(3600));

        vlc_epg_event_Delete(dup);
    }

    #[test]
    fn epg_add_event_orders_replaces_and_preserves_current() {
        let mut epg = vlc_epg_New(0x4E, 101);
        epg.psz_name = Some("Channel 1".to_string());
        epg.b_present = true;

        assert!(vlc_epg_AddEvent(&mut epg, vlc_epg_event_New(1, 300, 60)));
        assert!(vlc_epg_AddEvent(&mut epg, vlc_epg_event_New(2, 100, 60)));
        assert!(vlc_epg_AddEvent(&mut epg, vlc_epg_event_New(3, 500, 120)));

        let starts: Vec<i64> = epg.events().iter().map(|e| e.i_start).collect();
        assert_eq!(starts, vec![100, 300, 500]);

        vlc_epg_SetCurrent(&mut epg, 300);
        assert_eq!(epg.current().map(|e| e.i_id), Some(1));

        // Insert before current: current must still point to event id 1 at start 300.
        assert!(vlc_epg_AddEvent(&mut epg, vlc_epg_event_New(4, 200, 60)));
        let starts: Vec<i64> = epg.events().iter().map(|e| e.i_start).collect();
        assert_eq!(starts, vec![100, 200, 300, 500]);
        assert_eq!(epg.current().map(|e| (e.i_id, e.i_start)), Some((1, 300)));

        // Replace existing event at same start time: current updates to the replacement.
        let mut updated = vlc_epg_event_New(99, 300, 90);
        updated.psz_name = Some("Updated Show".to_string());
        assert!(vlc_epg_AddEvent(&mut epg, updated));
        assert_eq!(epg.event_count(), 4);
        assert_eq!(
            epg.current().and_then(|e| e.psz_name.as_deref()),
            Some("Updated Show")
        );
        assert_eq!(epg.current().map(|e| e.i_id), Some(99));
    }

    #[test]
    fn epg_set_current_negative_and_duplicate() {
        let mut epg = vlc_epg_New(1, 200);
        vlc_epg_AddEvent(&mut epg, vlc_epg_event_New(10, 1000, 1800));
        vlc_epg_AddEvent(&mut epg, vlc_epg_event_New(11, 2800, 1800));

        vlc_epg_SetCurrent(&mut epg, 2800);
        assert_eq!(epg.current().map(|e| e.i_id), Some(11));

        let dup = vlc_epg_Duplicate(&epg);
        assert_eq!(dup.current().map(|e| e.i_id), Some(11));
        assert_eq!(dup.event_count(), 2);

        // Negative or non-matching start clears current.
        vlc_epg_SetCurrent(&mut epg, -1);
        assert!(epg.current().is_none());

        vlc_epg_SetCurrent(&mut epg, 9999);
        assert!(epg.current().is_none());

        // Original's duplicate remains unaffected.
        assert_eq!(dup.current().map(|e| e.i_id), Some(11));
        vlc_epg_Delete(dup);
        vlc_epg_Delete(epg);
    }
}
