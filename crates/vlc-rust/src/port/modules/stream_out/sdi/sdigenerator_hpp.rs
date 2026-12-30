//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/SDIGenerator.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/sdi/SDIGenerator.hpp` (VideoLAN / VideoLabs, 2014-2019)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Declares the `sdi::Generator` interface for generating/loading SDI still
//! pictures conforming to a target `VideoFormat`.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Upstream relative path of the ported VLC header.
pub const UPSTREAM_PATH: &str = "modules/stream_out/sdi/SDIGenerator.hpp";

/// Minimal pure-Rust representation of `video_format_t` required by `sdi::Generator`.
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
    pub frame_rate: VlcRational,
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
            frame_rate: VlcRational::default(),
        }
    }
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with the given chroma and dimensions (1:1 SAR).
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        let mut fmt = Self::default();
        fmt.setup(chroma, width, height, width, height, 1, 1);
        fmt
    }

    /// Configures chroma, coded/visible dimensions, and sample aspect ratio (`video_format_Setup`).
    #[allow(clippy::too_many_arguments)]
    pub fn setup(
        &mut self,
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) {
        self.chroma = chroma;
        self.width = width;
        self.height = height;
        self.visible_width = visible_width;
        self.visible_height = visible_height;
        self.x_offset = 0;
        self.y_offset = 0;
        self.sar = VlcRational::new(sar_num, sar_den);
    }

    /// Validates that dimensions, offsets, and SAR are well-formed.
    pub fn validate(&self) -> VlcResult<()> {
        if self.width == 0 || self.height == 0 {
            return Err(VlcError::InvalidArg(
                "video format width and height must be non-zero".to_string(),
            ));
        }
        if self.visible_width == 0 || self.visible_height == 0 {
            return Err(VlcError::InvalidArg(
                "video format visible dimensions must be non-zero".to_string(),
            ));
        }
        if self.x_offset.saturating_add(self.visible_width) > self.width
            || self.y_offset.saturating_add(self.visible_height) > self.height
        {
            return Err(VlcError::InvalidArg(
                "visible region exceeds coded video dimensions".to_string(),
            ));
        }
        if self.sar.num > 0 && self.sar.den == 0 {
            return Err(VlcError::InvalidArg(
                "video format SAR denominator must be non-zero".to_string(),
            ));
        }
        Ok(())
    }

    /// Checks whether two formats share the same chroma, geometry, and SAR (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.chroma != other.chroma
            || self.width != other.width
            || self.height != other.height
            || self.visible_width != other.visible_width
            || self.visible_height != other.visible_height
            || self.x_offset != other.x_offset
            || self.y_offset != other.y_offset
        {
            return false;
        }

        if self.sar.den == 0 || other.sar.den == 0 {
            self.sar == other.sar
        } else {
            u64::from(self.sar.num) * u64::from(other.sar.den)
                == u64::from(other.sar.num) * u64::from(self.sar.den)
        }
    }
}

/// Single memory plane within a `Picture` (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
    pub pixel_pitch: usize,
}

impl PicturePlane {
    /// Allocates a zeroed plane buffer for the given dimensions and pixel stride.
    pub fn new_zeroed(lines: usize, pitch: usize, pixel_pitch: usize) -> VlcResult<Self> {
        let size = lines
            .checked_mul(pitch)
            .ok_or(VlcError::InvalidArg("plane buffer size overflow".to_string()))?;
        Ok(Self {
            pixels: vec![0u8; size],
            pitch,
            lines,
            visible_pitch: pitch,
            visible_lines: lines,
            pixel_pitch,
        })
    }
}

/// Decoded video frame (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u8,
}

