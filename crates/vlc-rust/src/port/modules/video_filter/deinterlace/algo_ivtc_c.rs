//! Pure-Rust port of `modules/video_filter/deinterlace/algo_ivtc.c` from `videolan/vlc`.
//!
//! IVTC (inverse telecine / 3:2 reverse pulldown) algorithm for the VLC deinterlacer.
//!
//! # Upstream Provenance
//! - Source: `videolan/vlc` — `modules/video_filter/deinterlace/algo_ivtc.c` (and declarations
//!   from `modules/video_filter/deinterlace/algo_ivtc.h`, `helpers.h`, `deinterlace.h`)
//! - Copyright (C) 2010-2011 VLC authors and VideoLAN
//! - Author: Juha Jeronen `<juha.jeronen@jyu.fi>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Number of field-pair combinations evaluated across the PCN stencil.
pub const IVTC_NUM_FIELD_PAIRS: usize = 7;

/// History window depth for IVTC cadence detection.
pub const IVTC_DETECTION_HISTORY_SIZE: usize = 3;

/// Index of the most recent entry in history arrays.
pub const IVTC_LATEST: usize = IVTC_DETECTION_HISTORY_SIZE - 1;

/// Total number of valid cadence positions (progressive + 4 TFF + 4 BFF).
pub const NUM_CADENCE_POS: usize = 9;

/// First TFF-only entry index in cadence position tables.
pub const CADENCE_POS_TFF_FIRST: usize = 1;
/// One-past-last TFF-only entry index in cadence position tables.
pub const CADENCE_POS_TFF_END: usize = 5;
/// First BFF-only entry index in cadence position tables.
pub const CADENCE_POS_BFF_FIRST: usize = 5;
/// One-past-last BFF-only entry index in cadence position tables.
pub const CADENCE_POS_BFF_END: usize = 9;

/// Vektor bitmask constants for cadence position sets.
pub const VEKTOR_CADENCE_POS_ALL: i32 = 0x1F1F;
pub const VEKTOR_CADENCE_POS_TFF: i32 = 0x00FF;
pub const VEKTOR_CADENCE_POS_BFF: i32 = 0xFF00;
pub const VEKTOR_CADENCE_POS_TFF_HIGH: i32 = 0x0010;
pub const VEKTOR_CADENCE_POS_TFF_LOW: i32 = 0x0001;
pub const VEKTOR_CADENCE_POS_BFF_HIGH: i32 = 0x1000;
pub const VEKTOR_CADENCE_POS_BFF_LOW: i32 = 0x0100;

/// IVTC filter modes (`ivtc_mode`).
///
/// - Hard telecine: burned into video stream.
/// - Soft telecine: stream consists of progressive frames; telecining handled by stream flags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum IvtcMode {
    #[default]
    Detecting = 0,
    TelecinedNtscHard = 1,
    TelecinedNtscSoft = 2,
}

/// Field pair combinations from successive frames in the PCN stencil (`ivtc_field_pair`).
///
/// `T` = top, `B` = bottom, `P` = previous, `C` = current, `N` = next.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum IvtcFieldPair {
    TpBp = 0,
    TpBc = 1,
    TcBp = 2,
    TcBc = 3,
    TcBn = 4,
    TnBc = 5,
    TnBn = 6,
}

impl IvtcFieldPair {
    #[inline]
    pub const fn as_index(self) -> usize {
        self as usize
    }
}

/// Cadence positions for the PCN stencil (`ivtc_cadence_pos`).
///
/// Note that `"dea"` in both cadence tables and a pure progressive signal
/// are indistinguishable.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum IvtcCadencePos {
    #[default]
    Invalid = -1,
    Progressive = 0,
    TffAbc = 1,
    TffBcd = 2,
    TffCde = 3,
    TffEab = 4,
    BffAbc = 5,
    BffBcd = 6,
    BffCde = 7,
    BffEab = 8,
}

impl IvtcCadencePos {
    #[inline]
    pub const fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Progressive,
            1 => Self::TffAbc,
            2 => Self::TffBcd,
            3 => Self::TffCde,
            4 => Self::TffEab,
            5 => Self::BffAbc,
            6 => Self::BffBcd,
            7 => Self::BffCde,
            8 => Self::BffEab,
            _ => Self::Invalid,
        }
    }

    #[inline]
    pub const fn to_index(self) -> Option<usize> {
        match self {
            Self::Invalid => None,
            Self::Progressive => Some(0),
            Self::TffAbc => Some(1),
            Self::TffBcd => Some(2),
            Self::TffCde => Some(3),
            Self::TffEab => Some(4),
            Self::BffAbc => Some(5),
            Self::BffBcd => Some(6),
            Self::BffCde => Some(7),
            Self::BffEab => Some(8),
        }
    }
}

/// Telecine field dominance (`ivtc_tfd`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum IvtcTfd {
    #[default]
    Invalid = -1,
    Tff = 0,
    Bff = 1,
}

impl IvtcTfd {
    #[inline]
    pub const fn to_index(self) -> Option<usize> {
        match self {
            Self::Invalid => None,
            Self::Tff => Some(0),
            Self::Bff => Some(1),
        }
    }
}

/// Operations needed in film frame reconstruction (`ivtc_op`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum IvtcOp {
    DropFrame,
    CopyN,
    CopyC,
    ComposeTnBc,
    ComposeTcBn,
}

/// Chroma operation types for composing 4:2:0 frames (`compose_chroma_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ComposeChroma {
    AltLine,
    Upconvert,
    SourceTop,
    SourceBottom,
    Merge,
}

/// Bitmask table for the "vektor" cadence detector algorithm (`pi_detected_pos_to_bitmask`).
///
/// Bitmask layout:
/// - high byte: `blank blank BFF_CARRY BFF4 BFF3 BFF2 BFF1 BFF0`
/// - low byte:  `blank blank TFF_CARRY TFF4 TFF3 TFF2 TFF1 TFF0`
pub const PI_DETECTED_POS_TO_BITMASK: [i32; NUM_CADENCE_POS] = [
    0x0808, // prog.
    0x0001, // TFF ABC
    0x0002, // TFF BCD
    0x0004, // TFF CDE
    0x0010, // TFF EAB
    0x0100, // BFF ABC
    0x0200, // BFF BCD
    0x0400, // BFF CDE
    0x1000, // BFF EAB
];

/// Position detection table for the "scores" cadence detector (`pi_best_field_pairs`).
///
/// These are the (only) field pair combinations that should give progressive frames.
pub const PI_BEST_FIELD_PAIRS: [[IvtcFieldPair; 3]; NUM_CADENCE_POS] = [
    [IvtcFieldPair::TpBp, IvtcFieldPair::TcBc, IvtcFieldPair::TnBn], // prog.
    [IvtcFieldPair::TpBp, IvtcFieldPair::TcBp, IvtcFieldPair::TnBc], // TFF ABC
    [IvtcFieldPair::TcBp, IvtcFieldPair::TnBc, IvtcFieldPair::TnBn], // TFF BCD
    [IvtcFieldPair::TcBp, IvtcFieldPair::TcBc, IvtcFieldPair::TnBn], // TFF CDE
    [IvtcFieldPair::TpBp, IvtcFieldPair::TcBc, IvtcFieldPair::TnBc], // TFF EAB
    [IvtcFieldPair::TpBp, IvtcFieldPair::TpBc, IvtcFieldPair::TcBn], // BFF ABC
    [IvtcFieldPair::TpBc, IvtcFieldPair::TcBn, IvtcFieldPair::TnBn], // BFF BCD
    [IvtcFieldPair::TpBc, IvtcFieldPair::TcBc, IvtcFieldPair::TnBn], // BFF CDE
    [IvtcFieldPair::TpBp, IvtcFieldPair::TcBc, IvtcFieldPair::TcBn], // BFF EAB
];

