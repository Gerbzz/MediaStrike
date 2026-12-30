//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/EPGRuler.hpp`.
//!
//! Preserves upstream `videolan/vlc` GPL-2.0-or-later / LGPL-2.1-or-later provenance
//! (originally authored by Ludovic Fauvet `<etix@l0cal.com>` for VideoLAN Qt EPG).

use crate::prelude::*;

/// Header guard constant mirroring `#define EPGRULER_H`.
pub const EPGRULER_H: i32 = 1;

/// Number of seconds in one hour (`3600`), used by `EPGRuler` hour-block spacing.
pub const EPG_RULER_SECONDS_PER_HOUR: i64 = 3600;

/// Number of seconds in one solar day (`86400`).
pub const EPG_RULER_SECONDS_PER_DAY: i64 = 86_400;

/// Semi-transparent red RGBA color used to draw the current-time indicator line
/// (`QColor(255, 0, 0, 128)`).
pub const EPG_RULER_CURRENT_TIME_COLOR: QColor = QColor::new(255, 0, 0, 128);

/// Logical 2D point mirroring Qt `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QPoint {
    pub x: i32,
    pub y: i32,
}

impl QPoint {
    /// Constructs a point at `(x, y)`.
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Logical 2D size mirroring Qt `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QSize {
    pub width: i32,
    pub height: i32,
}

impl QSize {
    /// Constructs a size with `(width, height)`.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Widget content margins mirroring Qt `QMargins`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QMargins {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl QMargins {
    /// Constructs margins `(left, top, right, bottom)`.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// Axis-aligned integer rectangle mirroring Qt `QRect` (`x1, y1, x2, y2` inclusive corners).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl QRect {
    /// Constructs a rectangle from inclusive `top_left` and `bottom_right` points
    /// (`QRect(const QPoint &topLeft, const QPoint &bottomRight)`).
    pub const fn from_points(top_left: QPoint, bottom_right: QPoint) -> Self {
        Self {
            left: top_left.x,
            top: top_left.y,
            right: bottom_right.x,
            bottom: bottom_right.y,
        }
    }

    /// Constructs a rectangle from `(x, y, width, height)`.
    pub const fn from_xywh(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            left: x,
            top: y,
            right: x.saturating_add(width).saturating_sub(1),
            bottom: y.saturating_add(height).saturating_sub(1),
        }
    }

    /// Adjusts the four edges by `(dx1, dy1, dx2, dy2)` (`QRect::adjust`).
    pub const fn adjust(&mut self, dx1: i32, dy1: i32, dx2: i32, dy2: i32) {
        self.left = self.left.saturating_add(dx1);
        self.top = self.top.saturating_add(dy1);
        self.right = self.right.saturating_add(dx2);
        self.bottom = self.bottom.saturating_add(dy2);
    }

    /// Returns the top-right corner (`QRect::topRight`).
    pub const fn top_right(&self) -> QPoint {
        QPoint::new(self.right, self.top)
    }

    /// Returns the bottom-right corner (`QRect::bottomRight`).
    pub const fn bottom_right(&self) -> QPoint {
        QPoint::new(self.right, self.bottom)
    }

    /// Returns the width (`right - left + 1`).
    pub const fn width(&self) -> i32 {
        self.right.saturating_sub(self.left).saturating_add(1)
    }

    /// Returns the height (`bottom - top + 1`).
    pub const fn height(&self) -> i32 {
        self.bottom.saturating_sub(self.top).saturating_add(1)
    }
}

/// RGBA color mirroring Qt `QColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl QColor {
    /// Constructs an RGBA color (`QColor(r, g, b, a)`).
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// Palette color role mirroring `QPalette::ColorRole` values used by `EPGRuler`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QPaletteRole {
    Window,
    Dark,
}

/// Paint event payload mirroring Qt `QPaintEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QPaintEvent {
    pub rect: QRect,
}

impl QPaintEvent {
    /// Creates a paint event covering `rect`.
    pub const fn new(rect: QRect) -> Self {
        Self { rect }
    }
}

/// Pure-Rust representation of a valid/invalid Qt `QDateTime` at second resolution.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct QDateTime {
    epoch_secs: Option<i64>,
}

impl QDateTime {
    /// Constructs an invalid `QDateTime` (`QDateTime()`).
    pub const fn invalid() -> Self {
        Self { epoch_secs: None }
    }

