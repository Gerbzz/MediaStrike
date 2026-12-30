//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/EPGChannels.cpp`
//! (with companion declarations from `EPGChannels.hpp` and `TRACKS_HEIGHT` from `EPGView.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2009-2010 VideoLAN
//! - Authors: Adrien Maglo <magsoft@videolan.org>
//! - Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

/// Vertical track height (in pixels) per EPG channel row, matching `TRACKS_HEIGHT` in `EPGView.hpp`.
pub const TRACKS_HEIGHT: i32 = 60;

/// Vertical baseline adjustment applied when drawing channel labels in `EPGChannels::paintEvent`.
pub const LABEL_Y_ADJUST: i32 = 4;

/// Widget content margins (`setContentsMargins`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct ContentsMargins {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Text alignment flags corresponding to Qt `Qt::AlignmentFlag` used by `EPGChannels`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TextAlignment {
    Left,
    Right,
    Center,
}

/// Lightweight representation of an `EPGProgram` consumed by `EPGChannels`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpgProgram {
    pub id: u32,
    pub source_id: u16,
    pub pos: usize,
    pub name: String,
}

impl EpgProgram {
    /// Creates a new program descriptor.
    pub fn new(id: u32, source_id: u16, pos: usize, name: impl Into<String>) -> Self {
        Self {
            id,
            source_id,
            pos,
            name: name.into(),
        }
    }

    /// Returns the program display name (`EPGProgram::getName`).
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Returns the vertical row position (`EPGProgram::getPosition`).
    pub fn get_position(&self) -> usize {
        self.pos
    }

    /// Sets the vertical row position (`EPGProgram::setPosition`).
    pub fn set_position(&mut self, pos: usize) {
        self.pos = pos;
    }

    /// Strict weak ordering comparator matching `EPGProgram::lessThan`.
    pub fn less_than(a: &Self, b: &Self) -> bool {
        a.pos < b.pos
    }

    /// Total ordering helper derived from `pos` for slice sorting.
    pub fn cmp_by_position(a: &Self, b: &Self) -> Ordering {
        a.pos.cmp(&b.pos)
    }
}

/// Font-metrics query interface matching `QFontMetrics::horizontalAdvance`.
pub trait FontMetrics {
    fn horizontal_advance(&self, text: &str) -> i32;
}

/// Deterministic fixed-width font metrics implementation.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct FixedWidthFontMetrics {
    pub char_width: i32,
}

impl FixedWidthFontMetrics {
    pub const fn new(char_width: i32) -> Self {
        Self { char_width }
    }
}

impl FontMetrics for FixedWidthFontMetrics {
    fn horizontal_advance(&self, text: &str) -> i32 {
        let count = text.chars().count();
        let width = i32::try_from(count).unwrap_or(i32::MAX);
        width.saturating_mul(self.char_width.max(0))
    }
}

/// Drawing commands emitted during `EPGChannels::paintEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaintCommand {
    DrawLine {
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
    },
    DrawText {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        alignment: TextAlignment,
        text: String,
    },
}

/// Abstract painter sink matching `QPainter` primitives used by `EPGChannels::paintEvent`.
pub trait EpgPainter {
    fn draw_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32);
    fn draw_text(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        alignment: TextAlignment,
        text: &str,
    );
}

/// In-memory painter that records all emitted `PaintCommand`s in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordingPainter {
    pub commands: Vec<PaintCommand>,
}

impl RecordingPainter {
    pub fn new() -> Self {
        Self::default()
    }
}

impl EpgPainter for RecordingPainter {
    fn draw_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        self.commands.push(PaintCommand::DrawLine { x1, y1, x2, y2 });
    }

    fn draw_text(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        alignment: TextAlignment,
        text: &str,
    ) {
        self.commands.push(PaintCommand::DrawText {
            x,
            y,
            width,
            height,
            alignment,
            text: text.to_owned(),
        });
    }
}

/// Strips a trailing `" [Program ...]` suffix when `" ["` occurs after index `0`,
/// matching `EPGChannels::paintEvent`:
/// `int i_idx_channel = text.lastIndexOf(" ["); if (i_idx_channel > 0) text = text.left(i_idx_channel);`
pub fn format_channel_label(name: &str) -> &str {
    match name.rfind(" [") {
        Some(idx) if idx > 0 => &name[..idx],
        _ => name,
    }
}

