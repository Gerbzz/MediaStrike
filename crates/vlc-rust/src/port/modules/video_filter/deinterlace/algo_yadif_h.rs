//! Pure-Rust port of `videolan/vlc` header `modules/video_filter/deinterlace/algo_yadif.h`
//! (Wrapper interface and adapter contract for FFmpeg's Yadif deinterlacing algorithm).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_filter/deinterlace/algo_yadif.h`
//! - Copyright (C) 2000-2011 the VideoLAN team
//! - Authors:
//!   - Laurent Aimar <fenrir@videolan.org>
//!   - Juha Jeronen <juha.jeronen@jyu.fi> (soft field repeat support)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;

use crate::prelude::*;

/// Upstream header include guard macro (`VLC_DEINTERLACE_ALGO_YADIF_H`).
pub const VLC_DEINTERLACE_ALGO_YADIF_H: i32 = 1;

/// Standard VLC C-compatible status code indicating success (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC C-compatible status code indicating a generic error or dropped
/// frame (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Number of frame slots required in the Yadif temporal history buffer (`prev`, `cur`, `next`).
pub const YADIF_HISTORY_SIZE: usize = 3;

/// Keep top field (`i_field = 0`).
pub const YADIF_FIELD_TOP: i32 = 0;

/// Keep bottom field (`i_field = 1`).
pub const YADIF_FIELD_BOTTOM: i32 = 1;

/// First temporal field (`i_order = 0`).
pub const YADIF_ORDER_FIRST: i32 = 0;

/// Second temporal field (`i_order = 1`).
pub const YADIF_ORDER_SECOND: i32 = 1;

/// Repeated first temporal field for soft field repeat (`i_order = 2`, `repeat_pict`).
pub const YADIF_ORDER_REPEAT_FIRST: i32 = 2;

/// Special Yadif parity value indicating that temporal/spatial filtering should
/// be bypassed in favor of direct line copy (used during soft field repeat).
pub const YADIF_PARITY_BYPASS: i32 = 2;

/// Temporal field selection order (`i_order` parameter to [`RenderYadif`]).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum YadifOrder {
    /// First field (`i_order = 0`).
    #[default]
    First = YADIF_ORDER_FIRST,
    /// Second field (`i_order = 1`).
    Second = YADIF_ORDER_SECOND,
    /// Repeated first field (`i_order = 2`, soft field repeat / `repeat_pict`).
    RepeatFirst = YADIF_ORDER_REPEAT_FIRST,
}

impl YadifOrder {
    /// Converts the field order into its upstream C `int` representation.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for YadifOrder {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            YADIF_ORDER_FIRST => Ok(Self::First),
            YADIF_ORDER_SECOND => Ok(Self::Second),
            YADIF_ORDER_REPEAT_FIRST => Ok(Self::RepeatFirst),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid Yadif i_order {value}; expected 0..=2"
            ))),
        }
    }
}

/// Which field is preserved verbatim (`i_field` parameter to [`RenderYadif`]).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum YadifField {
    /// Keep even/top scanlines (`y % 2 == 0`), interpolate odd/bottom lines.
    #[default]
    Top = YADIF_FIELD_TOP,
    /// Keep odd/bottom scanlines (`y % 2 == 1`), interpolate even/top lines.
    Bottom = YADIF_FIELD_BOTTOM,
}

impl YadifField {
    /// Converts the kept field into its upstream C `int` representation.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the opposite field for alternating calls in framerate-doubling mode.
    pub const fn opposite(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }
}

impl TryFrom<i32> for YadifField {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            YADIF_FIELD_TOP => Ok(Self::Top),
            YADIF_FIELD_BOTTOM => Ok(Self::Bottom),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid Yadif i_field {value}; expected 0 or 1"
            ))),
        }
    }
}

/// Computed Yadif parity state controlling `prev2`/`next2` reference selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum YadifParity {
    /// Second field (`parity = 0`: `prev2 = cur`, `next2 = next`).
    SecondField = 0,
    /// First field (`parity = 1`: `prev2 = prev`, `next2 = cur`).
    FirstField = 1,
    /// Soft field repeat bypass (`parity = 2`: `prev == cur` and `next == cur`).
    Bypass = YADIF_PARITY_BYPASS,
}

impl YadifParity {
    /// Converts the parity into the C `int` argument passed to `yadif_filter_line`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Spatial check mode passed to the Yadif line filter.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum YadifSpatialMode {
    /// Full spatial + temporal clamp check (`y >= 2 && y < visible_lines - 2`).
    Normal = 0,
    /// Skip `2 * mrefs` / `2 * prefs` spatial check near top/bottom borders.
    SkipBorderCheck = 2,
}

/// Operating mode described in `algo_yadif.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum YadifOperatingMode {
    /// Single-rate deinterlacing (`i_order = 0`, constant `i_field`).
    Interpolating(YadifField),
    /// Double-rate / soft-field-repeat deinterlacing (`i_order = 0..i_nb_fields`).
    FramerateDoubling,
}

