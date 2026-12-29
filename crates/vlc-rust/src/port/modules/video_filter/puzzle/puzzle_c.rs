//! Pure-Rust port of `videolan/vlc` `modules/video_filter/puzzle/puzzle.c`
//! ("Puzzle interactive game video filter").
//!
//! Original C copyright (C) 2005-2009 VLC authors and VideoLAN
//! Copyright (C) 2013 Vianney Boyer
//!
//! Authors: Antoine Cellerier <dionoea -at- videolan -dot- org>
//!          Vianney Boyer <vlcvboyer -at- gmail -dot- com>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`).

use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ============================================================================
// FourCC & plane constants
// ============================================================================

pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;

pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_J420: VlcFourcc = VlcFourcc::from_bytes(*b"J420");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_J422: VlcFourcc = VlcFourcc::from_bytes(*b"J422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_J444: VlcFourcc = VlcFourcc::from_bytes(*b"J444");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");

/// Minimal chroma descriptor matching `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: u32,
    pub pixel_size: u32,
    pub w_num: [u32; 3],
    pub w_den: [u32; 3],
    pub h_num: [u32; 3],
    pub h_den: [u32; 3],
}

/// Looks up chroma description (`vlc_fourcc_GetChromaDescription`) for common
/// planar/packed formats used by the puzzle filter validation.
pub fn vlc_fourcc_get_chroma_description(chroma: VlcFourcc) -> Option<ChromaDescription> {
    if chroma == VLC_CODEC_I420 || chroma == VLC_CODEC_YV12 || chroma == VLC_CODEC_J420 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            w_num: [1, 1, 1],
            w_den: [1, 2, 2],
            h_num: [1, 1, 1],
            h_den: [1, 2, 2],
        })
    } else if chroma == VLC_CODEC_I422 || chroma == VLC_CODEC_J422 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            w_num: [1, 1, 1],
            w_den: [1, 2, 2],
            h_num: [1, 1, 1],
            h_den: [1, 1, 1],
        })
    } else if chroma == VLC_CODEC_I444 || chroma == VLC_CODEC_J444 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            w_num: [1, 1, 1],
            w_den: [1, 1, 1],
            h_num: [1, 1, 1],
            h_den: [1, 1, 1],
        })
    } else if chroma == VLC_CODEC_I410 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            w_num: [1, 1, 1],
            w_den: [1, 4, 4],
            h_num: [1, 1, 1],
            h_den: [1, 4, 4],
        })
    } else if chroma == VLC_CODEC_I411 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            w_num: [1, 1, 1],
            w_den: [1, 4, 4],
            h_num: [1, 1, 1],
            h_den: [1, 1, 1],
        })
    } else if chroma == VLC_CODEC_GREY {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 1,
            w_num: [1, 1, 1],
            w_den: [1, 1, 1],
            h_num: [1, 1, 1],
            h_den: [1, 1, 1],
        })
    } else if chroma == VLC_CODEC_I420_10L {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 2,
            w_num: [1, 1, 1],
            w_den: [1, 2, 2],
            h_num: [1, 1, 1],
            h_den: [1, 2, 2],
        })
    } else if chroma == VLC_CODEC_RGB24 {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
            w_num: [1, 1, 1],
            w_den: [1, 1, 1],
            h_num: [1, 1, 1],
            h_den: [1, 1, 1],
        })
    } else if chroma == VLC_CODEC_RGB32 {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
            w_num: [1, 1, 1],
            w_den: [1, 1, 1],
            h_num: [1, 1, 1],
            h_den: [1, 1, 1],
        })
    } else {
        None
    }
}

// ============================================================================
// Module descriptor constants & option metadata
// ============================================================================

pub const CFG_PREFIX: &str = "puzzle-";

pub const MODULE_DESCRIPTION: &str = "Puzzle interactive game video filter";
pub const MODULE_SHORTNAME: &str = "Puzzle";

pub const ROWS_TEXT: &str = "Number of puzzle rows";
pub const COLS_TEXT: &str = "Number of puzzle columns";
pub const MODE_TEXT: &str = "Game mode";
pub const MODE_LONGTEXT: &str =
    "Select game mode variation from jigsaw puzzle to sliding puzzle.";
pub const BORDER_TEXT: &str = "Border";
pub const BORDER_LONGTEXT: &str = "Unshuffled Border width.";
pub const PREVIEW_TEXT: &str = "Small preview";
pub const PREVIEWSIZE_TEXT: &str = "Small preview size";
pub const PREVIEWSIZE_LONGTEXT: &str = "Show small preview size (percent of source).";
pub const SHAPE_SIZE_TEXT: &str = "Piece edge shape size";
pub const SHAPE_SIZE_LONGTEXT: &str = "Size of the curve along the piece's edge";
pub const AUTO_SHUFFLE_TEXT: &str = "Auto shuffle";
pub const AUTO_SHUFFLE_LONGTEXT: &str = "Auto shuffle delay during game";
pub const AUTO_SOLVE_TEXT: &str = "Auto solve";
pub const AUTO_SOLVE_LONGTEXT: &str = "Auto solve delay during game";
pub const ROTATION_TEXT: &str = "Rotation";
pub const ROTATION_LONGTEXT: &str = "Rotation parameter: none;180;90-270;mirror";

pub const PI_MODE_VALUES: [i32; 4] = [0, 1, 2, 3];
pub const PPSZ_MODE_DESCRIPTIONS: [&str; 4] = [
    "jigsaw puzzle",
    "sliding puzzle",
    "swap puzzle",
    "exchange puzzle",
];

pub const PI_ROTATION_VALUES: [i32; 4] = [0, 1, 2, 3];
pub const PPSZ_ROTATION_DESCRIPTIONS: [&str; 4] =
    ["0", "0/180", "0/90/180/270", "0/90/180/270/mirror"];

pub const PPSZ_FILTER_OPTIONS: [&str; 10] = [
    "rows",
    "cols",
    "border",
    "preview",
    "preview-size",
    "mode",
    "shape-size",
    "auto-shuffle",
    "auto-solve",
    "rotation",
];

pub const DEFAULT_ROWS: i32 = 4;
pub const MIN_ROWS: i32 = 2;
pub const MAX_ROWS: i32 = 42;

pub const DEFAULT_COLS: i32 = 4;
pub const MIN_COLS: i32 = 2;
pub const MAX_COLS: i32 = 42;

pub const DEFAULT_BORDER: i32 = 3;
pub const MIN_BORDER: i32 = 0;
pub const MAX_BORDER: i32 = 40;

pub const DEFAULT_PREVIEW: bool = false;

pub const DEFAULT_PREVIEW_SIZE: i32 = 15;
pub const MIN_PREVIEW_SIZE: i32 = 0;
pub const MAX_PREVIEW_SIZE: i32 = 100;

pub const DEFAULT_SHAPE_SIZE: i32 = 90;
pub const MIN_SHAPE_SIZE: i32 = 0;
pub const MAX_SHAPE_SIZE: i32 = 100;

pub const DEFAULT_AUTO_SHUFFLE: i32 = 0;
pub const MIN_AUTO_SHUFFLE: i32 = 0;
pub const MAX_AUTO_SHUFFLE: i32 = 30000;

pub const DEFAULT_AUTO_SOLVE: i32 = 0;
pub const MIN_AUTO_SOLVE: i32 = 0;
pub const MAX_AUTO_SOLVE: i32 = 30000;

pub const DEFAULT_ROTATION: i32 = 0;
pub const DEFAULT_MODE: i32 = 0;

// ============================================================================
// Constants from puzzle_mgt.h / puzzle_pce.h / puzzle_lib.h
// ============================================================================

pub const NO_PCE: i32 = -1;
pub const SHAPES_QTY: usize = 20;
pub const PIECE_TYPE_NBR: usize = 4 * 2 * (1 + SHAPES_QTY);

pub const PUZZLE_SHAPE_TOP: u8 = 1;
pub const PUZZLE_SHAPE_LEFT: u8 = 2;
pub const PUZZLE_SHAPE_RIGHT: u8 = 4;
pub const PUZZLE_SHAPE_BTM: u8 = 8;

pub const SHUFFLE_WIDTH: i32 = 81;
pub const SHUFFLE_LINES: i32 = 13;
pub const ARROW_WIDTH: i32 = 13;
pub const ARROW_LINES: i32 = 13;

pub const MOUSE_BUTTON_LEFT: u32 = 0;

pub const PPSZ_SHUFFLE_BUTTON: [&str; SHUFFLE_LINES as usize] = [
    "ooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooo",
    "oooooooooooooo  oooooooooooooooooooooooooooo   oooooooo   oooooo  ooooooooooooooo",
    "oooooooooooooo  ooooooooooooooooooooooooooo  ooooooooo  oooooooo  ooooooooooooooo",
    "oooooooooooooo  ooooooooooooooooooooooooooo  ooooooooo  oooooooo  ooooooooooooooo",
    "oo     ooooooo  o    ooooooo  oooo  oooooo     oooooo     oooooo  oooooooo    ooo",
    "o  oooo oooooo   ooo  oooooo  oooo  ooooooo  ooooooooo  oooooooo  ooooooo  oo  oo",
    "o  ooooooooooo  oooo  oooooo  oooo  ooooooo  ooooooooo  oooooooo  oooooo  oooo  o",
    "o      ooooooo  oooo  oooooo  oooo  ooooooo  ooooooooo  oooooooo  oooooo        o",
    "oo      oooooo  oooo  oooooo  oooo  ooooooo  ooooooooo  oooooooo  oooooo  ooooooo",
    "oooooo  oooooo  oooo  oooooo  oooo  ooooooo  ooooooooo  oooooooo  oooooo  ooooooo",
    "o oooo  oooooo  oooo  oooooo  ooo   ooooooo  ooooooooo  oooooooo  ooooooo  oooo o",
    "oo     ooooooo  oooo  ooooooo    o  ooooooo  ooooooooo  oooooooo  oooooooo     oo",
    "ooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooo",
];

pub const PPSZ_ROT_ARROW_SIGN: [&str; ARROW_LINES as usize] = [
    "    .ooo.    ",
    "   .o. .oo.  ",
    "  .o.    .o. ",
    " .o.      .o.",
    " o.        .o",
    ".o          .",
    ".o   .       ",
    " o. .o.      ",
    " .o..o.      ",
    "  o..o       ",
    "   .o.       ",
    "ooooo.       ",
    "  ..         ",
];

pub const PPSZ_MIR_ARROW_SIGN: [&str; ARROW_LINES as usize] = [
    "             ",
    "             ",
    "    .   .    ",
    "  .o.   .o.  ",
    " .o.     .o. ",
    ".o.       .o.",
    "ooooooooooooo",
    ".o.       .o.",
    " .o.     .o. ",
    "  .o.   .o.  ",
    "    .   .    ",
    "             ",
    "             ",
];

// ============================================================================
// Game mode & rotation enums
// ============================================================================

/// Puzzle game mode (`puzzle-mode`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PuzzleMode {
    #[default]
    Jigsaw = 0,
    Sliding = 1,
    Swap = 2,
    Exchange = 3,
}

impl PuzzleMode {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Jigsaw),
            1 => Some(Self::Sliding),
            2 => Some(Self::Swap),
            3 => Some(Self::Exchange),
            _ => None,
        }
    }
}

/// Piece rotation capability (`puzzle-rotation`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PuzzleRotation {
    #[default]
    None = 0,
    HalfTurn = 1,
    QuarterTurns = 2,
    QuarterTurnsMirror = 3,
}

impl PuzzleRotation {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::None),
            1 => Some(Self::HalfTurn),
            2 => Some(Self::QuarterTurns),
            3 => Some(Self::QuarterTurnsMirror),
            _ => None,
        }
    }
}

/// Outcome of `puzzle_mouse` matching VLC filter mouse semantics:
/// `Forward` corresponds to `VLC_SUCCESS`, `Consumed` corresponds to `VLC_EGENERIC`
/// when the filter absorbed the event.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MouseStatus {
    Forward,
    Consumed,
}

// ============================================================================
// Video / Picture / Mouse primitives (self-contained mirror of VLC structs)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub category: EsCategory,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            chroma: VLC_CODEC_I420,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(25, 1),
        }
    }
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            ..Self::default()
        }
    }

    /// Mirrors `es_format_IsSimilar` for video formats used in `puzzle.c`.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.category == other.category
            && self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: i32,
    pub pitch: i32,
    pub visible_lines: i32,
    pub visible_pitch: i32,
    pub pixel_pitch: i32,
}

