//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/text_layout.h`.
//!
//! Original upstream copyright:
//! Copyright (C) 2015 VLC authors and VideoLAN
//! Authors: Laurent Aimar, Sigmund Augdal Helberg, Jean-Baptiste Kempf,
//!          Devin Heitmueller, Salah-Eddin Shaban
//! Licensed under LGPL-2.1-or-later (and/or GPL-2.0-or-later as distributed in VLC).
//!
//! Defines the core text-shaping and layout structures (`LineCharacter`, `LineDesc`,
//! `RubyBlock`, `LayoutTextBlock`) and line/block layout entry points (`new_line`,
//! `free_lines`, `layout_text_block`).

use crate::prelude::*;
use std::sync::Arc;

/// Unicode code point (`uni_char_t` / `uint32_t`).
pub type UniChar = u32;

/// 2D vector matching FreeType's `FT_Vector` (coordinates in pixels or 26.6 fixed-point).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct FtVector {
    pub x: i64,
    pub y: i64,
}

impl FtVector {
    pub const fn new(x: i64, y: i64) -> Self {
        Self { x, y }
    }
}

/// Axis-aligned bounding box matching FreeType's `FT_BBox`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FtBBox {
    pub x_min: i64,
    pub y_min: i64,
    pub x_max: i64,
    pub y_max: i64,
}

impl Default for FtBBox {
    fn default() -> Self {
        Self::empty()
    }
}

impl FtBBox {
    /// Initializes an inverted empty bounding box (`BBoxInit`).
    pub const fn empty() -> Self {
        Self {
            x_min: i64::MAX,
            y_min: i64::MAX,
            x_max: i64::MIN,
            y_max: i64::MIN,
        }
    }

    /// Creates a bounding box with explicit bounds.
    pub const fn new(x_min: i64, y_min: i64, x_max: i64, y_max: i64) -> Self {
        Self {
            x_min,
            y_min,
            x_max,
            y_max,
        }
    }

    /// Returns `true` if no valid extent has been accumulated yet.
    pub const fn is_empty(&self) -> bool {
        self.x_min > self.x_max || self.y_min > self.y_max
    }

    /// Enlarges `self` to encompass `other` (`BBoxEnlarge`).
    pub fn enlarge(&mut self, other: &Self) {
        if other.is_empty() {
            return;
        }
        self.x_min = self.x_min.min(other.x_min);
        self.y_min = self.y_min.min(other.y_min);
        self.x_max = self.x_max.max(other.x_max);
        self.y_max = self.y_max.max(other.y_max);
    }

    /// Translates the bounding box by `(dx, dy)`.
    pub fn shift(&mut self, dx: i64, dy: i64) {
        if self.is_empty() {
            return;
        }
        self.x_min = self.x_min.saturating_add(dx);
        self.x_max = self.x_max.saturating_add(dx);
        self.y_min = self.y_min.saturating_add(dy);
        self.y_max = self.y_max.saturating_add(dy);
    }

    /// Horizontal span (`0` when empty).
    pub const fn width(&self) -> i64 {
        if self.x_min > self.x_max {
            0
        } else {
            self.x_max - self.x_min
        }
    }

    /// Vertical span (`0` when empty).
    pub const fn height(&self) -> i64 {
        if self.y_min > self.y_max {
            0
        } else {
            self.y_max - self.y_min
        }
    }
}

/// Safe pure-Rust representation of `FT_BitmapGlyph`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FtBitmapGlyph {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub rows: u32,
    pub pitch: i32,
    pub pixel_mode: u8,
    pub buffer: Vec<u8>,
}

/// Style bitflags matching VLC `text_style_t::i_style_flags`.
pub mod style_flags {
    pub const BOLD: u16 = 1 << 0;
    pub const ITALIC: u16 = 1 << 1;
    pub const OUTLINE: u16 = 1 << 2;
    pub const SHADOW: u16 = 1 << 3;
    pub const BACKGROUND: u16 = 1 << 4;
    pub const UNDERLINE: u16 = 1 << 5;
    pub const STRIKEOUT: u16 = 1 << 6;
    pub const HALFWIDTH: u16 = 1 << 7;
    pub const DOUBLEWIDTH: u16 = 1 << 8;
    pub const BLINK_FOREGROUND: u16 = 1 << 9;
    pub const BLINK_BACKGROUND: u16 = 1 << 10;
}

