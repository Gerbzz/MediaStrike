//! Pure-Rust port of `videolan/vlc` `src/config/ansi_term.h`.
//!
//! Common declarations and helpers for ANSI terminal handling (SGR escape sequences).
//!
//! # Upstream Provenance
//! - Source: `src/config/ansi_term.h` in `videolan/vlc`
//! - Copyright (C) 1998-2011 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;

/// Constructs a compile-time ANSI SGR (`CSI ... m`) escape sequence string literal,
/// mirroring C's `#define term_seq(x) "\033[" #x "m"`.
macro_rules! term_seq {
    ($code:expr) => {
        concat!("\x1b[", $code, "m")
    };
}

/// ANSI SGR text effect codes documented in `src/config/ansi_term.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum AnsiEffect {
    Normal = 0,
    Bold = 1,
    Dim = 2,
    Italic = 3,
    Underline = 4,
    Reverse = 7,
    Invisible = 8,
    Strike = 9,
}

impl AnsiEffect {
    /// Returns the numeric SGR parameter code for this effect.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Returns the static ANSI escape sequence for this effect.
    pub const fn as_seq(self) -> &'static str {
        match self {
            Self::Normal => TS_RESET,
            Self::Bold => TS_BOLD,
            Self::Dim => TS_DIM,
            Self::Italic => TS_ITALIC,
            Self::Underline => TS_UNDERSCORE,
            Self::Reverse => TS_REVERSE,
            Self::Invisible => TS_INVISIBLE,
            Self::Strike => TS_STRIKE,
        }
    }
}

/// Base ANSI 8-color palette indices (`0..=7`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum AnsiColor {
    Black = 0,
    Red = 1,
    Green = 2,
    Yellow = 3,
    Blue = 4,
    Magenta = 5,
    Cyan = 6,
    White = 7,
}

impl AnsiColor {
    /// Standard foreground color code (Set 1: `30..=37`).
    pub const fn fg_code(self) -> u8 {
        30 + (self as u8)
    }

    /// Bright/high-intensity foreground color code (Set 2: `90..=97`).
    pub const fn fg_bright_code(self) -> u8 {
        90 + (self as u8)
    }

    /// Standard background color code (Set 1: `40..=47`).
    pub const fn bg_code(self) -> u8 {
        40 + (self as u8)
    }

    /// Bright/high-intensity background color code (Set 2: `100..=107`).
    pub const fn bg_bright_code(self) -> u8 {
        100 + (self as u8)
    }

    /// Returns the static standard foreground ANSI escape sequence (`TS_*`).
    pub const fn as_fg_seq(self) -> &'static str {
        match self {
            Self::Black => TS_BLACK,
            Self::Red => TS_RED,
            Self::Green => TS_GREEN,
            Self::Yellow => TS_YELLOW,
            Self::Blue => TS_BLUE,
            Self::Magenta => TS_MAGENTA,
            Self::Cyan => TS_CYAN,
            Self::White => TS_WHITE,
        }
    }

    /// Returns the static bold foreground ANSI escape sequence (`TS_*_BOLD`).
    pub const fn as_fg_bold_seq(self) -> &'static str {
        match self {
            Self::Black => TS_BLACK_BOLD,
            Self::Red => TS_RED_BOLD,
            Self::Green => TS_GREEN_BOLD,
            Self::Yellow => TS_YELLOW_BOLD,
            Self::Blue => TS_BLUE_BOLD,
            Self::Magenta => TS_MAGENTA_BOLD,
            Self::Cyan => TS_CYAN_BOLD,
            Self::White => TS_WHITE_BOLD,
        }
    }
}

/// Reset all terminal attributes (`term_seq(0)`).
pub const TS_RESET: &str = term_seq!("0");
/// Reset attributes then enable bold (`term_seq(0;1)`).
pub const TS_RESET_BOLD: &str = term_seq!("0;1");

/// Enable bold text (`term_seq(1)`).
pub const TS_BOLD: &str = term_seq!("1");
/// Enable dim/faint text (`term_seq(2)`).
pub const TS_DIM: &str = term_seq!("2");
/// Enable italic text (`term_seq(3)`).
pub const TS_ITALIC: &str = term_seq!("3");
/// Enable underlined text (`term_seq(4)`).
pub const TS_UNDERSCORE: &str = term_seq!("4");
/// Enable reverse video (`term_seq(7)`).
pub const TS_REVERSE: &str = term_seq!("7");
/// Enable invisible/concealed text (`term_seq(8)`).
pub const TS_INVISIBLE: &str = term_seq!("8");
/// Enable strikethrough text (`term_seq(9)`).
pub const TS_STRIKE: &str = term_seq!("9");

/// Foreground black (`term_seq(30)`).
pub const TS_BLACK: &str = term_seq!("30");
/// Foreground red (`term_seq(31)`).
pub const TS_RED: &str = term_seq!("31");
/// Foreground green (`term_seq(32)`).
pub const TS_GREEN: &str = term_seq!("32");
/// Foreground yellow (`term_seq(33)`).
pub const TS_YELLOW: &str = term_seq!("33");
/// Foreground blue (`term_seq(34)`).
pub const TS_BLUE: &str = term_seq!("34");
/// Foreground magenta (`term_seq(35)`).
pub const TS_MAGENTA: &str = term_seq!("35");
/// Foreground cyan (`term_seq(36)`).
pub const TS_CYAN: &str = term_seq!("36");
/// Foreground white (`term_seq(37)`).
pub const TS_WHITE: &str = term_seq!("37");

