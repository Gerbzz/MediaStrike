//! Pure-Rust port of `videolan/vlc` `src/video_output/vout_spuregion_helper.h`.
//!
//! Upstream source: `src/video_output/vout_spuregion_helper.h`
//! Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of entries in a [`VideoPalette`] (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Palettized YUV chroma fourcc (`VLC_CODEC_YUVP`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");

/// Palettized RGB chroma fourcc (`VLC_CODEC_RGBP`).
pub const VLC_CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");

/// Converts 8-bit `(R, G, B)` values to studio-swing YUV floating-point channels
/// matching upstream `RGB2YUV(R, G, B)`.
#[inline]
pub fn rgb2yuv_f64(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    (
        (0.257 * r) + (0.504 * g) + (0.098 * b) + 16.0,
        -(0.148 * r) - (0.291 * g) + (0.439 * b) + 128.0,
        (0.439 * r) - (0.368 * g) - (0.071 * b) + 128.0,
    )
}

/// Converts 8-bit `(R, G, B)` values to truncated `[Y, U, V]` bytes
/// matching `uint8_t entry[] = { RGB2YUV(r, g, b) }`.
#[inline]
pub fn rgb2yuv(r: u8, g: u8, b: u8) -> [u8; 3] {
    let (y, u, v) = rgb2yuv_f64(r as f64, g as f64, b as f64);
    [y as u8, u as u8, v as u8]
}

/// Converts a packed `0x00RRGGBB` value to YUV floating-point channels
/// matching upstream `HEX2YUV(rgb)`.
#[inline]
pub fn hex2yuv_f64(rgb: u32) -> (f64, f64, f64) {
    rgb2yuv_f64(
        (rgb >> 16) as f64,
        ((rgb & 0xFF00) >> 8) as f64,
        (rgb & 0xFF) as f64,
    )
}

/// Converts a packed `0x00RRGGBB` value to `[Y, U, V]` bytes.
#[inline]
pub fn hex2yuv(rgb: u32) -> [u8; 3] {
    let (y, u, v) = hex2yuv_f64(rgb);
    [y as u8, u as u8, v as u8]
}

