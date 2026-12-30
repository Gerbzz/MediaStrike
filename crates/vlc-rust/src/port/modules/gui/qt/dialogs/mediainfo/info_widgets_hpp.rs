//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/mediainfo/info_widgets.hpp`
//! (and the `VLCStatsView` widget contract defined therein).
//!
//! Provenance: Upstream `modules/gui/qt/dialogs/mediainfo/info_widgets.hpp`
//! Copyright (C) 2013 the VideoLAN team — licensed under GPL-2.0-or-later.

use crate::prelude::*;

/// Number of recent bitrate samples retained along the X axis (`STATS_LENGTH`).
pub const STATS_LENGTH: usize = 60;

/// Initial sample aggregation factor for the historical bitrate graph.
pub const DEFAULT_BLOCK_SIZE: u32 = 4;

/// Number of horizontal reference rulers drawn across the stats view.
pub const RULER_COUNT: usize = 3;

/// RGBA color value mirroring `QColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl QColor {
    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
}

/// 2D floating-point coordinate mirroring `QPointF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QPointF {
    pub x: f64,
    pub y: f64,
}

impl QPointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D line segment mirroring `QLineF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QLineF {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl QLineF {
    pub const fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self { x1, y1, x2, y2 }
    }

    pub fn is_null(&self) -> bool {
        self.x1 == self.x2 && self.y1 == self.y2 && self.x1 == 0.0 && self.y1 == 0.0
    }

    pub fn bounding_rect(&self) -> QRectF {
        let min_x = self.x1.min(self.x2);
        let max_x = self.x1.max(self.x2);
        let min_y = self.y1.min(self.y2);
        let max_y = self.y1.max(self.y2);
        QRectF::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }
}

/// 2D axis-aligned bounding rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QRectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl QRectF {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 && self.height <= 0.0
    }

    pub const fn left(&self) -> f64 {
        self.x
    }

    pub const fn top(&self) -> f64 {
        self.y
    }

    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    pub const fn width(&self) -> f64 {
        self.width
    }

    pub const fn height(&self) -> f64 {
        self.height
    }

    pub fn set_right(&mut self, pos: f64) {
        self.width = pos - self.x;
    }

    pub fn united(&self, other: &Self) -> Self {
        if self.is_empty() {
            return *other;
        }
        if other.is_empty() {
            return *self;
        }
        let left = self.left().min(other.left());
        let top = self.top().min(other.top());
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Self::new(left, top, right - left, bottom - top)
    }
}

/// Closed or open polygon point list mirroring `QPolygonF`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QPolygonF {
    pub points: Vec<QPointF>,
}

impl QPolygonF {
    pub const fn new() -> Self {
        Self { points: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }

    pub fn push(&mut self, pt: QPointF) {
        self.points.push(pt);
    }

    pub fn insert(&mut self, index: usize, pt: QPointF) {
        self.points.insert(index, pt);
    }

    pub fn remove(&mut self, index: usize) -> QPointF {
        self.points.remove(index)
    }

    pub fn bounding_rect(&self) -> QRectF {
        let Some(first) = self.points.first() else {
            return QRectF::default();
        };
        let mut min_x = first.x;
        let mut max_x = first.x;
        let mut min_y = first.y;
        let mut max_y = first.y;
        for p in &self.points[1..] {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        QRectF::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }
}

/// Stroke style mirroring `Qt::PenStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PenStyle {
    #[default]
    NoPen,
    SolidLine,
    DotLine,
}

/// Stroke definition mirroring `QPen`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QPen {
    pub style: PenStyle,
    pub color: QColor,
    pub cosmetic: bool,
}

impl QPen {
    pub const fn no_pen() -> Self {
        Self {
            style: PenStyle::NoPen,
            color: QColor::from_rgba(0, 0, 0, 0),
            cosmetic: false,
        }
    }

    pub const fn new(style: PenStyle, color: QColor, cosmetic: bool) -> Self {
        Self { style, color, cosmetic }
    }
}

/// Fill brush definition mirroring `QBrush`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QBrush {
    pub color: Option<QColor>,
}

