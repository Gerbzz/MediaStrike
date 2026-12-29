//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/common.c`
//! (with accompanying definitions from `modules/video_filter/deinterlace/common.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/video_filter/deinterlace/common.c`
//! - Copyright (C) 2000-2017 VLC authors and VideoLAN
//! - Authors: Sam Hocevar, Christophe Massiot, Laurent Aimar, Juha Jeronen, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Arc;

use crate::prelude::*;

/// Number of entries in the deinterlacer metadata history (`METADATA_SIZE`).
pub const METADATA_SIZE: usize = 3;

/// Number of entries in the deinterlacer input frame history (`HISTORY_SIZE`).
pub const HISTORY_SIZE: usize = 3;

/// Maximum number of output pictures produced for one input frame (`DEINTERLACE_DST_SIZE`).
pub const DEINTERLACE_DST_SIZE: usize = 3;

/// Sentinel `frame_offset` requesting custom PTS handling (`CUSTOM_PTS`).
pub const CUSTOM_PTS: i32 = -1;

/// Convert a sample count at `samp_rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / (samp_rate as i128)) as VlcTick
}

/// Metadata history entry used for framerate doublers and delayed frame output
/// (`metadata_history_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MetadataHistory {
    pub date: VlcTick,
    pub nb_fields: i32,
    pub top_field_first: bool,
}

impl Default for MetadataHistory {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            nb_fields: 2,
            top_field_first: true,
        }
    }
}

/// Algorithm behaviour flags (`deinterlace_algo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DeinterlaceAlgo {
    /// Shall we double the framerate? (`b_double_rate`)
    pub double_rate: bool,
    /// Use the input frame history buffer? (`b_use_frame_history`)
    pub use_frame_history: bool,
    /// Custom PTS management for inverse telecine (`b_custom_pts`)
    pub custom_pts: bool,
    /// Shall we divide the height by 2? (`b_half_height`)
    pub half_height: bool,
}

/// Video format description subset used by the deinterlacer (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Single image plane buffer (`plane_t` subset).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pitch: usize,
    pub lines: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
    pub data: Vec<u8>,
}

/// Deinterlacer picture buffer (`picture_t` subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub nb_fields: i32,
    pub top_field_first: bool,
    pub progressive: bool,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            format: VideoFormat::default(),
            planes: Vec::new(),
            date: VLC_TICK_INVALID,
            nb_fields: 2,
            top_field_first: true,
            progressive: false,
        }
    }
}

impl Picture {
    /// Create a new picture with the given video format and default picture properties.
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }
}

/// Copy per-frame metadata properties from `src` to `dst` (`picture_CopyProperties`).
pub fn picture_copy_properties(dst: &mut Picture, src: &Picture) {
    dst.date = src.date;
    dst.nb_fields = src.nb_fields;
    dst.top_field_first = src.top_field_first;
    dst.progressive = src.progressive;
}

/// Filter host state passed to `DoDeinterlacing` (`filter_t` subset).
#[derive(Debug, Clone)]
pub struct DeinterlaceFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    /// Optional allocation cap for deterministic pool exhaustion testing.
    /// When `Some(n)`, `alloc_picture` succeeds `n` times and returns `None` thereafter.
    pub remaining_allocs: Option<usize>,
    /// Error messages logged via `msg_Err`.
    pub error_log: Vec<String>,
}

impl DeinterlaceFilter {
    /// Create a new filter state with matching input/output video formats.
    pub fn new(fmt_in: VideoFormat, fmt_out: VideoFormat) -> Self {
        Self {
            fmt_in,
            fmt_out,
            remaining_allocs: None,
            error_log: Vec::new(),
        }
    }

    /// Allocate an output picture matching `fmt_out` (`AllocPicture`).
    pub fn alloc_picture(&mut self) -> Option<Picture> {
        if let Some(rem) = self.remaining_allocs.as_mut() {
            if *rem == 0 {
                return None;
            }
            *rem -= 1;
        }
        Some(Picture::new(self.fmt_out))
    }

