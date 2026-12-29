//! Pure-Rust port of `videolan/vlc` `include/vlc_subpicture.h`.
//!
//! Upstream provenance:
//! - Source: `include/vlc_subpicture.h` from `videolan/vlc`
//! - Copyright (C) 1999 - 2009 VLC authors and VideoLAN
//! - Authors: Vincent Seguin, Samuel Hocevar, Olivier Aubert
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Subpictures are graphics and text overlays (subtitles, OSD) rendered on top
//! of decoded video frames.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

// ============================================================================
// Text & Alignment Flags
// ============================================================================

/// Render background under text only.
pub const VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG: u32 = 1 << 4;
/// Decoder sends row/column grid-based output.
pub const VLC_SUBPIC_TEXT_FLAG_GRID_MODE: u32 = 1 << 5;
/// Do not try to balance wrapped text lines.
pub const VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED: u32 = 1 << 6;
/// Mark the subpicture region as a text region.
pub const VLC_SUBPIC_TEXT_FLAG_IS_TEXT: u32 = 1 << 7;

/// Align region to the left edge.
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
/// Align region to the right edge.
pub const SUBPICTURE_ALIGN_RIGHT: u32 = 0x2;
/// Align region to the top edge.
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;
/// Align region to the bottom edge.
pub const SUBPICTURE_ALIGN_BOTTOM: u32 = 0x8;
/// Bitmask of all subpicture alignment flags.
pub const SUBPICTURE_ALIGN_MASK: u32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// Default opaque alpha value (`0xff`).
pub const SUBPICTURE_ALPHA_OPAQUE: i32 = 0xff;

/// Common pixel chromas used by subpictures and OSD blending.
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

// ============================================================================
// Self-Contained Supporting Media Primitives
// ============================================================================

/// Minimal video format descriptor (`video_format_t`) for subpicture regions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

impl VideoFormat {
    /// Creates a new `VideoFormat` with matching coded and visible dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }

    /// Returns bytes per pixel for packed 4-channel subpicture chromas, if known.
    pub fn packed_bpp(&self) -> Option<usize> {
        if matches!(
            self.chroma,
            VLC_CODEC_RGBA | VLC_CODEC_BGRA | VLC_CODEC_ARGB | VLC_CODEC_YUVA
        ) {
            Some(4)
        } else {
            None
        }
    }
}

/// Video palette (`video_palette_t`) used in DVD/SPU highlight regions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPalette {
    /// Palette entries in `[Y, U, V, A]` or `[R, G, B, A]` format.
    pub entries: Vec<[u8; 4]>,
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl VideoPalette {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_entries(entries: Vec<[u8; 4]>) -> Self {
        Self { entries }
    }
}

/// Subtitle text segment (`text_segment_t`) carrying text and optional styling.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextSegment {
    pub text: String,
    pub style_name: Option<String>,
    pub font_size: Option<u32>,
    pub color: Option<u32>,
}

impl TextSegment {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style_name: None,
            font_size: None,
            color: None,
        }
    }
}

/// Display placement rectangle (`vout_display_place_t`) in display coordinates.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl VoutDisplayPlace {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Self-contained picture buffer (`picture_t`) backing subpicture regions and blend targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub data: Vec<u8>,
    pub pitch: usize,
    pub date: VlcTick,
}

impl Picture {
    /// Allocates a zero-initialized picture buffer for a packed format.
    pub fn new(format: VideoFormat) -> VlcResult<Self> {
        let bpp = format.packed_bpp().unwrap_or(4);
        let pitch = (format.width as usize)
            .checked_mul(bpp)
            .ok_or(VlcError::InvalidArg("picture width overflow".into()))?;
        let total_bytes = pitch
            .checked_mul(format.height as usize)
            .ok_or(VlcError::InvalidArg("picture height overflow".into()))?;
        Ok(Self {
            format,
            data: vec![0u8; total_bytes],
            pitch,
            date: VLC_TICK_INVALID,
        })
    }