/// Pure-Rust representation of VLC's `text_style_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextStyle {
    pub fontname: Option<String>,
    pub monofontname: Option<String>,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub outline_color: u32,
    pub outline_alpha: u8,
    pub shadow_color: u32,
    pub shadow_alpha: u8,
    pub background_color: u32,
    pub background_alpha: u8,
    pub outline_width: i32,
    pub shadow_width: i32,
    pub spacing: i32,
    pub style_flags: u16,
    pub features: u16,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            fontname: None,
            monofontname: None,
            font_size: 20,
            font_color: 0x00FF_FFFF,
            font_alpha: 0xFF,
            outline_color: 0x0000_0000,
            outline_alpha: 0xFF,
            shadow_color: 0x0000_0000,
            shadow_alpha: 0x80,
            background_color: 0x0000_0000,
            background_alpha: 0x80,
            outline_width: 1,
            shadow_width: 1,
            spacing: 0,
            style_flags: 0,
            features: 0,
        }
    }
}

impl TextStyle {
    /// Computes effective font width accounting for halfwidth/doublewidth flags (`GetFontWidthForStyle`).
    pub const fn font_width_for_size(&self, size: i32) -> i32 {
        if (self.style_flags & style_flags::HALFWIDTH) != 0 {
            size / 2
        } else if (self.style_flags & style_flags::DOUBLEWIDTH) != 0 {
            size * 2
        } else {
            size
        }
    }
}

/// Laid-out character entry (`line_character_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LineCharacter {
    pub glyph: Option<FtBitmapGlyph>,
    pub outline: Option<FtBitmapGlyph>,
    pub shadow: Option<FtBitmapGlyph>,
    pub bbox: FtBBox,
    pub style: Option<Arc<TextStyle>>,
    pub ruby: Option<Arc<RubyBlock>>,
    /// Underline/strikethrough vertical offset (`i_line_offset`).
    pub line_offset: i32,
    /// Underline/strikethrough stroke thickness (`i_line_thickness`).
    pub line_thickness: i32,
}

impl LineCharacter {
    /// Shifts the character's bounding box by `(dx, dy)` (`ShiftChar`).
    pub fn shift(&mut self, dx: i64, dy: i64) {
        self.bbox.shift(dx, dy);
    }
}

/// Laid-out line descriptor (`line_desc_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LineDesc {
    pub next: Option<Box<LineDesc>>,
    /// Line position shift with baseline as `y` (`origin`).
    pub origin: FtVector,
    pub width: i32,
    pub height: i32,
    pub first_visible_char_index: i32,
    pub last_visible_char_index: i32,
    pub characters: Vec<LineCharacter>,
    pub bbox: FtBBox,
}

impl Default for LineDesc {
    fn default() -> Self {
        Self {
            next: None,
            origin: FtVector::default(),
            width: 0,
            height: 0,
            first_visible_char_index: -1,
            last_visible_char_index: -2,
            characters: Vec::new(),
            bbox: FtBBox::empty(),
        }
    }
}

impl Drop for LineDesc {
    fn drop(&mut self) {
        // Iteratively drain `next` to avoid recursive drop stack overflow on long line chains.
        let mut cursor = self.next.take();
        while let Some(mut node) = cursor {
            cursor = node.next.take();
        }
    }
}

impl LineDesc {
    /// Returns the number of characters in this line (`i_character_count`).
    pub fn character_count(&self) -> usize {
        self.characters.len()
    }

    /// Shifts all characters, `origin`, and `bbox` of this line by `(dx, dy)` (`ShiftLine`).
    pub fn shift(&mut self, dx: i64, dy: i64) {
        for ch in &mut self.characters {
            ch.shift(dx, dy);
        }
        self.origin.x = self.origin.x.saturating_add(dx);
        self.origin.y = self.origin.y.saturating_add(dy);
        self.bbox.shift(dx, dy);
    }

    /// Moves the line's top-left (`bbox.x_min`, `bbox.y_max`) to `(x, y)` (`MoveLineTo`).
    pub fn move_to(&mut self, x: i64, y: i64) {
        if self.bbox.is_empty() {
            self.origin = FtVector::new(x, y);
            return;
        }
        let dx = x.saturating_sub(self.bbox.x_min);
        let dy = y.saturating_sub(self.bbox.y_max);
        self.shift(dx, dy);
    }
}

