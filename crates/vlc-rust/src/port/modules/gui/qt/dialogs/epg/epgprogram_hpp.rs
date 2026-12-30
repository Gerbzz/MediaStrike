//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/EPGProgram.hpp`
//! (with companion inline semantics from `EPGProgram.cpp`, `EPGItem.hpp`, `EPGView.hpp`,
//! and `include/vlc_epg.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2016 VideoLAN Authors
//! - Licensed under GPL-2.0-or-later (Qt EPG dialog) / LGPL-2.1-or-later (`vlc-rust` crate).

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use crate::prelude::*;

/// Vertical track height per program row in the EPG timeline view (`TRACKS_HEIGHT`).
pub const TRACKS_HEIGHT: f64 = 60.0;

/// Key/value metadata entry on a `vlc_epg_event_t` (`description_items`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgDescriptionItem {
    pub key: String,
    pub value: String,
}

/// Pure-Rust representation of `vlc_epg_event_t` (`include/vlc_epg.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgEvent {
    /// Start timestamp in seconds since Unix epoch (`i_start`).
    pub start: i64,
    /// Duration of the event in seconds (`i_duration`).
    pub duration: u32,
    /// Unique event identifier within the event set (`i_id`).
    pub id: u16,
    /// Event title (`psz_name`).
    pub name: String,
    /// Short synopsis (`psz_short_description`).
    pub short_description: String,
    /// Extended description (`psz_description`).
    pub description: String,
    /// Transmission-order description metadata pairs (`description_items`).
    pub description_items: Vec<VlcEpgDescriptionItem>,
    /// Parental control rating, `0` when undefined (`i_rating`).
    pub rating: u8,
}

/// Pure-Rust representation of `vlc_epg_t` (`include/vlc_epg.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpg {
    /// Program / service name (`psz_name`).
    pub name: String,
    /// Unique identifier for this table/event set (`i_id`).
    pub id: u32,
    /// Channel / program reference id (`i_source_id`).
    pub source_id: u16,
    /// Program events (`pp_event` / `i_event`).
    pub events: Vec<VlcEpgEvent>,
    /// Whether this table holds present/following entries (`b_present`).
    pub present: bool,
    /// Optional index into `events` representing `p_current`.
    pub current_index: Option<usize>,
}

/// Pure-Rust epoch-second date/time value mirroring Qt's `QDateTime` usage in `EPGProgram`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub struct EpgDateTime {
    secs_since_epoch: i64,
    valid: bool,
}

impl EpgDateTime {
    /// Constructs an invalid `EpgDateTime` (`QDateTime()`).
    pub const fn invalid() -> Self {
        Self {
            secs_since_epoch: 0,
            valid: false,
        }
    }

    /// Constructs a valid `EpgDateTime` from Unix epoch seconds (`QDateTime::fromSecsSinceEpoch`).
    pub const fn from_secs_since_epoch(secs: i64) -> Self {
        Self {
            secs_since_epoch: secs,
            valid: true,
        }
    }

    /// Converts a `VlcTick` into an `EpgDateTime` (`VLC_TICK_INVALID` maps to invalid).
    pub const fn from_vlc_tick(tick: VlcTick) -> Self {
        if tick == VLC_TICK_INVALID {
            Self::invalid()
        } else {
            Self::from_secs_since_epoch(sec_from_vlc_tick(tick))
        }
    }

    /// Converts this timestamp to `VlcTick` (`VLC_TICK_INVALID` if invalid).
    pub const fn to_vlc_tick(self) -> VlcTick {
        if self.valid {
            vlc_tick_from_sec(self.secs_since_epoch)
        } else {
            VLC_TICK_INVALID
        }
    }

    /// Returns `true` if this date/time is valid (`QDateTime::isValid()`).
    pub const fn is_valid(self) -> bool {
        self.valid
    }

    /// Returns seconds since the Unix epoch.
    pub const fn secs_since_epoch(self) -> i64 {
        self.secs_since_epoch
    }

