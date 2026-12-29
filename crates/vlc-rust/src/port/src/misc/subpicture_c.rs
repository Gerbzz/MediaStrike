//! Pure-Rust port of `videolan/vlc` `src/misc/subpicture.c`
//! (with companion type/cache declarations from `include/vlc_subpicture.h`
//! and `src/misc/subpicture.h`).
//!
//! Upstream provenance:
//! - Original file: `src/misc/subpicture.c`
//! - Copyright (C) 2010 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of entries in a video palette (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Render background under text only (`VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG`).
pub const VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG: i32 = 1 << 4;
/// Decoder sends row/cols based output (`VLC_SUBPIC_TEXT_FLAG_GRID_MODE`).
pub const VLC_SUBPIC_TEXT_FLAG_GRID_MODE: i32 = 1 << 5;
/// Do not try to balance wrapped text lines (`VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED`).
pub const VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED: i32 = 1 << 6;
/// Mark the subpicture region as a text region (`VLC_SUBPIC_TEXT_FLAG_IS_TEXT`).
pub const VLC_SUBPIC_TEXT_FLAG_IS_TEXT: i32 = 1 << 7;

/// Subpicture region position alignment flags (`SUBPICTURE_ALIGN_*`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: i32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// Palettized YUV chroma (`VLC_CODEC_YUVP`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
/// Palettized RGB chroma (`VLC_CODEC_RGBP`).
pub const VLC_CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");
/// Text subtitle codec FourCC (`VLC_CODEC_TEXT`).
pub const VLC_CODEC_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"TEXT");

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

impl VideoColorPrimaries {
    /// `COLOR_PRIMARIES_SRGB` alias for `COLOR_PRIMARIES_BT709`.
    pub const SRGB: Self = Self::Bt709;
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

impl VideoColorSpace {
    /// `COLOR_SPACE_SRGB` alias for `COLOR_SPACE_BT709`.
    pub const SRGB: Self = Self::Bt709;
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// 256-entry 4-byte RGBA/YUVA palette (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub i_entries: i32,
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            i_entries: 0,
            palette: [[0u8; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub p_palette: Option<Box<VideoPalette>>,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with the given chroma (`video_format_Init`).
    pub fn new(chroma: VlcFourcc) -> Self {
        Self {
            i_chroma: chroma,
            ..Self::default()
        }
    }

    /// Resets the format to zeroed defaults (`video_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }

    /// Returns the sample aspect ratio as a `VlcRational`.
    pub fn sar(&self) -> VlcRational {
        VlcRational::new(self.i_sar_num, self.i_sar_den)
    }
}

/// Planar picture storage (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub i_lines: i32,
    pub i_pitch: i32,
    pub i_pixel_pitch: i32,
    pub i_visible_lines: i32,
    pub i_visible_pitch: i32,
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_still: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub b_multiview_left_eye: bool,
    pub i_nb_fields: u32,
}

impl Picture {
    /// Allocates a `Picture` from a `VideoFormat` (`picture_NewFromFormat`).
    pub fn from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let mut format = fmt.clone();
        if (format.i_chroma == VLC_CODEC_YUVP || format.i_chroma == VLC_CODEC_RGBP)
            && format.p_palette.is_none()
        {
            format.p_palette = Some(Box::new(VideoPalette::default()));
        }

        let bpp = if format.i_chroma == VLC_CODEC_YUVP || format.i_chroma == VLC_CODEC_RGBP {
            1usize
        } else {
            4usize
        };
        let pitch = (format.i_width as usize).saturating_mul(bpp);
        let lines = format.i_height as usize;
        let byte_len = pitch.checked_mul(lines).ok_or(VlcError::NoMem)?;

        let plane = PicturePlane {
            pixels: vec![0u8; byte_len],
            i_lines: i32::try_from(lines).map_err(|_| VlcError::InvalidArg("height overflow".into()))?,
            i_pitch: i32::try_from(pitch).map_err(|_| VlcError::InvalidArg("pitch overflow".into()))?,
            i_pixel_pitch: bpp as i32,
            i_visible_lines: i32::try_from(format.i_visible_height)
                .map_err(|_| VlcError::InvalidArg("visible_height overflow".into()))?,
            i_visible_pitch: i32::try_from((format.i_visible_width as usize).saturating_mul(bpp))
                .map_err(|_| VlcError::InvalidArg("visible_pitch overflow".into()))?,
        };

