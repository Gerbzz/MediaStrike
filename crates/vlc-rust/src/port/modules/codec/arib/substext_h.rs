//! Pure-Rust port of `videolan/vlc` `modules/codec/arib/substext.h`.
//!
//! ARIB subtitles subpicture text-region representation and subpicture updater
//! helpers.
//!
//! Upstream provenance:
//! - File: `modules/codec/arib/substext.h`
//! - Copyright (C) 2012 Naohiro KORIYAMA
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Subpicture region horizontal alignment: left.
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
/// Subpicture region horizontal alignment: right.
pub const SUBPICTURE_ALIGN_RIGHT: u32 = 0x2;
/// Subpicture region vertical alignment: top.
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;
/// Subpicture region vertical alignment: bottom.
pub const SUBPICTURE_ALIGN_BOTTOM: u32 = 0x8;
/// Subpicture region alignment bitmask.
pub const SUBPICTURE_ALIGN_MASK: u32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// Text style creation mode: zero-initialized with no defaults (`STYLE_NO_DEFAULTS`).
pub const STYLE_NO_DEFAULTS: u16 = 0x0;
/// Text style feature bitmask: all features populated (`STYLE_FULLY_SET`).
pub const STYLE_FULLY_SET: u16 = 0xFFFF;
/// Text style feature flag: `font_color` is explicitly set (`STYLE_HAS_FONT_COLOR`).
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
/// Text style feature flag: `style_flags` is explicitly set (`STYLE_HAS_FLAGS`).
pub const STYLE_HAS_FLAGS: u16 = 1 << 2;
/// Text style formatting flag: half-width glyphs (`STYLE_HALFWIDTH`).
pub const STYLE_HALFWIDTH: u16 = 1 << 7;