/// Video palette data (`video_palette_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPalette {
    pub i_entries: usize,
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            i_entries: 0,
            palette: [[0; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

impl VideoPalette {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Picture plane buffer and geometry (`plane_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plane {
    pub p_pixels: Vec<u8>,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_pixel_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

impl Plane {
    /// Creates a zero-initialized plane buffer with `i_lines * i_pitch` bytes.
    pub fn new(
        i_lines: usize,
        i_pitch: usize,
        i_visible_lines: usize,
        i_visible_pitch: usize,
    ) -> Self {
        Self {
            p_pixels: vec![0; i_lines.saturating_mul(i_pitch)],
            i_lines,
            i_pitch,
            i_pixel_pitch: 1,
            i_visible_lines,
            i_visible_pitch,
        }
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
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
    pub p_palette: Option<Box<VideoPalette>>,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc::default(),
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            p_palette: None,
        }
    }
}

impl VideoFormat {
    /// Initializes a [`VideoFormat`] with the given chroma (`video_format_Init`).
    pub fn init(i_chroma: VlcFourcc) -> Self {
        Self {
            i_chroma,
            ..Self::default()
        }
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub p_picture: Option<Picture>,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub i_x: i32,
    pub i_y: i32,
    pub i_align: i32,
    pub i_alpha: i32,
}

impl Default for SubpictureRegion {
    fn default() -> Self {
        Self {
            fmt: VideoFormat::default(),
            p_picture: None,
            b_absolute: false,
            b_in_window: false,
            i_x: i32::MAX,
            i_y: i32::MAX,
            i_align: 0,
            i_alpha: 0xff,
        }
    }
}

impl SubpictureRegion {
    /// Creates a [`SubpictureRegion`] wrapping a [`Picture`] (`subpicture_region_ForPicture`).
    pub fn for_picture(mut pic: Picture) -> VlcResult<Self> {
        if (pic.format.i_chroma == VLC_CODEC_YUVP || pic.format.i_chroma == VLC_CODEC_RGBP)
            && pic.format.p_palette.is_none()
        {
            pic.format.p_palette = Some(Box::default());
        }

        Ok(Self {
            fmt: pic.format.clone(),
            p_picture: Some(pic),
            ..Self::default()
        })
    }
}

/// Logger interface (`struct vlc_logger`).
pub trait VlcLogger: Send + Sync + fmt::Debug {
    fn log(&self, level: i32, message: &str);
}

/// Minimal VLC object context fields used by `spuregion_CreateFromPicture` (`vlc_object_t`).
#[derive(Debug, Default, Clone)]
pub struct VlcObject {
    pub logger: Option<Arc<dyn VlcLogger>>,
    pub no_interact: bool,
}

/// Image loader interface (`image_handler_t` / `image_ReadUrl`).
pub trait SpuImageHandler {
    fn read_url(&mut self, uri: &str, fmt: &mut VideoFormat) -> VlcResult<Picture>;
}

/// Populates a YUVA gradient palette with `i_splits` entries interpolating
/// linearly in RGB from `argb1` to `argb2` (`spuregion_CreateVGradientPalette`).
///
/// The alpha byte of every palette entry is taken from `argb1 >> 24`, matching
/// upstream VLC behavior.
pub fn spuregion_create_v_gradient_palette(
    p_palette: &mut VideoPalette,
    i_splits: u8,
    argb1: u32,
    argb2: u32,
) {
    let rgb1 = argb1 & 0x00FF_FFFF;
    let rgb2 = argb2 & 0x00FF_FFFF;
    let alpha = (argb1 >> 24) as u8;
    let splits = i_splits as u32;

    for i in 0..i_splits {
        let w1 = (i_splits - i) as u32;
        let w2 = i as u32;

        let r = (((rgb1 >> 16) * w1) + ((rgb2 >> 16) * w2)) / splits;
        let g = ((((rgb1 >> 8) & 0xFF) * w1) + (((rgb2 >> 8) & 0xFF) * w2)) / splits;
        let b = (((rgb1 & 0xFF) * w1) + ((rgb2 & 0xFF) * w2)) / splits;

        let [y, u, v] = rgb2yuv(r as u8, g as u8, b as u8);
        p_palette.palette[i as usize] = [y, u, v, alpha];
    }
    p_palette.i_entries = i_splits as usize;
}

/// Fills a palettized [`Plane`] with vertical gradient band indices `0..i_splits`
/// (`spuregion_CreateVGradientFill`).
pub fn spuregion_create_v_gradient_fill(p: &mut Plane, i_splits: u8) -> VlcResult<()> {
    if i_splits == 0 {
        return Err(VlcError::InvalidArg("i_splits must be greater than 0".into()));
    }
    if p.i_visible_lines > p.i_lines {
        return Err(VlcError::InvalidArg(
            "i_visible_lines cannot exceed i_lines".into(),
        ));
    }
    let required_bytes = p
        .i_lines
        .checked_mul(p.i_pitch)
        .ok_or_else(|| VlcError::InvalidArg("plane byte size overflow".into()))?;
    if p.p_pixels.len() < required_bytes {
        return Err(VlcError::InvalidArg(
            "plane pixel buffer is smaller than i_lines * i_pitch".into(),
        ));
    }

    let splits = i_splits as usize;
    let i_split = p.i_visible_lines / splits;
    let i_left = (p.i_visible_lines % splits) + p.i_lines - p.i_visible_lines;

    for i in 0..splits {
        let start = p.i_pitch * (i * i_split);
        let len = p.i_pitch * i_split;
        p.p_pixels[start..start + len].fill(i as u8);
    }

    let tail_start = p.i_pitch * (splits - 1) * i_split;
    let tail_len = p.i_pitch * i_left;
    p.p_pixels[tail_start..tail_start + tail_len].fill((splits - 1) as u8);

    Ok(())
}

struct VlcObjectRestoreGuard<'a> {
    obj: &'a mut VlcObject,
    logger: Option<Arc<dyn VlcLogger>>,
    no_interact: bool,
}

impl Drop for VlcObjectRestoreGuard<'_> {
    fn drop(&mut self) {
        self.obj.no_interact = self.no_interact;
        self.obj.logger = self.logger.take();
    }
}

/// Loads an image from `psz_uri` via `image_handler_create` while temporarily
/// suppressing logging and interaction on `p_this`, then wraps the decoded
/// picture into a [`SubpictureRegion`] (`spuregion_CreateFromPicture`).
pub fn spuregion_create_from_picture<F, H>(
    p_this: &mut VlcObject,
    p_fmt: &mut VideoFormat,
    psz_uri: &str,
    image_handler_create: F,
) -> VlcResult<SubpictureRegion>
where
    F: FnOnce(&VlcObject) -> Option<H>,
    H: SpuImageHandler,
{
    let saved_logger = p_this.logger.take();
    let saved_no_interact = p_this.no_interact;
    p_this.logger = None;
    p_this.no_interact = true;

    let guard = VlcObjectRestoreGuard {
        obj: p_this,
        logger: saved_logger,
        no_interact: saved_no_interact,
    };

    let pic_result = if let Some(mut handler) = image_handler_create(guard.obj) {
        handler.read_url(psz_uri, p_fmt)
    } else {
        Err(VlcError::NoObj)
    };

    drop(guard);

    let pic = pic_result?;
    SubpictureRegion::for_picture(pic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct DummyLogger;

    impl VlcLogger for DummyLogger {
        fn log(&self, _level: i32, _message: &str) {}
    }

    struct MockImageHandler {
        saw_logger_none: bool,
        saw_no_interact_true: bool,
        fail: bool,
    }

    impl SpuImageHandler for MockImageHandler {
        fn read_url(&mut self, uri: &str, fmt: &mut VideoFormat) -> VlcResult<Picture> {
            assert!(self.saw_logger_none);
            assert!(self.saw_no_interact_true);
            if self.fail || uri.is_empty() {
                return Err(VlcError::NotFound(uri.to_string()));
            }
            fmt.i_width = 64;
            fmt.i_height = 32;
            Ok(Picture {
                format: fmt.clone(),
                planes: vec![Plane::new(32, 64, 32, 64)],
            })
        }
    }

    #[test]
    fn rgb2yuv_and_hex2yuv_match_bt601_studio_constants() {
        assert_eq!(rgb2yuv(0, 0, 0), [16, 128, 128]);
        assert_eq!(rgb2yuv(255, 255, 255), [235, 128, 128]);
        assert_eq!(hex2yuv(0x00FF_0000), rgb2yuv(255, 0, 0));
        assert_eq!(hex2yuv(0x0000_FF00), rgb2yuv(0, 255, 0));
        assert_eq!(hex2yuv(0x0000_00FF), rgb2yuv(0, 0, 255));
    }

    #[test]
    fn create_v_gradient_palette_interpolates_rgb_and_preserves_alpha() {
        let mut pal = VideoPalette::new();
        spuregion_create_v_gradient_palette(&mut pal, 4, 0x80_000000, 0x20_FFFFFF);

        assert_eq!(pal.i_entries, 4);
        assert_eq!(pal.palette[0], [16, 128, 128, 0x80]);
        // At i = 2 with splits = 4: r = g = b = (255 * 2) / 4 = 127
        let expected_mid = rgb2yuv(127, 127, 127);
        assert_eq!(
            pal.palette[2],
            [expected_mid[0], expected_mid[1], expected_mid[2], 0x80]
        );

        spuregion_create_v_gradient_palette(&mut pal, 0, 0xFF_112233, 0xFF_445566);
        assert_eq!(pal.i_entries, 0);
    }

    #[test]
    fn create_v_gradient_fill_populates_bands_and_rejects_invalid_inputs() {
        let mut plane = Plane::new(6, 4, 6, 4);
        spuregion_create_v_gradient_fill(&mut plane, 3).unwrap();

        for line in 0..2 {
            assert_eq!(&plane.p_pixels[line * 4..(line + 1) * 4], &[0, 0, 0, 0]);
        }
        for line in 2..4 {
            assert_eq!(&plane.p_pixels[line * 4..(line + 1) * 4], &[1, 1, 1, 1]);
        }
        for line in 4..6 {
            assert_eq!(&plane.p_pixels[line * 4..(line + 1) * 4], &[2, 2, 2, 2]);
        }

        assert!(matches!(
            spuregion_create_v_gradient_fill(&mut plane, 0),
            Err(VlcError::InvalidArg(_))
        ));

        let mut bad_plane = Plane::new(4, 4, 5, 4);
        assert!(matches!(
            spuregion_create_v_gradient_fill(&mut bad_plane, 2),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn create_from_picture_suppresses_and_restores_object_state() {
        let logger: Arc<dyn VlcLogger> = Arc::new(DummyLogger);
        let mut obj = VlcObject {
            logger: Some(Arc::clone(&logger)),
            no_interact: false,
        };
        let mut fmt = VideoFormat::init(VLC_CODEC_YUVP);

        let region = spuregion_create_from_picture(&mut obj, &mut fmt, "file:///osd.png", |o| {
            Some(MockImageHandler {
                saw_logger_none: o.logger.is_none(),
                saw_no_interact_true: o.no_interact,
                fail: false,
            })
        })
        .expect("should build subpicture region");

        assert!(obj.logger.is_some());
        assert!(!obj.no_interact);
        assert_eq!(region.i_alpha, 0xff);
        assert_eq!(region.fmt.i_width, 64);
        assert_eq!(region.fmt.i_height, 32);
        assert!(region.fmt.p_palette.is_some());
        assert!(region.p_picture.is_some());

        let err = spuregion_create_from_picture(&mut obj, &mut fmt, "file:///missing.png", |o| {
            Some(MockImageHandler {
                saw_logger_none: o.logger.is_none(),
                saw_no_interact_true: o.no_interact,
                fail: true,
            })
        });
        assert!(matches!(err, Err(VlcError::NotFound(_))));
        assert!(obj.logger.is_some());
        assert!(!obj.no_interact);
    }

    #[test]
    fn create_from_picture_restores_state_when_handler_creation_fails() {
        let mut obj = VlcObject {
            logger: Some(Arc::new(DummyLogger)),
            no_interact: false,
        };
        let mut fmt = VideoFormat::default();

        let err = spuregion_create_from_picture::<_, MockImageHandler>(
            &mut obj,
            &mut fmt,
            "file:///logo.png",
            |o| {
                assert!(o.logger.is_none());
                assert!(o.no_interact);
                None
            },
        );

        assert_eq!(err, Err(VlcError::NoObj));
        assert!(obj.logger.is_some());
        assert!(!obj.no_interact);
    }
}
