//! Pure-Rust port of `videolan/vlc` `src/misc/epg.c` (and `include/vlc_epg.h`).
//!
//! Electronic Program Guide (EPG) event and table management.
//!
//! Upstream provenance:
//! - Source: `src/misc/epg.c` (~241 LOC)
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// A key/value extended description item attached to a [`VlcEpgEvent`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgDescriptionItem {
    pub psz_key: String,
    pub psz_value: String,
}

impl VlcEpgDescriptionItem {
    /// Creates a new description item from a key and value.
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            psz_key: key.into(),
            psz_value: value.into(),
        }
    }
}

/// An Electronic Program Guide event (`vlc_epg_event_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgEvent {
    /// Event start time (interpreted as a Unix epoch timestamp returned by `time()`).
    pub i_start: i64,
    /// Duration of the event in seconds.
    pub i_duration: u32,
    /// Unique event id within the event set.
    pub i_id: u16,
    /// Event title/name.
    pub psz_name: Option<String>,
    /// Short event description.
    pub psz_short_description: Option<String>,
    /// Long/extended event description.
    pub psz_description: Option<String>,
    /// Description items in transmission order.
    pub description_items: Vec<VlcEpgDescriptionItem>,
    /// Parental control rating (`0` when undefined).
    pub i_rating: u8,
}

pub type vlc_epg_event_t = VlcEpgEvent;

impl VlcEpgEvent {
    /// Initializes an EPG event (`vlc_epg_event_Init`).
    pub fn init(&mut self, i_id: u16, i_start: i64, i_duration: u32) {
        self.i_start = i_start;
        self.i_id = i_id;
        self.i_duration = i_duration;
        self.psz_name = None;
        self.psz_short_description = None;
        self.psz_description = None;
        self.description_items.clear();
        self.i_rating = 0;
    }

    /// Creates a new EPG event (`vlc_epg_event_New`).
    pub fn new(i_id: u16, i_start: i64, i_duration: u32) -> Self {
        let mut event = Self::default();
        event.init(i_id, i_start, i_duration);
        event
    }

    /// Releases owned strings and description items (`vlc_epg_event_Clean`).
    pub fn clean(&mut self) {
        self.description_items.clear();
        self.psz_description = None;
        self.psz_short_description = None;
        self.psz_name = None;
    }

    /// Appends a key/value description item in transmission order.
    pub fn add_description_item(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.description_items
            .push(VlcEpgDescriptionItem::new(key, value));
    }

    /// Deep-clones the event (`vlc_epg_event_Duplicate`).
    pub fn duplicate(&self) -> Self {
        self.clone()
    }
}

/// An Electronic Program Guide table for a channel/program (`vlc_epg_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpg {
    /// Optional EPG/service name.
    pub psz_name: Option<String>,
    /// Unique identifier for this table / events (partial sets).
    pub i_id: u32,
    /// Channel / program reference id this EPG relates to.
    pub i_source_id: u16,
    /// Ordered list of EPG events sorted by ascending `i_start`.
    pub events: Vec<VlcEpgEvent>,
    /// Contains present/following or similar, and sets below.
    pub b_present: bool,
    /// Index of the current event in `events` (mirrors `p_current`).
    current_index: Option<usize>,
}

pub type vlc_epg_t = VlcEpg;

impl VlcEpg {
    /// Initializes an EPG instance (`vlc_epg_Init`).
    pub fn init(&mut self, i_id: u32, i_source_id: u16) {
        self.i_id = i_id;
        self.i_source_id = i_source_id;
        self.psz_name = None;
        self.current_index = None;
        self.b_present = false;
        self.events.clear();
    }

    /// Creates a new EPG instance (`vlc_epg_New`).
    pub fn new(i_id: u32, i_source_id: u16) -> Self {
        let mut epg = Self::default();
        epg.init(i_id, i_source_id);
        epg
    }

    /// Cleans all events and name on the EPG (`vlc_epg_Clean`).
    pub fn clean(&mut self) {
        for evt in &mut self.events {
            evt.clean();
        }
        self.events.clear();
        self.psz_name = None;
        self.current_index = None;
    }

    /// Returns the number of events currently stored in the EPG.
    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// Returns a reference to the current event, if one is set (`p_current`).
    pub fn current(&self) -> Option<&VlcEpgEvent> {
        self.current_index.and_then(|idx| self.events.get(idx))
    }

