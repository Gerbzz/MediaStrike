//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/EPGView.cpp`.
//!
//! Upstream file: `modules/gui/qt/dialogs/epg/EPGView.cpp` (plus companion
//! declarations in `EPGView.hpp` / `EPGProgram.hpp` / `EPGItem.hpp`).
//! Upstream copyright & license:
//! - Copyright © 2009-2010 VideoLAN (Ludovic Fauvet <etix@l0cal.com>)
//! - Upstream license: GPL-2.0-or-later (`EPGView.cpp`); crate provenance:
//!   LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! This module provides a self-contained, safe pure-Rust implementation of
//! `EPGGraphicsScene` and `EPGView` (along with the minimal `VlcEpg`,
//! `VlcEpgEvent`, `EpgProgram`, and `EpgItem` state they operate on), covering
//! scale transforms, EPG ingestion, item pruning, time-range recalculation,
//! signal emission, and background stripe/grid/current-time rendering.

use std::collections::{BTreeMap, HashMap};

use crate::prelude::{VLC_TICK_INVALID, VlcTick, sec_from_vlc_tick, vlc_tick_from_sec};

/// Track height in scene pixels (`#define TRACKS_HEIGHT 60` in `EPGView.hpp`).
pub const TRACKS_HEIGHT: i32 = 60;

/// Number of seconds in one civil/UTC day (`86_400`).
pub const SECONDS_PER_DAY: i64 = 86_400;

/// Horizontal channel separator line color (`QColor(224, 224, 224)`).
pub const CHANNEL_LINE_COLOR: ColorRgb = ColorRgb {
    r: 224,
    g: 224,
    b: 224,
};

/// Current-time vertical indicator line color (`QColor(255, 192, 192)`).
pub const CURRENT_HOUR_LINE_COLOR: ColorRgb = ColorRgb {
    r: 255,
    g: 192,
    b: 192,
};

/// RGB color tuple matching Qt's 8-bit `QColor(r, g, b)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ColorRgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl ColorRgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// Floating-point rectangle matching `QRectF` (`left`, `top`, `right`, `bottom`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct RectF {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl RectF {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        }
    }

    pub const fn from_coords(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }
}

/// Floating-point 2D line segment matching `QLineF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LineF {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl LineF {
    pub const fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self { x1, y1, x2, y2 }
    }
}

/// 2D affine transform matching `QTransform` used by `EPGView::setScale`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Transform2D {
    pub m11: f64,
    pub m12: f64,
    pub m21: f64,
    pub m22: f64,
    pub dx: f64,
    pub dy: f64,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self::identity()
    }
}

impl Transform2D {
    pub const fn identity() -> Self {
        Self {
            m11: 1.0,
            m12: 0.0,
            m21: 0.0,
            m22: 1.0,
            dx: 0.0,
            dy: 0.0,
        }
    }

    pub const fn from_scale(sx: f64, sy: f64) -> Self {
        Self {
            m11: sx,
            m12: 0.0,
            m21: 0.0,
            m22: sy,
            dx: 0.0,
            dy: 0.0,
        }
    }

    pub fn map_point(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.m11 * x + self.m21 * y + self.dx,
            self.m12 * x + self.m22 * y + self.dy,
        )
    }
}

/// Palette color role used for alternating day stripes in `drawBackground`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BackgroundRole {
    /// `QPalette::Base`
    Base,
    /// `QPalette::AlternateBase`
    AlternateBase,
}

/// Recorded draw operation emitted by `EpgGraphicsScene::draw_background`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DrawCommand {
    /// Fallback to default scene background when `start_time` is invalid.
    DefaultBackground { rect: RectF },
    /// `painter->fillRect(area, palette().color(...))`
    FillRect { rect: RectF, role: BackgroundRole },
    /// `painter->drawLine(QLineF(...))` with pen `color`.
    DrawLine { line: LineF, color: ColorRgb },
}

/// Frame shape matching `QFrame::Shape` initialized in `EPGView::EPGView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FrameStyle {
    NoFrame,
    #[default]
    Box,
}

/// Horizontal alignment flag (`Qt::AlignLeft`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum HorizontalAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Vertical alignment flag (`Qt::AlignTop`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VerticalAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

