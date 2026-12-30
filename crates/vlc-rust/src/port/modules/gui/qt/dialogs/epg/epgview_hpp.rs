//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/EPGView.hpp`.
//!
//! Original copyright and license provenance:
//! - Copyright © 2009-2010 VideoLAN
//! - Authors: Ludovic Fauvet <etix@l0cal.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream `EPGView.hpp`).
//!
//! Declares `TRACKS_HEIGHT`, `EPGGraphicsScene`, and `EPGView` along with
//! self-contained pure-Rust supporting models for EPG programs, items,
//! scene background rendering operations, and signal emissions.

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// Vertical track height per channel row in pixels (`#define TRACKS_HEIGHT 60`).
pub const TRACKS_HEIGHT: i32 = 60;

/// Seconds in a standard 24-hour day, used for day-boundary calculations.
const SECS_PER_DAY: i64 = 86_400;

/// RGB color used for scene drawing operations.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct EpgColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl EpgColor {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// Palette role matching `QPalette::Base` / `QPalette::AlternateBase` used by
/// `EPGGraphicsScene::drawBackground`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum EpgPaletteRole {
    Base,
    AlternateBase,
}

/// 2D floating-point rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EpgRectF {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl EpgRectF {
    pub const fn new(left: f64, top: f64, width: f64, height: f64) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    pub fn right(&self) -> f64 {
        self.left + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.top + self.height
    }

    pub fn set_left(&mut self, left: f64) {
        let old_right = self.right();
        self.left = left;
        self.width = old_right - left;
    }

    pub fn set_right(&mut self, right: f64) {
        self.width = right - self.left;
    }
}

/// Qt-compatible widget alignment flags (`Qt::AlignLeft | Qt::AlignTop`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct EpgAlignment {
    pub bits: u32,
}

impl EpgAlignment {
    pub const ALIGN_LEFT: u32 = 0x0001;
    pub const ALIGN_TOP: u32 = 0x0020;

    pub const fn new(bits: u32) -> Self {
        Self { bits }
    }
}

impl Default for EpgAlignment {
    fn default() -> Self {
        Self::new(Self::ALIGN_LEFT | Self::ALIGN_TOP)
    }
}

/// Frame style mirroring `QFrame::Shape`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum EpgFrameStyle {
    NoFrame,
    #[default]
    Box,
    Panel,
}

/// Lightweight UTC epoch-seconds timestamp mirroring `QDateTime` semantics
/// (valid vs. null/invalid, `addSecs`, `secsTo`, `startOfDay`, `daysTo`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct EpgDateTime {
    epoch_secs: Option<i64>,
}

impl EpgDateTime {
    /// Returns an invalid/null timestamp (`QDateTime()`).
    pub const fn invalid() -> Self {
        Self { epoch_secs: None }
    }

    /// Creates a valid timestamp from Unix epoch seconds.
    pub const fn from_secs_since_epoch(secs: i64) -> Self {
        Self {
            epoch_secs: Some(secs),
        }
    }

    /// Converts a `VlcTick` (microseconds) to an `EpgDateTime`, treating `VLC_TICK_INVALID` as invalid.
    pub const fn from_vlc_tick(tick: VlcTick) -> Self {
        if tick == VLC_TICK_INVALID {
            Self::invalid()
        } else {
            Self::from_secs_since_epoch(sec_from_vlc_tick(tick))
        }
    }

    /// Converts this timestamp into `VlcTick`, returning `VLC_TICK_INVALID` if invalid.
    pub const fn to_vlc_tick(&self) -> VlcTick {
        match self.epoch_secs {
            Some(s) => vlc_tick_from_sec(s),
            None => VLC_TICK_INVALID,
        }
    }

    /// Returns `true` if the timestamp holds a valid date-time (`QDateTime::isValid()`).
    pub const fn is_valid(&self) -> bool {
        self.epoch_secs.is_some()
    }

    /// Returns the underlying Unix epoch seconds if valid.
    pub const fn secs_since_epoch(&self) -> Option<i64> {
        self.epoch_secs
    }