/// Allocates a new `LineDesc` pre-sized for `count` characters (`NewLine`).
pub fn new_line(count: usize) -> VlcResult<Box<LineDesc>> {
    let mut characters = Vec::new();
    characters
        .try_reserve_exact(count)
        .map_err(|_| VlcError::NoMem)?;
    Ok(Box::new(LineDesc {
        next: None,
        origin: FtVector::default(),
        width: 0,
        height: 0,
        first_visible_char_index: -1,
        last_visible_char_index: -2,
        characters,
        bbox: FtBBox::empty(),
    }))
}

/// Frees a linked list of `LineDesc` nodes (`FreeLines`).
pub fn free_lines(lines: Option<Box<LineDesc>>) {
    drop(lines);
}

/// Ruby annotation block (`ruby_block_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RubyBlock {
    /// Array of Unicode character codepoints (`p_uchars`, `i_count`).
    pub uchars: Vec<UniChar>,
    /// Own text style (`p_style`).
    pub style: Option<Arc<TextStyle>>,
    /// Laid-out ruby line (`p_laid`).
    pub laid: Option<Box<LineDesc>>,
}

/// Input parameters for `layout_text_block` (`layout_text_block_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayoutTextBlock {
    /// Array of character codepoints (`p_uchars`, `i_count`).
    pub uchars: Vec<UniChar>,
    /// Per-character styles (`pp_styles`). Must match `uchars.len()`.
    pub styles: Vec<Option<Arc<TextStyle>>>,
    /// Optional per-character ruby blocks (`pp_ruby`). Empty or matches `uchars.len()`.
    pub ruby: Vec<Option<Arc<RubyBlock>>>,
    /// True for balanced wrapped lines (`b_balanced`).
    pub balanced: bool,
    /// True for grid-mode text (`b_grid`).
    pub grid: bool,
    /// Maximum available width to layout text (`i_max_width`; `0` = unbounded).
    pub max_width: u32,
    /// Maximum available height to layout text (`i_max_height`; `0` = unbounded).
    pub max_height: u32,
    /// Laid-out line chain (`p_laid`).
    pub laid: Option<Box<LineDesc>>,
}

/// Result returned by `layout_text_block`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutTextOutput {
    pub lines: Option<Box<LineDesc>>,
    pub bbox: FtBBox,
    pub max_face_height: i32,
}

/// Backend shaping/layout interface invoked by `layout_text_block`.
pub trait TextLayoutBackend {
    /// Lays out a ruby annotation run into a single `LineDesc` chain.
    fn layout_ruby(
        &mut self,
        uchars: &[UniChar],
        style: Option<&Arc<TextStyle>>,
    ) -> VlcResult<Option<Box<LineDesc>>>;

    /// Shapes and wraps a single paragraph (without `'\n'`) into one or more `LineDesc` lines.
    fn layout_paragraph(
        &mut self,
        uchars: &[UniChar],
        styles: &[Option<Arc<TextStyle>>],
        ruby: Option<&[Option<Arc<RubyBlock>>]>,
        max_width: u32,
        grid: bool,
        balanced: bool,
    ) -> VlcResult<Option<Box<LineDesc>>>;
}

/// Deterministic cell-metric `TextLayoutBackend` using font style sizes for pure-Rust layout.
#[derive(Debug, Clone, Copy, Default)]
pub struct CellMetricsLayouter {
    pub default_font_size: i32,
}

impl CellMetricsLayouter {
    pub const fn new(default_font_size: i32) -> Self {
        Self { default_font_size }
    }

    fn char_advance(&self, ch: UniChar, style: Option<&Arc<TextStyle>>) -> (i32, i32) {
        let base_size = style
            .map(|s| s.font_size)
            .filter(|&sz| sz > 0)
            .unwrap_or_else(|| if self.default_font_size > 0 { self.default_font_size } else { 20 });
        let width_size = style
            .map(|s| s.font_width_for_size(base_size))
            .unwrap_or(base_size);
        let spacing = style.map(|s| s.spacing).unwrap_or(0);
        // Approximate glyph advance: full-width CJK/wide glyphs use full em, ASCII uses ~0.6 em.
        let adv = if ch == b' ' as u32 || ch == b'\t' as u32 {
            (width_size / 3).max(1)
        } else if ch >= 0x1100 {
            width_size.max(1)
        } else {
            ((width_size * 3) / 5).max(1)
        };
        (adv.saturating_add(spacing).max(1), base_size.max(1))
    }

