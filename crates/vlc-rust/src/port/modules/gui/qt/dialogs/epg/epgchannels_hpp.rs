//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/EPGChannels.hpp`.
//!
//! Original copyright and license provenance:
//! - Copyright © 2009-2010 VideoLAN
//! - Authors: Adrien Maglo <magsoft@videolan.org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream `EPGChannels.hpp`).
//!
//! Declares the `EPGChannels` widget header model: channel list tracking,
//! vertical scroll offset state, program insertion/sorting/reset slots, and
//! paint-event channel label layout.

use crate::prelude::*;

/// Default vertical track height in pixels matching `TRACKS_HEIGHT` in `EPGView.hpp`.
pub const TRACKS_HEIGHT: i32 = 60;

/// Suffix delimiter stripped from channel display names during painting (`" [Program xxx]"`).
pub const CHANNEL_SUFFIX_DELIMITER: &str = " [";

/// Vertical baseline adjustment applied when drawing channel labels in `paintEvent`.
pub const CHANNEL_LABEL_Y_OFFSET: i32 = 4;

/// Forward-declared view handle corresponding to `class EPGView` in `EPGChannels.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EPGView {
    pub title: String,
    pub tracks_height: i32,
    pub scale_factor: i32,
    pub duration_secs: i32,
}

impl Default for EPGView {
    fn default() -> Self {
        Self {
            title: String::new(),
            tracks_height: TRACKS_HEIGHT,
            scale_factor: 1,
            duration_secs: 0,
        }
    }
}

impl EPGView {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }
}

/// Forward-declared program/channel descriptor corresponding to `class EPGProgram`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EPGProgram {
    pub id: u32,
    pub source_id: u16,
    pub pos: usize,
    pub name: String,
    pub meta: VlcMeta,
}

impl EPGProgram {
    pub fn new(id: u32, source_id: u16, pos: usize, name: impl Into<String>) -> Self {
        Self {
            id,
            source_id,
            pos,
            name: name.into(),
            meta: VlcMeta::new(),
        }
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_position(&self) -> usize {
        self.pos
    }

    pub fn set_position(&mut self, pos: usize) {
        self.pos = pos;
    }

    /// Equivalent to `EPGProgram::lessThan(const EPGProgram *, const EPGProgram *)`.
    pub fn less_than(a: &Self, b: &Self) -> bool {
        a.pos < b.pos
    }

    /// Validates that the program carries a non-empty channel name.
    pub fn validate(&self) -> VlcResult<()> {
        if self.name.is_empty() {
            return Err(VlcError::InvalidArg("EPGProgram name must not be empty".to_owned()));
        }
        Ok(())
    }
}

/// Paint event region corresponding to `QPaintEvent *event`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct EpgPaintEvent {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl EpgPaintEvent {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }
}

/// Horizontal alignment flag mirroring `Qt::AlignLeft`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum EpgTextAlignment {
    #[default]
    AlignLeft,
    AlignRight,
    AlignCenter,
}

/// Drawing operation emitted by `EPGChannels::paint_event`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EpgDrawOp {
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
        alignment: EpgTextAlignment,
        text: String,
    },
}

/// Result of executing `EPGChannels::paint_event`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EpgPaintReport {
    pub ops: Vec<EpgDrawOp>,
    pub minimum_width: i32,
}

/// Widget geometry and margin state corresponding to the `QWidget` base of `EPGChannels`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct EpgWidgetGeometry {
    pub width: i32,
    pub height: i32,
    pub minimum_width: i32,
    /// `[left, top, right, bottom]` margins; initialized to `(0, 0, 0, 0)`.
    pub contents_margins: [i32; 4],
}

impl Default for EpgWidgetGeometry {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            minimum_width: 0,
            contents_margins: [0, 0, 0, 0],
        }
    }
}

/// Pure-Rust representation of `class EPGChannels : public QWidget`
/// from `modules/gui/qt/dialogs/epg/EPGChannels.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EPGChannels {
    m_epg_view: Option<EPGView>,
    m_offset: i32,
    programs_list: Vec<EPGProgram>,
    geometry: EpgWidgetGeometry,
    pending_update: bool,
}

impl Default for EPGChannels {
    fn default() -> Self {
        Self::new(None)
    }
}

impl EPGChannels {
    /// Constructs a new `EPGChannels` widget associated with an optional `EPGView`.
    /// Mirrors `EPGChannels::EPGChannels(QWidget *parent, EPGView *m_epgView)`.
    pub fn new(m_epg_view: Option<EPGView>) -> Self {
        Self {
            m_epg_view,
            m_offset: 0,
            programs_list: Vec::new(),
            geometry: EpgWidgetGeometry::default(),
            pending_update: false,
        }
    }