    /// Mirrors `QDateTime::addSecs(qint64)`.
    pub const fn add_secs(&self, secs: i64) -> Self {
        match self.epoch_secs {
            Some(s) => Self::from_secs_since_epoch(s.saturating_add(secs)),
            None => Self::invalid(),
        }
    }

    /// Mirrors `QDateTime::addDays(qint64)`.
    pub const fn add_days(&self, days: i64) -> Self {
        self.add_secs(days.saturating_mul(SECS_PER_DAY))
    }

    /// Mirrors `QDateTime::secsTo(const QDateTime &other)`.
    pub const fn secs_to(&self, other: &Self) -> i64 {
        match (self.epoch_secs, other.epoch_secs) {
            (Some(a), Some(b)) => b.saturating_sub(a),
            _ => 0,
        }
    }

    /// Mirrors `QDateTime::date().startOfDay()`.
    pub const fn start_of_day(&self) -> Self {
        match self.epoch_secs {
            Some(s) => Self::from_secs_since_epoch(s.div_euclid(SECS_PER_DAY) * SECS_PER_DAY),
            None => Self::invalid(),
        }
    }

    /// Mirrors `QDateTime::date().daysTo(other.date())`.
    pub const fn days_to(&self, other: &Self) -> i64 {
        match (self.epoch_secs, other.epoch_secs) {
            (Some(a), Some(b)) => b
                .div_euclid(SECS_PER_DAY)
                .saturating_sub(a.div_euclid(SECS_PER_DAY)),
            _ => 0,
        }
    }
}

/// Pure-Rust representation of `vlc_epg_event_t` passed to `EPGView::updateEPG`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpgEvent {
    pub i_start: i64,
    pub i_duration: u32,
    pub i_id: u16,
    pub psz_name: String,
    pub psz_short_description: String,
    pub psz_description: String,
    pub description_items: Vec<(String, String)>,
    pub i_rating: u8,
}

impl VlcEpgEvent {
    pub fn new(i_id: u16, i_start: i64, i_duration: u32, name: impl Into<String>) -> Self {
        Self {
            i_start,
            i_duration,
            i_id,
            psz_name: name.into(),
            psz_short_description: String::new(),
            psz_description: String::new(),
            description_items: Vec::new(),
            i_rating: 0,
        }
    }
}

/// Pure-Rust representation of `vlc_epg_t` passed to `EPGView::updateEPG`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpg {
    pub psz_name: String,
    pub i_id: u32,
    pub i_source_id: u16,
    pub events: Vec<VlcEpgEvent>,
    pub b_present: bool,
    pub current_event_id: Option<u16>,
}

impl VlcEpg {
    pub fn new(i_id: u32, i_source_id: u16, name: impl Into<String>) -> Self {
        Self {
            psz_name: name.into(),
            i_id,
            i_source_id,
            events: Vec::new(),
            b_present: false,
            current_event_id: None,
        }
    }
}

/// Forward-declared EPG event graphics item (`class EPGItem` in `EPGView.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EPGItem {
    pub event_id: u16,
    pub program_source_id: u16,
    pub start: EpgDateTime,
    pub duration: u32,
    pub name: String,
    pub short_description: String,
    pub description: String,
    pub description_items: Vec<(String, String)>,
    pub rating: u8,
    pub current: bool,
    pub x_pos: i64,
    pub y_pos: i64,
}

impl EPGItem {
    pub fn from_vlc_event(event: &VlcEpgEvent, program_source_id: u16, current: bool) -> Self {
        Self {
            event_id: event.i_id,
            program_source_id,
            start: EpgDateTime::from_secs_since_epoch(event.i_start),
            duration: event.i_duration,
            name: event.psz_name.clone(),
            short_description: event.psz_short_description.clone(),
            description: event.psz_description.clone(),
            description_items: event.description_items.clone(),
            rating: event.i_rating,
            current,
            x_pos: 0,
            y_pos: 0,
        }
    }

    pub const fn start(&self) -> &EpgDateTime {
        &self.start
    }

    pub const fn duration(&self) -> u32 {
        self.duration
    }

    pub const fn end(&self) -> EpgDateTime {
        self.start.add_secs(self.duration as i64)
    }