/// One scheduled `(i_order, i_field)` invocation for a source frame.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct YadifFieldInvocation {
    pub order: YadifOrder,
    pub field: YadifField,
}

/// Computes the field invocation schedule required by `algo_yadif.h` for `src`.
///
/// - In interpolating mode, one output frame is requested (`i_order = 0`, constant `i_field`).
/// - In framerate-doubling mode, `src.i_nb_fields` (clamped to `1..=3`) output frames are
///   requested with increasing `i_order` (`0`, `1`, `2`) and alternating `i_field` starting
///   from top (`Top`) when `src.b_top_field_first` is `true`, or bottom (`Bottom`) otherwise.
pub fn yadif_field_schedule(
    src: &picture_t,
    mode: YadifOperatingMode,
) -> Vec<YadifFieldInvocation> {
    match mode {
        YadifOperatingMode::Interpolating(field) => {
            vec![YadifFieldInvocation {
                order: YadifOrder::First,
                field,
            }]
        }
        YadifOperatingMode::FramerateDoubling => {
            let nb_fields = src.i_nb_fields.clamp(1, 3) as usize;
            let start_field = if src.b_top_field_first {
                YadifField::Top
            } else {
                YadifField::Bottom
            };
            let orders = [
                YadifOrder::First,
                YadifOrder::Second,
                YadifOrder::RepeatFirst,
            ];
            let mut schedule = Vec::with_capacity(nb_fields);
            let mut field = start_field;
            for &order in orders.iter().take(nb_fields) {
                schedule.push(YadifFieldInvocation { order, field });
                field = field.opposite();
            }
            schedule
        }
    }
}

/// Computes Yadif parity from `(order, nb_fields)`, accounting for soft field repeat.
///
/// When `nb_fields > 2`, uses `(i_order + 1) % 3`, producing `1` for `First`,
/// `2` (`Bypass`) for `Second`, and `0` for `RepeatFirst`.
/// Otherwise uses `(i_order + 1) % 2`.
pub const fn yadif_compute_parity(order: YadifOrder, nb_fields: i32) -> YadifParity {
    let raw = order.as_i32();
    let p = if nb_fields > 2 {
        (raw + 1) % 3
    } else {
        (raw + 1) % 2
    };
    match p {
        0 => YadifParity::SecondField,
        1 => YadifParity::FirstField,
        _ => YadifParity::Bypass,
    }
}

/// Planar image buffer descriptor (`plane_t` mirror for `picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct plane_t {
    pub p_pixels: Vec<u8>,
    pub i_lines: i32,
    pub i_pitch: i32,
    pub i_pixel_pitch: i32,
    pub i_visible_lines: i32,
    pub i_visible_pitch: i32,
}

impl plane_t {
    /// Creates a zero-initialized tightly-packed plane buffer.
    pub fn new(visible_width_px: usize, visible_lines: usize, pixel_pitch: usize) -> Self {
        let pitch = visible_width_px.saturating_mul(pixel_pitch);
        let len = pitch.saturating_mul(visible_lines);
        Self {
            p_pixels: vec![0u8; len],
            i_lines: visible_lines as i32,
            i_pitch: pitch as i32,
            i_pixel_pitch: pixel_pitch as i32,
            i_visible_lines: visible_lines as i32,
            i_visible_pitch: pitch as i32,
        }
    }

    /// Creates a plane with explicit stride (`i_pitch >= i_visible_pitch`).
    pub fn with_pitch(
        visible_width_px: usize,
        visible_lines: usize,
        pixel_pitch: usize,
        pitch_bytes: usize,
    ) -> Self {
        let visible_pitch = visible_width_px.saturating_mul(pixel_pitch);
        let actual_pitch = pitch_bytes.max(visible_pitch);
        let len = actual_pitch.saturating_mul(visible_lines);
        Self {
            p_pixels: vec![0u8; len],
            i_lines: visible_lines as i32,
            i_pitch: actual_pitch as i32,
            i_pixel_pitch: pixel_pitch as i32,
            i_visible_lines: visible_lines as i32,
            i_visible_pitch: visible_pitch as i32,
        }
    }
}

/// Video picture (`struct picture_t` forward-declared in `algo_yadif.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct picture_t {
    pub p: Vec<plane_t>,
    pub i_planes: usize,
    pub i_nb_fields: i32,
    pub b_top_field_first: bool,
    pub date: VlcTick,
}

impl Default for picture_t {
    fn default() -> Self {
        Self {
            p: Vec::new(),
            i_planes: 0,
            i_nb_fields: 2,
            b_top_field_first: true,
            date: VLC_TICK_INVALID,
        }
    }
}