impl Picture {
    /// Allocates a blank picture matching `format` using standard plane geometry for common chromas.
    pub fn from_format(format: VideoFormat) -> VlcResult<Self> {
        format.validate()?;
        let w = format.width as usize;
        let h = format.height as usize;
        let chroma = format.chroma.to_bytes();

        let planes = match &chroma {
            b"UYVY" | b"YUY2" | b"YUYV" => {
                vec![PicturePlane::new_zeroed(h, w.saturating_mul(2), 2)?]
            }
            b"RV24" | b"RGB3" => {
                vec![PicturePlane::new_zeroed(h, w.saturating_mul(3), 3)?]
            }
            b"RV32" | b"RGBA" | b"BGRA" | b"ARGB" => {
                vec![PicturePlane::new_zeroed(h, w.saturating_mul(4), 4)?]
            }
            b"I420" | b"YV12" | b"J420" => {
                let cw = w.div_ceil(2);
                let ch = h.div_ceil(2);
                vec![
                    PicturePlane::new_zeroed(h, w, 1)?,
                    PicturePlane::new_zeroed(ch, cw, 1)?,
                    PicturePlane::new_zeroed(ch, cw, 1)?,
                ]
            }
            b"NV12" | b"NV21" => {
                let ch = h.div_ceil(2);
                vec![
                    PicturePlane::new_zeroed(h, w, 1)?,
                    PicturePlane::new_zeroed(ch, w.div_ceil(2).saturating_mul(2), 2)?,
                ]
            }
            b"GREY" => vec![PicturePlane::new_zeroed(h, w, 1)?],
            _ => {
                // Packed 4-byte-per-pixel fallback when an opaque/unknown chroma is requested.
                vec![PicturePlane::new_zeroed(h, w.saturating_mul(4), 4)?]
            }
        };

        Ok(Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
            progressive: true,
            top_field_first: false,
            nb_fields: 2,
        })
    }

    /// Wraps pre-built planes into a `Picture` after validating the format.
    pub fn from_planes(format: VideoFormat, planes: Vec<PicturePlane>) -> VlcResult<Self> {
        format.validate()?;
        if planes.is_empty() {
            return Err(VlcError::InvalidArg(
                "picture must contain at least one plane".to_string(),
            ));
        }
        Ok(Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
            progressive: true,
            top_field_first: false,
            nb_fields: 2,
        })
    }

    /// Returns the number of allocated memory planes.
    pub fn plane_count(&self) -> usize {
        self.planes.len()
    }
}

/// Abstract image handler mirroring VLC's `image_handler_t` (`image_ReadUrl` / `image_Convert`).
pub trait ImageLoader {
    /// Reads an image from `file_url` into a picture and updates `out_fmt` with the decoded format.
    fn read_url(
        &self,
        obj: &VlcObject,
        file_url: &str,
        out_fmt: &mut VideoFormat,
    ) -> VlcResult<Picture>;

    /// Converts `src` from `src_fmt` into `dst_fmt`.
    fn convert(
        &self,
        obj: &VlcObject,
        src: &Picture,
        src_fmt: &VideoFormat,
        dst_fmt: &mut VideoFormat,
    ) -> VlcResult<Picture>;
}

/// Minimal pure-Rust representation of `vlc_object_t` passed to `sdi::Generator::Picture`.
#[derive(Clone, Default)]
pub struct VlcObject {
    pub name: String,
    image_loader: Option<Arc<dyn ImageLoader + Send + Sync>>,
}

impl fmt::Debug for VlcObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcObject")
            .field("name", &self.name)
            .field("has_image_loader", &self.image_loader.is_some())
            .finish()
    }
}

impl VlcObject {
    /// Creates a named `VlcObject` without an attached `ImageLoader`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            image_loader: None,
        }
    }

    /// Attaches an `ImageLoader` (equivalent to providing `image_HandlerCreate` capability).
    pub fn with_image_loader(mut self, loader: Arc<dyn ImageLoader + Send + Sync>) -> Self {
        self.image_loader = Some(loader);
        self
    }

    /// Replaces or clears the attached `ImageLoader`.
    pub fn set_image_loader(&mut self, loader: Option<Arc<dyn ImageLoader + Send + Sync>>) {
        self.image_loader = loader;
    }

    /// Returns a reference to the attached `ImageLoader`, if present.
    pub fn image_loader(&self) -> Option<&(dyn ImageLoader + Send + Sync)> {
        self.image_loader.as_deref()
    }
}

/// Pure-Rust counterpart of `sdi::Generator` from `SDIGenerator.hpp`.
pub struct Generator;

impl Generator {
    /// Loads and converts an image file into a `Picture` matching `fmt` (`sdi::Generator::Picture`).
    ///
    /// Mirrors upstream `SDIGenerator.hpp` / `SDIGenerator.cpp`:
    /// 1. Validates `file` and target `fmt`.
    /// 2. Acquires the image handler attached to `obj`.
    /// 3. Reads `file` using an input `VideoFormat` initialized with chroma `0`, target width/height, and 1:1 SAR.
    /// 4. Converts the decoded picture to `fmt` and verifies `is_similar(fmt)`.
    pub fn picture(obj: &VlcObject, file: &str, fmt: &VideoFormat) -> VlcResult<Picture> {
        let loader = obj.image_loader().ok_or(VlcError::NoObj)?;
        Self::picture_with_loader(obj, file, fmt, loader)
    }