        Ok(Self {
            format,
            planes: vec![plane],
            date: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: true,
            b_top_field_first: false,
            b_multiview_left_eye: true,
            i_nb_fields: 2,
        })
    }
}

/// Text style metadata (`text_style_t` subset used by `text_segment_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextStyle {
    pub fontname: Option<String>,
    pub monofontname: Option<String>,
    pub i_features: u16,
    pub i_style_flags: u16,
    pub f_font_relsize: f32,
    pub i_font_size: i32,
    pub i_font_color: u32,
    pub i_font_alpha: u8,
}

/// Formatted subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextSegment {
    pub text: Option<String>,
    pub style: Option<TextStyle>,
}

/// Video placement in display coordinates (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Private cache state paired with `SubpictureRegion` (`subpicture_region_private_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubpictureRegionCache {
    pub fmt: VideoFormat,
    pub picture: Option<Arc<Picture>>,
}

/// Video subtitle region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub p_picture: Option<Arc<Picture>>,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub i_x: i32,
    pub i_y: i32,
    pub i_align: i32,
    pub i_alpha: i32,
    pub text_segments: Vec<TextSegment>,
    pub text_flags: i32,
    pub i_max_width: i32,
    pub i_max_height: i32,
    cache: SubpictureRegionCache,
}

impl Default for SubpictureRegion {
    fn default() -> Self {
        Self::new_internal()
    }
}

impl SubpictureRegion {
    fn new_internal() -> Self {
        Self {
            fmt: VideoFormat::default(),
            p_picture: None,
            b_absolute: false,
            b_in_window: false,
            i_x: i32::MAX,
            i_y: i32::MAX,
            i_align: 0,
            i_alpha: 0xff,
            text_segments: Vec::new(),
            text_flags: 0,
            i_max_width: 0,
            i_max_height: 0,
            cache: SubpictureRegionCache::default(),
        }
    }

    /// Tells whether the region is a text-based region (`subpicture_region_IsText`).
    pub const fn is_text(&self) -> bool {
        (self.text_flags & VLC_SUBPIC_TEXT_FLAG_IS_TEXT) != 0
    }
}

/// Rendered region entry (`struct subpicture_region_rendered`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegionRendered {
    pub p_picture: Arc<Picture>,
    pub place: VoutDisplayPlace,
    pub i_alpha: i32,
}

/// Rendered subpicture ready for display (`vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcRenderSubpicture {
    pub regions: Vec<SubpictureRegionRendered>,
    pub i_order: i64,
}

/// Snapshot of video formats and display size passed to a subpicture updater.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSpuUpdaterFormatSnapshot {
    pub video_src: VideoFormat,
    pub video_dst: VideoFormat,
    pub display_width: u32,
    pub display_height: u32,
}

/// Configuration passed to `SubpictureUpdaterOps::update`
/// (`struct vlc_spu_updater_configuration`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSpuUpdaterConfiguration {
    pub current: VlcSpuUpdaterFormatSnapshot,
    pub previous: VlcSpuUpdaterFormatSnapshot,
    pub pts: VlcTick,
}

/// Operations virtual table for dynamic subpicture updates
/// (`struct vlc_spu_updater_ops`).
pub trait SubpictureUpdaterOps: Send + Sync {
    /// Updates the subpicture regions for the current video format and timestamp.
    fn update(&mut self, subpic: &mut Subpicture, cfg: &VlcSpuUpdaterConfiguration);

    /// Optional cleanup hook invoked when the subpicture is destroyed.
    fn destroy(&mut self, _subpic: &mut Subpicture) {}
}

/// Dynamic subpicture updater (`subpicture_updater_t`).
pub struct SubpictureUpdater {
    pub ops: Box<dyn SubpictureUpdaterOps>,
}

/// Core-private previous-update state (`struct subpicture_private_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubpicturePrivate {
    pub src: VideoFormat,
    pub dst: VideoFormat,
    pub display_width: u32,
    pub display_height: u32,
}

