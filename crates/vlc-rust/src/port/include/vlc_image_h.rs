//! Pure-Rust port of `videolan/vlc` `include/vlc_image.h` — wrapper for image
//! reading, writing, conversion, and format/extension/MIME fourcc resolution.
//!
//! Provenance: ported from `videolan/vlc` `include/vlc_image.h` (and matching
//! fourcc lookup tables from `src/misc/image.c` / `include/vlc_fourcc.h`).
//! Copyright (C) 2004 VLC authors and VideoLAN (Gildas Bazin).
//! Licensed under LGPL-2.1-or-later.

use std::collections::VecDeque;

use crate::prelude::*;

/// Sentinel representing an unrecognized or unset fourcc (`0`).
pub const VLC_FOURCC_NONE: VlcFourcc = VlcFourcc(0);

/// Standard VLC image codec fourccs used by `image_Type2Fourcc`,
/// `image_Ext2Fourcc`, and `image_Mime2Fourcc`.
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const VLC_CODEC_JPEGLS: VlcFourcc = VlcFourcc::from_bytes(*b"MJLS");
pub const VLC_CODEC_BPG: VlcFourcc = VlcFourcc::from_bytes([b'B', b'P', b'G', 0xFB]);
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
pub const VLC_CODEC_PGM: VlcFourcc = VlcFourcc::from_bytes(*b"pgm ");
pub const VLC_CODEC_PGMYUV: VlcFourcc = VlcFourcc::from_bytes(*b"pgmy");
pub const VLC_CODEC_PBM: VlcFourcc = VlcFourcc::from_bytes(*b"pbm ");
pub const VLC_CODEC_PAM: VlcFourcc = VlcFourcc::from_bytes(*b"pam ");
pub const VLC_CODEC_TARGA: VlcFourcc = VlcFourcc::from_bytes(*b"tga ");
pub const VLC_CODEC_BMP: VlcFourcc = VlcFourcc::from_bytes(*b"bmp ");
pub const VLC_CODEC_FARBFELD: VlcFourcc = VlcFourcc::from_bytes(*b"farb");
pub const VLC_CODEC_PNM: VlcFourcc = VlcFourcc::from_bytes(*b"pnm ");
pub const VLC_CODEC_XPM: VlcFourcc = VlcFourcc::from_bytes(*b"xpm ");
pub const VLC_CODEC_XCF: VlcFourcc = VlcFourcc::from_bytes(*b"xcf ");
pub const VLC_CODEC_PCX: VlcFourcc = VlcFourcc::from_bytes(*b"pcx ");
pub const VLC_CODEC_GIF: VlcFourcc = VlcFourcc::from_bytes(*b"gif ");
pub const VLC_CODEC_QOI: VlcFourcc = VlcFourcc::from_bytes(*b"qoif");
pub const VLC_CODEC_SVG: VlcFourcc = VlcFourcc::from_bytes(*b"svg ");
pub const VLC_CODEC_TIFF: VlcFourcc = VlcFourcc::from_bytes(*b"tiff");
pub const VLC_CODEC_WEBP: VlcFourcc = VlcFourcc::from_bytes(*b"WEBP");
pub const VLC_CODEC_LBM: VlcFourcc = VlcFourcc::from_bytes(*b"lbm ");
pub const VLC_CODEC_PPM: VlcFourcc = VlcFourcc::from_bytes(*b"ppm ");

const EXT_TABLE: &[(VlcFourcc, &str)] = &[
    (VLC_CODEC_JPEG, "jpeg"),
    (VLC_CODEC_JPEG, "jpg"),
    (VLC_CODEC_JPEGLS, "ljpg"),
    (VLC_CODEC_BPG, "bpg"),
    (VLC_CODEC_PNG, "png"),
    (VLC_CODEC_PGM, "pgm"),
    (VLC_CODEC_PGMYUV, "pgmyuv"),
    (VLC_CODEC_PBM, "pbm"),
    (VLC_CODEC_PAM, "pam"),
    (VLC_CODEC_TARGA, "tga"),
    (VLC_CODEC_BMP, "bmp"),
    (VLC_CODEC_FARBFELD, "farb"),
    (VLC_CODEC_PNM, "pnm"),
    (VLC_CODEC_XPM, "xpm"),
    (VLC_CODEC_XCF, "xcf"),
    (VLC_CODEC_PCX, "pcx"),
    (VLC_CODEC_GIF, "gif"),
    (VLC_CODEC_QOI, "qoi"),
    (VLC_CODEC_SVG, "svg"),
    (VLC_CODEC_TIFF, "tif"),
    (VLC_CODEC_TIFF, "tiff"),
    (VLC_CODEC_WEBP, "webp"),
    (VLC_CODEC_LBM, "lbm"),
    (VLC_CODEC_PPM, "ppm"),
];

