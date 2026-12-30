//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/EPGItem.cpp`
//! (and its interface in `modules/gui/qt/dialogs/epg/EPGItem.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/epg/EPGItem.cpp`
//! - Copyright © 2009-2010 VideoLAN (Ludovic Fauvet <etix@l0cal.com>)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (compatible with upstream VideoLAN headers)

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Track height in scene coordinates (`TRACKS_HEIGHT` in `EPGView.hpp`).
pub const TRACKS_HEIGHT: f64 = 60.0;

/// Gradient base color for the currently playing program event.
pub const CURRENT_EVENT_COLOR: Color = Color::rgba(244, 125, 0, 255);

/// Gradient base color for non-current EPG events.
pub const DEFAULT_EVENT_COLOR: Color = Color::rgba(201, 217, 242, 255);

/// Border color when hovered or focused.
pub const ACTIVE_BORDER_COLOR: Color = Color::rgba(0, 0, 0, 255);

/// Default border color when neither hovered nor focused.
pub const INACTIVE_BORDER_COLOR: Color = Color::rgba(192, 192, 192, 255);

/// Rounded rectangle corner radius used in `EPGItem::paint`.
pub const ITEM_CORNER_RADIUS: f64 = 10.0;

/// Minimum mapped width required to render the parental rating badge.
pub const RATING_MIN_WIDTH: f64 = 40.0;

/// `QGraphicsItem` flags subset used by `EPGItem`.
pub const ITEM_IS_SELECTABLE: u32 = 0x01;
pub const ITEM_IS_FOCUSABLE: u32 = 0x02;

/// `QStyle::State` flags subset used by `EPGItem::paint`.
pub const STATE_NONE: u32 = 0x00;
pub const STATE_MOUSE_OVER: u32 = 0x01;

/// Key/value pair inside `vlc_epg_event_t::description_items`.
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

/// Safe pure-Rust mirror of `vlc_epg_event_t` (`include/vlc_epg.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgEvent {
    /// Start time as Unix epoch seconds (`i_start`).
    pub i_start: i64,
    /// Duration of the event in seconds (`i_duration`).
    pub i_duration: u32,
    /// Unique event ID within the event set (`i_id`).
    pub i_id: u16,
    /// Event title (`psz_name`).
    pub psz_name: Option<String>,
    /// Short event description (`psz_short_description`).
    pub psz_short_description: Option<String>,
    /// Extended event description (`psz_description`).
    pub psz_description: Option<String>,
    /// Description items in transmission order (`description_items`).
    pub description_items: Vec<VlcEpgDescriptionItem>,
    /// Parental control rating, `0` when undefined (`i_rating`).
    pub i_rating: u8,
}

/// 2D point mirroring `QPointF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

impl PointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectF {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn from_points(top_left: PointF, bottom_right: PointF) -> Self {
        Self {
            x: top_left.x,
            y: top_left.y,
            width: bottom_right.x - top_left.x,
            height: bottom_right.y - top_left.y,
        }
    }

    pub const fn top_left(self) -> PointF {
        PointF::new(self.x, self.y)
    }

    pub fn bottom_left(self) -> PointF {
        PointF::new(self.x, self.y + self.height)
    }

    pub fn bottom_right(self) -> PointF {
        PointF::new(self.x + self.width, self.y + self.height)
    }

    pub fn set_width(&mut self, width: f64) {
        self.width = width;
    }

    pub fn set_height(&mut self, height: f64) {
        self.height = height;
    }

    /// Mirrors `QRectF::adjust(dx1, dy1, dx2, dy2)`.
    pub fn adjust(&mut self, dx1: f64, dy1: f64, dx2: f64, dy2: f64) {
        self.x += dx1;
        self.y += dy1;
        self.width = self.width - dx1 + dx2;
        self.height = self.height - dy1 + dy2;
    }

    pub fn adjusted(mut self, dx1: f64, dy1: f64, dx2: f64, dy2: f64) -> Self {
        self.adjust(dx1, dy1, dx2, dy2);
        self
    }
}

