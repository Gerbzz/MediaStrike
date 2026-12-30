//! Pure-Rust port of `modules/gui/qt/dialogs/epg/EPGItem.hpp` (and its inline/core
//! declarations from `videolan/vlc`).
//!
//! Upstream provenance:
//! - `modules/gui/qt/dialogs/epg/EPGItem.hpp` (Copyright © 2009-2010 VideoLAN,
//!   Ludovic Fauvet, GPL-2.0-or-later)
//! - `include/vlc_epg.h` (Copyright © 2007 VLC authors and VideoLAN,
//!   Laurent Aimar, LGPL-2.1-or-later)

#![allow(dead_code)]

use crate::prelude::*;

/// Height in scene coordinates of each EPG program track row (`TRACKS_HEIGHT`).
pub const TRACKS_HEIGHT: f64 = 60.0;

/// Corner radius used when rendering an `EpgItem` rounded rectangle.
pub const EPG_ITEM_CORNER_RADIUS: f64 = 10.0;

/// Minimum inner width required before the parental rating badge is rendered.
pub const EPG_RATING_BADGE_MIN_WIDTH: f64 = 40.0;

/// RGB color for the currently airing EPG item (`QColor(244, 125, 0, 255)`).
pub const EPG_CURRENT_COLOR: EpgColor = EpgColor::rgba(244, 125, 0, 255);

/// RGB color for non-current EPG items (`QColor(201, 217, 242)`).
pub const EPG_DEFAULT_COLOR: EpgColor = EpgColor::rgb(201, 217, 242);

/// RGBA color representation mirroring Qt `QColor` parameters used by `EPGItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EpgColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl EpgColor {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// Pen stroke style mirroring `Qt::PenStyle` variants used by `EPGItem::paint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EpgPenStyle {
    #[default]
    SolidLine,
    DashLine,
}

/// 2D point mirroring `QPointF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EpgPointF {
    pub x: f64,
    pub y: f64,
}

impl EpgPointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EpgRectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl EpgRectF {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    pub fn set_width(&mut self, width: f64) {
        self.width = width;
    }

    pub fn set_height(&mut self, height: f64) {
        self.height = height;
    }

    pub fn adjust(&mut self, dx1: f64, dy1: f64, dx2: f64, dy2: f64) {
        self.x += dx1;
        self.y += dy1;
        self.width += dx2 - dx1;
        self.height += dy2 - dy1;
    }
}

/// Epoch-second date/time mirroring the `QDateTime` semantics used by `EPGItem`.
///
/// A default-constructed `EpgDateTime` is invalid (`is_valid() == false`),
/// matching `QDateTime()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EpgDateTime {
    secs_since_epoch: i64,
    valid: bool,
}

impl EpgDateTime {
    /// Returns an invalid timestamp (`QDateTime()`).
    pub const fn invalid() -> Self {
        Self {
            secs_since_epoch: 0,
            valid: false,
        }
    }

    /// Creates a valid timestamp from Unix epoch seconds (`QDateTime::fromSecsSinceEpoch`).
    pub const fn from_secs_since_epoch(secs: i64) -> Self {
        Self {
            secs_since_epoch: secs,
            valid: true,
        }
    }

    /// Returns whether this timestamp is valid (`QDateTime::isValid`).
    pub const fn is_valid(&self) -> bool {
        self.valid
    }

    /// Returns the Unix epoch seconds.
    pub const fn secs_since_epoch(&self) -> i64 {
        self.secs_since_epoch
    }

    /// Converts a valid timestamp to `VlcTick` (or `VLC_TICK_INVALID` when invalid).
    pub const fn to_vlc_tick(&self) -> VlcTick {
        if self.valid {
            vlc_tick_from_sec(self.secs_since_epoch)
        } else {
            VLC_TICK_INVALID
        }
    }

