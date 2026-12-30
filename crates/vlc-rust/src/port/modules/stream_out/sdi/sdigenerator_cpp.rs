//! Pure-Rust port of `modules/stream_out/sdi/SDIGenerator.cpp` (`videolan/vlc`).
//!
//! SDI image and sound generators (`sdi::Generator::Picture`).
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/sdi/SDIGenerator.cpp` (and `SDIGenerator.hpp`)
//! - Copyright © 2014-2016 VideoLAN and VideoLAN Authors
//! - Copyright © 2018-2019 VideoLabs
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Video picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Transposed,
    AntiTransposed,
    HFlipped,
    VFlipped,
    Rotated180,
    Rotated270,
    Rotated90,
}

/// Multiview / stereoscopic mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D,
    SideBySide,
    TopBottom,
    RowSequential,
    ColumnSequential,
    Checkerboard,
    FrameSequential,
}

/// 256-entry RGBA video palette (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub entries: usize,
    pub palette: [[u8; 4]; 256],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: 0,
            palette: [[0; 4]; 256],
        }
    }
}

/// Video format description (`video_format_t`).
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
    pub palette: Option<VideoPalette>,
    pub orientation: VideoOrientation,
    pub multiview_mode: VideoMultiviewMode,
    pub multiview_right_eye_first: bool,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::init(VlcFourcc(0))
    }
}

impl VideoFormat {
    /// Mirrors `video_format_Init(p_src, i_chroma)`.
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 0,
            sar_den: 0,
            frame_rate: 0,
            frame_rate_base: 0,
            palette: None,
            orientation: VideoOrientation::Normal,
            multiview_mode: VideoMultiviewMode::Mode2D,
            multiview_right_eye_first: false,
        }
    }

    /// Mirrors `video_format_Setup(...)` for an already initialized format.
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
        self.visible_width = visible_width;
        self.height = height;
        self.visible_height = visible_height;
        self.x_offset = 0;
        self.y_offset = 0;
        self.orientation = VideoOrientation::Normal;
        let (num, den) = ureduce(sar_num, sar_den);
        self.sar_num = num;
        self.sar_den = den;
    }

    /// Mirrors `video_format_Copy(p_dst, p_src)`.
    pub fn copy_from(&mut self, src: &Self) {
        *self = src.clone();
    }

    /// Mirrors `video_format_Clean(p_src)`.
    pub fn clean(&mut self) {
        *self = Self::init(VlcFourcc(0));
    }

    /// Mirrors `video_format_IsSameChroma(f1, f2)`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }

    /// Mirrors `video_format_IsSimilar(f1, f2)`.
    pub fn is_similar(&self, other: &Self) -> bool {
        if !self.is_same_chroma(other) {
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
        if self.orientation != other.orientation {
            return false;
        }
        if self.multiview_mode != other.multiview_mode {
            return false;
        }
        true
    }
}

/// Reduces `(num, den)` by their GCD (`vlc_ureduce` with unlimited denominator).
fn ureduce(num: u32, den: u32) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 0);
    }
    if den == 0 {
        return (1, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    let g = gcd(num, den);
    (num / g, den / g)
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

/// Decoded/converted video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub nb_fields: u32,
    pub progressive: bool,
    pub top_field_first: bool,
}

impl Picture {
    /// Creates a new picture for the given `VideoFormat` and planes.
    pub fn new(format: VideoFormat, planes: Vec<PicturePlane>) -> Self {
        Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
            nb_fields: 2,
            progressive: true,
            top_field_first: false,
        }
    }
}

/// Lightweight VLC object context (`vlc_object_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObject {
    pub name: String,
}

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Abstract image handler mirroring `image_handler_t` (`image_ReadUrl` / `image_Convert`).
pub trait ImageHandler {
    /// Mirrors `image_ReadUrl(img, psz_file, &in)`.
    ///
    /// Implementations may update `fmt_in` (for instance setting the decoded chroma)
    /// while loading the image from `file_url`.
    fn read_url(&mut self, file_url: &str, fmt_in: &mut VideoFormat) -> VlcResult<Picture>;