    /// Creates a picture from an existing pixel buffer, validating minimum byte size.
    pub fn from_raw(format: VideoFormat, data: Vec<u8>, pitch: usize) -> VlcResult<Self> {
        let required = pitch
            .checked_mul(format.height as usize)
            .ok_or(VlcError::InvalidArg("picture dimensions overflow".into()))?;
        if data.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "picture buffer too small: got {}, need {required}",
                data.len()
            )));
        }
        Ok(Self {
            format,
            data,
            pitch,
            date: VLC_TICK_INVALID,
        })
    }
}

/// Subpicture blender state (`vlc_blender_t` / `filter_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcBlender {
    pub enabled: bool,
    pub global_alpha: i32,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
}

impl Default for VlcBlender {
    fn default() -> Self {
        Self {
            enabled: true,
            global_alpha: SUBPICTURE_ALPHA_OPAQUE,
            fmt_in: VideoFormat::default(),
            fmt_out: VideoFormat::default(),
        }
    }
}

impl VlcBlender {
    pub fn new(fmt_in: VideoFormat, fmt_out: VideoFormat) -> Self {
        Self {
            enabled: true,
            global_alpha: SUBPICTURE_ALPHA_OPAQUE,
            fmt_in,
            fmt_out,
        }
    }
}

// ============================================================================
// Subpicture Region & Highlight
// ============================================================================

/// Video subtitle region (`subpicture_region_t`).
///
/// A subtitle region is defined by a picture (graphic) or text segments and
/// its rendering coordinates. Subpictures contain a list of regions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    /// Format of the picture.
    pub fmt: VideoFormat,
    /// Picture comprising this region (reference-counted).
    pub p_picture: Option<Arc<Picture>>,

    /// Position is absolute in the movie.
    pub b_absolute: bool,
    /// Position the region in the window.
    pub b_in_window: bool,
    /// Horizontal position of region, relative to alignment.
    pub i_x: i32,
    /// Vertical position of region, relative to alignment.
    pub i_y: i32,
    /// Alignment flags (`SUBPICTURE_ALIGN_*`).
    pub i_align: u32,
    /// Region transparency (`0..=255`, where `255` is opaque).
    pub i_alpha: i32,

    /// Subtitle text made of a list of segments (`p_text`).
    pub p_text: Vec<TextSegment>,
    /// Text flags (`VLC_SUBPIC_TEXT_FLAG_*` and `SUBPICTURE_ALIGN_*`).
    pub text_flags: u32,
    /// Horizontal rendering/cropping target/limit.
    pub i_max_width: i32,
    /// Vertical rendering/cropping target/limit.
    pub i_max_height: i32,
}

impl SubpictureRegion {
    /// Creates a new graphic subpicture region (`subpicture_region_New`).
    pub fn new(fmt: &VideoFormat) -> Self {
        Self {
            fmt: fmt.clone(),
            p_picture: None,
            b_absolute: false,
            b_in_window: false,
            i_x: 0,
            i_y: 0,
            i_align: 0,
            i_alpha: SUBPICTURE_ALPHA_OPAQUE,
            p_text: Vec::new(),
            text_flags: 0,
            i_max_width: 0,
            i_max_height: 0,
        }
    }

    /// Creates a new text subpicture region (`subpicture_region_NewText`).
    pub fn new_text() -> Self {
        let mut region = Self::new(&VideoFormat::default());
        region.text_flags = VLC_SUBPIC_TEXT_FLAG_IS_TEXT;
        region
    }

    /// Creates a subpicture region wrapping a picture (`subpicture_region_ForPicture`).
    ///
    /// Adds a shared reference (`Arc`) to the picture.
    pub fn for_picture(pic: Arc<Picture>) -> Self {
        let mut region = Self::new(&pic.format);
        region.p_picture = Some(pic);
        region
    }

    /// Tells whether the region is a text-based region (`subpicture_region_IsText`).
    pub const fn is_text(&self) -> bool {
        (self.text_flags & VLC_SUBPIC_TEXT_FLAG_IS_TEXT) != 0
    }

    /// Returns masked alignment flags (`self.i_align & SUBPICTURE_ALIGN_MASK`).
    pub const fn alignment(&self) -> u32 {
        self.i_align & SUBPICTURE_ALIGN_MASK
    }
}

