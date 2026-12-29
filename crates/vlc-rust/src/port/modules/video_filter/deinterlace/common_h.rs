//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/common.h`
//! (and its paired context/timing helpers from `common.c`).
//!
//! Upstream provenance:
//! - Original file: `modules/video_filter/deinterlace/common.h`
//! - Copyright (C) 2000-2017 VLC authors and VideoLAN
//! - Authors: Sam Hocevar, Steve Lhomme, Christophe Massiot, Laurent Aimar, Juha Jeronen
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Number of entries in the metadata history ring/shift buffer (`METADATA_SIZE`).
pub const METADATA_SIZE: usize = 3;

/// Number of input pictures retained in the temporal frame history buffer (`HISTORY_SIZE`).
pub const HISTORY_SIZE: usize = 3;

/// Maximum number of output pictures produced per input picture (`DEINTERLACE_DST_SIZE`).
pub const DEINTERLACE_DST_SIZE: usize = 3;

/// Sentinel frame offset indicating the algorithm computes custom output PTS (`CUSTOM_PTS`).
pub const CUSTOM_PTS: i32 = -1;

/// Returns the maximum of two ordered values (ports `FFMAX(a, b)` / `__MAX(a, b)`).
#[inline]
pub fn ffmax<T: Ord>(a: T, b: T) -> T {
    if a >= b { a } else { b }
}

/// Returns the maximum of three ordered values (ports `FFMAX3(a, b, c)`).
#[inline]
pub fn ffmax3<T: Ord>(a: T, b: T, c: T) -> T {
    ffmax(ffmax(a, b), c)
}

/// Returns the minimum of two ordered values (ports `FFMIN(a, b)` / `__MIN(a, b)`).
#[inline]
pub fn ffmin<T: Ord>(a: T, b: T) -> T {
    if a <= b { a } else { b }
}

/// Returns the minimum of three ordered values (ports `FFMIN3(a, b, c)`).
#[inline]
pub fn ffmin3<T: Ord>(a: T, b: T, c: T) -> T {
    ffmin(ffmin(a, b), c)
}

/// C-named alias for [`ffmax`].
#[inline]
pub fn FFMAX<T: Ord>(a: T, b: T) -> T {
    ffmax(a, b)
}

/// C-named alias for [`ffmax3`].
#[inline]
pub fn FFMAX3<T: Ord>(a: T, b: T, c: T) -> T {
    ffmax3(a, b, c)
}

/// C-named alias for [`ffmin`].
#[inline]
pub fn FFMIN<T: Ord>(a: T, b: T) -> T {
    ffmin(a, b)
}

/// C-named alias for [`ffmin3`].
#[inline]
pub fn FFMIN3<T: Ord>(a: T, b: T, c: T) -> T {
    ffmin3(a, b, c)
}

/// Converts a sample/frame count and sampling rate to `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub const fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        0
    } else {
        ((CLOCK_FREQ as i128 * samples as i128) / rate as i128) as VlcTick
    }
}

/// Self-contained video format descriptor (`video_format_t` subset used by deinterlacing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc::default(),
            i_width: 0,
            i_height: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 0,
            i_frame_rate_base: 1,
        }
    }
}

pub type video_format_t = VideoFormat;

/// Self-contained video picture (`picture_t` subset used by deinterlacing).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
    pub date: VlcTick,
    pub i_nb_fields: i32,
    pub b_top_field_first: bool,
    pub b_progressive: bool,
}

impl Picture {
    /// Creates an empty picture matching `format` with default field timing properties.
    pub fn from_format(format: &VideoFormat) -> Self {
        Self {
            format: *format,
            frame: VlcFrame::new(Vec::new()),
            date: VLC_TICK_INVALID,
            i_nb_fields: 2,
            b_top_field_first: true,
            b_progressive: false,
        }
    }