const MIME_TABLE: &[(VlcFourcc, &str)] = &[
    (VLC_CODEC_BMP, "image/bmp"),
    (VLC_CODEC_BMP, "image/x-bmp"),
    (VLC_CODEC_BMP, "image/x-bitmap"),
    (VLC_CODEC_BMP, "image/x-ms-bmp"),
    (VLC_CODEC_PNM, "image/x-portable-anymap"),
    (VLC_CODEC_PNM, "image/x-portable-bitmap"),
    (VLC_CODEC_PNM, "image/x-portable-graymap"),
    (VLC_CODEC_PNM, "image/x-portable-pixmap"),
    (VLC_CODEC_GIF, "image/gif"),
    (VLC_CODEC_JPEG, "image/jpeg"),
    (VLC_CODEC_BPG, "image/bpg"),
    (VLC_CODEC_FARBFELD, "image/farbfeld"),
    (VLC_CODEC_PCX, "image/pcx"),
    (VLC_CODEC_PNG, "image/png"),
    (VLC_CODEC_QOI, "image/qoi"),
    (VLC_CODEC_SVG, "image/svg+xml"),
    (VLC_CODEC_TIFF, "image/tiff"),
    (VLC_CODEC_TARGA, "image/x-tga"),
    (VLC_CODEC_WEBP, "image/webp"),
    (VLC_CODEC_XPM, "image/x-xpixmap"),
];

/// Video/image format descriptor mirroring `video_format_t` fields used by
/// `image_handler_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageVideoFormat {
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

impl Default for ImageVideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_FOURCC_NONE,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
        }
    }
}

impl ImageVideoFormat {
    /// Creates a new `ImageVideoFormat` with square pixels (`sar = 1:1`) and
    /// full visible extent matching `width x height`.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
        }
    }

    /// Resolves unspecified dimensions/chroma/SAR in `target` from `self`,
    /// preserving aspect ratio when only one of width or height is given
    /// (matching `ImageRead` / `ImageConvert` in `src/misc/image.c`).
    pub fn resolve_target_format(&self, target: &mut Self) {
        if target.chroma == VLC_FOURCC_NONE {
            target.chroma = self.chroma;
        }
        if target.width == 0 && target.height != 0 && self.height != 0 && self.sar.den != 0 {
            let num = (self.width as u64)
                .saturating_mul(self.sar.num as u64)
                .saturating_mul(target.height as u64);
            let den = (self.height as u64).saturating_mul(self.sar.den as u64);
            if den != 0 {
                target.width = (num / den) as u32;
            }
        }
        if target.height == 0 && target.width != 0 && self.width != 0 && self.sar.num != 0 {
            let num = (self.height as u64)
                .saturating_mul(self.sar.den as u64)
                .saturating_mul(target.width as u64);
            let den = (self.width as u64).saturating_mul(self.sar.num as u64);
            if den != 0 {
                target.height = (num / den) as u32;
            }
        }
        if target.width == 0 {
            target.width = self.width;
        }
        if target.height == 0 {
            target.height = self.height;
        }
        if target.visible_width == 0 {
            target.visible_width = target.width;
        }
        if target.visible_height == 0 {
            target.visible_height = target.height;
        }
        if target.sar.num == 0 {
            target.sar.num = self.sar.num;
        }
        if target.sar.den == 0 {
            target.sar.den = self.sar.den;
        }
    }
}

/// Elementary stream format descriptor mirroring `es_format_t` for image input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: ImageVideoFormat,
    pub extra: Vec<u8>,
}

impl Default for ImageEsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VLC_FOURCC_NONE,
            video: ImageVideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