/// Ordered collection of subpicture regions (`vlc_spu_regions`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSpuRegions {
    items: Vec<SubpictureRegion>,
}

impl VlcSpuRegions {
    /// Initializes an empty region list (`vlc_spu_regions_init`).
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Resets the region list to empty (`vlc_spu_regions_init` / `vlc_spu_regions_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Appends a region to the end of the list (`vlc_spu_regions_push`).
    pub fn push(&mut self, region: SubpictureRegion) {
        self.items.push(region);
    }

    /// Returns `true` if there are no regions (`vlc_spu_regions_is_empty`).
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the number of regions.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns the first region or `None` (`vlc_spu_regions_first_or_null`).
    pub fn first_or_null(&self) -> Option<&SubpictureRegion> {
        self.items.first()
    }

    /// Removes and returns the region at `index` (`vlc_spu_regions_remove`).
    pub fn remove(&mut self, index: usize) -> Option<SubpictureRegion> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    /// Iterates immutably over regions (`vlc_spu_regions_foreach_const`).
    pub fn iter(&self) -> std::slice::Iter<'_, SubpictureRegion> {
        self.items.iter()
    }

    /// Iterates mutably over regions (`vlc_spu_regions_foreach`).
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, SubpictureRegion> {
        self.items.iter_mut()
    }

    /// Provides slice access to all regions.
    pub fn as_slice(&self) -> &[SubpictureRegion] {
        &self.items
    }
}

impl IntoIterator for VlcSpuRegions {
    type Item = SubpictureRegion;
    type IntoIter = std::vec::IntoIter<SubpictureRegion>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

/// Interactive DVD/SPU highlight box and palette (`vlc_spu_highlight_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: VideoPalette,
}

// ============================================================================
// Subpicture Updater & Rendered Representation
// ============================================================================

/// Snapshot of source/destination video geometry passed to `vlc_spu_updater_ops`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSpuUpdaterFormatState {
    /// Source video format of the video under the SPU.
    pub video_src: Option<VideoFormat>,
    /// Scaled video format of the video under the SPU.
    pub video_dst: Option<VideoFormat>,
    pub display_width: u32,
    pub display_height: u32,
}

/// Configuration passed to [`VlcSpuUpdaterOps::update`] (`vlc_spu_updater_configuration`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSpuUpdaterConfig {
    pub current: VlcSpuUpdaterFormatState,
    pub previous: VlcSpuUpdaterFormatState,
    /// Timestamp when the SPU will be displayed, between `i_start` and `i_stop`.
    pub pts: VlcTick,
}

/// Subpicture updater operation virtual table (`vlc_spu_updater_ops`).
pub trait VlcSpuUpdaterOps: Send + Sync {
    /// Mandatory callback creating/updating the subpicture regions for the current video format.
    fn update(&mut self, subpic: &mut Subpicture, config: &VlcSpuUpdaterConfig);

    /// Optional callback for subpicture private data cleanup on destruction.
    fn destroy(&mut self, _subpic: &mut Subpicture) {}
}

/// Subpicture updater wrapper (`subpicture_updater_t`).
pub struct SubpictureUpdater {
    ops: Box<dyn VlcSpuUpdaterOps>,
}

impl SubpictureUpdater {
    pub fn new(ops: impl VlcSpuUpdaterOps + 'static) -> Self {
        Self { ops: Box::new(ops) }
    }

    pub fn from_boxed(ops: Box<dyn VlcSpuUpdaterOps>) -> Self {
        Self { ops }
    }
}

impl fmt::Debug for SubpictureUpdater {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubpictureUpdater").finish_non_exhaustive()
    }
}

/// Rendered subpicture region ready for display blending (`subpicture_region_rendered`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegionRendered {
    /// Picture comprising this region.
    pub p_picture: Arc<Picture>,
    /// Visible area in display coordinates.
    pub place: VoutDisplayPlace,
    /// Transparency (`0..=255`).
    pub i_alpha: i32,
}