/// Video subtitle / OSD subpicture (`subpicture_t`).
#[derive(Default)]
pub struct Subpicture {
    pub i_channel: isize,
    pub i_order: i64,
    pub regions: Vec<SubpictureRegion>,
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
    pub b_fade: bool,
    pub b_subtitle: bool,
    pub i_original_picture_width: u32,
    pub i_original_picture_height: u32,
    pub i_alpha: i32,
    pub updater: Option<SubpictureUpdater>,
    pub private: Option<SubpicturePrivate>,
}

impl Subpicture {
    /// Creates a new subpicture (`subpicture_New`).
    pub fn new(updater: Option<SubpictureUpdater>) -> Self {
        subpicture_new(updater)
    }
}

/// Image conversion abstraction matching `image_HandlerCreate` + `image_Convert`.
pub trait ImageConverter {
    /// Converts `src` from `fmt_in` to `fmt_out`.
    fn convert(
        &mut self,
        src: &Picture,
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
    ) -> VlcResult<Picture>;
}

/// Subpicture blender abstraction matching `filter_ConfigureBlend` + `filter_Blend`.
pub trait SubpictureBlender {
    /// Configures the blender for `dst_width` x `dst_height` and source region `fmt_in`.
    fn configure_blend(
        &mut self,
        dst_width: u32,
        dst_height: u32,
        fmt_in: &VideoFormat,
    ) -> VlcResult<()>;

    /// Blends `src` onto `dst` at `(x, y)` with opacity `alpha`.
    fn blend(
        &mut self,
        dst: &mut Picture,
        x: i32,
        y: i32,
        src: &Picture,
        alpha: i32,
    ) -> VlcResult<()>;

    /// Input chroma configured on the blender (for diagnostic messages).
    fn fmt_in_chroma(&self) -> VlcFourcc;

    /// Output chroma configured on the blender (for diagnostic messages).
    fn fmt_out_chroma(&self) -> VlcFourcc;
}

/// Creates a new empty subpicture (`subpicture_New`).
pub fn subpicture_new(updater: Option<SubpictureUpdater>) -> Subpicture {
    let private = if updater.is_some() {
        Some(SubpicturePrivate {
            src: VideoFormat::new(VlcFourcc(0)),
            dst: VideoFormat::new(VlcFourcc(0)),
            display_width: 0,
            display_height: 0,
        })
    } else {
        None
    };

    Subpicture {
        i_channel: 0,
        i_order: 0,
        regions: Vec::new(),
        i_start: VLC_TICK_INVALID,
        i_stop: VLC_TICK_INVALID,
        b_ephemer: false,
        b_fade: false,
        b_subtitle: false,
        i_original_picture_width: 0,
        i_original_picture_height: 0,
        i_alpha: 0xff,
        updater,
        private,
    }
}

/// Destroys a subpicture, clearing regions and calling `updater.ops.destroy`
/// (`subpicture_Delete`).
pub fn subpicture_delete(mut subpic: Subpicture) {
    vlc_spu_regions_clear(&mut subpic.regions);

    if let Some(mut updater) = subpic.updater.take() {
        updater.ops.destroy(&mut subpic);
    }

    if let Some(mut private) = subpic.private.take() {
        private.src.clean();
        private.dst.clean();
    }
}

/// Creates a new `VlcRenderSubpicture` (`vlc_render_subpicture_New`).
pub fn vlc_render_subpicture_new() -> VlcRenderSubpicture {
    VlcRenderSubpicture {
        regions: Vec::new(),
        i_order: 0,
    }
}

/// Destroys a `VlcRenderSubpicture` (`vlc_render_subpicture_Delete`).
pub fn vlc_render_subpicture_delete(mut subpic: VlcRenderSubpicture) {
    subpic.regions.clear();
}

/// Creates a subpicture having one absolute region in `chroma` converted from `picture`
/// (`subpicture_NewFromPicture`).
pub fn subpicture_new_from_picture(
    converter: &mut dyn ImageConverter,
    picture: &Picture,
    chroma: VlcFourcc,
) -> VlcResult<Subpicture> {
    let fmt_in = &picture.format;
    let mut fmt_out = fmt_in.clone();
    fmt_out.i_chroma = chroma;

    let pip = Arc::new(converter.convert(picture, fmt_in, &fmt_out)?);

    let mut subpic = subpicture_new(None);
    subpic.i_original_picture_width = fmt_out.i_visible_width;
    subpic.i_original_picture_height = fmt_out.i_visible_height;

    let mut region = subpicture_region_for_picture(pip)?;
    region.b_absolute = true;
    region.b_in_window = false;
    region.fmt.i_sar_num = 0;
    region.fmt.i_sar_den = 0;
    region.i_x = 0;
    region.i_y = 0;

    subpic.regions.push(region);
    Ok(subpic)
}