    /// Record a filter error message (`msg_Err`).
    pub fn log_err(&mut self, msg: impl Into<String>) {
        self.error_log.push(msg.into());
    }
}

/// Renderer function-pointer variant matching the C union in `struct deinterlace_ctx`.
#[derive(Copy, Clone, Debug, Default)]
pub enum RenderCallback {
    #[default]
    None,
    /// `int (*pf_render_ordered)(filter_t *, picture_t *p_dst, picture_t *p_pic, int order, int i_field)`
    Ordered(
        fn(
            &mut DeinterlaceFilter,
            &mut DeinterlaceCtx,
            &mut Picture,
            &Picture,
            i32,
            i32,
        ) -> i32,
    ),
    /// `int (*pf_render_single_pic)(filter_t *, picture_t *p_dst, picture_t *p_pic)`
    SinglePic(fn(&mut DeinterlaceFilter, &mut DeinterlaceCtx, &mut Picture, &Picture) -> i32),
}

/// Trait-based renderer interface for `DoDeinterlacing`.
pub trait DeinterlaceRenderer {
    fn render_ordered(
        &mut self,
        _filter: &mut DeinterlaceFilter,
        _ctx: &mut DeinterlaceCtx,
        _dst: &mut Picture,
        _pic: &Picture,
        _order: i32,
        _field: i32,
    ) -> i32 {
        -1
    }

    fn render_single_pic(
        &mut self,
        _filter: &mut DeinterlaceFilter,
        _ctx: &mut DeinterlaceCtx,
        _dst: &mut Picture,
        _pic: &Picture,
    ) -> i32 {
        -1
    }
}

struct CallbackRenderer(RenderCallback);

impl DeinterlaceRenderer for CallbackRenderer {
    fn render_ordered(
        &mut self,
        filter: &mut DeinterlaceFilter,
        ctx: &mut DeinterlaceCtx,
        dst: &mut Picture,
        pic: &Picture,
        order: i32,
        field: i32,
    ) -> i32 {
        match self.0 {
            RenderCallback::Ordered(f) => f(filter, ctx, dst, pic, order, field),
            RenderCallback::SinglePic(_) | RenderCallback::None => -1,
        }
    }

    fn render_single_pic(
        &mut self,
        filter: &mut DeinterlaceFilter,
        ctx: &mut DeinterlaceCtx,
        dst: &mut Picture,
        pic: &Picture,
    ) -> i32 {
        match self.0 {
            RenderCallback::SinglePic(f) => f(filter, ctx, dst, pic),
            RenderCallback::Ordered(_) | RenderCallback::None => -1,
        }
    }
}

/// Common deinterlacer runtime context (`struct deinterlace_ctx`).
#[derive(Debug, Clone)]
pub struct DeinterlaceCtx {
    /// Algorithm behaviour flags.
    pub settings: DeinterlaceAlgo,
    /// Metadata history (PTS, nb_fields, TFF). Used for framerate doublers.
    pub meta: [MetadataHistory; METADATA_SIZE],
    /// Output frame timing / framerate doubler control (`i_frame_offset`).
    pub frame_offset: i32,
    /// Input frame history buffer for algorithms with temporal filtering (`pp_history`).
    pub history: [Option<Arc<Picture>>; HISTORY_SIZE],
    /// Active render callback (`pf_render_ordered` / `pf_render_single_pic`).
    pub render: RenderCallback,
}

impl Default for DeinterlaceCtx {
    fn default() -> Self {
        let mut ctx = Self {
            settings: DeinterlaceAlgo::default(),
            meta: [MetadataHistory::default(); METADATA_SIZE],
            frame_offset: 0,
            history: std::array::from_fn(|_| None),
            render: RenderCallback::None,
        };
        ctx.init();
        ctx
    }
}