    /// Copies timing and interlacing properties from `src` (`picture_CopyProperties`).
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.date = src.date;
        self.i_nb_fields = src.i_nb_fields;
        self.b_top_field_first = src.b_top_field_first;
        self.b_progressive = src.b_progressive;
        self.frame.pts = src.frame.pts;
        self.frame.dts = src.frame.dts;
        self.frame.length = src.frame.length;
        self.frame.flags = src.frame.flags;
    }
}

pub type picture_t = Picture;

/// Self-contained filter context (`filter_t` subset used by deinterlacing).
#[derive(Clone)]
pub struct DeinterlaceFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub alloc_picture: Option<fn(&mut DeinterlaceFilter) -> VlcResult<Picture>>,
    pub user_data: i64,
}

impl Default for DeinterlaceFilter {
    fn default() -> Self {
        Self {
            fmt_in: VideoFormat::default(),
            fmt_out: VideoFormat::default(),
            alloc_picture: None,
            user_data: 0,
        }
    }
}

impl fmt::Debug for DeinterlaceFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeinterlaceFilter")
            .field("fmt_in", &self.fmt_in)
            .field("fmt_out", &self.fmt_out)
            .field("has_alloc_picture", &self.alloc_picture.is_some())
            .field("user_data", &self.user_data)
            .finish()
    }
}

pub type filter_t = DeinterlaceFilter;

/// Metadata history structure used for framerate doublers (`metadata_history_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetadataHistory {
    pub pi_date: VlcTick,
    pub pi_nb_fields: i32,
    pub pb_top_field_first: bool,
}

impl Default for MetadataHistory {
    fn default() -> Self {
        Self {
            pi_date: VLC_TICK_INVALID,
            pi_nb_fields: 2,
            pb_top_field_first: true,
        }
    }
}

pub type metadata_history_t = MetadataHistory;

/// Algorithm behavior flags (`deinterlace_algo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeinterlaceAlgo {
    /// Shall we double the framerate?
    pub b_double_rate: bool,
    /// Use the input frame history buffer?
    pub b_use_frame_history: bool,
    /// Custom PTS handling (for inverse telecine).
    pub b_custom_pts: bool,
    /// Shall we divide the height by 2?
    pub b_half_height: bool,
}

pub type deinterlace_algo = DeinterlaceAlgo;

/// Ordered field rendering callback (`pf_render_ordered`).
///
/// - `order`: Temporal field number (`0` = first, `1` = second, `2` = repeat first).
/// - `field`: Kept field (`0` = top field, `1` = bottom field).
pub type RenderOrderedFn =
    fn(filter: &mut DeinterlaceFilter, dst: &mut Picture, pic: &Picture, order: i32, field: i32) -> VlcResult<()>;

/// Single-picture rendering callback (`pf_render_single_pic`).
pub type RenderSinglePicFn =
    fn(filter: &mut DeinterlaceFilter, dst: &mut Picture, pic: &Picture) -> VlcResult<()>;

/// Safe tagged representation of the `deinterlace_ctx` renderer function-pointer union.
#[derive(Clone, Copy)]
pub enum DeinterlaceRenderer {
    Ordered(RenderOrderedFn),
    SinglePic(RenderSinglePicFn),
}

impl fmt::Debug for DeinterlaceRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ordered(_) => f.write_str("DeinterlaceRenderer::Ordered(..)"),
            Self::SinglePic(_) => f.write_str("DeinterlaceRenderer::SinglePic(..)"),
        }
    }
}

/// Deinterlacer pipeline context (`struct deinterlace_ctx`).
#[derive(Clone)]
pub struct DeinterlaceCtx {
    /// Algorithm behavior flags.
    pub settings: DeinterlaceAlgo,
    /// Metadata history (PTS, nb_fields, TFF) used for framerate doublers.
    pub meta: [MetadataHistory; METADATA_SIZE],
    /// Output frame timing / framerate doubler offset (`CUSTOM_PTS` or `0..METADATA_SIZE`).
    pub i_frame_offset: i32,
    /// Input frame history buffer for algorithms with temporal filtering.
    pub pp_history: [Option<Arc<Picture>>; HISTORY_SIZE],
    /// Active field/frame renderer callback.
    pub renderer: Option<DeinterlaceRenderer>,
}

