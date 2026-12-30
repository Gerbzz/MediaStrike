//! Pure-Rust port of `videolan/vlc` `modules/codec/substext.h`
//!
//! Text subtitle subpicture updater definitions and layout/style update logic.
//!
//! Provenance: Ported from `modules/codec/substext.h` (with supporting constants
//! and helpers from `include/vlc_text_style.h`, `include/vlc_subpicture.h`,
//! `src/misc/text_style.c`, and `src/misc/es_format.c`) in `videolan/vlc`.
//!
//! Copyright (C) 2011-2015 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@videolan.org>,
//!          Jean-Baptiste Kempf <jb@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

// ============================================================================
// Updater Region Flags (`enum substext_updater_region_flags_e`)
// ============================================================================

pub const UPDT_REGION_ORIGIN_X_IS_RATIO: u32 = 1 << 0;
pub const UPDT_REGION_ORIGIN_Y_IS_RATIO: u32 = 1 << 1;
pub const UPDT_REGION_EXTENT_X_IS_RATIO: u32 = 1 << 2;
pub const UPDT_REGION_EXTENT_Y_IS_RATIO: u32 = 1 << 3;
pub const UPDT_REGION_IGNORE_BACKGROUND: u32 = 1 << 4;
pub const UPDT_REGION_USES_GRID_COORDINATES: u32 = 1 << 5;
pub const UPDT_REGION_USES_16_9_GRID: u32 = 1 << 6;
pub const UPDT_REGION_FIXED_DONE: u32 = 1 << 31;

// ============================================================================
// Subpicture Alignment & Text Region Flags (`include/vlc_subpicture.h`)
// ============================================================================

pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: u32 = (SUBPICTURE_ALIGN_LEFT
    | SUBPICTURE_ALIGN_RIGHT
    | SUBPICTURE_ALIGN_TOP
    | SUBPICTURE_ALIGN_BOTTOM) as u32;

/// Render background under text only.
pub const VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG: u32 = 1 << 4;
/// Decoder sends row/col grid-based output.
pub const VLC_SUBPIC_TEXT_FLAG_GRID_MODE: u32 = 1 << 5;
/// Do not try to balance wrapped text lines.
pub const VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED: u32 = 1 << 6;
/// Mark the subpicture region as a text region.
pub const VLC_SUBPIC_TEXT_FLAG_IS_TEXT: u32 = 1 << 7;

// ============================================================================
// Text Style Constants (`include/vlc_text_style.h`)
// ============================================================================

pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

pub const STYLE_NO_DEFAULTS: u16 = 0x0;
pub const STYLE_FULLY_SET: u16 = 0xFFFF;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u16 = 1 << 1;
pub const STYLE_HAS_FLAGS: u16 = 1 << 2;
pub const STYLE_HAS_OUTLINE_COLOR: u16 = 1 << 3;
pub const STYLE_HAS_OUTLINE_ALPHA: u16 = 1 << 4;
pub const STYLE_HAS_SHADOW_COLOR: u16 = 1 << 5;
pub const STYLE_HAS_SHADOW_ALPHA: u16 = 1 << 6;
pub const STYLE_HAS_BACKGROUND_COLOR: u16 = 1 << 7;
pub const STYLE_HAS_BACKGROUND_ALPHA: u16 = 1 << 8;
pub const STYLE_HAS_WRAP_INFO: u16 = 1 << 9;
pub const STYLE_HAS_BLENDING_MODE: u16 = 1 << 10;

pub const STYLE_BOLD: u16 = 1 << 0;
pub const STYLE_ITALIC: u16 = 1 << 1;
pub const STYLE_OUTLINE: u16 = 1 << 2;
pub const STYLE_SHADOW: u16 = 1 << 3;
pub const STYLE_BACKGROUND: u16 = 1 << 4;
pub const STYLE_UNDERLINE: u16 = 1 << 5;
pub const STYLE_STRIKEOUT: u16 = 1 << 6;
pub const STYLE_HALFWIDTH: u16 = 1 << 7;
pub const STYLE_MONOSPACED: u16 = 1 << 8;
pub const STYLE_DOUBLEWIDTH: u16 = 1 << 9;
pub const STYLE_BLINK_FOREGROUND: u16 = 1 << 10;
pub const STYLE_BLINK_BACKGROUND: u16 = 1 << 11;

