//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/EPGRuler.cpp`
//! (and its paired header `modules/gui/qt/dialogs/epg/EPGRuler.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/dialogs/epg/EPGRuler.cpp`
//! - Copyright © 2009-2010 VideoLAN (Author: Ludovic Fauvet `<etix@l0cal.com>`)
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VLC dual-licensing context (LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! This module implements the EPG (Electronic Program Guide) timeline ruler widget
//! state, time-coordinate projection, alternating-day hour-block layout, hour/day
//! label formatting, and current-time marker rendering without Qt/C++ dependencies.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::{VlcError, VlcResult, VlcTick, sec_from_vlc_tick, vlc_tick_from_sec};

/// Seconds in one hour, matching the `3600` constant in `EPGRuler::paintEvent`.
pub const SECONDS_PER_HOUR: i32 = 3600;

/// Seconds in one calendar day.
pub const SECONDS_PER_DAY: i64 = 86_400;

/// Alpha value used for the semi-transparent red current-time indicator (`QColor(255, 0, 0, 128)`).
pub const CURRENT_TIME_MARKER_ALPHA: u8 = 128;

/// 2D point matching Qt's integer `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EpgPoint {
    pub x: i32,
    pub y: i32,
}

impl EpgPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// 2D size matching Qt's integer `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EpgSize {
    pub width: i32,
    pub height: i32,
}

impl EpgSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Widget content margins matching `QMargins` (`contentsMargins()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EpgMargins {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl EpgMargins {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }
}

/// Inclusive-corner rectangle matching Qt's `QRect(const QPoint &topLeft, const QPoint &bottomRight)`.
///
/// Qt stores `x1, y1, x2, y2` directly, allowing `QRect::adjust` and `topRight()`/`bottomRight()`
/// to behave identically to `EPGRuler::paintEvent` even when the first partial block has `x2 < x1`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EpgRect {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

impl EpgRect {
    /// Constructs a rectangle from `top_left` and `bottom_right` corners (`QRect(topLeft, bottomRight)`).
    pub const fn from_points(top_left: EpgPoint, bottom_right: EpgPoint) -> Self {
        Self {
            x1: top_left.x,
            y1: top_left.y,
            x2: bottom_right.x,
            y2: bottom_right.y,
        }
    }

    /// Adjusts all four coordinates (`QRect::adjust(dx1, dy1, dx2, dy2)`).
    pub const fn adjust(&mut self, dx1: i32, dy1: i32, dx2: i32, dy2: i32) {
        self.x1 = self.x1.saturating_add(dx1);
        self.y1 = self.y1.saturating_add(dy1);
        self.x2 = self.x2.saturating_add(dx2);
        self.y2 = self.y2.saturating_add(dy2);
    }

    pub const fn top_left(&self) -> EpgPoint {
        EpgPoint::new(self.x1, self.y1)
    }

    pub const fn top_right(&self) -> EpgPoint {
        EpgPoint::new(self.x2, self.y1)
    }

    pub const fn bottom_left(&self) -> EpgPoint {
        EpgPoint::new(self.x1, self.y2)
    }

    pub const fn bottom_right(&self) -> EpgPoint {
        EpgPoint::new(self.x2, self.y2)
    }

    /// Width following Qt's `x2 - x1 + 1`.
    pub const fn width(&self) -> i32 {
        self.x2.saturating_sub(self.x1).saturating_add(1)
    }

    /// Height following Qt's `y2 - y1 + 1`.
    pub const fn height(&self) -> i32 {
        self.y2.saturating_sub(self.y1).saturating_add(1)
    }

    pub const fn is_valid(&self) -> bool {
        self.x2 >= self.x1 && self.y2 >= self.y1
    }
}

/// RGBA color matching `QColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EpgColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl EpgColor {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
}

/// Palette roles queried by `EPGRuler::paintEvent` (`QPalette::Window`, `QPalette::Dark`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EpgPaletteRole {
    Window,
    Dark,
}

/// Widget palette providing `Window` and `Dark` alternating-day background colors.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EpgPalette {
    pub window: EpgColor,
    pub dark: EpgColor,
}

impl Default for EpgPalette {
    fn default() -> Self {
        Self {
            window: EpgColor::rgb(239, 239, 239),
            dark: EpgColor::rgb(159, 159, 159),
        }
    }
}