/// Combined widget alignment matching `Qt::AlignLeft | Qt::AlignTop`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Alignment {
    pub horizontal: HorizontalAlign,
    pub vertical: VerticalAlign,
}

/// Date/time value matching `QDateTime` semantics used by `EPGView`
/// (explicit validity flag + second-resolution epoch timestamp).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EpgDateTime {
    secs: i64,
    valid: bool,
}

impl Ord for EpgDateTime {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self.valid, other.valid) {
            (false, false) => std::cmp::Ordering::Equal,
            (false, true) => std::cmp::Ordering::Less,
            (true, false) => std::cmp::Ordering::Greater,
            (true, true) => self.secs.cmp(&other.secs),
        }
    }
}

impl PartialOrd for EpgDateTime {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl EpgDateTime {
    /// Constructs an invalid `QDateTime()` equivalent.
    pub const fn invalid() -> Self {
        Self {
            secs: 0,
            valid: false,
        }
    }

    /// Constructs a valid timestamp from Unix epoch seconds.
    pub const fn from_secs_since_epoch(secs: i64) -> Self {
        Self { secs, valid: true }
    }

    /// Constructs a timestamp from a `VlcTick` (invalid if `VLC_TICK_INVALID`).
    pub const fn from_vlc_tick(tick: VlcTick) -> Self {
        if tick == VLC_TICK_INVALID {
            Self::invalid()
        } else {
            Self::from_secs_since_epoch(sec_from_vlc_tick(tick))
        }
    }

    /// Converts to a `VlcTick` (or `VLC_TICK_INVALID` when invalid).
    pub const fn to_vlc_tick(&self) -> VlcTick {
        if self.valid {
            vlc_tick_from_sec(self.secs)
        } else {
            VLC_TICK_INVALID
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.valid
    }

    pub const fn secs_since_epoch(&self) -> Option<i64> {
        if self.valid { Some(self.secs) } else { None }
    }

    pub const fn add_secs(&self, secs: i64) -> Self {
        if !self.valid {
            Self::invalid()
        } else {
            Self {
                secs: self.secs.saturating_add(secs),
                valid: true,
            }
        }
    }

    pub const fn add_days(&self, days: i64) -> Self {
        self.add_secs(days.saturating_mul(SECONDS_PER_DAY))
    }

    /// Start of the day (`00:00:00`) containing this timestamp.
    pub const fn start_of_day(&self) -> Self {
        if !self.valid {
            Self::invalid()
        } else {
            let day = self.secs.div_euclid(SECONDS_PER_DAY);
            Self {
                secs: day.saturating_mul(SECONDS_PER_DAY),
                valid: true,
            }
        }
    }

    /// Elapsed seconds from `self` to `other` (`QDateTime::secsTo`).
    pub const fn secs_to(&self, other: &Self) -> i64 {
        if !self.valid || !other.valid {
            0
        } else {
            other.secs.saturating_sub(self.secs)
        }
    }

    /// Elapsed whole days between the dates of `self` and `other` (`QDate::daysTo`).
    pub const fn days_to(&self, other: &Self) -> i64 {
        if !self.valid || !other.valid {
            0
        } else {
            let self_day = self.secs.div_euclid(SECONDS_PER_DAY);
            let other_day = other.secs.div_euclid(SECONDS_PER_DAY);
            other_day.saturating_sub(self_day)
        }
    }
}

/// Key/value metadata pair from `vlc_epg_event_t::description_items`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcEpgDescriptionItem {
    pub key: String,
    pub value: String,
}

/// Pure-Rust representation of `vlc_epg_event_t` (`include/vlc_epg.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcEpgEvent {
    pub start: i64,
    pub duration: u32,
    pub id: u16,
    pub name: String,
    pub short_description: String,
    pub description: String,
    pub description_items: Vec<VlcEpgDescriptionItem>,
    pub rating: u8,
}

/// Pure-Rust representation of `vlc_epg_t` (`include/vlc_epg.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcEpg {
    pub name: String,
    pub id: u32,
    pub source_id: u16,
    pub events: Vec<VlcEpgEvent>,
    pub present: bool,
    /// Index into `events` corresponding to `vlc_epg_t::p_current`.
    pub current_event_index: Option<usize>,
}