/// Render-ready subpicture containing flattened regions (`vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcRenderSubpicture {
    pub regions: Vec<SubpictureRegionRendered>,
    /// Increasing unique sequence number.
    pub i_order: i64,
}

impl VlcRenderSubpicture {
    /// Creates an empty `VlcRenderSubpicture` (`vlc_render_subpicture_New`).
    pub fn new() -> Self {
        Self {
            regions: Vec::new(),
            i_order: 0,
        }
    }

    /// Destroys the render subpicture (`vlc_render_subpicture_Delete`).
    pub fn delete(self) {
        drop(self);
    }
}

// ============================================================================
// Subpicture Core Struct & Operations
// ============================================================================

/// Video subtitle / OSD overlay (`subpicture_t`).
///
/// Any subtitle destined to be displayed by a video output thread is stored in
/// this structure from creation to display.
pub struct Subpicture {
    /// Subpicture channel ID.
    pub i_channel: isize,
    /// Increasing unique order number.
    pub i_order: i64,
    /// Next subtitle to be displayed.
    pub p_next: Option<Box<Subpicture>>,

    /// Region list composing this subtitle.
    pub regions: VlcSpuRegions,

    /// Beginning of display date.
    pub i_start: VlcTick,
    /// End of display date (invalid if `VLC_TICK_INVALID` or `< i_start`).
    pub i_stop: VlcTick,
    /// If true, displayed until the next one appears or `i_stop` (if valid) is reached.
    pub b_ephemer: bool,
    /// Enable fading.
    pub b_fade: bool,
    /// Subtitle with timestamps relative to the video.
    pub b_subtitle: bool,

    /// Original width of the movie.
    pub i_original_picture_width: u32,
    /// Original height of the movie.
    pub i_original_picture_height: u32,
    /// Global transparency (`0..=255`).
    pub i_alpha: i32,

    /// Optional dynamic updater callback handler.
    pub updater: Option<SubpictureUpdater>,

    previous_updater_state: Option<VlcSpuUpdaterFormatState>,
}

impl fmt::Debug for Subpicture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subpicture")
            .field("i_channel", &self.i_channel)
            .field("i_order", &self.i_order)
            .field("regions", &self.regions)
            .field("i_start", &self.i_start)
            .field("i_stop", &self.i_stop)
            .field("b_ephemer", &self.b_ephemer)
            .field("b_fade", &self.b_fade)
            .field("b_subtitle", &self.b_subtitle)
            .field("i_original_picture_width", &self.i_original_picture_width)
            .field("i_original_picture_height", &self.i_original_picture_height)
            .field("i_alpha", &self.i_alpha)
            .field("has_updater", &self.updater.is_some())
            .finish()
    }
}

impl Drop for Subpicture {
    fn drop(&mut self) {
        if let Some(mut updater) = self.updater.take() {
            updater.ops.destroy(self);
        }
    }
}

impl Subpicture {
    /// Creates a new empty subpicture (`subpicture_New`).
    pub fn new(updater: Option<SubpictureUpdater>) -> Self {
        Self {
            i_channel: 0,
            i_order: 0,
            p_next: None,
            regions: VlcSpuRegions::new(),
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
            b_ephemer: false,
            b_fade: false,
            b_subtitle: false,
            i_original_picture_width: 0,
            i_original_picture_height: 0,
            i_alpha: SUBPICTURE_ALPHA_OPAQUE,
            updater,
            previous_updater_state: None,
        }
    }

    /// Destroys the subpicture, running any updater `destroy` hook (`subpicture_Delete`).
    pub fn delete(self) {
        drop(self);
    }

    /// Creates a subpicture having one region in the requested chroma showing `pic`
    /// (`subpicture_NewFromPicture`).
    ///
    /// The input `pic` is copied rather than retained directly inside the returned subpicture.
    pub fn new_from_picture(pic: &Picture, chroma: VlcFourcc) -> VlcResult<Self> {
        let target_chroma = if chroma == VlcFourcc(0) {
            pic.format.chroma
        } else {
            chroma
        };
        if target_chroma != pic.format.chroma {
            return Err(VlcError::Unsupported(format!(
                "chroma conversion from {} to {} is not available",
                pic.format.chroma, target_chroma
            )));
        }

        let copied = Arc::new(pic.clone());
        let mut region = SubpictureRegion::for_picture(copied);
        region.b_absolute = true;

        let mut subpic = Self::new(None);
        subpic.i_original_picture_width = pic.format.visible_width;
        subpic.i_original_picture_height = pic.format.visible_height;
        subpic.regions.push(region);
        Ok(subpic)
    }

