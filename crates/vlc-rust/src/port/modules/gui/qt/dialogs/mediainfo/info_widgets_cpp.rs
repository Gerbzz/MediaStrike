//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/mediainfo/info_widgets.cpp`
//! (and matching declarations from `info_widgets.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2013 the VideoLAN team.
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (`GPL-2.0-or-later`).

#[allow(unused_imports)]
use crate::prelude::*;

/// Maximum number of samples retained in the rolling bitrate and history graphs (`STATS_LENGTH`).
pub const STATS_LENGTH: usize = 60;

/// Number of horizontal scale ruler lines rendered across the stats view.
pub const RULER_COUNT: usize = 3;

/// Initial sample aggregation block size for the full-history downsampling curve.
pub const INITIAL_BLOCK_SIZE: u32 = 4;

/// Maximum decimal exponent iterations in `draw_rulers` to prevent non-termination on non-finite inputs.
const MAX_RULER_TEXP: i32 = 38;

/// RGBA color matching Qt `QColor` parameters in `VLCStatsView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Formats the RGB components as `#rrggbb`, matching `QColor::name()`.
    pub fn name(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// History curve fill color: `QColor(0, 0, 0, 255)`.
pub const HISTORY_COLOR: RgbaColor = RgbaColor::new(0, 0, 0, 255);

/// Total bitrate curve fill color: `QColor(237, 109, 0, 160)`.
pub const TOTAL_BITRATE_COLOR: RgbaColor = RgbaColor::new(237, 109, 0, 160);

/// Ruler dotted pen color: `QColor(33, 33, 33)`.
pub const RULER_COLOR: RgbaColor = RgbaColor::new(33, 33, 33, 255);

/// Formats an HTML colored label string matching the upstream `ADD_LABEL` macro.
pub fn format_colored_label(color: RgbaColor, text: &str) -> String {
    format!("<font color=\"{}\">{}</font>", color.name(), text)
}

/// 2D floating-point point mirroring `QPointF`.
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

/// 2D floating-point line segment mirroring `QLineF`.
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

/// 2D floating-point axis-aligned rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct RectF {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl RectF {
    pub const fn new(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn width(self) -> f64 {
        self.right - self.left
    }

    pub fn height(self) -> f64 {
        self.bottom - self.top
    }

    pub fn set_right(&mut self, right: f64) {
        self.right = right;
    }
}

/// Pure-Rust representation of `VLCStatsView` from `info_widgets.cpp` / `info_widgets.hpp`.
///
/// Tracks both the recent rolling bitrate polygon (`STATS_LENGTH` window) and a
/// power-of-two downsampled historical polygon, together with three adaptive
/// decimal ruler lines.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcStatsView {
    history_shape: Vec<PointF>,
    total_bitrate_shape: Vec<PointF>,
    rulers: [LineF; RULER_COUNT],
    viewport_rect: RectF,
    y_scale: f64,
    history_merge_pointer: usize,
    block_size: u32,
    values_accumulator: f32,
    values_accumulator_count: u32,
}

impl Default for VlcStatsView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcStatsView {
    /// Creates a new `VlcStatsView` initialized with an inverted Y axis (`scale(1.0, -1.0)`),
    /// reset history state, and zeroed ruler lines.
    pub fn new() -> Self {
        let mut view = Self {
            history_shape: Vec::new(),
            total_bitrate_shape: Vec::new(),
            rulers: [LineF::default(); RULER_COUNT],
            viewport_rect: RectF::default(),
            y_scale: -1.0,
            history_merge_pointer: 0,
            block_size: INITIAL_BLOCK_SIZE,
            values_accumulator: 0.0,
            values_accumulator_count: 0,
        };
        view.reset();
        view
    }

    /// Resets the stats polygons and history aggregation state (`VLCStatsView::reset`).
    pub fn reset(&mut self) {
        self.history_merge_pointer = 0;
        self.block_size = INITIAL_BLOCK_SIZE;
        self.values_accumulator = 0.0;
        self.values_accumulator_count = 0;
        self.history_shape.clear();
        self.total_bitrate_shape.clear();
    }