impl QBrush {
    pub const fn from_color(color: QColor) -> Self {
        Self { color: Some(color) }
    }
}

/// Graphics scene polygon item mirroring `QGraphicsPolygonItem`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QGraphicsPolygonItem {
    pub polygon: QPolygonF,
    pub pen: QPen,
    pub brush: QBrush,
}

impl QGraphicsPolygonItem {
    pub fn new(polygon: QPolygonF, pen: QPen, brush: QBrush) -> Self {
        Self { polygon, pen, brush }
    }

    pub fn set_polygon(&mut self, polygon: QPolygonF) {
        self.polygon = polygon;
    }

    pub fn polygon(&self) -> &QPolygonF {
        &self.polygon
    }
}

/// Graphics scene line item mirroring `QGraphicsLineItem`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QGraphicsLineItem {
    pub line: QLineF,
    pub pen: QPen,
}

impl QGraphicsLineItem {
    pub const fn new(line: QLineF, pen: QPen) -> Self {
        Self { line, pen }
    }

    pub fn set_line(&mut self, line: QLineF) {
        self.line = line;
    }

    pub const fn line(&self) -> &QLineF {
        &self.line
    }
}

/// Graphics scene state mirroring `QGraphicsScene` configuration for `VLCStatsView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QGraphicsScene {
    pub scene_rect: QRectF,
}

/// Real-time and historical bitrate graph widget (`class VLCStatsView : public QGraphicsView`).
///
/// Tracks two filled polygons:
/// - `totalbitrate_shape`: sliding window of the latest [`STATS_LENGTH`] instantaneous values
/// - `history_shape`: adaptive power-of-2 downsampled long-term bitrate history
///
/// and three dotted horizontal scale rulers (`rulers`).
#[derive(Debug, Clone, PartialEq)]
pub struct VLCStatsView {
    pub view_scene: QGraphicsScene,
    pub totalbitrate_shape: QGraphicsPolygonItem,
    pub history_shape: QGraphicsPolygonItem,
    pub rulers: [QGraphicsLineItem; RULER_COUNT],
    pub historymergepointer: u32,
    pub blocksize: u32,
    pub valuesaccumulator: f32,
    pub valuesaccumulatorcount: u32,
    pub scale_x: f64,
    pub scale_y: f64,
    pub viewport_rect: QRectF,
}

impl Default for VLCStatsView {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCStatsView {
    /// Constructs a new `VLCStatsView` with inverted Y axis (`scale(1.0, -1.0)`),
    /// default history/total brushes, dotted cosmetic rulers, and reset state.
    pub fn new() -> Self {
        let history_color = QColor::from_rgba(0, 0, 0, 255);
        let total_color = QColor::from_rgba(237, 109, 0, 160);
        let ruler_pen = QPen::new(PenStyle::DotLine, QColor::from_rgb(33, 33, 33), true);

        let mut view = Self {
            view_scene: QGraphicsScene::default(),
            totalbitrate_shape: QGraphicsPolygonItem::new(
                QPolygonF::new(),
                QPen::no_pen(),
                QBrush::from_color(total_color),
            ),
            history_shape: QGraphicsPolygonItem::new(
                QPolygonF::new(),
                QPen::no_pen(),
                QBrush::from_color(history_color),
            ),
            rulers: [
                QGraphicsLineItem::new(QLineF::default(), ruler_pen),
                QGraphicsLineItem::new(QLineF::default(), ruler_pen),
                QGraphicsLineItem::new(QLineF::default(), ruler_pen),
            ],
            historymergepointer: 0,
            blocksize: DEFAULT_BLOCK_SIZE,
            valuesaccumulator: 0.0,
            valuesaccumulatorcount: 0,
            scale_x: 1.0,
            scale_y: -1.0,
            viewport_rect: QRectF::default(),
        };
        view.reset();
        view
    }

