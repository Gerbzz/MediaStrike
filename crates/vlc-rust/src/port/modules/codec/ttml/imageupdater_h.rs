//! Pure-Rust port of `videolan/vlc` `modules/codec/ttml/imageupdater.h`.
//!
//! TTML image to SPU updater.
//!
//! Upstream provenance:
//! - File: `modules/codec/ttml/imageupdater.h`
//! - Copyright © 2018 Videolabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Arc;

use crate::prelude::*;

/// Subpicture alignment flag: align to left edge (`SUBPICTURE_ALIGN_LEFT`).
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
/// Subpicture alignment flag: align to top edge (`SUBPICTURE_ALIGN_TOP`).
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;

/// Region coordinate/extent unit flags (`enum ttml_image_updater_region_flags_e`).
pub const ORIGIN_X_IS_RATIO: u32 = 1 << 0;
pub const ORIGIN_Y_IS_RATIO: u32 = 1 << 1;
pub const EXTENT_X_IS_RATIO: u32 = 1 << 2;
pub const EXTENT_Y_IS_RATIO: u32 = 1 << 3;

/// Typed enum mirror of `enum ttml_image_updater_region_flags_e`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TtmlImageUpdaterRegionFlags {
    OriginXIsRatio = ORIGIN_X_IS_RATIO,
    OriginYIsRatio = ORIGIN_Y_IS_RATIO,
    ExtentXIsRatio = EXTENT_X_IS_RATIO,
    ExtentYIsRatio = EXTENT_Y_IS_RATIO,
}

/// 2D floating-point coordinate/extent pair (`origin`, `extent`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct TtmlImageCoord {
    pub x: f32,
    pub y: f32,
}

impl TtmlImageCoord {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Minimal self-contained video format descriptor (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
}

impl VideoFormat {
    pub const fn with_visible_size(visible_width: u32, visible_height: u32) -> Self {
        Self {
            i_chroma: VlcFourcc(0),
            i_width: visible_width,
            i_height: visible_height,
            i_visible_width: visible_width,
            i_visible_height: visible_height,
        }
    }
}

/// Minimal self-contained picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TtmlPicture {
    pub format: VideoFormat,
    pub data: Vec<u8>,
}

impl TtmlPicture {
    pub fn new(format: VideoFormat, data: Vec<u8>) -> Self {
        Self { format, data }
    }
}

/// TTML image updater region (`ttml_image_updater_region_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TtmlImageUpdaterRegion {
    pub origin: TtmlImageCoord,
    pub extent: TtmlImageCoord,
    pub i_flags: u32,
    pub p_pic: Option<Arc<TtmlPicture>>,
}

impl TtmlImageUpdaterRegion {
    /// Allocates a new region holding `p_pic` (`TTML_ImageUpdaterRegionNew`).
    pub fn new(p_pic: Option<Arc<TtmlPicture>>) -> Self {
        Self {
            origin: TtmlImageCoord::default(),
            extent: TtmlImageCoord::default(),
            i_flags: 0,
            p_pic,
        }
    }
}

/// Allocates a new TTML image updater region (`TTML_ImageUpdaterRegionNew`).
pub fn ttml_image_updater_region_new(p_pic: Option<Arc<TtmlPicture>>) -> TtmlImageUpdaterRegion {
    TtmlImageUpdaterRegion::new(p_pic)
}

/// Releases a TTML image updater region and its picture reference (`TTML_ImageUpdaterRegionDelete`).
pub fn ttml_image_updater_region_delete(mut region: TtmlImageUpdaterRegion) {
    region.p_pic = None;
}

/// Rendered subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureRegion {
    pub p_picture: Arc<TtmlPicture>,
    pub i_x: i32,
    pub i_y: i32,
    pub i_align: u32,
    pub b_absolute: bool,
    pub b_in_window: bool,
}

/// Creates a subpicture region wrapping `p_pic` (`subpicture_region_ForPicture`).
pub fn subpicture_region_for_picture(p_pic: Option<&Arc<TtmlPicture>>) -> Option<SubpictureRegion> {
    let pic = p_pic?;
    Some(SubpictureRegion {
        p_picture: Arc::clone(pic),
        i_x: 0,
        i_y: 0,
        i_align: 0,
        b_absolute: false,
        b_in_window: false,
    })
}

