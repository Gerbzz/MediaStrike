//! Pure-Rust port of `videolan/vlc` `modules/hw/vdpau/deinterlace.c`.
//!
//! VDPAU deinterlacing filter: splits interlaced VDPAU frame pictures into
//! chained top/bottom field pictures sharing the underlying VDPAU video surface
//! reference and interpolates output field timestamps at double frame rate.
//!
//! Upstream provenance:
//! - Source: `modules/hw/vdpau/deinterlace.c`
//! - Copyright (C) 2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Arc;

use crate::prelude::*;

/// Module description string (`N_("VDPAU deinterlacing filter")`).
pub const MODULE_DESCRIPTION: &str = "VDPAU deinterlacing filter";

/// Module subcategory (`SUBCAT_VIDEO_VFILTER`).
pub const SUBCAT_VIDEO_VFILTER: u32 = 303;

/// VDPAU hardware video chroma (`VLC_CODEC_VDPAU_VIDEO` = `VLC_FOURCC('V','D','V','Y')`).
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VDVY");

/// Video context type identifier (`enum vlc_video_context_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoContextType {
    /// No hardware context.
    #[default]
    None,
    /// VDPAU video context (`VLC_VIDEO_CONTEXT_VDPAU`).
    Vdpau,
    /// Any other backend video context type.
    Other(u32),
}

/// Reference-counted video context (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcVideoContext {
    context_type: VlcVideoContextType,
}

impl VlcVideoContext {
    /// Creates a new video context with the given backend type.
    pub fn new(context_type: VlcVideoContextType) -> Arc<Self> {
        Arc::new(Self { context_type })
    }

    /// Returns the video context type (`vlc_video_context_GetType`).
    pub const fn context_type(&self) -> VlcVideoContextType {
        self.context_type
    }

    /// Increments the reference count (`vlc_video_context_Hold`).
    pub fn hold(this: &Arc<Self>) -> Arc<Self> {
        Arc::clone(this)
    }
}

/// VDPAU video mixer picture structure (`VdpVideoMixerPictureStructure`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpVideoMixerPictureStructure {
    /// Full progressive/interleaved frame (`VDP_VIDEO_MIXER_PICTURE_STRUCTURE_FRAME`).
    #[default]
    Frame,
    /// Top field (`VDP_VIDEO_MIXER_PICTURE_STRUCTURE_TOP_FIELD`).
    TopField,
    /// Bottom field (`VDP_VIDEO_MIXER_PICTURE_STRUCTURE_BOTTOM_FIELD`).
    BottomField,
}

/// VDPAU color-adjustment procamp parameters (`VdpProcamp`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VdpProcamp {
    pub struct_version: u32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
}

impl Default for VdpProcamp {
    fn default() -> Self {
        Self {
            struct_version: 0,
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            hue: 0.0,
        }
    }
}

/// Shared VDPAU video surface frame (`vlc_vdp_video_frame_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVdpVideoFrame {
    /// Underlying `VdpVideoSurface` handle.
    pub surface: u32,
}

impl VlcVdpVideoFrame {
    /// Creates a new shared VDPAU video surface frame.
    pub fn new(surface: u32) -> Arc<Self> {
        Arc::new(Self { surface })
    }
}

/// VDPAU video field picture context (`vlc_vdp_video_field_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVdpVideoField {
    pub frame: Arc<VlcVdpVideoFrame>,
    pub structure: VdpVideoMixerPictureStructure,
    pub procamp: VdpProcamp,
    pub sharpen: f32,
}

impl VlcVdpVideoField {
    /// Creates a new VDPAU video field context wrapping a shared surface frame.
    pub fn new(frame: Arc<VlcVdpVideoFrame>, structure: VdpVideoMixerPictureStructure) -> Self {
        Self {
            frame,
            structure,
            procamp: VdpProcamp::default(),
            sharpen: 0.0,
        }
    }

    /// Performs a shallow copy (`vlc_vdp_video_copy`), sharing the underlying
    /// `VlcVdpVideoFrame` reference.
    pub fn shallow_copy(&self) -> Self {
        Self {
            frame: Arc::clone(&self.frame),
            structure: self.structure,
            procamp: self.procamp,
            sharpen: self.sharpen,
        }
    }
}

/// Video format description (`video_format_t` subset used by filter negotiation).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub orientation: u32,
    pub multiview_mode: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_VDPAU_VIDEO,
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: 1,
            orientation: 0,
            multiview_mode: 0,
        }
    }
}