/// RGBA color mirroring `QColor`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn black() -> Self {
        Self::rgb(0, 0, 0)
    }

    pub const fn white() -> Self {
        Self::rgb(255, 255, 255)
    }

    /// Mirrors `QColor::lighter(factor)` (e.g. `factor = 120` increases brightness by 20%).
    pub fn lighter(self, factor: i32) -> Self {
        if factor <= 0 {
            return self;
        }
        let scale = factor as f64 / 100.0;
        let scale_chan = |c: u8| -> u8 { ((c as f64) * scale).round().clamp(0.0, 255.0) as u8 };
        Self {
            r: scale_chan(self.r),
            g: scale_chan(self.g),
            b: scale_chan(self.b),
            a: self.a,
        }
    }
}

/// Line style mirroring `Qt::PenStyle` (`SolidLine`, `DashLine`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum PenStyle {
    #[default]
    SolidLine,
    DashLine,
}

/// Pen state mirroring `QPen`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct Pen {
    pub color: Color,
    pub style: PenStyle,
}

/// Linear gradient mirroring `QLinearGradient`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LinearGradient {
    pub start: PointF,
    pub stop: PointF,
    pub color_at_0: Color,
    pub color_at_1: Color,
}

/// Epoch-second timestamp mirroring the subset of `QDateTime` used by `EPGItem`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct EpgDateTime {
    epoch_secs: Option<i64>,
}

impl EpgDateTime {
    /// Constructs an invalid `EpgDateTime` (matching default `QDateTime()`).
    pub const fn invalid() -> Self {
        Self { epoch_secs: None }
    }

    /// Constructs a valid `EpgDateTime` from Unix epoch seconds
    /// (`QDateTime::fromSecsSinceEpoch`).
    pub const fn from_secs_since_epoch(secs: i64) -> Self {
        Self {
            epoch_secs: Some(secs),
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.epoch_secs.is_some()
    }

    pub const fn to_secs_since_epoch(&self) -> Option<i64> {
        self.epoch_secs
    }

    /// Converts to `VlcTick` (`vlc_tick_from_sec`).
    pub const fn to_vlc_tick(&self) -> VlcTick {
        match self.epoch_secs {
            Some(sec) => vlc_tick_from_sec(sec),
            None => VLC_TICK_INVALID,
        }
    }

    /// Mirrors `QDateTime::addSecs(s)`.
    pub const fn add_secs(&self, secs: i64) -> Self {
        match self.epoch_secs {
            Some(base) => Self {
                epoch_secs: Some(base.saturating_add(secs)),
            },
            None => Self::invalid(),
        }
    }

    /// Mirrors `QDateTime::secsTo(other)`.
    pub const fn secs_to(&self, other: &Self) -> i64 {
        match (self.epoch_secs, other.epoch_secs) {
            (Some(a), Some(b)) => b.saturating_sub(a),
            _ => 0,
        }
    }

    /// Formats the time-of-day as `"hh:mm"` (24-hour clock in UTC).
    pub fn format_hh_mm(&self) -> String {
        match self.epoch_secs {
            Some(secs) => {
                let day_secs = secs.rem_euclid(86_400);
                let hours = day_secs / 3_600;
                let minutes = (day_secs % 3_600) / 60;
                format!("{hours:02}:{minutes:02}")
            }
            None => String::new(),
        }
    }
}

impl fmt::Display for EpgDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.epoch_secs {
            Some(_) => write!(f, "{}", self.format_hh_mm()),
            None => write!(f, "<invalid>"),
        }
    }
}

/// 2D affine viewport transform subset (`scale` and `translate`) mirroring `QTransform`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ViewportTransform {
    pub scale_x: f64,
    pub scale_y: f64,
    pub translate_x: f64,
    pub translate_y: f64,
}

impl Default for ViewportTransform {
    fn default() -> Self {
        Self {
            scale_x: 1.0,
            scale_y: 1.0,
            translate_x: 0.0,
            translate_y: 0.0,
        }
    }
}

impl ViewportTransform {
    pub fn map_rect(&self, item_pos: PointF, rect: RectF) -> RectF {
        RectF {
            x: (item_pos.x + rect.x) * self.scale_x + self.translate_x,
            y: (item_pos.y + rect.y) * self.scale_y + self.translate_y,
            width: rect.width * self.scale_x,
            height: rect.height * self.scale_y,
        }
    }
}

/// Minimal `EPGView` state required by `EPGItem`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EpgViewState {
    pub start_time: EpgDateTime,
    pub viewport_transform: ViewportTransform,
    pub focused_item_id: Option<u16>,
    pub scene_needs_update: bool,
}