    /// Updates the content of a subpicture that has an updater (`subpicture_Update`).
    pub fn update(
        &mut self,
        video_src: Option<&VideoFormat>,
        video_dst: Option<&VideoFormat>,
        display_width: u32,
        display_height: u32,
        pts: VlcTick,
    ) {
        let Some(mut updater) = self.updater.take() else {
            return;
        };

        let current = VlcSpuUpdaterFormatState {
            video_src: video_src.cloned(),
            video_dst: video_dst.cloned(),
            display_width,
            display_height,
        };
        let previous = self.previous_updater_state.clone().unwrap_or_default();
        let config = VlcSpuUpdaterConfig {
            current: current.clone(),
            previous,
            pts,
        };

        updater.ops.update(self, &config);
        self.previous_updater_state = Some(current);
        self.updater = Some(updater);
    }

    /// Returns `true` if `i_stop` is valid (`!= VLC_TICK_INVALID` and `>= i_start`).
    pub const fn is_stop_valid(&self) -> bool {
        self.i_stop != VLC_TICK_INVALID && self.i_stop >= self.i_start
    }

    /// Checks whether this subpicture should be displayed at `pts`.
    pub const fn is_active_at(&self, pts: VlcTick, has_newer_subpic: bool) -> bool {
        if self.i_start == VLC_TICK_INVALID || pts < self.i_start {
            return false;
        }
        if self.is_stop_valid() && pts >= self.i_stop {
            return false;
        }
        if self.b_ephemer {
            !has_newer_subpic
        } else {
            self.is_stop_valid()
        }
    }

    /// Checks all preconditions required by `picture_BlendSubpicture` on a raw `Subpicture`.
    pub fn can_blend_directly(&self) -> bool {
        !self.b_ephemer
            && !self.b_fade
            && self
                .regions
                .iter()
                .all(|r| r.b_absolute && !r.is_text() && r.p_picture.is_some())
    }
}

/// Blends a render-ready subpicture onto a destination picture (`picture_BlendSubpicture`).
///
/// Returns the number of regions successfully blended.
pub fn picture_blend_subpicture(
    dst: &mut Picture,
    blender: Option<&mut VlcBlender>,
    subpic: &VlcRenderSubpicture,
) -> u32 {
    let global_alpha = match blender {
        Some(b) => {
            if !b.enabled {
                return 0;
            }
            b.global_alpha.clamp(0, SUBPICTURE_ALPHA_OPAQUE)
        }
        None => SUBPICTURE_ALPHA_OPAQUE,
    };

    let Some(alpha_channel_idx) = alpha_offset_for_chroma(dst.format.chroma) else {
        return 0;
    };

    let mut blended_count = 0u32;
    for region in &subpic.regions {
        if blend_single_region(dst, region, global_alpha, alpha_channel_idx) {
            blended_count += 1;
        }
    }
    blended_count
}

fn alpha_offset_for_chroma(chroma: VlcFourcc) -> Option<usize> {
    if matches!(chroma, VLC_CODEC_RGBA | VLC_CODEC_BGRA | VLC_CODEC_YUVA) {
        Some(3)
    } else if chroma == VLC_CODEC_ARGB {
        Some(0)
    } else {
        None
    }
}