/// Video destination snapshot inside `vlc_spu_updater_configuration`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpuUpdaterVideoConfig {
    pub video_dst: Option<VideoFormat>,
}

/// Updater configuration passed to `TTML_ImageSpuUpdate` (`struct vlc_spu_updater_configuration`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpuUpdaterConfiguration {
    pub current: SpuUpdaterVideoConfig,
    pub previous: SpuUpdaterVideoConfig,
}

/// Updater state (`ttml_image_updater_sys_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TtmlImageUpdaterSys {
    pub regions: Vec<TtmlImageUpdaterRegion>,
}

impl TtmlImageUpdaterSys {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a region to the updater list (`TTML_ImageSpuAppendRegion`).
    pub fn append_region(&mut self, region: TtmlImageUpdaterRegion) {
        self.regions.push(region);
    }

    /// Releases all stored updater regions (`TTML_ImageSpuDestroy` helper).
    pub fn clear(&mut self) {
        self.regions.clear();
    }
}

/// Appends a region to `p_sys` (`TTML_ImageSpuAppendRegion`).
pub fn ttml_image_spu_append_region(
    p_sys: &mut TtmlImageUpdaterSys,
    p_new: TtmlImageUpdaterRegion,
) {
    p_sys.append_region(p_new);
}

/// Function-table callbacks mirroring `struct vlc_spu_updater_ops`.
#[derive(Copy, Clone)]
pub struct VlcSpuUpdaterOps {
    pub update: fn(&mut Subpicture, &SpuUpdaterConfiguration),
    pub destroy: fn(&mut Subpicture),
}

impl std::fmt::Debug for VlcSpuUpdaterOps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcSpuUpdaterOps").finish_non_exhaustive()
    }
}

/// Default updater ops matching `spu_ops` in `decoder_NewTTML_ImageSpu`.
pub const TTML_IMAGE_SPU_OPS: VlcSpuUpdaterOps = VlcSpuUpdaterOps {
    update: ttml_image_spu_update,
    destroy: ttml_image_spu_destroy,
};

/// Subpicture updater handle (`subpicture_updater_t`).
#[derive(Debug, Clone)]
pub struct SubpictureUpdater {
    pub sys: TtmlImageUpdaterSys,
    pub ops: VlcSpuUpdaterOps,
}

impl Default for SubpictureUpdater {
    fn default() -> Self {
        Self {
            sys: TtmlImageUpdaterSys::new(),
            ops: TTML_IMAGE_SPU_OPS,
        }
    }
}

/// Subpicture object (`subpicture_t`).
#[derive(Debug, Clone)]
pub struct Subpicture {
    pub regions: Vec<SubpictureRegion>,
    pub updater: SubpictureUpdater,
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
}

impl Subpicture {
    pub fn new(updater: SubpictureUpdater) -> Self {
        Self {
            regions: Vec::new(),
            updater,
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
        }
    }

    /// Invokes the configured `update` callback.
    pub fn update(&mut self, cfg: &SpuUpdaterConfiguration) {
        (self.updater.ops.update)(self, cfg);
    }

    /// Invokes the configured `destroy` callback.
    pub fn destroy(&mut self) {
        (self.updater.ops.destroy)(self);
    }
}

/// Updates `p_spu->regions` when the destination visible dimensions change (`TTML_ImageSpuUpdate`).
///
/// Note from upstream:
/// SMPTE-TT image profile requires no scaling, and even if it would,
/// it does not store the necessary original pic size.
pub fn ttml_image_spu_update(p_spu: &mut Subpicture, cfg: &SpuUpdaterConfiguration) {
    let Some(p_fmt_dst) = cfg.current.video_dst.as_ref() else {
        return;
    };

    if let Some(p_fmt_prev) = cfg.previous.video_dst.as_ref()
        && p_fmt_dst.i_visible_width == p_fmt_prev.i_visible_width
        && p_fmt_dst.i_visible_height == p_fmt_prev.i_visible_height
    {
        return;
    }

    p_spu.regions.clear();

    for p_updtregion in &p_spu.updater.sys.regions {
        let Some(mut r) = subpicture_region_for_picture(p_updtregion.p_pic.as_ref()) else {
            return;
        };

        r.b_absolute = true;
        r.b_in_window = false;
        r.i_align = SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP;

        r.i_x = if (p_updtregion.i_flags & ORIGIN_X_IS_RATIO) != 0 {
            (p_updtregion.origin.x * p_fmt_dst.i_visible_width as f32) as i32
        } else {
            p_updtregion.origin.x as i32
        };

        r.i_y = if (p_updtregion.i_flags & ORIGIN_Y_IS_RATIO) != 0 {
            (p_updtregion.origin.y * p_fmt_dst.i_visible_height as f32) as i32
        } else {
            p_updtregion.origin.y as i32
        };

        p_spu.regions.push(r);
    }
}