impl EpgViewState {
    pub fn start_time(&self) -> &EpgDateTime {
        &self.start_time
    }

    pub fn viewport_transform(&self) -> ViewportTransform {
        self.viewport_transform
    }

    pub fn focus_item(&mut self, event_id: u16) {
        self.focused_item_id = Some(event_id);
    }
}

/// Minimal `EPGProgram` state required by `EPGItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EpgProgramState {
    pub position: i32,
    pub current_event_id: Option<u16>,
    pub activated_count: u32,
}

impl EpgProgramState {
    pub fn get_position(&self) -> i32 {
        self.position
    }

    pub fn is_current(&self, item: &EpgItem) -> bool {
        self.current_event_id == Some(item.event_id())
    }

    pub fn activate(&mut self) {
        self.activated_count = self.activated_count.saturating_add(1);
    }
}

/// Output of `EpgItem::paint` capturing all drawing primitives in view coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct EpgPaintPlan {
    pub mapped_rect: RectF,
    pub gradient: LinearGradient,
    pub pen: Pen,
    pub rounded_rect: RectF,
    pub corner_radius_x: f64,
    pub corner_radius_y: f64,
    pub title_rect: RectF,
    pub title_text: String,
    pub rating_badge_rect: Option<RectF>,
    pub rating_badge_text: Option<String>,
    pub hours_rect: RectF,
    pub hours_text: String,
    pub hours_font_pixel_size: i32,
    pub hours_font_italic: bool,
}

/// Pure-Rust port of `EPGItem` (`modules/gui/qt/dialogs/epg/EPGItem.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct EpgItem {
    m_bounding_rect: RectF,
    m_pos: PointF,
    m_start: EpgDateTime,
    m_duration: u32,
    m_id: u16,
    m_name: String,
    m_tooltip: String,
    m_description: String,
    m_short_description: String,
    m_desc_items: Vec<(String, String)>,
    m_rating: u8,
    m_flags: u32,
    m_accept_hover_events: bool,
    m_has_focus: bool,
    m_geometry_change_count: u32,
    m_update_count: u32,
}

impl EpgItem {
    /// Mirrors `EPGItem::EPGItem( const vlc_epg_event_t *data, EPGView *view, EPGProgram *prog )`.
    pub fn new(data: &VlcEpgEvent, view: &EpgViewState, program: &EpgProgramState) -> Self {
        let mut item = Self {
            m_bounding_rect: RectF::new(0.0, 0.0, 0.0, TRACKS_HEIGHT),
            m_pos: PointF::default(),
            m_start: EpgDateTime::invalid(),
            m_duration: 0,
            m_id: data.i_id,
            m_name: String::new(),
            m_tooltip: String::new(),
            m_description: String::new(),
            m_short_description: String::new(),
            m_desc_items: Vec::new(),
            m_rating: 0,
            m_flags: ITEM_IS_SELECTABLE | ITEM_IS_FOCUSABLE,
            m_accept_hover_events: true,
            m_has_focus: false,
            m_geometry_change_count: 0,
            m_update_count: 0,
        };
        item.set_data(data, Some(view), Some(program));
        item.m_bounding_rect.set_height(TRACKS_HEIGHT);
        item
    }

    /// Mirrors `EPGItem::boundingRect() const`.
    pub fn bounding_rect(&self) -> RectF {
        self.m_bounding_rect
    }