    /// Returns a new timestamp shifted by `secs` seconds (`QDateTime::addSecs`).
    pub const fn add_secs(&self, secs: i64) -> Self {
        if !self.valid {
            Self::invalid()
        } else {
            Self {
                secs_since_epoch: self.secs_since_epoch.saturating_add(secs),
                valid: true,
            }
        }
    }

    /// Returns the signed duration in seconds from `self` to `other` (`QDateTime::secsTo`).
    pub const fn secs_to(&self, other: &Self) -> i64 {
        if !self.valid || !other.valid {
            0
        } else {
            other.secs_since_epoch.saturating_sub(self.secs_since_epoch)
        }
    }
}

impl PartialOrd for EpgDateTime {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        if self.valid && other.valid {
            self.secs_since_epoch.partial_cmp(&other.secs_since_epoch)
        } else {
            None
        }
    }
}

/// Key/value extended description item from `vlc_epg_event_t::description_items`.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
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

/// Style/interaction input passed to `EpgItem::paint` (`QStyleOptionGraphicsItem`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EpgPaintOption {
    pub mouse_over: bool,
}

/// Computed visual attributes produced by `EpgItem::paint`.
#[derive(Debug, Clone, PartialEq)]
pub struct EpgPaintSpec {
    pub base_color: EpgColor,
    pub pen_color: EpgColor,
    pub pen_style: EpgPenStyle,
    pub rounded_rect: EpgRectF,
    pub corner_radius: f64,
    pub text_rect: EpgRectF,
    pub title: String,
    pub rating_badge: Option<String>,
    pub hours_rect: EpgRectF,
}

/// Side-effect summary emitted by protected Qt event handlers on `EpgItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EpgEventOutcome {
    pub accepted: bool,
    pub scene_update_requested: bool,
    pub item_update_requested: bool,
    pub focus_view_notified: bool,
    pub program_activated: bool,
}

/// Pure-Rust port of `EPGItem` (`modules/gui/qt/dialogs/epg/EPGItem.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct EpgItem {
    program_position: usize,
    view_start_time: EpgDateTime,
    pos: EpgPointF,
    bounding_rect: EpgRectF,

    start: EpgDateTime,
    duration: u32,
    id: u16,
    name: String,
    description: String,
    short_description: String,
    desc_items: Vec<(String, String)>,
    rating: u8,

    tooltip: String,
    selectable: bool,
    focusable: bool,
    accept_hover_events: bool,
    has_focus: bool,
    hovered: bool,
    geometry_change_count: u64,
    update_count: u64,
    activated_count: u64,
    focus_notified_count: u64,
}

impl EpgItem {
    /// Constructs an `EpgItem` from a `VlcEpgEvent`, view start time, and program track index.
    ///
    /// Mirrors `EPGItem::EPGItem(const vlc_epg_event_t *data, EPGView *view, EPGProgram *prog)`.
    pub fn new(
        data: &VlcEpgEvent,
        view_start_time: EpgDateTime,
        program_position: usize,
    ) -> Self {
        let mut item = Self {
            program_position,
            view_start_time,
            pos: EpgPointF::default(),
            bounding_rect: EpgRectF::default(),
            start: EpgDateTime::invalid(),
            duration: 0,
            id: data.id,
            name: String::new(),
            description: String::new(),
            short_description: String::new(),
            desc_items: Vec::new(),
            rating: 0,
            tooltip: String::new(),
            selectable: true,
            focusable: true,
            accept_hover_events: true,
            has_focus: false,
            hovered: false,
            geometry_change_count: 0,
            update_count: 0,
            activated_count: 0,
            focus_notified_count: 0,
        };
        item.set_data(data);
        item.bounding_rect.set_height(TRACKS_HEIGHT);
        item
    }

    /// Returns the item's bounding rectangle (`EPGItem::boundingRect`).
    pub const fn bounding_rect(&self) -> EpgRectF {
        self.bounding_rect
    }