/// Table for extracting the `i_cadence_pos` (`0..=4`) part of `IvtcCadencePos`.
pub const PI_DETECTED_POS_TO_CADENCE_POS: [i32; NUM_CADENCE_POS] = [
    3, // prog.
    0, // TFF ABC
    1, // TFF BCD
    2, // TFF CDE
    4, // TFF EAB
    0, // BFF ABC
    1, // BFF BCD
    2, // BFF CDE
    4, // BFF EAB
];

/// Table for extracting the telecine field dominance part of `IvtcCadencePos`.
pub const PI_DETECTED_POS_TO_TFD: [IvtcTfd; NUM_CADENCE_POS] = [
    IvtcTfd::Invalid, // prog.
    IvtcTfd::Tff,     // TFF ABC
    IvtcTfd::Tff,     // TFF BCD
    IvtcTfd::Tff,     // TFF CDE
    IvtcTfd::Tff,     // TFF EAB
    IvtcTfd::Bff,     // BFF ABC
    IvtcTfd::Bff,     // BFF BCD
    IvtcTfd::Bff,     // BFF CDE
    IvtcTfd::Bff,     // BFF EAB
];

/// Operation table for film frame reconstruction (`pi_reconstruction_ops[TFD][i_cadence_pos]`).
pub const PI_RECONSTRUCTION_OPS: [[IvtcOp; 5]; 2] = [
    // TFF
    [
        IvtcOp::ComposeTnBc,
        IvtcOp::CopyN,
        IvtcOp::CopyN,
        IvtcOp::DropFrame,
        IvtcOp::ComposeTnBc,
    ],
    // BFF
    [
        IvtcOp::ComposeTcBn,
        IvtcOp::CopyN,
        IvtcOp::CopyN,
        IvtcOp::DropFrame,
        IvtcOp::ComposeTcBn,
    ],
];

/// Timestamp mangling table in 1/4 frame duration units (`pi_timestamp_deltas`).
///
/// Index: `i_cadence_pos` (`0..=4`). `-1` corresponds to the dropped frame.
pub const PI_TIMESTAMP_DELTAS: [i32; 5] = [1, 2, 3, -1, 0];

/// Algorithm-specific state for IVTC (`ivtc_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IvtcSys {
    pub i_mode: IvtcMode,
    pub i_old_mode: IvtcMode,
    /// Cadence counter, `0..=4` when locked on, or `-1` (`CADENCE_POS_INVALID`).
    pub i_cadence_pos: i32,
    pub i_tfd: IvtcTfd,

    pub pi_scores: [i32; IVTC_NUM_FIELD_PAIRS],
    pub pi_motion: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_top_rep: [bool; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_bot_rep: [bool; IVTC_DETECTION_HISTORY_SIZE],

    pub pi_final_scores: [i32; IVTC_DETECTION_HISTORY_SIZE],

    pub pi_s_cadence_pos: [IvtcCadencePos; IVTC_DETECTION_HISTORY_SIZE],
    pub pb_s_reliable: [bool; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_v_raw: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_v_cadence_pos: [IvtcCadencePos; IVTC_DETECTION_HISTORY_SIZE],
    pub pb_v_reliable: [bool; IVTC_DETECTION_HISTORY_SIZE],

    pub pi_cadence_pos_history: [IvtcCadencePos; IVTC_DETECTION_HISTORY_SIZE],

    pub b_sequence_valid: bool,
    pub pb_all_progressives: [bool; IVTC_DETECTION_HISTORY_SIZE],
}

impl Default for IvtcSys {
    fn default() -> Self {
        Self::new()
    }
}

impl IvtcSys {
    /// Creates a freshly initialized `IvtcSys` matching `IVTCClearState()`.
    pub fn new() -> Self {
        Self {
            i_mode: IvtcMode::Detecting,
            i_old_mode: IvtcMode::Detecting,
            i_cadence_pos: -1,
            i_tfd: IvtcTfd::Invalid,
            pi_scores: [0; IVTC_NUM_FIELD_PAIRS],
            pi_motion: [-1; IVTC_DETECTION_HISTORY_SIZE],
            pi_top_rep: [false; IVTC_DETECTION_HISTORY_SIZE],
            pi_bot_rep: [false; IVTC_DETECTION_HISTORY_SIZE],
            pi_final_scores: [0; IVTC_DETECTION_HISTORY_SIZE],
            pi_s_cadence_pos: [IvtcCadencePos::Invalid; IVTC_DETECTION_HISTORY_SIZE],
            pb_s_reliable: [false; IVTC_DETECTION_HISTORY_SIZE],
            pi_v_raw: [VEKTOR_CADENCE_POS_ALL; IVTC_DETECTION_HISTORY_SIZE],
            pi_v_cadence_pos: [IvtcCadencePos::Invalid; IVTC_DETECTION_HISTORY_SIZE],
            pb_v_reliable: [false; IVTC_DETECTION_HISTORY_SIZE],
            pi_cadence_pos_history: [IvtcCadencePos::Invalid; IVTC_DETECTION_HISTORY_SIZE],
            b_sequence_valid: false,
            pb_all_progressives: [false; IVTC_DETECTION_HISTORY_SIZE],
        }
    }

    /// Resets the IVTC subsystem state (`IVTCClearState()`).
    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

/// Single image plane (`plane_t`) used by IVTC picture operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IvtcPlane {
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
    pub pixels: Vec<u8>,
}

impl IvtcPlane {
    /// Allocates a zero-filled plane with `lines * pitch` bytes.
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        Self {
            lines,
            pitch,
            visible_lines: visible_lines.min(lines),
            visible_pitch: visible_pitch.min(pitch),
            pixels: vec![0; lines.saturating_mul(pitch)],
        }
    }

    /// Returns a slice for scanline `y` up to `visible_pitch`, if in bounds.
    pub fn line_slice(&self, y: usize) -> Option<&[u8]> {
        if y >= self.lines {
            return None;
        }
        let start = y.checked_mul(self.pitch)?;
        let end = start.checked_add(self.visible_pitch)?;
        self.pixels.get(start..end)
    }

    /// Returns a mutable slice for scanline `y` up to `visible_pitch`, if in bounds.
    pub fn line_slice_mut(&mut self, y: usize) -> Option<&mut [u8]> {
        if y >= self.lines {
            return None;
        }
        let start = y.checked_mul(self.pitch)?;
        let end = start.checked_add(self.visible_pitch)?;
        self.pixels.get_mut(start..end)
    }
}

/// Picture frame representation (`picture_t`) used by the IVTC filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IvtcPicture {
    pub planes: Vec<IvtcPlane>,
    pub date: VlcTick,
    pub b_top_field_first: bool,
    pub i_nb_fields: i32,
}

impl Default for IvtcPicture {
    fn default() -> Self {
        Self {
            planes: Vec::new(),
            date: VLC_TICK_INVALID,
            b_top_field_first: true,
            i_nb_fields: 2,
        }
    }
}

impl IvtcPicture {
    /// Creates a new `IvtcPicture` with the given metadata and planes.
    pub fn new(
        planes: Vec<IvtcPlane>,
        date: VlcTick,
        b_top_field_first: bool,
        i_nb_fields: i32,
    ) -> Self {
        Self {
            planes,
            date,
            b_top_field_first,
            i_nb_fields,
        }
    }
}

/// Low-level pixel operations required by the IVTC pipeline.
///
/// Mirrors `CalculateInterlaceScore()`, `EstimateNumBlocksWithMotion()`,
/// `ComposeFrame()`, `picture_Copy()`, and `msg_Dbg()` from `helpers.h` and `vlc_picture.h`.
pub trait IvtcBackend {
    /// Estimates how interlaced the given `(pic_top, pic_bot)` field pair is (`>= 0`, or `-1` on error).
    fn calculate_interlace_score(&self, pic_top: &IvtcPicture, pic_bot: &IvtcPicture) -> i32;