impl EpgPalette {
    pub const fn color(&self, role: EpgPaletteRole) -> EpgColor {
        match role {
            EpgPaletteRole::Window => self.window,
            EpgPaletteRole::Dark => self.dark,
        }
    }
}

/// Pen style matching `QPen(QColor)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EpgPen {
    pub color: EpgColor,
}

impl EpgPen {
    pub const fn new(color: EpgColor) -> Self {
        Self { color }
    }
}

/// Text alignment flags matching `Qt::Alignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EpgAlignment {
    #[default]
    AlignLeft,
}

/// Proleptic Gregorian calendar date matching `QDate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EpgDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl EpgDate {
    /// Creates a validated calendar date, returning `None` if out of range (matching invalid `QDate`).
    pub const fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if month < 1 || month > 12 || day < 1 {
            return None;
        }
        let max_day = days_in_month(year, month);
        if day > max_day {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Returns days since the Unix epoch (`1970-01-01` = 0) via Howard Hinnant's civil algorithm.
    pub const fn to_epoch_days(self) -> i64 {
        let y = (self.year as i64) - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let m = self.month as i64;
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + (self.day as i64) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Converts days since `1970-01-01` back into a Gregorian date.
    pub const fn from_epoch_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = mp + if mp < 10 { 3 } else { -9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        Self {
            year,
            month: m as u8,
            day: d as u8,
        }
    }

    /// Returns the number of days from `self` to `other` (`QDate::daysTo`).
    pub const fn days_to(self, other: Self) -> i64 {
        other.to_epoch_days() - self.to_epoch_days()
    }

    /// Short 3-letter weekday name matching Qt's `"ddd"` format (`Mon`..`Sun`).
    pub const fn short_weekday_name(self) -> &'static str {
        // 1970-01-01 (epoch day 0) was Thursday -> index 3.
        const NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let idx = (self.to_epoch_days() + 3).rem_euclid(7) as usize;
        NAMES[idx]
    }

    /// Formats the date according to `" ddd dd"` as used at midnight boundaries in `EPGRuler.cpp`.
    pub fn format_day_header(self) -> String {
        format!(" {} {:02}", self.short_weekday_name(), self.day)
    }
}

/// Time of day matching `QTime`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct EpgTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub millisecond: u16,
}

impl EpgTime {
    /// Creates a validated time of day, returning `None` if out of range.
    pub const fn new(hour: u8, minute: u8, second: u8, millisecond: u16) -> Option<Self> {
        if hour >= 24 || minute >= 60 || second >= 60 || millisecond >= 1000 {
            return None;
        }
        Some(Self {
            hour,
            minute,
            second,
            millisecond,
        })
    }

    pub const fn hour(self) -> u8 {
        self.hour
    }

    pub const fn seconds_since_midnight(self) -> i64 {
        (self.hour as i64) * 3600 + (self.minute as i64) * 60 + (self.second as i64)
    }
}

/// Date and time value matching `QDateTime`, supporting invalid state (`!isValid()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EpgDateTime {
    inner: Option<(EpgDate, EpgTime)>,
}

impl EpgDateTime {
    /// Returns an invalid `EpgDateTime`, equivalent to `QDateTime()`.
    pub const fn invalid() -> Self {
        Self { inner: None }
    }

    /// Constructs a valid `EpgDateTime` from date and time components.
    pub const fn from_date_time(date: EpgDate, time: EpgTime) -> Self {
        Self {
            inner: Some((date, time)),
        }
    }