    pub fn ends_before(&self, dt: &EpgDateTime) -> bool {
        match (self.end().secs_since_epoch(), dt.secs_since_epoch()) {
            (Some(end_s), Some(dt_s)) => end_s <= dt_s,
            _ => false,
        }
    }

    pub fn update_pos(&mut self, view_start: &EpgDateTime, track_pos: usize) {
        self.x_pos = view_start.secs_to(&self.start);
        self.y_pos = (track_pos as i64).saturating_mul(TRACKS_HEIGHT as i64);
    }
}

/// Pure-Rust representation of `EPGProgram` used by `EPGView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EPGProgram {
    pub id: u32,
    pub source_id: u16,
    pub pos: usize,
    pub name: String,
    pub current_event_id: Option<u16>,
    pub events_by_id: HashMap<u16, EPGItem>,
    pub events_by_time: BTreeMap<i64, Vec<u16>>,
}

impl EPGProgram {
    pub fn from_vlc_epg(epg: &VlcEpg) -> Self {
        Self {
            id: epg.i_id,
            source_id: epg.i_source_id,
            pos: 0,
            name: epg.psz_name.clone(),
            current_event_id: epg.current_event_id,
            events_by_id: HashMap::new(),
            events_by_time: BTreeMap::new(),
        }
    }

    pub const fn get_position(&self) -> usize {
        self.pos
    }

    pub fn set_position(&mut self, pos: usize) {
        self.pos = pos;
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_current(&self) -> Option<&EPGItem> {
        self.current_event_id
            .and_then(|id| self.events_by_id.get(&id))
    }

    /// Updates program events from `vlc_epg_event_t` slices and tracks earliest start time.
    pub fn update_events(
        &mut self,
        events: &[VlcEpgEvent],
        current_id: Option<u16>,
        updt_min_time: &mut EpgDateTime,
    ) {
        self.current_event_id = current_id;

        for item in self.events_by_id.values_mut() {
            item.current = current_id == Some(item.event_id);
        }

        for ev in events {
            let ev_start = EpgDateTime::from_secs_since_epoch(ev.i_start);
            if !updt_min_time.is_valid()
                || ev_start.secs_since_epoch() < updt_min_time.secs_since_epoch()
            {
                *updt_min_time = ev_start;
            }

            if let Some(existing) = self.events_by_id.get(&ev.i_id) {
                let old_start = existing.start.secs_since_epoch().unwrap_or(0);
                if old_start != ev.i_start {
                    if let Some(ids) = self.events_by_time.get_mut(&old_start) {
                        ids.retain(|&id| id != ev.i_id);
                        if ids.is_empty() {
                            self.events_by_time.remove(&old_start);
                        }
                    }
                    self.events_by_time
                        .entry(ev.i_start)
                        .or_default()
                        .push(ev.i_id);
                }
            } else {
                self.events_by_time
                    .entry(ev.i_start)
                    .or_default()
                    .push(ev.i_id);
            }

            let is_current = current_id == Some(ev.i_id);
            let item = EPGItem::from_vlc_event(ev, self.source_id, is_current);
            self.events_by_id.insert(ev.i_id, item);
        }
    }

    /// Removes expired events ending before or at `min_time` and clears stale `current`.
    pub fn prune_events(&mut self, min_time: &EpgDateTime) {
        let expired_ids: Vec<u16> = self
            .events_by_id
            .iter()
            .filter_map(|(&id, item)| {
                if item.ends_before(min_time) {
                    Some(id)
                } else {
                    None
                }
            })
            .collect();

        for id in expired_ids {
            if let Some(removed) = self.events_by_id.remove(&id) {
                if let Some(start_s) = removed.start.secs_since_epoch() {
                    if let Some(ids) = self.events_by_time.get_mut(&start_s) {
                        ids.retain(|&eid| eid != id);
                        if ids.is_empty() {
                            self.events_by_time.remove(&start_s);
                        }
                    }
                }
                if self.current_event_id == Some(id) {
                    self.current_event_id = None;
                }
            }
        }
    }

    /// Updates positions for all items in this program relative to `view_start`.
    pub fn update_event_pos(&mut self, view_start: &EpgDateTime) {
        let pos = self.pos;
        for item in self.events_by_id.values_mut() {
            item.update_pos(view_start, pos);
        }
    }

    /// Returns the chronologically latest item (`eventsbytime.last()`).
    pub fn last_event(&self) -> Option<&EPGItem> {
        self.events_by_time
            .values()
            .next_back()
            .and_then(|ids| ids.last())
            .and_then(|id| self.events_by_id.get(id))
    }
}

/// Drawing primitives emitted by `EPGGraphicsScene::drawBackground`.
#[derive(Debug, Clone, PartialEq)]
pub enum EpgSceneDrawOp {
    FillRect {
        rect: EpgRectF,
        role: EpgPaletteRole,
    },
    DrawLine {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        color: EpgColor,
    },
}

/// Pure-Rust representation of `class EPGGraphicsScene : public QGraphicsScene`
/// from `modules/gui/qt/dialogs/epg/EPGView.hpp`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EPGGraphicsScene {
    scene_width: f64,
    scene_height: f64,
}

