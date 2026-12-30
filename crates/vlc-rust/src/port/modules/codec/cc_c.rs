//! Pure-Rust port of `videolan/vlc` `modules/codec/cc.c` (CC 608/708 subtitles decoder).
//!
//! Upstream provenance:
//! - Source: `modules/codec/cc.c` (~1779 LOC) in `videolan/vlc`
//! - Copyright © 2007-2011 Laurent Aimar, VLC authors and VideoLAN
//! - Copyright © 2011-2016 VLC authors and VideoLAN
//! - Copyright © 2016-2017 VideoLabs, VLC authors and VideoLAN
//! - The EIA-608 decoder part was initially based on ccextractor (GPL) and rewritten.
//! - Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

#![allow(dead_code)]

use crate::prelude::*;
use std::collections::VecDeque;

// ---------------------------------------------------------------------------
// Upstream VLC constants mirrored for standalone compilation
// ---------------------------------------------------------------------------

/// `VLC_CODEC_TEXT` (`'T','E','X','T'`)
pub const VLC_CODEC_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"TEXT");
/// `VLC_CODEC_CEA608` (`'c','6','0','8'`)
pub const VLC_CODEC_CEA608: VlcFourcc = VlcFourcc::from_bytes(*b"c608");
/// `VLC_CODEC_CEA708` (`'c','7','0','8'`)
pub const VLC_CODEC_CEA708: VlcFourcc = VlcFourcc::from_bytes(*b"c708");

/// Frame / block flags (`vlc_frame.h` / `vlc_block.h`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Subpicture alignment flags (`vlc_subpicture.h`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// Subtext updater region flags (`modules/codec/substext.h`).
pub const UPDT_REGION_ORIGIN_X_IS_RATIO: i32 = 1 << 0;
pub const UPDT_REGION_ORIGIN_Y_IS_RATIO: i32 = 1 << 1;
pub const UPDT_REGION_EXTENT_X_IS_RATIO: i32 = 1 << 2;
pub const UPDT_REGION_EXTENT_Y_IS_RATIO: i32 = 1 << 3;
pub const UPDT_REGION_IGNORE_BACKGROUND: i32 = 1 << 4;
pub const UPDT_REGION_USES_GRID_COORDINATES: i32 = 1 << 5;
pub const UPDT_REGION_USES_16_9_GRID: i32 = 1 << 6;
pub const UPDT_REGION_FIXED_DONE: i32 = 1 << 31;

/// Text style alpha, feature, and flag constants (`vlc_text_style.h`).
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

pub const STYLE_NO_DEFAULTS: u32 = 0x0;
pub const STYLE_HAS_FONT_COLOR: u32 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u32 = 1 << 1;
pub const STYLE_HAS_FLAGS: u32 = 1 << 2;
pub const STYLE_HAS_BACKGROUND_COLOR: u32 = 1 << 7;
pub const STYLE_HAS_BACKGROUND_ALPHA: u32 = 1 << 8;

pub const STYLE_ITALIC: u16 = 1 << 1;
pub const STYLE_BACKGROUND: u16 = 1 << 4;
pub const STYLE_UNDERLINE: u16 = 1 << 5;
pub const STYLE_MONOSPACED: u16 = 1 << 8;
pub const STYLE_BLINK_FOREGROUND: u16 = 1 << 10;

/// Module descriptor metadata constants.
pub const CC_MODULE_SHORTNAME: &str = "CC 608/708";
pub const CC_MODULE_DESCRIPTION: &str = "Closed Captions decoder";
pub const CC_OPAQUE_TEXT: &str = "Opacity";
pub const CC_OPAQUE_LONGTEXT: &str =
    "Setting to true makes the text to be boxed and maybe easier to read.";

/// EIA-608 grid geometry and timing constants.
pub const EIA608_SCREEN_ROWS: usize = 15;
pub const EIA608_SCREEN_COLUMNS: usize = 32;

pub const EIA608_MARGIN: f32 = 0.10;
pub const EIA608_VISIBLE: f32 = 1.0 - EIA608_MARGIN * 2.0;

/// Automatic erasure timeout and renewal margin (CTA-608-E Annex C.9).
pub const EIA608_EXPIRY: VlcTick = vlc_tick_from_sec(24);
pub const EIA608_EXPIRY_RENEW: VlcTick = vlc_tick_from_sec(16);
pub const FONT_TO_LINE_HEIGHT_RATIO: f32 = 1.06;

/// Character/control encoding constants (CTA-608-E).
pub const EIA608_CHAR_FIRST: u8 = 0x20;
pub const EIA608_CHAR_SPECIAL: u8 = 0x80;
pub const EIA608_CHAR_TRANSPARENT: u8 = 0x89;
pub const EIA608_CHAR_EXTENDED_1: u8 = 0x90;
pub const EIA608_CHAR_EXTENDED_2: u8 = 0xb0;
pub const EIA608_DATA_BITS: u8 = 0x7f;

/// Reorder queue limit (up to 63 B-frames).
pub const CC_MAX_REORDER_SIZE: usize = 64;