pub const STYLE_DEFAULT_FONT_SIZE: i32 = 20;
pub const STYLE_DEFAULT_REL_FONT_SIZE: f32 = 6.25;

// ============================================================================
// Supporting Text Style, Video Format, and Subpicture Types
// ============================================================================

/// Line breaking policy (`text_style_t::e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StyleWrapInfo {
    #[default]
    Default = 0,
    Char = 1,
    None = 2,
}

/// Blending mode (`text_style_t::e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StyleBlendingMode {
    #[default]
    Default = 0,
    Transparent = 1,
}

/// Text formatting style (`text_style_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub fontname: Option<String>,
    pub monofontname: Option<String>,
    pub features: u16,
    pub style_flags: u16,

    pub font_relsize: f32,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub spacing: i32,

    pub outline_color: u32,
    pub outline_alpha: u8,
    pub outline_width: i32,

    pub shadow_color: u32,
    pub shadow_alpha: u8,
    pub shadow_width: i32,

    pub background_color: u32,
    pub background_alpha: u8,

    pub wrap_info: StyleWrapInfo,
    pub blending_mode: StyleBlendingMode,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::create(STYLE_NO_DEFAULTS)
    }
}

impl TextStyle {
    /// Creates a style initialized with VLC sensible defaults (`text_style_New`).
    pub fn new() -> Self {
        Self::create(STYLE_FULLY_SET)
    }

    /// Creates a style (`text_style_Create`).
    ///
    /// Pass `STYLE_NO_DEFAULTS` for zeroed fields, or `STYLE_FULLY_SET` (any non-zero
    /// value) for VLC's standard defaults.
    pub fn create(defaults: u16) -> Self {
        if defaults == STYLE_NO_DEFAULTS {
            Self {
                fontname: None,
                monofontname: None,
                features: 0,
                style_flags: 0,
                font_relsize: 0.0,
                font_size: 0,
                font_color: 0,
                font_alpha: 0,
                spacing: 0,
                outline_color: 0,
                outline_alpha: 0,
                outline_width: 0,
                shadow_color: 0,
                shadow_alpha: 0,
                shadow_width: 0,
                background_color: 0,
                background_alpha: 0,
                wrap_info: StyleWrapInfo::Default,
                blending_mode: StyleBlendingMode::Default,
            }
        } else {
            Self {
                fontname: None,
                monofontname: None,
                features: STYLE_FULLY_SET,
                style_flags: STYLE_OUTLINE,
                font_relsize: STYLE_DEFAULT_REL_FONT_SIZE,
                font_size: STYLE_DEFAULT_FONT_SIZE,
                font_color: 0x00FF_FFFF,
                font_alpha: STYLE_ALPHA_OPAQUE,
                spacing: -1,
                outline_color: 0x0000_0000,
                outline_alpha: STYLE_ALPHA_OPAQUE,
                outline_width: 1,
                shadow_color: 0x0080_8080,
                shadow_alpha: STYLE_ALPHA_OPAQUE,
                shadow_width: 0,
                background_color: 0x0000_0000,
                background_alpha: STYLE_ALPHA_OPAQUE,
                wrap_info: StyleWrapInfo::Default,
                blending_mode: StyleBlendingMode::Default,
            }
        }
    }