    /// Appends a new raw bitrate/stat sample (`VLCStatsView::addValue`), scaling by `1 / 1000`,
    /// updating both the rolling window and the downsampled history, fitting the viewport,
    /// and recalculating the three horizontal rulers.
    pub fn add_value(&mut self, value: f32) {
        let value = value / 1000.0;

        if self.total_bitrate_shape.len() > STATS_LENGTH + 2 {
            self.total_bitrate_shape.remove(1);
            for i in 1..(STATS_LENGTH + 2) {
                self.total_bitrate_shape[i].x = (i - 1) as f64;
            }
        }

        let count = self.total_bitrate_shape.len();
        if count == 0 {
            self.total_bitrate_shape.push(PointF::new(0.0, 0.0));
            self.total_bitrate_shape.push(PointF::new(count as f64, 0.0));
        }

        let insert_idx = self.total_bitrate_shape.len() - 1;
        self.total_bitrate_shape
            .insert(insert_idx, PointF::new(count as f64, value as f64));
        if let Some(last) = self.total_bitrate_shape.last_mut() {
            last.x = count as f64;
        }

        self.add_history_value(value);

        let mut maxsizes = self.items_bounding_rect();
        maxsizes.set_right(STATS_LENGTH as f64);
        self.viewport_rect = maxsizes;
        self.draw_rulers(&maxsizes);
    }

    /// Computes the three horizontal scale ruler lines (`VLCStatsView::drawRulers`).
    fn draw_rulers(&mut self, maxsizes: &RectF) {
        let mut height = (maxsizes.height() as f32) * 1000.0;
        let mut texp: i32 = 0;
        if height.is_finite() {
            while height > 1.0 && texp < MAX_RULER_TEXP {
                height /= 10.0;
                texp += 1;
            }
        }
        height = 1.0;
        while texp > 0 {
            texp -= 1;
            height *= 10.0;
        }
        for i in 0..RULER_COUNT {
            let y = (height / 5.0) * ((i + 1) as f32) / 1000.0;
            self.rulers[i] = LineF::new(0.0, y as f64, STATS_LENGTH as f64, y as f64);
        }
    }

    /// Appends a scaled value to the full-history downsampled polygon (`VLCStatsView::addHistoryValue`).
    ///
    /// Aggregates `block_size` samples before committing a point, and when capacity exceeds
    /// `STATS_LENGTH + 2`, pairwise-merges adjacent older points and doubles `block_size`.
    fn add_history_value(&mut self, value: f32) {
        let mut do_insert = false;
        let mut next_block_size = self.block_size;
        let count = self.history_shape.len();
        if count == 0 {
            self.history_shape.push(PointF::new(0.0, 0.0));
            self.history_shape.push(PointF::new(count as f64, 0.0));
        }

        self.values_accumulator += value / (self.block_size as f32);
        self.values_accumulator_count += 1;

        if self.values_accumulator_count == self.block_size {
            self.values_accumulator = 0.0;
            self.values_accumulator_count = 0;
            do_insert = true;
        }

        if do_insert {
            if count > STATS_LENGTH + 2 {
                let idx1 = self.history_merge_pointer + 1;
                let idx2 = self.history_merge_pointer + 2;
                let y = ((self.history_shape[idx1].y as f32)
                    + (self.history_shape[idx2].y as f32))
                    / 2.0;

                self.history_shape.remove(idx2);
                self.history_shape[idx1].y = y as f64;
                for i in idx1..(STATS_LENGTH + 2) {
                    self.history_shape[i].x = (i - 1) as f64;
                }
                self.history_merge_pointer += 1;
                if self.history_merge_pointer > STATS_LENGTH - 1 {
                    self.history_merge_pointer = 0;
                    next_block_size = self.block_size.saturating_mul(2);
                }
            }

            let insert_idx = self.history_shape.len() - 1;
            self.history_shape
                .insert(insert_idx, PointF::new(count as f64, value as f64));
            if let Some(last) = self.history_shape.last_mut() {
                last.x = count as f64;
            }
        } else if let Some(last) = self.history_shape.last_mut() {
            last.x = (count as isize - 1) as f64;
        }

        self.block_size = next_block_size;
    }