    /// Resets all accumulated samples, merge pointers, and polygon shapes.
    pub fn reset(&mut self) {
        self.historymergepointer = 0;
        self.blocksize = DEFAULT_BLOCK_SIZE;
        self.valuesaccumulator = 0.0;
        self.valuesaccumulatorcount = 0;
        self.history_shape.set_polygon(QPolygonF::new());
        self.totalbitrate_shape.set_polygon(QPolygonF::new());
        self.view_scene.scene_rect = QRectF::default();
        self.viewport_rect = QRectF::default();
    }

    /// Appends a new instantaneous bitrate sample (in raw units, scaled by `1 / 1000`),
    /// updates both the recent window and historical polygon, fits the viewport, and
    /// recomputes horizontal ruler positions.
    pub fn add_value(&mut self, value: f32) {
        let value = value / 1000.0;

        let shape = &mut self.totalbitrate_shape.polygon;
        if shape.len() > STATS_LENGTH + 2 {
            shape.remove(1);
            let limit = (STATS_LENGTH + 2).min(shape.len());
            for i in 1..limit {
                shape.points[i].x = (i - 1) as f64;
            }
        }

        let count = shape.len();
        if count == 0 {
            shape.push(QPointF::new(0.0, 0.0));
            shape.push(QPointF::new(count as f64, 0.0));
        }

        let insert_idx = shape.len().saturating_sub(1);
        shape.insert(insert_idx, QPointF::new(count as f64, value as f64));
        if let Some(last) = shape.points.last_mut() {
            last.x = count as f64;
        }

        self.add_history_value(value);

        let mut maxsizes = self.items_bounding_rect();
        maxsizes.set_right(STATS_LENGTH as f64);
        self.view_scene.scene_rect = maxsizes;
        self.viewport_rect = maxsizes;
        self.draw_rulers(&maxsizes);
    }

    /// Computes the bounding rectangle of all populated items in the scene.
    pub fn items_bounding_rect(&self) -> QRectF {
        let mut rect = QRectF::default();
        if !self.history_shape.polygon.is_empty() {
            rect = rect.united(&self.history_shape.polygon.bounding_rect());
        }
        if !self.totalbitrate_shape.polygon.is_empty() {
            rect = rect.united(&self.totalbitrate_shape.polygon.bounding_rect());
        }
        for ruler in &self.rulers {
            if !ruler.line.is_null() {
                rect = rect.united(&ruler.line.bounding_rect());
            }
        }
        rect
    }

    /// Returns the vertices of the recent-bitrate polygon.
    pub fn totalbitrate_points(&self) -> &[QPointF] {
        &self.totalbitrate_shape.polygon.points
    }

    /// Returns the vertices of the downsampled history polygon.
    pub fn history_points(&self) -> &[QPointF] {
        &self.history_shape.polygon.points
    }

    /// Returns references to the three horizontal ruler lines.
    pub fn ruler_lines(&self) -> [&QLineF; RULER_COUNT] {
        [&self.rulers[0].line, &self.rulers[1].line, &self.rulers[2].line]
    }

    fn add_history_value(&mut self, value: f32) {
        let mut do_insert = false;
        let mut next_blocksize = self.blocksize;
        let shape = &mut self.history_shape.polygon;
        let count = shape.len();
        if count == 0 {
            shape.push(QPointF::new(0.0, 0.0));
            shape.push(QPointF::new(count as f64, 0.0));
        }

        if self.blocksize > 0 {
            self.valuesaccumulator += value / (self.blocksize as f32);
            self.valuesaccumulatorcount += 1;

            if self.valuesaccumulatorcount == self.blocksize {
                self.valuesaccumulator = 0.0;
                self.valuesaccumulatorcount = 0;
                do_insert = true;
            }
        }

        if do_insert {
            if count > STATS_LENGTH + 2 {
                let p1 = self.historymergepointer as usize + 1;
                let p2 = self.historymergepointer as usize + 2;
                if p2 < shape.len() {
                    let y = (shape.points[p1].y + shape.points[p2].y) / 2.0;
                    shape.remove(p2);
                    shape.points[p1].y = y;
                    let limit = (STATS_LENGTH + 2).min(shape.len());
                    for i in p1..limit {
                        shape.points[i].x = (i - 1) as f64;
                    }
                    self.historymergepointer += 1;
                    if self.historymergepointer > (STATS_LENGTH as u32 - 1) {
                        self.historymergepointer = 0;
                        next_blocksize = self.blocksize.saturating_mul(2).max(1);
                    }
                }
            }

            let insert_idx = shape.len().saturating_sub(1);
            shape.insert(insert_idx, QPointF::new(count as f64, value as f64));
            if let Some(last) = shape.points.last_mut() {
                last.x = count as f64;
            }
        } else if let Some(last) = shape.points.last_mut() {
            last.x = count.saturating_sub(1) as f64;
        }

        self.blocksize = next_blocksize;
    }