impl EPGGraphicsScene {
    /// Mirrors `EPGGraphicsScene::EPGGraphicsScene(QObject *parent = 0)`.
    pub const fn new() -> Self {
        Self {
            scene_width: 0.0,
            scene_height: 0.0,
        }
    }

    pub fn set_scene_size(&mut self, width: f64, height: f64) {
        self.scene_width = width.max(0.0);
        self.scene_height = height.max(0.0);
    }

    pub const fn width(&self) -> f64 {
        self.scene_width
    }

    pub const fn height(&self) -> f64 {
        self.scene_height
    }

    /// Protected override `drawBackground(QPainter *, const QRectF &)`.
    ///
    /// Emits alternating day bands, horizontal channel dividers spaced by
    /// `TRACKS_HEIGHT`, and the current EPG time vertical marker when valid.
    pub fn draw_background(&self, view: Option<&EPGView>, rect: EpgRectF) -> Vec<EpgSceneDrawOp> {
        let Some(epg_view) = view else {
            return Vec::new();
        };

        let start_time = epg_view.start_time();
        if !start_time.is_valid() {
            return Vec::new();
        }

        let mut ops = Vec::new();

        // Day change bands
        let rect_start_time = start_time.add_secs(rect.left as i64);
        let mut next_day_limit = rect_start_time.start_of_day();
        let mut area = rect;

        while area.left < self.scene_width {
            next_day_limit = next_day_limit.add_days(1);
            let right = start_time.secs_to(&next_day_limit) as f64;
            area.set_right(right);

            let role = if start_time.days_to(&next_day_limit) % 2 != 0 {
                EpgPaletteRole::Base
            } else {
                EpgPaletteRole::AlternateBase
            };
            ops.push(EpgSceneDrawOp::FillRect { rect: area, role });

            let next_left = right + 1.0;
            if next_left <= area.left {
                break;
            }
            area.set_left(next_left);
        }

        // Channel separator lines
        let line_color = EpgColor::new(224, 224, 224);
        let mut y = (rect.top as i32).saturating_add(TRACKS_HEIGHT);
        let rect_bottom = rect.bottom() as i32;
        while y < rect_bottom {
            let yf = y as f64;
            ops.push(EpgSceneDrawOp::DrawLine {
                x1: rect.left,
                y1: yf,
                x2: rect.right(),
                y2: yf,
                color: line_color,
            });
            y = y.saturating_add(TRACKS_HEIGHT);
        }

        // Current hour line
        let epg_time = epg_view.epg_time();
        if epg_time.is_valid() {
            let x = start_time.secs_to(&epg_time) as f64;
            ops.push(EpgSceneDrawOp::DrawLine {
                x1: x,
                y1: rect.top,
                x2: x,
                y2: rect.bottom(),
                color: EpgColor::new(255, 192, 192),
            });
        }

        ops
    }
}