    /// Constructs and validates an `EpgDateTime` from Y-M-D H:M:S.
    pub fn try_from_ymd_hms(
        year: i32,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> VlcResult<Self> {
        let date = EpgDate::new(year, month, day)
            .ok_or_else(|| VlcError::InvalidArg("invalid EPG calendar date".to_string()))?;
        let time = EpgTime::new(hour, minute, second, 0)
            .ok_or_else(|| VlcError::InvalidArg("invalid EPG time of day".to_string()))?;
        Ok(Self::from_date_time(date, time))
    }

    /// Constructs a valid `EpgDateTime` from Unix epoch seconds.
    pub const fn from_unix_secs(secs: i64) -> Self {
        let days = secs.div_euclid(SECONDS_PER_DAY);
        let rem = secs.rem_euclid(SECONDS_PER_DAY);
        let hour = (rem / 3600) as u8;
        let minute = ((rem % 3600) / 60) as u8;
        let second = (rem % 60) as u8;
        Self::from_date_time(
            EpgDate::from_epoch_days(days),
            EpgTime {
                hour,
                minute,
                second,
                millisecond: 0,
            },
        )
    }

    /// Converts a `VlcTick` (relative to Unix epoch seconds) into `EpgDateTime`.
    pub const fn from_vlc_tick(tick: VlcTick) -> Self {
        Self::from_unix_secs(sec_from_vlc_tick(tick))
    }

    /// Returns whether this timestamp is valid (`QDateTime::isValid()`).
    pub const fn is_valid(&self) -> bool {
        self.inner.is_some()
    }

    pub const fn date(&self) -> Option<EpgDate> {
        match self.inner {
            Some((d, _)) => Some(d),
            None => None,
        }
    }

    pub const fn time(&self) -> Option<EpgTime> {
        match self.inner {
            Some((_, t)) => Some(t),
            None => None,
        }
    }

    /// Replaces the time component (`QDateTime::setTime`), no-op if invalid.
    pub fn set_time(&mut self, time: EpgTime) {
        if let Some((date, _)) = self.inner {
            self.inner = Some((date, time));
        }
    }

    /// Converts this `EpgDateTime` to Unix epoch seconds, or `None` if invalid.
    pub const fn to_unix_secs(&self) -> Option<i64> {
        match self.inner {
            Some((date, time)) => {
                Some(date.to_epoch_days() * SECONDS_PER_DAY + time.seconds_since_midnight())
            }
            None => None,
        }
    }

    /// Converts this `EpgDateTime` to `VlcTick` (epoch microseconds), or `None` if invalid.
    pub const fn to_vlc_tick(&self) -> Option<VlcTick> {
        match self.to_unix_secs() {
            Some(secs) => Some(vlc_tick_from_sec(secs)),
            None => None,
        }
    }

    /// Returns a new `EpgDateTime` offset by `secs` seconds (`QDateTime::addSecs`).
    pub const fn add_secs(&self, secs: i64) -> Self {
        match self.to_unix_secs() {
            Some(base) => Self::from_unix_secs(base.saturating_add(secs)),
            None => Self::invalid(),
        }
    }

    /// Returns whole seconds from `self` to `other` (`QDateTime::secsTo`), or `0` if either is invalid.
    pub const fn secs_to(&self, other: &Self) -> i64 {
        match (self.to_unix_secs(), other.to_unix_secs()) {
            (Some(a), Some(b)) => b - a,
            _ => 0,
        }
    }

    /// Returns the current system UTC timestamp as `EpgDateTime`.
    pub fn current_date_time() -> Self {
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(d) => Self::from_unix_secs(d.as_secs() as i64),
            Err(e) => Self::from_unix_secs(-(e.duration().as_secs() as i64)),
        }
    }
}

const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Paint commands emitted by `EPGRuler::paintEvent` through `QPainter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum EpgPaintCommand {
    FallbackPaint,
    FillRect {
        rect: EpgRect,
        color: EpgColor,
    },
    SetPen(EpgPen),
    DrawLine {
        p1: EpgPoint,
        p2: EpgPoint,
    },
    DrawText {
        rect: EpgRect,
        alignment: EpgAlignment,
        text: String,
    },
}

/// Abstract painter surface mirroring the `QPainter` operations used in `EPGRuler::paintEvent`.
pub trait EpgPainter {
    fn fallback_widget_paint(&mut self) {}
    fn fill_rect(&mut self, rect: EpgRect, color: EpgColor);
    fn set_pen(&mut self, pen: EpgPen);
    fn draw_line(&mut self, p1: EpgPoint, p2: EpgPoint);
    fn draw_text(&mut self, rect: EpgRect, alignment: EpgAlignment, text: &str);
}

/// Deterministic command-recording painter useful for inspection, offscreen rendering, and tests.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RecordingPainter {
    pub commands: Vec<EpgPaintCommand>,
}

impl RecordingPainter {
    pub fn new() -> Self {
        Self::default()
    }
}

impl EpgPainter for RecordingPainter {
    fn fallback_widget_paint(&mut self) {
        self.commands.push(EpgPaintCommand::FallbackPaint);
    }

    fn fill_rect(&mut self, rect: EpgRect, color: EpgColor) {
        self.commands.push(EpgPaintCommand::FillRect { rect, color });
    }

    fn set_pen(&mut self, pen: EpgPen) {
        self.commands.push(EpgPaintCommand::SetPen(pen));
    }

    fn draw_line(&mut self, p1: EpgPoint, p2: EpgPoint) {
        self.commands.push(EpgPaintCommand::DrawLine { p1, p2 });
    }

    fn draw_text(&mut self, rect: EpgRect, alignment: EpgAlignment, text: &str) {
        self.commands.push(EpgPaintCommand::DrawText {
            rect,
            alignment,
            text: text.to_string(),
        });
    }
}

/// EPG timeline ruler widget (`EPGRuler` in `EPGRuler.hpp` / `EPGRuler.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct EpgRuler {
    scale: f64,
    duration: i32,
    offset: i32,
    start_time: EpgDateTime,
    size: EpgSize,
    minimum_height: i32,
    maximum_height: i32,
    contents_margins: EpgMargins,
    palette: EpgPalette,
    needs_update: bool,
}