/// Bold foreground black (`term_seq(30;1)`).
pub const TS_BLACK_BOLD: &str = term_seq!("30;1");
/// Bold foreground red (`term_seq(31;1)`).
pub const TS_RED_BOLD: &str = term_seq!("31;1");
/// Bold foreground green (`term_seq(32;1)`).
pub const TS_GREEN_BOLD: &str = term_seq!("32;1");
/// Bold foreground yellow (`term_seq(33;1)`).
pub const TS_YELLOW_BOLD: &str = term_seq!("33;1");
/// Bold foreground blue (`term_seq(34;1)`).
pub const TS_BLUE_BOLD: &str = term_seq!("34;1");
/// Bold foreground magenta (`term_seq(35;1)`).
pub const TS_MAGENTA_BOLD: &str = term_seq!("35;1");
/// Bold foreground cyan (`term_seq(36;1)`).
pub const TS_CYAN_BOLD: &str = term_seq!("36;1");
/// Bold foreground white (`term_seq(37;1)`).
pub const TS_WHITE_BOLD: &str = term_seq!("37;1");

/// Dynamic ANSI SGR sequence builder (`"\x1b[<c1>;<c2>;...m"`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AnsiSequence {
    codes: Vec<u8>,
}

impl AnsiSequence {
    /// Creates an empty SGR sequence builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an SGR sequence from a slice of numeric parameter codes.
    pub fn from_codes(codes: &[u8]) -> Self {
        Self {
            codes: codes.to_vec(),
        }
    }

    /// Appends a text effect code.
    pub fn effect(mut self, effect: AnsiEffect) -> Self {
        self.codes.push(effect.code());
        self
    }

    /// Appends a foreground color code (standard or bright).
    pub fn fg(mut self, color: AnsiColor, bright: bool) -> Self {
        self.codes.push(if bright {
            color.fg_bright_code()
        } else {
            color.fg_code()
        });
        self
    }

    /// Appends a background color code (standard or bright).
    pub fn bg(mut self, color: AnsiColor, bright: bool) -> Self {
        self.codes.push(if bright {
            color.bg_bright_code()
        } else {
            color.bg_code()
        });
        self
    }

    /// Returns the numeric SGR codes in this sequence.
    pub fn codes(&self) -> &[u8] {
        &self.codes
    }
}

impl fmt::Display for AnsiSequence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.codes.is_empty() {
            return Ok(());
        }
        f.write_str("\x1b[")?;
        for (idx, code) in self.codes.iter().enumerate() {
            if idx > 0 {
                f.write_str(";")?;
            }
            write!(f, "{code}")?;
        }
        f.write_str("m")
    }
}

/// Formats an ANSI SGR sequence from numeric codes (e.g. `&[31, 1]` -> `"\x1b[31;1m"`).
pub fn format_term_seq(codes: &[u8]) -> String {
    AnsiSequence::from_codes(codes).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_effect_and_reset_sequences() {
        assert_eq!(TS_RESET, "\x1b[0m");
        assert_eq!(TS_RESET_BOLD, "\x1b[0;1m");
        assert_eq!(TS_BOLD, "\x1b[1m");
        assert_eq!(TS_DIM, "\x1b[2m");
        assert_eq!(TS_ITALIC, "\x1b[3m");
        assert_eq!(TS_UNDERSCORE, "\x1b[4m");
        assert_eq!(TS_REVERSE, "\x1b[7m");
        assert_eq!(TS_INVISIBLE, "\x1b[8m");
        assert_eq!(TS_STRIKE, "\x1b[9m");
        assert_eq!(AnsiEffect::Underline.as_seq(), TS_UNDERSCORE);
    }

    #[test]
    fn test_foreground_and_bold_color_sequences() {
        assert_eq!(TS_BLACK, "\x1b[30m");
        assert_eq!(TS_RED, "\x1b[31m");
        assert_eq!(TS_GREEN, "\x1b[32m");
        assert_eq!(TS_YELLOW, "\x1b[33m");
        assert_eq!(TS_BLUE, "\x1b[34m");
        assert_eq!(TS_MAGENTA, "\x1b[35m");
        assert_eq!(TS_CYAN, "\x1b[36m");
        assert_eq!(TS_WHITE, "\x1b[37m");

        assert_eq!(TS_BLACK_BOLD, "\x1b[30;1m");
        assert_eq!(TS_RED_BOLD, "\x1b[31;1m");
        assert_eq!(TS_GREEN_BOLD, "\x1b[32;1m");
        assert_eq!(TS_YELLOW_BOLD, "\x1b[33;1m");
        assert_eq!(TS_BLUE_BOLD, "\x1b[34;1m");
        assert_eq!(TS_MAGENTA_BOLD, "\x1b[35;1m");
        assert_eq!(TS_CYAN_BOLD, "\x1b[36;1m");
        assert_eq!(TS_WHITE_BOLD, "\x1b[37;1m");
    }

    #[test]
    fn test_color_code_sets_and_builder() {
        assert_eq!(AnsiColor::Red.fg_code(), 31);
        assert_eq!(AnsiColor::Red.fg_bright_code(), 91);
        assert_eq!(AnsiColor::Cyan.bg_code(), 46);
        assert_eq!(AnsiColor::White.bg_bright_code(), 107);
        assert_eq!(AnsiColor::Green.as_fg_seq(), TS_GREEN);
        assert_eq!(AnsiColor::Yellow.as_fg_bold_seq(), TS_YELLOW_BOLD);

        let seq = AnsiSequence::new()
            .fg(AnsiColor::Red, false)
            .effect(AnsiEffect::Bold)
            .to_string();
        assert_eq!(seq, TS_RED_BOLD);
        assert_eq!(format_term_seq(&[0, 1]), TS_RESET_BOLD);
        assert_eq!(format_term_seq(&[]), "");
    }
}