    /// Mirrors `EPGItem::paint( QPainter *, const QStyleOptionGraphicsItem *, QWidget * )`.
    pub fn paint(
        &self,
        view: &EpgViewState,
        program: &EpgProgramState,
        option_state: u32,
    ) -> EpgPaintPlan {
        let viewport_transform = view.viewport_transform();
        let mut mapped = viewport_transform.map_rect(self.m_pos, self.bounding_rect());

        let gradient_color = if program.is_current(self) {
            CURRENT_EVENT_COLOR
        } else {
            DEFAULT_EVENT_COLOR
        };

        let gradient = LinearGradient {
            start: mapped.top_left(),
            stop: mapped.bottom_left(),
            color_at_0: gradient_color.lighter(120),
            color_at_1: gradient_color,
        };

        let is_mouse_over = (option_state & STATE_MOUSE_OVER) != 0;
        let pen_color = if is_mouse_over || self.m_has_focus {
            ACTIVE_BORDER_COLOR
        } else {
            INACTIVE_BORDER_COLOR
        };
        let pen_style = if is_mouse_over && !self.m_has_focus {
            PenStyle::DashLine
        } else {
            PenStyle::SolidLine
        };
        let pen = Pen {
            color: pen_color,
            style: pen_style,
        };

        mapped.adjust(1.0, 2.0, -1.0, -2.0);
        let rounded_rect = mapped;

        // Adjust the drawing rect for text
        mapped.adjust(6.0, 6.0, -6.0, -6.0);
        let title_rect = mapped;

        let (rating_badge_rect, rating_badge_text) =
            if self.m_rating > 0 && mapped.width > RATING_MIN_WIDTH {
                let br = mapped.bottom_right();
                let mut icons_rect = RectF::from_points(br, br);
                icons_rect.adjust(-20.0, -20.0, 0.0, 0.0);
                (Some(icons_rect), Some(format!("{}+", self.m_rating)))
            } else {
                (None, None)
            };

        mapped.adjust(0.0, 20.0, 0.0, 0.0);
        let hours_rect = mapped;

        let m_end = self.m_start.add_secs(self.m_duration as i64);
        let hours_text = format!(
            "{} - {}",
            self.start().format_hh_mm(),
            m_end.format_hh_mm()
        );

        EpgPaintPlan {
            mapped_rect: rounded_rect,
            gradient,
            pen,
            rounded_rect,
            corner_radius_x: ITEM_CORNER_RADIUS,
            corner_radius_y: ITEM_CORNER_RADIUS,
            title_rect,
            title_text: self.m_name.clone(),
            rating_badge_rect,
            rating_badge_text,
            hours_rect,
            hours_text,
            hours_font_pixel_size: 10,
            hours_font_italic: true,
        }
    }

    /// Mirrors `EPGItem::start() const`.
    pub fn start(&self) -> &EpgDateTime {
        &self.m_start
    }

    /// Mirrors `EPGItem::end() const`.
    pub fn end(&self) -> EpgDateTime {
        self.m_start.add_secs(self.m_duration as i64)
    }

    /// Mirrors `EPGItem::duration() const`.
    pub fn duration(&self) -> u32 {
        self.m_duration
    }

    /// Mirrors `EPGItem::eventID() const`.
    pub fn event_id(&self) -> u16 {
        self.m_id
    }

    /// Mirrors `EPGItem::name() const`.
    pub fn name(&self) -> &str {
        &self.m_name
    }

    /// Mirrors `EPGItem::rating() const`.
    pub fn rating(&self) -> u8 {
        self.m_rating
    }

    pub fn tooltip(&self) -> &str {
        &self.m_tooltip
    }

    pub fn pos(&self) -> PointF {
        self.m_pos
    }

    pub fn flags(&self) -> u32 {
        self.m_flags
    }

    pub fn accept_hover_events(&self) -> bool {
        self.m_accept_hover_events
    }

    pub fn has_focus(&self) -> bool {
        self.m_has_focus
    }

    pub fn set_focus(&mut self, focused: bool) {
        self.m_has_focus = focused;
    }

    pub fn geometry_change_count(&self) -> u32 {
        self.m_geometry_change_count
    }

    pub fn update_count(&self) -> u32 {
        self.m_update_count
    }

    /// Mirrors `EPGItem::setData( const vlc_epg_event_t *data )`.
    /// Returns `true` when the event fields changed and geometry/position were updated.
    pub fn set_data(
        &mut self,
        data: &VlcEpgEvent,
        view: Option<&EpgViewState>,
        program: Option<&EpgProgramState>,
    ) -> bool {
        let newtime = EpgDateTime::from_secs_since_epoch(data.i_start);
        let newname = data.psz_name.as_deref().unwrap_or("");
        let newdesc = data.psz_description.as_deref().unwrap_or("");
        let newshortdesc = data.psz_short_description.as_deref().unwrap_or("");

        if self.m_start != newtime
            || self.m_name != newname
            || self.m_description != newdesc
            || self.m_short_description != newshortdesc
            || self.m_duration != data.i_duration
        {
            self.m_start = newtime;
            self.m_name = newname.to_owned();
            self.m_tooltip = newname.to_owned();
            self.m_description = newdesc.to_owned();
            self.m_short_description = newshortdesc.to_owned();
            self.set_duration(data.i_duration);
            self.set_rating(data.i_rating);
            self.m_desc_items.clear();
            for item in &data.description_items {
                self.m_desc_items
                    .push((item.key.clone(), item.value.clone()));
            }
            if let (Some(v), Some(p)) = (view, program) {
                self.update_pos(v, p);
            }
            self.m_geometry_change_count = self.m_geometry_change_count.saturating_add(1);
            return true;
        }
        false
    }