    /// Merges non-default values from `src` into `self` (`text_style_Merge`).
    pub fn merge(&mut self, src: &TextStyle, override_existing: bool) {
        if let Some(ref font) = src.fontname {
            if self.fontname.is_none() || override_existing {
                self.fontname = Some(font.clone());
            }
        }

        if let Some(ref monofont) = src.monofontname {
            if self.monofontname.is_none() || override_existing {
                self.monofontname = Some(monofont.clone());
            }
        }

        if src.features != STYLE_NO_DEFAULTS {
            macro_rules! merge_field {
                ($field:ident, $fflag:expr) => {
                    if (src.features & $fflag) != 0
                        && (override_existing || (self.features & $fflag) == 0)
                    {
                        self.$field = src.$field;
                    }
                };
            }

            merge_field!(font_color, STYLE_HAS_FONT_COLOR);
            merge_field!(font_alpha, STYLE_HAS_FONT_ALPHA);
            merge_field!(outline_color, STYLE_HAS_OUTLINE_COLOR);
            merge_field!(outline_alpha, STYLE_HAS_OUTLINE_ALPHA);
            merge_field!(shadow_color, STYLE_HAS_SHADOW_COLOR);
            merge_field!(shadow_alpha, STYLE_HAS_SHADOW_ALPHA);
            merge_field!(background_color, STYLE_HAS_BACKGROUND_COLOR);
            merge_field!(background_alpha, STYLE_HAS_BACKGROUND_ALPHA);
            merge_field!(wrap_info, STYLE_HAS_WRAP_INFO);
            merge_field!(blending_mode, STYLE_HAS_BLENDING_MODE);

            self.features |= src.features;
            self.style_flags |= src.style_flags;
        }

        if src.font_relsize > 0.0 && (override_existing || self.font_relsize <= 0.0) {
            self.font_relsize = src.font_relsize;
        }
        if src.font_size > 0 && (override_existing || self.font_size <= 0) {
            self.font_size = src.font_size;
        }
        if src.outline_width > 0 && (override_existing || self.outline_width <= 0) {
            self.outline_width = src.outline_width;
        }
        if src.shadow_width > 0 && (override_existing || self.shadow_width <= 0) {
            self.shadow_width = src.shadow_width;
        }
        if src.spacing > 0 && (override_existing || self.spacing <= 0) {
            self.spacing = src.spacing;
        }
    }
}

/// Ruby annotation entry attached to a text segment (`text_segment_ruby_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSegmentRuby {
    pub base: String,
    pub rt: String,
}

/// Styled subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextSegment {
    pub text: Option<String>,
    pub style: Option<TextStyle>,
    pub ruby: Vec<TextSegmentRuby>,
}

impl TextSegment {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            style: None,
            ruby: Vec::new(),
        }
    }

    pub fn new_inherit_style(style: Option<&TextStyle>) -> Self {
        Self {
            text: None,
            style: style.cloned(),
            ruby: Vec::new(),
        }
    }
}

/// Video format description subset used by subtitle rendering (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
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
    pub orientation: u32,
    pub multiview_mode: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            orientation: 0,
            multiview_mode: 0,
        }
    }
}

impl VideoFormat {
    /// Checks if two video formats are similar (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &VideoFormat) -> bool {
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
        if (self.sar_num as u64) * (other.sar_den as u64)
            != (other.sar_num as u64) * (self.sar_den as u64)
        {
            return false;
        }
        if self.orientation != other.orientation || self.multiview_mode != other.multiview_mode {
            return false;
        }
        true
    }
}

/// Output subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureRegion {
    pub fmt_sar: VlcRational,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub x: i32,
    pub y: i32,
    pub align: i32,
    pub alpha: i32,
    pub segments: Vec<TextSegment>,
    pub text_flags: u32,
    pub max_width: i32,
    pub max_height: i32,
}

impl SubpictureRegion {
    /// Creates a new text subpicture region (`subpicture_region_NewText`).
    pub fn new_text() -> Self {
        Self {
            fmt_sar: VlcRational::new(1, 1),
            b_absolute: false,
            b_in_window: false,
            x: 0,
            y: 0,
            align: 0,
            alpha: STYLE_ALPHA_OPAQUE as i32,
            segments: Vec::new(),
            text_flags: VLC_SUBPIC_TEXT_FLAG_IS_TEXT,
            max_width: 0,
            max_height: 0,
        }
    }

    pub fn is_text(&self) -> bool {
        (self.text_flags & VLC_SUBPIC_TEXT_FLAG_IS_TEXT) != 0
    }
}

/// Video/display snapshot passed to SPU updater (`vlc_spu_updater_configuration` state).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpuUpdaterVideoState {
    pub video_src: VideoFormat,
    pub video_dst: VideoFormat,
    pub display_width: u32,
    pub display_height: u32,
}

/// Configuration passed to [`subpicture_text_update`] (`struct vlc_spu_updater_configuration`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpuUpdaterConfig {
    pub current: SpuUpdaterVideoState,
    pub previous: SpuUpdaterVideoState,
    pub pts: VlcTick,
}

/// Subpicture container (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Subpicture {
    pub regions: Vec<SubpictureRegion>,
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
    pub b_fade: bool,
    pub b_subtitle: bool,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub alpha: i32,
    pub updater: Option<SubtextUpdaterSys>,
}