impl ImageEsFormat {
    /// Initializes a `Video` elementary stream format for image decoding.
    pub fn new_video(codec: VlcFourcc, mut video: ImageVideoFormat) -> Self {
        if video.chroma == VLC_FOURCC_NONE {
            video.chroma = codec;
        }
        Self {
            cat: EsCategory::Video,
            codec,
            video,
            extra: Vec::new(),
        }
    }
}

/// Decoded image buffer mirroring `picture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagePicture {
    pub format: ImageVideoFormat,
    pub data: Vec<u8>,
    pub pts: VlcTick,
}

impl ImagePicture {
    pub fn new(format: ImageVideoFormat, data: Vec<u8>) -> Self {
        Self {
            format,
            data,
            pts: VLC_TICK_INVALID,
        }
    }
}

/// Thread-local picture FIFO mirroring `picture_fifo_t` (`outfifo`).
#[derive(Debug, Clone, Default)]
pub struct PictureFifo {
    queue: VecDeque<ImagePicture>,
}

impl PictureFifo {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
        }
    }

    pub fn push(&mut self, pic: ImagePicture) {
        self.queue.push_back(pic);
    }

    pub fn pop(&mut self) -> Option<ImagePicture> {
        self.queue.pop_front()
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }
}

/// Lightweight parent object descriptor mirroring `vlc_object_t *p_parent`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObjectHandle {
    pub name: String,
}

impl VlcObjectHandle {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Cached decoder state mirroring `decoder_t *p_dec` on `image_handler_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageDecoderState {
    pub fmt_in: ImageEsFormat,
    pub fmt_out: ImageEsFormat,
}

/// Cached encoder state mirroring `encoder_t *p_enc` on `image_handler_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageEncoderState {
    pub fmt_in: ImageEsFormat,
    pub fmt_out: ImageEsFormat,
}

/// Cached video converter state mirroring `filter_t *p_converter` on `image_handler_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageConverterState {
    pub fmt_in: ImageVideoFormat,
    pub fmt_out: ImageVideoFormat,
}

/// Callback type for `image_handler_t::pf_read`.
pub type ImageReadFn = fn(
    &mut ImageHandler,
    &VlcFrame,
    &ImageEsFormat,
    &mut ImageVideoFormat,
) -> VlcResult<ImagePicture>;

/// Callback type for `image_handler_t::pf_read_url`.
pub type ImageReadUrlFn =
    fn(&mut ImageHandler, &str, &mut ImageVideoFormat) -> VlcResult<ImagePicture>;

/// Callback type for `image_handler_t::pf_write`.
pub type ImageWriteFn = fn(
    &mut ImageHandler,
    &ImagePicture,
    &ImageVideoFormat,
    VlcFourcc,
    &ImageVideoFormat,
) -> VlcResult<VlcFrame>;

/// Callback type for `image_handler_t::pf_write_url`.
pub type ImageWriteUrlFn = fn(
    &mut ImageHandler,
    &ImagePicture,
    &ImageVideoFormat,
    VlcFourcc,
    &ImageVideoFormat,
    &str,
) -> VlcResult<()>;

/// Callback type for `image_handler_t::pf_convert`.
pub type ImageConvertFn = fn(
    &mut ImageHandler,
    &ImagePicture,
    &ImageVideoFormat,
    &mut ImageVideoFormat,
) -> VlcResult<ImagePicture>;

/// Pure-Rust representation of VLC `struct image_handler_t`.
#[derive(Debug, Clone, Default)]
pub struct ImageHandler {
    pub pf_read: Option<ImageReadFn>,
    pub pf_read_url: Option<ImageReadUrlFn>,
    pub pf_write: Option<ImageWriteFn>,
    pub pf_write_url: Option<ImageWriteUrlFn>,
    pub pf_convert: Option<ImageConvertFn>,

    pub parent: Option<VlcObjectHandle>,
    pub dec: Option<ImageDecoderState>,
    pub enc: Option<ImageEncoderState>,
    pub converter: Option<ImageConverterState>,
    pub outfifo: PictureFifo,
}

impl ImageHandler {
    /// Creates a new `ImageHandler` instance (`image_HandlerCreate`).
    pub fn create(parent: Option<VlcObjectHandle>) -> Self {
        Self {
            parent,
            outfifo: PictureFifo::new(),
            ..Self::default()
        }
    }