    /// Returns the index of the current event in `events`, if set.
    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    /// Inserts or replaces an event ordered by `i_start` (`vlc_epg_AddEvent`).
    ///
    /// Mirrors upstream binary-search insertion and same-`i_start` replacement,
    /// preserving the `current` association if the current event is replaced or
    /// shifted by an earlier insertion.
    pub fn add_event(&mut self, evt: VlcEpgEvent) -> bool {
        let mut pos: Option<usize> = None;

        // Insertions are supposed in sequential order first.
        if !self.events.is_empty() {
            let last_idx = self.events.len() - 1;
            if self.events[0].i_start > evt.i_start {
                pos = Some(0);
            } else if self.events[last_idx].i_start >= evt.i_start {
                // Bisect search for the lower-bound start time entry.
                let mut lower = 0usize;
                let mut upper = last_idx;

                while lower < upper {
                    let split = lower + (upper - lower) / 2;
                    let cur = &self.events[split];

                    if cur.i_start < evt.i_start {
                        lower = split + 1;
                    } else {
                        upper = split;
                    }
                }
                pos = Some(lower);
            }
        }

        if let Some(i_pos) = pos {
            // There can be only one event at the same start time.
            if self.events[i_pos].i_start == evt.i_start {
                self.events[i_pos] = evt;
                return true;
            } else {
                self.events.insert(i_pos, evt);
                if let Some(cur_idx) = self.current_index {
                    if cur_idx >= i_pos {
                        self.current_index = Some(cur_idx + 1);
                    }
                }
            }
        } else {
            self.events.push(evt);
        }

        true
    }

    /// Sets the current event by matching `i_start` (`vlc_epg_SetCurrent`).
    ///
    /// Clears the current event when `i_start < 0` or no event matches.
    pub fn set_current(&mut self, i_start: i64) {
        self.current_index = None;
        if i_start < 0 {
            return;
        }

        for (i, evt) in self.events.iter().enumerate() {
            if evt.i_start == i_start {
                self.current_index = Some(i);
                break;
            }
        }
    }

    /// Deep-clones the EPG and its events, preserving `current` (`vlc_epg_Duplicate`).
    pub fn duplicate(&self) -> Self {
        Self {
            psz_name: self.psz_name.clone(),
            i_id: self.i_id,
            i_source_id: self.i_source_id,
            events: self.events.iter().map(VlcEpgEvent::duplicate).collect(),
            b_present: self.b_present,
            current_index: self.current_index,
        }
    }
}

/// Creates a new [`VlcEpgEvent`] (`vlc_epg_event_New`).
pub fn vlc_epg_event_New(i_id: u16, i_start: i64, i_duration: u32) -> VlcEpgEvent {
    VlcEpgEvent::new(i_id, i_start, i_duration)
}

/// Releases a [`VlcEpgEvent`] (`vlc_epg_event_Delete`).
pub fn vlc_epg_event_Delete(mut p_event: VlcEpgEvent) {
    p_event.clean();
}

/// Duplicates a [`VlcEpgEvent`] (`vlc_epg_event_Duplicate`).
pub fn vlc_epg_event_Duplicate(p_src: &VlcEpgEvent) -> VlcEpgEvent {
    p_src.duplicate()
}

/// Creates a new [`VlcEpg`] (`vlc_epg_New`).
pub fn vlc_epg_New(i_id: u32, i_source_id: u16) -> VlcEpg {
    VlcEpg::new(i_id, i_source_id)
}

/// Releases a [`VlcEpg`] (`vlc_epg_Delete`).
pub fn vlc_epg_Delete(mut p_epg: VlcEpg) {
    p_epg.clean();
}

/// Inserts or replaces an event in a [`VlcEpg`] (`vlc_epg_AddEvent`).
pub fn vlc_epg_AddEvent(p_epg: &mut VlcEpg, p_evt: VlcEpgEvent) -> bool {
    p_epg.add_event(p_evt)
}

/// Sets the current event of a [`VlcEpg`] given a start time (`vlc_epg_SetCurrent`).
pub fn vlc_epg_SetCurrent(p_epg: &mut VlcEpg, i_start: i64) {
    p_epg.set_current(i_start);
}