    /// Returns a new `EpgDateTime` offset by `secs` seconds (`QDateTime::addSecs`).
    pub const fn add_secs(self, secs: i64) -> Self {
        if self.valid {
            Self {
                secs_since_epoch: self.secs_since_epoch.saturating_add(secs),
                valid: true,
            }
        } else {
            self
        }
    }

    /// Returns signed elapsed seconds from `self` to `other` (`QDateTime::secsTo`).
    pub const fn secs_to(self, other: Self) -> i64 {
        other.secs_since_epoch.saturating_sub(self.secs_since_epoch)
    }
}

impl Ord for EpgDateTime {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.valid, self.secs_since_epoch).cmp(&(other.valid, other.secs_since_epoch))
    }
}

impl PartialOrd for EpgDateTime {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Pure-Rust representation of `EPGItem` referenced by `EPGProgram`.
#[derive(Debug, Clone, PartialEq)]
pub struct EpgItem {
    id: u16,
    start: EpgDateTime,
    duration: u32,
    name: String,
    description: String,
    short_description: String,
    description_items: Vec<VlcEpgDescriptionItem>,
    rating: u8,
    pos_x: f64,
    pos_y: f64,
    bounding_width: f64,
    bounding_height: f64,
}

impl EpgItem {
    /// Creates an `EpgItem` initialized from `data` (`EPGItem::EPGItem`).
    pub fn new(data: &VlcEpgEvent) -> Self {
        let mut item = Self {
            id: data.id,
            start: EpgDateTime::invalid(),
            duration: 0,
            name: String::new(),
            description: String::new(),
            short_description: String::new(),
            description_items: Vec::new(),
            rating: 0,
            pos_x: 0.0,
            pos_y: 0.0,
            bounding_width: 0.0,
            bounding_height: TRACKS_HEIGHT,
        };
        item.set_data(data);
        item
    }

    /// Event start timestamp (`EPGItem::start()`).
    pub fn start(&self) -> &EpgDateTime {
        &self.start
    }

    /// Event end timestamp (`EPGItem::end()`).
    pub fn end(&self) -> EpgDateTime {
        self.start.add_secs(i64::from(self.duration))
    }

    /// Duration in seconds (`EPGItem::duration()`).
    pub fn duration(&self) -> u32 {
        self.duration
    }

    /// Event identifier (`EPGItem::eventID()`).
    pub fn event_id(&self) -> u16 {
        self.id
    }

    /// Event title (`EPGItem::name()`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Combined description string (`EPGItem::description()`).
    pub fn description(&self) -> String {
        if self.description.is_empty() {
            return self.short_description.clone();
        }
        if self.short_description.is_empty() {
            return self.description.clone();
        }
        format!("{} - {}", self.description, self.short_description)
    }

    /// Parental rating (`EPGItem::rating()`).
    pub fn rating(&self) -> u8 {
        self.rating
    }

    /// Transmission-order description items (`EPGItem::descriptionItems()`).
    pub fn description_items(&self) -> &[VlcEpgDescriptionItem] {
        &self.description_items
    }

    /// Current scene coordinates `(x, y)` updated by `update_pos_with`.
    pub fn pos(&self) -> (f64, f64) {
        (self.pos_x, self.pos_y)
    }

    /// Bounding rectangle dimensions `(width, height)`.
    pub fn bounding_size(&self) -> (f64, f64) {
        (self.bounding_width, self.bounding_height)
    }

    /// Updates item fields from `data`, returning `true` when core fields changed (`EPGItem::setData`).
    pub fn set_data(&mut self, data: &VlcEpgEvent) -> bool {
        let new_time = EpgDateTime::from_secs_since_epoch(data.start);
        if self.start != new_time
            || self.name != data.name
            || self.description != data.description
            || self.short_description != data.short_description
            || self.duration != data.duration
        {
            self.start = new_time;
            self.name = data.name.clone();
            self.description = data.description.clone();
            self.short_description = data.short_description.clone();
            self.set_duration(data.duration);
            self.set_rating(data.rating);
            self.description_items = data.description_items.clone();
            true
        } else {
            false
        }
    }