impl DeinterlaceCtx {
    /// Create a newly initialized deinterlacer context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Initialize the deinterlacing context (`InitDeinterlacingContext`).
    pub fn init(&mut self) {
        self.settings.double_rate = false;
        self.settings.half_height = false;
        self.settings.use_frame_history = false;
        self.settings.custom_pts = false;

        self.reset_history_and_meta();
    }

    /// Flush the deinterlacer context (`FlushDeinterlacing`).
    ///
    /// Resets metadata history, `frame_offset`, and releases held input history frames,
    /// while preserving `settings` and `render`.
    pub fn flush(&mut self) {
        self.reset_history_and_meta();
    }

    fn reset_history_and_meta(&mut self) {
        let default_meta = MetadataHistory {
            date: VLC_TICK_INVALID,
            nb_fields: 2,
            top_field_first: true,
        };
        self.meta = [default_meta; METADATA_SIZE];
        self.frame_offset = 0;
        for slot in &mut self.history {
            *slot = None;
        }
    }

    /// Get the field duration based on the previous fields or the frame rate
    /// (`GetFieldDuration`).
    pub fn get_field_duration(&self, fmt: &VideoFormat, pic: &Picture) -> VlcTick {
        let mut field_dur: VlcTick = 0;
        let iend = METADATA_SIZE - 1;

        // Find oldest valid logged date. The current input frame doesn't count.
        let oldest_idx = self.meta[..iend]
            .iter()
            .position(|m| m.date != VLC_TICK_INVALID);

        if let Some(i) = oldest_idx {
            // Count how many fields the valid history entries (except the new frame) represent.
            let fields_total: i32 = self.meta[i..iend].iter().map(|m| m.nb_fields).sum();
            if fields_total > 0 {
                field_dur = (pic.date - self.meta[i].date) / (fields_total as i64);
            }
        } else if fmt.frame_rate != 0 {
            field_dur = vlc_tick_from_samples(fmt.frame_rate_base as i64, fmt.frame_rate);
        }

        // Defaults to field duration 0 if it could not be determined.
        field_dur
    }

    /// Compute the output `VideoFormat` configured for the deinterlacer
    /// (`GetDeinterlacingOutput`).
    pub fn get_output_format(&self, src: &VideoFormat) -> VideoFormat {
        let mut dst = *src;

        if self.settings.half_height {
            dst.height /= 2;
            dst.visible_height /= 2;
            dst.y_offset /= 2;
            dst.sar_den = dst.sar_den.saturating_mul(2);
        }

        if self.settings.double_rate {
            dst.frame_rate = dst.frame_rate.saturating_mul(2);
        }

        dst
    }
}

/// Initialize a `DeinterlaceCtx` (`InitDeinterlacingContext`).
pub fn init_deinterlacing_context(context: &mut DeinterlaceCtx) {
    context.init();
}

/// Flush a `DeinterlaceCtx` (`FlushDeinterlacing`).
pub fn flush_deinterlacing(context: &mut DeinterlaceCtx) {
    context.flush();
}

/// Compute one field duration (`GetFieldDuration`).
pub fn get_field_duration(
    context: &DeinterlaceCtx,
    fmt: &VideoFormat,
    pic: &Picture,
) -> VlcTick {
    context.get_field_duration(fmt, pic)
}

/// Fill `dst` with the deinterlaced output format from `src` (`GetDeinterlacingOutput`).
pub fn get_deinterlacing_output(
    context: &DeinterlaceCtx,
    dst: &mut VideoFormat,
    src: &VideoFormat,
) {
    *dst = context.get_output_format(src);
}

/// Deinterlace `pic` using the callback registered on `context` (`DoDeinterlacing`).
///
/// Returns `Some(pictures)` containing 1..=`DEINTERLACE_DST_SIZE` output pictures on success,
/// or `None` if output picture allocation failed or the renderer dropped the frame.
pub fn do_deinterlacing(
    filter: &mut DeinterlaceFilter,
    context: &mut DeinterlaceCtx,
    pic: Arc<Picture>,
) -> Option<Vec<Picture>> {
    let mut renderer = CallbackRenderer(context.render);
    do_deinterlacing_with(filter, context, &mut renderer, pic)
}