    /// Estimates the number of 8x8 blocks with motion between `prev` and `curr`.
    ///
    /// Returns `(total_blocks_with_motion, top_field_blocks, bot_field_blocks)`.
    fn estimate_num_blocks_with_motion(
        &self,
        prev: &IvtcPicture,
        curr: &IvtcPicture,
    ) -> (i32, i32, i32);

    /// Composes a progressive frame from the top field of `inpic_top` and bottom field of `inpic_bot`.
    fn compose_frame(
        &self,
        dst: &mut IvtcPicture,
        inpic_top: &IvtcPicture,
        inpic_bot: &IvtcPicture,
        output_chroma: ComposeChroma,
        swapped_uv_conversion: bool,
    );

    /// Copies pixels and metadata from `src` into `dst`.
    fn copy_picture(&self, dst: &mut IvtcPicture, src: &IvtcPicture) {
        *dst = src.clone();
    }

    /// Emits a debug log line (`msg_Dbg`).
    fn log_debug(&mut self, _msg: &str) {}
}

/// Default pure-Rust implementation of `IvtcBackend` operating directly on `IvtcPicture` planes.
#[derive(Debug, Default, Clone)]
pub struct DefaultIvtcBackend {
    pub debug_logs: Vec<String>,
}

impl DefaultIvtcBackend {
    pub fn new() -> Self {
        Self::default()
    }

    /// Field-aware line fetch: even rows come from `pic_top`, odd rows from `pic_bot`.
    fn field_line<'a>(
        plane_top: &'a IvtcPlane,
        plane_bot: &'a IvtcPlane,
        y: usize,
    ) -> Option<&'a [u8]> {
        if y % 2 == 0 {
            plane_top.line_slice(y)
        } else {
            plane_bot.line_slice(y)
        }
    }
}

impl IvtcBackend for DefaultIvtcBackend {
    fn calculate_interlace_score(&self, pic_top: &IvtcPicture, pic_bot: &IvtcPicture) -> i32 {
        if pic_top.planes.len() != pic_bot.planes.len() {
            return -1;
        }
        let mut score: i64 = 0;
        for (pt, pb) in pic_top.planes.iter().zip(pic_bot.planes.iter()) {
            if pt.visible_lines != pb.visible_lines {
                return -1;
            }
            let h = pt.visible_lines;
            let w = pt.visible_pitch.min(pb.visible_pitch);
            if h < 3 || w == 0 {
                continue;
            }
            for y in 1..(h - 1) {
                let Some(above) = Self::field_line(pt, pb, y - 1) else { continue };
                let Some(center) = Self::field_line(pt, pb, y) else { continue };
                let Some(below) = Self::field_line(pt, pb, y + 1) else { continue };
                for x in 0..w {
                    let a = i32::from(above[x]);
                    let c = i32::from(center[x]);
                    let b = i32::from(below[x]);
                    let comb = (a - c) * (b - c);
                    if comb > 0 {
                        score += i64::from(comb >> 4);
                    }
                }
            }
        }
        score.clamp(0, i64::from(i32::MAX)) as i32
    }

    fn estimate_num_blocks_with_motion(
        &self,
        prev: &IvtcPicture,
        curr: &IvtcPicture,
    ) -> (i32, i32, i32) {
        if prev.planes.len() != curr.planes.len() {
            return (-1, 0, 0);
        }
        const BLOCK_SIZE: usize = 8;
        const FIELD_DIFF_THRESH: i32 = 8 * 4 * 4;
        const FULL_DIFF_THRESH: i32 = 8 * 8 * 4;

        let mut total_blocks = 0i32;
        let mut top_blocks = 0i32;
        let mut bot_blocks = 0i32;

        for (pp, cp) in prev.planes.iter().zip(curr.planes.iter()) {
            if pp.visible_lines != cp.visible_lines {
                return (-1, 0, 0);
            }
            let h = pp.visible_lines;
            let w = pp.visible_pitch.min(cp.visible_pitch);
            let mut by = 0;
            while by + BLOCK_SIZE <= h {
                let mut bx = 0;
                while bx + BLOCK_SIZE <= w {
                    let mut top_diff = 0i32;
                    let mut bot_diff = 0i32;
                    for dy in 0..BLOCK_SIZE {
                        let y = by + dy;
                        let (Some(pl), Some(cl)) = (pp.line_slice(y), cp.line_slice(y)) else {
                            continue;
                        };
                        let mut row_sum = 0i32;
                        for dx in 0..BLOCK_SIZE {
                            let x = bx + dx;
                            row_sum += (i32::from(pl[x]) - i32::from(cl[x])).abs();
                        }
                        if y % 2 == 0 {
                            top_diff += row_sum;
                        } else {
                            bot_diff += row_sum;
                        }
                    }
                    if top_diff > FIELD_DIFF_THRESH {
                        top_blocks += 1;
                    }
                    if bot_diff > FIELD_DIFF_THRESH {
                        bot_blocks += 1;
                    }
                    if top_diff + bot_diff > FULL_DIFF_THRESH {
                        total_blocks += 1;
                    }
                    bx += BLOCK_SIZE;
                }
                by += BLOCK_SIZE;
            }
        }
        (total_blocks, top_blocks, bot_blocks)
    }

    fn compose_frame(
        &self,
        dst: &mut IvtcPicture,
        inpic_top: &IvtcPicture,
        inpic_bot: &IvtcPicture,
        output_chroma: ComposeChroma,
        _swapped_uv_conversion: bool,
    ) {
        let num_planes = dst
            .planes
            .len()
            .min(inpic_top.planes.len())
            .min(inpic_bot.planes.len());

        for p_idx in 0..num_planes {
            let dst_plane = &mut dst.planes[p_idx];
            let top_plane = &inpic_top.planes[p_idx];
            let bot_plane = &inpic_bot.planes[p_idx];
            let h = dst_plane
                .visible_lines
                .min(top_plane.visible_lines)
                .min(bot_plane.visible_lines);
            let w = dst_plane
                .visible_pitch
                .min(top_plane.visible_pitch)
                .min(bot_plane.visible_pitch);

            for y in 0..h {
                let Some(dst_line) = dst_plane.line_slice_mut(y) else { continue };
                let src_line = if p_idx == 0 || output_chroma == ComposeChroma::AltLine {
                    if y % 2 == 0 {
                        top_plane.line_slice(y)
                    } else {
                        bot_plane.line_slice(y)
                    }
                } else {
                    match output_chroma {
                        ComposeChroma::SourceTop => top_plane.line_slice(y),
                        ComposeChroma::SourceBottom => bot_plane.line_slice(y),
                        ComposeChroma::Merge => {
                            if let (Some(tl), Some(bl)) =
                                (top_plane.line_slice(y), bot_plane.line_slice(y))
                            {
                                for x in 0..w {
                                    dst_line[x] =
                                        ((u16::from(tl[x]) + u16::from(bl[x])) / 2) as u8;
                                }
                            }
                            None
                        }
                        ComposeChroma::AltLine | ComposeChroma::Upconvert => {
                            if y % 2 == 0 {
                                top_plane.line_slice(y)
                            } else {
                                bot_plane.line_slice(y)
                            }
                        }
                    }
                };

                if let Some(src) = src_line {
                    dst_line[..w].copy_from_slice(&src[..w]);
                }
            }
        }
        dst.date = inpic_top.date;
        dst.b_top_field_first = inpic_top.b_top_field_first;
        dst.i_nb_fields = inpic_top.i_nb_fields;
    }

    fn log_debug(&mut self, msg: &str) {
        self.debug_logs.push(msg.to_owned());
    }
}

/// Top-level filter state combining `ivtc_sys_t` and the 3-frame PCN history buffer.
#[derive(Debug, Clone, Default)]
pub struct IvtcFilter {
    pub ivtc: IvtcSys,
    /// PCN stencil history buffer: `[0]` = prev, `[1]` = curr, `[2]` = next.
    pub pp_history: [Option<IvtcPicture>; 3],
}