impl Default for DeinterlaceCtx {
    fn default() -> Self {
        Self {
            settings: DeinterlaceAlgo::default(),
            meta: [MetadataHistory::default(); METADATA_SIZE],
            i_frame_offset: 0,
            pp_history: [None, None, None],
            renderer: None,
        }
    }
}

impl fmt::Debug for DeinterlaceCtx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeinterlaceCtx")
            .field("settings", &self.settings)
            .field("meta", &self.meta)
            .field("i_frame_offset", &self.i_frame_offset)
            .field(
                "history_occupied",
                &self.pp_history.iter().map(|h| h.is_some()).collect::<Vec<_>>(),
            )
            .field("renderer", &self.renderer)
            .finish()
    }
}

pub type deinterlace_ctx = DeinterlaceCtx;

impl DeinterlaceCtx {
    /// Creates and initializes a new deinterlacing context.
    pub fn new() -> Self {
        let mut ctx = Self::default();
        ctx.init();
        ctx
    }

    /// Initializes algorithm flags, metadata history, frame offset, and frame history.
    pub fn init(&mut self) {
        self.settings = DeinterlaceAlgo::default();
        self.meta = [MetadataHistory::default(); METADATA_SIZE];
        self.i_frame_offset = 0;
        self.pp_history = [None, None, None];
    }

    /// Flushes metadata history, frame offset, and cached input history frames while keeping settings.
    pub fn flush(&mut self) {
        self.meta = [MetadataHistory::default(); METADATA_SIZE];
        self.i_frame_offset = 0;
        for slot in &mut self.pp_history {
            *slot = None;
        }
    }

    /// Estimates the duration of a single field from metadata history or output frame rate.
    pub fn get_field_duration(&self, fmt: &VideoFormat, pic: &Picture) -> VlcTick {
        let mut i_field_dur: VlcTick = 0;
        let iend = METADATA_SIZE - 1;

        if let Some(oldest_idx) = (0..iend).find(|&i| self.meta[i].pi_date != VLC_TICK_INVALID) {
            let mut i_fields_total: i32 = 0;
            for j in oldest_idx..iend {
                i_fields_total += self.meta[j].pi_nb_fields;
            }
            if i_fields_total > 0 {
                i_field_dur =
                    pic.date.saturating_sub(self.meta[oldest_idx].pi_date) / i_fields_total as VlcTick;
            }
        } else if fmt.i_frame_rate > 0 {
            i_field_dur = vlc_tick_from_samples(fmt.i_frame_rate_base, fmt.i_frame_rate);
        }

        i_field_dur
    }

    /// Computes the output [`VideoFormat`] configured for the current deinterlacer settings.
    pub fn get_output_format(&self, src: &VideoFormat) -> VideoFormat {
        let mut dst = *src;

        if self.settings.b_half_height {
            dst.i_height /= 2;
            dst.i_visible_height /= 2;
            dst.i_y_offset /= 2;
            dst.i_sar_den = dst.i_sar_den.saturating_mul(2);
        }

        if self.settings.b_double_rate {
            dst.i_frame_rate = dst.i_frame_rate.saturating_mul(2);
        }

        dst
    }