impl picture_t {
    /// Creates a picture from a vector of planes with default 2-field TFF metadata.
    pub fn new(planes: Vec<plane_t>) -> Self {
        let i_planes = planes.len();
        Self {
            p: planes,
            i_planes,
            i_nb_fields: 2,
            b_top_field_first: true,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Deinterlacer temporal history state (`deinterlace_context_t` slice used by Yadif).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct deinterlace_context_t {
    /// Three-frame sliding window: `[prev, cur, next]`.
    pub pp_history: [Option<picture_t>; YADIF_HISTORY_SIZE],
    /// Output frame offset relative to the latest input frame (`0` on 1st frame, `1` thereafter).
    pub i_frame_offset: i32,
}

impl deinterlace_context_t {
    /// Pushes a newly arrived input frame into `pp_history[2]`, shifting older frames left.
    pub fn push_frame(&mut self, pic: picture_t) {
        self.pp_history[0] = self.pp_history[1].take();
        self.pp_history[1] = self.pp_history[2].take();
        self.pp_history[2] = Some(pic);
    }

    /// Clears the history buffer and resets `i_frame_offset` to `0`.
    pub fn reset(&mut self) {
        self.pp_history = [None, None, None];
        self.i_frame_offset = 0;
    }

    /// Returns `(prev, cur, next)` references.
    pub fn window(&self) -> (Option<&picture_t>, Option<&picture_t>, Option<&picture_t>) {
        (
            self.pp_history[0].as_ref(),
            self.pp_history[1].as_ref(),
            self.pp_history[2].as_ref(),
        )
    }
}

/// Filter private state (`filter_sys_t`) attached to [`filter_t`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct filter_sys_t {
    pub context: deinterlace_context_t,
    /// Bytes per pixel component (`1` for 8-bit planar, `2` for 16-bit planar).
    pub chroma_pixel_size: usize,
}

impl Default for filter_sys_t {
    fn default() -> Self {
        Self {
            context: deinterlace_context_t::default(),
            chroma_pixel_size: 1,
        }
    }
}

/// Video filter instance (`struct filter_t` forward-declared in `algo_yadif.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct filter_t {
    pub p_sys: filter_sys_t,
}

impl filter_t {
    /// Creates a new filter instance configured for 8-bit planar formats.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new filter instance with explicit component byte width (`1` or `2`).
    pub fn with_pixel_size(chroma_pixel_size: usize) -> Self {
        Self {
            p_sys: filter_sys_t {
                context: deinterlace_context_t::default(),
                chroma_pixel_size,
            },
        }
    }
}

/// Trait representing the upstream `algo_yadif.h` rendering contract.
pub trait YadifRenderer {
    /// Renders one deinterlaced output field/frame into `dst`.
    fn render_yadif(
        &mut self,
        dst: &mut picture_t,
        src: Option<&picture_t>,
        order: YadifOrder,
        field: YadifField,
    ) -> VlcResult<()>;

    /// Renders a single-rate deinterlaced frame (`order = First, field = Top`).
    fn render_yadif_single(
        &mut self,
        dst: &mut picture_t,
        src: Option<&picture_t>,
    ) -> VlcResult<()> {
        self.render_yadif(dst, src, YadifOrder::First, YadifField::Top)
    }
}

impl YadifRenderer for filter_t {
    fn render_yadif(
        &mut self,
        dst: &mut picture_t,
        src: Option<&picture_t>,
        order: YadifOrder,
        field: YadifField,
    ) -> VlcResult<()> {
        render_yadif(self, dst, src, order, field)
    }
}

impl fmt::Display for YadifOrder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::First => write!(f, "first(0)"),
            Self::Second => write!(f, "second(1)"),
            Self::RepeatFirst => write!(f, "repeat_first(2)"),
        }
    }
}

impl fmt::Display for YadifField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Top => write!(f, "top(0)"),
            Self::Bottom => write!(f, "bottom(1)"),
        }
    }
}

#[inline]
const fn max3(a: i32, b: i32, c: i32) -> i32 {
    let ab = if a > b { a } else { b };
    if ab > c { ab } else { c }
}

#[inline]
const fn min3(a: i32, b: i32, c: i32) -> i32 {
    let ab = if a < b { a } else { b };
    if ab < c { ab } else { c }
}

#[inline]
fn sample_8bit(plane: &[u8], y: usize, x: isize, width: usize, pitch: usize) -> i32 {
    if width == 0 {
        return 0;
    }
    let cx = x.clamp(0, (width - 1) as isize) as usize;
    let idx = y * pitch + cx;
    plane.get(idx).copied().unwrap_or(0) as i32
}

#[inline]
fn sample_16bit(plane: &[u8], y: usize, x: isize, width: usize, pitch: usize) -> i32 {
    if width == 0 {
        return 0;
    }
    let cx = x.clamp(0, (width - 1) as isize) as usize;
    let byte_idx = y * pitch + cx * 2;
    if byte_idx + 1 < plane.len() {
        u16::from_ne_bytes([plane[byte_idx], plane[byte_idx + 1]]) as i32
    } else {
        0
    }
}