    /// Reads/decodes an encoded image block (`image_Read`).
    pub fn read(
        &mut self,
        block: &VlcFrame,
        fmt_in: &ImageEsFormat,
        fmt_out: &mut ImageVideoFormat,
    ) -> VlcResult<ImagePicture> {
        if fmt_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg(
                "image_Read requires EsCategory::Video input".to_string(),
            ));
        }
        if let Some(cb) = self.pf_read {
            cb(self, block, fmt_in, fmt_out)
        } else {
            Err(VlcError::Unsupported(format!(
                "no image decoder registered for {}",
                fmt_in.video.chroma
            )))
        }
    }

    /// Reads/decodes an image from a URL or filesystem path (`image_ReadUrl`).
    pub fn read_url(
        &mut self,
        url: &str,
        fmt_out: &mut ImageVideoFormat,
    ) -> VlcResult<ImagePicture> {
        if url.is_empty() {
            return Err(VlcError::InvalidArg("empty image URL".to_string()));
        }
        if let Some(cb) = self.pf_read_url {
            cb(self, url, fmt_out)
        } else {
            Err(VlcError::Unsupported(format!(
                "no image URL reader registered for '{url}'"
            )))
        }
    }

    /// Encodes a picture into an image frame (`image_Write`).
    pub fn write(
        &mut self,
        pic: &ImagePicture,
        fmt_in: &ImageVideoFormat,
        codec: VlcFourcc,
        fmt_out: &ImageVideoFormat,
    ) -> VlcResult<VlcFrame> {
        if codec == VLC_FOURCC_NONE {
            return Err(VlcError::InvalidArg(
                "image_Write requires a non-zero output fourcc".to_string(),
            ));
        }
        if let Some(cb) = self.pf_write {
            cb(self, pic, fmt_in, codec, fmt_out)
        } else {
            Err(VlcError::Unsupported(format!(
                "no image encoder registered for {codec}"
            )))
        }
    }

    /// Encodes a picture and writes it to a URL/path (`image_WriteUrl`).
    ///
    /// When `codec` is `VLC_FOURCC_NONE`, derives the codec from `url`'s
    /// extension via `image_ext_to_fourcc` (mirroring `ImageWriteUrl` in
    /// `src/misc/image.c`).
    pub fn write_url(
        &mut self,
        pic: &ImagePicture,
        fmt_in: &ImageVideoFormat,
        codec: VlcFourcc,
        fmt_out: &ImageVideoFormat,
        url: &str,
    ) -> VlcResult<()> {
        if url.is_empty() {
            return Err(VlcError::InvalidArg("empty output URL".to_string()));
        }
        let resolved_codec = if codec == VLC_FOURCC_NONE {
            image_ext_to_fourcc(url)
        } else {
            codec
        };
        if resolved_codec == VLC_FOURCC_NONE {
            return Err(VlcError::Unsupported(format!(
                "cannot infer image codec from '{url}'"
            )));
        }
        if let Some(cb) = self.pf_write_url {
            cb(self, pic, fmt_in, resolved_codec, fmt_out, url)
        } else {
            Err(VlcError::Unsupported(format!(
                "no image URL writer registered for {resolved_codec}"
            )))
        }
    }

    /// Converts/scales a picture from `fmt_in` to `fmt_out` (`image_Convert`).
    pub fn convert(
        &mut self,
        pic: &ImagePicture,
        fmt_in: &ImageVideoFormat,
        fmt_out: &mut ImageVideoFormat,
    ) -> VlcResult<ImagePicture> {
        fmt_in.resolve_target_format(fmt_out);
        if let Some(cb) = self.pf_convert {
            cb(self, pic, fmt_in, fmt_out)
        } else {
            Err(VlcError::Unsupported(format!(
                "no image converter registered from {} to {}",
                fmt_in.chroma, fmt_out.chroma
            )))
        }
    }
}

/// Allocates and initializes an `ImageHandler` (`image_HandlerCreate`).
pub fn image_handler_create(parent: Option<VlcObjectHandle>) -> ImageHandler {
    ImageHandler::create(parent)
}