/// Pure-Rust state and rendering model for VLC's Qt `EPGChannels` widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpgChannels {
    epg_view_id: Option<u64>,
    offset: i32,
    programs_list: Vec<EpgProgram>,
    contents_margins: ContentsMargins,
    width: i32,
    height: i32,
    minimum_width: i32,
    dirty: bool,
    update_count: u64,
}

impl Default for EpgChannels {
    fn default() -> Self {
        Self::new(None)
    }
}

impl EpgChannels {
    /// Constructs a new `EpgChannels` widget state (`EPGChannels::EPGChannels`).
    pub fn new(epg_view_id: Option<u64>) -> Self {
        Self {
            epg_view_id,
            offset: 0,
            programs_list: Vec::new(),
            contents_margins: ContentsMargins::default(),
            width: 0,
            height: 0,
            minimum_width: 0,
            dirty: false,
            update_count: 0,
        }
    }

    /// Returns the associated `EPGView` handle identifier, if any.
    pub fn epg_view_id(&self) -> Option<u64> {
        self.epg_view_id
    }

    /// Returns the configured widget contents margins.
    pub fn contents_margins(&self) -> ContentsMargins {
        self.contents_margins
    }

    /// Sets the widget contents margins (`QWidget::setContentsMargins`).
    pub fn set_contents_margins(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        self.contents_margins = ContentsMargins {
            left,
            top,
            right,
            bottom,
        };
    }

    /// Returns the current widget viewport width.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Returns the current widget viewport height.
    pub fn height(&self) -> i32 {
        self.height
    }