    /// Computes the paint specification for the item (`EPGItem::paint`).
    pub fn paint(&self, option: &EpgPaintOption, is_current: bool) -> EpgPaintSpec {
        let base_color = if is_current {
            EPG_CURRENT_COLOR
        } else {
            EPG_DEFAULT_COLOR
        };
        let pen_color = if option.mouse_over || self.has_focus {
            EpgColor::rgb(0, 0, 0)
        } else {
            EpgColor::rgb(192, 192, 192)
        };
        let pen_style = if option.mouse_over && !self.has_focus {
            EpgPenStyle::DashLine
        } else {
            EpgPenStyle::SolidLine
        };

        let mut rounded_rect = self.bounding_rect;
        rounded_rect.adjust(1.0, 2.0, -1.0, -2.0);

        let mut text_rect = rounded_rect;
        text_rect.adjust(6.0, 6.0, -6.0, -6.0);

        let rating_badge = if self.rating > 0 && text_rect.width > EPG_RATING_BADGE_MIN_WIDTH {
            Some(format!("{}+", self.rating))
        } else {
            None
        };

        let mut hours_rect = text_rect;
        hours_rect.adjust(0.0, 20.0, 0.0, 0.0);

        EpgPaintSpec {
            base_color,
            pen_color,
            pen_style,
            rounded_rect,
            corner_radius: EPG_ITEM_CORNER_RADIUS,
            text_rect,
            title: self.name.clone(),
            rating_badge,
            hours_rect,
        }
    }

    /// Returns the event start timestamp (`EPGItem::start`).
    pub const fn start(&self) -> &EpgDateTime {
        &self.start
    }

    /// Returns the computed event end timestamp (`EPGItem::end`).
    pub const fn end(&self) -> EpgDateTime {
        self.start.add_secs(self.duration as i64)
    }

    /// Returns the event duration in seconds (`EPGItem::duration`).
    pub const fn duration(&self) -> u32 {
        self.duration
    }

    /// Returns the event duration as a `VlcTick`.
    pub const fn duration_ticks(&self) -> VlcTick {
        vlc_tick_from_sec(self.duration as i64)
    }

    /// Returns the unique event ID (`EPGItem::eventID`).
    pub const fn event_id(&self) -> u16 {
        self.id
    }

    /// Returns the event name (`EPGItem::name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the combined description (`EPGItem::description`).
    pub fn description(&self) -> String {
        if self.description.is_empty() {
            return self.short_description.clone();
        }
        if self.short_description.is_empty() {
            return self.description.clone();
        }
        format!("{} - {}", self.description, self.short_description)
    }

    /// Returns the parental rating as `i32` (`EPGItem::rating`).
    pub const fn rating(&self) -> i32 {
        self.rating as i32
    }