/// `vlc_tick_from_samples(samples, rate)` equivalent for 400 Hz CC triplet rate (1200/3).
#[inline]
pub const fn vlc_tick_from_samples(samples: u64, rate: u64) -> VlcTick {
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

// ---------------------------------------------------------------------------
// EIA-608 enums & lookup tables
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum Eia608Mode {
    #[default]
    PopUp = 0,
    RollUp2 = 1,
    RollUp3 = 2,
    RollUp4 = 3,
    PaintOn = 4,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum Eia608Color {
    #[default]
    White = 0,
    Green = 1,
    Blue = 2,
    Cyan = 3,
    Red = 4,
    Yellow = 5,
    Magenta = 6,
    Black = 7,
}

pub const EIA608_COLOR_DEFAULT: Eia608Color = Eia608Color::White;

/// EIA-608 background cell attribute flags/colors (`eia608_background_t`).
pub mod eia608_background {
    pub const BLACK: u8 = 0;
    pub const WHITE: u8 = 1;
    pub const GREEN: u8 = 2;
    pub const BLUE: u8 = 3;
    pub const CYAN: u8 = 4;
    pub const RED: u8 = 5;
    pub const YELLOW: u8 = 6;
    pub const MAGENTA: u8 = 7;
    pub const SEMI: u8 = 0x08;
    pub const TRANSPARENT: u8 = 0x10;
    pub const DEFAULT: u8 = BLACK;
}

/// EIA-608 font attribute bitmask (`eia608_font_t`).
pub mod eia608_font {
    pub const REGULAR: u8 = 0x00;
    pub const ITALICS: u8 = 0x01;
    pub const UNDERLINE: u8 = 0x02;
    pub const UNDERLINE_ITALICS: u8 = UNDERLINE | ITALICS;
    pub const FLASH: u8 = 0x04;
}

/// EIA-608 parser status bitmask (`eia608_status_t`).
pub mod eia608_status {
    pub const DEFAULT: u8 = 0x00;
    pub const CHANGED: u8 = 0x01;
    pub const CAPTION_ENDED: u8 = 0x02;
    pub const CAPTION_CLEARED: u8 = 0x04;
    pub const DATA: u8 = 0x08;
    pub const DISPLAY: u8 = CAPTION_CLEARED | CAPTION_ENDED;
}

/// XDS packet framing codes (CTA-608-E 8.6).
pub mod eia608_xds_code {
    pub const CLASS_FIRST: u8 = 0x01;
    pub const CLASS_LAST: u8 = 0x0e;
    pub const END: u8 = 0x0f;
}

/// Control code first-byte values (CTA-608-E).
pub mod eia608_control_byte {
    pub const FIRST: u8 = 0x10;
    pub const BACKGROUND: u8 = 0x10;
    pub const MIDROW: u8 = 0x11;
    pub const EXTENDED_1: u8 = 0x12;
    pub const EXTENDED_2: u8 = 0x13;
    pub const MISC: u8 = 0x14;
    pub const MISC_ALT: u8 = 0x15;
    pub const TAB: u8 = 0x17;
    pub const LAST: u8 = 0x17;
    pub const CHANNEL2: u8 = 0x08;
}

/// Miscellaneous control codes (`0x14`/`0x15` second byte, CTA-608-E 6.4).
pub mod eia608_misc_code {
    pub const RCL: u8 = 0x20;
    pub const BS: u8 = 0x21;
    pub const AOF: u8 = 0x22;
    pub const AON: u8 = 0x23;
    pub const DER: u8 = 0x24;
    pub const RU2: u8 = 0x25;
    pub const RU3: u8 = 0x26;
    pub const RU4: u8 = 0x27;
    pub const FON: u8 = 0x28;
    pub const RDC: u8 = 0x29;
    pub const TR: u8 = 0x2a;
    pub const RTD: u8 = 0x2b;
    pub const EDM: u8 = 0x2c;
    pub const CR: u8 = 0x2d;
    pub const ENM: u8 = 0x2e;
    pub const EOC: u8 = 0x2f;
}

/// Tab offset codes (`0x17` second byte, CTA-608-E 6.3).
pub mod eia608_tab_code {
    pub const TO1: u8 = 0x21;
    pub const TO2: u8 = 0x22;
    pub const TO3: u8 = 0x23;
}

/// Foreground/background attribute codes (`0x17` second byte, CTA-608-E 6.2).
pub mod eia608_attribute_code {
    pub const BT: u8 = 0x2d;
    pub const FA: u8 = 0x2e;
    pub const FAU: u8 = 0x2f;
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct Pac2Attrib {
    color: Eia608Color,
    font: u8,
    column: usize,
}

const PAC2_ATTRIBS: [Pac2Attrib; 32] = [
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::REGULAR, column: 0 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::UNDERLINE, column: 0 },
    Pac2Attrib { color: Eia608Color::Green, font: eia608_font::REGULAR, column: 0 },
    Pac2Attrib { color: Eia608Color::Green, font: eia608_font::UNDERLINE, column: 0 },
    Pac2Attrib { color: Eia608Color::Blue, font: eia608_font::REGULAR, column: 0 },
    Pac2Attrib { color: Eia608Color::Blue, font: eia608_font::UNDERLINE, column: 0 },
    Pac2Attrib { color: Eia608Color::Cyan, font: eia608_font::REGULAR, column: 0 },
    Pac2Attrib { color: Eia608Color::Cyan, font: eia608_font::UNDERLINE, column: 0 },
    Pac2Attrib { color: Eia608Color::Red, font: eia608_font::REGULAR, column: 0 },
    Pac2Attrib { color: Eia608Color::Red, font: eia608_font::UNDERLINE, column: 0 },
    Pac2Attrib { color: Eia608Color::Yellow, font: eia608_font::REGULAR, column: 0 },
    Pac2Attrib { color: Eia608Color::Yellow, font: eia608_font::UNDERLINE, column: 0 },
    Pac2Attrib { color: Eia608Color::Magenta, font: eia608_font::REGULAR, column: 0 },
    Pac2Attrib { color: Eia608Color::Magenta, font: eia608_font::UNDERLINE, column: 0 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::ITALICS, column: 0 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::UNDERLINE_ITALICS, column: 0 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::REGULAR, column: 0 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::UNDERLINE, column: 0 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::REGULAR, column: 4 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::UNDERLINE, column: 4 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::REGULAR, column: 8 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::UNDERLINE, column: 8 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::REGULAR, column: 12 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::UNDERLINE, column: 12 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::REGULAR, column: 16 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::UNDERLINE, column: 16 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::REGULAR, column: 20 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::UNDERLINE, column: 20 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::REGULAR, column: 24 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::UNDERLINE, column: 24 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::REGULAR, column: 28 },
    Pac2Attrib { color: Eia608Color::White, font: eia608_font::UNDERLINE, column: 28 },
];

pub const RGI_EIA608_COLORS: [u32; 8] = [
    0xffffff, // white
    0x00ff00, // green
    0x0000ff, // blue
    0x00ffff, // cyan
    0xff0000, // red
    0xffff00, // yellow
    0xff00ff, // magenta
    0x000000, // black
];

pub const RGI_EIA608_BACKGROUNDS: [u32; 8] = [
    0x000000, // black
    0xffffff, // white
    0x00ff00, // green
    0x0000ff, // blue
    0x00ffff, // cyan
    0xff0000, // red
    0xffff00, // yellow
    0xff00ff, // magenta
];

// ---------------------------------------------------------------------------
// Subtitle / text-style representation (mirrors substext.h / vlc_text_style.h)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub font_color: u32,
    pub background_color: u32,
    pub background_alpha: u8,
    pub style_flags: u16,
    pub features: u32,
    pub font_relsize: f32,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_color: 0,
            background_color: 0,
            background_alpha: 0,
            style_flags: 0,
            features: STYLE_NO_DEFAULTS,
            font_relsize: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextSegment {
    pub text: String,
    pub style: TextStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubstextUpdaterRegion {
    pub origin_x: f32,
    pub origin_y: f32,
    pub extent_x: f32,
    pub extent_y: f32,
    pub flags: i32,
    pub align: i32,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub inner_align: i32,
    pub segments: Vec<TextSegment>,
}

impl Default for SubstextUpdaterRegion {
    fn default() -> Self {
        Self {
            origin_x: 0.0,
            origin_y: 0.0,
            extent_x: 0.0,
            extent_y: 0.0,
            flags: 0,
            align: SUBPICTURE_ALIGN_BOTTOM,
            b_absolute: false,
            b_in_window: false,
            inner_align: 0,
            segments: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubtextUpdaterSys {
    pub regions: Vec<SubstextUpdaterRegion>,
    pub default_style: TextStyle,
    pub margin_ratio: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CcSubpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub updater: SubtextUpdaterSys,
}

// ---------------------------------------------------------------------------
// EIA-608 screen buffer & decoder state
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eia608Screen {
    pub characters: [[u8; EIA608_SCREEN_COLUMNS + 1]; EIA608_SCREEN_ROWS],
    pub colors: [[Eia608Color; EIA608_SCREEN_COLUMNS + 1]; EIA608_SCREEN_ROWS],
    pub fonts: [[u8; EIA608_SCREEN_COLUMNS + 1]; EIA608_SCREEN_ROWS],
    pub backgrounds: [[u8; EIA608_SCREEN_COLUMNS + 1]; EIA608_SCREEN_ROWS],
    pub row_used: [bool; EIA608_SCREEN_ROWS],
}

impl Default for Eia608Screen {
    fn default() -> Self {
        Self {
            characters: [[0; EIA608_SCREEN_COLUMNS + 1]; EIA608_SCREEN_ROWS],
            colors: [[EIA608_COLOR_DEFAULT; EIA608_SCREEN_COLUMNS + 1]; EIA608_SCREEN_ROWS],
            fonts: [[eia608_font::REGULAR; EIA608_SCREEN_COLUMNS + 1]; EIA608_SCREEN_ROWS],
            backgrounds: [[eia608_background::DEFAULT; EIA608_SCREEN_COLUMNS + 1]; EIA608_SCREEN_ROWS],
            row_used: [false; EIA608_SCREEN_ROWS],
        }
    }
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Eia608CursorPos {
    pub row: usize,
    pub column: usize,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Eia608LastControl {
    pub d1: u8,
    pub d2: u8,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Eia608State {
    pub channel: i32,
    pub field: i32,
    pub i_screen: usize,
    pub screen: [Eia608Screen; 2],
    pub cursor: Eia608CursorPos,
    pub mode: Eia608Mode,
    pub b_text: bool,
    pub color: Eia608Color,
    pub font: u8,
    pub background: u8,
    pub last: Eia608LastControl,
}

impl Eia608State {
    pub fn new(field: i32) -> Self {
        let mut s = Self {
            channel: -1,
            field,
            i_screen: 0,
            screen: [Eia608Screen::default(), Eia608Screen::default()],
            cursor: Eia608CursorPos::default(),
            mode: Eia608Mode::PopUp,
            b_text: false,
            color: EIA608_COLOR_DEFAULT,
            font: eia608_font::REGULAR,
            background: eia608_background::DEFAULT,
            last: Eia608LastControl::default(),
        };
        s.init(field);
        s
    }

    pub fn init(&mut self, field: i32) {
        self.channel = -1;
        self.field = field;
        self.i_screen = 0;
        self.clear_screen(0);
        self.clear_screen(1);
        self.cursor = Eia608CursorPos { row: 0, column: 0 };
        self.last = Eia608LastControl { d1: 0, d2: 0 };
        self.mode = Eia608Mode::PopUp;
        self.b_text = false;
        self.color = EIA608_COLOR_DEFAULT;
        self.font = eia608_font::REGULAR;
        self.background = eia608_background::DEFAULT;
    }

    fn move_cursor(&mut self, dx: i32) {
        let next = (self.cursor.column as i32) + dx;
        self.cursor.column = next.clamp(0, (EIA608_SCREEN_COLUMNS - 1) as i32) as usize;
    }

    fn clear_screen_row_x(&mut self, screen_idx: usize, row: usize, x_start: usize) {
        let screen = &mut self.screen[screen_idx];
        if x_start == 0 {
            screen.row_used[row] = false;
        } else {
            screen.row_used[row] = false;
            for i in 0..x_start.min(EIA608_SCREEN_COLUMNS + 1) {
                if screen.characters[row][i] != 0
                    || screen.colors[row][i] != EIA608_COLOR_DEFAULT
                    || screen.fonts[row][i] != eia608_font::REGULAR
                    || screen.backgrounds[row][i] != eia608_background::DEFAULT
                {
                    screen.row_used[row] = true;
                    break;
                }
            }
        }
        for x in x_start..(EIA608_SCREEN_COLUMNS + 1) {
            screen.characters[row][x] = 0;
            screen.colors[row][x] = EIA608_COLOR_DEFAULT;
            screen.fonts[row][x] = eia608_font::REGULAR;
            screen.backgrounds[row][x] = eia608_background::DEFAULT;
        }
    }

    fn clear_screen_row(&mut self, screen_idx: usize, row: usize) {
        self.clear_screen_row_x(screen_idx, row, 0);
    }

    fn clear_screen(&mut self, screen_idx: usize) {
        for i in 0..EIA608_SCREEN_ROWS {
            self.clear_screen_row(screen_idx, i);
        }
    }

    fn writing_screen_index(&self) -> usize {
        match self.mode {
            Eia608Mode::PopUp => 1 - self.i_screen,
            Eia608Mode::RollUp2
            | Eia608Mode::RollUp3
            | Eia608Mode::RollUp4
            | Eia608Mode::PaintOn => self.i_screen,
        }
    }

    fn erase_screen(&mut self, displayed: bool) {
        let idx = if displayed {
            self.i_screen
        } else {
            1 - self.i_screen
        };
        self.clear_screen(idx);
    }

    fn write_char(&mut self, c: u8) {
        let row = self.cursor.row;
        let col = self.cursor.column;
        let idx = self.writing_screen_index();
        let screen = &mut self.screen[idx];

        screen.characters[row][col] = c;
        screen.colors[row][col] = self.color;
        screen.fonts[row][col] = self.font;
        screen.backgrounds[row][col] = self.background;
        screen.row_used[row] = true;
        self.move_cursor(1);
    }

    fn attribute_space(&mut self) {
        if self.cursor.column > 0 {
            self.move_cursor(-1);
        }
        self.write_char(b' ');
    }

    fn erase_char(&mut self) {
        if self.cursor.column == 0 {
            return;
        }
        let row = self.cursor.row;
        let col = self.cursor.column - 1;
        let idx = self.writing_screen_index();
        let screen = &mut self.screen[idx];

        screen.characters[row][col] = 0;
        screen.colors[row][col] = EIA608_COLOR_DEFAULT;
        screen.fonts[row][col] = eia608_font::REGULAR;
        screen.backgrounds[row][col] = eia608_background::DEFAULT;
        self.move_cursor(-1);
    }

    fn erase_to_end_of_row(&mut self) {
        let idx = self.writing_screen_index();
        self.clear_screen_row_x(idx, self.cursor.row, self.cursor.column);
    }

    fn roll_up_rows(&self) -> usize {
        match self.mode {
            Eia608Mode::RollUp2 => 2,
            Eia608Mode::RollUp3 => 3,
            Eia608Mode::RollUp4 => 4,
            _ => 0,
        }
    }

    fn trim_roll_up_window(&mut self) -> bool {
        let rows = self.roll_up_rows();
        if rows == 0 {
            return false;
        }
        let mut changed = false;
        let idx = self.writing_screen_index();
        let limit = self.cursor.row as isize - rows as isize;
        for i in 0..=limit {
            let row = i as usize;
            if self.screen[idx].row_used[row] {
                changed = true;
            }
            self.clear_screen_row(idx, row);
        }
        changed
    }

    fn move_roll_up_window(&mut self, target_row: usize) {
        let rows = self.roll_up_rows();
        let idx = self.writing_screen_index();
        let old = self.screen[idx].clone();

        for i in 0..rows {
            let from = self.cursor.row as isize - i as isize;
            if from >= 0 {
                self.clear_screen_row(idx, from as usize);
            }
        }
        for i in 0..rows {
            let from = self.cursor.row as isize - i as isize;
            let to = target_row as isize - i as isize;
            if from < 0 || to < 0 {
                continue;
            }
            let from = from as usize;
            let to = to as usize;
            let screen = &mut self.screen[idx];
            screen.characters[to] = old.characters[from];
            screen.colors[to] = old.colors[from];
            screen.fonts[to] = old.fonts[from];
            screen.backgrounds[to] = old.backgrounds[from];
            screen.row_used[to] = old.row_used[from];
        }
        self.cursor.row = target_row;
    }

    fn roll_up(&mut self) {
        let keep_lines = self.roll_up_rows();
        if keep_lines == 0 {
            return;
        }
        let idx = self.writing_screen_index();

        self.cursor.column = 0;
        self.color = EIA608_COLOR_DEFAULT;
        self.font = eia608_font::REGULAR;
        self.background = eia608_background::DEFAULT;

        let erase_limit = self.cursor.row as isize - keep_lines as isize;
        for i in 0..erase_limit {
            self.clear_screen_row(idx, i as usize);
        }

        for i in 0..(keep_lines - 1) {
            let row = self.cursor.row as isize - keep_lines as isize + i as isize + 1;
            if row < 0 {
                continue;
            }
            let row = row as usize;
            if row + 1 < EIA608_SCREEN_ROWS {
                let screen = &mut self.screen[idx];
                screen.characters[row] = screen.characters[row + 1];
                screen.colors[row] = screen.colors[row + 1];
                screen.fonts[row] = screen.fonts[row + 1];
                screen.backgrounds[row] = screen.backgrounds[row + 1];
                screen.row_used[row] = screen.row_used[row + 1];
            }
        }
        self.clear_screen_row(idx, self.cursor.row);
    }

    fn parse_channel(&mut self, d: [u8; 2], copy_expected: bool) -> bool {
        const P4: [u8; 16] = [0, 1, 1, 0, 1, 0, 0, 1, 1, 0, 0, 1, 0, 1, 1, 0];
        if P4[(d[0] & 0x0f) as usize] == P4[(d[0] >> 4) as usize]
            || P4[(d[1] & 0x0f) as usize] == P4[(d[1] >> 4) as usize]
        {
            if (d[0] & EIA608_DATA_BITS) < EIA608_CHAR_FIRST
                && !(self.field == 0 && copy_expected)
            {
                self.channel = -1;
            }
            return false;
        }

        let d1 = d[0] & EIA608_DATA_BITS;
        if (eia608_control_byte::FIRST..=(eia608_control_byte::LAST | eia608_control_byte::CHANNEL2))
            .contains(&d1)
        {
            self.channel = 1 + i32::from((d1 & eia608_control_byte::CHANNEL2) != 0);
        } else if d1 < eia608_control_byte::FIRST {
            self.channel = 3;
        }
        true
    }

    fn parse_text_attribute(&mut self, d2: u8) -> u8 {
        let index = (d2 - 0x20) as usize;
        if (PAC2_ATTRIBS[index].font & eia608_font::ITALICS) != 0 {
            self.font = PAC2_ATTRIBS[index].font;
        } else {
            self.color = PAC2_ATTRIBS[index].color;
            self.font = PAC2_ATTRIBS[index].font;
        }
        self.write_char(b' ');
        eia608_status::CHANGED
    }

    fn parse_background(&mut self, d2: u8) -> u8 {
        const PI_BACKGROUND: [u8; 8] = [
            eia608_background::WHITE,
            eia608_background::GREEN,
            eia608_background::BLUE,
            eia608_background::CYAN,
            eia608_background::RED,
            eia608_background::YELLOW,
            eia608_background::MAGENTA,
            eia608_background::BLACK,
        ];
        self.background = PI_BACKGROUND[((d2 - 0x20) >> 1) as usize]
            | if (d2 & 1) != 0 {
                eia608_background::SEMI
            } else {
                0
            };
        self.attribute_space();
        eia608_status::CHANGED
    }

    fn parse_foreground(&mut self, d2: u8) -> u8 {
        if d2 == eia608_attribute_code::BT {
            self.background |= eia608_background::TRANSPARENT;
        } else {
            self.color = Eia608Color::Black;
            self.font = if d2 == eia608_attribute_code::FAU {
                eia608_font::UNDERLINE
            } else {
                eia608_font::REGULAR
            };
        }
        self.attribute_space();
        eia608_status::CHANGED
    }

    fn parse_single(&mut self, dx: u8) -> u8 {
        self.write_char(dx);
        eia608_status::CHANGED
    }

    fn parse_double(&mut self, d2: u8) -> u8 {
        self.write_char(d2 - 0x30 + EIA608_CHAR_SPECIAL);
        eia608_status::CHANGED
    }

    fn parse_extended(&mut self, d1: u8, d2: u8) -> u8 {
        let ch = if d1 == eia608_control_byte::EXTENDED_1 {
            d2 + (EIA608_CHAR_EXTENDED_1 - EIA608_CHAR_FIRST)
        } else {
            d2 + (EIA608_CHAR_EXTENDED_2 - EIA608_CHAR_FIRST)
        };
        self.move_cursor(-1);
        self.write_char(ch);
        eia608_status::CHANGED
    }

    fn parse_misc(&mut self, d2: u8) -> u8 {
        let mut status = eia608_status::DEFAULT;
        match d2 {
            eia608_misc_code::RCL => {
                self.b_text = false;
                self.mode = Eia608Mode::PopUp;
            }
            eia608_misc_code::BS => {
                self.erase_char();
                status = eia608_status::CHANGED;
            }
            eia608_misc_code::AOF | eia608_misc_code::AON => {}
            eia608_misc_code::DER => {
                self.erase_to_end_of_row();
                status = eia608_status::CHANGED;
            }
            eia608_misc_code::RU2 | eia608_misc_code::RU3 | eia608_misc_code::RU4 => {
                self.b_text = false;
                if self.roll_up_rows() == 0 {
                    self.erase_screen(true);
                    self.erase_screen(false);
                    self.cursor.column = 0;
                    self.cursor.row = EIA608_SCREEN_ROWS - 1;
                    status = eia608_status::CHANGED | eia608_status::CAPTION_CLEARED;
                }
                self.mode = match d2 {
                    eia608_misc_code::RU2 => Eia608Mode::RollUp2,
                    eia608_misc_code::RU3 => Eia608Mode::RollUp3,
                    _ => Eia608Mode::RollUp4,
                };
                if self.trim_roll_up_window() {
                    status |= eia608_status::CHANGED;
                }
            }
            eia608_misc_code::FON => {
                self.font |= eia608_font::FLASH;
                self.write_char(b' ');
                status = eia608_status::CHANGED;
            }
            eia608_misc_code::RDC => {
                self.b_text = false;
                self.mode = Eia608Mode::PaintOn;
            }
            eia608_misc_code::TR | eia608_misc_code::RTD => {
                self.b_text = true;
            }
            eia608_misc_code::EDM => {
                self.erase_screen(true);
                status = eia608_status::CHANGED | eia608_status::CAPTION_CLEARED;
            }
            eia608_misc_code::CR => {
                self.roll_up();
                status = eia608_status::CHANGED;
            }
            eia608_misc_code::ENM => {
                self.erase_screen(false);
            }
            eia608_misc_code::EOC => {
                self.b_text = false;
                self.i_screen = 1 - self.i_screen;
                self.mode = Eia608Mode::PopUp;
                self.cursor.column = 0;
                self.cursor.row = 0;
                self.color = EIA608_COLOR_DEFAULT;
                self.font = eia608_font::REGULAR;
                self.background = eia608_background::DEFAULT;
                status = eia608_status::CHANGED | eia608_status::CAPTION_ENDED;
            }
            _ => {}
        }
        status
    }

    fn parse_tab(&mut self, d2: u8) -> u8 {
        if (eia608_tab_code::TO1..=eia608_tab_code::TO3).contains(&d2) {
            let columns = (d2 - eia608_tab_code::TO1 + 1) as i32;
            self.move_cursor(columns);
        }
        eia608_status::DEFAULT
    }

    fn parse_pac(&mut self, d1: u8, mut d2: u8) -> u8 {
        const PI_ROW: [i32; 16] = [11, -1, 1, 2, 3, 4, 12, 13, 14, 15, 5, 6, 7, 8, 9, 10];
        let row_index = (((d1 << 1) & 0x0e) | ((d2 >> 5) & 0x01)) as usize;
        let mut status = eia608_status::DEFAULT;

        if PI_ROW[row_index] <= 0 {
            return eia608_status::DEFAULT;
        }

        let mut row = (PI_ROW[row_index] - 1) as usize;
        let rows = self.roll_up_rows();
        if rows > 0 && row < rows - 1 {
            row = rows - 1;
        }
        if rows > 0 && row != self.cursor.row {
            self.move_roll_up_window(row);
            status = eia608_status::CHANGED;
        } else {
            self.cursor.row = row;
        }

        if d2 >= 0x60 {
            d2 -= 0x60;
        } else if d2 >= 0x40 {
            d2 -= 0x40;
        }
        let attrib = PAC2_ATTRIBS[d2 as usize];
        self.cursor.column = attrib.column;
        self.color = attrib.color;
        self.font = attrib.font;
        self.background = eia608_background::DEFAULT;

        status
    }

    fn parse_data(&mut self, mut d1: u8, d2: u8) -> u8 {
        let mut status = eia608_status::DEFAULT;

        if (eia608_control_byte::FIRST | eia608_control_byte::CHANNEL2
            ..=eia608_control_byte::LAST | eia608_control_byte::CHANNEL2)
            .contains(&d1)
        {
            d1 -= eia608_control_byte::CHANNEL2;
        }

        if self.b_text {
            if d1 == eia608_control_byte::MISC || d1 == eia608_control_byte::MISC_ALT {
                match d2 {
                    eia608_misc_code::RCL
                    | eia608_misc_code::RDC
                    | eia608_misc_code::RU2
                    | eia608_misc_code::RU3
                    | eia608_misc_code::RU4
                    | eia608_misc_code::TR
                    | eia608_misc_code::RTD
                    | eia608_misc_code::EDM
                    | eia608_misc_code::ENM
                    | eia608_misc_code::EOC => return self.parse_misc(d2),
                    _ => {}
                }
            }
            return eia608_status::DEFAULT;
        }

        match d1 {
            eia608_control_byte::BACKGROUND => {
                if (0x20..=0x2f).contains(&d2) {
                    status = self.parse_background(d2);
                }
            }
            eia608_control_byte::MIDROW => {
                if (0x20..=0x2f).contains(&d2) {
                    status = self.parse_text_attribute(d2);
                } else if (0x30..=0x3f).contains(&d2) {
                    status = self.parse_double(d2);
                }
            }
            eia608_control_byte::EXTENDED_1 | eia608_control_byte::EXTENDED_2 => {
                if (0x20..=0x3f).contains(&d2) {
                    status = self.parse_extended(d1, d2);
                }
            }
            eia608_control_byte::MISC | eia608_control_byte::MISC_ALT => {
                if (eia608_misc_code::RCL..=eia608_misc_code::EOC).contains(&d2) {
                    status = self.parse_misc(d2);
                }
            }
            eia608_control_byte::TAB => {
                if (eia608_tab_code::TO1..=eia608_tab_code::TO3).contains(&d2) {
                    status = self.parse_tab(d2);
                } else if (eia608_attribute_code::BT..=eia608_attribute_code::FAU).contains(&d2) {
                    status = self.parse_foreground(d2);
                }
            }
            _ => {}
        }

        if d1 == eia608_control_byte::BACKGROUND {
            if (0x40..=0x5f).contains(&d2) {
                status = self.parse_pac(d1, d2);
            }
        } else if d1 > eia608_control_byte::FIRST
            && d1 <= eia608_control_byte::LAST
            && (0x40..=0x7f).contains(&d2)
        {
            status = self.parse_pac(d1, d2);
        }

        if d1 >= EIA608_CHAR_FIRST {
            status = self.parse_single(d1);
            if d2 >= EIA608_CHAR_FIRST {
                status |= self.parse_single(d2);
            }
        }

        if self.mode == Eia608Mode::PopUp && status == eia608_status::CHANGED {
            status = eia608_status::DEFAULT;
        }

        status
    }

    pub fn parse(&mut self, channel_selected: i32, data: [u8; 2]) -> u8 {
        let d1 = data[0] & EIA608_DATA_BITS;
        let d2 = data[1] & EIA608_DATA_BITS;
        let mut screen_status = eia608_status::DEFAULT;

        if d1 == 0 && d2 == 0 {
            return eia608_status::DEFAULT;
        }

        let last_d1 = self.last.d1;
        let last_d2 = self.last.d2;
        self.last.d1 = 0;
        self.last.d2 = 0;

        if !self.parse_channel(data, last_d1 != 0) {
            return eia608_status::DEFAULT;
        }
        if self.channel != channel_selected {
            return eia608_status::DEFAULT;
        }

        if d1 >= EIA608_CHAR_FIRST {
            screen_status = self.parse_data(d1, d2);
        } else if d1 >= eia608_control_byte::FIRST {
            if d1 != last_d1 || d2 != last_d2 {
                screen_status = self.parse_data(d1, d2);
                self.last.d1 = d1;
                self.last.d2 = d2;
            }
        } else if (eia608_xds_code::CLASS_FIRST..=eia608_xds_code::CLASS_LAST).contains(&d1)
            || d1 == eia608_xds_code::END
        {
            // XDS block / End of XDS block
        }

        if self.b_text {
            return screen_status;
        }
        screen_status | eia608_status::DATA
    }

    pub fn expire(&mut self) {
        self.erase_screen(true);
    }

    pub fn is_displayed(&self) -> bool {
        self.screen[self.i_screen].row_used.iter().any(|&used| used)
    }

    pub fn fill_updater_regions(&self, updater: &mut SubtextUpdaterSys) {
        let screen = &self.screen[self.i_screen];
        let base_align = updater.regions[0].align;
        let base_inner_align = updater.regions[0].inner_align;
        let base_flags = updater.regions[0].flags;
        let mut current_idx = 0usize;

        for i in 0..EIA608_SCREEN_ROWS {
            if !screen.row_used[i] {
                continue;
            }
            let segments = eia608_text_line(screen, i);
            if segments.is_empty() {
                continue;
            }

            if !updater.regions[current_idx].segments.is_empty() {
                let new_region = SubstextUpdaterRegion {
                    align: base_align,
                    inner_align: base_inner_align,
                    flags: base_flags,
                    ..SubstextUpdaterRegion::default()
                };
                updater.regions.push(new_region);
                current_idx = updater.regions.len() - 1;
            }

            updater.regions[current_idx].origin_y = (i as f32) / (EIA608_SCREEN_ROWS as f32);
            updater.regions[current_idx].flags |= UPDT_REGION_ORIGIN_Y_IS_RATIO;
            updater.regions[current_idx].segments = segments;
        }
    }
}

/// Convert a single internal EIA-608 character byte to its UTF-8 string slice.
pub fn eia608_text_utf8(c: u8) -> &'static str {
    match c {
        // Regular line-21 character set exceptions
        0x2a => "\u{00e1}", // lowercase a, acute accent
        0x5c => "\u{00e9}", // lowercase e, acute accent
        0x5e => "\u{00ed}", // lowercase i, acute accent
        0x5f => "\u{00f3}", // lowercase o, acute accent
        0x60 => "\u{00fa}", // lowercase u, acute accent
        0x7b => "\u{00e7}", // lowercase c with cedilla
        0x7c => "\u{00f7}", // division symbol
        0x7d => "\u{00d1}", // uppercase N tilde
        0x7e => "\u{00f1}", // lowercase n tilde
        0x7f => "\u{2588}", // solid block
        // 16 special (two-byte) line-21 characters: 0x11 0x30..=0x3F
        0x80 => "\u{00ae}", // Registered symbol (R)
        0x81 => "\u{00b0}", // degree sign
        0x82 => "\u{00bd}", // 1/2 symbol
        0x83 => "\u{00bf}", // Inverted question mark
        0x84 => "\u{2122}", // Trademark symbol (TM)
        0x85 => "\u{00a2}", // Cents symbol
        0x86 => "\u{00a3}", // Pounds sterling
        0x87 => "\u{266a}", // Music note
        0x88 => "\u{00e0}", // lowercase a, grave accent
        0x89 => "\u{00a0}", // transparent space (NBSP)
        0x8a => "\u{00e8}", // lowercase e, grave accent
        0x8b => "\u{00e2}", // lowercase a, circumflex accent
        0x8c => "\u{00ea}", // lowercase e, circumflex accent
        0x8d => "\u{00ee}", // lowercase i, circumflex accent
        0x8e => "\u{00f4}", // lowercase o, circumflex accent
        0x8f => "\u{00fb}", // lowercase u, circumflex accent
        // 32 extended (two-byte) line-21 characters: 0x12 0x20..=0x3F
        0x90 => "\u{00c1}", // A acute
        0x91 => "\u{00c9}", // E acute
        0x92 => "\u{00d3}", // O acute
        0x93 => "\u{00da}", // U acute
        0x94 => "\u{00dc}", // U diaeresis
        0x95 => "\u{00fc}", // u diaeresis
        0x96 => "\u{2018}", // left single quotation mark
        0x97 => "\u{00a1}", // inverted exclamation mark
        0x98 => "*",        // asterisk
        0x99 => "\u{2019}", // right single quotation mark
        0x9a => "\u{2014}", // em dash
        0x9b => "\u{00a9}", // copyright sign
        0x9c => "\u{2120}", // Service mark
        0x9d => "\u{2022}", // bullet
        0x9e => "\u{201c}", // left double quotation mark
        0x9f => "\u{201d}", // right double quotation mark
        0xa0 => "\u{00c0}", // A grave
        0xa1 => "\u{00c2}", // A circumflex
        0xa2 => "\u{00c7}", // C cedilla
        0xa3 => "\u{00c8}", // E grave
        0xa4 => "\u{00ca}", // E circumflex
        0xa5 => "\u{00cb}", // E diaeresis
        0xa6 => "\u{00eb}", // e diaeresis
        0xa7 => "\u{00ce}", // I circumflex
        0xa8 => "\u{00cf}", // I diaeresis
        0xa9 => "\u{00ef}", // i diaeresis
        0xaa => "\u{00d4}", // O circumflex
        0xab => "\u{00d9}", // U grave
        0xac => "\u{00f9}", // u grave
        0xad => "\u{00db}", // U circumflex
        0xae => "\u{00ab}", // LEFT-POINTING DOUBLE ANGLE QUOTATION MARK
        0xaf => "\u{00bb}", // RIGHT-POINTING DOUBLE ANGLE QUOTATION MARK
        // 32 extended (two-byte) line-21 characters: 0x13 0x20..=0x3F
        0xb0 => "\u{00c3}", // A tilde
        0xb1 => "\u{00e3}", // a tilde
        0xb2 => "\u{00cd}", // I acute
        0xb3 => "\u{00cc}", // I grave
        0xb4 => "\u{00ec}", // i grave
        0xb5 => "\u{00d2}", // O grave
        0xb6 => "\u{00f2}", // o grave
        0xb7 => "\u{00d5}", // O tilde
        0xb8 => "\u{00f5}", // o tilde
        0xb9 => "{",        // Open curly brace
        0xba => "}",        // Closing curly brace
        0xbb => "\\",       // Backslash
        0xbc => "^",        // Caret
        0xbd => "_",        // Underscore
        0xbe => "|",        // Vertical bar
        0xbf => "~",        // Tilde
        0xc0 => "\u{00c4}", // A umlaut
        0xc1 => "\u{00e4}", // a umlaut
        0xc2 => "\u{00d6}", // O umlaut
        0xc3 => "\u{00f6}", // o umlaut
        0xc4 => "\u{00df}", // Esszett
        0xc5 => "\u{00a5}", // Yen symbol
        0xc6 => "\u{00a4}", // Currency symbol
        0xc7 => "\u{00a6}", // Broken bar
        0xc8 => "\u{00c5}", // A ring
        0xc9 => "\u{00e5}", // a ring
        0xca => "\u{00d8}", // O slash
        0xcb => "\u{00f8}", // o slash
        0xcc => "\u{250c}", // box drawings light down and right
        0xcd => "\u{2510}", // box drawings light down and left
        0xce => "\u{2514}", // box drawings light up and right
        0xcf => "\u{2518}", // box drawings light up and left
        _ if c < EIA608_CHAR_SPECIAL => {
            // Standard ASCII printable range 0x20..0x7f (with exceptions handled above)
            const ASCII_TABLE: &str = "\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f\
                 \x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f\
                 \x20!\"#$%&'()*+,-./0123456789:;<=>?\
                 @ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_\
                 `abcdefghijklmnopqrstuvwxyz{|}~\x7f";
            let idx = c as usize;
            &ASCII_TABLE[idx..idx + 1]
        }
        _ => "?",
    }
}

pub fn eia608_text_line(screen: &Eia608Screen, row: usize) -> Vec<TextSegment> {
    let p_char = &screen.characters[row];
    let p_color = &screen.colors[row];
    let p_font = &screen.fonts[row];
    let p_background = &screen.backgrounds[row];

    let mut i_start = 0usize;
    while i_start < EIA608_SCREEN_COLUMNS && p_char[i_start] == 0 {
        i_start += 1;
    }
    let mut i_end = EIA608_SCREEN_COLUMNS - 1;
    while i_end > i_start && p_char[i_end] == 0 {
        i_end -= 1;
    }

    if i_start > i_end {
        return Vec::new();
    }

    let mut b_char_before = [false; EIA608_SCREEN_COLUMNS];
    for x in 1..EIA608_SCREEN_COLUMNS {
        b_char_before[x] = match p_char[x - 1] {
            0 => false,
            b' ' => b_char_before[x - 1],
            _ => true,
        };
    }
    let mut b_char_after = [false; EIA608_SCREEN_COLUMNS];
    for x in (0..(EIA608_SCREEN_COLUMNS - 1)).rev() {
        b_char_after[x] = match p_char[x + 1] {
            0 => false,
            b' ' => b_char_after[x + 1],
            _ => true,
        };
    }

    let mut segments: Vec<TextSegment> = Vec::new();
    let mut current_style = TextStyle {
        style_flags: STYLE_MONOSPACED,
        ..TextStyle::default()
    };
    let mut text = String::new();

    let mut prev_color = EIA608_COLOR_DEFAULT;
    let mut prev_font = eia608_font::REGULAR;
    let mut prev_background = eia608_background::DEFAULT;

    for x in 0..=i_end {
        let b_empty = p_char[x] == 0;
        let color = if b_empty {
            EIA608_COLOR_DEFAULT
        } else {
            p_color[x]
        };
        let font = if b_empty {
            eia608_font::REGULAR
        } else {
            p_font[x]
        };
        let mut background = if b_empty {
            eia608_background::TRANSPARENT
        } else {
            p_background[x]
        };
        let mut c = if b_empty {
            EIA608_CHAR_TRANSPARENT
        } else {
            p_char[x]
        };

        if c == EIA608_CHAR_TRANSPARENT
            && !b_empty
            && !(x > 0 && p_char[x - 1] != 0 && p_char[x - 1] != EIA608_CHAR_TRANSPARENT)
            && !(x < i_end && p_char[x + 1] != 0 && p_char[x + 1] != EIA608_CHAR_TRANSPARENT)
        {
            background = eia608_background::TRANSPARENT;
        }

        if c == b' ' && (!b_char_before[x] || !b_char_after[x]) {
            c = EIA608_CHAR_TRANSPARENT;
        }

        if font != prev_font || color != prev_color || background != prev_background {
            if !text.is_empty() {
                segments.push(TextSegment {
                    text: std::mem::take(&mut text),
                    style: current_style,
                });
                current_style = TextStyle {
                    style_flags: STYLE_MONOSPACED,
                    ..TextStyle::default()
                };
            }

            if (font & eia608_font::ITALICS) != 0 {
                current_style.style_flags |= STYLE_ITALIC;
                current_style.features |= STYLE_HAS_FLAGS;
            }
            if (font & eia608_font::UNDERLINE) != 0 {
                current_style.style_flags |= STYLE_UNDERLINE;
                current_style.features |= STYLE_HAS_FLAGS;
            }
            if (font & eia608_font::FLASH) != 0 {
                current_style.style_flags |= STYLE_BLINK_FOREGROUND;
                current_style.features |= STYLE_HAS_FLAGS;
            }

            if color != EIA608_COLOR_DEFAULT {
                current_style.font_color = RGI_EIA608_COLORS[color as usize];
                current_style.features |= STYLE_HAS_FONT_COLOR;
            }

            if background != eia608_background::DEFAULT {
                current_style.background_color =
                    RGI_EIA608_BACKGROUNDS[(background & 7) as usize];
                current_style.background_alpha =
                    if (background & eia608_background::TRANSPARENT) != 0 {
                        STYLE_ALPHA_TRANSPARENT
                    } else if (background & eia608_background::SEMI) != 0 {
                        0x80
                    } else {
                        STYLE_ALPHA_OPAQUE
                    };
                current_style.style_flags |= STYLE_BACKGROUND;
                current_style.features |=
                    STYLE_HAS_BACKGROUND_COLOR | STYLE_HAS_BACKGROUND_ALPHA | STYLE_HAS_FLAGS;
            }
        }

        text.push_str(eia608_text_utf8(c));

        prev_font = font;
        prev_color = color;
        prev_background = background;
    }

    if !text.is_empty() || !segments.is_empty() {
        segments.push(TextSegment {
            text,
            style: current_style,
        });
    }

    segments
}

// ---------------------------------------------------------------------------
// CEA-708 DTVCC demuxer/decoder bridge (self-contained)
// ---------------------------------------------------------------------------

/// Service data packet produced by DTVCC demuxing for `sid == 1 + cc_channel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Cea708ServicePacket {
    pub sid: u8,
    pub pts: VlcTick,
    pub data: Vec<u8>,
}

/// Self-contained DTVCC packet accumulator and service-channel filter mirroring
/// `CEA708_DTVCC_Demuxer_*` + `DTVCC_ServiceData_Handler` + `CEA708_Decoder_*`.
#[derive(Debug, Clone, Default)]
pub struct Cea708Bridge {
    pub packet_buf: Vec<u8>,
    pub packet_pts: VlcTick,
    pub expected_size: usize,
    pub target_channel: u8,
    pub service_packets: Vec<Cea708ServicePacket>,
}

impl Cea708Bridge {
    pub const DTVCC_MAX_PKT_SIZE: usize = 128;

    pub fn new(target_channel: u8) -> Self {
        Self {
            packet_buf: Vec::with_capacity(Self::DTVCC_MAX_PKT_SIZE),
            packet_pts: VLC_TICK_INVALID,
            expected_size: 0,
            target_channel,
            service_packets: Vec::new(),
        }
    }

    pub fn flush(&mut self) {
        self.packet_buf.clear();
        self.packet_pts = VLC_TICK_INVALID;
        self.expected_size = 0;
    }

    /// Push a 3-byte CEA-708 triplet (`cc_type` in `triplet[0] & 0x03`, `2` = DTVCC data, `3` = DTVCC start).
    pub fn push_triplet(&mut self, pts: VlcTick, triplet: [u8; 3]) {
        let cc_type = triplet[0] & 0x03;
        if cc_type == 3 {
            // DTVCC Packet Start: emit any accumulated complete packet first
            self.emit_if_complete();
            self.packet_buf.clear();
            self.packet_pts = pts;

            let pkt_size_code = triplet[1] & 0x3f;
            self.expected_size = if pkt_size_code == 0 {
                Self::DTVCC_MAX_PKT_SIZE
            } else {
                (pkt_size_code as usize) * 2
            };
            self.packet_buf.push(triplet[2]);
        } else if cc_type == 2 && !self.packet_buf.is_empty() {
            if self.packet_buf.len() < self.expected_size {
                self.packet_buf.push(triplet[1]);
            }
            if self.packet_buf.len() < self.expected_size {
                self.packet_buf.push(triplet[2]);
            }
        }

        if self.expected_size > 0 && self.packet_buf.len() >= self.expected_size {
            self.emit_if_complete();
            self.packet_buf.clear();
            self.expected_size = 0;
        }
    }

    fn emit_if_complete(&mut self) {
        if self.packet_buf.is_empty() {
            return;
        }
        // DTVCC service block parsing (CTA-708-E 6.2)
        let mut pos = 0usize;
        let len = self.packet_buf.len();
        while pos < len {
            let hdr = self.packet_buf[pos];
            pos += 1;
            let mut sid = (hdr >> 5) & 0x07;
            let block_size = (hdr & 0x1f) as usize;
            if sid == 0 && block_size == 0 {
                break; // NULL service block header
            }
            if sid == 7 && pos < len {
                sid = self.packet_buf[pos] & 0x3f;
                pos += 1;
            }
            if pos + block_size > len {
                break;
            }
            if sid == 1 + self.target_channel {
                self.service_packets.push(Cea708ServicePacket {
                    sid,
                    pts: self.packet_pts,
                    data: self.packet_buf[pos..pos + block_size].to_vec(),
                });
            }
            pos += block_size;
        }
    }
}

// ---------------------------------------------------------------------------
// CC 608/708 Decoder (`decoder_sys_t` / `Open` / `Decode` / `Flush` / `Close`)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CcFormatIn {
    pub codec: VlcFourcc,
    pub cc_channel: u8,
    pub reorder_depth: i32,
}

#[derive(Debug, Clone)]
pub struct CcDecoder {
    pub queue: VecDeque<VlcFrame>,
    pub field: i32,
    pub channel: i32,
    pub reorder_depth: i32,
    pub initial_reorder_depth: i32,
    pub eia608: Option<Eia608State>,
    pub cea708: Option<Cea708Bridge>,
    pub b_opaque: bool,
    pub expiry: VlcTick,
    pub fmt_out_codec: VlcFourcc,
    pub subpictures: Vec<CcSubpicture>,
}

impl CcDecoder {
    /// Port of `Open()` from `modules/codec/cc.c`.
    pub fn open(fmt_in: CcFormatIn, b_opaque: bool) -> VlcResult<Self> {
        if (fmt_in.codec != VLC_CODEC_CEA608 || fmt_in.cc_channel > 3)
            && (fmt_in.codec != VLC_CODEC_CEA708 || fmt_in.cc_channel > 63)
        {
            return Err(VlcError::Generic("unsupported closed-caption format or channel".into()));
        }

        let (field, channel, eia608, cea708) = if fmt_in.codec == VLC_CODEC_CEA608 {
            let field = i32::from(fmt_in.cc_channel >> 1);
            let channel = 1 + i32::from(fmt_in.cc_channel & 1);
            (field, channel, Some(Eia608State::new(field)), None)
        } else {
            (
                0,
                i32::from(fmt_in.cc_channel),
                None,
                Some(Cea708Bridge::new(fmt_in.cc_channel)),
            )
        };

        Ok(Self {
            queue: VecDeque::new(),
            field,
            channel,
            reorder_depth: fmt_in.reorder_depth,
            initial_reorder_depth: fmt_in.reorder_depth,
            eia608,
            cea708,
            b_opaque,
            expiry: VLC_TICK_INVALID,
            fmt_out_codec: VLC_CODEC_TEXT,
            subpictures: Vec::new(),
        })
    }

    /// Port of `Flush()` from `modules/codec/cc.c`.
    pub fn flush(&mut self) {
        if let Some(ref mut eia) = self.eia608 {
            eia.init(self.field);
        } else if let Some(ref mut cea) = self.cea708 {
            cea.flush();
        }
        self.queue.clear();
        self.expiry = VLC_TICK_INVALID;
    }

    /// Port of `Push()` from `modules/codec/cc.c`.
    fn push(&mut self, frame: VlcFrame) {
        if self.queue.len() >= CC_MAX_REORDER_SIZE {
            let _ = self.pop(true);
        }

        let mut insert_idx = self.queue.len();
        for (idx, queued) in self.queue.iter().enumerate() {
            if frame.pts == VLC_TICK_INVALID || queued.pts == VLC_TICK_INVALID {
                continue;
            }
            if frame.pts < queued.pts {
                if self.reorder_depth > 0
                    && (self.queue.len() as i32) < self.reorder_depth
                    && idx == 0
                {
                    self.reorder_depth += 1;
                }
                insert_idx = idx;
                break;
            }
        }
        self.queue.insert(insert_idx, frame);
    }

    /// Port of `Pop()` from `modules/codec/cc.c`.
    fn pop(&mut self, forced: bool) -> Option<VlcFrame> {
        if self.queue.is_empty() {
            return None;
        }
        if !forced && self.queue.len() < CC_MAX_REORDER_SIZE {
            if (self.queue.len() as i32) < self.reorder_depth || self.reorder_depth == 0 {
                return None;
            }
        }
        self.queue.pop_front()
    }

    fn do_decode(&mut self, drain: bool) -> bool {
        let Some(frame) = self.pop(drain) else {
            return false;
        };
        self.convert(frame.pts, &frame.data);
        true
    }

    /// Port of `Decode()` from `modules/codec/cc.c`. Pass `None` to drain at EOS.
    pub fn decode(&mut self, frame: Option<VlcFrame>) -> VlcResult<()> {
        let is_none = frame.is_none();
        if let Some(frame) = frame {
            if (frame.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                while self.do_decode(true) {}
                if let Some(ref mut eia) = self.eia608 {
                    eia.init(self.field);
                    self.expiry = VLC_TICK_INVALID;
                } else if let Some(ref mut cea) = self.cea708 {
                    cea.flush();
                }

                if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 || frame.data.is_empty() {
                    return Ok(());
                }
            }

            if self.reorder_depth == 0 && (frame.flags & BLOCK_FLAG_TYPE_B) == 0 {
                while self.do_decode(true) {}
            }

            self.push(frame);
        }

        let no_reorder = self.initial_reorder_depth < 0;
        while self.do_decode(is_none || no_reorder) {}

        Ok(())
    }

    /// Drain produced subpictures since the previous call.
    pub fn take_subpictures(&mut self) -> Vec<CcSubpicture> {
        std::mem::take(&mut self.subpictures)
    }

    /// Port of `Subtitle()` from `modules/codec/cc.c`.
    fn build_subtitle(&self, pts: VlcTick) -> Option<CcSubpicture> {
        if pts == VLC_TICK_INVALID {
            return None;
        }
        let eia = self.eia608.as_ref()?;

        let region = SubstextUpdaterRegion {
            b_absolute: false,
            b_in_window: false,
            align: SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
            inner_align: SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
            flags: UPDT_REGION_IGNORE_BACKGROUND | UPDT_REGION_USES_GRID_COORDINATES,
            ..SubstextUpdaterRegion::default()
        };

        let mut default_style = TextStyle {
            style_flags: STYLE_MONOSPACED,
            font_color: RGI_EIA608_COLORS[EIA608_COLOR_DEFAULT as usize],
            font_relsize: EIA608_VISIBLE * 100.0
                / (EIA608_SCREEN_ROWS as f32)
                / FONT_TO_LINE_HEIGHT_RATIO,
            features: STYLE_HAS_FONT_COLOR | STYLE_HAS_FLAGS,
            ..TextStyle::default()
        };

        if self.b_opaque {
            default_style.background_alpha = STYLE_ALPHA_OPAQUE;
            default_style.features |= STYLE_HAS_BACKGROUND_ALPHA;
            default_style.style_flags |= STYLE_BACKGROUND;
        }

        let mut updater = SubtextUpdaterSys {
            regions: vec![region],
            default_style,
            margin_ratio: EIA608_MARGIN,
        };
        eia.fill_updater_regions(&mut updater);

        Some(CcSubpicture {
            start: pts,
            stop: pts + EIA608_EXPIRY,
            ephemer: true,
            updater,
        })
    }

    /// Port of `Convert()` from `modules/codec/cc.c`.
    fn convert(&mut self, pts: VlcTick, buffer: &[u8]) {
        let mut ticks = 0u64;
        for chunk in buffer.chunks_exact(3) {
            if (chunk[0] & 0x04) != 0 {
                let spupts = if pts == VLC_TICK_INVALID {
                    VLC_TICK_INVALID
                } else {
                    pts + vlc_tick_from_samples(ticks, 1200 / 3)
                };

                if self.eia608.is_some() && i32::from(chunk[0] & 0x03) == self.field {
                    let status = {
                        let eia = self.eia608.as_mut().expect("checked is_some");
                        if self.expiry != VLC_TICK_INVALID && spupts >= self.expiry {
                            eia.expire();
                            self.expiry = VLC_TICK_INVALID;
                        }
                        eia.parse(self.channel, [chunk[1], chunk[2]])
                    };

                    let displayed = self
                        .eia608
                        .as_ref()
                        .map(|e| e.is_displayed())
                        .unwrap_or(false);
                    let renew_due = (status & eia608_status::DATA) != 0
                        && self.expiry != VLC_TICK_INVALID
                        && spupts != VLC_TICK_INVALID
                        && spupts + EIA608_EXPIRY_RENEW >= self.expiry
                        && displayed;

                    if (status & (eia608_status::DISPLAY | eia608_status::CHANGED)) != 0 || renew_due {
                        if let Some(spu) = self.build_subtitle(spupts) {
                            self.expiry = spu.stop;
                            self.subpictures.push(spu);
                        }
                    }
                } else if let Some(ref mut cea) = self.cea708 {
                    if (chunk[0] & 0x03) >= 2 {
                        cea.push_triplet(spupts, [chunk[0], chunk[1], chunk[2]]);
                    }
                }
            }
            ticks += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// Fast deterministic unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Compute odd-parity EIA-608 byte (7-bit payload + odd parity bit 7).
    fn odd_parity(v: u8) -> u8 {
        let low7 = v & 0x7f;
        if low7.count_ones() % 2 == 0 {
            low7 | 0x80
        } else {
            low7
        }
    }

    #[test]
    fn test_eia608_popup_caption_and_utf8() {
        let fmt = CcFormatIn {
            codec: VLC_CODEC_CEA608,
            cc_channel: 0, // field 0, channel 1
            reorder_depth: -1,
        };
        let mut dec = CcDecoder::open(fmt, true).expect("open cc1");
        assert_eq!(dec.fmt_out_codec, VLC_CODEC_TEXT);

        // RCL (0x14 0x20), PAC row 15 col 0 (0x14 0x60), "Hi" + acute 'a' (0x2a), EOC (0x14 0x2f)
        let pairs: &[(u8, u8)] = &[
            (0x14, 0x20),
            (0x14, 0x60),
            (b'H', b'i'),
            (0x2a, 0x00),
            (0x14, 0x2f),
        ];
        let mut payload = Vec::with_capacity(pairs.len() * 3);
        for &(b1, b2) in pairs {
            payload.push(0x04); // valid bit set, field 0
            payload.push(odd_parity(b1));
            payload.push(odd_parity(b2));
        }

        let mut frame = VlcFrame::new(payload);
        frame.pts = VLC_TICK_0 + vlc_tick_from_sec(1);
        dec.decode(Some(frame)).unwrap();

        let spus = dec.take_subpictures();
        assert_eq!(spus.len(), 1);
        assert_eq!(spus[0].start, VLC_TICK_0 + vlc_tick_from_sec(1) + 4 * 2500);
        assert_eq!(spus[0].stop, spus[0].start + EIA608_EXPIRY);
        let region = &spus[0].updater.regions[0];
        assert!((region.origin_y - (14.0 / 15.0)).abs() < 1e-6);
        let combined: String = region.segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(combined, "Hi\u{00e1}");
    }

    #[test]
    fn test_eia608_parity_drop_and_control_dedup() {
        let mut eia = Eia608State::new(0);
        // Doubled control code RCL should be acted on once, second ignored
        let s1 = eia.parse(1, [odd_parity(0x14), odd_parity(0x25)]); // RU2
        assert_ne!(s1 & eia608_status::CAPTION_CLEARED, 0);
        assert_eq!(eia.mode, Eia608Mode::RollUp2);

        // Write text, then repeat same RU2 -> deduplicated
        eia.parse(1, [odd_parity(b'A'), odd_parity(b'B')]);
        eia.parse(1, [odd_parity(0x14), odd_parity(0x2d)]); // CR
        let s_dup = eia.parse(1, [odd_parity(0x14), odd_parity(0x2d)]); // duplicate CR
        assert_eq!(s_dup & eia608_status::CHANGED, 0);

        // Corrupt parity byte (even parity) drops pair
        let bad = eia.parse(1, [odd_parity(b'Z') ^ 0x80, odd_parity(b'Z')]);
        assert_eq!(bad, eia608_status::DEFAULT);
    }

    #[test]
    fn test_reorder_pts_and_cea708_dtvcc() {
        let fmt = CcFormatIn {
            codec: VLC_CODEC_CEA708,
            cc_channel: 0, // service 1
            reorder_depth: 2,
        };
        let mut dec = CcDecoder::open(fmt, false).expect("open cea708");

        // Push out-of-order PTS frames; second frame arrives first in bitstream order
        let mut f1 = VlcFrame::new(vec![0x07, 0x02, (1 << 5) | 2]); // DTVCC start, size 4 bytes, sid=1 len=2
        f1.pts = vlc_tick_from_ms(200);
        let mut f2 = VlcFrame::new(vec![0x07, 0x02, (1 << 5) | 2]);
        f2.pts = vlc_tick_from_ms(100);
        let mut f3 = VlcFrame::new(vec![0x06, b'O', b'K']); // DTVCC continuation for f2's packet
        f3.pts = vlc_tick_from_ms(150);

        dec.decode(Some(f1)).unwrap();
        dec.decode(Some(f2)).unwrap();
        dec.decode(Some(f3)).unwrap();
        dec.decode(None).unwrap(); // drain

        let bridge = dec.cea708.as_ref().unwrap();
        // f2 (100ms) + f3 (150ms) formed a valid sid=1 packet with payload "OK"
        assert!(!bridge.service_packets.is_empty());
        assert_eq!(bridge.service_packets[0].sid, 1);
        assert_eq!(bridge.service_packets[0].pts, vlc_tick_from_ms(100));
        assert_eq!(bridge.service_packets[0].data, b"OK");
    }

    #[test]
    fn test_invalid_channel_rejected() {
        assert!(CcDecoder::open(
            CcFormatIn {
                codec: VLC_CODEC_CEA608,
                cc_channel: 4,
                reorder_depth: 0,
            },
            false
        )
        .is_err());
        assert!(CcDecoder::open(
            CcFormatIn {
                codec: VLC_CODEC_CEA708,
                cc_channel: 64,
                reorder_depth: 0,
            },
            false
        )
        .is_err());
    }
}