    /// Sets duration and updates bounding width (`EPGItem::setDuration`).
    pub fn set_duration(&mut self, duration: u32) {
        self.duration = duration;
        self.bounding_width = f64::from(duration);
    }

    /// Sets parental rating (`EPGItem::setRating`).
    pub fn set_rating(&mut self, rating: u8) {
        self.rating = rating;
    }

    /// Updates scene coordinates from the view start time and program row (`EPGItem::updatePos`).
    pub fn update_pos_with(&mut self, overall_min: &EpgDateTime, program_pos: usize) {
        if overall_min.is_valid() {
            let x = overall_min.secs_to(self.start) as f64;
            let y = (program_pos as f64) * TRACKS_HEIGHT;
            self.pos_x = x;
            self.pos_y = y;
        }
    }

    /// Returns `true` if this event ends strictly before `reference` (`EPGItem::endsBefore`).
    pub fn ends_before(&self, reference: &EpgDateTime) -> bool {
        if !self.start.is_valid() || !reference.is_valid() {
            return false;
        }
        self.end() < *reference
    }

    /// Returns `true` if this event is active at `reference` (`EPGItem::playsAt`).
    pub fn plays_at(&self, reference: &EpgDateTime) -> bool {
        if !self.start.is_valid() || !reference.is_valid() {
            return false;
        }
        self.start <= *reference && !self.ends_before(reference)
    }
}

/// Pure-Rust view/scene host collaborating with `EPGProgram` (`EPGView`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpgView {
    start_time: EpgDateTime,
    has_focus: bool,
    scene_item_ids: Vec<u32>,
    focused_item_id: Option<u32>,
    activated_programs: Vec<u16>,
}

impl EpgView {
    /// Creates an empty `EpgView` with an invalid start time and no focus.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the view's earliest timeline timestamp (`EPGView::startTime`).
    pub fn start_time(&self) -> EpgDateTime {
        self.start_time
    }

    /// Sets the view's earliest timeline timestamp.
    pub fn set_start_time(&mut self, start_time: EpgDateTime) {
        self.start_time = start_time;
    }

    /// Returns whether the view currently holds UI focus (`QWidget::hasFocus`).
    pub fn has_focus(&self) -> bool {
        self.has_focus
    }

    /// Sets the focus state on the view.
    pub fn set_has_focus(&mut self, focused: bool) {
        self.has_focus = focused;
    }

    /// Adds an event item identifier to the scene (`view->scene()->addItem`).
    pub fn add_scene_item(&mut self, item_id: u32) {
        if !self.scene_item_ids.contains(&item_id) {
            self.scene_item_ids.push(item_id);
        }
    }

    /// Removes an event item identifier from the scene (`view->scene()->removeItem`).
    pub fn remove_scene_item(&mut self, item_id: u32) {
        self.scene_item_ids.retain(|&id| id != item_id);
        if self.focused_item_id == Some(item_id) {
            self.focused_item_id = None;
        }
    }

    /// Focuses an item (`EPGView::focusItem`).
    pub fn focus_item(&mut self, item_id: u32) {
        self.focused_item_id = Some(item_id);
        self.has_focus = true;
    }

    /// Activates the program identified by `source_id` (`EPGView::activateProgram`).
    pub fn activate_program(&mut self, source_id: u16) {
        self.activated_programs.push(source_id);
    }

    /// Returns the item IDs currently registered in the scene.
    pub fn scene_items(&self) -> &[u32] {
        &self.scene_item_ids
    }

    /// Returns the currently focused item ID, if any.
    pub fn focused_item(&self) -> Option<u32> {
        self.focused_item_id
    }

    /// Returns the log of activated program `source_id`s.
    pub fn activated_programs(&self) -> &[u16] {
        &self.activated_programs
    }
}