    /// Deinterlaces `pic` using the configured renderer, updating history and output timestamps.
    pub fn do_deinterlacing(
        &mut self,
        filter: &mut DeinterlaceFilter,
        pic: Arc<Picture>,
    ) -> VlcResult<Vec<Picture>> {
        let renderer = self.renderer.ok_or_else(|| {
            VlcError::InvalidArg("deinterlacer renderer callback is not set".to_owned())
        })?;

        match (self.settings.b_double_rate, renderer) {
            (true, DeinterlaceRenderer::SinglePic(_)) => {
                return Err(VlcError::InvalidArg(
                    "double-rate deinterlacer requires Ordered renderer".to_owned(),
                ));
            }
            (false, DeinterlaceRenderer::Ordered(_)) => {
                return Err(VlcError::InvalidArg(
                    "single-rate deinterlacer requires SinglePic renderer".to_owned(),
                ));
            }
            _ => {}
        }

        let mut dst_pics = Vec::with_capacity(if self.settings.b_double_rate {
            DEINTERLACE_DST_SIZE
        } else {
            1
        });

        let mut first_dst = AllocPicture(filter)?;
        first_dst.copy_properties_from(&pic);
        dst_pics.push(first_dst);

        if self.settings.b_use_frame_history {
            for i in 1..HISTORY_SIZE {
                self.pp_history[i - 1] = self.pp_history[i].take();
            }
            self.pp_history[HISTORY_SIZE - 1] = Some(Arc::clone(&pic));
        }

        for i in 1..METADATA_SIZE {
            self.meta[i - 1] = self.meta[i];
        }
        self.meta[METADATA_SIZE - 1] = MetadataHistory {
            pi_date: pic.date,
            pi_nb_fields: pic.i_nb_fields,
            pb_top_field_first: pic.b_top_field_first,
        };

        let i_frame_offset = self.i_frame_offset;
        let i_meta_idx = if i_frame_offset != CUSTOM_PTS {
            if i_frame_offset < 0 || i_frame_offset >= METADATA_SIZE as i32 {
                return Err(VlcError::InvalidArg(format!(
                    "invalid frame offset {i_frame_offset}"
                )));
            }
            (METADATA_SIZE as i32 - 1 - i_frame_offset) as usize
        } else {
            0
        };

        let (b_top_field_first, i_nb_fields) = if i_frame_offset != CUSTOM_PTS {
            (
                self.meta[i_meta_idx].pb_top_field_first,
                self.meta[i_meta_idx].pi_nb_fields,
            )
        } else {
            if self.settings.b_double_rate {
                return Err(VlcError::InvalidArg(
                    "framerate doublers must not use CUSTOM_PTS".to_owned(),
                ));
            }
            (pic.b_top_field_first, pic.i_nb_fields)
        };

        if self.settings.b_double_rate {
            let target_count = i_nb_fields.clamp(1, DEINTERLACE_DST_SIZE as i32) as usize;
            for _ in 1..target_count {
                match AllocPicture(filter) {
                    Ok(mut next_dst) => {
                        next_dst.copy_properties_from(&pic);
                        dst_pics.push(next_dst);
                    }
                    Err(_) => break,
                }
            }
        }

        match renderer {
            DeinterlaceRenderer::SinglePic(render_fn) => {
                render_fn(filter, &mut dst_pics[0], &pic)?;
            }
            DeinterlaceRenderer::Ordered(render_fn) => {
                render_fn(
                    filter,
                    &mut dst_pics[0],
                    &pic,
                    0,
                    i32::from(!b_top_field_first),
                )?;
                if let Some(dst1) = dst_pics.get_mut(1) {
                    let _ = render_fn(filter, dst1, &pic, 1, i32::from(b_top_field_first));
                }
                if let Some(dst2) = dst_pics.get_mut(2) {
                    let _ = render_fn(filter, dst2, &pic, 2, i32::from(!b_top_field_first));
                }
            }
        }

        if self.settings.b_custom_pts {
            if !self.settings.b_use_frame_history {
                return Err(VlcError::InvalidArg(
                    "b_custom_pts requires b_use_frame_history".to_owned(),
                ));
            }
            if self.pp_history[0].is_some() || self.pp_history[1].is_some() {
                self.i_frame_offset = CUSTOM_PTS;
            }
        }

        if i_frame_offset != CUSTOM_PTS {
            let i_base_pts = self.meta[i_meta_idx].pi_date;
            dst_pics[0].date = i_base_pts;

            if self.settings.b_double_rate {
                let i_field_dur = self.get_field_duration(&filter.fmt_out, &pic);
                for (i, dst) in dst_pics.iter_mut().enumerate().skip(1) {
                    dst.date = if i_base_pts != VLC_TICK_INVALID {
                        i_base_pts + (i as VlcTick) * i_field_dur
                    } else {
                        VLC_TICK_INVALID
                    };
                }
            }
        }

        for dst in &mut dst_pics {
            dst.b_progressive = true;
            dst.i_nb_fields = 2;
        }

        Ok(dst_pics)
    }
}