impl Default for Subpicture {
    fn default() -> Self {
        Self {
            regions: Vec::new(),
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
            b_ephemer: false,
            b_fade: false,
            b_subtitle: false,
            original_picture_width: 0,
            original_picture_height: 0,
            alpha: STYLE_ALPHA_OPAQUE as i32,
            updater: None,
        }
    }
}

impl Subpicture {
    /// Updates this subpicture using its attached [`SubtextUpdaterSys`], if any.
    pub fn update_text(&mut self, cfg: &SpuUpdaterConfig) -> VlcResult<()> {
        if let Some(mut sys) = self.updater.take() {
            let res = subpicture_text_update(self, &mut sys, cfg);
            self.updater = Some(sys);
            res
        } else {
            Ok(())
        }
    }

    /// Destroys the attached updater state and clears rendered regions.
    pub fn destroy_text(&mut self) {
        subpicture_text_destroy(self);
    }
}

// ============================================================================
// Core `substext.h` Structures & Functions
// ============================================================================

/// 2D floating-point coordinate pair for `origin` and `extent`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SubstextPoint {
    pub x: f32,
    pub y: f32,
}

/// Subtitle updater region specification (`substext_updater_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubstextUpdaterRegion {
    pub origin: SubstextPoint,
    pub extent: SubstextPoint,
    /// Modifier flags (`UPDT_REGION_*`).
    pub flags: u32,
    /// Alignment of the region itself (`SUBPICTURE_ALIGN_*`).
    pub align: i32,
    /// Position is absolute in the movie.
    pub b_absolute: bool,
    /// Position the region in the whole window.
    pub b_in_window: bool,
    /// Alignment of content inside the region (`SUBPICTURE_ALIGN_*`).
    pub inner_align: i32,
    pub region_style: Option<TextStyle>,
    pub segments: Vec<TextSegment>,
    pub next: Option<Box<SubstextUpdaterRegion>>,
}

impl Default for SubstextUpdaterRegion {
    fn default() -> Self {
        Self {
            origin: SubstextPoint::default(),
            extent: SubstextPoint::default(),
            flags: 0,
            align: SUBPICTURE_ALIGN_BOTTOM,
            b_absolute: false,
            b_in_window: false,
            inner_align: 0,
            region_style: None,
            segments: Vec::new(),
            next: None,
        }
    }
}

impl Drop for SubstextUpdaterRegion {
    fn drop(&mut self) {
        // Iterative drop avoids stack overflow on arbitrarily long region chains.
        while let Some(mut next) = self.next.take() {
            self.next = next.next.take();
        }
    }
}

impl SubstextUpdaterRegion {
    /// Initializes a region to defaults (`SubpictureUpdaterSysRegionInit`).
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Allocates a new initialized region (`SubpictureUpdaterSysRegionNew`).
    pub fn new_boxed() -> Box<Self> {
        Box::new(Self::default())
    }

    /// Clears the segment list and region style (`SubpictureUpdaterSysRegionClean`).
    pub fn clean(&mut self) {
        self.segments.clear();
        self.region_style = None;
    }

    /// Appends `new_region` to the tail of the region chain (`SubpictureUpdaterSysRegionAdd`).
    pub fn add(&mut self, new_region: Box<SubstextUpdaterRegion>) {
        let mut tail = self;
        while let Some(ref mut next) = tail.next {
            tail = next;
        }
        tail.next = Some(new_region);
    }

    /// Iterates over this region and all chained `next` regions.
    pub fn iter(&self) -> SubstextUpdaterRegionIter<'_> {
        SubstextUpdaterRegionIter { next: Some(self) }
    }
}

/// Iterator over a [`SubstextUpdaterRegion`] chain.
pub struct SubstextUpdaterRegionIter<'a> {
    next: Option<&'a SubstextUpdaterRegion>,
}

impl<'a> Iterator for SubstextUpdaterRegionIter<'a> {
    type Item = &'a SubstextUpdaterRegion;

    fn next(&mut self) -> Option<Self::Item> {
        let current = self.next?;
        self.next = current.next.as_deref();
        Some(current)
    }
}