fn blend_single_region(
    dst: &mut Picture,
    region: &SubpictureRegionRendered,
    global_alpha: i32,
    alpha_idx: usize,
) -> bool {
    let src = &region.p_picture;
    if src.format.chroma != dst.format.chroma {
        return false;
    }

    let reg_alpha = region.i_alpha.clamp(0, SUBPICTURE_ALPHA_OPAQUE);
    let combined_alpha = (reg_alpha * global_alpha + 127) / SUBPICTURE_ALPHA_OPAQUE;
    if combined_alpha <= 0 || region.place.width == 0 || region.place.height == 0 {
        return false;
    }

    let dst_w = dst.format.width as i64;
    let dst_h = dst.format.height as i64;
    let x0 = region.place.x as i64;
    let y0 = region.place.y as i64;
    let x1 = x0 + (region.place.width.min(src.format.width) as i64);
    let y1 = y0 + (region.place.height.min(src.format.height) as i64);

    let clip_x0 = x0.max(0);
    let clip_y0 = y0.max(0);
    let clip_x1 = x1.min(dst_w);
    let clip_y1 = y1.min(dst_h);

    if clip_x0 >= clip_x1 || clip_y0 >= clip_y1 {
        return false;
    }

    for dy in clip_y0..clip_y1 {
        let sy = (dy - y0) as usize;
        let dst_row_start = (dy as usize) * dst.pitch;
        let src_row_start = sy * src.pitch;

        for dx in clip_x0..clip_x1 {
            let sx = (dx - x0) as usize;
            let dst_px = dst_row_start + (dx as usize) * 4;
            let src_px = src_row_start + sx * 4;

            if dst_px + 4 > dst.data.len() || src_px + 4 > src.data.len() {
                return false;
            }

            let src_a = src.data[src_px + alpha_idx] as i32;
            let eff_a = (src_a * combined_alpha + 127) / 255;
            if eff_a == 0 {
                continue;
            }
            let inv_a = 255 - eff_a;

            for c in 0..4 {
                if c == alpha_idx {
                    let dst_a = dst.data[dst_px + c] as i32;
                    let out_a = eff_a + (dst_a * inv_a + 127) / 255;
                    dst.data[dst_px + c] = out_a.clamp(0, 255) as u8;
                } else {
                    let s = src.data[src_px + c] as i32;
                    let d = dst.data[dst_px + c] as i32;
                    let out = (s * eff_a + d * inv_a + 127) / 255;
                    dst.data[dst_px + c] = out.clamp(0, 255) as u8;
                }
            }
        }
    }

    true
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TestUpdater {
        updates: Arc<AtomicUsize>,
        destroys: Arc<AtomicUsize>,
        last_prev_width: Arc<AtomicUsize>,
    }

    impl VlcSpuUpdaterOps for TestUpdater {
        fn update(&mut self, subpic: &mut Subpicture, config: &VlcSpuUpdaterConfig) {
            self.updates.fetch_add(1, Ordering::SeqCst);
            self.last_prev_width
                .store(config.previous.display_width as usize, Ordering::SeqCst);
            let mut region = SubpictureRegion::new_text();
            region
                .p_text
                .push(TextSegment::new(format!("pts={}", config.pts)));
            subpic.regions.clear();
            subpic.regions.push(region);
        }

        fn destroy(&mut self, _subpic: &mut Subpicture) {
            self.destroys.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn flags_and_region_constructors() {
        assert_eq!(VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG, 16);
        assert_eq!(VLC_SUBPIC_TEXT_FLAG_GRID_MODE, 32);
        assert_eq!(VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED, 64);
        assert_eq!(VLC_SUBPIC_TEXT_FLAG_IS_TEXT, 128);
        assert_eq!(SUBPICTURE_ALIGN_MASK, 0x0F);

        let text_reg = SubpictureRegion::new_text();
        assert!(text_reg.is_text());
        assert_eq!(text_reg.i_alpha, SUBPICTURE_ALPHA_OPAQUE);

        let fmt = VideoFormat::new(VLC_CODEC_RGBA, 64, 32);
        let mut gfx_reg = SubpictureRegion::new(&fmt);
        gfx_reg.i_align = SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT | 0x100;
        assert!(!gfx_reg.is_text());
        assert_eq!(
            gfx_reg.alignment(),
            SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT
        );
    }

    #[test]
    fn region_list_and_lifecycle_dates() {
        let mut spu = Subpicture::new(None);
        spu.i_start = vlc_tick_from_sec(10);
        spu.i_stop = vlc_tick_from_sec(15);
        assert!(spu.is_stop_valid());
        assert!(!spu.is_active_at(vlc_tick_from_sec(9), false));
        assert!(spu.is_active_at(vlc_tick_from_sec(12), false));
        assert!(!spu.is_active_at(vlc_tick_from_sec(15), false));

        spu.i_stop = VLC_TICK_INVALID;
        spu.b_ephemer = true;
        assert!(!spu.is_stop_valid());
        assert!(spu.is_active_at(vlc_tick_from_sec(20), false));
        assert!(!spu.is_active_at(vlc_tick_from_sec(20), true));

        spu.regions.push(SubpictureRegion::new_text());
        assert_eq!(spu.regions.len(), 1);
        assert!(!spu.regions.is_empty());
        assert!(spu.regions.first_or_null().is_some());
        assert!(spu.regions.remove(0).is_some());
        assert!(spu.regions.is_empty());
    }

    #[test]
    fn updater_tracks_previous_state_and_destroy_on_drop() {
        let updates = Arc::new(AtomicUsize::new(0));
        let destroys = Arc::new(AtomicUsize::new(0));
        let last_prev_width = Arc::new(AtomicUsize::new(999));

        let updater = SubpictureUpdater::new(TestUpdater {
            updates: Arc::clone(&updates),
            destroys: Arc::clone(&destroys),
            last_prev_width: Arc::clone(&last_prev_width),
        });

        let mut spu = Subpicture::new(Some(updater));
        let src = VideoFormat::new(VLC_CODEC_RGBA, 1920, 1080);

        spu.update(Some(&src), None, 1280, 720, vlc_tick_from_ms(500));
        assert_eq!(updates.load(Ordering::SeqCst), 1);
        assert_eq!(last_prev_width.load(Ordering::SeqCst), 0);
        assert_eq!(spu.regions.len(), 1);

        spu.update(Some(&src), None, 1920, 1080, vlc_tick_from_ms(1000));
        assert_eq!(updates.load(Ordering::SeqCst), 2);
        assert_eq!(last_prev_width.load(Ordering::SeqCst), 1280);

        spu.delete();
        assert_eq!(destroys.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn new_from_picture_and_blend_subpicture() {
        let mut dst = Picture::new(VideoFormat::new(VLC_CODEC_RGBA, 4, 4)).unwrap();
        // Fill dst pixel (1, 1) with opaque blue (0, 0, 255, 255).
        let idx = (4 + 1) * 4;
        dst.data[idx..idx + 4].copy_from_slice(&[0, 0, 255, 255]);

        let mut overlay = Picture::new(VideoFormat::new(VLC_CODEC_RGBA, 2, 2)).unwrap();
        // Top-left pixel of overlay is semi-transparent red (255, 0, 0, 128).
        overlay.data[0..4].copy_from_slice(&[255, 0, 0, 128]);

        let spu = Subpicture::new_from_picture(&overlay, VLC_CODEC_RGBA).unwrap();
        assert!(spu.can_blend_directly());
        assert_eq!(spu.i_original_picture_width, 2);
        assert!(Subpicture::new_from_picture(&overlay, VLC_CODEC_BGRA).is_err());

        let mut render = VlcRenderSubpicture::new();
        render.regions.push(SubpictureRegionRendered {
            p_picture: Arc::new(overlay),
            place: VoutDisplayPlace::new(1, 1, 2, 2),
            i_alpha: SUBPICTURE_ALPHA_OPAQUE,
        });

        let mut blender = VlcBlender::default();
        let blended = picture_blend_subpicture(&mut dst, Some(&mut blender), &render);
        assert_eq!(blended, 1);
        // Red blended ~50% over blue should produce ~128 R, 0 G, ~127 B, 255 A.
        assert!(dst.data[idx] >= 127 && dst.data[idx] <= 129);
        assert_eq!(dst.data[idx + 1], 0);
        assert!(dst.data[idx + 2] >= 126 && dst.data[idx + 2] <= 128);
        assert_eq!(dst.data[idx + 3], 255);
    }
}