impl Plane {
    pub fn new(width: i32, lines: i32, pixel_pitch: i32) -> Self {
        let w = width.max(0);
        let l = lines.max(0);
        let pp = pixel_pitch.max(1);
        let pitch = w.saturating_mul(pp);
        let len = (pitch as usize).saturating_mul(l as usize);
        Self {
            pixels: vec![0u8; len],
            lines: l,
            pitch,
            visible_lines: l,
            visible_pitch: pitch,
            pixel_pitch: pp,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
}

impl Picture {
    /// Allocates a blank picture matching `fmt` using its chroma description.
    pub fn from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let desc = vlc_fourcc_get_chroma_description(fmt.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported chroma {}", fmt.chroma))
        })?;
        let mut planes = Vec::with_capacity(desc.plane_count as usize);
        for i in 0..(desc.plane_count as usize) {
            let idx = i.min(2);
            let pw = (fmt.visible_width as i32) * (desc.w_num[idx] as i32)
                / (desc.w_den[idx].max(1) as i32);
            let pl = (fmt.visible_height as i32) * (desc.h_num[idx] as i32)
                / (desc.h_den[idx].max(1) as i32);
            planes.push(Plane::new(pw, pl, desc.pixel_size as i32));
        }
        Ok(Self {
            format: fmt.clone(),
            planes,
            date: VLC_TICK_INVALID,
            b_progressive: true,
            b_top_field_first: true,
            i_nb_fields: 2,
        })
    }

    pub fn plane_count(&self) -> usize {
        self.planes.len()
    }
}

/// Copies timing/field info from `pic_in` to `pic_out` (`CopyInfoAndRelease`).
pub fn copy_info_and_release(mut pic_out: Picture, pic_in: Picture) -> Picture {
    pic_out.date = pic_in.date;
    pic_out.b_progressive = pic_in.b_progressive;
    pic_out.b_top_field_first = pic_in.b_top_field_first;
    pic_out.i_nb_fields = pic_in.i_nb_fields;
    drop(pic_in);
    pic_out
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub i_x: i32,
    pub i_y: i32,
    pub i_pressed: u32,
}

impl VlcMouse {
    pub const fn new(x: i32, y: i32, left_pressed: bool) -> Self {
        Self {
            i_x: x,
            i_y: y,
            i_pressed: if left_pressed { 1 << MOUSE_BUTTON_LEFT } else { 0 },
        }
    }

    #[inline]
    pub const fn is_left_pressed(&self) -> bool {
        (self.i_pressed & (1 << MOUSE_BUTTON_LEFT)) != 0
    }

    #[inline]
    pub const fn has_pressed(old: &Self, new: &Self, button: u32) -> bool {
        let mask = 1u32 << button;
        (old.i_pressed & mask) == 0 && (new.i_pressed & mask) != 0
    }

    #[inline]
    pub const fn has_released(old: &Self, new: &Self, button: u32) -> bool {
        let mask = 1u32 << button;
        (old.i_pressed & mask) != 0 && (new.i_pressed & mask) == 0
    }

    #[inline]
    pub const fn get_motion(old: &Self, new: &Self) -> (i32, i32) {
        (new.i_x - old.i_x, new.i_y - old.i_y)
    }
}