impl IvtcFilter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Slides a new input frame into the 3-frame PCN stencil (`pp_history`).
    pub fn push_input(&mut self, pic: IvtcPicture) {
        self.pp_history[0] = self.pp_history[1].take();
        self.pp_history[1] = self.pp_history[2].take();
        self.pp_history[2] = Some(pic);
    }
}

/// Slides detector histories at the start of a new frame (`IVTCFrameInit`).
///
/// Runs at every frame, including the first two, and does not require the
/// input frame history buffer.
pub fn ivtc_frame_init(ivtc: &mut IvtcSys) {
    for i in 1..IVTC_DETECTION_HISTORY_SIZE {
        ivtc.pi_top_rep[i - 1] = ivtc.pi_top_rep[i];
        ivtc.pi_bot_rep[i - 1] = ivtc.pi_bot_rep[i];
        ivtc.pi_motion[i - 1] = ivtc.pi_motion[i];

        ivtc.pi_s_cadence_pos[i - 1] = ivtc.pi_s_cadence_pos[i];
        ivtc.pb_s_reliable[i - 1] = ivtc.pb_s_reliable[i];
        ivtc.pi_v_cadence_pos[i - 1] = ivtc.pi_v_cadence_pos[i];
        ivtc.pi_v_raw[i - 1] = ivtc.pi_v_raw[i];
        ivtc.pb_v_reliable[i - 1] = ivtc.pb_v_reliable[i];

        ivtc.pi_cadence_pos_history[i - 1] = ivtc.pi_cadence_pos_history[i];
        ivtc.pb_all_progressives[i - 1] = ivtc.pb_all_progressives[i];
    }

    // The latest position has not been detected yet.
    ivtc.pi_s_cadence_pos[IVTC_LATEST] = IvtcCadencePos::Invalid;
    ivtc.pb_s_reliable[IVTC_LATEST] = false;
    ivtc.pi_v_cadence_pos[IVTC_LATEST] = IvtcCadencePos::Invalid;
    ivtc.pi_v_raw[IVTC_LATEST] = VEKTOR_CADENCE_POS_ALL;
    ivtc.pb_v_reliable[IVTC_LATEST] = false;
    ivtc.pi_cadence_pos_history[IVTC_LATEST] = IvtcCadencePos::Invalid;
    ivtc.pi_top_rep[IVTC_LATEST] = false;
    ivtc.pi_bot_rep[IVTC_LATEST] = false;
    ivtc.pi_motion[IVTC_LATEST] = -1;
    ivtc.pb_all_progressives[IVTC_LATEST] = false;

    // Slide history of field pair interlace scores
    ivtc.pi_scores[IvtcFieldPair::TpBp.as_index()] =
        ivtc.pi_scores[IvtcFieldPair::TcBc.as_index()];
    ivtc.pi_scores[IvtcFieldPair::TpBc.as_index()] =
        ivtc.pi_scores[IvtcFieldPair::TcBn.as_index()];
    ivtc.pi_scores[IvtcFieldPair::TcBp.as_index()] =
        ivtc.pi_scores[IvtcFieldPair::TnBc.as_index()];
    ivtc.pi_scores[IvtcFieldPair::TcBc.as_index()] =
        ivtc.pi_scores[IvtcFieldPair::TnBn.as_index()];
    // These have not been detected yet
    ivtc.pi_scores[IvtcFieldPair::TcBn.as_index()] = 0;
    ivtc.pi_scores[IvtcFieldPair::TnBc.as_index()] = 0;
    ivtc.pi_scores[IvtcFieldPair::TnBn.as_index()] = 0;
}

/// Computes raw low-level detector data at the start of a new frame (`IVTCLowLevelDetect`).
///
/// Requires `curr` and `next` in `pp_history` and `ivtc_frame_init()` called first.
pub fn ivtc_low_level_detect<B: IvtcBackend>(
    ivtc: &mut IvtcSys,
    curr: &IvtcPicture,
    next: &IvtcPicture,
    backend: &B,
) {
    ivtc.pi_scores[IvtcFieldPair::TnBn.as_index()] = backend.calculate_interlace_score(next, next);
    ivtc.pi_scores[IvtcFieldPair::TnBc.as_index()] = backend.calculate_interlace_score(next, curr);
    ivtc.pi_scores[IvtcFieldPair::TcBn.as_index()] = backend.calculate_interlace_score(curr, next);

    let (i_motion, i_top, i_bot) = backend.estimate_num_blocks_with_motion(curr, next);
    ivtc.pi_motion[IVTC_LATEST] = i_motion;

    // If one field changes "clearly more" than the other (2/3 threshold),
    // the less-changed one is a likely duplicate.
    ivtc.pi_top_rep[IVTC_LATEST] = i_top <= (2 * i_bot) / 3;
    ivtc.pi_bot_rep[IVTC_LATEST] = i_bot <= (2 * i_top) / 3;
}

/// Detects cadence position by the interlace-scores-based algorithm (`IVTCCadenceDetectAlgoScores`).
pub fn ivtc_cadence_detect_algo_scores(ivtc: &mut IvtcSys, next: &IvtcPicture) {
    let mut pi_ivtc_scores = [0i64; NUM_CADENCE_POS];
    for i in 0..NUM_CADENCE_POS {
        pi_ivtc_scores[i] = i64::from(ivtc.pi_scores[PI_BEST_FIELD_PAIRS[i][0].as_index()])
            + i64::from(ivtc.pi_scores[PI_BEST_FIELD_PAIRS[i][1].as_index()])
            + i64::from(ivtc.pi_scores[PI_BEST_FIELD_PAIRS[i][2].as_index()]);
    }

    // Find minimum
    let mut j: usize = 0; // CADENCE_POS_PROGRESSIVE (valid regardless of TFD)
    let mut minscore = pi_ivtc_scores[j];

    // A TFF (respectively BFF) stream may only have TFF (respectively BFF) telecine.
    let (imin, iend) = if next.b_top_field_first {
        (CADENCE_POS_TFF_FIRST, CADENCE_POS_TFF_END)
    } else {
        (CADENCE_POS_BFF_FIRST, CADENCE_POS_BFF_END)
    };

    for (i, &score) in pi_ivtc_scores.iter().enumerate().take(iend).skip(imin) {
        if score < minscore {
            minscore = score;
            j = i;
        }
    }

    ivtc.pi_s_cadence_pos[IVTC_LATEST] = IvtcCadencePos::from_index(j);

    // Sample mean with and without the winner
    let mut mean = pi_ivtc_scores[0];
    let mut mean_except_min = if j != 0 { pi_ivtc_scores[0] } else { 0 };
    for (i, &score) in pi_ivtc_scores.iter().enumerate().take(iend).skip(imin) {
        mean += score;
        if i != j {
            mean_except_min += score;
        }
    }
    let count_all = (iend - imin + 1) as i64;
    let count_exm = (iend - imin) as i64;
    mean /= count_all;
    mean_except_min /= count_exm;

    let mean_ratio = (mean_except_min as f64) / (mean as f64);

    // Sample variance with and without the winner
    let diff0 = pi_ivtc_scores[0] - mean;
    let mut var: i64 = diff0 * diff0;
    let mut var_except_min: i64 = if j != 0 {
        let diff_exm = pi_ivtc_scores[0] - mean_except_min;
        diff_exm * diff_exm
    } else {
        0
    };
    for (i, &score) in pi_ivtc_scores.iter().enumerate().take(iend).skip(imin) {
        let diff = score - mean;
        var += diff * diff;
        if i != j {
            let diff_exm = score - mean_except_min;
            var_except_min += diff_exm * diff_exm;
        }
    }
    var /= count_all;
    var_except_min /= count_exm;

    let j_curr = ivtc.pi_cadence_pos_history[IVTC_LATEST - 1];
    let pos_next = PI_DETECTED_POS_TO_CADENCE_POS[j];

    let b_expected = if let Some(curr_idx) = j_curr.to_index() {
        let pos_curr = PI_DETECTED_POS_TO_CADENCE_POS[curr_idx];
        pos_next == (pos_curr + 1) % 5
    } else {
        false
    };

    let i_blocks_with_motion = ivtc.pi_motion[IVTC_LATEST];

    let b_result_reliable = i_blocks_with_motion > 0
        && mean_ratio > 1.005
        && (b_expected || ((var as f64) > 1.17 * (var_except_min as f64)));

    ivtc.pb_s_reliable[IVTC_LATEST] = b_result_reliable;
}