/// Deinterlace `pic` using an explicit [`DeinterlaceRenderer`] implementation.
pub fn do_deinterlacing_with(
    filter: &mut DeinterlaceFilter,
    context: &mut DeinterlaceCtx,
    renderer: &mut dyn DeinterlaceRenderer,
    pic: Arc<Picture>,
) -> Option<Vec<Picture>> {
    // Request first output picture
    let mut dst0 = match filter.alloc_picture() {
        Some(p) => p,
        None => {
            drop(pic);
            return None;
        }
    };
    picture_copy_properties(&mut dst0, &pic);

    let mut dst: Vec<Picture> = Vec::with_capacity(DEINTERLACE_DST_SIZE);
    dst.push(dst0);

    // Update the input frame history, if the currently active algorithm needs it.
    if context.settings.use_frame_history {
        let dup = Arc::clone(&pic);
        context.history[0] = None;
        for i in 1..HISTORY_SIZE {
            context.history[i - 1] = context.history[i].take();
        }
        context.history[HISTORY_SIZE - 1] = Some(dup);
    }

    // Slide the metadata history.
    for i in 1..METADATA_SIZE {
        context.meta[i - 1] = context.meta[i];
    }
    // The last element corresponds to the current input frame.
    context.meta[METADATA_SIZE - 1] = MetadataHistory {
        date: pic.date,
        nb_fields: pic.nb_fields,
        top_field_first: pic.top_field_first,
    };

    // Remember the frame offset that we should use for this frame.
    // The value in context will be updated to reflect the correct value
    // for the *next* frame when we call the renderer.
    let frame_offset = context.frame_offset;
    let meta_idx: usize;
    let top_field_first: bool;
    let nb_fields: i32;

    if frame_offset != CUSTOM_PTS {
        assert!(
            frame_offset >= 0 && (frame_offset as usize) < METADATA_SIZE,
            "frame_offset out of metadata bounds: {frame_offset}"
        );
        meta_idx = (METADATA_SIZE - 1) - (frame_offset as usize);
        top_field_first = context.meta[meta_idx].top_field_first;
        nb_fields = context.meta[meta_idx].nb_fields;
    } else {
        // Framerate doublers must not request CUSTOM_PTS, as they need the
        // original field timings and correct number of output frames.
        assert!(!context.settings.double_rate);
        meta_idx = 0;
        top_field_first = pic.top_field_first;
        nb_fields = pic.nb_fields;
    }

    // For framerate doublers, determine field duration and allocate output frames.
    let mut double_rate_alloc_end: usize = 0;
    if context.settings.double_rate {
        double_rate_alloc_end = if nb_fields > 0 { nb_fields as usize } else { 0 };
        if double_rate_alloc_end > DEINTERLACE_DST_SIZE {
            filter.log_err(format!(
                "Framerate doubler: output buffer too small; fields = {nb_fields}, buffer size = {DEINTERLACE_DST_SIZE}. Dropping the remaining fields."
            ));
            double_rate_alloc_end = DEINTERLACE_DST_SIZE;
        }

        for i in 1..double_rate_alloc_end {
            if let Some(mut dst_i) = filter.alloc_picture() {
                picture_copy_properties(&mut dst_i, &pic);
                dst.push(dst_i);
            } else {
                filter.log_err(format!(
                    "Framerate doubler: could not allocate output frame {}",
                    i + 1
                ));
                double_rate_alloc_end = i;
                break;
            }
        }
    }

    assert!(context.settings.double_rate || dst.len() == 1);
    assert!(nb_fields > 2 || dst.len() <= 2);

    // Render
    if !context.settings.double_rate {
        if renderer.render_single_pic(filter, context, &mut dst[0], &pic) != 0 {
            drop(dst);
            drop(pic);
            return None;
        }
    } else {
        // RenderIVTC automatically drops duplicate frames by returning non-zero on field 0.
        if renderer.render_ordered(
            filter,
            context,
            &mut dst[0],
            &pic,
            0,
            i32::from(!top_field_first),
        ) != 0
        {
            drop(dst);
            drop(pic);
            return None;
        }
        if let Some(dst1) = dst.get_mut(1) {
            let _ = renderer.render_ordered(
                filter,
                context,
                dst1,
                &pic,
                1,
                i32::from(top_field_first),
            );
        }
        if let Some(dst2) = dst.get_mut(2) {
            let _ = renderer.render_ordered(
                filter,
                context,
                dst2,
                &pic,
                2,
                i32::from(!top_field_first),
            );
        }
    }

    if context.settings.custom_pts {
        assert!(context.settings.use_frame_history);
        if context.history[0].is_some() && context.history[1].is_some() {
            // The next frame will get a custom timestamp, too.
            context.frame_offset = CUSTOM_PTS;
        } else if context.history[0].is_none() && context.history[1].is_none() {
            // First frame: keep frame_offset as-is.
        } else {
            // Second frame: at the next frame, the filter starts.
            context.frame_offset = CUSTOM_PTS;
        }
    }

    // Set output timestamps, if the algorithm didn't request CUSTOM_PTS for this frame.
    assert!(frame_offset <= METADATA_SIZE as i32 || frame_offset == CUSTOM_PTS);
    if frame_offset != CUSTOM_PTS {
        let base_pts = context.meta[meta_idx].date;
        dst[0].date = base_pts;

        if context.settings.double_rate {
            let field_dur = context.get_field_duration(&filter.fmt_out, &pic);
            for i in 1..double_rate_alloc_end {
                if base_pts != VLC_TICK_INVALID {
                    dst[i].date = base_pts + (i as VlcTick) * field_dur;
                } else {
                    dst[i].date = VLC_TICK_INVALID;
                }
            }
        }
    }

    for out_pic in &mut dst {
        out_pic.progressive = true;
        out_pic.nb_fields = 2;
    }

    drop(pic);
    Some(dst)
}