    /// Mirrors `image_Convert(img, png, &in, &dummy)`.
    ///
    /// Implementations convert `src` (described by `fmt_in`) into `fmt_out`.
    fn convert(
        &mut self,
        src: &Picture,
        fmt_in: &VideoFormat,
        fmt_out: &mut VideoFormat,
    ) -> VlcResult<Picture>;
}

/// Factory creating an `ImageHandler` for a `VlcObject` (`image_HandlerCreate`).
pub trait ImageHandlerFactory {
    type Handler: ImageHandler;

    fn create(&mut self, obj: Option<&VlcObject>) -> Option<Self::Handler>;
}

/// SDI media generator (`sdi::Generator`).
pub struct Generator;

impl Generator {
    /// Loads and converts an image file into a `Picture` matching `fmt`.
    ///
    /// Mirrors `sdi::Generator::Picture(vlc_object_t *obj, const char *psz_file, const video_format_t *fmt)`:
    /// 1. Creates an `ImageHandler` via `factory.create(obj)`.
    /// 2. Initializes an input `VideoFormat` with chroma `0` and `width`/`height` taken from `fmt`
    ///    with `1:1` SAR (`video_format_Setup(&in, 0, fmt->i_width, fmt->i_height, fmt->i_width, fmt->i_height, 1, 1)`).
    /// 3. Reads the image URL (`image_ReadUrl`).
    /// 4. Clones `fmt` into `dummy` (`video_format_Copy`) and converts the picture (`image_Convert`).
    /// 5. Verifies `dummy.is_similar(fmt)`; if not similar, discards the converted picture and returns an error.
    pub fn picture<F: ImageHandlerFactory>(
        obj: Option<&VlcObject>,
        factory: &mut F,
        file_url: &str,
        fmt: &VideoFormat,
    ) -> VlcResult<Picture> {
        if file_url.is_empty() {
            return Err(VlcError::InvalidArg("empty image file URL".into()));
        }

        let mut img = factory
            .create(obj)
            .ok_or_else(|| VlcError::Generic("failed to create image handler".into()))?;

        let mut in_fmt = VideoFormat::init(VlcFourcc(0));
        in_fmt.setup(
            VlcFourcc(0),
            fmt.width,
            fmt.height,
            fmt.width,
            fmt.height,
            1,
            1,
        );

        let png = img.read_url(file_url, &mut in_fmt)?;

        let mut dummy = VideoFormat::default();
        dummy.copy_from(fmt);

        let converted = img.convert(&png, &in_fmt, &mut dummy)?;

        if !dummy.is_similar(fmt) {
            return Err(VlcError::Unsupported(
                "converted image format does not match target SDI format".into(),
            ));
        }

        Ok(converted)
    }