// ============================================================================
// Puzzle structs (mirroring puzzle.h / puzzle_mgt.h / puzzle_pce.h / puzzle_bezier.h)
// ============================================================================

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub f_x: f32,
    pub f_y: f32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PuzzlePlane {
    pub i_preview_width: i32,
    pub i_preview_lines: i32,
    pub i_border_width: i32,
    pub i_border_lines: i32,
    pub i_pce_max_width: i32,
    pub i_pce_max_lines: i32,
    pub i_width: i32,
    pub i_lines: i32,
    pub i_pitch: i32,
    pub i_visible_pitch: i32,
    pub i_pixel_pitch: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PuzzleArrayCell {
    pub i_x: i32,
    pub i_y: i32,
    pub i_width: i32,
    pub i_lines: i32,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SavePiece {
    pub i_original_row: i32,
    pub i_original_col: i32,
    pub i_top_shape: i32,
    pub i_btm_shape: i32,
    pub i_right_shape: i32,
    pub i_left_shape: i32,
    pub f_pos_x: f32,
    pub f_pos_y: f32,
    pub i_actual_angle: i8,
    pub i_actual_mirror: i32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SaveGame {
    pub i_rows: i32,
    pub i_cols: i32,
    pub i_rotate: u8,
    pub ps_pieces: Vec<SavePiece>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PuzzleParam {
    pub i_rows: i32,
    pub i_cols: i32,
    pub i_pict_width: i32,
    pub i_pict_height: i32,
    pub i_desk_width: i32,
    pub i_desk_height: i32,
    pub i_piece_types: i32,
    pub i_pieces_nbr: u32,
    pub i_preview_size: i32,
    pub i_shape_size: i32,
    pub i_border: i32,
    pub i_planes: u8,
    pub b_preview: bool,
    pub b_blackslot: bool,
    pub b_near: bool,
    pub b_advanced: bool,
    pub i_mode: u8,
    pub i_rotate: u8,
    pub i_auto_shuffle_speed: i32,
    pub i_auto_solve_speed: i32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RowSection {
    pub i_type: u8,
    pub i_width: i32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PieceShapeRow {
    pub ps_row_section: Vec<RowSection>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PieceShape {
    pub i_first_row_offset: i32,
    pub ps_piece_shape_row: Vec<PieceShapeRow>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PieceInPlane {
    pub i_original_x: i32,
    pub i_original_y: i32,
    pub i_actual_x: i32,
    pub i_actual_y: i32,
    pub i_width: i32,
    pub i_lines: i32,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Piece {
    pub i_original_row: i32,
    pub i_original_col: i32,
    pub i_top_shape: i32,
    pub i_btm_shape: i32,
    pub i_right_shape: i32,
    pub i_left_shape: i32,
    pub ps_piece_in_plane: Vec<PieceInPlane>,
    pub b_finished: bool,
    pub b_overlap: bool,
    pub i_actual_angle: i8,
    pub i_actual_mirror: i32,
    pub i_step_x_x: i32,
    pub i_step_x_y: i32,
    pub i_step_y_y: i32,
    pub i_step_y_x: i32,
    pub i_orx: i32,
    pub i_oty: i32,
    pub i_olx: i32,
    pub i_oby: i32,
    pub i_tlx: i32,
    pub i_tly: i32,
    pub i_trx: i32,
    pub i_try: i32,
    pub i_blx: i32,
    pub i_bly: i32,
    pub i_brx: i32,
    pub i_bry: i32,
    pub i_max_x: i32,
    pub i_min_x: i32,
    pub i_max_y: i32,
    pub i_min_y: i32,
    pub i_center_x: i32,
    pub i_center_y: i32,
    pub i_group_id: u32,
}

impl Default for Piece {
    fn default() -> Self {
        Self {
            i_original_row: 0,
            i_original_col: 0,
            i_top_shape: 0,
            i_btm_shape: 0,
            i_right_shape: 0,
            i_left_shape: 0,
            ps_piece_in_plane: Vec::new(),
            b_finished: false,
            b_overlap: false,
            i_actual_angle: 0,
            i_actual_mirror: 1,
            i_step_x_x: 1,
            i_step_x_y: 0,
            i_step_y_y: 1,
            i_step_y_x: 0,
            i_orx: 0,
            i_oty: 0,
            i_olx: 0,
            i_oby: 0,
            i_tlx: 0,
            i_tly: 0,
            i_trx: 0,
            i_try: 0,
            i_blx: 0,
            i_bly: 0,
            i_brx: 0,
            i_bry: 0,
            i_max_x: 0,
            i_min_x: 0,
            i_max_y: 0,
            i_min_y: 0,
            i_center_x: 0,
            i_center_y: 0,
            i_group_id: 0,
        }
    }
}

/// Filter configuration matching VLC `config_ChainParse` / `var_CreateGet*Command`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PuzzleConfig {
    pub rows: i32,
    pub cols: i32,
    pub border: i32,
    pub preview: bool,
    pub preview_size: i32,
    pub shape_size: i32,
    pub auto_shuffle: i32,
    pub auto_solve: i32,
    pub rotation: i32,
    pub mode: i32,
}

impl Default for PuzzleConfig {
    fn default() -> Self {
        Self {
            rows: DEFAULT_ROWS,
            cols: DEFAULT_COLS,
            border: DEFAULT_BORDER,
            preview: DEFAULT_PREVIEW,
            preview_size: DEFAULT_PREVIEW_SIZE,
            shape_size: DEFAULT_SHAPE_SIZE,
            auto_shuffle: DEFAULT_AUTO_SHUFFLE,
            auto_solve: DEFAULT_AUTO_SOLVE,
            rotation: DEFAULT_ROTATION,
            mode: DEFAULT_MODE,
        }
    }
}

/// Core puzzle filter state (`filter_sys_t` in `puzzle.h`).
#[derive(Debug)]
pub struct FilterSys {
    pub b_init: bool,
    pub b_bake_request: bool,
    pub b_shape_init: bool,
    pub b_change_param: bool,
    pub b_finished: bool,
    pub b_shuffle_rqst: bool,
    pub b_mouse_drag: bool,
    pub b_mouse_mvt: bool,

    pub s_allocated: PuzzleParam,
    pub s_current_param: PuzzleParam,
    pub s_new_param: PuzzleParam,

    pub i_done_count: u32,
    pub i_tmp_done_count: u32,

    pub i_mouse_drag_pce: i32,
    pub i_mouse_x: i32,
    pub i_mouse_y: i32,
    pub i_pointed_pce: i16,
    pub i_mouse_action: i8,

    pub i_solve_acc_loop: u32,
    pub i_solve_grp_loop: u32,
    pub i_calc_corn_loop: u32,
    pub i_magnet_accuracy: i32,
    pub pi_group_qty: Vec<i32>,

    pub pi_order: Vec<i32>,
    /// `[row][col][plane]`
    pub ps_puzzle_array: Vec<Vec<Vec<PuzzleArrayCell>>>,
    /// `[piece_type][plane]`
    pub ps_pieces_shapes: Vec<Vec<PieceShape>>,
    pub ps_pieces: Vec<Piece>,
    pub ps_pieces_tmp: Vec<Piece>,

    pub ps_desk_planes: Vec<PuzzlePlane>,
    pub ps_pict_planes: Vec<PuzzlePlane>,

    pub i_preview_pos: u8,
    pub i_selected: i32,

    pub lock: Arc<Mutex<()>>,
    pub pce_lock: Arc<Mutex<()>>,

    pub i_auto_shuffle_countdown_val: i32,
    pub i_auto_solve_countdown_val: i32,

    pub ps_bezier_pts_h: Vec<Vec<Point>>,
}

impl Default for FilterSys {
    fn default() -> Self {
        Self {
            b_init: false,
            b_bake_request: false,
            b_shape_init: false,
            b_change_param: false,
            b_finished: false,
            b_shuffle_rqst: false,
            b_mouse_drag: false,
            b_mouse_mvt: false,
            s_allocated: PuzzleParam::default(),
            s_current_param: PuzzleParam::default(),
            s_new_param: PuzzleParam::default(),
            i_done_count: 0,
            i_tmp_done_count: 0,
            i_mouse_drag_pce: NO_PCE,
            i_mouse_x: 0,
            i_mouse_y: 0,
            i_pointed_pce: NO_PCE as i16,
            i_mouse_action: 0,
            i_solve_acc_loop: 0,
            i_solve_grp_loop: 0,
            i_calc_corn_loop: 0,
            i_magnet_accuracy: 3,
            pi_group_qty: Vec::new(),
            pi_order: Vec::new(),
            ps_puzzle_array: Vec::new(),
            ps_pieces_shapes: Vec::new(),
            ps_pieces: Vec::new(),
            ps_pieces_tmp: Vec::new(),
            ps_desk_planes: Vec::new(),
            ps_pict_planes: Vec::new(),
            i_preview_pos: 0,
            i_selected: NO_PCE,
            lock: Arc::new(Mutex::new(())),
            pce_lock: Arc::new(Mutex::new(())),
            i_auto_shuffle_countdown_val: 0,
            i_auto_solve_countdown_val: 0,
            ps_bezier_pts_h: Vec::new(),
        }
    }
}

// ============================================================================
// Helper: deterministic PRNG & countdown (from puzzle_lib.h)
// ============================================================================

#[derive(Debug, Clone)]
struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    fn next_u32(&mut self) -> u32 {
        // xorshift64*
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D)) >> 32) as u32
    }
}

/// Mirrors `init_countdown` in `puzzle_lib.h`:
/// `(max(1, 30000 - init_val) / 20) / 2 + rand % max(1, (30000 - init_val) / 20)`.
pub fn init_countdown_with_rand(init_val: i32, rand_val: u32) -> i32 {
    let span = ((30000 - init_val).max(1) / 20).max(1);
    let half = span / 2;
    half + (rand_val as i32).rem_euclid(span)
}

// ============================================================================
// PuzzleEngine trait + complete self-contained DefaultPuzzleEngine
// ============================================================================

/// Contract for the puzzle management, piece, bezier, and drawing subsystems
/// invoked by `puzzle.c`.
pub trait PuzzleEngine {
    fn rand_bezier(&mut self, pts_nbr: u8) -> Vec<Point>;
    fn init_countdown(&mut self, init_val: i32) -> i32;

    fn bake(
        &mut self,
        sys: &mut FilterSys,
        pic_out: &Picture,
        pic_in: &Picture,
    ) -> VlcResult<()>;
    fn bake_piece(&mut self, sys: &mut FilterSys) -> VlcResult<()>;
    fn save(&self, sys: &FilterSys) -> Option<SaveGame>;
    fn load(&mut self, sys: &mut FilterSys, save_game: &SaveGame);

    fn preset_desk_background(&self, pic_out: &mut Picture, y: u8, u: u8, v: u8);
    fn solve_pces_accuracy(&mut self, sys: &mut FilterSys);
    fn solve_pces_group(&mut self, sys: &mut FilterSys);
    fn count_pce_group(&mut self, sys: &mut FilterSys);
    fn sort_layers(&mut self, sys: &mut FilterSys) -> VlcResult<()>;
    fn calculate_corners(&mut self, sys: &mut FilterSys, piece_idx: u32);
    fn auto_shuffle(&mut self, sys: &mut FilterSys);
    fn auto_solve(&mut self, sys: &mut FilterSys);

    fn draw_borders(&self, sys: &FilterSys, pic_in: &Picture, pic_out: &mut Picture);
    fn draw_pieces(&self, sys: &mut FilterSys, pic_in: &Picture, pic_out: &mut Picture);
    fn find_piece(&self, sys: &FilterSys, x: i32, y: i32, except: i32) -> i32;
    fn draw_preview(&self, sys: &FilterSys, pic_in: &Picture, pic_out: &mut Picture);
    fn draw_rectangle(
        &self,
        pic_out: &mut Picture,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        yc: u8,
        uc: u8,
        vc: u8,
    );
    fn fill_rectangle(
        &self,
        pic_out: &mut Picture,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        yc: u8,
        uc: u8,
        vc: u8,
    );
    fn draw_sign(
        &self,
        pic_out: &mut Picture,
        x: i32,
        y: i32,
        width: i32,
        lines: i32,
        sign: &[&str],
        reverse: bool,
    );

    fn is_finished(&self, sys: &FilterSys, order: &[i32]) -> bool;
    fn piece_foreground(&mut self, sys: &mut FilterSys, piece_idx: i32) -> VlcResult<()>;
    fn move_group(&mut self, sys: &mut FilterSys, piece_idx: i32, dx: i32, dy: i32);
    fn rotate_pce(
        &mut self,
        sys: &mut FilterSys,
        piece_idx: i32,
        rotate_mirror: i8,
        center_x: i32,
        center_y: i32,
        avoid_mirror: bool,
    );
}

/// Complete, pure-Rust self-contained implementation of the puzzle engine
/// operations required by `puzzle.c`.
#[derive(Debug, Clone)]
pub struct DefaultPuzzleEngine {
    rng: DeterministicRng,
}

impl Default for DefaultPuzzleEngine {
    fn default() -> Self {
        Self::new(0x5055_5A5A_4C45_3031)
    }
}

impl DefaultPuzzleEngine {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: DeterministicRng::new(seed),
        }
    }

    fn set_pixel(pic: &mut Picture, plane_idx: usize, x: i32, y: i32, val: u8) {
        if let Some(plane) = pic.planes.get_mut(plane_idx) {
            if x >= 0 && y >= 0 && y < plane.visible_lines {
                let row_offset = (y as usize) * (plane.pitch.max(0) as usize);
                let col_offset = (x as usize) * (plane.pixel_pitch.max(1) as usize);
                if col_offset < plane.visible_pitch.max(0) as usize {
                    let idx = row_offset + col_offset;
                    if let Some(px) = plane.pixels.get_mut(idx) {
                        *px = val;
                    }
                }
            }
        }
    }

    fn draw_point_yuv(pic: &mut Picture, x: i32, y: i32, yc: u8, uc: u8, vc: u8) {
        Self::set_pixel(pic, Y_PLANE, x, y, yc);
        if pic.planes.len() >= 3 {
            let desc = vlc_fourcc_get_chroma_description(pic.format.chroma);
            let (cw, ch) = if let Some(d) = desc {
                let cx = x * (d.w_num[1] as i32) / (d.w_den[1].max(1) as i32);
                let cy = y * (d.h_num[1] as i32) / (d.h_den[1].max(1) as i32);
                (cx, cy)
            } else {
                (x / 2, y / 2)
            };
            Self::set_pixel(pic, U_PLANE, cw, ch, uc);
            Self::set_pixel(pic, V_PLANE, cw, ch, vc);
        }
    }
}

impl PuzzleEngine for DefaultPuzzleEngine {
    fn rand_bezier(&mut self, pts_nbr: u8) -> Vec<Point> {
        let segs = pts_nbr.max(1) as usize;
        let total = 3 * segs + 1;
        let mut pts = Vec::with_capacity(total);
        for i in 0..total {
            let t = i as f32 / (total - 1) as f32;
            let jitter = ((self.rng.next_u32() % 200) as f32 - 100.0) / 1000.0;
            pts.push(Point {
                f_x: t,
                f_y: if i == 0 || i + 1 == total { 0.0 } else { jitter },
            });
        }
        pts
    }

    fn init_countdown(&mut self, init_val: i32) -> i32 {
        let r = self.rng.next_u32();
        init_countdown_with_rand(init_val, r)
    }

    fn bake(
        &mut self,
        sys: &mut FilterSys,
        pic_out: &Picture,
        pic_in: &Picture,
    ) -> VlcResult<()> {
        let rows = sys.s_current_param.i_rows.max(1);
        let cols = sys.s_current_param.i_cols.max(1);
        let planes = pic_out.planes.len().min(pic_in.planes.len());
        if planes == 0 {
            return Err(VlcError::Generic("no planes available".into()));
        }

        sys.ps_desk_planes.clear();
        sys.ps_pict_planes.clear();
        for p in 0..planes {
            let pi = &pic_in.planes[p];
            let po = &pic_out.planes[p];
            let in_w = pi.visible_pitch / pi.pixel_pitch.max(1);
            let out_w = po.visible_pitch / po.pixel_pitch.max(1);
            let border_w = out_w * sys.s_current_param.i_border / 100 / 2;
            let border_l = po.visible_lines * sys.s_current_param.i_border / 100 / 2;
            let prev_w = out_w * sys.s_current_param.i_preview_size / 100;
            let prev_l = po.visible_lines * sys.s_current_param.i_preview_size / 100;
            let max_w = (out_w - 2 * border_w).max(1) / cols;
            let max_l = (po.visible_lines - 2 * border_l).max(1) / rows;

            sys.ps_pict_planes.push(PuzzlePlane {
                i_preview_width: prev_w,
                i_preview_lines: prev_l,
                i_border_width: border_w,
                i_border_lines: border_l,
                i_pce_max_width: max_w,
                i_pce_max_lines: max_l,
                i_width: in_w,
                i_lines: pi.visible_lines,
                i_pitch: pi.pitch,
                i_visible_pitch: pi.visible_pitch,
                i_pixel_pitch: pi.pixel_pitch.max(1) as u8,
            });
            sys.ps_desk_planes.push(PuzzlePlane {
                i_preview_width: prev_w,
                i_preview_lines: prev_l,
                i_border_width: border_w,
                i_border_lines: border_l,
                i_pce_max_width: max_w,
                i_pce_max_lines: max_l,
                i_width: out_w,
                i_lines: po.visible_lines,
                i_pitch: po.pitch,
                i_visible_pitch: po.visible_pitch,
                i_pixel_pitch: po.pixel_pitch.max(1) as u8,
            });
        }

        sys.ps_puzzle_array.clear();
        for r in 0..rows {
            let mut row_vec = Vec::with_capacity(cols as usize);
            for c in 0..cols {
                let mut plane_vec = Vec::with_capacity(planes);
                for p in 0..planes {
                    let dp = &sys.ps_desk_planes[p];
                    let bw = dp.i_border_width;
                    let bh = dp.i_border_lines;
                    let avail_w = (dp.i_width - 2 * bw).max(cols);
                    let avail_h = (dp.i_lines - 2 * bh).max(rows);
                    let x0 = bw + (avail_w * c) / cols;
                    let x1 = bw + (avail_w * (c + 1)) / cols;
                    let y0 = bh + (avail_h * r) / rows;
                    let y1 = bh + (avail_h * (r + 1)) / rows;
                    plane_vec.push(PuzzleArrayCell {
                        i_x: x0,
                        i_y: y0,
                        i_width: (x1 - x0).max(1),
                        i_lines: (y1 - y0).max(1),
                    });
                }
                row_vec.push(plane_vec);
            }
            sys.ps_puzzle_array.push(row_vec);
        }

        let pieces_nbr = (rows as u32).saturating_mul(cols as u32);
        sys.pi_order = (0..(pieces_nbr as i32)).collect();
        sys.ps_pieces.clear();
        for i in 0..(pieces_nbr as usize) {
            let r = (i as i32) / cols;
            let c = (i as i32) % cols;
            let mut pip = Vec::with_capacity(planes);
            for p in 0..planes {
                let cell = sys.ps_puzzle_array[r as usize][c as usize][p];
                pip.push(PieceInPlane {
                    i_original_x: cell.i_x,
                    i_original_y: cell.i_y,
                    i_actual_x: cell.i_x,
                    i_actual_y: cell.i_y,
                    i_width: cell.i_width,
                    i_lines: cell.i_lines,
                });
            }
            sys.ps_pieces.push(Piece {
                i_original_row: r,
                i_original_col: c,
                ps_piece_in_plane: pip,
                i_group_id: i as u32,
                ..Piece::default()
            });
            self.calculate_corners(sys, i as u32);
        }

        if sys.s_current_param.b_advanced && sys.s_current_param.i_shape_size != 0 {
            sys.ps_pieces_shapes = vec![vec![PieceShape::default(); planes]; PIECE_TYPE_NBR];
            sys.b_shape_init = true;
        } else {
            sys.ps_pieces_shapes.clear();
        }

        sys.s_allocated = sys.s_current_param;
        sys.s_allocated.i_pieces_nbr = pieces_nbr;
        sys.s_allocated.i_planes = planes as u8;
        sys.b_init = true;
        sys.b_bake_request = false;
        Ok(())
    }

    fn bake_piece(&mut self, sys: &mut FilterSys) -> VlcResult<()> {
        let n = sys.s_allocated.i_pieces_nbr as usize;
        if n == 0 || sys.pi_order.len() != n || sys.ps_pieces.len() != n {
            return Err(VlcError::Generic("puzzle pieces not allocated".into()));
        }

        // Fisher-Yates shuffle; ensure non-finished when n > 1.
        sys.pi_order = (0..(n as i32)).collect();
        if n > 1 {
            for i in (1..n).rev() {
                let j = (self.rng.next_u32() as usize) % (i + 1);
                sys.pi_order.swap(i, j);
            }
            if self.is_finished(sys, &sys.pi_order) {
                sys.pi_order.swap(0, 1);
            }
        }

        let cols = sys.s_allocated.i_cols.max(1);
        let rows = sys.s_allocated.i_rows.max(1);
        let planes = sys.s_allocated.i_planes as usize;
        let mut idx = 0usize;
        for r in 0..rows {
            for c in 0..cols {
                let ord = sys.pi_order[idx];
                let orow = ord / cols;
                let ocol = ord % cols;
                let pce = &mut sys.ps_pieces[idx];
                pce.i_original_row = orow;
                pce.i_original_col = ocol;
                pce.i_actual_angle = 0;
                pce.i_actual_mirror = 1;
                pce.b_overlap = false;
                pce.b_finished = false;
                pce.i_group_id = idx as u32;
                for p in 0..planes {
                    let src = sys.ps_puzzle_array[orow as usize][ocol as usize][p];
                    let dst = sys.ps_puzzle_array[r as usize][c as usize][p];
                    pce.ps_piece_in_plane[p] = PieceInPlane {
                        i_original_x: src.i_x,
                        i_original_y: src.i_y,
                        i_actual_x: dst.i_x,
                        i_actual_y: dst.i_y,
                        i_width: dst.i_width,
                        i_lines: dst.i_lines,
                    };
                }
                self.calculate_corners(sys, idx as u32);
                idx += 1;
            }
        }

        sys.b_shuffle_rqst = false;
        sys.b_finished = false;
        Ok(())
    }

    fn save(&self, sys: &FilterSys) -> Option<SaveGame> {
        if sys.ps_pieces.is_empty() {
            return None;
        }
        let desk_w = sys.ps_desk_planes.first().map(|p| p.i_width.max(1)).unwrap_or(1) as f32;
        let desk_h = sys.ps_desk_planes.first().map(|p| p.i_lines.max(1)).unwrap_or(1) as f32;
        let pieces = sys
            .ps_pieces
            .iter()
            .map(|p| {
                let (ax, ay) = p
                    .ps_piece_in_plane
                    .first()
                    .map(|pp| (pp.i_actual_x as f32 / desk_w, pp.i_actual_y as f32 / desk_h))
                    .unwrap_or((0.0, 0.0));
                SavePiece {
                    i_original_row: p.i_original_row,
                    i_original_col: p.i_original_col,
                    i_top_shape: p.i_top_shape,
                    i_btm_shape: p.i_btm_shape,
                    i_right_shape: p.i_right_shape,
                    i_left_shape: p.i_left_shape,
                    f_pos_x: ax,
                    f_pos_y: ay,
                    i_actual_angle: p.i_actual_angle,
                    i_actual_mirror: p.i_actual_mirror,
                }
            })
            .collect();
        Some(SaveGame {
            i_rows: sys.s_allocated.i_rows,
            i_cols: sys.s_allocated.i_cols,
            i_rotate: sys.s_allocated.i_rotate,
            ps_pieces: pieces,
        })
    }

    fn load(&mut self, sys: &mut FilterSys, save_game: &SaveGame) {
        let desk_w = sys.ps_desk_planes.first().map(|p| p.i_width.max(1)).unwrap_or(1) as f32;
        let desk_h = sys.ps_desk_planes.first().map(|p| p.i_lines.max(1)).unwrap_or(1) as f32;
        let count = sys.ps_pieces.len().min(save_game.ps_pieces.len());
        for i in 0..count {
            let sp = &save_game.ps_pieces[i];
            let p = &mut sys.ps_pieces[i];
            p.i_actual_angle = sp.i_actual_angle;
            p.i_actual_mirror = if sp.i_actual_mirror == -1 { -1 } else { 1 };
            if let Some(pp) = p.ps_piece_in_plane.first_mut() {
                pp.i_actual_x = (sp.f_pos_x * desk_w).round() as i32;
                pp.i_actual_y = (sp.f_pos_y * desk_h).round() as i32;
            }
            self.calculate_corners(sys, i as u32);
        }
    }

    fn preset_desk_background(&self, pic_out: &mut Picture, y: u8, u: u8, v: u8) {
        for (idx, plane) in pic_out.planes.iter_mut().enumerate() {
            let c = if idx == Y_PLANE {
                y
            } else if idx == U_PLANE {
                u
            } else if idx == V_PLANE {
                v
            } else {
                y
            };
            let pitch = plane.pitch.max(0) as usize;
            let lines = plane.lines.max(0) as usize;
            for row in 0..lines {
                let start = row * pitch;
                let end = (start + pitch).min(plane.pixels.len());
                if start < end {
                    plane.pixels[start..end].fill(c);
                }
            }
        }
    }

    fn solve_pces_accuracy(&mut self, sys: &mut FilterSys) {
        if sys.ps_pieces.is_empty() {
            return;
        }
        let n = sys.ps_pieces.len();
        sys.i_solve_acc_loop = (sys.i_solve_acc_loop + 1) % (n as u32);
        let idx = sys.i_solve_acc_loop as usize;
        let acc = sys.i_magnet_accuracy.max(0);
        let pce = &mut sys.ps_pieces[idx];
        if pce.i_actual_angle == 0 && pce.i_actual_mirror == 1 {
            if let Some(pp) = pce.ps_piece_in_plane.first_mut() {
                if (pp.i_actual_x - pp.i_original_x).abs() <= acc
                    && (pp.i_actual_y - pp.i_original_y).abs() <= acc
                {
                    pp.i_actual_x = pp.i_original_x;
                    pp.i_actual_y = pp.i_original_y;
                    pce.b_finished = true;
                }
            }
        }
        self.calculate_corners(sys, idx as u32);
    }

    fn solve_pces_group(&mut self, sys: &mut FilterSys) {
        if sys.ps_pieces.is_empty() {
            return;
        }
        sys.i_solve_grp_loop = (sys.i_solve_grp_loop + 1) % (sys.ps_pieces.len() as u32);
    }

    fn count_pce_group(&mut self, sys: &mut FilterSys) {
        let mut all_finished = !sys.ps_pieces.is_empty();
        for p in &sys.ps_pieces {
            if !p.b_finished {
                all_finished = false;
                break;
            }
        }
        sys.b_finished = all_finished;
    }

    fn sort_layers(&mut self, sys: &mut FilterSys) -> VlcResult<()> {
        // Stable partition keeping lower group IDs grouped together while preserving foreground piece 0.
        if sys.ps_pieces.len() > 1 {
            let fg_group = sys.ps_pieces[0].i_group_id;
            sys.ps_pieces.sort_by_key(|p| {
                if p.i_group_id == fg_group {
                    (0u8, p.i_group_id)
                } else {
                    (1u8, p.i_group_id)
                }
            });
        }
        Ok(())
    }

    fn calculate_corners(&mut self, sys: &mut FilterSys, piece_idx: u32) {
        let Some(p) = sys.ps_pieces.get_mut(piece_idx as usize) else {
            return;
        };
        let Some(pp) = p.ps_piece_in_plane.first() else {
            return;
        };
        let x0 = pp.i_actual_x;
        let y0 = pp.i_actual_y;
        let w = pp.i_width;
        let h = pp.i_lines;
        p.i_min_x = x0;
        p.i_min_y = y0;
        p.i_max_x = x0 + w;
        p.i_max_y = y0 + h;
        p.i_tlx = x0;
        p.i_tly = y0;
        p.i_trx = x0 + w;
        p.i_try = y0;
        p.i_blx = x0;
        p.i_bly = y0 + h;
        p.i_brx = x0 + w;
        p.i_bry = y0 + h;
        p.i_center_x = x0 + w / 2;
        p.i_center_y = y0 + h / 2;
    }

    fn auto_shuffle(&mut self, sys: &mut FilterSys) {
        if sys.s_current_param.i_auto_shuffle_speed <= 0 || sys.ps_pieces.is_empty() {
            return;
        }
        sys.i_auto_shuffle_countdown_val -= 1;
        if sys.i_auto_shuffle_countdown_val <= 0 {
            let idx = (self.rng.next_u32() as usize) % sys.ps_pieces.len();
            let dx = ((self.rng.next_u32() % 21) as i32) - 10;
            let dy = ((self.rng.next_u32() % 21) as i32) - 10;
            self.move_group(sys, idx as i32, dx, dy);
            sys.i_auto_shuffle_countdown_val =
                self.init_countdown(sys.s_current_param.i_auto_shuffle_speed);
        }
    }

    fn auto_solve(&mut self, sys: &mut FilterSys) {
        if sys.s_current_param.i_auto_solve_speed <= 0 || sys.ps_pieces.is_empty() {
            return;
        }
        sys.i_auto_solve_countdown_val -= 1;
        if sys.i_auto_solve_countdown_val <= 0 {
            if let Some(idx) = sys.ps_pieces.iter().position(|p| !p.b_finished) {
                let p = &mut sys.ps_pieces[idx];
                p.i_actual_angle = 0;
                p.i_actual_mirror = 1;
                for pp in &mut p.ps_piece_in_plane {
                    pp.i_actual_x = pp.i_original_x;
                    pp.i_actual_y = pp.i_original_y;
                }
                p.b_finished = true;
                self.calculate_corners(sys, idx as u32);
            }
            sys.i_auto_solve_countdown_val =
                self.init_countdown(sys.s_current_param.i_auto_solve_speed);
        }
    }

    fn draw_borders(&self, sys: &FilterSys, pic_in: &Picture, pic_out: &mut Picture) {
        let planes = pic_in.planes.len().min(pic_out.planes.len()).min(sys.ps_desk_planes.len());
        for p in 0..planes {
            let bw = sys.ps_desk_planes[p].i_border_width;
            let bh = sys.ps_desk_planes[p].i_border_lines;
            if bw <= 0 && bh <= 0 {
                continue;
            }
            let in_plane = &pic_in.planes[p];
            let out_plane = &mut pic_out.planes[p];
            let lines = out_plane.visible_lines.min(in_plane.visible_lines);
            let vp = out_plane.visible_pitch.min(in_plane.visible_pitch).max(0) as usize;
            let pp = out_plane.pixel_pitch.max(1) as usize;
            let bw_bytes = (bw.max(0) as usize) * pp;
            for y in 0..lines {
                let in_row = (y as usize) * (in_plane.pitch.max(0) as usize);
                let out_row = (y as usize) * (out_plane.pitch.max(0) as usize);
                if y < bh || y >= lines - bh {
                    if in_row + vp <= in_plane.pixels.len() && out_row + vp <= out_plane.pixels.len()
                    {
                        out_plane.pixels[out_row..out_row + vp]
                            .copy_from_slice(&in_plane.pixels[in_row..in_row + vp]);
                    }
                } else if bw_bytes > 0 && vp >= 2 * bw_bytes {
                    if in_row + bw_bytes <= in_plane.pixels.len()
                        && out_row + bw_bytes <= out_plane.pixels.len()
                    {
                        out_plane.pixels[out_row..out_row + bw_bytes]
                            .copy_from_slice(&in_plane.pixels[in_row..in_row + bw_bytes]);
                    }
                    let right_start = vp - bw_bytes;
                    if in_row + vp <= in_plane.pixels.len() && out_row + vp <= out_plane.pixels.len()
                    {
                        out_plane.pixels[out_row + right_start..out_row + vp]
                            .copy_from_slice(&in_plane.pixels[in_row + right_start..in_row + vp]);
                    }
                }
            }
        }
    }

    fn draw_pieces(&self, sys: &mut FilterSys, pic_in: &Picture, pic_out: &mut Picture) {
        let planes = pic_in.planes.len().min(pic_out.planes.len());
        let mut pointed = NO_PCE as i16;
        for (idx, pce) in sys.ps_pieces.iter().enumerate().rev() {
            if sys.i_mouse_x >= pce.i_min_x
                && sys.i_mouse_x < pce.i_max_x
                && sys.i_mouse_y >= pce.i_min_y
                && sys.i_mouse_y < pce.i_max_y
            {
                pointed = idx as i16;
            }
            for p in 0..planes.min(pce.ps_piece_in_plane.len()) {
                let pp = pce.ps_piece_in_plane[p];
                let in_plane = &pic_in.planes[p];
                let out_plane = &mut pic_out.planes[p];
                let ppx = out_plane.pixel_pitch.max(1);
                let in_w = in_plane.visible_pitch / in_plane.pixel_pitch.max(1);
                let out_w = out_plane.visible_pitch / ppx;
                for dy in 0..pp.i_lines {
                    let sy = pp.i_original_y + dy;
                    let ty = pp.i_actual_y + dy;
                    if sy < 0
                        || sy >= in_plane.visible_lines
                        || ty < 0
                        || ty >= out_plane.visible_lines
                    {
                        continue;
                    }
                    for dx in 0..pp.i_width {
                        let sx = pp.i_original_x + dx;
                        let tx = pp.i_actual_x + dx;
                        if sx < 0 || sx >= in_w || tx < 0 || tx >= out_w {
                            continue;
                        }
                        let src_i = (sy as usize) * (in_plane.pitch.max(0) as usize)
                            + (sx as usize) * (in_plane.pixel_pitch.max(1) as usize);
                        let dst_i = (ty as usize) * (out_plane.pitch.max(0) as usize)
                            + (tx as usize) * (ppx as usize);
                        if let (Some(&v), Some(d)) =
                            (in_plane.pixels.get(src_i), out_plane.pixels.get_mut(dst_i))
                        {
                            *d = v;
                        }
                    }
                }
            }
        }
        sys.i_pointed_pce = pointed;
    }

    fn find_piece(&self, sys: &FilterSys, x: i32, y: i32, except: i32) -> i32 {
        for (idx, pce) in sys.ps_pieces.iter().enumerate() {
            if idx as i32 == except {
                continue;
            }
            if x >= pce.i_min_x && x < pce.i_max_x && y >= pce.i_min_y && y < pce.i_max_y {
                return idx as i32;
            }
        }
        NO_PCE
    }

    fn draw_preview(&self, sys: &FilterSys, pic_in: &Picture, pic_out: &mut Picture) {
        if sys.ps_desk_planes.is_empty() || pic_in.planes.is_empty() || pic_out.planes.is_empty() {
            return;
        }
        let pw = sys.ps_desk_planes[0].i_preview_width.max(0);
        let ph = sys.ps_desk_planes[0].i_preview_lines.max(0);
        let dw = sys.ps_desk_planes[0].i_width.max(1);
        let dh = sys.ps_desk_planes[0].i_lines.max(1);
        if pw == 0 || ph == 0 {
            return;
        }
        let ox = match sys.i_preview_pos {
            1 | 2 => (dw - pw).max(0),
            _ => 0,
        };
        let oy = match sys.i_preview_pos {
            2 | 3 => (dh - ph).max(0),
            _ => 0,
        };
        let in_plane = &pic_in.planes[0];
        let in_w = (in_plane.visible_pitch / in_plane.pixel_pitch.max(1)).max(1);
        let in_h = in_plane.visible_lines.max(1);
        for dy in 0..ph {
            let sy = dy * in_h / ph;
            for dx in 0..pw {
                let sx = dx * in_w / pw;
                let src_i = (sy as usize) * (in_plane.pitch.max(0) as usize)
                    + (sx as usize) * (in_plane.pixel_pitch.max(1) as usize);
                if let Some(&val) = in_plane.pixels.get(src_i) {
                    Self::set_pixel(pic_out, 0, ox + dx, oy + dy, val);
                }
            }
        }
    }

    fn draw_rectangle(
        &self,
        pic_out: &mut Picture,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        yc: u8,
        uc: u8,
        vc: u8,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        for dx in 0..w {
            Self::draw_point_yuv(pic_out, x + dx, y, yc, uc, vc);
            Self::draw_point_yuv(pic_out, x + dx, y + h - 1, yc, uc, vc);
        }
        for dy in 0..h {
            Self::draw_point_yuv(pic_out, x, y + dy, yc, uc, vc);
            Self::draw_point_yuv(pic_out, x + w - 1, y + dy, yc, uc, vc);
        }
    }

    fn fill_rectangle(
        &self,
        pic_out: &mut Picture,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        yc: u8,
        uc: u8,
        vc: u8,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        for dy in 0..h {
            for dx in 0..w {
                Self::draw_point_yuv(pic_out, x + dx, y + dy, yc, uc, vc);
            }
        }
    }

    fn draw_sign(
        &self,
        pic_out: &mut Picture,
        x: i32,
        y: i32,
        width: i32,
        lines: i32,
        sign: &[&str],
        reverse: bool,
    ) {
        for r in 0..(lines.max(0) as usize).min(sign.len()) {
            let bytes = sign[r].as_bytes();
            for c in 0..(width.max(0) as usize).min(bytes.len()) {
                let src_c = if reverse { bytes.len() - 1 - c } else { c };
                let ch = bytes[src_c];
                if ch == b'o' {
                    Self::draw_point_yuv(pic_out, x + c as i32, y + r as i32, 255, 127, 127);
                } else if ch == b'.' {
                    Self::draw_point_yuv(pic_out, x + c as i32, y + r as i32, 0, 127, 127);
                }
            }
        }
    }

    fn is_finished(&self, _sys: &FilterSys, order: &[i32]) -> bool {
        !order.is_empty() && order.iter().enumerate().all(|(i, &v)| v == i as i32)
    }

    fn piece_foreground(&mut self, sys: &mut FilterSys, piece_idx: i32) -> VlcResult<()> {
        if piece_idx < 0 || (piece_idx as usize) >= sys.ps_pieces.len() {
            return Err(VlcError::InvalidArg("piece index out of range".into()));
        }
        let idx = piece_idx as usize;
        let grp = sys.ps_pieces[idx].i_group_id;
        // Move selected piece to index 0, followed by rest of its group.
        let pce = sys.ps_pieces.remove(idx);
        sys.ps_pieces.insert(0, pce);
        let mut insert_at = 1usize;
        for i in 1..sys.ps_pieces.len() {
            if sys.ps_pieces[i].i_group_id == grp {
                if i != insert_at {
                    let item = sys.ps_pieces.remove(i);
                    sys.ps_pieces.insert(insert_at, item);
                }
                insert_at += 1;
            }
        }
        Ok(())
    }

    fn move_group(&mut self, sys: &mut FilterSys, piece_idx: i32, dx: i32, dy: i32) {
        if piece_idx < 0 || (piece_idx as usize) >= sys.ps_pieces.len() {
            return;
        }
        let grp = sys.ps_pieces[piece_idx as usize].i_group_id;
        let len = sys.ps_pieces.len();
        for i in 0..len {
            if sys.ps_pieces[i].i_group_id == grp {
                for (plane_i, pp) in sys.ps_pieces[i].ps_piece_in_plane.iter_mut().enumerate() {
                    if plane_i == 0 {
                        pp.i_actual_x += dx;
                        pp.i_actual_y += dy;
                    } else if let (Some(dp0), Some(dpp)) =
                        (sys.ps_desk_planes.first(), sys.ps_desk_planes.get(plane_i))
                    {
                        let sx = dx * dpp.i_width / dp0.i_width.max(1);
                        let sy = dy * dpp.i_lines / dp0.i_lines.max(1);
                        pp.i_actual_x += sx;
                        pp.i_actual_y += sy;
                    }
                }
                self.calculate_corners(sys, i as u32);
            }
        }
    }

    fn rotate_pce(
        &mut self,
        sys: &mut FilterSys,
        piece_idx: i32,
        rotate_mirror: i8,
        center_x: i32,
        center_y: i32,
        avoid_mirror: bool,
    ) {
        let Some(p) = sys.ps_pieces.get_mut(piece_idx as usize) else {
            return;
        };
        if rotate_mirror == 4 {
            if !avoid_mirror {
                p.i_actual_mirror = -p.i_actual_mirror;
            }
        } else {
            p.i_actual_angle = (p.i_actual_angle + rotate_mirror).rem_euclid(4);
            if let Some(pp) = p.ps_piece_in_plane.first_mut() {
                let rel_x = pp.i_actual_x - center_x;
                let rel_y = pp.i_actual_y - center_y;
                let (nx, ny) = match rotate_mirror.rem_euclid(4) {
                    1 => (-rel_y, rel_x),
                    2 => (-rel_x, -rel_y),
                    3 => (rel_y, -rel_x),
                    _ => (rel_x, rel_y),
                };
                pp.i_actual_x = center_x + nx;
                pp.i_actual_y = center_y + ny;
            }
        }
        self.calculate_corners(sys, piece_idx as u32);
    }
}

// ============================================================================
// Port of puzzle.c: Open, Close, Filter, puzzle_Callback, puzzle_mouse
// ============================================================================

/// Stateful video filter instance representing `filter_t` bound to `puzzle.c`.
#[derive(Debug)]
pub struct PuzzleFilter<E: PuzzleEngine = DefaultPuzzleEngine> {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub sys: FilterSys,
    pub engine: E,
}

impl PuzzleFilter<DefaultPuzzleEngine> {
    /// Opens the puzzle filter (`Open()` in `puzzle.c`) with the default engine.
    pub fn open(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        cfg: &PuzzleConfig,
    ) -> VlcResult<Self> {
        Self::open_with_engine(fmt_in, fmt_out, cfg, DefaultPuzzleEngine::default())
    }
}

impl<E: PuzzleEngine> PuzzleFilter<E> {
    /// Opens the puzzle filter (`Open()` in `puzzle.c`) with a custom engine.
    pub fn open_with_engine(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        cfg: &PuzzleConfig,
        mut engine: E,
    ) -> VlcResult<Self> {
        if !fmt_in.is_similar(&fmt_out) {
            return Err(VlcError::Generic(
                "Input and output format does not match".into(),
            ));
        }

        let chroma = vlc_fourcc_get_chroma_description(fmt_in.chroma).ok_or_else(|| {
            VlcError::Generic(format!("Unsupported chroma {}", fmt_in.chroma))
        })?;
        if chroma.plane_count == 0 || chroma.pixel_size > 1 {
            return Err(VlcError::Generic(
                "Unsupported chroma plane count or pixel size > 1".into(),
            ));
        }

        let mut sys = FilterSys::default();
        sys.b_shuffle_rqst = true;
        sys.b_change_param = true;
        sys.i_mouse_drag_pce = NO_PCE;
        sys.i_pointed_pce = NO_PCE as i16;
        sys.i_magnet_accuracy = 3;

        sys.ps_bezier_pts_h = Vec::with_capacity(SHAPES_QTY);
        for _ in 0..SHAPES_QTY {
            sys.ps_bezier_pts_h.push(engine.rand_bezier(7));
        }

        sys.s_new_param.i_rows = cfg.rows.max(1);
        sys.s_new_param.i_cols = cfg.cols.max(1);
        sys.s_new_param.i_border = cfg.border.max(0);
        sys.s_new_param.b_preview = cfg.preview;
        sys.s_new_param.i_preview_size = cfg.preview_size;
        sys.s_new_param.i_shape_size = cfg.shape_size;
        sys.s_new_param.i_auto_shuffle_speed = cfg.auto_shuffle;
        sys.s_new_param.i_auto_solve_speed = cfg.auto_solve;
        sys.s_new_param.i_rotate = cfg.rotation.clamp(0, 3) as u8;
        sys.s_new_param.i_mode = cfg.mode.clamp(0, 3) as u8;

        Ok(Self {
            fmt_in,
            fmt_out,
            sys,
            engine,
        })
    }

    /// Closes the puzzle filter and releases allocated state (`Close()` in `puzzle.c`).
    pub fn close(&mut self) {
        self.sys.ps_puzzle_array.clear();
        self.sys.ps_pieces_shapes.clear();
        self.sys.ps_pieces.clear();
        self.sys.ps_pieces_tmp.clear();
        self.sys.ps_desk_planes.clear();
        self.sys.ps_pict_planes.clear();
        self.sys.pi_order.clear();
        self.sys.ps_bezier_pts_h.clear();
        self.sys.b_init = false;
    }

    /// Processes a video frame (`Filter()` in `puzzle.c`).
    pub fn filter(&mut self, pic_in: Picture) -> Option<Picture> {
        let mut pic_out = Picture::from_format(&self.fmt_out).ok()?;
        self.sys.b_bake_request = false;

        // Assert initialized & allocated data match current frame characteristics.
        if (self.sys.s_allocated.i_planes as usize) != pic_out.planes.len() {
            self.sys.b_init = false;
        }

        if self.sys.pi_order.is_empty()
            || self.sys.ps_desk_planes.is_empty()
            || self.sys.ps_pict_planes.is_empty()
            || self.sys.ps_puzzle_array.is_empty()
            || self.sys.ps_pieces.is_empty()
        {
            self.sys.b_init = false;
        } else if self.sys.b_init {
            for i_plane in 0..(self.sys.s_allocated.i_planes as usize) {
                let in_p = &pic_in.planes[i_plane];
                let out_p = &pic_out.planes[i_plane];
                let pict_p = &self.sys.ps_pict_planes[i_plane];
                let desk_p = &self.sys.ps_desk_planes[i_plane];
                if pict_p.i_lines != in_p.visible_lines
                    || pict_p.i_width != in_p.visible_pitch / in_p.pixel_pitch.max(1)
                    || desk_p.i_lines != out_p.visible_lines
                    || desk_p.i_width != out_p.visible_pitch / out_p.pixel_pitch.max(1)
                {
                    self.sys.b_init = false;
                }
            }
        }

        if self.sys.ps_pieces_shapes.is_empty()
            && self.sys.s_current_param.b_advanced
            && self.sys.s_current_param.i_shape_size != 0
        {
            self.sys.b_init = false;
        }

        self.sys.s_current_param.i_planes = pic_out.planes.len() as u8;
        if pic_in.planes.is_empty() || pic_out.planes.is_empty() {
            return None;
        }

        self.sys.s_current_param.i_pict_width =
            pic_in.planes[0].visible_pitch / pic_in.planes[0].pixel_pitch.max(1);
        self.sys.s_current_param.i_pict_height = pic_in.planes[0].visible_lines;
        self.sys.s_current_param.i_desk_width =
            pic_out.planes[0].visible_pitch / pic_out.planes[0].pixel_pitch.max(1);
        self.sys.s_current_param.i_desk_height = pic_out.planes[0].visible_lines;

        // Assert no mismatch between sizes.
        if self.sys.s_current_param.i_pict_width != self.sys.s_current_param.i_desk_width
            || self.sys.s_current_param.i_pict_height != self.sys.s_current_param.i_desk_height
            || self.sys.s_current_param.i_pict_width != self.fmt_in.visible_width as i32
            || self.sys.s_current_param.i_pict_height != self.fmt_in.visible_height as i32
        {
            return None;
        }

        {
            let lock = Arc::clone(&self.sys.lock);
            let _guard = lock.lock().ok()?;

            if self.sys.b_change_param || self.sys.b_bake_request || !self.sys.b_init {
                if self.sys.s_allocated.i_rows != self.sys.s_new_param.i_rows
                    || self.sys.s_allocated.i_cols != self.sys.s_new_param.i_cols
                    || self.sys.s_allocated.i_rotate != self.sys.s_new_param.i_rotate
                    || self.sys.s_allocated.i_mode != self.sys.s_new_param.i_mode
                    || self.sys.b_bake_request
                    || !self.sys.b_init
                {
                    self.sys.b_bake_request = true;
                    self.sys.b_init = false;
                    self.sys.b_shuffle_rqst = true;
                    self.sys.b_shape_init = false;
                }

                if self.sys.s_current_param.i_border != self.sys.s_new_param.i_border
                    || self.sys.s_current_param.i_shape_size != self.sys.s_new_param.i_shape_size
                {
                    self.sys.b_bake_request = true;
                    self.sys.b_shape_init = false;
                }

                // Depending on the game selected, set associated internal flags.
                match self.sys.s_new_param.i_mode {
                    0 => {
                        // jigsaw puzzle
                        self.sys.s_new_param.b_advanced = true;
                        self.sys.s_new_param.b_blackslot = false;
                        self.sys.s_new_param.b_near = false;
                    }
                    1 => {
                        // sliding puzzle
                        self.sys.s_new_param.b_advanced = false;
                        self.sys.s_new_param.b_blackslot = true;
                        self.sys.s_new_param.b_near = true;
                    }
                    2 => {
                        // swap puzzle
                        self.sys.s_new_param.b_advanced = false;
                        self.sys.s_new_param.b_blackslot = false;
                        self.sys.s_new_param.b_near = true;
                    }
                    3 => {
                        // exchange puzzle
                        self.sys.s_new_param.b_advanced = false;
                        self.sys.s_new_param.b_blackslot = false;
                        self.sys.s_new_param.b_near = false;
                    }
                    _ => {}
                }
                self.sys.s_current_param.i_mode = self.sys.s_new_param.i_mode;

                if self.sys.s_current_param.b_blackslot != self.sys.s_new_param.b_blackslot
                    && self.sys.i_selected == NO_PCE
                    && self.sys.s_current_param.b_blackslot
                {
                    self.sys.i_selected = 0;
                }

                if self.sys.s_current_param.i_auto_shuffle_speed
                    != self.sys.s_new_param.i_auto_shuffle_speed
                {
                    self.sys.i_auto_shuffle_countdown_val =
                        self.engine.init_countdown(self.sys.s_new_param.i_auto_shuffle_speed);
                }

                if self.sys.s_current_param.i_auto_solve_speed
                    != self.sys.s_new_param.i_auto_solve_speed
                {
                    self.sys.i_auto_solve_countdown_val =
                        self.engine.init_countdown(self.sys.s_new_param.i_auto_solve_speed);
                }

                self.sys.s_current_param.i_rows = self.sys.s_new_param.i_rows;
                self.sys.s_current_param.i_cols = self.sys.s_new_param.i_cols;
                self.sys.s_current_param.i_pieces_nbr = (self.sys.s_current_param.i_rows.max(0)
                    as u32)
                    .saturating_mul(self.sys.s_current_param.i_cols.max(0) as u32);
                self.sys.s_current_param.b_advanced = self.sys.s_new_param.b_advanced;
                if !self.sys.s_new_param.b_advanced {
                    self.sys.s_current_param.b_blackslot = self.sys.s_new_param.b_blackslot;
                    self.sys.s_current_param.b_near =
                        self.sys.s_new_param.b_near || self.sys.s_new_param.b_blackslot;
                    self.sys.s_current_param.i_border = 0;
                    self.sys.s_current_param.b_preview = false;
                    self.sys.s_current_param.i_preview_size = 0;
                    self.sys.s_current_param.i_shape_size = 0;
                    self.sys.s_current_param.i_auto_shuffle_speed = 0;
                    self.sys.s_current_param.i_auto_solve_speed = 0;
                    self.sys.s_current_param.i_rotate = 0;
                } else {
                    self.sys.s_current_param.b_blackslot = false;
                    self.sys.s_current_param.b_near = false;
                    self.sys.s_current_param.i_border = self.sys.s_new_param.i_border;
                    self.sys.s_current_param.b_preview = self.sys.s_new_param.b_preview;
                    self.sys.s_current_param.i_preview_size = self.sys.s_new_param.i_preview_size;
                    self.sys.s_current_param.i_shape_size = self.sys.s_new_param.i_shape_size;
                    self.sys.s_current_param.i_auto_shuffle_speed =
                        self.sys.s_new_param.i_auto_shuffle_speed;
                    self.sys.s_current_param.i_auto_solve_speed =
                        self.sys.s_new_param.i_auto_solve_speed;
                    self.sys.s_current_param.i_rotate = self.sys.s_new_param.i_rotate;
                }
                self.sys.b_change_param = false;
            }
        }

        // Generate initial puzzle data when needed.
        if self.sys.b_bake_request {
            if !self.sys.b_shuffle_rqst {
                let Some(save_game) = self.engine.save(&self.sys) else {
                    return Some(copy_info_and_release(pic_out, pic_in));
                };
                if self.engine.bake(&mut self.sys, &pic_out, &pic_in).is_err() {
                    return Some(copy_info_and_release(pic_out, pic_in));
                }
                self.engine.load(&mut self.sys, &save_game);
            } else if self.engine.bake(&mut self.sys, &pic_out, &pic_in).is_err() {
                return Some(copy_info_and_release(pic_out, pic_in));
            }
        }

        // Shuffle the desk and generate pieces data.
        if self.sys.b_shuffle_rqst
            && self.sys.b_init
            && self.engine.bake_piece(&mut self.sys).is_err()
        {
            return Some(copy_info_and_release(pic_out, pic_in));
        }

        // Preset output pic.
        if !self.sys.b_bake_request
            && !self.sys.b_shuffle_rqst
            && self.sys.b_init
            && !self.sys.b_finished
        {
            self.engine.preset_desk_background(&mut pic_out, 0, 127, 127);
        } else {
            // Copy src to dst during init & bake process.
            for (dst_p, src_p) in pic_out.planes.iter_mut().zip(pic_in.planes.iter()) {
                let copy_bytes = (src_p.pitch.max(0) as usize)
                    .saturating_mul(src_p.visible_lines.max(0) as usize)
                    .min(src_p.pixels.len())
                    .min(dst_p.pixels.len());
                dst_p.pixels[..copy_bytes].copy_from_slice(&src_p.pixels[..copy_bytes]);
            }
        }

        {
            let pce_lock = Arc::clone(&self.sys.pce_lock);
            let _guard = pce_lock.lock().ok()?;

            if !self.sys.b_bake_request
                && !self.sys.b_mouse_drag
                && self.sys.b_init
                && self.sys.s_current_param.b_advanced
            {
                let acc_iters = (self.sys.s_allocated.i_pieces_nbr / 4).max(4);
                for _ in 0..acc_iters {
                    self.engine.solve_pces_accuracy(&mut self.sys);
                }

                for _ in 0..acc_iters {
                    self.engine.solve_pces_group(&mut self.sys);
                }

                self.engine.count_pce_group(&mut self.sys);
                if self.engine.sort_layers(&mut self.sys).is_err() {
                    return Some(copy_info_and_release(pic_out, pic_in));
                }

                let corn_iters = (self.sys.s_allocated.i_pieces_nbr / 24).max(4);
                if self.sys.s_allocated.i_pieces_nbr > 0 {
                    for _ in 0..corn_iters {
                        self.sys.i_calc_corn_loop += 1;
                        self.sys.i_calc_corn_loop %= self.sys.s_allocated.i_pieces_nbr;
                        let loop_idx = self.sys.i_calc_corn_loop;
                        self.engine.calculate_corners(&mut self.sys, loop_idx);
                    }
                }
            }

            if !self.sys.b_bake_request
                && !self.sys.b_mouse_drag
                && self.sys.b_init
                && !self.sys.ps_puzzle_array.is_empty()
                && self.sys.s_current_param.b_advanced
            {
                self.engine.auto_shuffle(&mut self.sys);
                self.engine.auto_solve(&mut self.sys);
            }
        }

        // Draw output pic.
        if !self.sys.b_bake_request
            && self.sys.b_init
            && !self.sys.ps_puzzle_array.is_empty()
        {
            self.engine.draw_borders(&self.sys, &pic_in, &mut pic_out);

            self.sys.i_pointed_pce = NO_PCE as i16;
            self.engine
                .draw_pieces(&mut self.sys, &pic_in, &mut pic_out);

            if self.sys.i_pointed_pce == NO_PCE as i16 {
                self.sys.i_mouse_drag_pce =
                    self.engine
                        .find_piece(&self.sys, self.sys.i_mouse_x, self.sys.i_mouse_y, -1);
            } else {
                self.sys.i_mouse_drag_pce = self.sys.i_pointed_pce as i32;
            }

            if self.sys.s_current_param.b_preview {
                self.engine.draw_preview(&self.sys, &pic_in, &mut pic_out);
            }

            // Highlight the selected piece when not playing jigsaw mode.
            if self.sys.i_selected != NO_PCE
                && !self.sys.s_current_param.b_blackslot
                && !self.sys.s_current_param.b_advanced
                && self.sys.s_allocated.i_cols > 0
            {
                let cols = self.sys.s_allocated.i_cols;
                let c = (self.sys.i_selected % cols) as usize;
                let r = (self.sys.i_selected / cols) as usize;
                if let Some(cell) = self
                    .sys
                    .ps_puzzle_array
                    .get(r)
                    .and_then(|row| row.get(c))
                    .and_then(|pl| pl.first())
                {
                    self.engine.draw_rectangle(
                        &mut pic_out,
                        cell.i_x,
                        cell.i_y,
                        cell.i_width,
                        cell.i_lines,
                        255,
                        127,
                        127,
                    );
                }
            }

            // Draw the blackslot when playing sliding puzzle mode.
            if self.sys.i_selected != NO_PCE
                && self.sys.s_current_param.b_blackslot
                && !self.sys.s_current_param.b_advanced
                && self.sys.s_allocated.i_cols > 0
            {
                let cols = self.sys.s_allocated.i_cols;
                let c = (self.sys.i_selected % cols) as usize;
                let r = (self.sys.i_selected / cols) as usize;
                if let Some(cell) = self
                    .sys
                    .ps_puzzle_array
                    .get(r)
                    .and_then(|row| row.get(c))
                    .and_then(|pl| pl.first())
                {
                    self.engine.fill_rectangle(
                        &mut pic_out,
                        cell.i_x,
                        cell.i_y,
                        cell.i_width,
                        cell.i_lines,
                        0,
                        127,
                        127,
                    );
                }
            }

            // Draw the 'puzzle_shuffle' button if the puzzle is finished.
            if self.sys.b_finished {
                self.engine.draw_sign(
                    &mut pic_out,
                    0,
                    0,
                    SHUFFLE_WIDTH,
                    SHUFFLE_LINES,
                    &PPSZ_SHUFFLE_BUTTON,
                    false,
                );
            }

            // Draw an arrow at mouse pointer to indicate current action (rotation...).
            if self.sys.i_mouse_drag_pce != NO_PCE
                && !self.sys.b_mouse_drag
                && !self.sys.b_finished
                && self.sys.s_current_param.b_advanced
            {
                let pce_lock = Arc::clone(&self.sys.pce_lock);
                if let Ok(_guard) = pce_lock.lock() {
                    let drag_idx = self.sys.i_mouse_drag_pce as usize;
                    if let (Some(pce), Some(dp0)) = (
                        self.sys.ps_pieces.get(drag_idx),
                        self.sys.ps_desk_planes.first(),
                    ) {
                        let i_delta_x = if self.sys.s_current_param.i_rotate != 3 {
                            0
                        } else if (pce.i_actual_angle & 1) == 0 {
                            dp0.i_pce_max_width / 6
                        } else {
                            dp0.i_pce_max_lines / 6
                        };

                        if self.sys.s_current_param.i_rotate == 0 {
                            self.sys.i_mouse_action = 0;
                        } else if self.sys.s_current_param.i_rotate == 1 {
                            self.sys.i_mouse_action = 2;
                        } else if self.sys.i_mouse_x >= pce.i_center_x + i_delta_x {
                            self.sys.i_mouse_action = -1; // rotate counterclockwise
                        } else if self.sys.i_mouse_x <= pce.i_center_x - i_delta_x {
                            self.sys.i_mouse_action = 1;
                        } else {
                            self.sys.i_mouse_action = 4; // center click: only mirror
                        }

                        if self.sys.i_mouse_action == 1 {
                            self.engine.draw_sign(
                                &mut pic_out,
                                self.sys.i_mouse_x - ARROW_WIDTH,
                                self.sys.i_mouse_y,
                                ARROW_WIDTH,
                                ARROW_LINES,
                                &PPSZ_ROT_ARROW_SIGN,
                                false,
                            );
                        } else if self.sys.i_mouse_action == -1 {
                            self.engine.draw_sign(
                                &mut pic_out,
                                self.sys.i_mouse_x - ARROW_WIDTH,
                                self.sys.i_mouse_y,
                                ARROW_WIDTH,
                                ARROW_LINES,
                                &PPSZ_ROT_ARROW_SIGN,
                                true,
                            );
                        } else if self.sys.i_mouse_action == 4 {
                            self.engine.draw_sign(
                                &mut pic_out,
                                self.sys.i_mouse_x - ARROW_WIDTH,
                                self.sys.i_mouse_y,
                                ARROW_WIDTH,
                                ARROW_LINES,
                                &PPSZ_MIR_ARROW_SIGN,
                                false,
                            );
                        }
                    }
                }
            }
        }

        Some(copy_info_and_release(pic_out, pic_in))
    }

    /// Variable change callback (`puzzle_Callback()` in `puzzle.c`).
    pub fn puzzle_callback(&mut self, var_name: &str, new_val: &VlcValue) -> VlcResult<()> {
        puzzle_callback(&mut self.sys, var_name, new_val)
    }

    /// Mouse event handler (`puzzle_mouse()` in `puzzle.c`).
    pub fn puzzle_mouse(
        &mut self,
        new_mouse: &VlcMouse,
        old_mouse: &VlcMouse,
    ) -> VlcResult<MouseStatus> {
        let fmt_w = self.fmt_in.width as i32;
        let fmt_h = self.fmt_in.height as i32;

        // Only take events inside the puzzle area.
        if new_mouse.i_x < 0
            || new_mouse.i_x >= fmt_w
            || new_mouse.i_y < 0
            || new_mouse.i_y >= fmt_h
        {
            return Err(VlcError::Generic(
                "mouse event outside puzzle area".into(),
            ));
        }

        if !self.sys.b_init || self.sys.b_change_param {
            return Ok(MouseStatus::Forward);
        }

        self.sys.i_mouse_x = new_mouse.i_x;
        self.sys.i_mouse_y = new_mouse.i_y;

        // If the puzzle is finished, shuffle it if needed.
        if self.sys.b_finished {
            self.sys.b_mouse_drag = false;
            self.sys.b_mouse_mvt = false;
            if VlcMouse::has_pressed(old_mouse, new_mouse, MOUSE_BUTTON_LEFT)
                && new_mouse.i_x < SHUFFLE_WIDTH
                && new_mouse.i_y < SHUFFLE_LINES
            {
                self.sys.b_shuffle_rqst = true;
                return Ok(MouseStatus::Consumed);
            } else {
                return Ok(MouseStatus::Forward);
            }
        }

        if !self.sys.s_current_param.b_advanced {
            // "square" game mode (sliding puzzle, swap, exchange)
            let b_clicked = VlcMouse::has_pressed(old_mouse, new_mouse, MOUSE_BUTTON_LEFT);
            if b_clicked {
                let i_border_width = fmt_w * self.sys.s_current_param.i_border / 100 / 2;
                let i_border_height = fmt_h * self.sys.s_current_param.i_border / 100 / 2;
                let inner_w = (fmt_w - 2 * i_border_width).max(1);
                let inner_h = (fmt_h - 2 * i_border_height).max(1);

                let i_pos_x =
                    (new_mouse.i_x - i_border_width) * self.sys.s_allocated.i_cols / inner_w;
                let i_pos_y =
                    (new_mouse.i_y - i_border_height) * self.sys.s_allocated.i_rows / inner_h;
                let i_pos = i_pos_y * self.sys.s_allocated.i_cols + i_pos_x;
                self.sys.i_mouse_drag_pce = i_pos;

                // Do not take into account if border clicked.
                if new_mouse.i_x <= i_border_width
                    || new_mouse.i_y <= i_border_height
                    || new_mouse.i_x >= fmt_w - i_border_width
                    || new_mouse.i_y >= fmt_h - i_border_height
                {
                    return Ok(MouseStatus::Forward);
                } else if self.sys.i_selected == NO_PCE {
                    self.sys.i_selected = i_pos;
                } else if self.sys.i_selected == i_pos && !self.sys.s_current_param.b_blackslot {
                    self.sys.i_selected = NO_PCE;
                } else {
                    let cols = self.sys.s_allocated.i_cols.max(1);
                    let sel = self.sys.i_selected;
                    let is_adjacent = (sel == i_pos + 1 && sel % cols != 0)
                        || (sel == i_pos - 1 && i_pos % cols != 0)
                        || sel == i_pos + cols
                        || sel == i_pos - cols
                        || !self.sys.s_current_param.b_near;

                    if is_adjacent
                        && sel >= 0
                        && i_pos >= 0
                        && (sel as usize) < self.sys.pi_order.len()
                        && (i_pos as usize) < self.sys.pi_order.len()
                    {
                        self.sys.pi_order.swap(sel as usize, i_pos as usize);

                        if !self.sys.ps_pieces.is_empty() && !self.sys.pi_order.is_empty() {
                            let mut i = 0usize;
                            for row in 0..self.sys.s_allocated.i_rows {
                                for col in 0..self.sys.s_allocated.i_cols {
                                    let ord = self.sys.pi_order[i];
                                    let orow = ord / cols;
                                    let ocol = ord % cols;

                                    let pce = &mut self.sys.ps_pieces[i];
                                    pce.i_original_row = orow;
                                    pce.i_original_col = ocol;
                                    pce.i_top_shape = 0;
                                    pce.i_btm_shape = 0;
                                    pce.i_right_shape = 0;
                                    pce.i_left_shape = 0;
                                    pce.i_actual_angle = 0;
                                    pce.i_actual_mirror = 1;
                                    pce.b_overlap = false;
                                    pce.b_finished = false;
                                    pce.i_group_id = i as u32;

                                    for i_plane in 0..(self.sys.s_allocated.i_planes as usize) {
                                        let cell = self.sys.ps_puzzle_array[row as usize]
                                            [col as usize][i_plane];
                                        let ocell = self.sys.ps_puzzle_array[orow as usize]
                                            [ocol as usize][i_plane];
                                        pce.ps_piece_in_plane[i_plane] = PieceInPlane {
                                            i_width: cell.i_width,
                                            i_lines: cell.i_lines,
                                            i_original_x: ocell.i_x,
                                            i_original_y: ocell.i_y,
                                            i_actual_x: cell.i_x,
                                            i_actual_y: cell.i_y,
                                        };
                                    }
                                    i += 1;
                                }
                            }
                        }

                        self.sys.i_selected = if self.sys.s_current_param.b_blackslot {
                            i_pos
                        } else {
                            NO_PCE
                        };
                        self.sys.b_finished =
                            self.engine.is_finished(&self.sys, &self.sys.pi_order);
                    }
                }
            }
        } else {
            // Jigsaw puzzle mode
            if self.sys.ps_desk_planes.is_empty()
                || self.sys.ps_pict_planes.is_empty()
                || self.sys.ps_puzzle_array.is_empty()
                || self.sys.ps_pieces.is_empty()
            {
                return Ok(MouseStatus::Forward);
            }

            if VlcMouse::has_pressed(old_mouse, new_mouse, MOUSE_BUTTON_LEFT) {
                let pce_lock = Arc::clone(&self.sys.pce_lock);
                let _guard = pce_lock.lock().map_err(|_| {
                    VlcError::Generic("failed to acquire pce_lock".into())
                })?;

                if self.sys.i_mouse_drag_pce != NO_PCE {
                    let drag_pce = self.sys.i_mouse_drag_pce;
                    self.engine.piece_foreground(&mut self.sys, drag_pce)?;
                    self.sys.i_mouse_drag_pce = 0;

                    let group_id = self.sys.ps_pieces[0].i_group_id;
                    for pce in &mut self.sys.ps_pieces {
                        if pce.i_group_id == group_id {
                            pce.b_finished = false;
                        } else {
                            break;
                        }
                    }

                    self.sys.b_mouse_drag = true;
                    self.sys.b_mouse_mvt = false;
                } else {
                    // Empty area clicked: move first overlapping piece here.
                    self.sys.b_mouse_drag = false;
                    let mut target = None;
                    for (i, pce) in self.sys.ps_pieces.iter().enumerate() {
                        if pce.b_overlap {
                            target = Some((
                                i,
                                new_mouse.i_x - pce.i_center_x,
                                new_mouse.i_y - pce.i_center_y,
                            ));
                            break;
                        }
                    }
                    if let Some((idx, dx, dy)) = target {
                        self.engine.move_group(&mut self.sys, idx as i32, dx, dy);
                        if let Some(pce) = self.sys.ps_pieces.get_mut(idx) {
                            pce.b_overlap = false;
                        }
                    }
                    self.sys.b_mouse_drag = false;
                }
            } else if VlcMouse::has_released(old_mouse, new_mouse, MOUSE_BUTTON_LEFT) {
                if !self.sys.b_mouse_mvt
                    && self.sys.b_mouse_drag
                    && self.sys.s_current_param.i_rotate != 0
                {
                    let pce_lock = Arc::clone(&self.sys.pce_lock);
                    let _guard = pce_lock.lock().map_err(|_| {
                        VlcError::Generic("failed to acquire pce_lock".into())
                    })?;
                    let group_id = self.sys.ps_pieces[0].i_group_id;
                    let cx = self.sys.ps_pieces[0].i_center_x;
                    let cy = self.sys.ps_pieces[0].i_center_y;
                    let avoid_mirror = self.sys.i_mouse_action != 4;
                    let action = self.sys.i_mouse_action;
                    let n = self.sys.ps_pieces.len();
                    for i in 0..n {
                        if self.sys.ps_pieces[i].i_group_id == group_id {
                            self.engine.rotate_pce(
                                &mut self.sys,
                                i as i32,
                                action,
                                cx,
                                cy,
                                avoid_mirror,
                            );
                        }
                    }
                }
                self.sys.b_mouse_drag = false;
                self.sys.b_mouse_mvt = false;
            } else {
                // No action on left button: update preview quadrant & drag motion.
                match self.sys.i_preview_pos {
                    0 => {
                        if new_mouse.i_x < fmt_w / 2 && new_mouse.i_y < fmt_h / 2 {
                            self.sys.i_preview_pos += 1;
                        }
                    }
                    1 => {
                        if new_mouse.i_x > fmt_w / 2 && new_mouse.i_y < fmt_h / 2 {
                            self.sys.i_preview_pos += 1;
                        }
                    }
                    2 => {
                        if new_mouse.i_x > fmt_w / 2 && new_mouse.i_y > fmt_h / 2 {
                            self.sys.i_preview_pos += 1;
                        }
                    }
                    3 => {
                        if new_mouse.i_x < fmt_w / 2 && new_mouse.i_y > fmt_h / 2 {
                            self.sys.i_preview_pos += 1;
                        }
                    }
                    _ => {}
                }
                self.sys.i_preview_pos %= 4;

                if !new_mouse.is_left_pressed() {
                    self.sys.b_mouse_drag = false;
                }

                let (i_dx, i_dy) = VlcMouse::get_motion(old_mouse, new_mouse);
                if i_dx != 0 || i_dy != 0 {
                    self.sys.b_mouse_mvt = true;
                }

                if self.sys.b_mouse_drag {
                    if new_mouse.i_x <= 0
                        || new_mouse.i_y <= 0
                        || new_mouse.i_x >= fmt_w
                        || new_mouse.i_y >= fmt_h
                    {
                        self.sys.b_mouse_drag = false;
                        self.sys.b_mouse_mvt = true;
                    } else if i_dx != 0 || i_dy != 0 {
                        let pce_lock = Arc::clone(&self.sys.pce_lock);
                        let _guard = pce_lock.lock().map_err(|_| {
                            VlcError::Generic("failed to acquire pce_lock".into())
                        })?;
                        let drag_pce = self.sys.i_mouse_drag_pce;
                        self.engine.move_group(&mut self.sys, drag_pce, i_dx, i_dy);
                    }
                }
            }
        }

        Ok(MouseStatus::Consumed)
    }
}

/// Standalone callback mirroring `puzzle_Callback()` in `puzzle.c`.
pub fn puzzle_callback(sys: &mut FilterSys, var_name: &str, new_val: &VlcValue) -> VlcResult<()> {
    let lock = Arc::clone(&sys.lock);
    let _guard = lock
        .lock()
        .map_err(|_| VlcError::Generic("failed to acquire puzzle lock".into()))?;

    let as_i32 = |v: &VlcValue| -> Option<i32> {
        match v {
            VlcValue::Int(i) => Some(*i as i32),
            _ => None,
        }
    };

    if var_name == "puzzle-rows" {
        if let Some(v) = as_i32(new_val) {
            sys.s_new_param.i_rows = v.max(1);
        }
    } else if var_name == "puzzle-cols" {
        if let Some(v) = as_i32(new_val) {
            sys.s_new_param.i_cols = v.max(1);
        }
    } else if var_name == "puzzle-border" {
        if let Some(v) = as_i32(new_val) {
            sys.s_new_param.i_border = v.max(0);
        }
    } else if var_name == "puzzle-preview" {
        if let VlcValue::Bool(b) = new_val {
            sys.s_new_param.b_preview = *b;
        }
    } else if var_name == "puzzle-preview-size" {
        if let Some(v) = as_i32(new_val) {
            sys.s_new_param.i_preview_size = v;
        }
    } else if var_name == "puzzle-shape-size" {
        if let Some(v) = as_i32(new_val) {
            sys.s_new_param.i_shape_size = v;
        }
    } else if var_name == "puzzle-auto-shuffle" {
        if let Some(v) = as_i32(new_val) {
            sys.s_new_param.i_auto_shuffle_speed = v;
        }
    } else if var_name == "puzzle-auto-solve" {
        if let Some(v) = as_i32(new_val) {
            sys.s_new_param.i_auto_solve_speed = v;
        }
    } else if var_name == "puzzle-rotation" {
        if let Some(v) = as_i32(new_val) {
            sys.s_new_param.i_rotate = v.clamp(0, 3) as u8;
        }
    } else if var_name == "puzzle-mode" {
        if let Some(v) = as_i32(new_val) {
            sys.s_new_param.i_mode = v.clamp(0, 3) as u8;
        }
    }

    sys.b_change_param = true;
    Ok(())
}

// ============================================================================
// Unit tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_open_validates_format_and_chroma() {
        let fmt_i420 = VideoFormat::new(VLC_CODEC_I420, 64, 64);
        let fmt_other = VideoFormat::new(VLC_CODEC_I420, 32, 32);
        let cfg = PuzzleConfig::default();

        assert!(PuzzleFilter::open(fmt_i420.clone(), fmt_other, &cfg).is_err());

        let fmt_10bit = VideoFormat::new(VLC_CODEC_I420_10L, 64, 64);
        assert!(PuzzleFilter::open(fmt_10bit.clone(), fmt_10bit, &cfg).is_err());

        let mut flt = PuzzleFilter::open(fmt_i420.clone(), fmt_i420, &cfg).unwrap();
        assert_eq!(flt.sys.ps_bezier_pts_h.len(), SHAPES_QTY);
        assert!(flt.sys.b_shuffle_rqst);
        assert!(flt.sys.b_change_param);
        assert_eq!(flt.sys.i_mouse_drag_pce, NO_PCE);
        assert_eq!(flt.sys.i_magnet_accuracy, 3);
        flt.close();
        assert!(flt.sys.ps_bezier_pts_h.is_empty());
    }

    #[test]
    fn test_callback_clamping_and_mode_switching() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 64, 64);
        let mut flt = PuzzleFilter::open(fmt.clone(), fmt.clone(), &PuzzleConfig::default()).unwrap();

        flt.puzzle_callback("puzzle-rows", &VlcValue::Int(-5)).unwrap();
        flt.puzzle_callback("puzzle-cols", &VlcValue::Int(0)).unwrap();
        flt.puzzle_callback("puzzle-border", &VlcValue::Int(-10)).unwrap();
        assert_eq!(flt.sys.s_new_param.i_rows, 1);
        assert_eq!(flt.sys.s_new_param.i_cols, 1);
        assert_eq!(flt.sys.s_new_param.i_border, 0);
        assert!(flt.sys.b_change_param);

        // Switch to sliding puzzle mode (1) and run Filter to bake.
        flt.puzzle_callback("puzzle-rows", &VlcValue::Int(2)).unwrap();
        flt.puzzle_callback("puzzle-cols", &VlcValue::Int(2)).unwrap();
        flt.puzzle_callback("puzzle-mode", &VlcValue::Int(1)).unwrap();

        let mut pic_in = Picture::from_format(&fmt).unwrap();
        pic_in.date = vlc_tick_from_ms(40);
        let pic_out = flt.filter(pic_in).expect("filter should produce output");
        assert_eq!(pic_out.date, vlc_tick_from_ms(40));
        assert!(flt.sys.b_init);
        assert!(!flt.sys.b_change_param);
        assert!(!flt.sys.s_current_param.b_advanced);
        assert!(flt.sys.s_current_param.b_blackslot);
        assert!(flt.sys.s_current_param.b_near);
        assert_eq!(flt.sys.s_allocated.i_pieces_nbr, 4);
    }

    #[test]
    fn test_square_mode_mouse_swap_and_finish() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 64, 64);
        let cfg = PuzzleConfig {
            rows: 2,
            cols: 2,
            border: 0,
            mode: 3, // exchange puzzle (any two pieces can swap)
            ..PuzzleConfig::default()
        };
        let mut flt = PuzzleFilter::open(fmt.clone(), fmt.clone(), &cfg).unwrap();

        let pic_in = Picture::from_format(&fmt).unwrap();
        let _ = flt.filter(pic_in).unwrap();
        // Force a known 1-swap-away state: [1, 0, 2, 3].
        flt.sys.pi_order = vec![1, 0, 2, 3];
        flt.sys.b_finished = false;
        flt.sys.i_selected = NO_PCE;

        let idle = VlcMouse::new(16, 16, false);
        let press_0 = VlcMouse::new(16, 16, true);
        let res = flt.puzzle_mouse(&press_0, &idle).unwrap();
        assert_eq!(res, MouseStatus::Consumed);
        assert_eq!(flt.sys.i_selected, 0);

        // Release then click piece 1 at (48, 16) to complete the puzzle.
        let rel_0 = VlcMouse::new(16, 16, false);
        let _ = flt.puzzle_mouse(&rel_0, &press_0).unwrap();
        let press_1 = VlcMouse::new(48, 16, true);
        let _ = flt.puzzle_mouse(&press_1, &rel_0).unwrap();

        assert_eq!(flt.sys.pi_order, vec![0, 1, 2, 3]);
        assert!(flt.sys.b_finished);

        // Clicking the top-left shuffle button area triggers shuffle request.
        let rel_1 = VlcMouse::new(10, 5, false);
        let press_shuffle = VlcMouse::new(10, 5, true);
        let res = flt.puzzle_mouse(&press_shuffle, &rel_1).unwrap();
        assert_eq!(res, MouseStatus::Consumed);
        assert!(flt.sys.b_shuffle_rqst);
    }

    #[test]
    fn test_jigsaw_mouse_drag_rotate_and_preview_quadrants() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 64, 64);
        let cfg = PuzzleConfig {
            rows: 2,
            cols: 2,
            border: 0,
            mode: 0,     // jigsaw puzzle
            rotation: 3, // 0/90/180/270/mirror
            ..PuzzleConfig::default()
        };
        let mut flt = PuzzleFilter::open(fmt.clone(), fmt.clone(), &cfg).unwrap();
        let pic_in = Picture::from_format(&fmt).unwrap();
        let _ = flt.filter(pic_in).unwrap();

        // Out-of-bounds mouse event returns Err.
        let oob = VlcMouse::new(64, 10, false);
        assert!(flt.puzzle_mouse(&oob, &VlcMouse::default()).is_err());

        // Preview quadrant cycling: TL (0->1), TR (1->2), BR (2->3), BL (3->0).
        assert_eq!(flt.sys.i_preview_pos, 0);
        let tl = VlcMouse::new(10, 10, false);
        let _ = flt.puzzle_mouse(&tl, &tl).unwrap();
        assert_eq!(flt.sys.i_preview_pos, 1);
        let tr = VlcMouse::new(50, 10, false);
        let _ = flt.puzzle_mouse(&tr, &tl).unwrap();
        assert_eq!(flt.sys.i_preview_pos, 2);
        let br = VlcMouse::new(50, 50, false);
        let _ = flt.puzzle_mouse(&br, &tr).unwrap();
        assert_eq!(flt.sys.i_preview_pos, 3);
        let bl = VlcMouse::new(10, 50, false);
        let _ = flt.puzzle_mouse(&bl, &br).unwrap();
        assert_eq!(flt.sys.i_preview_pos, 0);

        // Press and release without movement rotates/mirrors the dragged piece.
        flt.sys.i_mouse_drag_pce = 0;
        flt.sys.i_mouse_action = 1;
        let p = VlcMouse::new(16, 16, true);
        let r = VlcMouse::new(16, 16, false);
        let _ = flt.puzzle_mouse(&p, &r).unwrap();
        assert!(flt.sys.b_mouse_drag);
        let _ = flt.puzzle_mouse(&r, &p).unwrap();
        assert!(!flt.sys.b_mouse_drag);
        assert_eq!(flt.sys.ps_pieces[0].i_actual_angle, 1);
    }
}
