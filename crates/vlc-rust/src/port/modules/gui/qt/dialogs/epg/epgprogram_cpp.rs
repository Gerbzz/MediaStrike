//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/EPGProgram.cpp`
//! (and accompanying declarations from `EPGProgram.hpp` / `include/vlc_epg.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/epg/EPGProgram.cpp`
//! - Copyright © 2016 VideoLAN Authors
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//!   relicensed/distributed alongside VLC core under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// Height in scene units of a single program track in `EPGView` (`TRACKS_HEIGHT`).
pub const TRACKS_HEIGHT: f64 = 60.0;

/// Key/value metadata entry inside a `vlc_epg_event_t` (`description_items`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgDescriptionItem {
    pub key: String,
    pub value: String,
}

impl VlcEpgDescriptionItem {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

/// Pure-Rust representation of `vlc_epg_event_t` from `include/vlc_epg.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgEvent {
    /// Start time interpreted as Unix epoch seconds (`i_start`).
    pub start: i64,
    /// Duration of the event in seconds (`i_duration`).
    pub duration: u32,
    /// Unique event identifier within the event set (`i_id`).
    pub id: u16,
    /// Event title (`psz_name`).
    pub name: String,
    /// Short description (`psz_short_description`).
    pub short_description: String,
    /// Full description (`psz_description`).
    pub description: String,
    /// Description items in transmission order (`description_items`).
    pub description_items: Vec<VlcEpgDescriptionItem>,
    /// Parental control rating, `0` when undefined (`i_rating`).
    pub rating: u8,
}

impl VlcEpgEvent {
    /// Creates a new EPG event matching `vlc_epg_event_New`.
    pub fn new(id: u16, start: i64, duration: u32) -> Self {
        Self {
            start,
            duration,
            id,
            ..Self::default()
        }
    }

    /// Returns the event start time converted to `VlcTick`.
    pub const fn start_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.start)
    }

    /// Returns the event duration converted to `VlcTick`.
    pub const fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.duration as i64)
    }
}

/// Pure-Rust representation of `vlc_epg_t` from `include/vlc_epg.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpg {
    /// Program / channel name (`psz_name`).
    pub name: String,
    /// Unique identifier for this table / event set (`i_id`).
    pub id: u32,
    /// Channel / program reference id this EPG relates to (`i_source_id`).
    pub source_id: u16,
    /// Events belonging to this EPG (`pp_event`).
    pub events: Vec<VlcEpgEvent>,
    /// Whether this contains present/following info (`b_present`).
    pub present: bool,
    /// Index of the active/current event in `events`, mirroring `p_current`.
    pub current_index: Option<usize>,
}

impl VlcEpg {
    /// Creates a new EPG table matching `vlc_epg_New`.
    pub fn new(id: u32, source_id: u16) -> Self {
        Self {
            id,
            source_id,
            ..Self::default()
        }
    }
}

/// Host view interface used by `EpgProgram` to interact with `EPGView` and its scene.
pub trait EpgViewHost {
    /// Returns the view's overall minimum start time (`EPGView::startTime()`),
    /// or `None` when not yet valid.
    fn start_time(&self) -> Option<i64>;

    /// Activates the program with the given `source_id` (`EPGView::activateProgram`).
    fn activate_program(&mut self, source_id: u16);

    /// Adds an item to the graphics scene (`view->scene()->addItem`).
    fn scene_add_item(&mut self, event_id: u32);

    /// Removes an item from the graphics scene (`view->scene()->removeItem`).
    fn scene_remove_item(&mut self, event_id: u32);

    /// Returns whether the view currently has focus (`view->hasFocus()`).
    fn has_focus(&self) -> bool;

    /// Focuses the given event item in the view (`view->focusItem`).
    fn focus_item(&mut self, event_id: u32);
}

/// Concrete in-memory `EpgViewHost` implementation tracking scene items, focus,
/// start time, and program activations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpgViewState {
    pub start_time: Option<i64>,
    pub has_focus: bool,
    pub focused_item: Option<u32>,
    pub scene_items: Vec<u32>,
    pub activated_programs: Vec<u16>,
}