/// Pure-Rust counterpart of `EPGItem` managed inside `EpgProgram`.
#[derive(Debug, Clone, PartialEq)]
pub struct EpgItem {
    id: u16,
    start: EpgDateTime,
    duration: u32,
    name: String,
    short_description: String,
    description: String,
    description_items: Vec<(String, String)>,
    rating: u8,
    x: f64,
    y: f64,
    bounding_rect: RectF,
}

impl EpgItem {
    pub fn new(data: &VlcEpgEvent, start_time: &EpgDateTime, program_pos: usize) -> Self {
        let mut item = Self {
            id: data.id,
            start: EpgDateTime::invalid(),
            duration: 0,
            name: String::new(),
            short_description: String::new(),
            description: String::new(),
            description_items: Vec::new(),
            rating: 0,
            x: 0.0,
            y: 0.0,
            bounding_rect: RectF::new(0.0, 0.0, 0.0, TRACKS_HEIGHT as f64),
        };
        item.set_data(data, start_time, program_pos);
        item
    }

    pub fn set_data(
        &mut self,
        data: &VlcEpgEvent,
        start_time: &EpgDateTime,
        program_pos: usize,
    ) -> bool {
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
            self.duration = data.duration;
            self.bounding_rect.right = self.bounding_rect.left + data.duration as f64;
            self.rating = data.rating;
            self.description_items = data
                .description_items
                .iter()
                .map(|pair| (pair.key.clone(), pair.value.clone()))
                .collect();
            self.update_pos(start_time, program_pos);
            true
        } else {
            false
        }
    }

    pub fn update_pos(&mut self, start_time: &EpgDateTime, program_pos: usize) {
        if start_time.is_valid() {
            self.x = start_time.secs_to(&self.start) as f64;
            self.y = (program_pos as i64 * TRACKS_HEIGHT as i64) as f64;
        }
    }

    pub const fn start(&self) -> &EpgDateTime {
        &self.start
    }

    pub const fn end(&self) -> EpgDateTime {
        self.start.add_secs(self.duration as i64)
    }

    pub const fn duration(&self) -> u32 {
        self.duration
    }

    pub const fn event_id(&self) -> u16 {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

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

    pub const fn rating(&self) -> u8 {
        self.rating
    }

    pub fn description_items(&self) -> &[(String, String)] {
        &self.description_items
    }

    pub const fn pos(&self) -> (f64, f64) {
        (self.x, self.y)
    }

    pub const fn bounding_rect(&self) -> RectF {
        self.bounding_rect
    }

    pub fn ends_before(&self, reference: &EpgDateTime) -> bool {
        self.start.add_secs(self.duration as i64) < *reference
    }

    pub fn plays_at(&self, reference: &EpgDateTime) -> bool {
        self.start <= *reference && !self.ends_before(reference)
    }
}

/// Pure-Rust counterpart of `EPGProgram` stored in `EPGView::programs`.
#[derive(Debug, Clone, PartialEq)]
pub struct EpgProgram {
    name: String,
    id: u32,
    source_id: u16,
    pos: usize,
    current_event_id: Option<u16>,
    events_by_id: HashMap<u16, EpgItem>,
    events_by_time: BTreeMap<EpgDateTime, u16>,
}

impl EpgProgram {
    pub fn new(epg: &VlcEpg) -> Self {
        Self {
            name: epg.name.clone(),
            id: epg.id,
            source_id: epg.source_id,
            pos: 0,
            current_event_id: None,
            events_by_id: HashMap::new(),
            events_by_time: BTreeMap::new(),
        }
    }

    pub const fn position(&self) -> usize {
        self.pos
    }