/// Subtitle updater state (`subtext_updater_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubtextUpdaterSys {
    /// Primary (first) region; additional regions are chained via `region.next`.
    pub region: SubstextUpdaterRegion,
    pub scaling_modes_flags: u64,
    /// Decoder default text style (full or partial).
    pub default_style: Option<TextStyle>,
    pub margin_ratio: f32,
    pub next_update: VlcTick,
    pub b_blink_even: bool,
}

impl Default for SubtextUpdaterSys {
    fn default() -> Self {
        Self {
            region: SubstextUpdaterRegion::default(),
            scaling_modes_flags: 0,
            default_style: Some(TextStyle::create(STYLE_NO_DEFAULTS)),
            margin_ratio: 0.04,
            next_update: VLC_TICK_INVALID,
            b_blink_even: false,
        }
    }
}

/// Computes a 64-bit bitmask indicating which regions (up to 64) are *not*
/// positioned in the whole window (`GetScalingModesAsFlags`).
pub fn get_scaling_modes_as_flags(r: &SubstextUpdaterRegion) -> u64 {
    let mut in_window_flags = 0u64;
    for (i, region) in r.iter().take(64).enumerate() {
        let bit = if region.b_in_window { 0u64 } else { 1u64 };
        in_window_flags |= bit << i;
    }
    in_window_flags
}