    /// Updates the widget viewport size.
    pub fn set_size(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    /// Returns the widget minimum width (`QWidget::minimumWidth`).
    pub fn minimum_width(&self) -> i32 {
        self.minimum_width
    }

    /// Sets the widget minimum width (`QWidget::setMinimumWidth`).
    pub fn set_minimum_width(&mut self, minimum_width: i32) {
        self.minimum_width = minimum_width;
    }

    /// Returns the vertical scroll offset (`m_offset`).
    pub fn offset(&self) -> i32 {
        self.offset
    }

    /// Updates the vertical scroll offset and schedules a repaint (`EPGChannels::setOffset`).
    pub fn set_offset(&mut self, offset: i32) {
        self.offset = offset;
        self.update();
    }

    /// Returns the sorted list of registered EPG programs (`programsList`).
    pub fn programs(&self) -> &[EpgProgram] {
        &self.programs_list
    }

    /// Registers a program if not already present, sorts by `EPGProgram::lessThan`,
    /// and schedules a repaint (`EPGChannels::addProgram`).
    pub fn add_program(&mut self, program: EpgProgram) {
        if !self.programs_list.contains(&program) {
            self.programs_list.push(program);
            self.programs_list.sort_by(EpgProgram::cmp_by_position);
            self.update();
        }
    }

    /// Clears all programs and schedules a repaint (`EPGChannels::reset`).
    pub fn reset(&mut self) {
        self.programs_list.clear();
        self.update();
    }

    /// Marks the widget dirty and increments the update counter (`QWidget::update`).
    pub fn update(&mut self) {
        self.dirty = true;
        self.update_count = self.update_count.saturating_add(1);
    }

    /// Returns whether a repaint has been requested since the last `paint_event`.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Returns how many times `update()` has been invoked.
    pub fn update_count(&self) -> u64 {
        self.update_count
    }

    /// Computes the vertical coordinate for row `index`:
    /// `- m_offset + ( index + 0.5 ) * TRACKS_HEIGHT - 4`.
    pub fn compute_label_y(&self, index: usize) -> i32 {
        let y = -(self.offset as f64)
            + (index as f64 + 0.5) * (TRACKS_HEIGHT as f64)
            - (LABEL_Y_ADJUST as f64);
        y as i32
    }

    /// Renders the top border and channel labels (`EPGChannels::paintEvent`),
    /// expanding `minimum_width` if any label exceeds `self.width()`.
    pub fn paint_event<P: EpgPainter, M: FontMetrics>(&mut self, painter: &mut P, metrics: &M) {
        self.dirty = false;

        let w = self.width;
        let h = self.height;

        /* Draw the top line. */
        painter.draw_line(0, 0, w - 1, 0);

        for (i, program) in self.programs_list.iter().enumerate() {
            let text = format_channel_label(program.get_name());
            let y = self.compute_label_y(i);

            painter.draw_text(0, y, w, h, TextAlignment::Left, text);

            let text_width = metrics.horizontal_advance(text);
            if w < text_width {
                self.minimum_width = text_width;
            }
        }
    }

    /// Convenience helper that runs `paint_event` into a `RecordingPainter`.
    pub fn render_commands<M: FontMetrics>(&mut self, metrics: &M) -> Vec<PaintCommand> {
        let mut painter = RecordingPainter::new();
        self.paint_event(&mut painter, metrics);
        painter.commands
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_defaults_and_offset_update() {
        let mut channels = EpgChannels::new(Some(42));
        assert_eq!(channels.epg_view_id(), Some(42));
        assert_eq!(channels.offset(), 0);
        assert_eq!(channels.contents_margins(), ContentsMargins::default());
        assert!(channels.programs().is_empty());
        assert!(!channels.is_dirty());
        assert_eq!(channels.update_count(), 0);

        channels.set_offset(35);
        assert_eq!(channels.offset(), 35);
        assert!(channels.is_dirty());
        assert_eq!(channels.update_count(), 1);
    }

    #[test]
    fn add_program_deduplicates_sorts_and_resets() {
        let mut channels = EpgChannels::new(None);
        let p2 = EpgProgram::new(2, 102, 2, "Channel Two [Program 2]");
        let p0 = EpgProgram::new(1, 101, 0, "Channel Zero [Program 1]");
        let p1 = EpgProgram::new(3, 103, 1, "Channel One");

        channels.add_program(p2.clone());
        channels.add_program(p0.clone());
        channels.add_program(p1.clone());
        assert_eq!(channels.update_count(), 3);

        // Duplicate insertion is ignored and does not trigger update().
        channels.add_program(p0.clone());
        assert_eq!(channels.update_count(), 3);

        assert_eq!(channels.programs(), &[p0, p1, p2]);

        channels.reset();
        assert!(channels.programs().is_empty());
        assert_eq!(channels.update_count(), 4);
    }

    #[test]
    fn format_channel_label_matches_last_index_gt_zero_rule() {
        assert_eq!(
            format_channel_label("BBC One [Program 101]"),
            "BBC One"
        );
        assert_eq!(
            format_channel_label("News [HD] [Program 7]"),
            "News [HD]"
        );
        // Index 0 must NOT be stripped (matching `i_idx_channel > 0`).
        assert_eq!(
            format_channel_label(" [Program 99]"),
            " [Program 99]"
        );
        assert_eq!(format_channel_label("Plain Channel"), "Plain Channel");
    }

    #[test]
    fn paint_event_emits_top_line_labels_and_updates_minimum_width() {
        let mut channels = EpgChannels::new(None);
        channels.set_size(100, 240);
        channels.set_offset(10);
        channels.add_program(EpgProgram::new(1, 10, 0, "Arte [Program 1]"));
        channels.add_program(EpgProgram::new(2, 20, 1, "VeryLongChannelName [Program 2]"));

        let metrics = FixedWidthFontMetrics::new(10);
        let cmds = channels.render_commands(&metrics);

        assert!(!channels.is_dirty());
        assert_eq!(
            cmds,
            vec![
                PaintCommand::DrawLine {
                    x1: 0,
                    y1: 0,
                    x2: 99,
                    y2: 0,
                },
                PaintCommand::DrawText {
                    x: 0,
                    // -10 + (0 + 0.5) * 60 - 4 = 16
                    y: 16,
                    width: 100,
                    height: 240,
                    alignment: TextAlignment::Left,
                    text: "Arte".to_string(),
                },
                PaintCommand::DrawText {
                    x: 0,
                    // -10 + (1 + 0.5) * 60 - 4 = 76
                    y: 76,
                    width: 100,
                    height: 240,
                    alignment: TextAlignment::Left,
                    text: "VeryLongChannelName".to_string(),
                },
            ]
        );
        // "VeryLongChannelName" is 19 chars * 10 px = 190 > 100.
        assert_eq!(channels.minimum_width(), 190);
    }
}