/// Pure-Rust port of `EPGProgram` (`modules/gui/qt/dialogs/epg/EPGProgram.hpp`).
#[derive(Debug)]
pub struct EpgProgram {
    /// Events indexed by 32-bit promoted event id (`eventsbyid`).
    pub eventsbyid: HashMap<u32, EpgItem>,
    /// Chronological index from event start time to event id (`eventsbytime`).
    pub eventsbytime: BTreeMap<EpgDateTime, u32>,

    current_id: Option<u32>,
    view: Option<Rc<RefCell<EpgView>>>,
    pos: usize,

    name: String,
    id: u32,
    sourceid: u16,
}

impl EpgProgram {
    /// Constructs a new `EpgProgram` from an optional `EpgView` and `VlcEpg` descriptor
    /// (`EPGProgram::EPGProgram( EPGView *, const vlc_epg_t * )`).
    pub fn new(view: Option<Rc<RefCell<EpgView>>>, epg: &VlcEpg) -> Self {
        Self {
            eventsbyid: HashMap::new(),
            eventsbytime: BTreeMap::new(),
            current_id: None,
            view,
            pos: 0,
            name: epg.name.clone(),
            id: epg.id,
            sourceid: epg.source_id,
        }
    }

    /// Removes expired events whose end timestamp precedes `date` (`EPGProgram::pruneEvents`).
    pub fn prune_events(&mut self, date: &EpgDateTime) {
        loop {
            let first = self.eventsbytime.iter().next().map(|(&k, &id)| (k, id));
            let Some((start_key, item_id)) = first else {
                break;
            };
            let expired = self
                .eventsbyid
                .get(&item_id)
                .is_some_and(|item| item.ends_before(date));
            if expired {
                self.eventsbyid.remove(&item_id);
                if let Some(view) = &self.view {
                    view.borrow_mut().remove_scene_item(item_id);
                }
                if self.current_id == Some(item_id) {
                    self.current_id = None;
                }
                self.eventsbytime.remove(&start_key);
            } else {
                break;
            }
        }
    }

    /// Inserts or updates program events, tracks `current`, and updates `mindate`
    /// (`EPGProgram::updateEvents`).
    pub fn update_events(
        &mut self,
        events: &[VlcEpgEvent],
        current: Option<&VlcEpgEvent>,
        mindate: &mut EpgDateTime,
    ) {
        let view_start = self.view.as_ref().map(|v| v.borrow().start_time());

        for event in events {
            let event_start = EpgDateTime::from_secs_since_epoch(event.start);
            if !mindate.is_valid() || event_start < *mindate {
                *mindate = event_start;
            }

            let key_id = u32::from(event.id);
            let mut touched_id: Option<u32> = None;

            if let Some(epg_item) = self.eventsbyid.get_mut(&key_id) {
                let old_start = *epg_item.start();
                if event_start != old_start {
                    self.eventsbytime.remove(&old_start);
                    self.eventsbytime.insert(event_start, key_id);
                }
                epg_item.set_data(event);
                if let Some(ref vs) = view_start {
                    epg_item.update_pos_with(vs, self.pos);
                }
                touched_id = Some(key_id);
            } else if !self.eventsbytime.contains_key(&event_start) {
                let mut epg_item = EpgItem::new(event);
                if let Some(ref vs) = view_start {
                    epg_item.update_pos_with(vs, self.pos);
                }
                self.eventsbyid.insert(key_id, epg_item);
                self.eventsbytime.insert(event_start, key_id);

                if let Some(view) = &self.view {
                    let mut v = view.borrow_mut();
                    v.add_scene_item(key_id);
                    if !v.has_focus() {
                        v.focus_item(key_id);
                    }
                }
                touched_id = Some(key_id);
            }

            if let Some(curr) = current {
                if std::ptr::eq(curr, event) || curr == event {
                    self.current_id = touched_id;
                }
            }
        }
    }

    /// Recomputes scene positions for all events in this program (`EPGProgram::updateEventPos`).
    pub fn update_event_pos(&mut self) {
        let view_start = self.view.as_ref().map(|v| v.borrow().start_time());
        if let Some(ref vs) = view_start {
            let program_pos = self.pos;
            for item in self.eventsbyid.values_mut() {
                item.update_pos_with(vs, program_pos);
            }
        }
    }