/// Duplicates a [`VlcEpg`] and its associated events (`vlc_epg_Duplicate`).
pub fn vlc_epg_Duplicate(p_src: &VlcEpg) -> VlcEpg {
    p_src.duplicate()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_insertion_and_bisect() {
        let mut epg = vlc_epg_New(10, 100);
        assert!(vlc_epg_AddEvent(&mut epg, vlc_epg_event_New(2, 2000, 600)));
        assert!(vlc_epg_AddEvent(&mut epg, vlc_epg_event_New(4, 4000, 600)));
        assert!(vlc_epg_AddEvent(&mut epg, vlc_epg_event_New(1, 1000, 300)));
        assert!(vlc_epg_AddEvent(&mut epg, vlc_epg_event_New(3, 3000, 600)));

        let starts: Vec<i64> = epg.events.iter().map(|e| e.i_start).collect();
        let ids: Vec<u16> = epg.events.iter().map(|e| e.i_id).collect();
        assert_eq!(starts, vec![1000, 2000, 3000, 4000]);
        assert_eq!(ids, vec![1, 2, 3, 4]);
    }

    #[test]
    fn replace_same_start_preserves_current_and_shifts_on_earlier_insert() {
        let mut epg = VlcEpg::new(1, 42);
        let mut e2 = VlcEpgEvent::new(20, 2000, 1800);
        e2.psz_name = Some("Original Show".to_string());
        assert!(epg.add_event(e2));
        assert!(epg.add_event(VlcEpgEvent::new(30, 3800, 1800)));

        epg.set_current(2000);
        assert_eq!(epg.current().map(|e| e.i_id), Some(20));

        // Insert earlier event; current index must shift from 0 to 1.
        assert!(epg.add_event(VlcEpgEvent::new(10, 1000, 1000)));
        assert_eq!(epg.current_index(), Some(1));
        assert_eq!(epg.current().map(|e| e.i_id), Some(20));

        // Replace event at start=2000; current must point to the replacement.
        let mut e2_updated = VlcEpgEvent::new(21, 2000, 1800);
        e2_updated.psz_name = Some("Updated Show".to_string());
        assert!(epg.add_event(e2_updated));
        assert_eq!(epg.event_count(), 3);
        assert_eq!(epg.current().map(|e| e.i_id), Some(21));
        assert_eq!(
            epg.current().and_then(|e| e.psz_name.as_deref()),
            Some("Updated Show")
        );
    }

    #[test]
    fn set_current_negative_and_missing_clears_selection() {
        let mut epg = VlcEpg::new(2, 7);
        epg.add_event(VlcEpgEvent::new(1, 500, 60));
        epg.set_current(500);
        assert!(epg.current().is_some());

        epg.set_current(-1);
        assert!(epg.current().is_none());

        epg.set_current(500);
        assert!(epg.current().is_some());
        epg.set_current(999);
        assert!(epg.current().is_none());
    }

    #[test]
    fn duplicate_epg_and_event_deep_copies_fields_and_current() {
        let mut epg = vlc_epg_New(99, 55);
        epg.psz_name = Some("Channel One".to_string());
        epg.b_present = true;

        let mut evt = vlc_epg_event_New(7, 1_700_000_000, 3600);
        evt.psz_name = Some("Evening News".to_string());
        evt.psz_short_description = Some("Daily headlines".to_string());
        evt.psz_description = Some("Full hour broadcast".to_string());
        evt.add_description_item("Director", "A. Example");
        evt.i_rating = 12;

        vlc_epg_AddEvent(&mut epg, evt);
        vlc_epg_SetCurrent(&mut epg, 1_700_000_000);

        let mut dup = vlc_epg_Duplicate(&epg);
        assert_eq!(dup.i_id, 99);
        assert_eq!(dup.i_source_id, 55);
        assert_eq!(dup.psz_name.as_deref(), Some("Channel One"));
        assert!(dup.b_present);
        assert_eq!(dup.current().map(|e| e.i_id), Some(7));
        assert_eq!(dup.current().map(|e| e.i_rating), Some(12));
        assert_eq!(
            dup.current()
                .map(|e| e.description_items.as_slice()),
            Some(
                [VlcEpgDescriptionItem::new("Director", "A. Example")].as_slice()
            )
        );

        // Mutating original does not affect duplicate.
        epg.events[0].psz_name = Some("Changed".to_string());
        assert_eq!(
            dup.current().and_then(|e| e.psz_name.as_deref()),
            Some("Evening News")
        );

        vlc_epg_Delete(epg);
        dup.clean();
        assert_eq!(dup.event_count(), 0);
    }
}