/// Initializes a deinterlacing context (`InitDeinterlacingContext`).
pub fn InitDeinterlacingContext(ctx: &mut DeinterlaceCtx) {
    ctx.init();
}

/// Computes the field duration from cached metadata or frame rate (`GetFieldDuration`).
pub fn GetFieldDuration(ctx: &DeinterlaceCtx, fmt: &VideoFormat, pic: &Picture) -> VlcTick {
    ctx.get_field_duration(fmt, pic)
}

/// Populates `dst` with the deinterlacer output video format (`GetDeinterlacingOutput`).
pub fn GetDeinterlacingOutput(ctx: &DeinterlaceCtx, dst: &mut VideoFormat, src: &VideoFormat) {
    *dst = ctx.get_output_format(src);
}

/// Runs deinterlacing for one input picture (`DoDeinterlacing`).
pub fn DoDeinterlacing(
    filter: &mut DeinterlaceFilter,
    ctx: &mut DeinterlaceCtx,
    pic: Arc<Picture>,
) -> VlcResult<Vec<Picture>> {
    ctx.do_deinterlacing(filter, pic)
}

/// Flushes a deinterlacing context (`FlushDeinterlacing`).
pub fn FlushDeinterlacing(ctx: &mut DeinterlaceCtx) {
    ctx.flush();
}