#[inline]
fn yadif_filter_pixel<F>(
    sample: F,
    prev: &[u8],
    cur: &[u8],
    next: &[u8],
    prev2: &[u8],
    next2: &[u8],
    y: usize,
    y_mref: usize,
    y_pref: usize,
    y_mref2: usize,
    y_pref2: usize,
    x: isize,
    width: usize,
    pitch: usize,
    mode: YadifSpatialMode,
) -> i32
where
    F: Fn(&[u8], usize, isize, usize, usize) -> i32,
{
    let c = sample(cur, y_mref, x, width, pitch);
    let d = (sample(prev2, y, x, width, pitch) + sample(next2, y, x, width, pitch)) >> 1;
    let e = sample(cur, y_pref, x, width, pitch);

    let temporal_diff0 =
        (sample(prev2, y, x, width, pitch) - sample(next2, y, x, width, pitch)).abs();
    let temporal_diff1 = ((sample(prev, y_mref, x, width, pitch) - c).abs()
        + (sample(prev, y_pref, x, width, pitch) - e).abs())
        >> 1;
    let temporal_diff2 = ((sample(next, y_mref, x, width, pitch) - c).abs()
        + (sample(next, y_pref, x, width, pitch) - e).abs())
        >> 1;
    let mut diff = max3(temporal_diff0 >> 1, temporal_diff1, temporal_diff2);

    let mut spatial_pred = (c + e) >> 1;
    let mut spatial_score = (sample(cur, y_mref, x - 1, width, pitch)
        - sample(cur, y_pref, x - 1, width, pitch))
    .abs()
        + (c - e).abs()
        + (sample(cur, y_mref, x + 1, width, pitch)
            - sample(cur, y_pref, x + 1, width, pitch))
        .abs()
        - 1;

    // Preserve exact FFmpeg CHECK(-1) { CHECK(-2) } and CHECK(1) { CHECK(2) } nesting.
    for dir in [-1isize, 1isize] {
        let j1 = dir;
        let score1 = (sample(cur, y_mref, x - 1 + j1, width, pitch)
            - sample(cur, y_pref, x - 1 - j1, width, pitch))
        .abs()
            + (sample(cur, y_mref, x + j1, width, pitch)
                - sample(cur, y_pref, x - j1, width, pitch))
            .abs()
            + (sample(cur, y_mref, x + 1 + j1, width, pitch)
                - sample(cur, y_pref, x + 1 - j1, width, pitch))
            .abs();
        if score1 < spatial_score {
            spatial_score = score1;
            spatial_pred = (sample(cur, y_mref, x + j1, width, pitch)
                + sample(cur, y_pref, x - j1, width, pitch))
                >> 1;

            let j2 = dir * 2;
            let score2 = (sample(cur, y_mref, x - 1 + j2, width, pitch)
                - sample(cur, y_pref, x - 1 - j2, width, pitch))
            .abs()
                + (sample(cur, y_mref, x + j2, width, pitch)
                    - sample(cur, y_pref, x - j2, width, pitch))
                .abs()
                + (sample(cur, y_mref, x + 1 + j2, width, pitch)
                    - sample(cur, y_pref, x + 1 - j2, width, pitch))
                .abs();
            if score2 < spatial_score {
                spatial_score = score2;
                spatial_pred = (sample(cur, y_mref, x + j2, width, pitch)
                    + sample(cur, y_pref, x - j2, width, pitch))
                    >> 1;
            }
        }
    }

    if matches!(mode, YadifSpatialMode::Normal) {
        let b = (sample(prev2, y_mref2, x, width, pitch)
            + sample(next2, y_mref2, x, width, pitch))
            >> 1;
        let f = (sample(prev2, y_pref2, x, width, pitch)
            + sample(next2, y_pref2, x, width, pitch))
            >> 1;
        let max_bound = max3(d - e, d - c, (b - c).min(f - e));
        let min_bound = min3(d - e, d - c, (b - c).max(f - e));
        diff = max3(diff, min_bound, -max_bound);
    }

    if spatial_pred > d + diff {
        spatial_pred = d + diff;
    } else if spatial_pred < d - diff {
        spatial_pred = d - diff;
    }
    spatial_pred
}