/// Minimal video format descriptor needed by SPU update configuration and regions
/// (mirrors relevant fields of VLC `video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    /// Sample aspect ratio (`i_sar_num` / `i_sar_den`).
    pub sar: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Text style attributes applied to a subtitle text segment (`text_style_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextStyle {
    /// Font family name (`psz_fontname`).
    pub fontname: Option<String>,
    /// Bitmask of explicitly populated features (`i_features`, `STYLE_HAS_*`).
    pub features: u16,
    /// Bitmask of style formatting flags (`i_style_flags`, `STYLE_*`).
    pub style_flags: u16,
    /// Font size in pixels (`i_font_size`).
    pub font_size: i32,
    /// Text color in XRGB (`i_font_color`).
    pub font_color: u32,
    /// Spacing between glyphs in pixels (`i_spacing`).
    pub spacing: i32,
}

impl TextStyle {
    /// Creates a new `TextStyle` (`text_style_Create`).
    ///
    /// Passing `STYLE_NO_DEFAULTS` yields a zero-initialized style; any other
    /// value applies sensible defaults.
    pub fn create(flags: u16) -> Self {
        if flags == STYLE_NO_DEFAULTS {
            Self::default()
        } else {
            Self {
                fontname: None,
                features: STYLE_NO_DEFAULTS,
                style_flags: 0,
                font_size: 20,
                font_color: 0x00FF_FFFF,
                spacing: 0,
            }
        }
    }
}

/// Styled subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextSegment {
    /// Text content of the segment (`psz_text`).
    pub text: Option<String>,
    /// Optional style applied to this segment (`style`).
    pub style: Option<TextStyle>,
    /// Next chained segment (`p_next`).
    pub next: Option<Box<TextSegment>>,
}

impl TextSegment {
    /// Creates a new text segment duplicating `text` (`text_segment_New`).
    pub fn new(text: Option<&str>) -> Self {
        Self {
            text: text.map(str::to_owned),
            style: None,
            next: None,
        }
    }
}

impl Drop for TextSegment {
    fn drop(&mut self) {
        let mut cur = self.next.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
        }
    }
}

/// Subtitle region descriptor (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubpictureRegion {
    /// Region picture/sample format (`fmt`).
    pub fmt: VideoFormat,
    /// Whether coordinates are absolute in the video plane (`b_absolute`).
    pub absolute: bool,
    /// Whether coordinates are relative to the video window (`b_in_window`).
    pub in_window: bool,
    /// Horizontal position relative to alignment (`i_x`).
    pub x: i32,
    /// Vertical position relative to alignment (`i_y`).
    pub y: i32,
    /// Region alignment flags (`i_align`, `SUBPICTURE_ALIGN_*`).
    pub align: u32,
    /// Subtitle text segment list (`p_text`).
    pub text: Option<TextSegment>,
}

impl SubpictureRegion {
    /// Allocates a new text subpicture region (`subpicture_region_NewText`).
    pub fn new_text() -> Self {
        Self::default()
    }
}

/// Snapshot of video formats passed to the subpicture updater (`vlc_spu_updater_configuration`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpuUpdaterState {
    /// Scaled destination video format (`video_dst`).
    pub video_dst: VideoFormat,
    /// Display width in pixels (`display_width`).
    pub display_width: u32,
    /// Display height in pixels (`display_height`).
    pub display_height: u32,
}

/// Configuration passed into [`subpicture_text_update`] (`struct vlc_spu_updater_configuration`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpuUpdaterConfiguration {
    /// Current display/video state (`current`).
    pub current: SpuUpdaterState,
    /// Previous display/video state (`previous`).
    pub previous: SpuUpdaterState,
    /// Display timestamp between `start` and `stop` (`pts`).
    pub pts: VlcTick,
}

/// Linked node describing a single ARIB subtitle text region (`arib_text_region_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AribTextRegion {
    /// Decoded UTF-8 text for this region (`psz_text`).
    pub text: Option<String>,
    /// Requested font family name (`psz_fontname`).
    pub fontname: Option<String>,
    /// Foreground color (`i_font_color`).
    pub font_color: i32,
    /// ARIB logical plane width (`i_planewidth`).
    pub planewidth: i32,
    /// ARIB logical plane height (`i_planeheight`).
    pub planeheight: i32,
    /// Font glyph width in pixels (`i_fontwidth`).
    pub fontwidth: i32,
    /// Font glyph height in pixels (`i_fontheight`).
    pub fontheight: i32,
    /// Vertical inter-character spacing (`i_verint`).
    pub verint: i32,
    /// Horizontal inter-character spacing (`i_horint`).
    pub horint: i32,
    /// Base horizontal character origin (`i_charleft`).
    pub charleft: i32,
    /// Base vertical character origin (`i_charbottom`).
    pub charbottom: i32,
    /// Horizontal placement adjustment (`i_charleft_adj`).
    pub charleft_adj: i32,
    /// Vertical placement adjustment (`i_charbottom_adj`).
    pub charbottom_adj: i32,
    /// Next region in the singly-linked list (`p_next`).
    pub next: Option<Box<AribTextRegion>>,
}

impl AribTextRegion {
    /// Creates an empty `AribTextRegion`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a region node to the tail of this linked list.
    pub fn push_back(&mut self, region: AribTextRegion) {
        let mut cur = self;
        while cur.next.is_some() {
            cur = cur.next.as_deref_mut().expect("checked is_some");
        }
        cur.next = Some(Box::new(region));
    }
}

impl Drop for AribTextRegion {
    fn drop(&mut self) {
        let mut cur = self.next.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
        }
    }
}

/// Private state for the ARIB subpicture updater (`arib_spu_updater_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AribSpuUpdaterSys {
    /// Head of the linked list of ARIB text regions (`p_region`).
    pub region: Option<Box<AribTextRegion>>,
    /// True until the initial region list has been materialized (`first`).
    pub first: bool,
}

impl Default for AribSpuUpdaterSys {
    fn default() -> Self {
        Self {
            region: None,
            first: true,
        }
    }
}