/// Detects cadence position by the hard field repeat algorithm ("vektor")
/// (`IVTCCadenceDetectAlgoVektor`).
pub fn ivtc_cadence_detect_algo_vektor(ivtc: &mut IvtcSys, next: &IvtcPicture) {
    let mut detected = 0i32;
    detected |= PI_DETECTED_POS_TO_BITMASK[0]; // CADENCE_POS_PROGRESSIVE

    let b_top_rep = ivtc.pi_top_rep[IVTC_LATEST];
    let b_bot_rep = ivtc.pi_bot_rep[IVTC_LATEST];
    let b_old_top_rep = ivtc.pi_top_rep[IVTC_LATEST - 1];
    let b_old_bot_rep = ivtc.pi_bot_rep[IVTC_LATEST - 1];

    if b_top_rep {
        detected |= PI_DETECTED_POS_TO_BITMASK[IvtcCadencePos::TffEab as usize];
        detected |= PI_DETECTED_POS_TO_BITMASK[IvtcCadencePos::BffBcd as usize];
    }
    if b_old_top_rep {
        detected |= PI_DETECTED_POS_TO_BITMASK[IvtcCadencePos::TffAbc as usize];
        detected |= PI_DETECTED_POS_TO_BITMASK[IvtcCadencePos::BffCde as usize];
    }
    if b_bot_rep {
        detected |= PI_DETECTED_POS_TO_BITMASK[IvtcCadencePos::TffBcd as usize];
        detected |= PI_DETECTED_POS_TO_BITMASK[IvtcCadencePos::BffEab as usize];
    }
    if b_old_bot_rep {
        detected |= PI_DETECTED_POS_TO_BITMASK[IvtcCadencePos::TffCde as usize];
        detected |= PI_DETECTED_POS_TO_BITMASK[IvtcCadencePos::BffAbc as usize];
    }

    if next.b_top_field_first {
        detected &= VEKTOR_CADENCE_POS_TFF;
    } else {
        detected &= VEKTOR_CADENCE_POS_BFF;
    }

    let mut predicted = ivtc.pi_v_raw[IVTC_LATEST - 1];
    let b_wrap_tff = (predicted & VEKTOR_CADENCE_POS_TFF_HIGH) != 0;
    let b_wrap_bff = (predicted & VEKTOR_CADENCE_POS_BFF_HIGH) != 0;

    predicted = (predicted << 1) & VEKTOR_CADENCE_POS_ALL;
    if b_wrap_tff {
        predicted |= VEKTOR_CADENCE_POS_TFF_LOW;
    }
    if b_wrap_bff {
        predicted |= VEKTOR_CADENCE_POS_BFF_LOW;
    }

    if (detected & predicted) != 0 {
        detected &= predicted;
    } else {
        detected = VEKTOR_CADENCE_POS_ALL;
    }

    ivtc.pi_v_raw[IVTC_LATEST] = detected;

    let mut exact = IvtcCadencePos::Invalid;
    if detected != 0 {
        for (i, &mask) in PI_DETECTED_POS_TO_BITMASK.iter().enumerate() {
            if detected == (detected & mask) {
                exact = IvtcCadencePos::from_index(i);
                break;
            }
        }
    }

    ivtc.pi_v_cadence_pos[IVTC_LATEST] = exact;
    ivtc.pb_v_reliable[IVTC_LATEST] = exact != IvtcCadencePos::Invalid;
}

/// Decides the final detected cadence position for the current PCN stencil
/// (`IVTCCadenceDetectFinalize`).
pub fn ivtc_cadence_detect_finalize(ivtc: &mut IvtcSys) {
    let pos = if ivtc.pb_v_reliable[IVTC_LATEST] {
        ivtc.pi_v_cadence_pos[IVTC_LATEST]
    } else if ivtc.pb_s_reliable[IVTC_LATEST] {
        ivtc.pi_s_cadence_pos[IVTC_LATEST]
    } else {
        IvtcCadencePos::Invalid
    };
    ivtc.pi_cadence_pos_history[IVTC_LATEST] = pos;
}

/// Detects soft telecine from stream flags (`IVTCSoftTelecineDetect`).
pub fn ivtc_soft_telecine_detect<B: IvtcBackend>(
    ivtc: &mut IvtcSys,
    prev: &IvtcPicture,
    curr: &IvtcPicture,
    next: &IvtcPicture,
    backend: &mut B,
) {
    let b_soft_telecine_1 =
        prev.i_nb_fields == 2 && curr.i_nb_fields == 3 && next.i_nb_fields == 2;
    let b_soft_telecine_2 =
        prev.i_nb_fields == 3 && curr.i_nb_fields == 2 && next.i_nb_fields == 3;
    let b_soft_telecine_3 =
        prev.i_nb_fields == 3 && curr.i_nb_fields == 2 && next.i_nb_fields == 2;

    if b_soft_telecine_1 || b_soft_telecine_2 || b_soft_telecine_3 {
        if ivtc.i_mode != IvtcMode::TelecinedNtscSoft {
            backend.log_debug("IVTC: 3:2 pulldown: NTSC soft telecine detected.");
            ivtc.i_old_mode = ivtc.i_mode;
        }
        ivtc.i_mode = IvtcMode::TelecinedNtscSoft;
        ivtc.i_cadence_pos = -1;
        ivtc.i_tfd = IvtcTfd::Invalid;
    } else if ivtc.i_mode == IvtcMode::TelecinedNtscSoft {
        backend.log_debug(
            "IVTC: 3:2 pulldown: NTSC soft telecine ended. Returning to previous mode.",
        );
        ivtc.i_mode = ivtc.i_old_mode;
        ivtc.i_cadence_pos = 0;
        ivtc.i_tfd = if next.b_top_field_first {
            IvtcTfd::Tff
        } else {
            IvtcTfd::Bff
        };
    }
}