/// C-symbol wrapper for [`init_deinterlacing_context`].
#[allow(non_snake_case)]
pub fn InitDeinterlacingContext(context: &mut DeinterlaceCtx) {
    init_deinterlacing_context(context);
}

/// C-symbol wrapper for [`flush_deinterlacing`].
#[allow(non_snake_case)]
pub fn FlushDeinterlacing(context: &mut DeinterlaceCtx) {
    flush_deinterlacing(context);
}

/// C-symbol wrapper for [`get_field_duration`].
#[allow(non_snake_case)]
pub fn GetFieldDuration(
    context: &DeinterlaceCtx,
    fmt: &VideoFormat,
    pic: &Picture,
) -> VlcTick {
    get_field_duration(context, fmt, pic)
}

/// C-symbol wrapper for [`get_deinterlacing_output`].
#[allow(non_snake_case)]
pub fn GetDeinterlacingOutput(
    context: &DeinterlaceCtx,
    dst: &mut VideoFormat,
    src: &VideoFormat,
) {
    get_deinterlacing_output(context, dst, src);
}

/// C-symbol wrapper for [`do_deinterlacing`].
#[allow(non_snake_case)]
pub fn DoDeinterlacing(
    filter: &mut DeinterlaceFilter,
    context: &mut DeinterlaceCtx,
    pic: Arc<Picture>,
) -> Option<Vec<Picture>> {
    do_deinterlacing(filter, context, pic)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_format(frame_rate: u32, frame_rate_base: u32) -> VideoFormat {
        VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            x_offset: 0,
            y_offset: 16,
            sar_num: 1,
            sar_den: 1,
            frame_rate,
            frame_rate_base,
        }
    }

    fn single_ok(
        _filter: &mut DeinterlaceFilter,
        _ctx: &mut DeinterlaceCtx,
        _dst: &mut Picture,
        _pic: &Picture,
    ) -> i32 {
        0
    }

    fn ordered_ok(
        _filter: &mut DeinterlaceFilter,
        _ctx: &mut DeinterlaceCtx,
        dst: &mut Picture,
        _pic: &Picture,
        order: i32,
        field: i32,
    ) -> i32 {
        dst.planes.push(PicturePlane {
            pitch: 2,
            lines: 1,
            visible_pitch: 2,
            visible_lines: 1,
            data: vec![order as u8, field as u8],
        });
        0
    }

    #[test]
    fn init_and_flush_preserve_settings_and_release_history() {
        let mut ctx = DeinterlaceCtx::new();
        assert_eq!(ctx.frame_offset, 0);
        assert!(!ctx.settings.double_rate);
        assert!(ctx.meta.iter().all(|m| {
            m.date == VLC_TICK_INVALID && m.nb_fields == 2 && m.top_field_first
        }));

        ctx.settings.double_rate = true;
        ctx.settings.use_frame_history = true;
        ctx.frame_offset = 1;
        ctx.meta[0] = MetadataHistory {
            date: 100_000,
            nb_fields: 3,
            top_field_first: false,
        };
        let held = Arc::new(Picture::default());
        ctx.history[2] = Some(Arc::clone(&held));
        assert_eq!(Arc::strong_count(&held), 2);

        FlushDeinterlacing(&mut ctx);
        assert_eq!(Arc::strong_count(&held), 1);
        assert!(ctx.settings.double_rate);
        assert!(ctx.settings.use_frame_history);
        assert_eq!(ctx.frame_offset, 0);
        assert!(ctx.history.iter().all(|h| h.is_none()));
        assert!(ctx.meta.iter().all(|m| m.date == VLC_TICK_INVALID));
    }

    #[test]
    fn output_format_applies_half_height_and_double_rate() {
        let mut ctx = DeinterlaceCtx::new();
        ctx.settings.half_height = true;
        ctx.settings.double_rate = true;

        let src = sample_format(30000, 1001);
        let mut dst = VideoFormat::default();
        GetDeinterlacingOutput(&ctx, &mut dst, &src);

        assert_eq!(dst.height, 540);
        assert_eq!(dst.visible_height, 540);
        assert_eq!(dst.y_offset, 8);
        assert_eq!(dst.sar_den, 2);
        assert_eq!(dst.frame_rate, 60000);
        assert_eq!(dst.frame_rate_base, 1001);
    }

    #[test]
    fn field_duration_uses_history_then_framerate_fallback() {
        let mut ctx = DeinterlaceCtx::new();
        let fmt_out = sample_format(50, 1);
        let pic = Picture {
            date: 200_000,
            ..Picture::default()
        };

        // No valid metadata -> fallback to fmt_out frame_rate (1_000_000 / 50 = 20_000 us)
        assert_eq!(GetFieldDuration(&ctx, &fmt_out, &pic), 20_000);

        // Zero framerate -> 0
        let fmt_unknown = sample_format(0, 1);
        assert_eq!(GetFieldDuration(&ctx, &fmt_unknown, &pic), 0);

        // Valid history in meta[0..2] (telecine 3 + 2 = 5 fields over 100_000 us -> 20_000 us/field)
        ctx.meta[0] = MetadataHistory {
            date: 100_000,
            nb_fields: 3,
            top_field_first: true,
        };
        ctx.meta[1] = MetadataHistory {
            date: 160_000,
            nb_fields: 2,
            top_field_first: false,
        };
        assert_eq!(GetFieldDuration(&ctx, &fmt_unknown, &pic), 20_000);
    }

    #[test]
    fn double_rate_renders_ordered_fields_and_handles_alloc_limits() {
        let fmt_in = sample_format(25, 1);
        let mut ctx = DeinterlaceCtx::new();
        ctx.settings.double_rate = true;
        ctx.render = RenderCallback::Ordered(ordered_ok);
        let fmt_out = ctx.get_output_format(&fmt_in);
        let mut filter = DeinterlaceFilter::new(fmt_in, fmt_out);

        let mut pic = Picture::new(fmt_in);
        pic.date = 1_000_000;
        pic.nb_fields = 3;
        pic.top_field_first = true;

        let out = DoDeinterlacing(&mut filter, &mut ctx, Arc::new(pic)).expect("3 fields");
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].date, 1_000_000);
        assert_eq!(out[1].date, 1_020_000);
        assert_eq!(out[2].date, 1_040_000);
        assert!(out.iter().all(|p| p.progressive && p.nb_fields == 2));
        // For TFF=true: order 0 -> !TFF (0), order 1 -> TFF (1), order 2 -> !TFF (0)
        assert_eq!(out[0].planes[0].data, vec![0, 0]);
        assert_eq!(out[1].planes[0].data, vec![1, 1]);
        assert_eq!(out[2].planes[0].data, vec![2, 0]);

        // Partial allocation failure: only 2 of 3 pictures available
        filter.remaining_allocs = Some(2);
        let mut pic2 = Picture::new(fmt_in);
        pic2.date = 1_060_000;
        pic2.nb_fields = 3;
        let out2 = DoDeinterlacing(&mut filter, &mut ctx, Arc::new(pic2)).expect("partial");
        assert_eq!(out2.len(), 2);
        assert_eq!(filter.error_log.len(), 1);

        // Zero allocations left -> None
        filter.remaining_allocs = Some(0);
        let pic3 = Picture::new(fmt_in);
        assert!(DoDeinterlacing(&mut filter, &mut ctx, Arc::new(pic3)).is_none());
    }

    #[test]
    fn custom_pts_and_frame_offset_history_transitions() {
        let fmt = sample_format(30000, 1001);
        let mut ctx = DeinterlaceCtx::new();
        ctx.settings.use_frame_history = true;
        ctx.settings.custom_pts = true;
        ctx.render = RenderCallback::SinglePic(single_ok);
        let mut filter = DeinterlaceFilter::new(fmt, fmt);

        // Frame 1: history[0] and history[1] are None -> frame_offset remains 0
        let mut p1 = Picture::new(fmt);
        p1.date = 100_000;
        let out1 = DoDeinterlacing(&mut filter, &mut ctx, Arc::new(p1)).unwrap();
        assert_eq!(out1[0].date, 100_000);
        assert_eq!(ctx.frame_offset, 0);

        // Frame 2: history[1] is Some (p1), history[0] is None -> frame_offset becomes CUSTOM_PTS
        let mut p2 = Picture::new(fmt);
        p2.date = 133_366;
        let out2 = DoDeinterlacing(&mut filter, &mut ctx, Arc::new(p2)).unwrap();
        assert_eq!(out2[0].date, 133_366);
        assert_eq!(ctx.frame_offset, CUSTOM_PTS);

        // Frame 3: renderer writes custom PTS into dst[0]; DoDeinterlacing preserves it
        struct CustomPtsRenderer;
        impl DeinterlaceRenderer for CustomPtsRenderer {
            fn render_single_pic(
                &mut self,
                _filter: &mut DeinterlaceFilter,
                _ctx: &mut DeinterlaceCtx,
                dst: &mut Picture,
                _pic: &Picture,
            ) -> i32 {
                dst.date = 125_000;
                0
            }
        }
        let mut p3 = Picture::new(fmt);
        p3.date = 166_733;
        let mut renderer = CustomPtsRenderer;
        let out3 = do_deinterlacing_with(&mut filter, &mut ctx, &mut renderer, Arc::new(p3))
            .unwrap();
        assert_eq!(out3[0].date, 125_000);
        assert_eq!(ctx.frame_offset, CUSTOM_PTS);
        assert!(ctx.history.iter().all(|h| h.is_some()));
    }
}