impl AribSpuUpdaterSys {
    /// Creates a new updater state with `first = true` and no regions.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an [`AribTextRegion`] to the updater's region chain.
    pub fn push_region(&mut self, region: AribTextRegion) {
        match self.region.as_deref_mut() {
            Some(head) => head.push_back(region),
            None => self.region = Some(Box::new(region)),
        }
    }
}

/// Subpicture updater callback table (`struct vlc_spu_updater_ops`).
#[derive(Debug, Copy, Clone)]
pub struct SpuUpdaterOps {
    /// Callback invoked to populate regions (`update`).
    pub update: fn(&mut Subpicture, &SpuUpdaterConfiguration) -> VlcResult<()>,
    /// Callback invoked to clean up private updater state (`destroy`).
    pub destroy: fn(&mut Subpicture),
}

impl PartialEq for SpuUpdaterOps {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::fn_addr_eq(self.update, other.update)
            && std::ptr::fn_addr_eq(self.destroy, other.destroy)
    }
}

impl Eq for SpuUpdaterOps {}

/// Subpicture updater binding (`subpicture_updater_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubpictureUpdater {
    /// Private ARIB updater state (`sys`).
    pub sys: Option<AribSpuUpdaterSys>,
    /// Virtual table of updater callbacks (`ops`).
    pub ops: Option<SpuUpdaterOps>,
}

/// Subpicture container (`subpicture_t`) tailored for ARIB text subpictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    /// Materialized subpicture regions (`regions`).
    pub regions: Vec<SubpictureRegion>,
    /// Beginning of display timestamp (`i_start`).
    pub start: VlcTick,
    /// End of display timestamp (`i_stop`).
    pub stop: VlcTick,
    /// Ephemeral flag (`b_ephemer`).
    pub ephemer: bool,
    /// Fade flag (`b_fade`).
    pub fade: bool,
    /// Subtitle flag (`b_subtitle`).
    pub subtitle: bool,
    /// Original picture width in pixels (`i_original_picture_width`).
    pub original_picture_width: u32,
    /// Original picture height in pixels (`i_original_picture_height`).
    pub original_picture_height: u32,
    /// Overall transparency (`i_alpha`).
    pub alpha: i32,
    /// Updater state and operations (`updater`).
    pub updater: SubpictureUpdater,
}

impl Default for Subpicture {
    fn default() -> Self {
        Self {
            regions: Vec::new(),
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            ephemer: false,
            fade: false,
            subtitle: false,
            original_picture_width: 0,
            original_picture_height: 0,
            alpha: 0xFF,
            updater: SubpictureUpdater::default(),
        }
    }
}

impl Subpicture {
    /// Invokes the configured updater's `update` callback if present.
    pub fn update(&mut self, cfg: &SpuUpdaterConfiguration) -> VlcResult<()> {
        if let Some(ops) = self.updater.ops {
            (ops.update)(self, cfg)
        } else {
            Ok(())
        }
    }

    /// Invokes the configured updater's `destroy` callback if present.
    pub fn destroy_updater(&mut self) {
        if let Some(ops) = self.updater.ops {
            (ops.destroy)(self);
        }
    }
}

/// Static updater operation table used by [`decoder_new_subpicture_text`].
pub const ARIB_SPU_OPS: SpuUpdaterOps = SpuUpdaterOps {
    update: subpicture_text_update,
    destroy: subpicture_text_destroy,
};