    /// Constructs a valid `QDateTime` from seconds since Unix epoch (`1970-01-01T00:00:00Z`).
    pub const fn from_secs_since_epoch(epoch_secs: i64) -> Self {
        Self {
            epoch_secs: Some(epoch_secs),
        }
    }

    /// Constructs a valid `QDateTime` from a [`VlcTick`] microsecond timestamp.
    /// Returns [`QDateTime::invalid`] when `tick <= VLC_TICK_INVALID`.
    pub const fn from_vlc_tick(tick: VlcTick) -> Self {
        if tick <= VLC_TICK_INVALID {
            Self::invalid()
        } else {
            Self::from_secs_since_epoch(sec_from_vlc_tick(tick))
        }
    }

    /// Converts this timestamp into a [`VlcTick`] (`VLC_TICK_INVALID` if invalid).
    pub const fn to_vlc_tick(&self) -> VlcTick {
        match self.epoch_secs {
            Some(secs) => vlc_tick_from_sec(secs),
            None => VLC_TICK_INVALID,
        }
    }

    /// Returns `true` when this `QDateTime` holds a valid timestamp (`QDateTime::isValid`).
    pub const fn is_valid(&self) -> bool {
        self.epoch_secs.is_some()
    }

    /// Returns the Unix epoch seconds if valid.
    pub const fn secs_since_epoch(&self) -> Option<i64> {
        self.epoch_secs
    }

    /// Returns a new `QDateTime` offset by `secs` seconds (`QDateTime::addSecs`).
    pub const fn add_secs(&self, secs: i64) -> Self {
        match self.epoch_secs {
            Some(s) => Self::from_secs_since_epoch(s.saturating_add(secs)),
            None => Self::invalid(),
        }
    }

    /// Returns signed seconds from `self` to `other` (`QDateTime::secsTo`), or `0` if invalid.
    pub const fn secs_to(&self, other: &Self) -> i64 {
        match (self.epoch_secs, other.epoch_secs) {
            (Some(a), Some(b)) => b.saturating_sub(a),
            _ => 0,
        }
    }

    /// Returns whole days between `self`'s calendar date and `other`'s calendar date
    /// (`QDate::daysTo`), or `0` if invalid.
    pub const fn days_to(&self, other: &Self) -> i64 {
        match (self.epoch_secs, other.epoch_secs) {
            (Some(a), Some(b)) => {
                let da = a.div_euclid(EPG_RULER_SECONDS_PER_DAY);
                let db = b.div_euclid(EPG_RULER_SECONDS_PER_DAY);
                db.saturating_sub(da)
            }
            _ => 0,
        }
    }

    /// Returns the hour of day in `0..=23` (`QTime::hour`), or `0` if invalid.
    pub const fn hour(&self) -> u32 {
        match self.epoch_secs {
            Some(s) => (s.rem_euclid(EPG_RULER_SECONDS_PER_DAY) / EPG_RULER_SECONDS_PER_HOUR) as u32,
            None => 0,
        }
    }

    /// Returns a copy truncated to the start of the current hour (`mm=0, ss=0`).
    pub const fn truncated_to_hour(&self) -> Self {
        match self.epoch_secs {
            Some(s) => {
                let rem = s.rem_euclid(EPG_RULER_SECONDS_PER_HOUR);
                Self::from_secs_since_epoch(s.saturating_sub(rem))
            }
            None => Self::invalid(),
        }
    }

    /// Returns civil `(year, month, day, weekday_idx)` where `weekday_idx` is `0 = Mon .. 6 = Sun`.
    pub const fn civil_date(&self) -> Option<(i64, u32, u32, usize)> {
        let Some(secs) = self.epoch_secs else {
            return None;
        };
        let z = secs.div_euclid(EPG_RULER_SECONDS_PER_DAY);
        let weekday = (z + 3).rem_euclid(7) as usize; // 1970-01-01 was Thursday (3)
        let z_shifted = z + 719_468;
        let era = if z_shifted >= 0 {
            z_shifted
        } else {
            z_shifted - 146_096
        } / 146_097;
        let doe = (z_shifted - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
        let year = y + if m <= 2 { 1 } else { 0 };
        Some((year, m, d, weekday))
    }

    /// Formats the hour ruler label matching `EPGRuler::paintEvent`:
    /// `"hh'h'"` plus `" ddd dd"` when `hour == 0`.
    pub fn format_ruler_label(&self) -> String {
        const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        if !self.is_valid() {
            return String::new();
        }
        let hour = self.hour();
        let mut out = format!("{hour:02}h");
        if hour == 0 {
            if let Some((_y, _m, day, weekday)) = self.civil_date() {
                out.push_str(&format!(" {} {:02}", WEEKDAYS[weekday], day));
            }
        }
        out
    }
}

/// One painted hour block produced by `EPGRuler::paintEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgRulerHourBlock {
    pub area: QRect,
    pub fill_role: QPaletteRole,
    pub separator_top: QPoint,
    pub separator_bottom: QPoint,
    pub label: String,
}