    /// Same contract as [`Generator::picture`], using an explicitly supplied [`ImageLoader`].
    pub fn picture_with_loader<L: ImageLoader + ?Sized>(
        obj: &VlcObject,
        file: &str,
        fmt: &VideoFormat,
        loader: &L,
    ) -> VlcResult<Picture> {
        if file.is_empty() || file.contains('\0') {
            return Err(VlcError::InvalidArg(
                "image file path must be non-empty and valid".to_string(),
            ));
        }
        fmt.validate()?;

        let mut in_fmt = VideoFormat::default();
        in_fmt.setup(
            VlcFourcc(0),
            fmt.width,
            fmt.height,
            fmt.width,
            fmt.height,
            1,
            1,
        );

        let decoded = loader.read_url(obj, file, &mut in_fmt)?;

        let mut converted_fmt = fmt.clone();
        let converted = loader.convert(obj, &decoded, &in_fmt, &mut converted_fmt)?;

        if !converted_fmt.is_similar(fmt) || !converted.format.is_similar(fmt) {
            return Err(VlcError::Unsupported(
                "converted picture format does not match requested SDI video format".to_string(),
            ));
        }

        Ok(converted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct MockLoader {
        saw_zero_chroma_input: AtomicBool,
        mismatch_on_convert: bool,
    }

    impl ImageLoader for MockLoader {
        fn read_url(
            &self,
            _obj: &VlcObject,
            file_url: &str,
            out_fmt: &mut VideoFormat,
        ) -> VlcResult<Picture> {
            if file_url == "missing.png" {
                return Err(VlcError::NotFound(file_url.to_string()));
            }
            if out_fmt.chroma == VlcFourcc(0) && out_fmt.sar == VlcRational::new(1, 1) {
                self.saw_zero_chroma_input.store(true, Ordering::Relaxed);
            }
            out_fmt.chroma = VlcFourcc::from_bytes(*b"RGBA");
            Picture::from_format(out_fmt.clone())
        }

        fn convert(
            &self,
            _obj: &VlcObject,
            _src: &Picture,
            _src_fmt: &VideoFormat,
            dst_fmt: &mut VideoFormat,
        ) -> VlcResult<Picture> {
            if self.mismatch_on_convert {
                dst_fmt.width = dst_fmt.width.saturating_add(16);
                dst_fmt.visible_width = dst_fmt.width;
            }
            Picture::from_format(dst_fmt.clone())
        }
    }

    #[test]
    fn upstream_constant_and_input_validation() {
        assert_eq!(UPSTREAM_PATH, "modules/stream_out/sdi/SDIGenerator.hpp");

        let obj = VlcObject::new("sdi-test");
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"UYVY"), 1920, 1080);

        // No loader attached -> NoObj
        assert_eq!(Generator::picture(&obj, "bars.png", &fmt), Err(VlcError::NoObj));

        let loader = MockLoader {
            saw_zero_chroma_input: AtomicBool::new(false),
            mismatch_on_convert: false,
        };
        assert!(matches!(
            Generator::picture_with_loader(&obj, "", &fmt, &loader),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            Generator::picture_with_loader(&obj, "bad\0path.png", &fmt, &loader),
            Err(VlcError::InvalidArg(_))
        ));

        let bad_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"UYVY"), 0, 1080);
        assert!(matches!(
            Generator::picture_with_loader(&obj, "bars.png", &bad_fmt, &loader),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn picture_loads_and_converts_matching_sdi_format() {
        let loader = Arc::new(MockLoader {
            saw_zero_chroma_input: AtomicBool::new(false),
            mismatch_on_convert: false,
        });
        let obj = VlcObject::new("sdi-out").with_image_loader(loader.clone());
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"UYVY"), 1280, 720);

        let pic = Generator::picture(&obj, "colorbar.png", &fmt).expect("picture generation succeeds");
        assert!(loader.saw_zero_chroma_input.load(Ordering::Relaxed));
        assert!(pic.format.is_similar(&fmt));
        assert_eq!(pic.plane_count(), 1);
        assert_eq!(pic.planes[0].pixels.len(), 1280 * 720 * 2);
    }

    #[test]
    fn picture_rejects_dissimilar_converted_format() {
        let loader = Arc::new(MockLoader {
            saw_zero_chroma_input: AtomicBool::new(false),
            mismatch_on_convert: true,
        });
        let obj = VlcObject::new("sdi-out").with_image_loader(loader);
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"UYVY"), 1920, 1080);

        let err = Generator::picture(&obj, "colorbar.png", &fmt).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn video_format_is_similar_handles_equivalent_sar_and_mismatches() {
        let mut a = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 720, 576);
        a.sar = VlcRational::new(16, 15);

        let mut b = a.clone();
        b.sar = VlcRational::new(32, 30);
        assert!(a.is_similar(&b));

        b.visible_height = 574;
        assert!(!a.is_similar(&b));

        b.visible_height = 576;
        b.chroma = VlcFourcc::from_bytes(*b"UYVY");
        assert!(!a.is_similar(&b));
    }
}