    fn build_single_line(
        &self,
        uchars: &[UniChar],
        styles: &[Option<Arc<TextStyle>>],
        ruby: Option<&[Option<Arc<RubyBlock>>]>,
    ) -> VlcResult<Box<LineDesc>> {
        let mut line = new_line(uchars.len())?;
        let mut pen_x: i64 = 0;
        let mut max_h: i32 = 0;

        for (idx, &cp) in uchars.iter().enumerate() {
            let st = styles.get(idx).and_then(|s| s.as_ref()).cloned();
            let rb = ruby.and_then(|r| r.get(idx)).and_then(|x| x.as_ref()).cloned();
            let (adv_x, height) = self.char_advance(cp, st.as_ref());
            let char_bbox = FtBBox::new(pen_x, 0, pen_x + adv_x as i64, height as i64);

            if !matches!(cp, 0x20 | 0x09 | 0x0A | 0x0D) {
                let idx_i32 = idx as i32;
                if line.first_visible_char_index < 0 {
                    line.first_visible_char_index = idx_i32;
                }
                line.last_visible_char_index = idx_i32;
            }

            line.bbox.enlarge(&char_bbox);
            line.characters.push(LineCharacter {
                glyph: None,
                outline: None,
                shadow: None,
                bbox: char_bbox,
                style: st,
                ruby: rb,
                line_offset: 0,
                line_thickness: 0,
            });
            pen_x += adv_x as i64;
            max_h = max_h.max(height);
        }

        line.width = line.bbox.width().min(i32::MAX as i64) as i32;
        line.height = max_h;
        Ok(line)
    }
}

impl TextLayoutBackend for CellMetricsLayouter {
    fn layout_ruby(
        &mut self,
        uchars: &[UniChar],
        style: Option<&Arc<TextStyle>>,
    ) -> VlcResult<Option<Box<LineDesc>>> {
        if uchars.is_empty() {
            return Ok(None);
        }
        let styles = vec![style.cloned(); uchars.len()];
        Ok(Some(self.build_single_line(uchars, &styles, None)?))
    }

    fn layout_paragraph(
        &mut self,
        uchars: &[UniChar],
        styles: &[Option<Arc<TextStyle>>],
        ruby: Option<&[Option<Arc<RubyBlock>>]>,
        max_width: u32,
        _grid: bool,
        _balanced: bool,
    ) -> VlcResult<Option<Box<LineDesc>>> {
        if uchars.is_empty() {
            return Ok(None);
        }
        if max_width == 0 {
            return Ok(Some(self.build_single_line(uchars, styles, ruby)?));
        }

        let max_w = max_width as i64;
        let mut head: Option<Box<LineDesc>> = None;
        let mut tail = &mut head;
        let mut start = 0usize;

        while start < uchars.len() {
            let mut end = start;
            let mut cur_w: i64 = 0;
            let mut last_space: Option<usize> = None;

            while end < uchars.len() {
                let cp = uchars[end];
                let st = styles.get(end).and_then(|s| s.as_ref());
                let (adv, _) = self.char_advance(cp, st);
                if end > start && cur_w + adv as i64 > max_w {
                    break;
                }
                if cp == b' ' as u32 {
                    last_space = Some(end);
                }
                cur_w += adv as i64;
                end += 1;
            }

            let split = if end < uchars.len() {
                if let Some(sp) = last_space.filter(|&sp| sp > start) {
                    sp + 1
                } else {
                    end.max(start + 1)
                }
            } else {
                end
            };

            let sub_ruby = ruby.map(|r| &r[start..split]);
            let line = self.build_single_line(&uchars[start..split], &styles[start..split], sub_ruby)?;
            *tail = Some(line);
            if let Some(ref mut node) = *tail {
                tail = &mut node.next;
            }
            start = split;
        }

        Ok(head)
    }
}