/// Destroys the TTML updater state attached to `p_spu` (`TTML_ImageSpuDestroy`).
pub fn ttml_image_spu_destroy(p_spu: &mut Subpicture) {
    p_spu.updater.sys.clear();
}

/// Minimal decoder interface for creating a subpicture (`decoder_NewSubpicture`).
pub trait SubpictureDecoder {
    fn new_subpicture(&mut self, updater: SubpictureUpdater) -> VlcResult<Subpicture>;
}

/// Default `SubpictureDecoder` implementation for standalone callers.
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultSubpictureDecoder;

impl SubpictureDecoder for DefaultSubpictureDecoder {
    fn new_subpicture(&mut self, updater: SubpictureUpdater) -> VlcResult<Subpicture> {
        Ok(Subpicture::new(updater))
    }
}

/// Allocates a new TTML image subpicture with updater callbacks wired (`decoder_NewTTML_ImageSpu`).
pub fn decoder_new_ttml_image_spu<D: SubpictureDecoder>(p_dec: &mut D) -> VlcResult<Subpicture> {
    let sys = TtmlImageUpdaterSys::new();
    let updater = SubpictureUpdater {
        sys,
        ops: TTML_IMAGE_SPU_OPS,
    };
    p_dec.new_subpicture(updater)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pic(w: u32, h: u32) -> Arc<TtmlPicture> {
        Arc::new(TtmlPicture::new(
            VideoFormat::with_visible_size(w, h),
            vec![0xff; 16],
        ))
    }

    #[test]
    fn test_region_new_and_append_preserves_order() {
        let mut sys = TtmlImageUpdaterSys::new();
        let mut r1 = ttml_image_updater_region_new(Some(make_pic(64, 32)));
        r1.origin = TtmlImageCoord::new(10.0, 20.0);
        r1.extent = TtmlImageCoord::new(64.0, 32.0);
        let mut r2 = ttml_image_updater_region_new(Some(make_pic(128, 64)));
        r2.i_flags = ORIGIN_X_IS_RATIO | ORIGIN_Y_IS_RATIO | EXTENT_X_IS_RATIO | EXTENT_Y_IS_RATIO;
        r2.origin = TtmlImageCoord::new(0.25, 0.5);

        ttml_image_spu_append_region(&mut sys, r1);
        ttml_image_spu_append_region(&mut sys, r2);

        assert_eq!(sys.regions.len(), 2);
        assert_eq!(sys.regions[0].origin, TtmlImageCoord::new(10.0, 20.0));
        assert_eq!(
            sys.regions[1].i_flags,
            ORIGIN_X_IS_RATIO | ORIGIN_Y_IS_RATIO | EXTENT_X_IS_RATIO | EXTENT_Y_IS_RATIO
        );
    }

    #[test]
    fn test_spu_update_skips_unchanged_dimensions() {
        let mut dec = DefaultSubpictureDecoder;
        let mut spu = decoder_new_ttml_image_spu(&mut dec).expect("spu allocation should succeed");
        let mut r = ttml_image_updater_region_new(Some(make_pic(32, 32)));
        r.origin = TtmlImageCoord::new(5.0, 7.0);
        ttml_image_spu_append_region(&mut spu.updater.sys, r);

        let initial_cfg = SpuUpdaterConfiguration {
            current: SpuUpdaterVideoConfig {
                video_dst: Some(VideoFormat::with_visible_size(1920, 1080)),
            },
            previous: SpuUpdaterVideoConfig { video_dst: None },
        };
        spu.update(&initial_cfg);
        assert_eq!(spu.regions.len(), 1);
        assert_eq!(spu.regions[0].i_x, 5);

        // Mutate region coordinates manually to detect if an unchanged update overwrites them.
        spu.regions[0].i_x = 999;
        let unchanged_cfg = SpuUpdaterConfiguration {
            current: SpuUpdaterVideoConfig {
                video_dst: Some(VideoFormat::with_visible_size(1920, 1080)),
            },
            previous: SpuUpdaterVideoConfig {
                video_dst: Some(VideoFormat::with_visible_size(1920, 1080)),
            },
        };
        spu.update(&unchanged_cfg);
        assert_eq!(spu.regions[0].i_x, 999);
    }

    #[test]
    fn test_spu_update_computes_ratio_and_pixel_coords() {
        let mut dec = DefaultSubpictureDecoder;
        let mut spu = decoder_new_ttml_image_spu(&mut dec).unwrap();

        let mut abs_region = ttml_image_updater_region_new(Some(make_pic(100, 50)));
        abs_region.origin = TtmlImageCoord::new(42.9, 18.2);
        abs_region.i_flags = 0;

        let mut ratio_region = ttml_image_updater_region_new(Some(make_pic(100, 50)));
        ratio_region.origin = TtmlImageCoord::new(0.25, 0.5);
        ratio_region.i_flags = ORIGIN_X_IS_RATIO | ORIGIN_Y_IS_RATIO;

        ttml_image_spu_append_region(&mut spu.updater.sys, abs_region);
        ttml_image_spu_append_region(&mut spu.updater.sys, ratio_region);

        let cfg = SpuUpdaterConfiguration {
            current: SpuUpdaterVideoConfig {
                video_dst: Some(VideoFormat::with_visible_size(1280, 720)),
            },
            previous: SpuUpdaterVideoConfig {
                video_dst: Some(VideoFormat::with_visible_size(640, 360)),
            },
        };
        spu.update(&cfg);

        assert_eq!(spu.regions.len(), 2);
        assert_eq!(spu.regions[0].i_x, 42);
        assert_eq!(spu.regions[0].i_y, 18);
        assert!(spu.regions[0].b_absolute);
        assert!(!spu.regions[0].b_in_window);
        assert_eq!(
            spu.regions[0].i_align,
            SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP
        );

        assert_eq!(spu.regions[1].i_x, 320);
        assert_eq!(spu.regions[1].i_y, 360);
    }

    #[test]
    fn test_spu_update_early_return_on_missing_picture() {
        let mut dec = DefaultSubpictureDecoder;
        let mut spu = decoder_new_ttml_image_spu(&mut dec).unwrap();

        ttml_image_spu_append_region(&mut spu.updater.sys, ttml_image_updater_region_new(Some(make_pic(10, 10))));
        ttml_image_spu_append_region(&mut spu.updater.sys, ttml_image_updater_region_new(None));
        ttml_image_spu_append_region(&mut spu.updater.sys, ttml_image_updater_region_new(Some(make_pic(20, 20))));

        let cfg = SpuUpdaterConfiguration {
            current: SpuUpdaterVideoConfig {
                video_dst: Some(VideoFormat::with_visible_size(800, 600)),
            },
            previous: SpuUpdaterVideoConfig { video_dst: None },
        };
        spu.update(&cfg);
        assert_eq!(spu.regions.len(), 1);
    }

    #[test]
    fn test_decoder_failure_and_destroy() {
        struct FailingDecoder;
        impl SubpictureDecoder for FailingDecoder {
            fn new_subpicture(&mut self, _updater: SubpictureUpdater) -> VlcResult<Subpicture> {
                Err(VlcError::NoMem)
            }
        }

        let mut fail_dec = FailingDecoder;
        assert_eq!(decoder_new_ttml_image_spu(&mut fail_dec).unwrap_err(), VlcError::NoMem);

        let mut ok_dec = DefaultSubpictureDecoder;
        let mut spu = decoder_new_ttml_image_spu(&mut ok_dec).unwrap();
        let region = ttml_image_updater_region_new(Some(make_pic(16, 16)));
        ttml_image_spu_append_region(&mut spu.updater.sys, region.clone());
        assert_eq!(spu.updater.sys.regions.len(), 1);

        spu.destroy();
        assert!(spu.updater.sys.regions.is_empty());

        ttml_image_updater_region_delete(region);
    }
}