/// Updates the content of a subpicture that has a configured `SubpictureUpdater`
/// (`subpicture_Update`).
pub fn subpicture_update(
    subpicture: &mut Subpicture,
    fmt_src: &VideoFormat,
    fmt_dst: &VideoFormat,
    display_width: u32,
    display_height: u32,
    ts: VlcTick,
) {
    let Some(mut updater) = subpicture.updater.take() else {
        return;
    };
    let mut private = subpicture.private.take().unwrap_or_default();

    let cfg = VlcSpuUpdaterConfiguration {
        current: VlcSpuUpdaterFormatSnapshot {
            video_src: fmt_src.clone(),
            video_dst: fmt_dst.clone(),
            display_width,
            display_height,
        },
        previous: VlcSpuUpdaterFormatSnapshot {
            video_src: private.src.clone(),
            video_dst: private.dst.clone(),
            display_width: private.display_width,
            display_height: private.display_height,
        },
        pts: ts,
    };

    updater.ops.update(subpicture, &cfg);

    private.src.clean();
    private.dst.clean();
    private.src = fmt_src.clone();
    private.dst = fmt_dst.clone();
    private.display_width = display_width;
    private.display_height = display_height;

    subpicture.private = Some(private);
    subpicture.updater = Some(updater);
}

/// Returns the cached video format of `region` (`subpicture_region_cache_GetFormat`).
pub fn subpicture_region_cache_get_format(region: &SubpictureRegion) -> &VideoFormat {
    &region.cache.fmt
}

/// Returns the cached picture of `region`, if any (`subpicture_region_cache_GetPicture`).
pub fn subpicture_region_cache_get_picture(region: &SubpictureRegion) -> Option<&Arc<Picture>> {
    region.cache.picture.as_ref()
}

/// Returns `true` if the region cache contains a valid chroma (`subpicture_region_cache_IsValid`).
pub fn subpicture_region_cache_is_valid(region: &SubpictureRegion) -> bool {
    region.cache.fmt.i_chroma.0 != 0
}

/// Invalidates and clears the region's cached picture and format
/// (`subpicture_region_cache_Invalidate`).
pub fn subpicture_region_cache_invalidate(region: &mut SubpictureRegion) {
    region.cache.picture = None;
    region.cache.fmt.clean();
    region.cache.fmt = VideoFormat::new(VlcFourcc(0));
}

/// Assigns `picture` and its format to `region`'s cache (`subpicture_region_cache_Assign`).
pub fn subpicture_region_cache_assign(
    region: &mut SubpictureRegion,
    picture: Arc<Picture>,
) -> VlcResult<()> {
    region.cache.fmt = picture.format.clone();
    region.cache.picture = Some(picture);
    Ok(())
}

fn apply_default_srgb_colorimetry(fmt: &mut VideoFormat) {
    if fmt.transfer == VideoTransferFunc::Undef {
        fmt.transfer = VideoTransferFunc::Srgb;
    }
    if fmt.primaries == VideoColorPrimaries::Undef {
        fmt.primaries = VideoColorPrimaries::SRGB;
    }
    if fmt.space == VideoColorSpace::Undef {
        fmt.space = VideoColorSpace::SRGB;
    }
    if fmt.color_range == VideoColorRange::Undef {
        fmt.color_range = VideoColorRange::Full;
    }
}