    /// Mirrors `EPGItem::endsBefore( const QDateTime &ref ) const`.
    pub fn ends_before(&self, ref_time: &EpgDateTime) -> bool {
        self.m_start.add_secs(self.m_duration as i64) < *ref_time
    }

    /// Mirrors `EPGItem::playsAt( const QDateTime &ref ) const`.
    pub fn plays_at(&self, ref_time: &EpgDateTime) -> bool {
        self.m_start <= *ref_time && !self.ends_before(ref_time)
    }

    /// Mirrors `EPGItem::descriptionItems() const`.
    pub fn description_items(&self) -> &[(String, String)] {
        &self.m_desc_items
    }

    /// Mirrors `EPGItem::setDuration( uint32_t duration )`.
    pub fn set_duration(&mut self, duration: u32) {
        self.m_duration = duration;
        self.m_bounding_rect.set_width(duration as f64);
    }

    /// Mirrors `EPGItem::setRating( uint8_t i_rating )`.
    pub fn set_rating(&mut self, i_rating: u8) {
        self.m_rating = i_rating;
    }

    /// Mirrors `EPGItem::description() const`.
    pub fn description(&self) -> String {
        if self.m_description.is_empty() {
            return self.m_short_description.clone();
        }
        let mut text = self.m_description.clone();
        if !self.m_short_description.is_empty() {
            text.push_str(" - ");
            text.push_str(&self.m_short_description);
        }
        text
    }

    /// Mirrors `EPGItem::updatePos()`.
    pub fn update_pos(&mut self, view: &EpgViewState, program: &EpgProgramState) {
        let overallmin = view.start_time();
        if overallmin.is_valid() {
            let x = overallmin.secs_to(&self.m_start);
            self.m_pos = PointF::new(x as f64, (program.get_position() as f64) * TRACKS_HEIGHT);
        }
    }

    /// Mirrors `EPGItem::hoverEnterEvent( QGraphicsSceneHoverEvent *event )`.
    pub fn hover_enter_event(&self, view: &mut EpgViewState) -> bool {
        view.scene_needs_update = true;
        true
    }

    /// Mirrors `EPGItem::hoverLeaveEvent( QGraphicsSceneHoverEvent *event )`.
    pub fn hover_leave_event(&self, view: &mut EpgViewState) -> bool {
        self.hover_enter_event(view)
    }

    /// Mirrors `EPGItem::mouseDoubleClickEvent( QGraphicsSceneMouseEvent * )`.
    pub fn mouse_double_click_event(&self, program: &mut EpgProgramState) {
        program.activate();
    }