/// Signals declared on `EPGView` in `EPGView.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EpgViewSignal {
    RangeChanged {
        start: EpgDateTime,
        max: EpgDateTime,
    },
    ItemFocused(EPGItem),
    ProgramAdded {
        id: u32,
        source_id: u16,
        pos: usize,
        name: String,
    },
    ProgramActivated(i32),
}

/// Pure-Rust representation of `class EPGView : public QGraphicsView`
/// from `modules/gui/qt/dialogs/epg/EPGView.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct EPGView {
    pub contents_margins: [i32; 4],
    pub frame_style: EpgFrameStyle,
    pub alignment: EpgAlignment,
    pub scene: EPGGraphicsScene,
    pub transform_scale: (f64, f64),

    // Protected fields matching EPGView.hpp
    m_epg_time: EpgDateTime,
    m_start_time: EpgDateTime,
    m_max_time: EpgDateTime,
    m_updt_min_time: EpgDateTime,
    m_scale_factor: i32,
    m_duration: i32,

    // Private map matching `QHash<uint16_t, EPGProgram*> programs`
    programs: HashMap<u16, EPGProgram>,

    // Signal queue mirroring Qt signal emissions
    emitted_signals: Vec<EpgViewSignal>,
}

impl Default for EPGView {
    fn default() -> Self {
        Self::new()
    }
}

impl EPGView {
    /// Mirrors `EPGView::EPGView(QWidget *parent = 0)`.
    pub fn new() -> Self {
        Self {
            contents_margins: [0, 0, 0, 0],
            frame_style: EpgFrameStyle::Box,
            alignment: EpgAlignment::default(),
            scene: EPGGraphicsScene::new(),
            transform_scale: (1.0, 1.0),
            m_epg_time: EpgDateTime::invalid(),
            m_start_time: EpgDateTime::invalid(),
            m_max_time: EpgDateTime::invalid(),
            m_updt_min_time: EpgDateTime::invalid(),
            m_scale_factor: 1,
            m_duration: 0,
            programs: HashMap::new(),
            emitted_signals: Vec::new(),
        }
    }

    /// Mirrors `void setScale(double scaleFactor)`.
    pub fn set_scale(&mut self, scale_factor: f64) {
        self.m_scale_factor = scale_factor as i32;
        self.transform_scale = (scale_factor, 1.0);
    }

    pub const fn scale_factor(&self) -> i32 {
        self.m_scale_factor
    }

    pub const fn duration(&self) -> i32 {
        self.m_duration
    }

    pub fn set_duration(&mut self, duration: i32) {
        self.m_duration = duration;
    }

    /// Mirrors `const QDateTime& startTime() const`.
    pub const fn start_time(&self) -> &EpgDateTime {
        &self.m_start_time
    }

    /// Mirrors `QDateTime epgTime() const`.
    pub const fn epg_time(&self) -> EpgDateTime {
        if self.m_start_time.is_valid() && self.m_max_time.is_valid() {
            self.m_epg_time
        } else {
            EpgDateTime::invalid()
        }
    }

    /// Mirrors `void setEpgTime(const QDateTime&)`.
    pub fn set_epg_time(&mut self, time: EpgDateTime) {
        self.m_epg_time = time;
    }

    /// Mirrors `bool updateEPG(const vlc_epg_t * const *, size_t)`.
    pub fn update_epg(&mut self, epgs: &[VlcEpg]) -> bool {
        self.m_updt_min_time = EpgDateTime::invalid();

        for p_epg in epgs {
            if !self.programs.contains_key(&p_epg.i_source_id) {
                let mut program = EPGProgram::from_vlc_epg(p_epg);
                program.set_position(self.programs.len());
                self.emitted_signals.push(EpgViewSignal::ProgramAdded {
                    id: program.id,
                    source_id: program.source_id,
                    pos: program.pos,
                    name: program.name.clone(),
                });
                self.programs.insert(p_epg.i_source_id, program);
            }

            if let Some(program) = self.programs.get_mut(&p_epg.i_source_id) {
                program.update_events(
                    &p_epg.events,
                    p_epg.current_event_id,
                    &mut self.m_updt_min_time,
                );
            }
        }

        if !self.m_start_time.is_valid() {
            self.m_start_time = self.m_updt_min_time;
        }

        true
    }