    /// Computes the combined bounding rectangle of all scene items (`scene()->itemsBoundingRect()`).
    pub fn items_bounding_rect(&self) -> RectF {
        let mut has_point = false;
        let mut min_x = 0.0_f64;
        let mut max_x = 0.0_f64;
        let mut min_y = 0.0_f64;
        let mut max_y = 0.0_f64;

        let mut include = |x: f64, y: f64| {
            if !has_point {
                min_x = x;
                max_x = x;
                min_y = y;
                max_y = y;
                has_point = true;
            } else {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        };

        for p in &self.history_shape {
            include(p.x, p.y);
        }
        for p in &self.total_bitrate_shape {
            include(p.x, p.y);
        }
        for r in &self.rulers {
            if r.x1 != 0.0 || r.y1 != 0.0 || r.x2 != 0.0 || r.y2 != 0.0 {
                include(r.x1, r.y1);
                include(r.x2, r.y2);
            }
        }

        if has_point {
            RectF::new(min_x, min_y, max_x, max_y)
        } else {
            RectF::default()
        }
    }

    pub fn history_shape(&self) -> &[PointF] {
        &self.history_shape
    }

    pub fn total_bitrate_shape(&self) -> &[PointF] {
        &self.total_bitrate_shape
    }

    pub fn rulers(&self) -> &[LineF; RULER_COUNT] {
        &self.rulers
    }

    pub fn viewport_rect(&self) -> RectF {
        self.viewport_rect
    }

    pub fn y_scale(&self) -> f64 {
        self.y_scale
    }

    pub fn history_merge_pointer(&self) -> usize {
        self.history_merge_pointer
    }

    pub fn block_size(&self) -> u32 {
        self.block_size
    }

    pub fn values_accumulator(&self) -> f32 {
        self.values_accumulator
    }

    pub fn values_accumulator_count(&self) -> u32 {
        self.values_accumulator_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_and_reset() {
        let mut view = VlcStatsView::new();
        assert_eq!(view.y_scale(), -1.0);
        assert_eq!(view.block_size(), INITIAL_BLOCK_SIZE);
        assert_eq!(view.history_merge_pointer(), 0);
        assert!(view.history_shape().is_empty());
        assert!(view.total_bitrate_shape().is_empty());

        view.add_value(2_500.0);
        assert!(!view.total_bitrate_shape().is_empty());
        assert!(!view.history_shape().is_empty());

        view.reset();
        assert_eq!(view.block_size(), INITIAL_BLOCK_SIZE);
        assert_eq!(view.history_merge_pointer(), 0);
        assert_eq!(view.values_accumulator(), 0.0);
        assert_eq!(view.values_accumulator_count(), 0);
        assert!(view.history_shape().is_empty());
        assert!(view.total_bitrate_shape().is_empty());
    }

    #[test]
    fn rolling_window_caps_at_stats_length_and_draws_rulers() {
        let mut view = VlcStatsView::new();
        for i in 1..=80 {
            view.add_value((i as f32) * 100.0);
        }

        // Upstream caps total_bitrate_shape to STATS_LENGTH + 3 after inserting past STATS_LENGTH + 2.
        assert_eq!(view.total_bitrate_shape().len(), STATS_LENGTH + 3);
        assert_eq!(view.viewport_rect().right, STATS_LENGTH as f64);

        // Peak value is 8000 -> scaled 8.0, so height * 1000 = 8000 -> next power of 10 is 10000.
        let rulers = view.rulers();
        assert!((rulers[0].y1 - 2.0).abs() < 1e-5);
        assert!((rulers[1].y1 - 4.0).abs() < 1e-5);
        assert!((rulers[2].y1 - 6.0).abs() < 1e-5);
        assert_eq!(rulers[0].x1, 0.0);
        assert_eq!(rulers[0].x2, STATS_LENGTH as f64);
    }

    #[test]
    fn history_merges_and_doubles_block_size() {
        let mut view = VlcStatsView::new();
        // 4 samples per history insert initially:
        // First 61 inserts (244 samples) fill up to count == 62, 62nd insert reaches 63.
        // Next 60 inserts (240 samples) advance history_merge_pointer 0..60 and double block_size to 8.
        let total_samples = (61 + 60) * 4 + 4;
        for i in 0..total_samples {
            view.add_value(1_000.0 + (i as f32));
        }

        assert_eq!(view.block_size(), INITIAL_BLOCK_SIZE * 2);
        assert_eq!(view.history_merge_pointer(), 0);
        assert!(view.history_shape().len() <= STATS_LENGTH + 3);
    }

    #[test]
    fn color_label_formatting_matches_macro() {
        assert_eq!(TOTAL_BITRATE_COLOR.name(), "#ed6d00");
        assert_eq!(
            format_colored_label(HISTORY_COLOR, "History"),
            "<font color=\"#000000\">History</font>"
        );
    }
}