impl EpgViewState {
    pub fn new() -> Self {
        Self::default()
    }
}

impl EpgViewHost for EpgViewState {
    fn start_time(&self) -> Option<i64> {
        self.start_time
    }

    fn activate_program(&mut self, source_id: u16) {
        self.activated_programs.push(source_id);
    }

    fn scene_add_item(&mut self, event_id: u32) {
        if !self.scene_items.contains(&event_id) {
            self.scene_items.push(event_id);
        }
    }

    fn scene_remove_item(&mut self, event_id: u32) {
        self.scene_items.retain(|&id| id != event_id);
        if self.focused_item == Some(event_id) {
            self.focused_item = None;
        }
    }

    fn has_focus(&self) -> bool {
        self.has_focus
    }

    fn focus_item(&mut self, event_id: u32) {
        self.focused_item = Some(event_id);
        self.has_focus = true;
    }
}

/// Pure-Rust representation of `EPGItem` state managed by `EPGProgram`.
#[derive(Debug, Clone, PartialEq)]
pub struct EpgItem {
    id: u16,
    start: i64,
    duration: u32,
    name: String,
    description: String,
    short_description: String,
    description_items: Vec<(String, String)>,
    rating: u8,
    pos_x: f64,
    pos_y: f64,
    width: f64,
    height: f64,
}

impl EpgItem {
    /// Creates a new `EpgItem` initialized from a `VlcEpgEvent`.
    pub fn new(data: &VlcEpgEvent, view_start_time: Option<i64>, program_pos: usize) -> Self {
        let mut item = Self {
            id: data.id,
            start: i64::MIN,
            duration: 0,
            name: String::new(),
            description: String::new(),
            short_description: String::new(),
            description_items: Vec::new(),
            rating: 0,
            pos_x: 0.0,
            pos_y: 0.0,
            width: 0.0,
            height: TRACKS_HEIGHT,
        };
        // Ensure first set_data always populates even if start == i64::MIN and all strings empty.
        item.set_data_inner(data, view_start_time, program_pos, true);
        item
    }

    /// Returns the event start time in Unix epoch seconds (`EPGItem::start`).
    pub const fn start(&self) -> i64 {
        self.start
    }

    /// Returns the event end time in Unix epoch seconds (`EPGItem::end`).
    pub const fn end(&self) -> i64 {
        self.start.saturating_add(self.duration as i64)
    }

    /// Returns the event duration in seconds (`EPGItem::duration`).
    pub const fn duration(&self) -> u32 {
        self.duration
    }

    /// Returns the event identifier (`EPGItem::eventID`).
    pub const fn event_id(&self) -> u16 {
        self.id
    }

    /// Returns the event title (`EPGItem::name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the parental rating (`EPGItem::rating`).
    pub const fn rating(&self) -> u8 {
        self.rating
    }

    /// Returns the combined description (`EPGItem::description`).
    pub fn description(&self) -> String {
        if self.description.is_empty() {
            return self.short_description.clone();
        }
        if self.short_description.is_empty() {
            self.description.clone()
        } else {
            format!("{} - {}", self.description, self.short_description)
        }
    }

    /// Returns transmission-order description key/value pairs (`EPGItem::descriptionItems`).
    pub fn description_items(&self) -> &[(String, String)] {
        &self.description_items
    }

    /// Returns the item's `(x, y)` scene coordinates.
    pub const fn pos(&self) -> (f64, f64) {
        (self.pos_x, self.pos_y)
    }

    /// Returns the item's `(width, height)` bounding dimensions.
    pub const fn bounding_size(&self) -> (f64, f64) {
        (self.width, self.height)
    }

    /// Updates item fields from `data` if any tracked field changed (`EPGItem::setData`).
    pub fn set_data(
        &mut self,
        data: &VlcEpgEvent,
        view_start_time: Option<i64>,
        program_pos: usize,
    ) -> bool {
        self.set_data_inner(data, view_start_time, program_pos, false)
    }