impl VideoFormat {
    /// Checks whether two video formats are similar (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.chroma != other.chroma {
            return false;
        }
        if self.width != other.width
            || self.height != other.height
            || self.visible_width != other.visible_width
            || self.visible_height != other.visible_height
            || self.x_offset != other.x_offset
            || self.y_offset != other.y_offset
        {
            return false;
        }
        if u64::from(self.sar_num) * u64::from(other.sar_den)
            != u64::from(other.sar_num) * u64::from(self.sar_den)
        {
            return false;
        }
        if self.orientation != other.orientation || self.multiview_mode != other.multiview_mode {
            return false;
        }
        true
    }
}

/// Picture representation (`picture_t` subset used by VDPAU deinterlacing).
#[derive(Debug, Clone, PartialEq)]
pub struct VdpauPicture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_still: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
    pub context: Option<VlcVdpVideoField>,
    pub next: Option<Box<VdpauPicture>>,
}

impl VdpauPicture {
    /// Allocates a new picture from a format (`picture_NewFromFormat`).
    pub fn from_format(format: &VideoFormat) -> Self {
        Self {
            format: format.clone(),
            date: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
            context: None,
            next: None,
        }
    }

    /// Copies timing and interlacing properties from `src` (`picture_CopyProperties`).
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.date = src.date;
        self.b_force = src.b_force;
        self.b_still = src.b_still;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.i_nb_fields = src.i_nb_fields;
    }

    /// Returns `true` if this picture already has chained pictures (`picture_HasChainedPics`).
    pub const fn has_chained_pics(&self) -> bool {
        self.next.is_some()
    }

    /// Appends `dst` to the end of the picture chain (`vlc_picture_chain_AppendChain`).
    pub fn append_chain(&mut self, dst: VdpauPicture) {
        let mut tail = self;
        while tail.next.is_some() {
            tail = tail.next.as_deref_mut().expect("checked is_some");
        }
        tail.next = Some(Box::new(dst));
    }

    /// Collects the picture chain into a `Vec` in presentation order.
    pub fn into_chain_vec(self) -> Vec<VdpauPicture> {
        let mut out = Vec::new();
        let mut cur = Some(self);
        while let Some(mut pic) = cur {
            let next = pic.next.take().map(|b| *b);
            out.push(pic);
            cur = next;
        }
        out
    }
}

/// Converts a sample count and sample rate to ticks (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    (CLOCK_FREQ as i128 * samples as i128 / samp_rate as i128) as VlcTick
}

/// Internal filter state (`filter_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FilterSys {
    pub last_pts: VlcTick,
}

impl Default for FilterSys {
    fn default() -> Self {
        Self {
            last_pts: VLC_TICK_INVALID,
        }
    }
}

/// VDPAU deinterlacing filter (`filter_t` + `filter_ops`).
#[derive(Debug, Clone)]
pub struct VdpauDeinterlaceFilter {
    pub sys: FilterSys,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_in: Option<Arc<VlcVideoContext>>,
    pub vctx_out: Option<Arc<VlcVideoContext>>,
}

impl VdpauDeinterlaceFilter {
    /// Opens and validates the VDPAU deinterlacing filter (`Open`).
    ///
    /// Requires a `Vdpau` input video context, `VLC_CODEC_VDPAU_VIDEO` input
    /// chroma, and similar input/output video formats. On success, doubles the
    /// output frame rate and retains a reference to `vctx_in` as `vctx_out`.
    pub fn open(
        fmt_in: VideoFormat,
        mut fmt_out: VideoFormat,
        vctx_in: Option<Arc<VlcVideoContext>>,
    ) -> VlcResult<Self> {
        let Some(ref vctx) = vctx_in else {
            return Err(VlcError::Generic("missing input video context".into()));
        };
        if vctx.context_type() != VlcVideoContextType::Vdpau {
            return Err(VlcError::Generic("input video context is not VDPAU".into()));
        }
        if fmt_in.chroma != VLC_CODEC_VDPAU_VIDEO {
            return Err(VlcError::Generic("input chroma is not VLC_CODEC_VDPAU_VIDEO".into()));
        }
        if !fmt_in.is_similar(&fmt_out) {
            return Err(VlcError::Generic("input and output formats are not similar".into()));
        }

        // NOTE: Only weave and bob are mandatory for the hardware to implement.
        // The other modes and IVTC should be checked.
        let vctx_out = Some(VlcVideoContext::hold(vctx));
        fmt_out.frame_rate = fmt_out.frame_rate.saturating_mul(2);

        Ok(Self {
            sys: FilterSys {
                last_pts: VLC_TICK_INVALID,
            },
            fmt_in,
            fmt_out,
            vctx_in,
            vctx_out,
        })
    }