/// Releases an `ImageHandler` and its cached decoder/encoder/converter state
/// (`image_HandlerDelete`).
pub fn image_handler_delete(mut handler: ImageHandler) {
    handler.dec = None;
    handler.enc = None;
    handler.converter = None;
    handler.outfifo.clear();
}

/// Reads an image from an encoded frame (`image_Read` macro).
pub fn image_read(
    handler: &mut ImageHandler,
    block: &VlcFrame,
    fmt_in: &ImageEsFormat,
    fmt_out: &mut ImageVideoFormat,
) -> VlcResult<ImagePicture> {
    handler.read(block, fmt_in, fmt_out)
}

/// Reads an image from a URL or path (`image_ReadUrl` macro).
pub fn image_read_url(
    handler: &mut ImageHandler,
    url: &str,
    fmt_out: &mut ImageVideoFormat,
) -> VlcResult<ImagePicture> {
    handler.read_url(url, fmt_out)
}

/// Encodes a picture to an image frame (`image_Write` macro).
pub fn image_write(
    handler: &mut ImageHandler,
    pic: &ImagePicture,
    fmt_in: &ImageVideoFormat,
    codec: VlcFourcc,
    fmt_out: &ImageVideoFormat,
) -> VlcResult<VlcFrame> {
    handler.write(pic, fmt_in, codec, fmt_out)
}

/// Encodes a picture and writes it to a URL/path (`image_WriteUrl` macro).
pub fn image_write_url(
    handler: &mut ImageHandler,
    pic: &ImagePicture,
    fmt_in: &ImageVideoFormat,
    codec: VlcFourcc,
    fmt_out: &ImageVideoFormat,
    url: &str,
) -> VlcResult<()> {
    handler.write_url(pic, fmt_in, codec, fmt_out, url)
}

/// Converts a picture between video formats (`image_Convert` macro).
pub fn image_convert(
    handler: &mut ImageHandler,
    pic: &ImagePicture,
    fmt_in: &ImageVideoFormat,
    fmt_out: &mut ImageVideoFormat,
) -> VlcResult<ImagePicture> {
    handler.convert(pic, fmt_in, fmt_out)
}

/// Maps an image type name (case-insensitive, e.g. `"png"`, `"JPEG"`) to its
/// `VlcFourcc`, or `VlcFourcc(0)` if unknown (`image_Type2Fourcc`).
pub fn image_type_to_fourcc(name: &str) -> VlcFourcc {
    for &(codec, ext) in EXT_TABLE {
        if ext.eq_ignore_ascii_case(name) {
            return codec;
        }
    }
    VLC_FOURCC_NONE
}

/// Extracts the file extension after the last `'.'` in `name` and maps it to a
/// `VlcFourcc`, or `VlcFourcc(0)` if absent or unknown (`image_Ext2Fourcc`).
pub fn image_ext_to_fourcc(name: &str) -> VlcFourcc {
    let Some((_, ext)) = name.rsplit_once('.') else {
        return VLC_FOURCC_NONE;
    };
    image_type_to_fourcc(ext)
}