    /// Updates the item from a `VlcEpgEvent`, returning `true` if core fields changed (`EPGItem::setData`).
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
            self.tooltip = data.name.clone();
            self.description = data.description.clone();
            self.short_description = data.short_description.clone();
            self.set_duration(data.duration);
            self.set_rating(data.rating);
            self.desc_items.clear();
            self.desc_items.reserve(data.description_items.len());
            for item in &data.description_items {
                self.desc_items
                    .push((item.key.clone(), item.value.clone()));
            }
            self.refresh_pos();
            self.geometry_change_count = self.geometry_change_count.saturating_add(1);
            return true;
        }
        false
    }

    /// Updates duration in seconds and bounding rect width (`EPGItem::setDuration`).
    pub fn set_duration(&mut self, duration: u32) {
        self.duration = duration;
        self.bounding_rect.set_width(duration as f64);
    }

    /// Updates the parental rating (`EPGItem::setRating`).
    pub fn set_rating(&mut self, rating: u8) {
        self.rating = rating;
    }

    /// Updates the view reference time and program track position, then repositions (`EPGItem::updatePos`).
    pub fn update_pos(&mut self, view_start_time: EpgDateTime, program_position: usize) {
        self.view_start_time = view_start_time;
        self.program_position = program_position;
        self.refresh_pos();
    }

    /// Recomputes scene coordinates using the stored view start time and program position.
    pub fn refresh_pos(&mut self) {
        if self.view_start_time.is_valid() {
            let x = self.view_start_time.secs_to(&self.start) as f64;
            let y = (self.program_position as f64) * TRACKS_HEIGHT;
            self.pos = EpgPointF::new(x, y);
        }
    }

    /// Returns `true` if the event ends strictly before `ref_time` (`EPGItem::endsBefore`).
    pub fn ends_before(&self, ref_time: &EpgDateTime) -> bool {
        if !self.start.is_valid() || !ref_time.is_valid() {
            return false;
        }
        self.end() < *ref_time
    }

    /// Returns `true` if the event is playing at `ref_time` (`EPGItem::playsAt`).
    pub fn plays_at(&self, ref_time: &EpgDateTime) -> bool {
        if !self.start.is_valid() || !ref_time.is_valid() {
            return false;
        }
        (self.start <= *ref_time) && !self.ends_before(ref_time)
    }

    /// Returns the list of `(key, value)` description items (`EPGItem::descriptionItems`).
    pub fn description_items(&self) -> &[(String, String)] {
        &self.desc_items
    }

    /// Handles focus-in events (`EPGItem::focusInEvent`).
    pub fn focus_in_event(&mut self) -> EpgEventOutcome {
        self.has_focus = true;
        self.focus_notified_count = self.focus_notified_count.saturating_add(1);
        self.update_count = self.update_count.saturating_add(1);
        EpgEventOutcome {
            accepted: true,
            scene_update_requested: false,
            item_update_requested: true,
            focus_view_notified: true,
            program_activated: false,
        }
    }

    /// Handles double-click events (`EPGItem::mouseDoubleClickEvent`).
    pub fn mouse_double_click_event(&mut self) -> EpgEventOutcome {
        self.activated_count = self.activated_count.saturating_add(1);
        EpgEventOutcome {
            accepted: false,
            scene_update_requested: false,
            item_update_requested: false,
            focus_view_notified: false,
            program_activated: true,
        }
    }

    /// Handles hover-enter events (`EPGItem::hoverEnterEvent`).
    pub fn hover_enter_event(&mut self) -> EpgEventOutcome {
        self.hovered = true;
        EpgEventOutcome {
            accepted: true,
            scene_update_requested: true,
            item_update_requested: false,
            focus_view_notified: false,
            program_activated: false,
        }
    }

    /// Handles hover-leave events (`EPGItem::hoverLeaveEvent`).
    pub fn hover_leave_event(&mut self) -> EpgEventOutcome {
        self.hovered = false;
        EpgEventOutcome {
            accepted: true,
            scene_update_requested: true,
            item_update_requested: false,
            focus_view_notified: false,
            program_activated: false,
        }
    }

    /// Clears focus state (helper for UI focus transitions).
    pub fn focus_out(&mut self) {
        self.has_focus = false;
    }

    pub const fn pos(&self) -> EpgPointF {
        self.pos
    }

    pub fn tooltip(&self) -> &str {
        &self.tooltip
    }

    pub const fn has_focus(&self) -> bool {
        self.has_focus
    }

    pub const fn is_hovered(&self) -> bool {
        self.hovered
    }

    pub const fn is_selectable(&self) -> bool {
        self.selectable
    }

    pub const fn is_focusable(&self) -> bool {
        self.focusable
    }

    pub const fn accepts_hover_events(&self) -> bool {
        self.accept_hover_events
    }

    pub const fn geometry_change_count(&self) -> u64 {
        self.geometry_change_count
    }

    pub const fn activated_count(&self) -> u64 {
        self.activated_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event() -> VlcEpgEvent {
        VlcEpgEvent {
            start: 1_700_000_000,
            duration: 1800,
            id: 42,
            name: "Evening News".to_string(),
            short_description: "Top stories".to_string(),
            description: "Detailed broadcast".to_string(),
            description_items: vec![
                VlcEpgDescriptionItem::new("Genre", "News"),
                VlcEpgDescriptionItem::new("Language", "en"),
            ],
            rating: 12,
        }
    }

    #[test]
    fn constructs_and_computes_geometry_and_pos() {
        let evt = sample_event();
        let view_start = EpgDateTime::from_secs_since_epoch(1_699_999_400);
        let item = EpgItem::new(&evt, view_start, 3);

        assert_eq!(item.event_id(), 42);
        assert_eq!(item.name(), "Evening News");
        assert_eq!(item.tooltip(), "Evening News");
        assert_eq!(item.duration(), 1800);
        assert_eq!(item.duration_ticks(), vlc_tick_from_sec(1800));
        assert_eq!(item.rating(), 12);
        assert_eq!(item.bounding_rect(), EpgRectF::new(0.0, 0.0, 1800.0, TRACKS_HEIGHT));
        assert_eq!(item.pos(), EpgPointF::new(600.0, 180.0));
        assert!(item.is_selectable());
        assert!(item.is_focusable());
        assert!(item.accepts_hover_events());
    }

    #[test]
    fn time_window_queries_and_descriptions_match_upstream() {
        let evt = sample_event();
        let mut item = EpgItem::new(&evt, EpgDateTime::from_secs_since_epoch(1_700_000_000), 0);

        assert_eq!(item.end().secs_since_epoch(), 1_700_001_800);
        assert!(item.plays_at(&EpgDateTime::from_secs_since_epoch(1_700_000_000)));
        assert!(item.plays_at(&EpgDateTime::from_secs_since_epoch(1_700_001_800)));
        assert!(!item.ends_before(&EpgDateTime::from_secs_since_epoch(1_700_001_800)));
        assert!(item.ends_before(&EpgDateTime::from_secs_since_epoch(1_700_001_801)));
        assert!(!item.plays_at(&EpgDateTime::from_secs_since_epoch(1_700_001_801)));
        assert!(!item.plays_at(&EpgDateTime::from_secs_since_epoch(1_699_999_999)));

        assert_eq!(item.description(), "Detailed broadcast - Top stories");
        assert_eq!(
            item.description_items(),
            &[
                ("Genre".to_string(), "News".to_string()),
                ("Language".to_string(), "en".to_string()),
            ]
        );

        let mut short_only = evt.clone();
        short_only.description.clear();
        assert!(item.set_data(&short_only));
        assert_eq!(item.description(), "Top stories");
        assert!(!item.set_data(&short_only));
    }

    #[test]
    fn paint_spec_and_event_handlers_transition_cleanly() {
        let evt = sample_event();
        let mut item = EpgItem::new(&evt, EpgDateTime::invalid(), 1);
        // Invalid view_start_time keeps pos at (0, 0) as in EPGItem::updatePos.
        assert_eq!(item.pos(), EpgPointF::new(0.0, 0.0));

        let hover_spec = item.paint(&EpgPaintOption { mouse_over: true }, true);
        assert_eq!(hover_spec.base_color, EPG_CURRENT_COLOR);
        assert_eq!(hover_spec.pen_color, EpgColor::rgb(0, 0, 0));
        assert_eq!(hover_spec.pen_style, EpgPenStyle::DashLine);
        assert_eq!(hover_spec.rating_badge.as_deref(), Some("12+"));

        let hover_out = item.hover_enter_event();
        assert!(hover_out.accepted && hover_out.scene_update_requested);
        assert!(item.is_hovered());

        let focus_out = item.focus_in_event();
        assert!(focus_out.accepted && focus_out.focus_view_notified && focus_out.item_update_requested);
        assert!(item.has_focus());

        let focused_spec = item.paint(&EpgPaintOption { mouse_over: true }, false);
        assert_eq!(focused_spec.base_color, EPG_DEFAULT_COLOR);
        assert_eq!(focused_spec.pen_style, EpgPenStyle::SolidLine);

        let dbl_out = item.mouse_double_click_event();
        assert!(dbl_out.program_activated);
        assert_eq!(item.activated_count(), 1);
    }
}