/// Analyzes the history of detected cadence positions and enters/exits
/// `IvtcMode::TelecinedNtscHard` when appropriate (`IVTCCadenceAnalyze`).
pub fn ivtc_cadence_analyze<B: IvtcBackend>(
    ivtc: &mut IvtcSys,
    prev: &IvtcPicture,
    curr: &IvtcPicture,
    next: &IvtcPicture,
    backend: &mut B,
) {
    let j_next = ivtc.pi_cadence_pos_history[IVTC_LATEST];
    let j_curr = ivtc.pi_cadence_pos_history[IVTC_LATEST - 1];
    let j_prev = ivtc.pi_cadence_pos_history[IVTC_LATEST - 2];

    let b_expected = match (j_next.to_index(), j_curr.to_index()) {
        (Some(inext), Some(icurr)) => {
            let pos_next = PI_DETECTED_POS_TO_CADENCE_POS[inext];
            let pos_curr = PI_DETECTED_POS_TO_CADENCE_POS[icurr];
            pos_next == (pos_curr + 1) % 5
        }
        _ => false,
    };

    let b_old_expected = match (j_curr.to_index(), j_prev.to_index()) {
        (Some(icurr), Some(iprev)) => {
            let pos_curr = PI_DETECTED_POS_TO_CADENCE_POS[icurr];
            let pos_prev = PI_DETECTED_POS_TO_CADENCE_POS[iprev];
            pos_curr == (pos_prev + 1) % 5
        }
        _ => false,
    };

    let i_motion = ivtc.pi_motion[IVTC_LATEST];
    let i_old_motion = ivtc.pi_motion[IVTC_LATEST - 1];

    let b_prev_valid = prev.i_nb_fields == 2;
    let b_curr_valid = curr.i_nb_fields == 2 && (i_old_motion > 0 || b_old_expected);
    let b_next_valid = next.i_nb_fields == 2 && (i_motion > 0 || b_expected);
    let mut b_no_invalids = b_prev_valid && b_curr_valid && b_next_valid;

    if b_no_invalids {
        for &pos in &ivtc.pi_cadence_pos_history {
            if pos == IvtcCadencePos::Invalid {
                b_no_invalids = false;
                break;
            }
        }
    }

    ivtc.b_sequence_valid = false;
    if b_no_invalids {
        let mut pi_tfd = [IvtcTfd::Invalid; IVTC_DETECTION_HISTORY_SIZE];
        let mut pi_pos = [0i32; IVTC_DETECTION_HISTORY_SIZE];
        for i in 0..IVTC_DETECTION_HISTORY_SIZE {
            let idx = ivtc.pi_cadence_pos_history[i]
                .to_index()
                .expect("validated non-invalid cadence pos");
            pi_pos[i] = PI_DETECTED_POS_TO_CADENCE_POS[idx];
            pi_tfd[i] = PI_DETECTED_POS_TO_TFD[idx];
        }

        ivtc.b_sequence_valid = true;
        let mut b_all_progressive = pi_pos[0] == 3;
        let mut j = pi_pos[0];
        for &pos in pi_pos.iter().skip(1) {
            j += 1;
            if pos != (j % 5) {
                ivtc.b_sequence_valid = false;
            }
            if pos != 3 {
                b_all_progressive = false;
            }
        }
        ivtc.pb_all_progressives[IVTC_LATEST] = b_all_progressive;

        if ivtc.b_sequence_valid {
            let mut i_vote_tff = 0;
            let mut i_vote_bff = 0;
            for &tfd in &pi_tfd {
                match tfd {
                    IvtcTfd::Invalid => {}
                    IvtcTfd::Tff => i_vote_tff += 1,
                    IvtcTfd::Bff => i_vote_bff += 1,
                }
            }

            let i_telecine_field_dominance = if i_vote_tff >= 2 {
                IvtcTfd::Tff
            } else if i_vote_bff >= 2 {
                IvtcTfd::Bff
            } else {
                IvtcTfd::Invalid
            };

            if i_telecine_field_dominance == IvtcTfd::Tff {
                if ivtc.i_mode != IvtcMode::TelecinedNtscHard {
                    backend.log_debug("IVTC: 3:2 pulldown: NTSC TFF hard telecine detected.");
                }
                ivtc.i_mode = IvtcMode::TelecinedNtscHard;
                ivtc.i_cadence_pos = pi_pos[IVTC_LATEST];
                ivtc.i_tfd = IvtcTfd::Tff;
            } else if i_telecine_field_dominance == IvtcTfd::Bff {
                if ivtc.i_mode != IvtcMode::TelecinedNtscHard {
                    backend.log_debug("IVTC: 3:2 pulldown: NTSC BFF hard telecine detected.");
                }
                ivtc.i_mode = IvtcMode::TelecinedNtscHard;
                ivtc.i_cadence_pos = pi_pos[IVTC_LATEST];
                ivtc.i_tfd = IvtcTfd::Bff;
            }
        } else if b_all_progressive {
            let b_really_all_progressive = ivtc.pb_all_progressives.iter().all(|&p| p);
            if b_really_all_progressive {
                if ivtc.i_mode == IvtcMode::TelecinedNtscHard {
                    backend.log_debug("IVTC: 3:2 pulldown: progressive signal detected.");
                }
                ivtc.i_mode = IvtcMode::Detecting;
                ivtc.i_cadence_pos = -1;
                ivtc.i_tfd = IvtcTfd::Invalid;
            }
        }
    }
}

/// Renders or drops the current frame and updates output PTS (`IVTCOutputOrDropFrame`).
///
/// Returns `true` if a film frame was rendered into `dst`, or `false` if dropped.
pub fn ivtc_output_or_drop_frame<B: IvtcBackend>(
    ivtc: &mut IvtcSys,
    curr: &IvtcPicture,
    next: &IvtcPicture,
    dst: &mut IvtcPicture,
    backend: &mut B,
) -> bool {
    let mut t_final: VlcTick = VLC_TICK_INVALID;
    let mut i_result_score: i32 = -1;
    let mut op = IvtcOp::CopyN;

    if ivtc.i_mode == IvtcMode::TelecinedNtscHard {
        if ivtc.b_sequence_valid {
            let tfd_idx = ivtc
                .i_tfd
                .to_index()
                .expect("valid TFD when b_sequence_valid is true");
            let cad_idx = usize::try_from(ivtc.i_cadence_pos)
                .ok()
                .filter(|&c| c < 5)
                .expect("valid cadence_pos 0..5 when b_sequence_valid is true");

            op = PI_RECONSTRUCTION_OPS[tfd_idx][cad_idx];

            if op == IvtcOp::DropFrame {
                ivtc.i_cadence_pos = (ivtc.i_cadence_pos + 1) % 5;
                return false;
            } else {
                i_result_score = match op {
                    IvtcOp::CopyN => ivtc.pi_scores[IvtcFieldPair::TnBn.as_index()],
                    IvtcOp::CopyC => ivtc.pi_scores[IvtcFieldPair::TcBc.as_index()],
                    IvtcOp::ComposeTnBc => ivtc.pi_scores[IvtcFieldPair::TnBc.as_index()],
                    IvtcOp::ComposeTcBn => ivtc.pi_scores[IvtcFieldPair::TcBn.as_index()],
                    IvtcOp::DropFrame => unreachable!(),
                };

                let i_avg: i32 = ivtc.pi_final_scores.iter().sum::<i32>()
                    / (IVTC_DETECTION_HISTORY_SIZE as i32);

                if i_result_score > 1000 && i_result_score > 2 * i_avg {
                    ivtc.b_sequence_valid = false;
                    backend.log_debug(&format!(
                        "Rejected cadence-based frame construction: interlace score {i_result_score} (running average {i_avg})"
                    ));
                    ivtc.pi_v_raw[IVTC_LATEST] = VEKTOR_CADENCE_POS_ALL;
                }
            }
        }

        if !ivtc.b_sequence_valid {
            let tnbn = ivtc.pi_scores[IvtcFieldPair::TnBn.as_index()];
            let tnbc = ivtc.pi_scores[IvtcFieldPair::TnBc.as_index()];
            let tcbn = ivtc.pi_scores[IvtcFieldPair::TcBn.as_index()];

            if next.b_top_field_first {
                if tnbn <= tnbc {
                    op = IvtcOp::CopyN;
                    i_result_score = tnbn;
                } else {
                    op = IvtcOp::ComposeTnBc;
                    i_result_score = tnbc;
                }
            } else if tnbn <= tcbn {
                op = IvtcOp::CopyN;
                i_result_score = tnbn;
            } else {
                op = IvtcOp::ComposeTcBn;
                i_result_score = tcbn;
            }
        }

        if ivtc.b_sequence_valid {
            let cad_idx = usize::try_from(ivtc.i_cadence_pos)
                .ok()
                .filter(|&c| c < 5)
                .expect("valid cadence_pos 0..5");
            let i_timestamp_delta = PI_TIMESTAMP_DELTAS[cad_idx];
            debug_assert!(i_timestamp_delta >= 0);

            t_final = curr.date + (next.date - curr.date) * i64::from(i_timestamp_delta) / 4;
        } else {
            t_final = curr.date;
        }

        ivtc.i_cadence_pos = (ivtc.i_cadence_pos + 1) % 5;
    } else if ivtc.i_mode == IvtcMode::TelecinedNtscSoft {
        op = IvtcOp::CopyC;
        i_result_score = ivtc.pi_scores[IvtcFieldPair::TcBc.as_index()];

        if curr.i_nb_fields == 3 {
            let i_half_field_dur = ((next.date - curr.date) / 3) / 2;
            t_final = curr.date + i_half_field_dur;
        } else {
            t_final = curr.date;
        }
    } else {
        op = IvtcOp::CopyN;
        i_result_score = ivtc.pi_scores[IvtcFieldPair::TnBn.as_index()];
        t_final = next.date;
    }

    debug_assert_ne!(op, IvtcOp::DropFrame);

    match op {
        IvtcOp::CopyN => backend.copy_picture(dst, next),
        IvtcOp::CopyC => backend.copy_picture(dst, curr),
        IvtcOp::ComposeTnBc => {
            backend.compose_frame(dst, next, curr, ComposeChroma::AltLine, false);
        }
        IvtcOp::ComposeTcBn => {
            backend.compose_frame(dst, curr, next, ComposeChroma::AltLine, false);
        }
        IvtcOp::DropFrame => unreachable!(),
    }

    for i in 1..IVTC_DETECTION_HISTORY_SIZE {
        ivtc.pi_final_scores[i - 1] = ivtc.pi_final_scores[i];
    }
    ivtc.pi_final_scores[IVTC_LATEST] = i_result_score;

    if t_final != VLC_TICK_INVALID {
        dst.date = t_final;
    }

    true
}