/// Maps a MIME type string (exact match, e.g. `"image/png"`) to its
/// `VlcFourcc`, or `VlcFourcc(0)` if unknown (`image_Mime2Fourcc`).
pub fn image_mime_to_fourcc(mime: &str) -> VlcFourcc {
    for &(codec, entry) in MIME_TABLE {
        if entry == mime {
            return codec;
        }
    }
    VLC_FOURCC_NONE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_image_type_to_fourcc_lookup() {
        assert_eq!(image_type_to_fourcc("png"), VLC_CODEC_PNG);
        assert_eq!(image_type_to_fourcc("JPEG"), VLC_CODEC_JPEG);
        assert_eq!(image_type_to_fourcc("jpg"), VLC_CODEC_JPEG);
        assert_eq!(image_type_to_fourcc("ljpg"), VLC_CODEC_JPEGLS);
        assert_eq!(image_type_to_fourcc("bpg"), VLC_CODEC_BPG);
        assert_eq!(image_type_to_fourcc("tif"), VLC_CODEC_TIFF);
        assert_eq!(image_type_to_fourcc("tiff"), VLC_CODEC_TIFF);
        assert_eq!(image_type_to_fourcc("webp"), VLC_CODEC_WEBP);
        assert_eq!(image_type_to_fourcc("qoi"), VLC_CODEC_QOI);
        assert_eq!(image_type_to_fourcc("unknown"), VLC_FOURCC_NONE);
    }

    #[test]
    fn test_image_ext_to_fourcc_lookup() {
        assert_eq!(image_ext_to_fourcc("cover.jpg"), VLC_CODEC_JPEG);
        assert_eq!(image_ext_to_fourcc("/tmp/archive.v1.PNG"), VLC_CODEC_PNG);
        assert_eq!(image_ext_to_fourcc(".webp"), VLC_CODEC_WEBP);
        assert_eq!(image_ext_to_fourcc("no_extension"), VLC_FOURCC_NONE);
        assert_eq!(image_ext_to_fourcc("trailing_dot."), VLC_FOURCC_NONE);
    }

    #[test]
    fn test_image_mime_to_fourcc_lookup() {
        assert_eq!(image_mime_to_fourcc("image/png"), VLC_CODEC_PNG);
        assert_eq!(image_mime_to_fourcc("image/jpeg"), VLC_CODEC_JPEG);
        assert_eq!(image_mime_to_fourcc("image/svg+xml"), VLC_CODEC_SVG);
        assert_eq!(image_mime_to_fourcc("image/x-ms-bmp"), VLC_CODEC_BMP);
        assert_eq!(image_mime_to_fourcc("image/x-xpixmap"), VLC_CODEC_XPM);
        assert_eq!(image_mime_to_fourcc("IMAGE/PNG"), VLC_FOURCC_NONE);
        assert_eq!(image_mime_to_fourcc("video/mp4"), VLC_FOURCC_NONE);
    }

    #[test]
    fn test_video_format_dimension_resolution() {
        let src = ImageVideoFormat {
            chroma: VLC_CODEC_PNG,
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(25, 1),
        };
        let mut target = ImageVideoFormat {
            height: 540,
            ..ImageVideoFormat::default()
        };
        src.resolve_target_format(&mut target);
        assert_eq!(target.chroma, VLC_CODEC_PNG);
        assert_eq!(target.width, 960);
        assert_eq!(target.height, 540);
        assert_eq!(target.visible_width, 960);
        assert_eq!(target.visible_height, 540);

        let zero_sar_src = ImageVideoFormat {
            sar: VlcRational::new(0, 0),
            ..src
        };
        let mut zero_target = ImageVideoFormat {
            width: 640,
            ..ImageVideoFormat::default()
        };
        zero_sar_src.resolve_target_format(&mut zero_target);
        assert_eq!(zero_target.width, 640);
        assert_eq!(zero_target.height, 1080);
    }

    #[test]
    fn test_image_handler_lifecycle_and_callbacks() {
        fn mock_read(
            handler: &mut ImageHandler,
            block: &VlcFrame,
            fmt_in: &ImageEsFormat,
            fmt_out: &mut ImageVideoFormat,
        ) -> VlcResult<ImagePicture> {
            fmt_in.video.resolve_target_format(fmt_out);
            let pic = ImagePicture::new(fmt_out.clone(), block.data.clone());
            handler.outfifo.push(pic.clone());
            Ok(pic)
        }

        let mut handler = image_handler_create(Some(VlcObjectHandle::new("libvlc")));
        handler.pf_read = Some(mock_read);

        let bad_es = ImageEsFormat::default();
        let frame = VlcFrame::new(vec![1, 2, 3, 4]);
        let mut out_fmt = ImageVideoFormat::default();
        assert!(matches!(
            image_read(&mut handler, &frame, &bad_es, &mut out_fmt),
            Err(VlcError::InvalidArg(_))
        ));

        let good_es =
            ImageEsFormat::new_video(VLC_CODEC_PNG, ImageVideoFormat::new(VLC_CODEC_PNG, 32, 16));
        let pic = image_read(&mut handler, &frame, &good_es, &mut out_fmt)
            .expect("mock_read should succeed");
        assert_eq!(pic.format.width, 32);
        assert_eq!(pic.format.height, 16);
        assert_eq!(handler.outfifo.len(), 1);
        assert!(handler.outfifo.pop().is_some());

        image_handler_delete(handler);
    }
}