    /// Deinterlaces a single VDPAU frame picture into two chained progressive field
    /// pictures (`Deinterlace`).
    ///
    /// If `src` lacks a VDPAU field context or is already a single field
    /// (`TopField` or `BottomField`), `src` is returned unchanged.
    pub fn deinterlace(&mut self, mut src: VdpauPicture) -> VdpauPicture {
        let last_pts = self.sys.last_pts;
        self.sys.last_pts = src.date;

        let Some(src_structure) = src.context.as_ref().map(|f| f.structure) else {
            return src;
        };
        if src_structure != VdpVideoMixerPictureStructure::Frame {
            // Cannot deinterlace twice.
            return src;
        }

        let mut dst = VdpauPicture::from_format(&src.format);
        let mut f2 = match src.context.as_ref() {
            Some(f1) => f1.shallow_copy(),
            None => return src,
        };

        dst.copy_properties_from(&src);

        if last_pts != VLC_TICK_INVALID {
            let interpolated = (3_i128 * i128::from(src.date) - i128::from(last_pts)) / 2;
            dst.date = interpolated.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as VlcTick;
        } else if self.fmt_in.frame_rate != 0 {
            dst.date = src.date.saturating_add(vlc_tick_from_samples(
                i64::from(self.fmt_in.frame_rate_base),
                self.fmt_in.frame_rate,
            ));
        }

        dst.b_top_field_first = !src.b_top_field_first;
        dst.i_nb_fields = 1;
        src.i_nb_fields = 1;

        assert!(!src.has_chained_pics());

        let (first_structure, second_structure) = if src.b_progressive || src.b_top_field_first {
            (
                VdpVideoMixerPictureStructure::TopField,
                VdpVideoMixerPictureStructure::BottomField,
            )
        } else {
            (
                VdpVideoMixerPictureStructure::BottomField,
                VdpVideoMixerPictureStructure::TopField,
            )
        };

        if let Some(ref mut f1) = src.context {
            f1.structure = first_structure;
        }
        f2.structure = second_structure;
        dst.context = Some(f2);

        src.b_progressive = true;
        dst.b_progressive = true;
        src.append_chain(dst);
        src
    }

    /// Resets the stored previous PTS (`Flush`).
    pub fn flush(&mut self) {
        self.sys.last_pts = VLC_TICK_INVALID;
    }