/// Safe pure-Rust Yadif line filter for 8-bit and 16-bit planar scanlines.
fn filter_yadif_line(
    dst: &mut [u8],
    prev: &[u8],
    cur: &[u8],
    next: &[u8],
    y: usize,
    visible_lines: usize,
    width: usize,
    dst_pitch: usize,
    src_pitch: usize,
    parity: YadifParity,
    mode: YadifSpatialMode,
    is_16bit: bool,
) {
    let (prev2, next2) = match parity {
        YadifParity::FirstField => (prev, cur),
        YadifParity::SecondField | YadifParity::Bypass => (cur, next),
    };

    let y_pref = if y + 2 < visible_lines {
        y + 1
    } else {
        y.saturating_sub(1)
    };
    let y_mref = if y > 1 { y - 1 } else { y + 1 };
    let y_mref2 = y.saturating_sub(2);
    let y_pref2 = (y + 2).min(visible_lines.saturating_sub(1));

    for x in 0..width {
        if is_16bit {
            let val = yadif_filter_pixel(
                sample_16bit,
                prev,
                cur,
                next,
                prev2,
                next2,
                y,
                y_mref,
                y_pref,
                y_mref2,
                y_pref2,
                x as isize,
                width,
                src_pitch,
                mode,
            )
            .clamp(0, u16::MAX as i32) as u16;
            let dst_off = y * dst_pitch + x * 2;
            if dst_off + 1 < dst.len() {
                let bytes = val.to_ne_bytes();
                dst[dst_off] = bytes[0];
                dst[dst_off + 1] = bytes[1];
            }
        } else {
            let val = yadif_filter_pixel(
                sample_8bit,
                prev,
                cur,
                next,
                prev2,
                next2,
                y,
                y_mref,
                y_pref,
                y_mref2,
                y_pref2,
                x as isize,
                width,
                src_pitch,
                mode,
            )
            .clamp(0, u8::MAX as i32) as u8;
            let dst_off = y * dst_pitch + x;
            if dst_off < dst.len() {
                dst[dst_off] = val;
            }
        }
    }
}