    fn set_data_inner(
        &mut self,
        data: &VlcEpgEvent,
        view_start_time: Option<i64>,
        program_pos: usize,
        force: bool,
    ) -> bool {
        if force
            || self.start != data.start
            || self.name != data.name
            || self.description != data.description
            || self.short_description != data.short_description
            || self.duration != data.duration
        {
            self.start = data.start;
            self.name = data.name.clone();
            self.description = data.description.clone();
            self.short_description = data.short_description.clone();
            self.duration = data.duration;
            self.width = f64::from(data.duration);
            self.rating = data.rating;
            self.description_items.clear();
            for entry in &data.description_items {
                self.description_items
                    .push((entry.key.clone(), entry.value.clone()));
            }
            self.update_pos(view_start_time, program_pos);
            return true;
        }
        false
    }

    /// Recomputes scene `(x, y)` coordinates from `view_start_time` and `program_pos`
    /// (`EPGItem::updatePos`).
    pub fn update_pos(&mut self, view_start_time: Option<i64>, program_pos: usize) {
        if let Some(overall_min) = view_start_time {
            self.pos_x = self.start.saturating_sub(overall_min) as f64;
            self.pos_y = (program_pos as f64) * TRACKS_HEIGHT;
        }
    }

    /// Returns `true` if the event ends strictly before `ref_time` (`EPGItem::endsBefore`).
    pub const fn ends_before(&self, ref_time: i64) -> bool {
        self.end() < ref_time
    }

    /// Returns `true` if the event is playing at `ref_time` (`EPGItem::playsAt`).
    pub const fn plays_at(&self, ref_time: i64) -> bool {
        self.start <= ref_time && !self.ends_before(ref_time)
    }
}

/// Pure-Rust port of `EPGProgram` (`modules/gui/qt/dialogs/epg/EPGProgram.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct EpgProgram {
    /// Map of event id -> `EpgItem` (`eventsbyid`).
    pub events_by_id: HashMap<u32, EpgItem>,
    /// Sorted map of start epoch seconds -> event id (`eventsbytime`).
    pub events_by_time: BTreeMap<i64, u32>,

    current_id: Option<u32>,
    pos: usize,
    name: String,
    id: u32,
    source_id: u16,
}

impl EpgProgram {
    /// Constructs a new `EpgProgram` from a `VlcEpg` descriptor (`EPGProgram::EPGProgram`).
    pub fn new(epg: &VlcEpg) -> Self {
        Self {
            events_by_id: HashMap::new(),
            events_by_time: BTreeMap::new(),
            current_id: None,
            pos: 0,
            name: epg.name.clone(),
            id: epg.id,
            source_id: epg.source_id,
        }
    }

    /// Compares two programs by track position (`EPGProgram::lessThan`).
    pub const fn less_than(a: &Self, b: &Self) -> bool {
        a.pos < b.pos
    }

    /// Returns the vertical track index of this program (`EPGProgram::getPosition`).
    pub const fn get_position(&self) -> usize {
        self.pos
    }

    /// Sets the vertical track index of this program (`EPGProgram::setPosition`).
    pub fn set_position(&mut self, i: usize) {
        self.pos = i;
    }

    /// Returns the currently active `EpgItem`, if any (`EPGProgram::getCurrent`).
    pub fn get_current(&self) -> Option<&EpgItem> {
        self.current_id.and_then(|id| self.events_by_id.get(&id))
    }

    /// Returns the program display name (`EPGProgram::getName`).
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Returns the EPG table identifier (`id`).
    pub const fn id(&self) -> u32 {
        self.id
    }

    /// Returns the source program/channel identifier (`sourceid`).
    pub const fn source_id(&self) -> u16 {
        self.source_id
    }

    /// Activates this program in the host view (`EPGProgram::activate`).
    pub fn activate(&self, view: &mut dyn EpgViewHost) {
        view.activate_program(self.source_id);
    }