    /// Slot `setOffset(int offset)`: sets the vertical scroll offset and schedules an update.
    pub fn set_offset(&mut self, offset: i32) {
        self.m_offset = offset;
        self.update();
    }

    /// Returns the current vertical scroll offset (`m_offset`).
    pub fn offset(&self) -> i32 {
        self.m_offset
    }

    /// Slot `addProgram(const EPGProgram *)`: inserts a program if not already present,
    /// keeps `programs_list` sorted by `EPGProgram::less_than`, and schedules an update.
    /// Returns `true` if the program was inserted, `false` if it was already present.
    pub fn add_program(&mut self, program: EPGProgram) -> bool {
        let already_present = self.programs_list.iter().any(|existing| {
            existing.id == program.id
                && existing.source_id == program.source_id
                && existing.name == program.name
        });
        if already_present {
            return false;
        }

        self.programs_list.push(program);
        self.programs_list.sort_by(|a, b| {
            if EPGProgram::less_than(a, b) {
                std::cmp::Ordering::Less
            } else if EPGProgram::less_than(b, a) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
        self.update();
        true
    }

    /// Checked variant of `add_program` validating the program entry before insertion.
    pub fn try_add_program(&mut self, program: EPGProgram) -> VlcResult<bool> {
        program.validate()?;
        Ok(self.add_program(program))
    }

    /// Slot `reset()`: clears all registered programs and schedules an update.
    pub fn reset(&mut self) {
        self.programs_list.clear();
        self.update();
    }

    /// Returns the ordered slice of registered programs (`programsList`).
    pub fn programs(&self) -> &[EPGProgram] {
        &self.programs_list
    }

    /// Returns a reference to the associated `EPGView` (`m_epgView`), if any.
    pub fn epg_view(&self) -> Option<&EPGView> {
        self.m_epg_view.as_ref()
    }

    /// Replaces the associated `EPGView`.
    pub fn set_epg_view(&mut self, view: Option<EPGView>) {
        self.m_epg_view = view;
    }

    /// Sets the widget's pixel dimensions (`width()`, `height()`).
    pub fn set_size(&mut self, width: i32, height: i32) {
        self.geometry.width = width.max(0);
        self.geometry.height = height.max(0);
    }

    pub fn width(&self) -> i32 {
        self.geometry.width
    }

    pub fn height(&self) -> i32 {
        self.geometry.height
    }

    pub fn minimum_width(&self) -> i32 {
        self.geometry.minimum_width
    }

    pub fn set_minimum_width(&mut self, min_width: i32) {
        self.geometry.minimum_width = min_width.max(0);
    }

    pub fn contents_margins(&self) -> [i32; 4] {
        self.geometry.contents_margins
    }

    /// Returns `true` if `update()` has been triggered since the last paint/clear.
    pub fn has_pending_update(&self) -> bool {
        self.pending_update
    }

    /// Marks the widget dirty for repainting (Qt `QWidget::update()`).
    pub fn update(&mut self) {
        self.pending_update = true;
    }

    /// Strips a trailing `" [Program ..."` suffix when `" ["` appears after index 0.
    pub fn strip_program_suffix(name: &str) -> &str {
        match name.rfind(CHANNEL_SUFFIX_DELIMITER) {
            Some(idx) if idx > 0 => &name[..idx],
            _ => name,
        }
    }

    /// Protected override `paintEvent(QPaintEvent *event)` using a default monospace
    /// character advance (8 px per character) for headless/pure-Rust rendering.
    pub fn paint_event(&mut self, event: Option<&EpgPaintEvent>) -> EpgPaintReport {
        self.paint_event_with(event, |text| (text.chars().count() as i32).saturating_mul(8))
    }

    /// Protected override `paintEvent(QPaintEvent *event)` with a caller-supplied
    /// `fontMetrics().horizontalAdvance(text)` callback.
    pub fn paint_event_with<F>(
        &mut self,
        _event: Option<&EpgPaintEvent>,
        mut measure_text_width: F,
    ) -> EpgPaintReport
    where
        F: FnMut(&str) -> i32,
    {
        self.pending_update = false;

        let tracks_height = self
            .m_epg_view
            .as_ref()
            .map(|v| v.tracks_height)
            .unwrap_or(TRACKS_HEIGHT);

        let w = self.geometry.width;
        let h = self.geometry.height;
        let mut min_width = self.geometry.minimum_width;
        let mut ops = Vec::with_capacity(self.programs_list.len().saturating_add(1));

        // Draw the top line: p.drawLine(0, 0, width() - 1, 0)
        ops.push(EpgDrawOp::DrawLine {
            x1: 0,
            y1: 0,
            x2: w.saturating_sub(1),
            y2: 0,
        });

        for (i, program) in self.programs_list.iter().enumerate() {
            let text = Self::strip_program_suffix(program.get_name()).to_owned();
            let y_f = -(self.m_offset as f64)
                + (i as f64 + 0.5) * (tracks_height as f64)
                - (CHANNEL_LABEL_Y_OFFSET as f64);
            let y = y_f as i32;

            ops.push(EpgDrawOp::DrawText {
                x: 0,
                y,
                width: w,
                height: h,
                alignment: EpgTextAlignment::AlignLeft,
                text: text.clone(),
            });

            let text_width = measure_text_width(&text);
            if w < text_width && min_width < text_width {
                min_width = text_width;
            }
        }

        if min_width != self.geometry.minimum_width {
            self.set_minimum_width(min_width);
        }

        EpgPaintReport {
            ops,
            minimum_width: self.geometry.minimum_width,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_program_deduplicates_and_sorts_by_position() {
        let mut channels = EPGChannels::new(Some(EPGView::new("main")));
        assert_eq!(channels.offset(), 0);
        assert_eq!(channels.contents_margins(), [0, 0, 0, 0]);

        assert!(channels.add_program(EPGProgram::new(2, 20, 2, "Channel B")));
        assert!(channels.add_program(EPGProgram::new(1, 10, 0, "Channel A")));
        assert!(channels.add_program(EPGProgram::new(3, 30, 1, "Channel C")));
        assert!(!channels.add_program(EPGProgram::new(1, 10, 0, "Channel A")));

        let names: Vec<&str> = channels.programs().iter().map(|p| p.get_name()).collect();
        assert_eq!(names, vec!["Channel A", "Channel C", "Channel B"]);
        assert!(channels.has_pending_update());

        channels.reset();
        assert!(channels.programs().is_empty());
        assert!(channels.has_pending_update());
    }

    #[test]
    fn strip_program_suffix_respects_trailing_bracket_rules() {
        assert_eq!(
            EPGChannels::strip_program_suffix("BBC One [Program 101]"),
            "BBC One"
        );
        assert_eq!(
            EPGChannels::strip_program_suffix("News [HD] [Program 42]"),
            "News [HD]"
        );
        assert_eq!(
            EPGChannels::strip_program_suffix(" [Leading Bracket]"),
            " [Leading Bracket]"
        );
        assert_eq!(EPGChannels::strip_program_suffix("PlainChannel"), "PlainChannel");
    }

    #[test]
    fn paint_event_emits_top_line_and_offset_labels() {
        let mut channels = EPGChannels::new(None);
        channels.set_size(200, 300);
        channels.set_offset(10);
        channels.add_program(EPGProgram::new(1, 1, 0, "Arte [Program 1]"));
        channels.add_program(EPGProgram::new(2, 2, 1, "ZDF"));

        let ev = EpgPaintEvent::new(0, 0, 200, 300);
        let report = channels.paint_event(Some(&ev));

        assert!(!channels.has_pending_update());
        assert_eq!(report.ops.len(), 3);
        assert_eq!(
            report.ops[0],
            EpgDrawOp::DrawLine {
                x1: 0,
                y1: 0,
                x2: 199,
                y2: 0
            }
        );
        // i=0: -10 + 0.5*60 - 4 = 16
        assert_eq!(
            report.ops[1],
            EpgDrawOp::DrawText {
                x: 0,
                y: 16,
                width: 200,
                height: 300,
                alignment: EpgTextAlignment::AlignLeft,
                text: "Arte".to_owned(),
            }
        );
        // i=1: -10 + 1.5*60 - 4 = 76
        assert_eq!(
            report.ops[2],
            EpgDrawOp::DrawText {
                x: 0,
                y: 76,
                width: 200,
                height: 300,
                alignment: EpgTextAlignment::AlignLeft,
                text: "ZDF".to_owned(),
            }
        );
    }

    #[test]
    fn paint_event_expands_minimum_width_when_label_exceeds_width() {
        let mut channels = EPGChannels::new(None);
        channels.set_size(50, 120);
        channels.add_program(EPGProgram::new(1, 1, 0, "Very Long Channel Name"));

        let report = channels.paint_event_with(None, |s| (s.len() as i32) * 10);
        assert_eq!(report.minimum_width, 220);
        assert_eq!(channels.minimum_width(), 220);
        assert!(channels.try_add_program(EPGProgram::new(9, 9, 9, "")).is_err());
    }
}