/// Lays out a text block into positioned lines, bounding box, and max face height (`LayoutTextBlock`).
pub fn layout_text_block(
    backend: &mut impl TextLayoutBackend,
    textblock: &mut LayoutTextBlock,
) -> VlcResult<LayoutTextOutput> {
    if textblock.styles.len() != textblock.uchars.len() {
        return Err(VlcError::InvalidArg(format!(
            "styles length ({}) does not match uchars length ({})",
            textblock.styles.len(),
            textblock.uchars.len()
        )));
    }
    if !textblock.ruby.is_empty() && textblock.ruby.len() != textblock.uchars.len() {
        return Err(VlcError::InvalidArg(format!(
            "ruby length ({}) does not match uchars length ({})",
            textblock.ruby.len(),
            textblock.uchars.len()
        )));
    }

    // Prepare ruby content (skipping consecutive identical ruby entries, matching VLC).
    let mut prepared_ruby: Vec<Option<Arc<RubyBlock>>> = Vec::new();
    if !textblock.ruby.is_empty() {
        prepared_ruby.reserve(textblock.ruby.len());
        let mut prev_ptr: Option<*const RubyBlock> = None;
        let mut prev_arc: Option<Arc<RubyBlock>> = None;

        for entry in &textblock.ruby {
            match entry {
                None => {
                    prev_ptr = None;
                    prev_arc = None;
                    prepared_ruby.push(None);
                }
                Some(rb) => {
                    let raw = Arc::as_ptr(rb);
                    if prev_ptr == Some(raw) {
                        prepared_ruby.push(prev_arc.clone());
                    } else {
                        let laid = backend.layout_ruby(&rb.uchars, rb.style.as_ref())?;
                        let mut updated = (**rb).clone();
                        updated.laid = laid;
                        let new_arc = Arc::new(updated);
                        prev_ptr = Some(raw);
                        prev_arc = Some(new_arc.clone());
                        prepared_ruby.push(Some(new_arc));
                    }
                }
            }
        }
        textblock.ruby = prepared_ruby;
    }

    let mut first_line: Option<Box<LineDesc>> = None;
    let mut tail = &mut first_line;
    let mut paragraph_start: usize = 0;
    let mut total_height: u32 = 0;
    let mut max_face_height: i32 = 0;

    let count = textblock.uchars.len();
    let mut i = 0usize;
    while i <= count {
        if i == count || textblock.uchars[i] == b'\n' as u32 {
            if paragraph_start == i {
                paragraph_start = i + 1;
                i += 1;
                continue;
            }

            let ruby_slice = if textblock.ruby.is_empty() {
                None
            } else {
                Some(&textblock.ruby[paragraph_start..i])
            };

            let para_lines = backend.layout_paragraph(
                &textblock.uchars[paragraph_start..i],
                &textblock.styles[paragraph_start..i],
                ruby_slice,
                textblock.max_width,
                textblock.grid,
                textblock.balanced,
            )?;

            *tail = para_lines;

            let mut truncated = false;
            while let Some(ref mut cur) = *tail {
                if textblock.max_height > 0 && total_height > textblock.max_height {
                    // Drop remaining lines on this paragraph and halt layout, matching VLC.
                    let to_drop = tail.take();
                    free_lines(to_drop);
                    truncated = true;
                    break;
                }
                if cur.height > max_face_height {
                    max_face_height = cur.height;
                }
                total_height = total_height.saturating_add(cur.height.max(0) as u32);
                tail = &mut tail.as_mut().expect("tail checked Some").next;
            }

            if truncated {
                break;
            }
            paragraph_start = i + 1;
        }
        i += 1;
    }

    let mut base_line: i64 = 0;
    let mut bbox = FtBBox::empty();
    let mut cursor = first_line.as_deref_mut();
    while let Some(line) = cursor {
        line.origin.y = base_line;
        if !line.bbox.is_empty() {
            line.bbox.y_min = line.bbox.y_min.saturating_sub(base_line);
            line.bbox.y_max = line.bbox.y_max.saturating_sub(base_line);
            bbox.enlarge(&line.bbox);
        }
        base_line = base_line.saturating_add(max_face_height as i64);
        cursor = line.next.as_deref_mut();
    }

    Ok(LayoutTextOutput {
        lines: first_line,
        bbox,
        max_face_height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_line_initial_state_and_iterative_free() {
        let mut head = new_line(16).expect("new_line");
        assert_eq!(head.first_visible_char_index, -1);
        assert_eq!(head.last_visible_char_index, -2);
        assert!(head.bbox.is_empty());
        assert_eq!(head.character_count(), 0);
        assert!(head.characters.capacity() >= 16);

        // Build a deep chain to verify iterative Drop/free_lines never overflows stack.
        let mut tail = &mut head.next;
        for _ in 0..1000 {
            let node = new_line(2).expect("chain node");
            *tail = Some(node);
            if let Some(ref mut n) = *tail {
                tail = &mut n.next;
            }
        }
        free_lines(Some(head));
    }

    #[test]
    fn bbox_enlarge_shift_and_line_move() {
        let mut b1 = FtBBox::empty();
        assert!(b1.is_empty());
        assert_eq!(b1.width(), 0);
        assert_eq!(b1.height(), 0);

        b1.enlarge(&FtBBox::new(10, -4, 30, 16));
        assert!(!b1.is_empty());
        assert_eq!(b1.width(), 20);
        assert_eq!(b1.height(), 20);

        let mut line = new_line(1).expect("line");
        line.bbox = b1;
        line.characters.push(LineCharacter {
            bbox: FtBBox::new(10, -4, 30, 16),
            ..Default::default()
        });
        line.move_to(50, 100);
        assert_eq!(line.bbox.x_min, 50);
        assert_eq!(line.bbox.y_max, 100);
        assert_eq!(line.origin, FtVector::new(40, 84));
        assert_eq!(line.characters[0].bbox, FtBBox::new(50, 80, 70, 100));
    }

    #[test]
    fn layout_text_block_splits_paragraphs_and_tracks_baselines() {
        let text: Vec<UniChar> = "Hi\n\nVLC".chars().map(|c| c as u32).collect();
        let style = Arc::new(TextStyle {
            font_size: 20,
            ..Default::default()
        });
        let mut block = LayoutTextBlock {
            styles: vec![Some(style); text.len()],
            uchars: text,
            max_width: 0,
            max_height: 0,
            ..Default::default()
        };

        let mut layouter = CellMetricsLayouter::new(20);
        let out = layout_text_block(&mut layouter, &mut block).expect("layout_text_block");
        assert_eq!(out.max_face_height, 20);

        let line1 = out.lines.as_ref().expect("first line");
        assert_eq!(line1.character_count(), 2);
        assert_eq!(line1.origin.y, 0);

        let line2 = line1.next.as_ref().expect("second line");
        assert_eq!(line2.character_count(), 3);
        assert_eq!(line2.origin.y, 20);
        assert!(line2.next.is_none());
        assert_eq!(out.bbox.y_min, -20);
        assert_eq!(out.bbox.y_max, 20);
    }

    #[test]
    fn layout_text_block_wraps_truncates_height_and_prepares_ruby() {
        let text: Vec<UniChar> = "Alpha Beta Gamma".chars().map(|c| c as u32).collect();
        let ruby_chars: Vec<UniChar> = "rb".chars().map(|c| c as u32).collect();
        let style = Arc::new(TextStyle {
            font_size: 16,
            ..Default::default()
        });
        let rb = Arc::new(RubyBlock {
            uchars: ruby_chars,
            style: Some(style.clone()),
            laid: None,
        });
        let mut ruby_vec = vec![None; text.len()];
        ruby_vec[0] = Some(rb.clone());
        ruby_vec[1] = Some(rb);

        let mut block = LayoutTextBlock {
            styles: vec![Some(style); text.len()],
            ruby: ruby_vec,
            uchars: text,
            max_width: 60,
            max_height: 15,
            ..Default::default()
        };

        let mut layouter = CellMetricsLayouter::new(16);
        let out = layout_text_block(&mut layouter, &mut block).expect("layout_text_block");
        assert!(block.ruby[0].as_ref().unwrap().laid.is_some());
        assert!(block.ruby[1].as_ref().unwrap().laid.is_some());
        // With max_height = 15 and each line height = 16, only 1 line fits before total_height > 15 cuts line 2.
        let line1 = out.lines.as_ref().expect("line1");
        assert!(line1.next.is_none());
    }

    #[test]
    fn layout_text_block_rejects_mismatched_arrays() {
        let mut block = LayoutTextBlock {
            uchars: vec![b'A' as u32, b'B' as u32],
            styles: vec![None],
            ..Default::default()
        };
        let mut layouter = CellMetricsLayouter::default();
        let err = layout_text_block(&mut layouter, &mut block).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