/// Rebuilds `subpic.regions` from `sys` for the current display/video configuration
/// (`SubpictureTextUpdate`).
pub fn subpicture_text_update(
    subpic: &mut Subpicture,
    sys: &mut SubtextUpdaterSys,
    cfg: &SpuUpdaterConfig,
) -> VlcResult<()> {
    let fmt_src = &cfg.current.video_src;
    let fmt_dst = &cfg.current.video_dst;
    let mut render_fmt = fmt_dst.clone();
    let mut prev_render_fmt = cfg.previous.video_dst.clone();

    if sys.region.b_in_window {
        render_fmt.x_offset = 0;
        render_fmt.y_offset = 0;
        render_fmt.width = cfg.current.display_width;
        render_fmt.visible_width = cfg.current.display_width;
        render_fmt.height = cfg.current.display_height;
        render_fmt.visible_height = cfg.current.display_height;
        render_fmt.sar_num = 1;
        render_fmt.sar_den = 1;

        prev_render_fmt.x_offset = 0;
        prev_render_fmt.y_offset = 0;
        prev_render_fmt.width = cfg.previous.display_width;
        prev_render_fmt.visible_width = cfg.previous.display_width;
        prev_render_fmt.height = cfg.previous.display_height;
        prev_render_fmt.visible_height = cfg.previous.display_height;
        prev_render_fmt.sar_num = 1;
        prev_render_fmt.sar_den = 1;
    }

    let scaling_modes_flags = get_scaling_modes_as_flags(&sys.region);

    if render_fmt.visible_width == prev_render_fmt.visible_width
        && render_fmt.visible_height == prev_render_fmt.visible_height
        && cfg.previous.video_dst.is_similar(fmt_dst)
        && sys.scaling_modes_flags == scaling_modes_flags
        && (sys.next_update == VLC_TICK_INVALID || sys.next_update > cfg.pts)
    {
        return Ok(());
    }

    sys.scaling_modes_flags = scaling_modes_flags;

    if (sys.region.flags & UPDT_REGION_FIXED_DONE) == 0
        && sys.region.b_absolute
        && !subpic.regions.is_empty()
        && subpic.original_picture_width > 0
        && subpic.original_picture_height > 0
    {
        let first = &subpic.regions[0];
        sys.region.flags |= UPDT_REGION_FIXED_DONE;
        sys.region.origin.x = first.x as f32;
        sys.region.origin.y = first.y as f32;
        sys.region.extent.x = subpic.original_picture_width as f32;
        sys.region.extent.y = subpic.original_picture_height as f32;
        sys.region.flags &= !(UPDT_REGION_ORIGIN_X_IS_RATIO
            | UPDT_REGION_ORIGIN_Y_IS_RATIO
            | UPDT_REGION_EXTENT_X_IS_RATIO
            | UPDT_REGION_EXTENT_Y_IS_RATIO);
    }

    subpic.regions.clear();

    if render_fmt.sar_num == 0 || render_fmt.sar_den == 0 {
        return Err(VlcError::InvalidArg(
            "render_fmt SAR numerator and denominator must be non-zero".to_owned(),
        ));
    }

    let sar = if (sys.region.flags & UPDT_REGION_USES_GRID_COORDINATES) != 0 {
        if (sys.region.flags & UPDT_REGION_USES_16_9_GRID) != 0 {
            VlcRational::new(16, 9)
        } else {
            VlcRational::new(4, 3)
        }
    } else {
        VlcRational::new(1, 1)
    };

    if (sys.region.flags & UPDT_REGION_USES_GRID_COORDINATES) != 0 {
        subpic.original_picture_width =
            ((render_fmt.height as u64) * (sar.num as u64) / (sar.den as u64)) as u32;
        subpic.original_picture_height = render_fmt.height;
    } else {
        subpic.original_picture_width = ((render_fmt.width as u64) * (render_fmt.sar_num as u64)
            / (render_fmt.sar_den as u64)) as u32;
        subpic.original_picture_height = render_fmt.height;
    }

    let mut b_schedule_blink_update = false;

    for update_region in sys.region.iter() {
        let mut r = SubpictureRegion::new_text();
        r.fmt_sar = sar;
        r.segments = update_region.segments.clone();
        r.b_absolute = update_region.b_absolute;
        r.b_in_window = update_region.b_in_window;
        r.align = update_region.align;
        r.text_flags |= (update_region.inner_align as u32) & SUBPICTURE_ALIGN_MASK;
        if (update_region.flags & UPDT_REGION_IGNORE_BACKGROUND) != 0 {
            r.text_flags |= VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG;
        }
        let b_gridmode = (update_region.flags & UPDT_REGION_USES_GRID_COORDINATES) != 0;
        if b_gridmode {
            r.text_flags |= VLC_SUBPIC_TEXT_FLAG_GRID_MODE;
        }

        if (update_region.flags & UPDT_REGION_FIXED_DONE) == 0 {
            let margin_ratio = sys.margin_ratio;
            let margin_h = (margin_ratio
                * (if b_gridmode {
                    subpic.original_picture_width
                } else {
                    render_fmt.visible_width
                }) as f32) as i32;
            let margin_v = (margin_ratio * render_fmt.visible_height as f32) as i32;

            // Subpic invisible margin sizes.
            let outerright_h = render_fmt.width as i32
                - (render_fmt.visible_width as i32 + render_fmt.x_offset as i32);
            let outerbottom_v = render_fmt.height as i32
                - (render_fmt.visible_height as i32 + render_fmt.y_offset as i32);
            // Usable inner region dimensions.
            let inner_w = render_fmt.visible_width as i32 - margin_h * 2;
            let inner_h = render_fmt.visible_height as i32 - margin_v * 2;

            if (r.align & SUBPICTURE_ALIGN_LEFT) != 0 {
                r.x = margin_h + render_fmt.x_offset as i32;
            } else if (r.align & SUBPICTURE_ALIGN_RIGHT) != 0 {
                r.x = margin_h + outerright_h;
            } else {
                r.x = 0;
            }

            if (r.align & SUBPICTURE_ALIGN_TOP) != 0 {
                r.y = margin_v + render_fmt.y_offset as i32;
            } else if (r.align & SUBPICTURE_ALIGN_BOTTOM) != 0 {
                r.y = margin_v + outerbottom_v;
            } else {
                r.y = 0;
            }

            if (update_region.flags & UPDT_REGION_ORIGIN_X_IS_RATIO) != 0 {
                r.x += (update_region.origin.x * inner_w as f32) as i32;
            } else {
                r.x += update_region.origin.x as i32;
            }

            if (update_region.flags & UPDT_REGION_ORIGIN_Y_IS_RATIO) != 0 {
                r.y += (update_region.origin.y * inner_h as f32) as i32;
            } else {
                r.y += update_region.origin.y as i32;
            }

            if (update_region.flags & UPDT_REGION_EXTENT_X_IS_RATIO) != 0 {
                r.max_width += (update_region.extent.x * inner_w as f32) as i32;
            } else {
                r.max_width += update_region.extent.x as i32;
            }

            if (update_region.flags & UPDT_REGION_EXTENT_Y_IS_RATIO) != 0 {
                r.max_height += (update_region.extent.y * inner_h as f32) as i32;
            } else {
                r.max_height += update_region.extent.y as i32;
            }
        } else {
            r.x = if update_region.extent.x != 0.0 {
                (update_region.origin.x * render_fmt.width as f32 / update_region.extent.x) as i32
            } else {
                0
            };
            r.y = if update_region.extent.y != 0.0 {
                (update_region.origin.y * render_fmt.height as f32 / update_region.extent.y) as i32
            } else {
                0
            };
        }

        // Add missing default style, if any, to all segments.
        for segment in &mut r.segments {
            if let Some(ref default_style) = sys.default_style {
                if let Some(ref mut seg_style) = segment.style {
                    seg_style.merge(default_style, false);
                } else {
                    segment.style = Some(default_style.clone());
                }
            }

            if let Some(ref mut style) = segment.style {
                // Convert pixel font size into video-source height % for HiDPI consistency.
                if style.font_size > 0 && fmt_src.visible_height > 0 {
                    style.font_relsize =
                        (100.0_f64 * style.font_size as f64 / fmt_src.visible_height as f64) as f32;
                    style.font_size = 0;
                }

                if (style.style_flags & (STYLE_BLINK_BACKGROUND | STYLE_BLINK_FOREGROUND)) != 0 {
                    if sys.b_blink_even {
                        if (style.style_flags & STYLE_BLINK_BACKGROUND) != 0 {
                            style.background_alpha = !style.background_alpha;
                        }
                        if (style.style_flags & STYLE_BLINK_FOREGROUND) != 0 {
                            style.font_alpha = !style.font_alpha;
                        }
                    }
                    b_schedule_blink_update = true;
                }
            }
        }

        subpic.regions.push(r);
    }

    if b_schedule_blink_update
        && (sys.next_update == VLC_TICK_INVALID || sys.next_update < cfg.pts)
    {
        sys.next_update = cfg.pts + vlc_tick_from_sec(1);
        sys.b_blink_even = !sys.b_blink_even;
    }

    Ok(())
}