/// Creates a new graphic subpicture region (`subpicture_region_New`).
///
/// Returns `VlcError::InvalidArg` if `fmt.i_chroma == VLC_CODEC_TEXT` or if a non-palettized
/// chroma carries a palette.
pub fn subpicture_region_new(fmt: &VideoFormat) -> VlcResult<SubpictureRegion> {
    if fmt.i_chroma == VLC_CODEC_TEXT {
        return Err(VlcError::InvalidArg(
            "text regions must be created with subpicture_region_new_text".into(),
        ));
    }

    let is_palettized = fmt.i_chroma == VLC_CODEC_YUVP || fmt.i_chroma == VLC_CODEC_RGBP;
    if !is_palettized && fmt.p_palette.is_some() {
        return Err(VlcError::InvalidArg(
            "non-palettized subpicture region format must not have a palette".into(),
        ));
    }

    let mut region = SubpictureRegion::new_internal();
    region.fmt = fmt.clone();
    apply_default_srgb_colorimetry(&mut region.fmt);

    let mut pic = Picture::from_format(&region.fmt)?;
    if is_palettized && pic.format.p_palette.is_none() {
        pic.format.p_palette = Some(Box::new(VideoPalette::default()));
    }
    region.p_picture = Some(Arc::new(pic));

    Ok(region)
}

/// Creates a new text subpicture region (`subpicture_region_NewText`).
pub fn subpicture_region_new_text() -> SubpictureRegion {
    let mut region = SubpictureRegion::new_internal();
    region.text_flags |= VLC_SUBPIC_TEXT_FLAG_IS_TEXT;
    region.fmt = VideoFormat::new(VlcFourcc(0));
    region.fmt.transfer = VideoTransferFunc::Srgb;
    region.fmt.primaries = VideoColorPrimaries::SRGB;
    region.fmt.space = VideoColorSpace::SRGB;
    region.fmt.color_range = VideoColorRange::Full;
    region
}

/// Creates a subpicture region wrapping an existing picture (`subpicture_region_ForPicture`).
pub fn subpicture_region_for_picture(pic: Arc<Picture>) -> VlcResult<SubpictureRegion> {
    let is_palettized =
        pic.format.i_chroma == VLC_CODEC_YUVP || pic.format.i_chroma == VLC_CODEC_RGBP;
    if !is_palettized && pic.format.p_palette.is_some() {
        return Err(VlcError::InvalidArg(
            "non-palettized picture must not have a palette".into(),
        ));
    }

    let mut region = SubpictureRegion::new_internal();
    region.fmt = pic.format.clone();
    if is_palettized && region.fmt.p_palette.is_none() {
        region.fmt.p_palette = Some(Box::new(VideoPalette::default()));
    }
    region.p_picture = Some(pic);

    Ok(region)
}

/// Destroys a subpicture region, invalidating its cache and releasing its resources
/// (`subpicture_region_Delete`).
pub fn subpicture_region_delete(mut region: SubpictureRegion) {
    subpicture_region_cache_invalidate(&mut region);
    region.p_picture = None;
    region.text_segments.clear();
    region.fmt.clean();
}

/// Clears a list of subpicture regions (`vlc_spu_regions_Clear`).
pub fn vlc_spu_regions_clear(regions: &mut Vec<SubpictureRegion>) {
    for region in regions.drain(..) {
        subpicture_region_delete(region);
    }
}