    /// Nullable-style convenience wrapper matching C++ `picture_t *` returning `None` on failure.
    pub fn picture_opt<F: ImageHandlerFactory>(
        obj: Option<&VlcObject>,
        factory: &mut F,
        file_url: &str,
        fmt: &VideoFormat,
    ) -> Option<Picture> {
        Self::picture(obj, factory, file_url, fmt).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockHandler {
        read_chroma: VlcFourcc,
        force_mismatch_width: Option<u32>,
        fail_read: bool,
    }

    impl ImageHandler for MockHandler {
        fn read_url(&mut self, file_url: &str, fmt_in: &mut VideoFormat) -> VlcResult<Picture> {
            if self.fail_read {
                return Err(VlcError::NotFound(file_url.to_string()));
            }
            fmt_in.chroma = self.read_chroma;
            Ok(Picture::new(
                fmt_in.clone(),
                vec![PicturePlane {
                    pixels: vec![0x80; (fmt_in.width * fmt_in.height * 4) as usize],
                    lines: fmt_in.height as usize,
                    pitch: (fmt_in.width * 4) as usize,
                    pixel_pitch: 4,
                    visible_lines: fmt_in.visible_height as usize,
                    visible_pitch: (fmt_in.visible_width * 4) as usize,
                }],
            ))
        }

        fn convert(
            &mut self,
            src: &Picture,
            _fmt_in: &VideoFormat,
            fmt_out: &mut VideoFormat,
        ) -> VlcResult<Picture> {
            if let Some(w) = self.force_mismatch_width {
                fmt_out.width = w;
            }
            Ok(Picture::new(fmt_out.clone(), src.planes.clone()))
        }
    }

    struct MockFactory {
        return_none: bool,
        read_chroma: VlcFourcc,
        force_mismatch_width: Option<u32>,
        fail_read: bool,
    }

    impl ImageHandlerFactory for MockFactory {
        type Handler = MockHandler;

        fn create(&mut self, _obj: Option<&VlcObject>) -> Option<Self::Handler> {
            if self.return_none {
                None
            } else {
                Some(MockHandler {
                    read_chroma: self.read_chroma,
                    force_mismatch_width: self.force_mismatch_width,
                    fail_read: self.fail_read,
                })
            }
        }
    }

    fn target_1080p_uyvy() -> VideoFormat {
        let mut fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"UYVY"));
        fmt.setup(
            VlcFourcc::from_bytes(*b"UYVY"),
            16,
            16,
            16,
            16,
            1,
            1,
        );
        fmt
    }

    #[test]
    fn generator_picture_succeeds_when_formats_are_similar() {
        let target = target_1080p_uyvy();
        let obj = VlcObject::new("sdi");
        let mut factory = MockFactory {
            return_none: false,
            read_chroma: VlcFourcc::from_bytes(*b"RGBA"),
            force_mismatch_width: None,
            fail_read: false,
        };

        let pic = Generator::picture(Some(&obj), &mut factory, "file:///slate.png", &target)
            .expect("expected matching converted picture");
        assert_eq!(pic.format, target);
        assert_eq!(pic.planes.len(), 1);
        assert_eq!(pic.planes[0].lines, 16);
    }

    #[test]
    fn generator_picture_rejects_dissimilar_converted_format() {
        let target = target_1080p_uyvy();
        let mut factory = MockFactory {
            return_none: false,
            read_chroma: VlcFourcc::from_bytes(*b"RGBA"),
            force_mismatch_width: Some(32),
            fail_read: false,
        };

        let err = Generator::picture(None, &mut factory, "slate.png", &target).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert!(Generator::picture_opt(None, &mut factory, "slate.png", &target).is_none());
    }

    #[test]
    fn generator_picture_handles_missing_handler_and_read_error() {
        let target = target_1080p_uyvy();

        let mut no_handler = MockFactory {
            return_none: true,
            read_chroma: VlcFourcc(0),
            force_mismatch_width: None,
            fail_read: false,
        };
        assert!(matches!(
            Generator::picture(None, &mut no_handler, "slate.png", &target),
            Err(VlcError::Generic(_))
        ));

        let mut missing_file = MockFactory {
            return_none: false,
            read_chroma: VlcFourcc(0),
            force_mismatch_width: None,
            fail_read: true,
        };
        assert!(matches!(
            Generator::picture(None, &mut missing_file, "missing.png", &target),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn video_format_setup_and_similarity_check_sar_reduction() {
        let mut f1 = VideoFormat::init(VlcFourcc(0));
        f1.setup(VlcFourcc::from_bytes(*b"I420"), 1920, 1080, 1920, 1080, 4, 4);
        assert_eq!(f1.sar_num, 1);
        assert_eq!(f1.sar_den, 1);

        let mut f2 = VideoFormat::init(VlcFourcc(0));
        f2.setup(VlcFourcc::from_bytes(*b"I420"), 1920, 1080, 1920, 1080, 2, 2);
        assert!(f1.is_similar(&f2));

        f2.orientation = VideoOrientation::Rotated90;
        assert!(!f1.is_similar(&f2));
    }
}