/// Releases the updater state and clears subpicture regions (`SubpictureTextDestroy`).
pub fn subpicture_text_destroy(subpic: &mut Subpicture) {
    if let Some(mut sys) = subpic.updater.take() {
        sys.region.clean();
        sys.region.next = None;
        sys.default_style = None;
    }
    subpic.regions.clear();
}

/// Allocates a new text subpicture with a configured [`SubtextUpdaterSys`]
/// (`decoder_NewSubpictureText`).
pub fn decoder_new_subpicture_text() -> Subpicture {
    let mut sys = SubtextUpdaterSys::default();
    sys.region.init();
    sys.margin_ratio = 0.04;
    sys.default_style = Some(TextStyle::create(STYLE_NO_DEFAULTS));
    sys.region.b_absolute = true;
    sys.region.b_in_window = false;
    sys.next_update = VLC_TICK_INVALID;

    Subpicture {
        updater: Some(sys),
        ..Subpicture::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_cfg(w: u32, h: u32, pts: VlcTick) -> SpuUpdaterConfig {
        let fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: w,
            height: h,
            visible_width: w,
            visible_height: h,
            sar_num: 1,
            sar_den: 1,
            ..VideoFormat::default()
        };
        SpuUpdaterConfig {
            current: SpuUpdaterVideoState {
                video_src: fmt.clone(),
                video_dst: fmt,
                display_width: w,
                display_height: h,
            },
            previous: SpuUpdaterVideoState::default(),
            pts,
        }
    }

    #[test]
    fn scaling_modes_flags_and_region_chain() {
        let mut head = SubstextUpdaterRegion::default();
        head.b_in_window = false;
        let mut r1 = SubstextUpdaterRegion::new_boxed();
        r1.b_in_window = true;
        let mut r2 = SubstextUpdaterRegion::new_boxed();
        r2.b_in_window = false;
        head.add(r1);
        head.add(r2);

        // Region 0 (not in window -> bit 0 = 1), Region 1 (in window -> bit 1 = 0),
        // Region 2 (not in window -> bit 2 = 1) => 0b101 = 5
        assert_eq!(get_scaling_modes_as_flags(&head), 0b101);
        assert_eq!(head.iter().count(), 3);
    }

    #[test]
    fn update_positions_ratio_and_grid_sar() {
        let mut subpic = decoder_new_subpicture_text();
        {
            let sys = subpic.updater.as_mut().expect("updater initialized");
            sys.region.flags = UPDT_REGION_ORIGIN_X_IS_RATIO
                | UPDT_REGION_ORIGIN_Y_IS_RATIO
                | UPDT_REGION_EXTENT_X_IS_RATIO
                | UPDT_REGION_USES_GRID_COORDINATES
                | UPDT_REGION_USES_16_9_GRID
                | UPDT_REGION_IGNORE_BACKGROUND;
            sys.region.origin = SubstextPoint { x: 0.5, y: 0.5 };
            sys.region.extent = SubstextPoint { x: 0.5, y: 0.0 };
            sys.region.inner_align = SUBPICTURE_ALIGN_LEFT;
            sys.region.segments.push(TextSegment::new("Hello"));
        }

        let cfg = make_cfg(1920, 1080, vlc_tick_from_sec(2));
        subpic.update_text(&cfg).expect("update succeeds");

        assert_eq!(subpic.original_picture_width, 1920);
        assert_eq!(subpic.original_picture_height, 1080);
        assert_eq!(subpic.regions.len(), 1);
        let r = &subpic.regions[0];
        assert_eq!(r.fmt_sar, VlcRational::new(16, 9));
        assert!(r.is_text());
        assert_ne!(r.text_flags & VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG, 0);
        assert_ne!(r.text_flags & VLC_SUBPIC_TEXT_FLAG_GRID_MODE, 0);
        assert_ne!(r.text_flags & (SUBPICTURE_ALIGN_LEFT as u32), 0);
        assert!(r.x > 0 && r.y > 0 && r.max_width > 0);
    }

    #[test]
    fn font_relsize_and_blink_toggle_schedule() {
        let mut subpic = decoder_new_subpicture_text();
        let mut seg = TextSegment::new("Blink");
        let mut st = TextStyle::create(STYLE_NO_DEFAULTS);
        st.font_size = 50;
        st.style_flags = STYLE_BLINK_FOREGROUND | STYLE_BLINK_BACKGROUND;
        st.font_alpha = 0xFF;
        st.background_alpha = 0x00;
        seg.style = Some(st);
        subpic.updater.as_mut().unwrap().region.segments.push(seg);

        let t0 = vlc_tick_from_sec(5);
        let cfg0 = make_cfg(1280, 1000, t0);
        subpic.update_text(&cfg0).expect("first blink update");

        {
            let sys = subpic.updater.as_ref().unwrap();
            assert_eq!(sys.next_update, t0 + CLOCK_FREQ);
            assert!(sys.b_blink_even);
            let s = subpic.regions[0].segments[0].style.as_ref().unwrap();
            assert_eq!(s.font_size, 0);
            assert!((s.font_relsize - 5.0).abs() < 1e-4);
            assert_eq!(s.font_alpha, 0xFF);
            assert_eq!(s.background_alpha, 0x00);
        }

        // Second update after >1s: previous == current, so only next_update < pts triggers.
        let mut cfg1 = make_cfg(1280, 1000, t0 + CLOCK_FREQ + 1);
        cfg1.previous = cfg0.current.clone();
        subpic.update_text(&cfg1).expect("second blink update");

        let s = subpic.regions[0].segments[0].style.as_ref().unwrap();
        assert_eq!(s.font_alpha, 0x00);
        assert_eq!(s.background_alpha, 0xFF);
        assert!(!subpic.updater.as_ref().unwrap().b_blink_even);

        subpic.destroy_text();
        assert!(subpic.updater.is_none());
        assert!(subpic.regions.is_empty());
    }

    #[test]
    fn early_exit_and_invalid_sar_error() {
        let mut subpic = decoder_new_subpicture_text();
        let mut cfg = make_cfg(640, 480, vlc_tick_from_sec(1));
        subpic.update_text(&cfg).expect("initial update");
        assert_eq!(subpic.regions.len(), 1);

        // Nothing changed and next_update == VLC_TICK_INVALID -> skips clearing regions.
        cfg.previous = cfg.current.clone();
        subpic.regions.push(SubpictureRegion::new_text());
        subpic.update_text(&cfg).expect("no-op update");
        assert_eq!(subpic.regions.len(), 2);

        // Zero SAR denominator triggers InvalidArg error when format changes.
        cfg.current.video_dst.sar_den = 0;
        let err = subpic.update_text(&cfg).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