/// First-frame spatial fallback (`RenderX` placeholder behavior documented in `algo_yadif.h`).
fn render_x_spatial_fallback(dst: &mut picture_t, src: &picture_t, is_16bit: bool) -> VlcResult<()> {
    if dst.p.len() < dst.i_planes || src.p.len() < dst.i_planes {
        return Err(VlcError::InvalidArg(
            "destination/source plane count mismatch in RenderX fallback".to_string(),
        ));
    }
    for n in 0..dst.i_planes {
        let srcp = &src.p[n];
        let dstp = &mut dst.p[n];
        let vis_lines = dstp.i_visible_lines.max(0) as usize;
        let dst_pitch = dstp.i_pitch.max(0) as usize;
        let src_pitch = srcp.i_pitch.max(0) as usize;
        let vis_pitch = dstp.i_visible_pitch.max(0) as usize;
        let pixel_pitch = dstp.i_pixel_pitch.max(1) as usize;
        let width = vis_pitch / pixel_pitch;

        for y in 0..vis_lines {
            let dst_off = y * dst_pitch;
            if y % 2 == 0 || y == 0 || y + 1 >= vis_lines {
                let src_off = y * src_pitch;
                let copy_len = vis_pitch
                    .min(dstp.p_pixels.len().saturating_sub(dst_off))
                    .min(srcp.p_pixels.len().saturating_sub(src_off));
                if copy_len > 0 {
                    dstp.p_pixels[dst_off..dst_off + copy_len]
                        .copy_from_slice(&srcp.p_pixels[src_off..src_off + copy_len]);
                }
            } else {
                for x in 0..width {
                    if is_16bit {
                        let a = sample_16bit(&srcp.p_pixels, y - 1, x as isize, width, src_pitch);
                        let b = sample_16bit(&srcp.p_pixels, y + 1, x as isize, width, src_pitch);
                        let avg = ((a + b) >> 1).clamp(0, u16::MAX as i32) as u16;
                        let off = dst_off + x * 2;
                        if off + 1 < dstp.p_pixels.len() {
                            let bytes = avg.to_ne_bytes();
                            dstp.p_pixels[off] = bytes[0];
                            dstp.p_pixels[off + 1] = bytes[1];
                        }
                    } else {
                        let a = sample_8bit(&srcp.p_pixels, y - 1, x as isize, width, src_pitch);
                        let b = sample_8bit(&srcp.p_pixels, y + 1, x as isize, width, src_pitch);
                        let avg = ((a + b) >> 1).clamp(0, u8::MAX as i32) as u8;
                        let off = dst_off + x;
                        if off < dstp.p_pixels.len() {
                            dstp.p_pixels[off] = avg;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Idiomatic Rust wrapper for [`RenderYadif`].
pub fn render_yadif(
    p_filter: &mut filter_t,
    p_dst: &mut picture_t,
    _p_src: Option<&picture_t>,
    order: YadifOrder,
    field: YadifField,
) -> VlcResult<()> {
    let is_16bit = p_filter.p_sys.chroma_pixel_size == 2;
    let nb_fields = p_filter
        .p_sys
        .context
        .pp_history[1]
        .as_ref()
        .map_or(2, |cur| cur.i_nb_fields);
    let yadif_parity = yadif_compute_parity(order, nb_fields);

    let (has_prev, has_cur, has_next) = {
        let (p, c, n) = p_filter.p_sys.context.window();
        (p.is_some(), c.is_some(), n.is_some())
    };

    if has_prev && has_cur && has_next {
        let prev = p_filter.p_sys.context.pp_history[0]
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing prev frame".to_string()))?;
        let cur = p_filter.p_sys.context.pp_history[1]
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing cur frame".to_string()))?;
        let next = p_filter.p_sys.context.pp_history[2]
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing next frame".to_string()))?;

        if p_dst.p.len() < p_dst.i_planes
            || prev.p.len() < p_dst.i_planes
            || cur.p.len() < p_dst.i_planes
            || next.p.len() < p_dst.i_planes
        {
            return Err(VlcError::InvalidArg(
                "plane count mismatch across Yadif history and destination".to_string(),
            ));
        }

        let field_mod = field.as_i32() as usize;

        for n in 0..p_dst.i_planes {
            let prevp = &prev.p[n];
            let curp = &cur.p[n];
            let nextp = &next.p[n];
            let dstp = &mut p_dst.p[n];

            if prevp.i_pitch != curp.i_pitch || curp.i_pitch != nextp.i_pitch {
                return Err(VlcError::InvalidArg(format!(
                    "mismatched plane {n} pitches: prev={}, cur={}, next={}",
                    prevp.i_pitch, curp.i_pitch, nextp.i_pitch
                )));
            }

            let vis_lines = dstp.i_visible_lines.max(0) as usize;
            let dst_pitch = dstp.i_pitch.max(0) as usize;
            let cur_pitch = curp.i_pitch.max(0) as usize;
            let vis_pitch = dstp.i_visible_pitch.max(0) as usize;
            let pixel_pitch = dstp.i_pixel_pitch.max(1) as usize;
            let width = vis_pitch / pixel_pitch;

            if vis_lines <= 2 {
                for y in 0..vis_lines {
                    let dst_off = y * dst_pitch;
                    let cur_off = y * cur_pitch;
                    let copy_len = vis_pitch
                        .min(dstp.p_pixels.len().saturating_sub(dst_off))
                        .min(curp.p_pixels.len().saturating_sub(cur_off));
                    if copy_len > 0 {
                        dstp.p_pixels[dst_off..dst_off + copy_len]
                            .copy_from_slice(&curp.p_pixels[cur_off..cur_off + copy_len]);
                    }
                }
                continue;
            }

            for y in 1..(vis_lines - 1) {
                if (y % 2) == field_mod || yadif_parity == YadifParity::Bypass {
                    let dst_off = y * dst_pitch;
                    let cur_off = y * cur_pitch;
                    let copy_len = vis_pitch
                        .min(dstp.p_pixels.len().saturating_sub(dst_off))
                        .min(curp.p_pixels.len().saturating_sub(cur_off));
                    if copy_len > 0 {
                        dstp.p_pixels[dst_off..dst_off + copy_len]
                            .copy_from_slice(&curp.p_pixels[cur_off..cur_off + copy_len]);
                    }
                } else {
                    let mode = if y >= 2 && y < vis_lines - 2 {
                        YadifSpatialMode::Normal
                    } else {
                        YadifSpatialMode::SkipBorderCheck
                    };
                    filter_yadif_line(
                        &mut dstp.p_pixels,
                        &prevp.p_pixels,
                        &curp.p_pixels,
                        &nextp.p_pixels,
                        y,
                        vis_lines,
                        width,
                        dst_pitch,
                        cur_pitch,
                        yadif_parity,
                        mode,
                        is_16bit,
                    );
                }

                // Duplicate first and last lines, matching upstream algo_yadif.c.
                if y == 1 {
                    let row1_end = (dst_pitch * 2).min(dstp.p_pixels.len());
                    if row1_end > dst_pitch {
                        let copy_len = dst_pitch.min(row1_end - dst_pitch);
                        let (row0, row1) = dstp.p_pixels.split_at_mut(dst_pitch);
                        row0[..copy_len].copy_from_slice(&row1[..copy_len]);
                    }
                } else if y == vis_lines - 2 {
                    let src_start = y * dst_pitch;
                    let dst_start = (y + 1) * dst_pitch;
                    if dst_start < dstp.p_pixels.len() {
                        let copy_len = dst_pitch.min(dstp.p_pixels.len() - dst_start);
                        let (head, tail) = dstp.p_pixels.split_at_mut(dst_start);
                        if src_start + copy_len <= head.len() {
                            tail[..copy_len].copy_from_slice(&head[src_start..src_start + copy_len]);
                        }
                    }
                }
            }
        }

        p_filter.p_sys.context.i_frame_offset = 1;
        Ok(())
    } else if !has_prev && !has_cur && has_next {
        let next = p_filter.p_sys.context.pp_history[2]
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing first frame".to_string()))?;
        render_x_spatial_fallback(p_dst, next, is_16bit)?;
        Ok(())
    } else {
        p_filter.p_sys.context.i_frame_offset = 1;
        Err(VlcError::Generic(
            "Yadif frame dropped while priming 3-frame history buffer".to_string(),
        ))
    }
}

/// Idiomatic Rust wrapper for [`RenderYadifSingle`].
pub fn render_yadif_single(
    p_filter: &mut filter_t,
    p_dst: &mut picture_t,
    p_src: Option<&picture_t>,
) -> VlcResult<()> {
    render_yadif(p_filter, p_dst, p_src, YadifOrder::First, YadifField::Top)
}

/// Yadif (Yet Another DeInterlacing Filter) from FFmpeg (`RenderYadif` in `algo_yadif.h`).
///
/// One field is copied as-is (`i_field`: `0 = top`, `1 = bottom`), and the other
/// is spatially and temporally interpolated across the 3-frame history buffer.
///
/// Returns [`VLC_SUCCESS`] (`0`) when `p_dst` was rendered (including the 1st-frame
/// `RenderX` spatial fallback), or [`VLC_EGENERIC`] (`-1`) when the frame is dropped
/// (typically the 2nd frame while priming the 3-frame history buffer, or invalid args).
pub fn RenderYadif(
    p_filter: &mut filter_t,
    p_dst: &mut picture_t,
    p_src: Option<&picture_t>,
    i_order: i32,
    i_field: i32,
) -> i32 {
    let Ok(order) = YadifOrder::try_from(i_order) else {
        return VLC_EGENERIC;
    };
    let Ok(field) = YadifField::try_from(i_field) else {
        return VLC_EGENERIC;
    };
    match render_yadif(p_filter, p_dst, p_src, order, field) {
        Ok(()) => VLC_SUCCESS,
        Err(_) => VLC_EGENERIC,
    }
}

/// Same as [`RenderYadif`] but with no temporal references (`i_order = 0`, `i_field = 0`).
pub fn RenderYadifSingle(
    p_filter: &mut filter_t,
    p_dst: &mut picture_t,
    p_src: Option<&picture_t>,
) -> i32 {
    RenderYadif(p_filter, p_dst, p_src, YADIF_ORDER_FIRST, YADIF_FIELD_TOP)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_solid_pic_8bit(w: usize, h: usize, val: u8, nb_fields: i32, tff: bool) -> picture_t {
        let mut plane = plane_t::new(w, h, 1);
        plane.p_pixels.fill(val);
        let mut pic = picture_t::new(vec![plane]);
        pic.i_nb_fields = nb_fields;
        pic.b_top_field_first = tff;
        pic.date = vlc_tick_from_ms(33);
        pic
    }

    fn make_solid_pic_16bit(w: usize, h: usize, val: u16) -> picture_t {
        let mut plane = plane_t::new(w, h, 2);
        let bytes = val.to_ne_bytes();
        for chunk in plane.p_pixels.chunks_exact_mut(2) {
            chunk.copy_from_slice(&bytes);
        }
        picture_t::new(vec![plane])
    }

    #[test]
    fn constants_parity_and_enum_conversions() {
        assert_eq!(VLC_DEINTERLACE_ALGO_YADIF_H, 1);
        assert_eq!(VLC_SUCCESS, 0);
        assert_eq!(VLC_EGENERIC, -1);
        assert_eq!(YADIF_HISTORY_SIZE, 3);

        assert_eq!(YadifOrder::try_from(0), Ok(YadifOrder::First));
        assert_eq!(YadifOrder::try_from(1), Ok(YadifOrder::Second));
        assert_eq!(YadifOrder::try_from(2), Ok(YadifOrder::RepeatFirst));
        assert!(YadifOrder::try_from(3).is_err());

        assert_eq!(YadifField::try_from(0), Ok(YadifField::Top));
        assert_eq!(YadifField::try_from(1), Ok(YadifField::Bottom));
        assert!(YadifField::try_from(-1).is_err());

        assert_eq!(
            yadif_compute_parity(YadifOrder::First, 2),
            YadifParity::FirstField
        );
        assert_eq!(
            yadif_compute_parity(YadifOrder::Second, 2),
            YadifParity::SecondField
        );
        assert_eq!(
            yadif_compute_parity(YadifOrder::First, 3),
            YadifParity::FirstField
        );
        assert_eq!(
            yadif_compute_parity(YadifOrder::Second, 3),
            YadifParity::Bypass
        );
        assert_eq!(
            yadif_compute_parity(YadifOrder::RepeatFirst, 3),
            YadifParity::SecondField
        );
    }

    #[test]
    fn field_schedule_covers_interpolating_and_soft_repeat() {
        let mut src = make_solid_pic_8bit(8, 6, 128, 3, false);

        let single = yadif_field_schedule(&src, YadifOperatingMode::Interpolating(YadifField::Bottom));
        assert_eq!(
            single,
            vec![YadifFieldInvocation {
                order: YadifOrder::First,
                field: YadifField::Bottom,
            }]
        );

        let doubled_bff_repeat = yadif_field_schedule(&src, YadifOperatingMode::FramerateDoubling);
        assert_eq!(
            doubled_bff_repeat,
            vec![
                YadifFieldInvocation {
                    order: YadifOrder::First,
                    field: YadifField::Bottom,
                },
                YadifFieldInvocation {
                    order: YadifOrder::Second,
                    field: YadifField::Top,
                },
                YadifFieldInvocation {
                    order: YadifOrder::RepeatFirst,
                    field: YadifField::Bottom,
                },
            ]
        );

        src.b_top_field_first = true;
        src.i_nb_fields = 2;
        let doubled_tff = yadif_field_schedule(&src, YadifOperatingMode::FramerateDoubling);
        assert_eq!(
            doubled_tff,
            vec![
                YadifFieldInvocation {
                    order: YadifOrder::First,
                    field: YadifField::Top,
                },
                YadifFieldInvocation {
                    order: YadifOrder::Second,
                    field: YadifField::Bottom,
                },
            ]
        );
    }

    #[test]
    fn three_frame_startup_state_machine_and_single_mode() {
        let mut filter = filter_t::new();
        let f1 = make_solid_pic_8bit(8, 6, 80, 2, true);
        let f2 = make_solid_pic_8bit(8, 6, 80, 2, true);
        let f3 = make_solid_pic_8bit(8, 6, 80, 2, true);
        let mut dst = make_solid_pic_8bit(8, 6, 0, 2, true);

        // Frame 1: RenderX fallback succeeds with frame offset 0.
        filter.p_sys.context.push_frame(f1.clone());
        assert_eq!(
            RenderYadif(&mut filter, &mut dst, Some(&f1), 0, 0),
            VLC_SUCCESS
        );
        assert_eq!(filter.p_sys.context.i_frame_offset, 0);
        assert!(dst.p[0].p_pixels.iter().all(|&px| px == 80));

        // Frame 2: dropped (VLC_EGENERIC), frame offset advances to 1.
        filter.p_sys.context.push_frame(f2.clone());
        assert_eq!(
            RenderYadif(&mut filter, &mut dst, Some(&f2), 0, 0),
            VLC_EGENERIC
        );
        assert_eq!(filter.p_sys.context.i_frame_offset, 1);

        // Frame 3: Yadif runs using [f1, f2, f3] and RenderYadifSingle succeeds.
        filter.p_sys.context.push_frame(f3.clone());
        dst.p[0].p_pixels.fill(0);
        assert_eq!(
            RenderYadifSingle(&mut filter, &mut dst, Some(&f3)),
            VLC_SUCCESS
        );
        assert_eq!(filter.p_sys.context.i_frame_offset, 1);
        assert!(dst.p[0].p_pixels.iter().all(|&px| px == 80));
    }

    #[test]
    fn bypass_soft_repeat_and_16bit_filtering() {
        // Soft field repeat bypass copies cur verbatim even on interpolated lines.
        let mut filter = filter_t::new();
        let prev = make_solid_pic_8bit(8, 6, 10, 2, true);
        let mut cur = make_solid_pic_8bit(8, 6, 50, 3, true);
        for y in 0..6 {
            let val = (y as u8) * 30 + 10;
            cur.p[0].p_pixels[y * 8..(y + 1) * 8].fill(val);
        }
        let next = make_solid_pic_8bit(8, 6, 200, 2, true);
        filter.p_sys.context.push_frame(prev);
        filter.p_sys.context.push_frame(cur.clone());
        filter.p_sys.context.push_frame(next);

        let mut dst = make_solid_pic_8bit(8, 6, 0, 3, true);
        assert_eq!(
            RenderYadif(&mut filter, &mut dst, None, YADIF_ORDER_SECOND, YADIF_FIELD_TOP),
            VLC_SUCCESS
        );
        // Line 2 is even (kept), line 3 is odd (would be interpolated except parity == Bypass).
        assert_eq!(&dst.p[0].p_pixels[16..24], &cur.p[0].p_pixels[16..24]);
        assert_eq!(&dst.p[0].p_pixels[24..32], &cur.p[0].p_pixels[24..32]);

        // 16-bit constant field preserves exact 16-bit sample values.
        let mut filter16 = filter_t::with_pixel_size(2);
        let p1 = make_solid_pic_16bit(8, 6, 4096);
        let p2 = make_solid_pic_16bit(8, 6, 4096);
        let p3 = make_solid_pic_16bit(8, 6, 4096);
        filter16.p_sys.context.push_frame(p1);
        filter16.p_sys.context.push_frame(p2);
        filter16.p_sys.context.push_frame(p3);
        let mut dst16 = make_solid_pic_16bit(8, 6, 0);
        assert_eq!(
            RenderYadif(&mut filter16, &mut dst16, None, 0, 0),
            VLC_SUCCESS
        );
        for chunk in dst16.p[0].p_pixels.chunks_exact(2) {
            assert_eq!(u16::from_ne_bytes([chunk[0], chunk[1]]), 4096);
        }
    }
}