/// Materializes ARIB text regions into `subpic.regions` on the first update pass
/// (`SubpictureTextUpdate`).
pub fn subpicture_text_update(
    subpic: &mut Subpicture,
    cfg: &SpuUpdaterConfiguration,
) -> VlcResult<()> {
    let sys = match subpic.updater.sys.as_mut() {
        Some(sys) => sys,
        None => return Ok(()),
    };

    if !sys.first {
        return Ok(());
    }

    if !subpic.regions.is_empty() {
        return Err(VlcError::InvalidArg(
            "subpic.regions must be empty on first SubpictureTextUpdate".to_owned(),
        ));
    }

    let fmt_dst = &cfg.current.video_dst;
    if fmt_dst.sar.num == 0 || fmt_dst.sar.den == 0 {
        return Err(VlcError::InvalidArg(
            "destination video SAR numerator and denominator must be non-zero".to_owned(),
        ));
    }

    let mut cur = sys.region.as_deref();
    while let Some(p_region) = cur {
        let mut r = SubpictureRegion::new_text();
        r.fmt.sar = VlcRational::new(1, 1);

        let mut seg = TextSegment::new(p_region.text.as_deref());
        r.absolute = true;
        r.in_window = false;
        r.align = SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP;

        if p_region.planewidth > 0 && p_region.planeheight > 0 {
            subpic.original_picture_width = p_region.planewidth as u32;
            subpic.original_picture_height = p_region.planeheight as u32;
        }

        r.x = p_region.charleft - (p_region.fontwidth + p_region.horint / 2)
            + p_region.charleft_adj;
        r.y = p_region.charbottom - (p_region.fontheight + p_region.verint / 2)
            + p_region.charbottom_adj;

        let mut style = TextStyle::create(STYLE_NO_DEFAULTS);
        style.fontname = p_region.fontname.clone();
        style.font_size = p_region.fontheight;
        style.font_color = p_region.font_color as u32;
        style.features |= STYLE_HAS_FONT_COLOR;
        if p_region.fontwidth < p_region.fontheight {
            style.style_flags |= STYLE_HALFWIDTH;
            style.features |= STYLE_HAS_FLAGS;
        }
        style.spacing = p_region.horint;

        seg.style = Some(style);
        r.text = Some(seg);

        subpic.regions.push(r);
        cur = p_region.next.as_deref();
    }

    sys.first = false;
    Ok(())
}

/// Releases all chained [`AribTextRegion`] nodes and the [`AribSpuUpdaterSys`]
/// state attached to `subpic` (`SubpictureTextDestroy`).
pub fn subpicture_text_destroy(subpic: &mut Subpicture) {
    if let Some(mut sys) = subpic.updater.sys.take() {
        let mut cur = sys.region.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
        }
    }
}