    pub fn set_position(&mut self, pos: usize) {
        self.pos = pos;
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn id(&self) -> u32 {
        self.id
    }

    pub const fn source_id(&self) -> u16 {
        self.source_id
    }

    pub fn current(&self) -> Option<&EpgItem> {
        self.current_event_id
            .and_then(|event_id| self.events_by_id.get(&event_id))
    }

    pub fn events_by_id(&self) -> &HashMap<u16, EpgItem> {
        &self.events_by_id
    }

    pub fn events_by_time(&self) -> &BTreeMap<EpgDateTime, u16> {
        &self.events_by_time
    }

    pub fn last_event(&self) -> Option<&EpgItem> {
        self.events_by_time
            .values()
            .next_back()
            .and_then(|event_id| self.events_by_id.get(event_id))
    }

    /// Removes expired events ending strictly before `date`, stopping at the first active item.
    pub fn prune_events(&mut self, date: &EpgDateTime) -> usize {
        let mut expired_keys = Vec::new();
        for (start_time, &event_id) in &self.events_by_time {
            if let Some(item) = self.events_by_id.get(&event_id) {
                if item.ends_before(date) {
                    expired_keys.push((*start_time, event_id));
                } else {
                    break;
                }
            } else {
                expired_keys.push((*start_time, event_id));
            }
        }

        let removed = expired_keys.len();
        for (start_time, event_id) in expired_keys {
            self.events_by_time.remove(&start_time);
            self.events_by_id.remove(&event_id);
            if self.current_event_id == Some(event_id) {
                self.current_event_id = None;
            }
        }
        removed
    }

    /// Updates or inserts events from `epg` and updates `min_date`.
    /// Returns the newly inserted event IDs that requested default focus when
    /// the parent view does not currently hold focus.
    pub fn update_events(
        &mut self,
        events: &[VlcEpgEvent],
        current_index: Option<usize>,
        min_date: &mut EpgDateTime,
        start_time: &EpgDateTime,
        view_has_focus: bool,
    ) -> Vec<u16> {
        let mut focus_requests = Vec::new();

        for (idx, event) in events.iter().enumerate() {
            let event_start = EpgDateTime::from_secs_since_epoch(event.start);
            if !min_date.is_valid() || event_start < *min_date {
                *min_date = event_start;
            }

            let mut matched_event_id: Option<u16> = None;
            if let Some(existing) = self.events_by_id.get_mut(&event.id) {
                let old_start = *existing.start();
                if event_start != old_start {
                    self.events_by_time.remove(&old_start);
                    self.events_by_time.insert(event_start, event.id);
                }
                existing.set_data(event, start_time, self.pos);
                matched_event_id = Some(event.id);
            } else if !self.events_by_time.contains_key(&event_start) {
                let item = EpgItem::new(event, start_time, self.pos);
                self.events_by_id.insert(event.id, item);
                self.events_by_time.insert(event_start, event.id);
                matched_event_id = Some(event.id);

                if !view_has_focus {
                    focus_requests.push(event.id);
                }
            }

            if current_index == Some(idx) {
                self.current_event_id = matched_event_id;
            }
        }

        focus_requests
    }

    pub fn update_event_pos(&mut self, start_time: &EpgDateTime) {
        for item in self.events_by_id.values_mut() {
            item.update_pos(start_time, self.pos);
        }
    }
}

/// Graphics scene counterpart of `EPGGraphicsScene` (`EPGView.cpp:33-76`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EpgGraphicsScene {
    width: f64,
    height: f64,
}