    /// Checked helper validating that at least one EPG program/event update succeeded.
    pub fn try_update_epg(&mut self, epgs: &[VlcEpg]) -> VlcResult<()> {
        if epgs.is_empty() {
            return Err(VlcError::InvalidArg("EPG list must not be empty".to_owned()));
        }
        self.update_epg(epgs);
        Ok(())
    }

    /// Mirrors `void reset()`.
    pub fn reset(&mut self) {
        self.programs.clear();
        self.m_start_time = EpgDateTime::invalid();
        self.m_max_time = EpgDateTime::invalid();
        self.m_updt_min_time = EpgDateTime::invalid();
    }

    /// Mirrors `void cleanup()`.
    pub fn cleanup(&mut self) {
        self.walk_items(true);
    }

    /// Mirrors `bool hasValidData() const`.
    pub fn has_valid_data(&self) -> bool {
        !self.programs.is_empty()
    }

    /// Mirrors `void activateProgram(int)`.
    pub fn activate_program(&mut self, id: i32) {
        self.emitted_signals
            .push(EpgViewSignal::ProgramActivated(id));
    }

    /// Public slot `void focusItem(EPGItem *)`.
    pub fn focus_item(&mut self, item: EPGItem) {
        self.emitted_signals.push(EpgViewSignal::ItemFocused(item));
    }

    /// Protected method `void walkItems(bool)`.
    pub fn walk_items(&mut self, b_cleanup: bool) {
        self.m_updt_min_time = self.m_start_time;
        let mut max_time = EpgDateTime::invalid();
        let mut b_range_changed = false;

        for program in self.programs.values_mut() {
            if b_cleanup && self.m_updt_min_time.is_valid() {
                program.prune_events(&self.m_updt_min_time);
            }

            if let Some(last) = program.last_event() {
                let candidate_end = last.end();
                if !max_time.is_valid()
                    || candidate_end.secs_since_epoch() > max_time.secs_since_epoch()
                {
                    max_time = candidate_end;
                }
            }
        }

        if self.m_start_time.is_valid() && self.m_start_time != self.m_updt_min_time {
            b_range_changed = self.m_updt_min_time.is_valid();
        }

        if max_time.is_valid() && self.m_max_time != max_time {
            b_range_changed |= self.m_updt_min_time.is_valid();
        }

        self.m_start_time = self.m_updt_min_time;
        self.m_max_time = max_time;

        if b_range_changed {
            let start = self.m_start_time;
            for program in self.programs.values_mut() {
                program.update_event_pos(&start);
            }
            self.emitted_signals.push(EpgViewSignal::RangeChanged {
                start: self.m_start_time,
                max: self.m_max_time,
            });
        }
    }

    /// Returns a reference to the program map (`programs`).
    pub fn programs(&self) -> &HashMap<u16, EPGProgram> {
        &self.programs
    }

    /// Returns the maximum computed end time (`m_maxTime`).
    pub const fn max_time(&self) -> &EpgDateTime {
        &self.m_max_time
    }

    /// Returns all pending signals emitted by the view without draining them.
    pub fn signals(&self) -> &[EpgViewSignal] {
        &self.emitted_signals
    }