/// Blends all regions of `src` onto `dst` using `blender` (`picture_BlendSubpicture`).
///
/// Returns the number of regions successfully blended.
pub fn picture_blend_subpicture(
    dst: &mut Picture,
    blender: &mut dyn SubpictureBlender,
    src: &VlcRenderSubpicture,
) -> u32 {
    let mut done: u32 = 0;

    for r in &src.regions {
        let cfg_res =
            blender.configure_blend(dst.format.i_width, dst.format.i_height, &r.p_picture.format);
        let blend_res = match cfg_res {
            Ok(()) => blender.blend(dst, r.place.x, r.place.y, &r.p_picture, r.i_alpha),
            Err(e) => Err(e),
        };

        if blend_res.is_ok() {
            done = done.saturating_add(1);
        } else {
            let _in_chroma = blender.fmt_in_chroma();
            let _out_chroma = blender.fmt_out_chroma();
        }
    }

    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct TrackingUpdater {
        updates: Vec<VlcSpuUpdaterConfiguration>,
        destroyed: Arc<AtomicBool>,
    }

    impl SubpictureUpdaterOps for TrackingUpdater {
        fn update(&mut self, subpic: &mut Subpicture, cfg: &VlcSpuUpdaterConfiguration) {
            self.updates.push(cfg.clone());
            subpic.i_alpha = 0x80;
        }

        fn destroy(&mut self, _subpic: &mut Subpicture) {
            self.destroyed.store(true, Ordering::SeqCst);
        }
    }

    struct CopyConverter;

    impl ImageConverter for CopyConverter {
        fn convert(
            &mut self,
            src: &Picture,
            _fmt_in: &VideoFormat,
            fmt_out: &VideoFormat,
        ) -> VlcResult<Picture> {
            let mut out = Picture::from_format(fmt_out)?;
            out.date = src.date;
            Ok(out)
        }
    }

    struct MockBlender {
        fail_on_call: Option<usize>,
        calls: usize,
        in_chroma: VlcFourcc,
        out_chroma: VlcFourcc,
    }

    impl SubpictureBlender for MockBlender {
        fn configure_blend(
            &mut self,
            _dst_width: u32,
            _dst_height: u32,
            fmt_in: &VideoFormat,
        ) -> VlcResult<()> {
            self.in_chroma = fmt_in.i_chroma;
            Ok(())
        }

        fn blend(
            &mut self,
            dst: &mut Picture,
            _x: i32,
            _y: i32,
            _src: &Picture,
            _alpha: i32,
        ) -> VlcResult<()> {
            self.out_chroma = dst.format.i_chroma;
            let idx = self.calls;
            self.calls += 1;
            if self.fail_on_call == Some(idx) {
                return Err(VlcError::Generic("blend failed".into()));
            }
            Ok(())
        }

        fn fmt_in_chroma(&self) -> VlcFourcc {
            self.in_chroma
        }

        fn fmt_out_chroma(&self) -> VlcFourcc {
            self.out_chroma
        }
    }

    #[test]
    fn subpicture_new_defaults_and_destroy_hook() {
        let sub = subpicture_new(None);
        assert_eq!(sub.i_order, 0);
        assert!(!sub.b_fade);
        assert!(!sub.b_subtitle);
        assert_eq!(sub.i_alpha, 0xff);
        assert!(sub.regions.is_empty());
        assert!(sub.private.is_none());

        let destroyed = Arc::new(AtomicBool::new(false));
        let updater = SubpictureUpdater {
            ops: Box::new(TrackingUpdater {
                updates: Vec::new(),
                destroyed: Arc::clone(&destroyed),
            }),
        };
        let mut sub_with_upd = subpicture_new(Some(updater));
        assert!(sub_with_upd.private.is_some());
        sub_with_upd.regions.push(subpicture_region_new_text());
        subpicture_delete(sub_with_upd);
        assert!(destroyed.load(Ordering::SeqCst));
    }

    #[test]
    fn region_creation_colorimetry_palette_and_text_flags() {
        let mut text_fmt = VideoFormat::new(VLC_CODEC_TEXT);
        text_fmt.i_width = 100;
        text_fmt.i_height = 40;
        assert!(subpicture_region_new(&text_fmt).is_err());

        let mut yuvp_fmt = VideoFormat::new(VLC_CODEC_YUVP);
        yuvp_fmt.i_width = 64;
        yuvp_fmt.i_height = 32;
        yuvp_fmt.i_visible_width = 64;
        yuvp_fmt.i_visible_height = 32;

        let region = subpicture_region_new(&yuvp_fmt).expect("YUVP region");
        assert_eq!(region.fmt.transfer, VideoTransferFunc::Srgb);
        assert_eq!(region.fmt.primaries, VideoColorPrimaries::SRGB);
        assert_eq!(region.fmt.space, VideoColorSpace::SRGB);
        assert_eq!(region.fmt.color_range, VideoColorRange::Full);
        assert!(region
            .p_picture
            .as_ref()
            .and_then(|p| p.format.p_palette.as_ref())
            .is_some());
        assert!(!region.is_text());

        let text_region = subpicture_region_new_text();
        assert!(text_region.is_text());
        assert_eq!(text_region.i_x, i32::MAX);
        assert_eq!(text_region.i_y, i32::MAX);
        assert_eq!(text_region.i_alpha, 0xff);
    }

    #[test]
    fn region_cache_assign_and_invalidate() {
        let mut region = subpicture_region_new_text();
        assert!(!subpicture_region_cache_is_valid(&region));
        assert!(subpicture_region_cache_get_picture(&region).is_none());

        let mut fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"));
        fmt.i_width = 16;
        fmt.i_height = 16;
        let pic = Arc::new(Picture::from_format(&fmt).unwrap());

        subpicture_region_cache_assign(&mut region, Arc::clone(&pic)).unwrap();
        assert!(subpicture_region_cache_is_valid(&region));
        assert_eq!(
            subpicture_region_cache_get_format(&region).i_chroma,
            VlcFourcc::from_bytes(*b"RGBA")
        );
        assert!(subpicture_region_cache_get_picture(&region).is_some());

        subpicture_region_cache_invalidate(&mut region);
        assert!(!subpicture_region_cache_is_valid(&region));
        assert!(subpicture_region_cache_get_picture(&region).is_none());
    }

    #[test]
    fn subpicture_update_tracks_previous_and_current() {
        let destroyed = Arc::new(AtomicBool::new(false));
        let updater = SubpictureUpdater {
            ops: Box::new(TrackingUpdater {
                updates: Vec::new(),
                destroyed,
            }),
        };
        let mut sub = subpicture_new(Some(updater));

        let mut src1 = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"));
        src1.i_width = 1280;
        src1.i_height = 720;
        let dst1 = src1.clone();
        subpicture_update(&mut sub, &src1, &dst1, 1280, 720, vlc_tick_from_ms(100));
        assert_eq!(sub.i_alpha, 0x80);
        assert_eq!(sub.private.as_ref().unwrap().display_width, 1280);

        let mut src2 = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"));
        src2.i_width = 1920;
        src2.i_height = 1080;
        let dst2 = src2.clone();
        subpicture_update(&mut sub, &src2, &dst2, 1920, 1080, vlc_tick_from_ms(200));
        let priv_state = sub.private.as_ref().unwrap();
        assert_eq!(priv_state.display_width, 1920);
        assert_eq!(priv_state.display_height, 1080);
        assert_eq!(priv_state.src.i_width, 1920);
    }

    #[test]
    fn new_from_picture_and_blend_subpicture() {
        let mut src_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"));
        src_fmt.i_width = 320;
        src_fmt.i_height = 180;
        src_fmt.i_visible_width = 300;
        src_fmt.i_visible_height = 160;
        src_fmt.i_sar_num = 1;
        src_fmt.i_sar_den = 1;
        let src_pic = Picture::from_format(&src_fmt).unwrap();

        let rgba = VlcFourcc::from_bytes(*b"RGBA");
        let mut conv = CopyConverter;
        let sub = subpicture_new_from_picture(&mut conv, &src_pic, rgba).unwrap();
        assert_eq!(sub.i_original_picture_width, 300);
        assert_eq!(sub.i_original_picture_height, 160);
        assert_eq!(sub.regions.len(), 1);
        let reg = &sub.regions[0];
        assert!(reg.b_absolute);
        assert!(!reg.b_in_window);
        assert_eq!(reg.fmt.i_sar_num, 0);
        assert_eq!(reg.fmt.i_sar_den, 0);
        assert_eq!((reg.i_x, reg.i_y), (0, 0));

        let mut render = vlc_render_subpicture_new();
        let region_pic = Arc::clone(reg.p_picture.as_ref().unwrap());
        render.regions.push(SubpictureRegionRendered {
            p_picture: Arc::clone(&region_pic),
            place: VoutDisplayPlace {
                x: 10,
                y: 20,
                width: 300,
                height: 160,
            },
            i_alpha: 255,
        });
        render.regions.push(SubpictureRegionRendered {
            p_picture: region_pic,
            place: VoutDisplayPlace {
                x: 0,
                y: 0,
                width: 300,
                height: 160,
            },
            i_alpha: 128,
        });

        let mut dst = Picture::from_format(&src_fmt).unwrap();
        let mut blender = MockBlender {
            fail_on_call: Some(1),
            calls: 0,
            in_chroma: VlcFourcc(0),
            out_chroma: VlcFourcc(0),
        };
        let done = picture_blend_subpicture(&mut dst, &mut blender, &render);
        assert_eq!(done, 1);
        vlc_render_subpicture_delete(render);
    }
}