impl EpgGraphicsScene {
    pub const fn new() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
        }
    }

    pub const fn width(&self) -> f64 {
        self.width
    }

    pub const fn height(&self) -> f64 {
        self.height
    }

    pub fn set_scene_rect(&mut self, width: f64, height: f64) {
        self.width = width.max(0.0);
        self.height = height.max(0.0);
    }

    /// Recomputes scene dimensions from current `EpgView` range and program count.
    pub fn sync_from_view(&mut self, start_time: &EpgDateTime, max_time: &EpgDateTime, program_count: usize) {
        self.width = if start_time.is_valid() && max_time.is_valid() {
            start_time.secs_to(max_time).max(0) as f64
        } else {
            0.0
        };
        self.height = (program_count as i64 * TRACKS_HEIGHT as i64) as f64;
    }

    /// Ports `EPGGraphicsScene::drawBackground(QPainter *painter, const QRectF &rect)`.
    pub fn draw_background(&self, view: &EpgView, rect: RectF) -> Vec<DrawCommand> {
        let mut commands = Vec::new();

        if !view.start_time().is_valid() {
            commands.push(DrawCommand::DefaultBackground { rect });
            return commands;
        }

        // Day change alternating stripes
        let rect_start_time = view.start_time().add_secs(rect.left as i64);
        let mut next_day_limit = rect_start_time.start_of_day();

        let mut area = rect;
        while area.left < self.width {
            let advanced = next_day_limit.add_days(1);
            if advanced == next_day_limit {
                break;
            }
            next_day_limit = advanced;
            area.right = view.start_time().secs_to(&next_day_limit) as f64;

            let role = if view.start_time().days_to(&next_day_limit) % 2 != 0 {
                BackgroundRole::Base
            } else {
                BackgroundRole::AlternateBase
            };
            commands.push(DrawCommand::FillRect { rect: area, role });

            let next_left = area.right + 1.0;
            if next_left <= area.left {
                break;
            }
            area.left = next_left;
        }

        // Channel horizontal lines
        let mut y = (rect.top as i64).saturating_add(TRACKS_HEIGHT as i64);
        while (y as f64) < rect.bottom {
            commands.push(DrawCommand::DrawLine {
                line: LineF::new(rect.left, y as f64, rect.right, y as f64),
                color: CHANNEL_LINE_COLOR,
            });
            y = y.saturating_add(TRACKS_HEIGHT as i64);
        }

        // Current hour vertical line
        let epg_time = view.epg_time();
        if epg_time.is_valid() {
            let x = view.start_time().secs_to(&epg_time) as f64;
            commands.push(DrawCommand::DrawLine {
                line: LineF::new(x, rect.top, x, rect.bottom),
                color: CURRENT_HOUR_LINE_COLOR,
            });
        }

        commands
    }
}

/// Signals emitted by `EPGView` (`EPGView.hpp:68-72`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum EpgViewSignal {
    RangeChanged {
        start: EpgDateTime,
        max: EpgDateTime,
    },
    ItemFocused {
        source_id: u16,
        event_id: u16,
    },
    ProgramAdded {
        source_id: u16,
        position: usize,
    },
    ProgramActivated {
        id: i32,
    },
}

/// Pure-Rust port of `EPGView` (`modules/gui/qt/dialogs/epg/EPGView.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct EpgView {
    contents_margins: (i32, i32, i32, i32),
    frame_style: FrameStyle,
    alignment: Alignment,
    epg_time: EpgDateTime,
    start_time: EpgDateTime,
    max_time: EpgDateTime,
    updt_min_time: EpgDateTime,
    scale_factor: f64,
    transform: Transform2D,
    has_focus: bool,
    focused_item: Option<(u16, u16)>,
    programs: HashMap<u16, EpgProgram>,
    scene: EpgGraphicsScene,
    signals: Vec<EpgViewSignal>,
}

impl Default for EpgView {
    fn default() -> Self {
        Self::new()
    }
}

impl EpgView {
    /// Ports `EPGView::EPGView(QWidget *parent)`.
    pub fn new() -> Self {
        let start_time = EpgDateTime::invalid();
        Self {
            contents_margins: (0, 0, 0, 0),
            frame_style: FrameStyle::Box,
            alignment: Alignment {
                horizontal: HorizontalAlign::Left,
                vertical: VerticalAlign::Top,
            },
            epg_time: EpgDateTime::invalid(),
            start_time,
            max_time: start_time,
            updt_min_time: EpgDateTime::invalid(),
            scale_factor: 1.0,
            transform: Transform2D::identity(),
            has_focus: false,
            focused_item: None,
            programs: HashMap::new(),
            scene: EpgGraphicsScene::new(),
            signals: Vec::new(),
        }
    }

    pub const fn contents_margins(&self) -> (i32, i32, i32, i32) {
        self.contents_margins
    }

    pub const fn frame_style(&self) -> FrameStyle {
        self.frame_style
    }

    pub const fn alignment(&self) -> Alignment {
        self.alignment
    }

    /// Ports `EPGView::setScale(double scaleFactor)`.
    pub fn set_scale(&mut self, scale_factor: f64) {
        self.scale_factor = scale_factor;
        self.transform = Transform2D::from_scale(scale_factor, 1.0);
    }

    pub const fn scale_factor(&self) -> f64 {
        self.scale_factor
    }

    pub const fn transform(&self) -> Transform2D {
        self.transform
    }

    /// Ports `EPGView::startTime() const`.
    pub const fn start_time(&self) -> &EpgDateTime {
        &self.start_time
    }