    /// Returns the vertical row position of this program (`EPGProgram::getPosition`).
    pub fn get_position(&self) -> usize {
        self.pos
    }

    /// Sets the vertical row position of this program (`EPGProgram::setPosition`).
    pub fn set_position(&mut self, pos: usize) {
        self.pos = pos;
    }

    /// Activates this program in its parent `EpgView` (`EPGProgram::activate`).
    pub fn activate(&self) {
        if let Some(view) = &self.view {
            view.borrow_mut().activate_program(self.sourceid);
        }
    }

    /// Returns the currently airing event item, if any (`EPGProgram::getCurrent`).
    pub fn get_current(&self) -> Option<&EpgItem> {
        self.current_id.and_then(|id| self.eventsbyid.get(&id))
    }

    /// Returns the program/channel display name (`EPGProgram::getName`).
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Returns the program table id (`id`).
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Returns the source/channel id (`sourceid`).
    pub fn source_id(&self) -> u16 {
        self.sourceid
    }

    /// Ordering comparator by program row position (`EPGProgram::lessThan`).
    pub fn less_than(a: &EpgProgram, b: &EpgProgram) -> bool {
        a.pos < b.pos
    }
}

impl Drop for EpgProgram {
    fn drop(&mut self) {
        self.eventsbyid.clear();
        self.eventsbytime.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_epg(name: &str, id: u32, source_id: u16) -> VlcEpg {
        VlcEpg {
            name: name.to_string(),
            id,
            source_id,
            events: Vec::new(),
            present: true,
            current_index: None,
        }
    }

    fn sample_event(id: u16, start: i64, duration: u32, name: &str) -> VlcEpgEvent {
        VlcEpgEvent {
            id,
            start,
            duration,
            name: name.to_string(),
            short_description: format!("Short {name}"),
            description: format!("Long {name}"),
            description_items: vec![VlcEpgDescriptionItem {
                key: "Genre".to_string(),
                value: "News".to_string(),
            }],
            rating: 12,
        }
    }

    #[test]
    fn construct_position_ordering_and_activate() {
        let view = Rc::new(RefCell::new(EpgView::new()));
        let mut p1 = EpgProgram::new(Some(Rc::clone(&view)), &sample_epg("Channel One", 10, 101));
        let mut p2 = EpgProgram::new(Some(Rc::clone(&view)), &sample_epg("Channel Two", 20, 202));

        assert_eq!(p1.get_name(), "Channel One");
        assert_eq!(p1.id(), 10);
        assert_eq!(p1.source_id(), 101);
        assert_eq!(p1.get_position(), 0);
        assert!(p1.get_current().is_none());

        p1.set_position(1);
        p2.set_position(3);
        assert!(EpgProgram::less_than(&p1, &p2));
        assert!(!EpgProgram::less_than(&p2, &p1));

        p1.activate();
        p2.activate();
        assert_eq!(view.borrow().activated_programs(), &[101, 202]);
    }

    #[test]
    fn update_events_inserts_reindexes_and_tracks_current_and_mindate() {
        let view = Rc::new(RefCell::new(EpgView::new()));
        let mut prog = EpgProgram::new(Some(Rc::clone(&view)), &sample_epg("BBC", 1, 55));

        let events = vec![
            sample_event(1, 2_000, 600, "Late Show"),
            sample_event(2, 1_000, 600, "Early News"),
            // Same start time as id=2: must be ignored to avoid time-map inconsistency.
            sample_event(3, 1_000, 300, "Duplicate Start"),
        ];

        let mut mindate = EpgDateTime::invalid();
        prog.update_events(&events, Some(&events[1]), &mut mindate);

        assert!(mindate.is_valid());
        assert_eq!(mindate.secs_since_epoch(), 1_000);
        assert_eq!(prog.eventsbyid.len(), 2);
        assert_eq!(prog.eventsbytime.len(), 2);
        assert!(!prog.eventsbyid.contains_key(&3));
        assert_eq!(prog.get_current().map(EpgItem::event_id), Some(2));
        assert_eq!(view.borrow().scene_items(), &[1, 2]);
        assert_eq!(view.borrow().focused_item(), Some(1));

        // Update existing event 1 with a new start time earlier than mindate.
        let updated = vec![sample_event(1, 500, 900, "Rescheduled Show")];
        prog.update_events(&updated, Some(&updated[0]), &mut mindate);

        assert_eq!(mindate.secs_since_epoch(), 500);
        assert_eq!(prog.eventsbyid.len(), 2);
        assert_eq!(prog.eventsbytime.len(), 2);
        assert!(!prog
            .eventsbytime
            .contains_key(&EpgDateTime::from_secs_since_epoch(2_000)));
        assert_eq!(
            prog.eventsbytime
                .get(&EpgDateTime::from_secs_since_epoch(500))
                .copied(),
            Some(1)
        );
        assert_eq!(prog.get_current().map(EpgItem::name), Some("Rescheduled Show"));
    }

    #[test]
    fn prune_events_removes_expired_and_stops_at_active() {
        let view = Rc::new(RefCell::new(EpgView::new()));
        let mut prog = EpgProgram::new(Some(Rc::clone(&view)), &sample_epg("Arte", 2, 77));

        let events = vec![
            sample_event(10, 1_000, 300, "Expired 1"),
            sample_event(11, 1_300, 300, "Expired 2"),
            sample_event(12, 1_600, 600, "Current"),
        ];
        let mut mindate = EpgDateTime::invalid();
        prog.update_events(&events, Some(&events[0]), &mut mindate);
        assert_eq!(prog.get_current().map(EpgItem::event_id), Some(10));

        // At t=1650: event 10 ends at 1300 (<1650), event 11 ends at 1600 (<1650),
        // event 12 ends at 2200 (>=1650), so pruning stops at event 12.
        prog.prune_events(&EpgDateTime::from_secs_since_epoch(1_650));

        assert_eq!(prog.eventsbyid.len(), 1);
        assert_eq!(prog.eventsbytime.len(), 1);
        assert!(prog.eventsbyid.contains_key(&12));
        assert!(prog.get_current().is_none());
        assert_eq!(view.borrow().scene_items(), &[12]);
        assert!(view.borrow().focused_item().is_none());
    }

    #[test]
    fn update_event_pos_and_tick_conversions() {
        let view = Rc::new(RefCell::new(EpgView::new()));
        view.borrow_mut()
            .set_start_time(EpgDateTime::from_secs_since_epoch(1_000));

        let mut prog = EpgProgram::new(Some(Rc::clone(&view)), &sample_epg("ZDF", 3, 88));
        prog.set_position(2);

        let events = vec![sample_event(42, 1_120, 180, "Documentary")];
        let mut mindate = EpgDateTime::invalid();
        prog.update_events(&events, None, &mut mindate);
        prog.update_event_pos();

        let item = prog.eventsbyid.get(&42).expect("event 42 present");
        assert_eq!(item.pos(), (120.0, 2.0 * TRACKS_HEIGHT));
        assert_eq!(item.bounding_size(), (180.0, TRACKS_HEIGHT));
        assert_eq!(item.description(), "Long Documentary - Short Documentary");
        assert!(item.plays_at(&EpgDateTime::from_secs_since_epoch(1_200)));
        assert!(!item.plays_at(&EpgDateTime::from_secs_since_epoch(1_301)));

        let tick_dt = EpgDateTime::from_vlc_tick(vlc_tick_from_sec(1_120));
        assert_eq!(tick_dt, *item.start());
        assert_eq!(tick_dt.to_vlc_tick(), vlc_tick_from_sec(1_120));
        assert_eq!(EpgDateTime::from_vlc_tick(VLC_TICK_INVALID), EpgDateTime::invalid());
    }
}