    fn draw_rulers(&mut self, maxsizes: &QRectF) {
        let mut height = (maxsizes.height() as f32) * 1000.0;
        let mut texp: u32 = 0;
        while height.is_finite() && height > 1.0 && texp < 38 {
            height /= 10.0;
            texp += 1;
        }
        let mut scaled = 1.0_f32;
        for _ in 0..texp {
            scaled *= 10.0;
        }
        for i in 0..RULER_COUNT {
            let y = ((scaled / 5.0) * ((i + 1) as f32) / 1000.0) as f64;
            self.rulers[i].set_line(QLineF::new(0.0, y, STATS_LENGTH as f64, y));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_and_reset_initialize_expected_defaults() {
        let mut view = VLCStatsView::new();
        assert_eq!(view.scale_x, 1.0);
        assert_eq!(view.scale_y, -1.0);
        assert_eq!(view.blocksize, DEFAULT_BLOCK_SIZE);
        assert_eq!(view.historymergepointer, 0);
        assert_eq!(view.valuesaccumulator, 0.0);
        assert_eq!(view.valuesaccumulatorcount, 0);
        assert!(view.totalbitrate_points().is_empty());
        assert!(view.history_points().is_empty());

        view.add_value(5000.0);
        assert!(!view.totalbitrate_points().is_empty());
        view.reset();
        assert!(view.totalbitrate_points().is_empty());
        assert!(view.history_points().is_empty());
        assert_eq!(view.blocksize, DEFAULT_BLOCK_SIZE);
        assert_eq!(view.valuesaccumulatorcount, 0);
    }

    #[test]
    fn add_value_caps_totalbitrate_window_and_updates_rulers() {
        let mut view = VLCStatsView::new();
        for i in 1..=80 {
            view.add_value((i * 100) as f32);
        }

        // Window retains at most STATS_LENGTH + 3 vertices (start, STATS_LENGTH+1 samples, end)
        assert_eq!(view.totalbitrate_points().len(), STATS_LENGTH + 3);
        assert_eq!(view.viewport_rect.right(), STATS_LENGTH as f64);

        let rulers = view.ruler_lines();
        assert!(rulers[0].y1 > 0.0);
        assert!(rulers[1].y1 > rulers[0].y1);
        assert!(rulers[2].y1 > rulers[1].y1);
        assert_eq!(rulers[0].x2, STATS_LENGTH as f64);
    }

    #[test]
    fn history_aggregates_and_doubles_blocksize_under_long_stream() {
        let mut view = VLCStatsView::new();
        // Feed enough samples to trigger initial blocksize=4 insertions and wrap historymergepointer
        for i in 0..(4 * (STATS_LENGTH + 65)) {
            view.add_value(((i % 10) + 1) as f32 * 1000.0);
        }

        assert!(view.blocksize > DEFAULT_BLOCK_SIZE);
        assert_eq!(view.history_points().len(), STATS_LENGTH + 3);
    }

    #[test]
    fn zero_and_non_finite_values_do_not_hang_rulers() {
        let mut view = VLCStatsView::new();
        view.add_value(0.0);
        assert!((view.ruler_lines()[0].y1 - 0.0002).abs() < 1e-6);
        view.add_value(f32::INFINITY);
        assert_eq!(view.rulers.len(), RULER_COUNT);
    }
}