    /// Removes expired events that end strictly before `date` (`EPGProgram::pruneEvents`).
    ///
    /// Stops at the first non-expired item because `events_by_time` is ordered by start time,
    /// matching the upstream `QMap` iteration and `else break;` contract.
    pub fn prune_events(&mut self, date: i64, view: &mut dyn EpgViewHost) {
        let mut expired = Vec::new();
        for (&start_time, &event_id) in &self.events_by_time {
            if let Some(item) = self.events_by_id.get(&event_id) {
                if item.ends_before(date) {
                    expired.push((start_time, event_id));
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        for (start_time, event_id) in expired {
            self.events_by_time.remove(&start_time);
            if let Some(modifiable_item) = self.events_by_id.remove(&event_id) {
                view.scene_remove_item(u32::from(modifiable_item.event_id()));
            }
            if self.current_id == Some(event_id) {
                self.current_id = None;
            }
        }
    }

    /// Recomputes scene positions for all events in this program (`EPGProgram::updateEventPos`).
    pub fn update_event_pos(&mut self, view: &dyn EpgViewHost) {
        let start_time = view.start_time();
        for item in self.events_by_id.values_mut() {
            item.update_pos(start_time, self.pos);
        }
    }

    /// Inserts or updates events from `events`, updates `mindate` to the earliest
    /// observed start time, and updates `current` if `current_index` matches an entry
    /// (`EPGProgram::updateEvents`).
    pub fn update_events(
        &mut self,
        events: &[VlcEpgEvent],
        current_index: Option<usize>,
        mindate: &mut Option<i64>,
        view: &mut dyn EpgViewHost,
    ) {
        let view_start_time = view.start_time();
        for (i, event) in events.iter().enumerate() {
            let event_start = event.start;
            if mindate.is_none_or(|min_t| event_start < min_t) {
                *mindate = Some(event_start);
            }

            let event_id = u32::from(event.id);
            let mut active_event_id: Option<u32> = None;

            if let Some(epg_item) = self.events_by_id.get_mut(&event_id) {
                /* Update our existing programs */
                if event_start != epg_item.start() {
                    self.events_by_time.remove(&epg_item.start());
                    self.events_by_time.insert(event_start, event_id);
                }

                epg_item.set_data(event, view_start_time, self.pos);
                active_event_id = Some(event_id);
            } else if !self.events_by_time.contains_key(&event_start) {
                /* Insert a new program entry */
                let epg_item = EpgItem::new(event, view_start_time, self.pos);

                /* Effectively insert our new program */
                self.events_by_id.insert(event_id, epg_item);
                self.events_by_time.insert(event_start, event_id);

                view.scene_add_item(event_id);

                /* First Insert, needs to focus by default then */
                if !view.has_focus() {
                    view.focus_item(event_id);
                }

                active_event_id = Some(event_id);
            }

            if current_index == Some(i) {
                self.current_id = active_event_id;
            }
        }
    }

    /// Convenience wrapper that passes `epg.events` and `epg.current_index` to `update_events`.
    pub fn update_from_epg(
        &mut self,
        epg: &VlcEpg,
        mindate: &mut Option<i64>,
        view: &mut dyn EpgViewHost,
    ) {
        self.update_events(&epg.events, epg.current_index, mindate, view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_event(id: u16, start: i64, duration: u32, name: &str) -> VlcEpgEvent {
        let mut ev = VlcEpgEvent::new(id, start, duration);
        ev.name = name.to_string();
        ev
    }

    #[test]
    fn construct_activate_and_compare_position() {
        let mut epg_a = VlcEpg::new(10, 101);
        epg_a.name = "Channel One".to_string();
        let mut epg_b = VlcEpg::new(20, 202);
        epg_b.name = "Channel Two".to_string();

        let mut prog_a = EpgProgram::new(&epg_a);
        let mut prog_b = EpgProgram::new(&epg_b);
        assert_eq!(prog_a.get_name(), "Channel One");
        assert_eq!(prog_a.get_position(), 0);
        assert!(prog_a.get_current().is_none());

        prog_a.set_position(1);
        prog_b.set_position(3);
        assert!(EpgProgram::less_than(&prog_a, &prog_b));
        assert!(!EpgProgram::less_than(&prog_b, &prog_a));

        let mut view = EpgViewState::new();
        prog_a.activate(&mut view);
        assert_eq!(view.activated_programs, vec![101]);
    }

    #[test]
    fn update_events_inserts_focuses_tracks_mindate_and_current() {
        let mut epg = VlcEpg::new(1, 55);
        epg.name = "News HD".to_string();
        let events = vec![
            make_event(1, 1_000, 300, "Morning Show"),
            make_event(2, 1_300, 600, "Noon Bulletin"),
            // Duplicate start time with different id must be ignored as an inconsistency.
            make_event(3, 1_300, 120, "Duplicate Start"),
        ];

        let mut prog = EpgProgram::new(&epg);
        prog.set_position(2);

        let mut view = EpgViewState::new();
        view.start_time = Some(1_000);
        let mut mindate = None;

        prog.update_events(&events, Some(1), &mut mindate, &mut view);

        assert_eq!(mindate, Some(1_000));
        assert_eq!(prog.events_by_id.len(), 2);
        assert_eq!(prog.events_by_time.len(), 2);
        assert!(!prog.events_by_id.contains_key(&3));
        assert_eq!(view.scene_items, vec![1, 2]);
        assert!(view.has_focus());
        assert_eq!(view.focused_item, Some(1));

        let current = prog.get_current().expect("current item should be set");
        assert_eq!(current.event_id(), 2);
        assert_eq!(current.name(), "Noon Bulletin");
        assert_eq!(current.pos(), (300.0, 2.0 * TRACKS_HEIGHT));
    }

    #[test]
    fn update_existing_event_moves_time_key_and_updates_pos() {
        let epg = VlcEpg::new(2, 77);
        let mut prog = EpgProgram::new(&epg);
        let mut view = EpgViewState::new();
        view.start_time = Some(900);
        let mut mindate = Some(2_000);

        let initial = vec![make_event(42, 1_200, 180, "Old Title")];
        prog.update_events(&initial, None, &mut mindate, &mut view);
        assert_eq!(mindate, Some(1_200));

        // Reschedule existing event earlier and rename it.
        let updated = vec![make_event(42, 1_050, 240, "New Title")];
        prog.update_events(&updated, Some(0), &mut mindate, &mut view);

        assert_eq!(mindate, Some(1_050));
        assert_eq!(prog.events_by_time.get(&1_200), None);
        assert_eq!(prog.events_by_time.get(&1_050), Some(&42));
        let item = prog.get_current().unwrap();
        assert_eq!(item.name(), "New Title");
        assert_eq!(item.duration(), 240);

        view.start_time = Some(1_000);
        prog.set_position(1);
        prog.update_event_pos(&view);
        assert_eq!(prog.events_by_id[&42].pos(), (50.0, TRACKS_HEIGHT));
    }

    #[test]
    fn prune_events_removes_expired_and_stops_at_first_active() {
        let epg = VlcEpg::new(3, 88);
        let mut prog = EpgProgram::new(&epg);
        let mut view = EpgViewState::new();
        let mut mindate = None;

        // Event 1: [100, 200), Event 2: [200, 500), Event 3: [250, 280)
        // Note: Event 3 ends before 300, yet starts after Event 2 which does not end before 300;
        // upstream pruneEvents breaks at Event 2 because eventsbytime is ordered by start time.
        let events = vec![
            make_event(1, 100, 100, "Expired"),
            make_event(2, 200, 300, "Ongoing"),
            make_event(3, 250, 30, "LaterStart"),
        ];
        prog.update_events(&events, Some(0), &mut mindate, &mut view);
        assert_eq!(prog.get_current().map(EpgItem::event_id), Some(1));

        prog.prune_events(300, &mut view);

        assert!(!prog.events_by_id.contains_key(&1));
        assert!(prog.events_by_id.contains_key(&2));
        assert!(prog.events_by_id.contains_key(&3));
        assert_eq!(view.scene_items, vec![2, 3]);
        assert!(prog.get_current().is_none());
    }
}