/// Painted current-time indicator line produced by `EPGRuler::paintEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EpgRulerCurrentTimeLine {
    pub start: QPoint,
    pub end: QPoint,
    pub color: QColor,
}

/// Captured paint result from [`EPGRuler::paint_event`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EpgRulerPaintScene {
    pub delegated_to_base_widget: bool,
    pub blocks: Vec<EpgRulerHourBlock>,
    pub current_time_line: Option<EpgRulerCurrentTimeLine>,
}

/// Pure-Rust port of `class EPGRuler : public QWidget`
/// from `modules/gui/qt/dialogs/epg/EPGRuler.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct EPGRuler {
    m_scale: f64,
    m_duration: i32,
    m_offset: i32,
    m_start_time: QDateTime,
    width: i32,
    height: i32,
    minimum_height: i32,
    maximum_height: i32,
    contents_margins: QMargins,
    update_count: u64,
    reference_now: Option<QDateTime>,
    last_paint: EpgRulerPaintScene,
}

impl Default for EPGRuler {
    fn default() -> Self {
        Self::new(0)
    }
}

impl EPGRuler {
    /// Constructs a new `EPGRuler` (`EPGRuler::EPGRuler(QWidget *parent)`).
    ///
    /// Mirrors the upstream constructor:
    /// - `setContentsMargins(0, 0, 0, 0)`
    /// - `setMinimumHeight(height())`
    /// - `setMaximumHeight(height())`
    /// - `m_offset = 0`
    /// - `m_scale = 1.0`
    pub fn new(initial_height: i32) -> Self {
        Self {
            m_scale: 1.0,
            m_duration: 0,
            m_offset: 0,
            m_start_time: QDateTime::invalid(),
            width: 0,
            height: initial_height,
            minimum_height: initial_height,
            maximum_height: initial_height,
            contents_margins: QMargins::new(0, 0, 0, 0),
            update_count: 0,
            reference_now: None,
            last_paint: EpgRulerPaintScene::default(),
        }
    }

    /// Sets the pixel-per-second scale factor (`EPGRuler::setScale(double scale)`)
    /// and schedules a widget update.
    pub fn set_scale(&mut self, scale: f64) {
        self.m_scale = scale;
        self.update();
    }