/// Outcome of a single `RenderIVTC` step.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum IvtcRenderOutcome {
    /// A film frame was reconstructed into `dst` (`VLC_SUCCESS`).
    Output,
    /// Frame was dropped as part of normal IVTC operation (`VLC_EGENERIC`).
    Dropped,
}

/// Performs inverse telecine (`RenderIVTC`), returning `IvtcRenderOutcome`.
///
/// Uses the 3-frame PCN stencil in `filter.pp_history`.
pub fn render_ivtc_frame<B: IvtcBackend>(
    filter: &mut IvtcFilter,
    dst: &mut IvtcPicture,
    backend: &mut B,
) -> VlcResult<IvtcRenderOutcome> {
    let Some(next) = filter.pp_history[2].as_ref() else {
        return Err(VlcError::Generic("IVTC history buffer has no next frame".into()));
    };

    ivtc_frame_init(&mut filter.ivtc);

    match (filter.pp_history[0].as_ref(), filter.pp_history[1].as_ref()) {
        (Some(prev), Some(curr)) => {
            ivtc_low_level_detect(&mut filter.ivtc, curr, next, backend);
            ivtc_soft_telecine_detect(&mut filter.ivtc, prev, curr, next, backend);
            ivtc_cadence_detect_algo_scores(&mut filter.ivtc, next);
            ivtc_cadence_detect_algo_vektor(&mut filter.ivtc, next);
            ivtc_cadence_detect_finalize(&mut filter.ivtc);
            ivtc_cadence_analyze(&mut filter.ivtc, prev, curr, next, backend);

            if ivtc_output_or_drop_frame(&mut filter.ivtc, curr, next, dst, backend) {
                Ok(IvtcRenderOutcome::Output)
            } else {
                Ok(IvtcRenderOutcome::Dropped)
            }
        }
        (None, None) => {
            // First frame: render as-is and initialize TPBP/final_scores[0].
            let i_score = backend.calculate_interlace_score(next, next);
            filter.ivtc.pi_scores[IvtcFieldPair::TnBn.as_index()] = i_score;
            filter.ivtc.pi_final_scores[0] = i_score;
            backend.copy_picture(dst, next);
            Ok(IvtcRenderOutcome::Output)
        }
        (None, Some(curr)) => {
            // Second frame: run low-level detect and pass through.
            ivtc_low_level_detect(&mut filter.ivtc, curr, next, backend);
            filter.ivtc.pi_final_scores[1] =
                filter.ivtc.pi_scores[IvtcFieldPair::TnBn.as_index()];
            backend.copy_picture(dst, next);
            Ok(IvtcRenderOutcome::Output)
        }
        (Some(_), None) => Err(VlcError::Generic(
            "IVTC history buffer invariant violated: prev without curr".into(),
        )),
    }
}

/// C-ABI-aligned wrapper for `RenderIVTC(filter_t *, picture_t *, picture_t *)`.
///
/// Returns `Ok(())` (`VLC_SUCCESS`) when an output frame is written to `dst`,
/// or `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) when the frame is dropped
/// or the history buffer lacks `next`.
pub fn render_ivtc<B: IvtcBackend>(
    filter: &mut IvtcFilter,
    dst: &mut IvtcPicture,
    _pic: Option<&IvtcPicture>,
    backend: &mut B,
) -> VlcResult<()> {
    match render_ivtc_frame(filter, dst, backend)? {
        IvtcRenderOutcome::Output => Ok(()),
        IvtcRenderOutcome::Dropped => Err(VlcError::Generic(
            "IVTC dropped frame as part of 3:2 pulldown".into(),
        )),
    }
}