    /// Drains and returns all pending signals emitted by the view.
    pub fn take_signals(&mut self) -> Vec<EpgViewSignal> {
        std::mem::take(&mut self.emitted_signals)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_and_scale_configuration() {
        let mut view = EPGView::new();
        assert_eq!(TRACKS_HEIGHT, 60);
        assert_eq!(view.contents_margins, [0, 0, 0, 0]);
        assert_eq!(view.frame_style, EpgFrameStyle::Box);
        assert!(!view.has_valid_data());
        assert!(!view.start_time().is_valid());
        assert!(!view.epg_time().is_valid());

        view.set_epg_time(EpgDateTime::from_secs_since_epoch(1_700_000_500));
        // epg_time() remains invalid until both m_start_time and m_max_time are valid.
        assert!(!view.epg_time().is_valid());

        view.set_scale(2.5);
        assert_eq!(view.scale_factor(), 2);
        assert_eq!(view.transform_scale, (2.5, 1.0));
    }

    #[test]
    fn update_epg_walk_items_and_reset_lifecycle() {
        let mut view = EPGView::new();
        let mut epg = VlcEpg::new(100, 10, "Channel 10");
        epg.events.push(VlcEpgEvent::new(1, 1_700_000_000, 1_800, "News"));
        epg.events.push(VlcEpgEvent::new(2, 1_700_001_800, 3_600, "Movie"));
        epg.current_event_id = Some(1);

        assert!(view.update_epg(&[epg]));
        assert!(view.has_valid_data());
        assert_eq!(
            view.start_time().secs_since_epoch(),
            Some(1_700_000_000)
        );

        view.cleanup();
        assert_eq!(
            view.max_time().secs_since_epoch(),
            Some(1_700_005_400)
        );

        view.set_epg_time(EpgDateTime::from_secs_since_epoch(1_700_001_000));
        assert_eq!(view.epg_time().secs_since_epoch(), Some(1_700_001_000));

        let signals = view.take_signals();
        assert!(matches!(
            signals.first(),
            Some(EpgViewSignal::ProgramAdded { source_id: 10, pos: 0, .. })
        ));
        assert!(matches!(
            signals.last(),
            Some(EpgViewSignal::RangeChanged { start, max })
            if start.secs_since_epoch() == Some(1_700_000_000)
                && max.secs_since_epoch() == Some(1_700_005_400)
        ));

        view.reset();
        assert!(!view.has_valid_data());
        assert!(!view.start_time().is_valid());
        assert!(!view.max_time().is_valid());
        assert!(view.try_update_epg(&[]).is_err());
    }

    #[test]
    fn slots_and_signals_focus_and_activate() {
        let mut view = EPGView::new();
        let ev = VlcEpgEvent::new(42, 1_700_000_000, 900, "Show");
        let item = EPGItem::from_vlc_event(&ev, 7, true);

        view.focus_item(item.clone());
        view.activate_program(7);

        let signals = view.take_signals();
        assert_eq!(
            signals,
            vec![
                EpgViewSignal::ItemFocused(item),
                EpgViewSignal::ProgramActivated(7),
            ]
        );
    }

    #[test]
    fn scene_draw_background_emits_day_bands_tracks_and_current_line() {
        let mut view = EPGView::new();
        let mut epg = VlcEpg::new(1, 5, "BBC");
        // Start right at UTC midnight (2023-11-14 00:00:00 = 1_699_920_000)
        epg.events.push(VlcEpgEvent::new(1, 1_699_920_000, 100_000, "Marathon"));
        view.update_epg(&[epg]);
        view.cleanup();
        view.set_epg_time(EpgDateTime::from_secs_since_epoch(1_699_923_600));

        let mut scene = EPGGraphicsScene::new();
        scene.set_scene_size(90_000.0, 180.0);
        let rect = EpgRectF::new(0.0, 0.0, 90_000.0, 180.0);

        let ops = scene.draw_background(Some(&view), rect);
        let fill_count = ops
            .iter()
            .filter(|op| matches!(op, EpgSceneDrawOp::FillRect { .. }))
            .count();
        assert_eq!(fill_count, 2);

        // Channel lines at y = 60 and y = 120 (since top=0, bottom=180, step=60)
        assert!(ops.contains(&EpgSceneDrawOp::DrawLine {
            x1: 0.0,
            y1: 60.0,
            x2: 90_000.0,
            y2: 60.0,
            color: EpgColor::new(224, 224, 224),
        }));
        assert!(ops.contains(&EpgSceneDrawOp::DrawLine {
            x1: 0.0,
            y1: 120.0,
            x2: 90_000.0,
            y2: 120.0,
            color: EpgColor::new(224, 224, 224),
        }));

        // Current time marker at x = 3600
        assert!(ops.contains(&EpgSceneDrawOp::DrawLine {
            x1: 3600.0,
            y1: 0.0,
            x2: 3600.0,
            y2: 180.0,
            color: EpgColor::new(255, 192, 192),
        }));
    }
}