impl Default for EpgRuler {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl EpgRuler {
    /// Port of `EPGRuler::EPGRuler( QWidget* parent )`.
    ///
    /// Sets contents margins to `(0, 0, 0, 0)`, locks minimum/maximum height to `height`,
    /// initializes `offset = 0`, `scale = 1.0`, and leaves `start_time` invalid.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            scale: 1.0,
            duration: 0,
            offset: 0,
            start_time: EpgDateTime::invalid(),
            size: EpgSize::new(width, height),
            minimum_height: height,
            maximum_height: height,
            contents_margins: EpgMargins::new(0, 0, 0, 0),
            palette: EpgPalette::default(),
            needs_update: false,
        }
    }

    pub const fn scale(&self) -> f64 {
        self.scale
    }

    pub const fn duration(&self) -> i32 {
        self.duration
    }

    pub const fn offset(&self) -> i32 {
        self.offset
    }

    pub const fn start_time(&self) -> &EpgDateTime {
        &self.start_time
    }

    pub const fn width(&self) -> i32 {
        self.size.width
    }

    pub const fn height(&self) -> i32 {
        self.size.height
    }

    pub const fn minimum_height(&self) -> i32 {
        self.minimum_height
    }

    pub const fn maximum_height(&self) -> i32 {
        self.maximum_height
    }

    pub const fn contents_margins(&self) -> EpgMargins {
        self.contents_margins
    }

    pub const fn palette(&self) -> EpgPalette {
        self.palette
    }

    pub const fn needs_update(&self) -> bool {
        self.needs_update
    }

    pub fn clear_update_flag(&mut self) {
        self.needs_update = false;
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.size = EpgSize::new(width, height);
    }

    pub fn set_minimum_height(&mut self, h: i32) {
        self.minimum_height = h;
    }

    pub fn set_maximum_height(&mut self, h: i32) {
        self.maximum_height = h;
    }

    pub fn set_contents_margins(&mut self, margins: EpgMargins) {
        self.contents_margins = margins;
    }

    pub fn set_palette(&mut self, palette: EpgPalette) {
        self.palette = palette;
    }

    /// Port of `void EPGRuler::setScale( double scale )`.
    pub fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
        self.update();
    }

    /// Port of `void EPGRuler::setRange( const QDateTime& startTime, const QDateTime& endTime )`.
    pub fn set_range(&mut self, start_time: EpgDateTime, end_time: EpgDateTime) {
        if !start_time.is_valid() || !end_time.is_valid() {
            self.start_time = EpgDateTime::invalid();
        } else {
            self.start_time = start_time;
            self.duration = start_time.secs_to(&end_time) as i32;
        }
        self.update();
    }

    /// Port of `void EPGRuler::setOffset( int offset )`.
    pub fn set_offset(&mut self, offset: i32) {
        self.offset = offset;
        self.update();
    }

    fn update(&mut self) {
        self.needs_update = true;
    }

    /// Port of `void EPGRuler::paintEvent( QPaintEvent *event )` using an explicit `current_time`
    /// so rendering is deterministic and testable.
    pub fn paint_event<P: EpgPainter>(&self, painter: &mut P, current_time: EpgDateTime) {
        let margin = EpgSize::new(0, self.contents_margins.top);
        let header = EpgSize::new(0, self.maximum_height - self.contents_margins.top);
        let spacing = (self.scale * (SECONDS_PER_HOUR as f64)) as i32;

        if !self.start_time.is_valid() {
            painter.fallback_widget_paint();
            return;
        }

        // Guard against non-finite or zero/negative scale producing a non-advancing loop.
        if !self.scale.is_finite() || self.scale <= 0.0 || spacing <= 0 {
            return;
        }

        let offset_secs = ((self.offset as f64) / self.scale) as i64;
        let local_start_time = self.start_time.add_secs(offset_secs);

        let mut diff = local_start_time;
        if let Some(t) = local_start_time.time() {
            diff.set_time(EpgTime {
                hour: t.hour(),
                minute: 0,
                second: 0,
                millisecond: 0,
            });
        }

        let seconds_to_hour = local_start_time.secs_to(&diff) as i32;

        // Draw hour blocks, with right bound being hourmark.
        let mut here = EpgPoint::new(
            ((seconds_to_hour as f64) * self.scale) as i32,
            margin.height,
        );
        let mut previous = EpgPoint::new(-1, 0);
        let mut current = local_start_time
            .add_secs(seconds_to_hour as i64)
            .add_secs(-(SECONDS_PER_HOUR as i64));

        let start_date = self.start_time.date();

        while here.x < self.size.width.saturating_add(spacing) {
            let mut area = EpgRect::from_points(
                EpgPoint::new(previous.x + 1, margin.height),
                here,
            );
            area.adjust(0, 0, 0, header.height);

            let current_hour = current.time().map_or(0, |t| t.hour());
            let mut time_string = format!("{current_hour:02}h");
            // Show Day at midnight.
            if current_hour == 0
                && let Some(cur_date) = current.date()
            {
                time_string.push_str(&cur_date.format_day_header());
            }

            let fill_color = match (start_date, current.date()) {
                (Some(sd), Some(cd)) if sd.days_to(cd) % 2 == 0 => {
                    self.palette.color(EpgPaletteRole::Window)
                }
                _ => self.palette.color(EpgPaletteRole::Dark),
            };

            painter.fill_rect(area, fill_color);
            painter.draw_line(area.top_right(), area.bottom_right());
            painter.draw_text(area, EpgAlignment::AlignLeft, &time_string);

            previous = here;
            here.x = here.x.saturating_add(spacing);
            current = current.add_secs(SECONDS_PER_HOUR as i64);
        }

        // Draw current time line.
        if current_time.is_valid() {
            here.x = ((local_start_time.secs_to(&current_time) as f64) * self.scale) as i32;
            if here.x <= self.size.width && here.x >= 0 {
                painter.set_pen(EpgPen::new(EpgColor::rgba(
                    255,
                    0,
                    0,
                    CURRENT_TIME_MARKER_ALPHA,
                )));
                painter.draw_line(here, EpgPoint::new(here.x, here.y + header.height));
            }
        }
    }

    /// Convenience wrapper using `EpgDateTime::current_date_time()`, matching `QDateTime::currentDateTime()`.
    pub fn paint_event_now<P: EpgPainter>(&self, painter: &mut P) {
        self.paint_event(painter, EpgDateTime::current_date_time());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_and_range_validation() {
        let mut ruler = EpgRuler::new(800, 30);
        assert_eq!(ruler.scale(), 1.0);
        assert_eq!(ruler.offset(), 0);
        assert_eq!(ruler.minimum_height(), 30);
        assert_eq!(ruler.maximum_height(), 30);
        assert_eq!(ruler.contents_margins(), EpgMargins::new(0, 0, 0, 0));
        assert!(!ruler.start_time().is_valid());

        let start = EpgDateTime::try_from_ymd_hms(2025, 3, 15, 10, 0, 0).unwrap();
        let end = EpgDateTime::try_from_ymd_hms(2025, 3, 15, 14, 30, 0).unwrap();
        ruler.set_range(start, end);
        assert!(ruler.start_time().is_valid());
        assert_eq!(ruler.duration(), 4 * 3600 + 1800);
        assert!(ruler.needs_update());

        ruler.clear_update_flag();
        ruler.set_range(start, EpgDateTime::invalid());
        assert!(!ruler.start_time().is_valid());
        assert!(ruler.needs_update());
    }

    #[test]
    fn invalid_start_time_triggers_fallback_paint() {
        let ruler = EpgRuler::new(360, 24);
        let mut painter = RecordingPainter::new();
        ruler.paint_event(&mut painter, EpgDateTime::from_unix_secs(0));
        assert_eq!(painter.commands, vec![EpgPaintCommand::FallbackPaint]);
    }

    #[test]
    fn hour_blocks_midnight_label_and_alternating_palette() {
        let mut ruler = EpgRuler::new(500, 20);
        // Scale: 1/16 px/sec (0.0625, exact binary64 => 225 px per hour).
        ruler.set_scale(0.0625);
        let start = EpgDateTime::try_from_ymd_hms(2025, 1, 1, 23, 0, 0).unwrap();
        let end = EpgDateTime::try_from_ymd_hms(2025, 1, 2, 4, 0, 0).unwrap();
        ruler.set_range(start, end);

        let mut painter = RecordingPainter::new();
        let now = EpgDateTime::try_from_ymd_hms(2025, 1, 1, 23, 30, 0).unwrap();
        ruler.paint_event(&mut painter, now);

        let texts: Vec<(i32, i32, String)> = painter
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                EpgPaintCommand::DrawText { rect, text, .. } => {
                    Some((rect.x1, rect.x2, text.clone()))
                }
                _ => None,
            })
            .collect();

        // First block ends at x=0 (22h), then 23h (1..225), 00h Thu 02 (226..450), 01h (451..675).
        assert_eq!(texts[0].2, "22h");
        assert_eq!(texts[1].2, "23h");
        assert_eq!(texts[2].2, "00h Thu 02");
        assert_eq!(texts[3].2, "01h");

        // Day 0 (Jan 1) uses Window; Day 1 (Jan 2) uses Dark.
        let fills: Vec<EpgColor> = painter
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                EpgPaintCommand::FillRect { color, .. } => Some(*color),
                _ => None,
            })
            .collect();
        let pal = ruler.palette();
        assert_eq!(fills[0], pal.window); // 22h on Jan 1
        assert_eq!(fills[1], pal.window); // 23h on Jan 1
        assert_eq!(fills[2], pal.dark);   // 00h on Jan 2
        assert_eq!(fills[3], pal.dark);   // 01h on Jan 2

        // Current time marker at 23:30 => +1800s * 0.0625 = 112.5 => x=112, semi-transparent red.
        let marker_pen = painter.commands.iter().find_map(|cmd| match cmd {
            EpgPaintCommand::SetPen(pen) => Some(*pen),
            _ => None,
        });
        assert_eq!(marker_pen, Some(EpgPen::new(EpgColor::rgba(255, 0, 0, 128))));
        assert_eq!(
            painter.commands.last(),
            Some(&EpgPaintCommand::DrawLine {
                p1: EpgPoint::new(112, 0),
                p2: EpgPoint::new(112, 20),
            })
        );
    }

    #[test]
    fn offset_and_fractional_hour_alignment() {
        let mut ruler = EpgRuler::new(250, 25);
        // 0.0625 px/sec => 225 px/hour.
        ruler.set_scale(0.0625);
        let start = EpgDateTime::try_from_ymd_hms(2025, 6, 10, 12, 0, 0).unwrap();
        let end = EpgDateTime::try_from_ymd_hms(2025, 6, 10, 18, 0, 0).unwrap();
        ruler.set_range(start, end);
        // Offset by 45 px => 45 / 0.0625 = +720s (12 min) => localStartTime = 12:12:00.
        ruler.set_offset(45);

        let mut painter = RecordingPainter::new();
        // Current time before localStartTime => marker should not be drawn.
        let before = EpgDateTime::try_from_ymd_hms(2025, 6, 10, 12, 5, 0).unwrap();
        ruler.paint_event(&mut painter, before);

        assert!(!painter
            .commands
            .iter()
            .any(|c| matches!(c, EpgPaintCommand::SetPen(_))));

        // First visible block starting left of 0 covers 12h up to x = 180 (13:00 mark).
        let text_blocks: Vec<(i32, i32, &str)> = painter
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                EpgPaintCommand::DrawText { rect, text, .. } => {
                    Some((rect.x1, rect.x2, text.as_str()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(text_blocks[0], (0, -45, "11h"));
        assert_eq!(text_blocks[1], (-44, 180, "12h"));
        assert_eq!(text_blocks[2], (181, 405, "13h"));
    }

    #[test]
    fn vlc_tick_conversion_roundtrip() {
        let dt = EpgDateTime::try_from_ymd_hms(2025, 11, 20, 8, 15, 30).unwrap();
        let tick = dt.to_vlc_tick().unwrap();
        assert_eq!(EpgDateTime::from_vlc_tick(tick), dt);
    }
}