    pub const fn max_time(&self) -> &EpgDateTime {
        &self.max_time
    }

    /// Ports `EPGView::epgTime() const`.
    pub const fn epg_time(&self) -> EpgDateTime {
        if self.start_time.is_valid() && self.max_time.is_valid() {
            self.epg_time
        } else {
            EpgDateTime::invalid()
        }
    }

    /// Ports `EPGView::setEpgTime(const QDateTime &time)`.
    pub fn set_epg_time(&mut self, time: EpgDateTime) {
        self.epg_time = time;
    }

    /// Ports `EPGView::hasValidData() const`.
    pub fn has_valid_data(&self) -> bool {
        !self.programs.is_empty()
    }

    pub fn set_has_focus(&mut self, focused: bool) {
        self.has_focus = focused;
    }

    pub const fn has_focus(&self) -> bool {
        self.has_focus
    }

    pub const fn focused_item(&self) -> Option<(u16, u16)> {
        self.focused_item
    }

    pub fn programs(&self) -> &HashMap<u16, EpgProgram> {
        &self.programs
    }

    pub fn scene(&self) -> &EpgGraphicsScene {
        &self.scene
    }

    pub fn scene_mut(&mut self) -> &mut EpgGraphicsScene {
        &mut self.scene
    }

    pub fn signals(&self) -> &[EpgViewSignal] {
        &self.signals
    }

    pub fn take_signals(&mut self) -> Vec<EpgViewSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Ports `EPGView::updateEPG(const vlc_epg_t * const *pp_epg, size_t i_epg)`.
    pub fn update_epg(&mut self, epgs: &[VlcEpg]) -> bool {
        self.updt_min_time = EpgDateTime::invalid();

        for epg in epgs {
            if !self.programs.contains_key(&epg.source_id) {
                let mut program = EpgProgram::new(epg);
                let position = self.programs.len();
                program.set_position(position);
                self.programs.insert(epg.source_id, program);
                self.signals.push(EpgViewSignal::ProgramAdded {
                    source_id: epg.source_id,
                    position,
                });
            }

            let mut focus_requests = Vec::new();
            if let Some(program) = self.programs.get_mut(&epg.source_id) {
                focus_requests = program.update_events(
                    &epg.events,
                    epg.current_event_index,
                    &mut self.updt_min_time,
                    &self.start_time,
                    self.has_focus,
                );
            }

            for event_id in focus_requests {
                self.focus_item(epg.source_id, event_id);
            }
        }

        if !self.start_time.is_valid() {
            self.start_time = self.updt_min_time;
        }

        true
    }

    /// Ports `EPGView::reset()`.
    pub fn reset(&mut self) {
        self.programs.clear();
        self.start_time = EpgDateTime::invalid();
        self.max_time = EpgDateTime::invalid();
        self.focused_item = None;
        self.scene.set_scene_rect(0.0, 0.0);
    }

    /// Ports `EPGView::walkItems(bool b_cleanup)`.
    pub fn walk_items(&mut self, cleanup: bool) {
        self.updt_min_time = self.start_time;
        let mut max_time = EpgDateTime::invalid();
        let mut range_changed = false;

        for program in self.programs.values_mut() {
            // Remove expired items and clear their current flag if expired.
            if cleanup && self.updt_min_time.is_valid() {
                program.prune_events(&self.updt_min_time);
            }

            if let Some(last) = program.last_event() {
                let last_end = last.start().add_secs(last.duration() as i64);
                if !max_time.is_valid() || last_end > max_time {
                    max_time = last_end;
                }
            }
        }

        if self.start_time.is_valid() && self.start_time != self.updt_min_time {
            range_changed = self.updt_min_time.is_valid();
        }

        if max_time.is_valid() && self.max_time != max_time {
            range_changed |= self.updt_min_time.is_valid();
        }

        self.start_time = self.updt_min_time;
        self.max_time = max_time;

        if range_changed {
            let start = self.start_time;
            for program in self.programs.values_mut() {
                program.update_event_pos(&start);
            }
            self.scene
                .sync_from_view(&self.start_time, &self.max_time, self.programs.len());
            self.signals.push(EpgViewSignal::RangeChanged {
                start: self.start_time,
                max: self.max_time,
            });
        }
    }