    /// Releases the output video context and closes the filter (`Close`).
    pub fn close(&mut self) {
        self.vctx_out.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_vdpau_format(frame_rate: u32, frame_rate_base: u32) -> VideoFormat {
        VideoFormat {
            chroma: VLC_CODEC_VDPAU_VIDEO,
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            frame_rate,
            frame_rate_base,
            ..VideoFormat::default()
        }
    }

    fn make_frame_picture(fmt: &VideoFormat, date: VlcTick, tff: bool, surface: u32) -> VdpauPicture {
        let mut pic = VdpauPicture::from_format(fmt);
        pic.date = date;
        pic.b_top_field_first = tff;
        pic.b_progressive = false;
        pic.i_nb_fields = 2;
        pic.context = Some(VlcVdpVideoField::new(
            VlcVdpVideoFrame::new(surface),
            VdpVideoMixerPictureStructure::Frame,
        ));
        pic
    }

    #[test]
    fn open_validates_context_chroma_and_doubles_fps() {
        let fmt_in = make_vdpau_format(30000, 1001);
        let fmt_out = fmt_in.clone();

        // Missing or wrong context fails.
        assert!(VdpauDeinterlaceFilter::open(fmt_in.clone(), fmt_out.clone(), None).is_err());
        let non_vdpau = VlcVideoContext::new(VlcVideoContextType::None);
        assert!(VdpauDeinterlaceFilter::open(fmt_in.clone(), fmt_out.clone(), Some(non_vdpau)).is_err());

        // Wrong chroma fails.
        let vdpau_ctx = VlcVideoContext::new(VlcVideoContextType::Vdpau);
        let mut bad_chroma = fmt_in.clone();
        bad_chroma.chroma = VlcFourcc::from_bytes(*b"I420");
        assert!(VdpauDeinterlaceFilter::open(bad_chroma.clone(), bad_chroma, Some(Arc::clone(&vdpau_ctx))).is_err());

        // Valid open doubles output frame rate and holds vctx_out.
        let mut filter = VdpauDeinterlaceFilter::open(fmt_in, fmt_out, Some(Arc::clone(&vdpau_ctx)))
            .expect("valid VDPAU filter should open");
        assert_eq!(filter.fmt_out.frame_rate, 60000);
        assert_eq!(filter.sys.last_pts, VLC_TICK_INVALID);
        assert_eq!(Arc::strong_count(&vdpau_ctx), 3);
        filter.close();
        assert!(filter.vctx_out.is_none());
        assert_eq!(Arc::strong_count(&vdpau_ctx), 2);
        drop(filter);
        assert_eq!(Arc::strong_count(&vdpau_ctx), 1);
    }

    #[test]
    fn deinterlace_splits_frame_interpolates_pts_and_flushes() {
        let fmt = make_vdpau_format(25, 1);
        let vdpau_ctx = VlcVideoContext::new(VlcVideoContextType::Vdpau);
        let mut filter = VdpauDeinterlaceFilter::open(fmt.clone(), fmt.clone(), Some(vdpau_ctx))
            .expect("open succeeds");

        // First frame (last_pts == VLC_TICK_INVALID): uses frame_rate_base / frame_rate = 40ms.
        let pic1 = make_frame_picture(&fmt, vlc_tick_from_ms(100), true, 42);
        let chain1 = filter.deinterlace(pic1).into_chain_vec();
        assert_eq!(chain1.len(), 2);
        assert_eq!(chain1[0].date, vlc_tick_from_ms(100));
        assert_eq!(chain1[1].date, vlc_tick_from_ms(140));
        assert_eq!(chain1[0].i_nb_fields, 1);
        assert_eq!(chain1[1].i_nb_fields, 1);
        assert!(chain1[0].b_progressive && chain1[1].b_progressive);
        assert!(chain1[0].b_top_field_first);
        assert!(!chain1[1].b_top_field_first);
        assert_eq!(
            chain1[0].context.as_ref().unwrap().structure,
            VdpVideoMixerPictureStructure::TopField
        );
        assert_eq!(
            chain1[1].context.as_ref().unwrap().structure,
            VdpVideoMixerPictureStructure::BottomField
        );
        assert_eq!(
            chain1[0].context.as_ref().unwrap().frame.surface,
            chain1[1].context.as_ref().unwrap().frame.surface
        );

        // Second frame (last_pts = 100ms, src.date = 140ms): dst.date = (3*140 - 100)/2 = 160ms.
        let pic2 = make_frame_picture(&fmt, vlc_tick_from_ms(140), false, 43);
        let chain2 = filter.deinterlace(pic2).into_chain_vec();
        assert_eq!(chain2.len(), 2);
        assert_eq!(chain2[1].date, vlc_tick_from_ms(160));
        assert_eq!(
            chain2[0].context.as_ref().unwrap().structure,
            VdpVideoMixerPictureStructure::BottomField
        );
        assert_eq!(
            chain2[1].context.as_ref().unwrap().structure,
            VdpVideoMixerPictureStructure::TopField
        );

        // Flush resets last_pts.
        filter.flush();
        assert_eq!(filter.sys.last_pts, VLC_TICK_INVALID);
    }

    #[test]
    fn deinterlace_skips_non_frame_or_missing_context() {
        let fmt = make_vdpau_format(30, 1);
        let vdpau_ctx = VlcVideoContext::new(VlcVideoContextType::Vdpau);
        let mut filter = VdpauDeinterlaceFilter::open(fmt.clone(), fmt.clone(), Some(vdpau_ctx))
            .expect("open succeeds");

        // Picture without context is returned unmodified without chaining.
        let mut no_ctx = VdpauPicture::from_format(&fmt);
        no_ctx.date = vlc_tick_from_ms(50);
        let out_no_ctx = filter.deinterlace(no_ctx);
        assert!(!out_no_ctx.has_chained_pics());
        assert_eq!(filter.sys.last_pts, vlc_tick_from_ms(50));

        // Already-split field picture is not deinterlaced twice.
        let mut field_pic = make_frame_picture(&fmt, vlc_tick_from_ms(90), true, 7);
        field_pic.context.as_mut().unwrap().structure = VdpVideoMixerPictureStructure::TopField;
        let out_field = filter.deinterlace(field_pic);
        assert!(!out_field.has_chained_pics());
        assert_eq!(
            out_field.context.as_ref().unwrap().structure,
            VdpVideoMixerPictureStructure::TopField
        );
    }
}