    /// Mirrors `EPGItem::focusInEvent( QFocusEvent *event )`.
    pub fn focus_in_event(&mut self, view: &mut EpgViewState) -> bool {
        self.m_has_focus = true;
        view.focus_item(self.m_id);
        self.m_update_count = self.m_update_count.saturating_add(1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event() -> VlcEpgEvent {
        VlcEpgEvent {
            i_start: 1_700_000_000, // 2023-11-14 22:13:20 UTC
            i_duration: 1_800,      // 30 minutes -> ends 22:43:20 UTC
            i_id: 42,
            psz_name: Some("Evening News".to_owned()),
            psz_short_description: Some("Daily headlines".to_owned()),
            psz_description: Some("World & local news".to_owned()),
            description_items: vec![
                VlcEpgDescriptionItem::new("Genre", "News"),
                VlcEpgDescriptionItem::new("Language", "en"),
            ],
            i_rating: 12,
        }
    }

    #[test]
    fn test_construction_set_data_and_dedup() {
        let view = EpgViewState {
            start_time: EpgDateTime::from_secs_since_epoch(1_699_999_000),
            ..Default::default()
        };
        let prog = EpgProgramState {
            position: 2,
            current_event_id: Some(42),
            activated_count: 0,
        };
        let ev = sample_event();
        let mut item = EpgItem::new(&ev, &view, &prog);

        assert_eq!(item.event_id(), 42);
        assert_eq!(item.duration(), 1_800);
        assert_eq!(item.bounding_rect(), RectF::new(0.0, 0.0, 1_800.0, TRACKS_HEIGHT));
        assert_eq!(item.pos(), PointF::new(1_000.0, 2.0 * TRACKS_HEIGHT));
        assert_eq!(item.tooltip(), "Evening News");
        assert_eq!(item.rating(), 12);
        assert_eq!(item.description_items().len(), 2);
        assert_eq!(item.flags(), ITEM_IS_SELECTABLE | ITEM_IS_FOCUSABLE);
        assert!(item.accept_hover_events());
        assert_eq!(item.geometry_change_count(), 1);

        // Calling set_data with identical fields must return false without bumping geometry_change_count.
        assert!(!item.set_data(&ev, Some(&view), Some(&prog)));
        assert_eq!(item.geometry_change_count(), 1);
    }

    #[test]
    fn test_time_window_queries_and_description() {
        let view = EpgViewState::default();
        let prog = EpgProgramState::default();
        let mut ev = sample_event();
        let mut item = EpgItem::new(&ev, &view, &prog);

        assert_eq!(item.description(), "World & local news - Daily headlines");
        assert_eq!(item.start().to_vlc_tick(), vlc_tick_from_sec(1_700_000_000));
        assert_eq!(
            item.end(),
            EpgDateTime::from_secs_since_epoch(1_700_001_800)
        );

        let before = EpgDateTime::from_secs_since_epoch(1_699_999_999);
        let at_start = EpgDateTime::from_secs_since_epoch(1_700_000_000);
        let mid = EpgDateTime::from_secs_since_epoch(1_700_000_900);
        let at_end = EpgDateTime::from_secs_since_epoch(1_700_001_800);
        let after = EpgDateTime::from_secs_since_epoch(1_700_001_801);

        assert!(!item.plays_at(&before));
        assert!(item.plays_at(&at_start));
        assert!(item.plays_at(&mid));
        assert!(item.plays_at(&at_end));
        assert!(!item.ends_before(&at_end));
        assert!(item.ends_before(&after));
        assert!(!item.plays_at(&after));

        ev.psz_description = None;
        assert!(item.set_data(&ev, None, None));
        assert_eq!(item.description(), "Daily headlines");
    }

    #[test]
    fn test_paint_and_interactions() {
        let mut view = EpgViewState {
            start_time: EpgDateTime::from_secs_since_epoch(1_700_000_000),
            viewport_transform: ViewportTransform {
                scale_x: 0.1,
                scale_y: 1.0,
                translate_x: 0.0,
                translate_y: 0.0,
            },
            ..Default::default()
        };
        let mut prog = EpgProgramState {
            position: 1,
            current_event_id: Some(42),
            activated_count: 0,
        };
        let ev = sample_event();
        let mut item = EpgItem::new(&ev, &view, &prog);

        // Hover (no focus) -> active border color with DashLine, current gradient, rating badge shown (width 180 > 40)
        let plan_hover = item.paint(&view, &prog, STATE_MOUSE_OVER);
        assert_eq!(plan_hover.gradient.color_at_1, CURRENT_EVENT_COLOR);
        assert_eq!(plan_hover.pen.color, ACTIVE_BORDER_COLOR);
        assert_eq!(plan_hover.pen.style, PenStyle::DashLine);
        assert_eq!(plan_hover.rating_badge_text.as_deref(), Some("12+"));
        assert_eq!(plan_hover.hours_text, "22:13 - 22:43");

        // Focus in -> SolidLine, updates view focus, increments update count
        assert!(item.focus_in_event(&mut view));
        assert_eq!(view.focused_item_id, Some(42));
        assert_eq!(item.update_count(), 1);
        let plan_focused = item.paint(&view, &prog, STATE_MOUSE_OVER);
        assert_eq!(plan_focused.pen.style, PenStyle::SolidLine);

        // Hover and double-click activation
        assert!(item.hover_leave_event(&mut view));
        assert!(view.scene_needs_update);
        item.mouse_double_click_event(&mut prog);
        assert_eq!(prog.activated_count, 1);
    }
}