/// Allocates a destination picture configured for `filter.fmt_out` (`AllocPicture`).
pub fn AllocPicture(filter: &mut DeinterlaceFilter) -> VlcResult<Picture> {
    if let Some(alloc) = filter.alloc_picture {
        alloc(filter)
    } else {
        Ok(Picture::from_format(&filter.fmt_out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passthrough_single(
        _filter: &mut DeinterlaceFilter,
        dst: &mut Picture,
        pic: &Picture,
    ) -> VlcResult<()> {
        dst.frame.data = pic.frame.data.clone();
        Ok(())
    }

    fn copy_ordered(
        filter: &mut DeinterlaceFilter,
        dst: &mut Picture,
        _pic: &Picture,
        order: i32,
        field: i32,
    ) -> VlcResult<()> {
        filter.user_data += 1;
        dst.frame.data = vec![order as u8, field as u8];
        Ok(())
    }

    #[test]
    fn min_max_helpers_match_c_macros() {
        assert_eq!(FFMAX(3, 7), 7);
        assert_eq!(FFMAX3(10, 25, 18), 25);
        assert_eq!(FFMIN(3, 7), 3);
        assert_eq!(FFMIN3(10, 2, 18), 2);
        assert_eq!(ffmax(-5, -10), -5);
        assert_eq!(ffmin3(0, -1, 1), -1);
    }

    #[test]
    fn output_format_half_height_and_double_rate() {
        let mut ctx = DeinterlaceCtx::new();
        ctx.settings.b_half_height = true;
        ctx.settings.b_double_rate = true;

        let src = VideoFormat {
            i_width: 1920,
            i_height: 1080,
            i_visible_width: 1920,
            i_visible_height: 1080,
            i_y_offset: 4,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 30000,
            i_frame_rate_base: 1001,
            ..VideoFormat::default()
        };

        let mut dst = VideoFormat::default();
        GetDeinterlacingOutput(&ctx, &mut dst, &src);

        assert_eq!(dst.i_height, 540);
        assert_eq!(dst.i_visible_height, 540);
        assert_eq!(dst.i_y_offset, 2);
        assert_eq!(dst.i_sar_den, 2);
        assert_eq!(dst.i_frame_rate, 60000);
    }

    #[test]
    fn field_duration_uses_history_then_fallback_framerate() {
        let mut ctx = DeinterlaceCtx::new();
        let fmt = VideoFormat {
            i_frame_rate: 50,
            i_frame_rate_base: 1,
            ..VideoFormat::default()
        };
        let mut pic = Picture::from_format(&fmt);
        pic.date = vlc_tick_from_ms(100);

        // No valid history yet: falls back to fmt frame rate (1/50 s = 20_000 us).
        assert_eq!(GetFieldDuration(&ctx, &fmt, &pic), 20_000);

        // Populate oldest valid history entry across 2 + 2 = 4 fields, 80 ms earlier.
        ctx.meta[0] = MetadataHistory {
            pi_date: vlc_tick_from_ms(20),
            pi_nb_fields: 2,
            pb_top_field_first: true,
        };
        ctx.meta[1] = MetadataHistory {
            pi_date: vlc_tick_from_ms(60),
            pi_nb_fields: 2,
            pb_top_field_first: true,
        };
        assert_eq!(GetFieldDuration(&ctx, &fmt, &pic), 20_000);
    }

    #[test]
    fn double_rate_deinterlacing_produces_fields_and_flush_resets() {
        let mut ctx = DeinterlaceCtx::new();
        ctx.settings.b_double_rate = true;
        ctx.settings.b_use_frame_history = true;
        ctx.renderer = Some(DeinterlaceRenderer::Ordered(copy_ordered));

        let fmt = VideoFormat {
            i_width: 720,
            i_height: 480,
            i_frame_rate: 60,
            i_frame_rate_base: 1,
            ..VideoFormat::default()
        };
        let mut filter = DeinterlaceFilter {
            fmt_in: fmt,
            fmt_out: fmt,
            alloc_picture: None,
            user_data: 0,
        };

        let mut p1 = Picture::from_format(&fmt);
        p1.date = vlc_tick_from_ms(100);
        p1.i_nb_fields = 3;
        p1.b_top_field_first = true;

        let out = DoDeinterlacing(&mut filter, &mut ctx, Arc::new(p1)).unwrap();
        assert_eq!(out.len(), 3);
        assert_eq!(filter.user_data, 3);
        assert_eq!(out[0].frame.data, vec![0, 0]);
        assert_eq!(out[1].frame.data, vec![1, 1]);
        assert_eq!(out[2].frame.data, vec![2, 0]);
        assert!(out.iter().all(|p| p.b_progressive && p.i_nb_fields == 2));
        assert!(ctx.pp_history[HISTORY_SIZE - 1].is_some());

        FlushDeinterlacing(&mut ctx);
        assert!(ctx.pp_history.iter().all(|h| h.is_none()));
        assert_eq!(ctx.i_frame_offset, 0);
        assert!(ctx.settings.b_double_rate);
    }

    #[test]
    fn single_pic_custom_pts_transitions_offset() {
        let mut ctx = DeinterlaceCtx::new();
        ctx.settings.b_use_frame_history = true;
        ctx.settings.b_custom_pts = true;
        ctx.renderer = Some(DeinterlaceRenderer::SinglePic(passthrough_single));

        let fmt = VideoFormat::default();
        let mut filter = DeinterlaceFilter {
            fmt_in: fmt,
            fmt_out: fmt,
            alloc_picture: None,
            user_data: 0,
        };

        let mut p1 = Picture::from_format(&fmt);
        p1.date = vlc_tick_from_ms(10);
        p1.frame.data = vec![1, 2, 3];
        let out1 = DoDeinterlacing(&mut filter, &mut ctx, Arc::new(p1)).unwrap();
        assert_eq!(out1.len(), 1);
        assert_eq!(out1[0].date, vlc_tick_from_ms(10));
        assert_eq!(ctx.i_frame_offset, 0);

        let mut p2 = Picture::from_format(&fmt);
        p2.date = vlc_tick_from_ms(43);
        let _out2 = DoDeinterlacing(&mut filter, &mut ctx, Arc::new(p2)).unwrap();
        assert_eq!(ctx.i_frame_offset, CUSTOM_PTS);
    }
}