/// Clears the inverse telecine subsystem state (`IVTCClearState`).
pub fn ivtc_clear_state(filter: &mut IvtcFilter) {
    filter.ivtc.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic test backend for reconstruction and logging assertions.
    #[derive(Default)]
    struct ScriptedBackend {
        logs: Vec<String>,
    }

    impl ScriptedBackend {
        fn new() -> Self {
            Self::default()
        }
    }

    impl IvtcBackend for ScriptedBackend {
        fn calculate_interlace_score(&self, _pic_top: &IvtcPicture, _pic_bot: &IvtcPicture) -> i32 {
            // Note: ScriptedBackend reads via deterministic hash of dates when queue unused.
            0
        }

        fn estimate_num_blocks_with_motion(
            &self,
            _prev: &IvtcPicture,
            _curr: &IvtcPicture,
        ) -> (i32, i32, i32) {
            (10, 10, 10)
        }

        fn compose_frame(
            &self,
            dst: &mut IvtcPicture,
            inpic_top: &IvtcPicture,
            inpic_bot: &IvtcPicture,
            _output_chroma: ComposeChroma,
            _swapped_uv_conversion: bool,
        ) {
            dst.date = inpic_top.date;
            dst.b_top_field_first = inpic_top.b_top_field_first;
            dst.i_nb_fields = inpic_bot.i_nb_fields;
        }

        fn log_debug(&mut self, msg: &str) {
            self.logs.push(msg.to_owned());
        }
    }

    fn make_frame(pts_ms: i64, tff: bool, nb_fields: i32) -> IvtcPicture {
        IvtcPicture::new(Vec::new(), vlc_tick_from_ms(pts_ms), tff, nb_fields)
    }

    #[test]
    fn vektor_bitmask_locks_on_tff_cadence() {
        let mut ivtc = IvtcSys::new();
        let next_tff = make_frame(100, true, 2);

        // Simulate TFF hard telecine field repeat sequence:
        // Transition 1: top repeat (EAB)
        ivtc_frame_init(&mut ivtc);
        ivtc.pi_top_rep[IVTC_LATEST] = true;
        ivtc.pi_bot_rep[IVTC_LATEST] = false;
        ivtc_cadence_detect_algo_vektor(&mut ivtc, &next_tff);
        assert!(!ivtc.pb_v_reliable[IVTC_LATEST]);

        // Transition 2: old_top_rep=true, bot_rep=false -> TFF ABC (pos 1)
        ivtc_frame_init(&mut ivtc);
        ivtc.pi_top_rep[IVTC_LATEST] = false;
        ivtc.pi_bot_rep[IVTC_LATEST] = false;
        ivtc_cadence_detect_algo_vektor(&mut ivtc, &next_tff);

        // Transition 3: bot_rep=true -> TFF BCD (pos 2)
        ivtc_frame_init(&mut ivtc);
        ivtc.pi_top_rep[IVTC_LATEST] = false;
        ivtc.pi_bot_rep[IVTC_LATEST] = true;
        ivtc_cadence_detect_algo_vektor(&mut ivtc, &next_tff);

        assert!(ivtc.pb_v_reliable[IVTC_LATEST]);
        assert_eq!(ivtc.pi_v_cadence_pos[IVTC_LATEST], IvtcCadencePos::TffBcd);
    }

    #[test]
    fn soft_telecine_detects_3_2_flags_and_mangles_pts() {
        let mut filter = IvtcFilter::new();
        let mut backend = DefaultIvtcBackend::new();
        let mut dst = IvtcPicture::default();

        // 30fps-ish base frames (1000ms, 1033ms, 1066ms, 1100ms) with nb_fields = 2, 3, 2, 3
        filter.push_input(make_frame(1000, true, 2));
        assert_eq!(
            render_ivtc_frame(&mut filter, &mut dst, &mut backend).unwrap(),
            IvtcRenderOutcome::Output
        );

        filter.push_input(make_frame(1033, false, 3));
        assert_eq!(
            render_ivtc_frame(&mut filter, &mut dst, &mut backend).unwrap(),
            IvtcRenderOutcome::Output
        );

        // Third frame completes [prev=2, curr=3, next=2] -> enters soft telecine
        filter.push_input(make_frame(1066, false, 2));
        let out = render_ivtc_frame(&mut filter, &mut dst, &mut backend).unwrap();
        assert_eq!(out, IvtcRenderOutcome::Output);
        assert_eq!(filter.ivtc.i_mode, IvtcMode::TelecinedNtscSoft);

        // curr has i_nb_fields == 3 (1033ms), next is 1066ms -> bumped forward by (33ms / 3) / 2 = 5.5ms
        let expected_pts =
            vlc_tick_from_ms(1033) + ((vlc_tick_from_ms(1066) - vlc_tick_from_ms(1033)) / 3) / 2;
        assert_eq!(dst.date, expected_pts);

        // Exiting soft telecine: [prev=3, curr=2, next=2] handles curr as last soft TC frame
        filter.push_input(make_frame(1100, true, 2));
        let out2 = render_ivtc_frame(&mut filter, &mut dst, &mut backend).unwrap();
        assert_eq!(out2, IvtcRenderOutcome::Output);
        assert_eq!(filter.ivtc.i_mode, IvtcMode::TelecinedNtscSoft);
        assert_eq!(dst.date, vlc_tick_from_ms(1066));

        // Next [prev=2, curr=2, next=2] exits soft telecine back to Detecting
        filter.push_input(make_frame(1133, true, 2));
        let _ = render_ivtc_frame(&mut filter, &mut dst, &mut backend).unwrap();
        assert_eq!(filter.ivtc.i_mode, IvtcMode::Detecting);
    }

    #[test]
    fn hard_telecine_reconstruction_drops_dea_and_mangles_pts() {
        let mut ivtc = IvtcSys::new();
        let mut backend = ScriptedBackend::new();
        let mut dst = IvtcPicture::default();

        // Force locked-on TFF hard telecine at cadence_pos = 2 (CDE -> CopyN),
        // next will be 3 (DEA -> DropFrame), then 4 (EAB -> ComposeTnBc), 0, 1.
        ivtc.i_mode = IvtcMode::TelecinedNtscHard;
        ivtc.b_sequence_valid = true;
        ivtc.i_tfd = IvtcTfd::Tff;
        ivtc.i_cadence_pos = 2;

        let curr = make_frame(1000, true, 2);
        let next = make_frame(1040, true, 2);

        // pos=2: CopyN, timestamp delta = 3 -> 1000 + 40 * 3 / 4 = 1030ms
        assert!(ivtc_output_or_drop_frame(&mut ivtc, &curr, &next, &mut dst, &mut backend));
        assert_eq!(dst.date, vlc_tick_from_ms(1030));
        assert_eq!(ivtc.i_cadence_pos, 3);

        // pos=3: DropFrame
        assert!(!ivtc_output_or_drop_frame(&mut ivtc, &curr, &next, &mut dst, &mut backend));
        assert_eq!(ivtc.i_cadence_pos, 4);

        // pos=4: ComposeTnBc, timestamp delta = 0 -> 1000ms
        assert!(ivtc_output_or_drop_frame(&mut ivtc, &curr, &next, &mut dst, &mut backend));
        assert_eq!(dst.date, vlc_tick_from_ms(1000));
        assert_eq!(ivtc.i_cadence_pos, 0);
    }

    #[test]
    fn cadence_break_rejects_high_interlace_score_and_clear_resets() {
        let mut filter = IvtcFilter::new();
        let mut backend = DefaultIvtcBackend::new();
        let mut dst = IvtcPicture::default();

        // Empty history -> VLC_EGENERIC
        assert!(render_ivtc(&mut filter, &mut dst, None, &mut backend).is_err());

        // Set up hard telecine with low running average (100) and a sudden spike (2500)
        filter.ivtc.i_mode = IvtcMode::TelecinedNtscHard;
        filter.ivtc.b_sequence_valid = true;
        filter.ivtc.i_tfd = IvtcTfd::Bff;
        filter.ivtc.i_cadence_pos = 1; // CopyN -> uses TnBn score
        filter.ivtc.pi_final_scores = [100, 100, 100];
        filter.ivtc.pi_scores[IvtcFieldPair::TnBn.as_index()] = 2500;
        filter.ivtc.pi_scores[IvtcFieldPair::TcBn.as_index()] = 50;

        let curr = make_frame(2000, false, 2);
        let next = make_frame(2040, false, 2);
        let kept = ivtc_output_or_drop_frame(
            &mut filter.ivtc,
            &curr,
            &next,
            &mut dst,
            &mut backend,
        );
        assert!(kept);
        // Cadence should have been rejected and timestamp kept at curr.date
        assert!(!filter.ivtc.b_sequence_valid);
        assert_eq!(filter.ivtc.pi_v_raw[IVTC_LATEST], VEKTOR_CADENCE_POS_ALL);
        assert_eq!(dst.date, vlc_tick_from_ms(2000));

        ivtc_clear_state(&mut filter);
        assert_eq!(filter.ivtc, IvtcSys::new());
    }

    #[test]
    fn default_backend_compose_and_interlace_score_on_planes() {
        let mut top_plane = IvtcPlane::new(4, 8, 4, 8);
        let mut bot_plane = IvtcPlane::new(4, 8, 4, 8);
        // Progressive frame in top_plane (constant 100), interlaced difference in bot_plane (200)
        top_plane.pixels.fill(100);
        bot_plane.pixels.fill(200);

        let pic_top = IvtcPicture::new(vec![top_plane], vlc_tick_from_ms(10), true, 2);
        let pic_bot = IvtcPicture::new(vec![bot_plane], vlc_tick_from_ms(43), true, 2);

        let backend = DefaultIvtcBackend::new();
        assert_eq!(backend.calculate_interlace_score(&pic_top, &pic_top), 0);
        assert!(backend.calculate_interlace_score(&pic_top, &pic_bot) > 0);

        let mut out = IvtcPicture::new(vec![IvtcPlane::new(4, 8, 4, 8)], 0, true, 2);
        backend.compose_frame(&mut out, &pic_top, &pic_bot, ComposeChroma::AltLine, false);
        assert_eq!(out.planes[0].line_slice(0).unwrap(), &[100; 8]);
        assert_eq!(out.planes[0].line_slice(1).unwrap(), &[200; 8]);
        assert_eq!(out.planes[0].line_slice(2).unwrap(), &[100; 8]);
        assert_eq!(out.planes[0].line_slice(3).unwrap(), &[200; 8]);
    }
}