    /// Sets the visible timeline range (`EPGRuler::setRange(const QDateTime&, const QDateTime&)`)
    /// and schedules a widget update.
    ///
    /// If either endpoint is invalid, `m_startTime` is reset to an invalid `QDateTime`.
    /// Otherwise `m_startTime` and `m_duration = startTime.secsTo(endTime)` are stored.
    pub fn set_range(&mut self, start_time: &QDateTime, end_time: &QDateTime) {
        if !start_time.is_valid() || !end_time.is_valid() {
            self.m_start_time = QDateTime::invalid();
        } else {
            self.m_start_time = *start_time;
            let secs = start_time.secs_to(end_time);
            self.m_duration = secs.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        self.update();
    }

    /// Sets the horizontal scroll offset in pixels (`EPGRuler::setOffset(int offset)`)
    /// and schedules a widget update.
    pub fn set_offset(&mut self, offset: i32) {
        self.m_offset = offset;
        self.update();
    }

    /// Renders the ruler blocks and current-time marker (`EPGRuler::paintEvent(QPaintEvent *event)`).
    pub fn paint_event(&mut self, event: &QPaintEvent) {
        let now = self.reference_now;
        self.paint_event_with_now(event, now.as_ref());
    }

    /// Deterministic variant of [`Self::paint_event`] accepting an explicit current time
    /// instead of reading a wall clock.
    pub fn paint_event_with_now(&mut self, _event: &QPaintEvent, now: Option<&QDateTime>) {
        let mut scene = EpgRulerPaintScene::default();

        if !self.m_start_time.is_valid() {
            scene.delegated_to_base_widget = true;
            self.last_paint = scene;
            return;
        }

        if !self.m_scale.is_finite() || self.m_scale <= 0.0 {
            self.last_paint = scene;
            return;
        }

        let margin = QSize::new(0, self.contents_margins.top);
        let header = QSize::new(0, self.maximum_height.saturating_sub(self.contents_margins.top));
        let spacing = (self.m_scale * EPG_RULER_SECONDS_PER_HOUR as f64) as i32;
        if spacing <= 0 {
            self.last_paint = scene;
            return;
        }

        let offset_secs = ((self.m_offset as f64) / self.m_scale) as i64;
        let local_start_time = self.m_start_time.add_secs(offset_secs);
        let diff = local_start_time.truncated_to_hour();
        let seconds_to_hour = local_start_time.secs_to(&diff);

        let mut here = QPoint::new(
            ((seconds_to_hour as f64) * self.m_scale) as i32,
            margin.height,
        );
        let mut previous = QPoint::new(-1, 0);
        let mut current = local_start_time
            .add_secs(seconds_to_hour)
            .add_secs(-EPG_RULER_SECONDS_PER_HOUR);

        let limit = self.width.saturating_add(spacing);
        while here.x < limit {
            let mut area = QRect::from_points(
                QPoint::new(previous.x.saturating_add(1), margin.height),
                here,
            );
            area.adjust(0, 0, 0, header.height);

            let label = current.format_ruler_label();
            let fill_role = if self.m_start_time.days_to(&current) % 2 == 0 {
                QPaletteRole::Window
            } else {
                QPaletteRole::Dark
            };

            scene.blocks.push(EpgRulerHourBlock {
                area,
                fill_role,
                separator_top: area.top_right(),
                separator_bottom: area.bottom_right(),
                label,
            });

            previous = here;
            here.x = here.x.saturating_add(spacing);
            current = current.add_secs(EPG_RULER_SECONDS_PER_HOUR);
        }

        if let Some(current_dt) = now {
            if current_dt.is_valid() {
                here.x = ((local_start_time.secs_to(current_dt) as f64) * self.m_scale) as i32;
                if here.x <= self.width && here.x >= 0 {
                    scene.current_time_line = Some(EpgRulerCurrentTimeLine {
                        start: here,
                        end: QPoint::new(here.x, here.y.saturating_add(header.height)),
                        color: EPG_RULER_CURRENT_TIME_COLOR,
                    });
                }
            }
        }

        self.last_paint = scene;
    }

    /// Triggers a repaint counter increment (`QWidget::update`).
    pub fn update(&mut self) {
        self.update_count = self.update_count.saturating_add(1);
    }

    /// Updates the widget geometry dimensions used during `paint_event`.
    pub fn set_geometry(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
        self.minimum_height = height;
        self.maximum_height = height;
    }

    /// Sets the widget contents margins (`QWidget::setContentsMargins`).
    pub fn set_contents_margins(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        self.contents_margins = QMargins::new(left, top, right, bottom);
    }

    /// Sets an optional current time used by [`Self::paint_event`].
    pub fn set_reference_now(&mut self, now: Option<QDateTime>) {
        self.reference_now = now;
    }

    /// Returns the current scale factor (`m_scale`).
    pub const fn scale(&self) -> f64 {
        self.m_scale
    }

    /// Returns the current duration in seconds (`m_duration`).
    pub const fn duration(&self) -> i32 {
        self.m_duration
    }

    /// Returns the current horizontal scroll offset in pixels (`m_offset`).
    pub const fn offset(&self) -> i32 {
        self.m_offset
    }

    /// Returns the configured start time (`m_startTime`).
    pub const fn start_time(&self) -> &QDateTime {
        &self.m_start_time
    }

    /// Returns the widget width in logical pixels.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the widget height in logical pixels.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Returns the widget minimum height in logical pixels.
    pub const fn minimum_height(&self) -> i32 {
        self.minimum_height
    }

    /// Returns the widget maximum height in logical pixels.
    pub const fn maximum_height(&self) -> i32 {
        self.maximum_height
    }

    /// Returns the widget contents margins.
    pub const fn contents_margins(&self) -> QMargins {
        self.contents_margins
    }

    /// Returns the number of `update()` notifications queued.
    pub const fn update_count(&self) -> u64 {
        self.update_count
    }

    /// Returns the scene generated by the most recent [`Self::paint_event`] call.
    pub fn last_paint(&self) -> &EpgRulerPaintScene {
        &self.last_paint
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_and_slots_match_upstream_defaults() {
        let mut ruler = EPGRuler::new(24);
        assert_eq!(EPGRULER_H, 1);
        assert_eq!(ruler.scale(), 1.0);
        assert_eq!(ruler.offset(), 0);
        assert_eq!(ruler.duration(), 0);
        assert!(!ruler.start_time().is_valid());
        assert_eq!(ruler.minimum_height(), 24);
        assert_eq!(ruler.maximum_height(), 24);
        assert_eq!(ruler.contents_margins(), QMargins::new(0, 0, 0, 0));

        ruler.set_scale(0.05);
        assert_eq!(ruler.scale(), 0.05);
        ruler.set_offset(120);
        assert_eq!(ruler.offset(), 120);
        assert_eq!(ruler.update_count(), 2);
    }

    #[test]
    fn set_range_computes_duration_and_resets_on_invalid_endpoint() {
        let mut ruler = EPGRuler::new(20);
        let start = QDateTime::from_vlc_tick(vlc_tick_from_sec(1_700_000_000));
        let end = start.add_secs(3 * EPG_RULER_SECONDS_PER_HOUR);

        ruler.set_range(&start, &end);
        assert!(ruler.start_time().is_valid());
        assert_eq!(ruler.duration(), 10_800);

        ruler.set_range(&start, &QDateTime::invalid());
        assert!(!ruler.start_time().is_valid());
        assert_eq!(ruler.duration(), 10_800);
    }

    #[test]
    fn paint_event_delegates_when_invalid_and_renders_blocks_when_valid() {
        let mut ruler = EPGRuler::new(24);
        ruler.set_geometry(360, 24);
        ruler.paint_event(&QPaintEvent::new(QRect::from_xywh(0, 0, 360, 24)));
        assert!(ruler.last_paint().delegated_to_base_widget);
        assert!(ruler.last_paint().blocks.is_empty());

        // 1970-01-01T23:00:00Z = 23 * 3600 = 82_800
        let start = QDateTime::from_secs_since_epoch(23 * EPG_RULER_SECONDS_PER_HOUR);
        let end = start.add_secs(4 * EPG_RULER_SECONDS_PER_HOUR);
        ruler.set_scale(0.05); // 180 px per hour
        ruler.set_range(&start, &end);

        let now = start.add_secs(EPG_RULER_SECONDS_PER_HOUR); // 180 px inside width 360
        ruler.paint_event_with_now(
            &QPaintEvent::new(QRect::from_xywh(0, 0, 360, 24)),
            Some(&now),
        );

        let scene = ruler.last_paint();
        assert!(!scene.delegated_to_base_widget);
        assert_eq!(scene.blocks.len(), 3);
        assert_eq!(scene.blocks[0].fill_role, QPaletteRole::Window);
        assert_eq!(scene.blocks[0].label, "22h");
        assert_eq!(scene.blocks[1].fill_role, QPaletteRole::Window);
        assert_eq!(scene.blocks[1].label, "23h");
        assert_eq!(scene.blocks[2].label, "00h Fri 02");
        assert_eq!(scene.blocks[2].fill_role, QPaletteRole::Dark);

        let line = scene.current_time_line.expect("current time line visible");
        assert_eq!(line.start, QPoint::new(180, 0));
        assert_eq!(line.end, QPoint::new(180, 24));
        assert_eq!(line.color, EPG_RULER_CURRENT_TIME_COLOR);
    }

    #[test]
    fn non_positive_scale_never_loops_in_paint_event() {
        let mut ruler = EPGRuler::new(24);
        ruler.set_geometry(400, 24);
        let start = QDateTime::from_secs_since_epoch(3600);
        let end = start.add_secs(7200);
        ruler.set_range(&start, &end);

        ruler.set_scale(0.0);
        ruler.paint_event(&QPaintEvent::default());
        assert!(ruler.last_paint().blocks.is_empty());

        ruler.set_scale(-1.0);
        ruler.paint_event(&QPaintEvent::default());
        assert!(ruler.last_paint().blocks.is_empty());
    }
}