/// Allocates and initializes a [`Subpicture`] configured with the ARIB text
/// updater callbacks (`decoder_NewSubpictureText`).
pub fn decoder_new_subpicture_text() -> Subpicture {
    let sys = AribSpuUpdaterSys {
        region: None,
        first: true,
    };

    Subpicture {
        updater: SubpictureUpdater {
            sys: Some(sys),
            ops: Some(ARIB_SPU_OPS),
        },
        ..Subpicture::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_cfg() -> SpuUpdaterConfiguration {
        SpuUpdaterConfiguration {
            current: SpuUpdaterState {
                video_dst: VideoFormat {
                    sar: VlcRational::new(1, 1),
                },
                display_width: 1920,
                display_height: 1080,
            },
            previous: SpuUpdaterState::default(),
            pts: VLC_TICK_0,
        }
    }

    #[test]
    fn test_update_populates_regions_positioning_and_halfwidth_style() {
        let mut subpic = decoder_new_subpicture_text();
        let region_one = AribTextRegion {
            text: Some("ARIB-1".to_owned()),
            fontname: Some("MaruGothic".to_owned()),
            font_color: 0x00FF_EE00u32 as i32,
            planewidth: 960,
            planeheight: 540,
            fontwidth: 18,
            fontheight: 36,
            verint: 6,
            horint: 4,
            charleft: 100,
            charbottom: 200,
            charleft_adj: 5,
            charbottom_adj: -3,
            next: None,
        };
        let region_two = AribTextRegion {
            text: Some("ARIB-2".to_owned()),
            fontname: None,
            font_color: 0x0011_2233,
            planewidth: 0,
            planeheight: 0,
            fontwidth: 36,
            fontheight: 36,
            verint: 0,
            horint: 8,
            charleft: 300,
            charbottom: 400,
            charleft_adj: 0,
            charbottom_adj: 0,
            next: None,
        };

        let sys = subpic.updater.sys.as_mut().expect("updater sys present");
        sys.push_region(region_one);
        sys.push_region(region_two);

        subpic.update(&valid_cfg()).expect("first update succeeds");

        assert_eq!(subpic.original_picture_width, 960);
        assert_eq!(subpic.original_picture_height, 540);
        assert_eq!(subpic.regions.len(), 2);
        assert!(!subpic.updater.sys.as_ref().expect("sys present").first);

        let r0 = &subpic.regions[0];
        assert_eq!(r0.fmt.sar, VlcRational::new(1, 1));
        assert!(r0.absolute);
        assert!(!r0.in_window);
        assert_eq!(r0.align, SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP);
        // x = 100 - (18 + 4/2) + 5 = 85
        assert_eq!(r0.x, 85);
        // y = 200 - (36 + 6/2) - 3 = 158
        assert_eq!(r0.y, 158);
        let seg0 = r0.text.as_ref().expect("segment 0");
        assert_eq!(seg0.text.as_deref(), Some("ARIB-1"));
        let st0 = seg0.style.as_ref().expect("style 0");
        assert_eq!(st0.fontname.as_deref(), Some("MaruGothic"));
        assert_eq!(st0.font_size, 36);
        assert_eq!(st0.font_color, 0x00FF_EE00);
        assert_eq!(st0.features, STYLE_HAS_FONT_COLOR | STYLE_HAS_FLAGS);
        assert_eq!(st0.style_flags, STYLE_HALFWIDTH);
        assert_eq!(st0.spacing, 4);

        let r1 = &subpic.regions[1];
        assert_eq!(r1.x, 300 - (36 + 4));
        assert_eq!(r1.y, 400 - 36);
        let seg1 = r1.text.as_ref().expect("segment 1");
        let st1 = seg1.style.as_ref().expect("style 1");
        assert_eq!(st1.fontname, None);
        assert_eq!(st1.features, STYLE_HAS_FONT_COLOR);
        assert_eq!(st1.style_flags, 0);
        assert_eq!(st1.spacing, 8);
    }

    #[test]
    fn test_update_is_idempotent_after_first_pass() {
        let mut subpic = decoder_new_subpicture_text();
        let mut region = AribTextRegion::default();
        region.text = Some("Once".to_owned());
        region.fontwidth = 24;
        region.fontheight = 24;
        subpic
            .updater
            .sys
            .as_mut()
            .expect("sys")
            .push_region(region);

        let cfg = valid_cfg();
        subpic.update(&cfg).expect("first update");
        assert_eq!(subpic.regions.len(), 1);

        // Subsequent updates must be no-ops because `first` is now false.
        subpic.update(&cfg).expect("second update");
        assert_eq!(subpic.regions.len(), 1);
    }

    #[test]
    fn test_update_validates_empty_regions_and_nonzero_sar() {
        let mut subpic = decoder_new_subpicture_text();
        let mut bad_cfg = valid_cfg();
        bad_cfg.current.video_dst.sar = VlcRational::new(0, 1);

        let err = subpic
            .update(&bad_cfg)
            .expect_err("zero SAR num must return error");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        subpic.regions.push(SubpictureRegion::new_text());
        let err = subpic
            .update(&valid_cfg())
            .expect_err("non-empty regions on first pass must return error");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn test_destroy_clears_updater_sys() {
        let mut subpic = decoder_new_subpicture_text();
        {
            let sys = subpic.updater.sys.as_mut().expect("sys");
            for i in 0..16 {
                let mut region = AribTextRegion::default();
                region.text = Some(format!("line-{i}"));
                sys.push_region(region);
            }
        }

        subpic.destroy_updater();
        assert!(subpic.updater.sys.is_none());

        // Destroying again or updating after destroy safely does nothing.
        subpic.destroy_updater();
        subpic.update(&valid_cfg()).expect("no-op after destroy");
    }
}