    /// Ports `EPGView::cleanup()`.
    pub fn cleanup(&mut self) {
        self.walk_items(true);
    }

    /// Ports `EPGView::focusItem(EPGItem *epgItem)`.
    pub fn focus_item(&mut self, source_id: u16, event_id: u16) {
        self.focused_item = Some((source_id, event_id));
        self.signals.push(EpgViewSignal::ItemFocused {
            source_id,
            event_id,
        });
    }

    /// Ports `EPGView::activateProgram(int id)`.
    pub fn activate_program(&mut self, id: i32) {
        self.signals.push(EpgViewSignal::ProgramActivated { id });
    }

    /// Convenience wrapper calling `self.scene.draw_background(self, rect)`.
    pub fn draw_background(&self, rect: RectF) -> Vec<DrawCommand> {
        self.scene.draw_background(self, rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_epg(source_id: u16, base_ts: i64) -> VlcEpg {
        VlcEpg {
            name: format!("Channel {source_id}"),
            id: u32::from(source_id),
            source_id,
            events: vec![
                VlcEpgEvent {
                    start: base_ts,
                    duration: 1800,
                    id: 1,
                    name: "Morning News".into(),
                    short_description: "Headlines".into(),
                    description: "Live news".into(),
                    description_items: vec![],
                    rating: 0,
                },
                VlcEpgEvent {
                    start: base_ts + 1800,
                    duration: 3600,
                    id: 2,
                    name: "Documentary".into(),
                    short_description: String::new(),
                    description: String::new(),
                    description_items: vec![],
                    rating: 12,
                },
            ],
            present: true,
            current_event_index: Some(0),
        }
    }

    #[test]
    fn initial_state_and_scale_transform() {
        let mut view = EpgView::new();
        assert_eq!(view.contents_margins(), (0, 0, 0, 0));
        assert_eq!(view.frame_style(), FrameStyle::Box);
        assert_eq!(
            view.alignment(),
            Alignment {
                horizontal: HorizontalAlign::Left,
                vertical: VerticalAlign::Top,
            }
        );
        assert!(!view.start_time().is_valid());
        assert!(!view.epg_time().is_valid());
        assert!(!view.has_valid_data());
        assert_eq!(view.scale_factor(), 1.0);

        view.set_scale(0.25);
        assert_eq!(view.scale_factor(), 0.25);
        assert_eq!(view.transform(), Transform2D::from_scale(0.25, 1.0));
        assert_eq!(view.transform().map_point(100.0, 60.0), (25.0, 60.0));
    }

    #[test]
    fn update_epg_walk_items_and_epg_time_gating() {
        let mut view = EpgView::new();
        let base_ts = 1_700_000_000; // 2023-11-14T22:13:20Z
        let epg1 = sample_epg(101, base_ts);
        let epg2 = sample_epg(102, base_ts + 600);

        view.set_epg_time(EpgDateTime::from_secs_since_epoch(base_ts + 900));
        // Before walk_items sets max_time, epg_time() returns invalid.
        assert!(view.update_epg(&[epg1, epg2]));
        assert!(view.has_valid_data());
        assert_eq!(
            view.start_time().secs_since_epoch(),
            Some(base_ts)
        );
        assert!(!view.epg_time().is_valid());

        view.walk_items(false);
        assert_eq!(
            view.max_time().secs_since_epoch(),
            Some(base_ts + 600 + 1800 + 3600)
        );
        assert_eq!(
            view.epg_time().secs_since_epoch(),
            Some(base_ts + 900)
        );

        let signals = view.take_signals();
        assert!(signals.contains(&EpgViewSignal::ProgramAdded {
            source_id: 101,
            position: 0,
        }));
        assert!(signals.contains(&EpgViewSignal::ProgramAdded {
            source_id: 102,
            position: 1,
        }));
        assert!(signals.contains(&EpgViewSignal::RangeChanged {
            start: EpgDateTime::from_secs_since_epoch(base_ts),
            max: EpgDateTime::from_secs_since_epoch(base_ts + 6000),
        }));
    }

    #[test]
    fn cleanup_prunes_expired_events_and_reset_clears_state() {
        let mut view = EpgView::new();
        let base_ts = 1_700_000_000;
        let mut epg = sample_epg(10, base_ts);
        // Add an already-expired event ending at base_ts - 100 (strictly before start_time).
        epg.events.insert(
            0,
            VlcEpgEvent {
                start: base_ts - 500,
                duration: 400,
                id: 99,
                name: "Expired Show".into(),
                short_description: String::new(),
                description: String::new(),
                description_items: vec![],
                rating: 0,
            },
        );
        epg.current_event_index = Some(1);

        view.update_epg(&[epg]);
        // Override start_time forward to simulate time advancing past event 99.
        view.reset();
        assert!(!view.has_valid_data());
        assert!(!view.start_time().is_valid());

        let epg_fresh = sample_epg(10, base_ts);
        view.update_epg(&[epg_fresh]);
        // Manually insert an earlier expired event into the program and advance start_time.
        let mut expired = sample_epg(10, base_ts - 2000);
        expired.events[0].id = 50;
        expired.events[0].duration = 100;
        expired.events.truncate(1);
        view.update_epg(&[expired]);
        assert_eq!(view.programs()[&10].events_by_id().len(), 3);

        view.cleanup();
        assert_eq!(view.programs()[&10].events_by_id().len(), 2);
        assert!(!view.programs()[&10].events_by_id().contains_key(&50));
    }

    #[test]
    fn draw_background_emits_day_stripes_channel_lines_and_current_hour() {
        let mut view = EpgView::new();
        // Invalid start_time -> DefaultBackground fallback.
        let fallback = view.draw_background(RectF::new(0.0, 0.0, 100.0, 120.0));
        assert_eq!(
            fallback,
            vec![DrawCommand::DefaultBackground {
                rect: RectF::new(0.0, 0.0, 100.0, 120.0)
            }]
        );

        // Start right at midnight UTC and span 2 days.
        let day0 = 1_700_006_400; // exact multiple of 86_400
        let mut epg = sample_epg(1, day0);
        epg.events[1].start = day0 + SECONDS_PER_DAY;
        epg.events[1].duration = 3600;
        view.update_epg(&[epg]);
        view.set_epg_time(EpgDateTime::from_secs_since_epoch(day0 + 3600));
        view.walk_items(false);

        let cmds = view.draw_background(RectF::from_coords(0.0, 0.0, 90_000.0, 150.0));
        let fills: Vec<_> = cmds
            .iter()
            .filter_map(|c| match c {
                DrawCommand::FillRect { role, .. } => Some(*role),
                _ => None,
            })
            .collect();
        assert_eq!(fills, vec![BackgroundRole::Base, BackgroundRole::AlternateBase]);

        let channel_lines: Vec<_> = cmds
            .iter()
            .filter(|c| matches!(c, DrawCommand::DrawLine { color, .. } if *color == CHANNEL_LINE_COLOR))
            .collect();
        // TRACKS_HEIGHT = 60, rect.top = 0, rect.bottom = 150 -> y = 60, 120
        assert_eq!(channel_lines.len(), 2);

        let current_line = cmds.iter().find(|c| {
            matches!(c, DrawCommand::DrawLine { color, .. } if *color == CURRENT_HOUR_LINE_COLOR)
        });
        assert_eq!(
            current_line,
            Some(&DrawCommand::DrawLine {
                line: LineF::new(3600.0, 0.0, 3600.0, 150.0),
                color: CURRENT_HOUR_LINE_COLOR,
            })
        );
    }

    #[test]
    fn focus_and_activate_emit_signals_and_vlc_tick_roundtrip() {
        let mut view = EpgView::new();
        view.focus_item(7, 42);
        view.activate_program(7);
        assert_eq!(view.focused_item(), Some((7, 42)));
        assert_eq!(
            view.take_signals(),
            vec![
                EpgViewSignal::ItemFocused {
                    source_id: 7,
                    event_id: 42,
                },
                EpgViewSignal::ProgramActivated { id: 7 },
            ]
        );

        let dt = EpgDateTime::from_secs_since_epoch(1_700_000_000);
        let tick = dt.to_vlc_tick();
        assert_eq!(EpgDateTime::from_vlc_tick(tick), dt);
        assert!(!EpgDateTime::from_vlc_tick(VLC_TICK_INVALID).is_valid());
    }
}
