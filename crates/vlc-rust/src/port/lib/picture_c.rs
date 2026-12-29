//! Pure-Rust port of `videolan/vlc` `lib/picture.c` (`libvlc` API picture management).
//!
//! Upstream provenance:
//! - File: `lib/picture.c` (alongside declarations from `lib/picture_internal.h` and
//!   `include/vlc/libvlc_picture.h`)
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - Author: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`),
//!   or GNU General Public License v2.0 or later (`GPL-2.0-or-later`) as distributed
//!   with VLC.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use crate::prelude::*;

/// FourCC for PNG image codec (`VLC_CODEC_PNG`).
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
/// FourCC for JPEG image codec (`VLC_CODEC_JPEG`).
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
/// FourCC for WebP image codec (`VLC_CODEC_WEBP`).
pub const VLC_CODEC_WEBP: VlcFourcc = VlcFourcc::from_bytes(*b"WEBP");
/// FourCC for 32-bit ARGB pixel format (`VLC_CODEC_ARGB`).
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
/// FourCC for 32-bit RGBA pixel format (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
/// FourCC for BMP image codec (`VLC_CODEC_BMP`).
pub const VLC_CODEC_BMP: VlcFourcc = VlcFourcc::from_bytes(*b"bmp ");
/// FourCC for GIF image codec (`VLC_CODEC_GIF`).
pub const VLC_CODEC_GIF: VlcFourcc = VlcFourcc::from_bytes(*b"gif ");
/// FourCC for TIFF image codec (`VLC_CODEC_TIFF`).
pub const VLC_CODEC_TIFF: VlcFourcc = VlcFourcc::from_bytes(*b"tiff");
/// FourCC for SVG image codec (`VLC_CODEC_SVG`).
pub const VLC_CODEC_SVG: VlcFourcc = VlcFourcc::from_bytes(*b"svg ");
/// FourCC for QOI image codec (`VLC_CODEC_QOI`).
pub const VLC_CODEC_QOI: VlcFourcc = VlcFourcc::from_bytes(*b"qoif");
/// FourCC for unknown/unmapped codec (`0`).
pub const VLC_CODEC_NONE: VlcFourcc = VlcFourcc(0);

/// Microsecond timestamp type (`libvlc_time_t`).
pub type LibvlcTime = i64;

/// Picture encoding / pixel format (`libvlc_picture_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcPictureType {
    /// Uncompressed 32-bit ARGB.
    Argb = 0,
    /// PNG encoded image.
    Png = 1,
    /// JPEG encoded image.
    Jpg = 2,
    /// WebP encoded image.
    WebP = 3,
    /// Uncompressed 32-bit RGBA.
    Rgba = 4,
}

impl LibvlcPictureType {
    /// Maps a [`LibvlcPictureType`] to its VLC FourCC (`table[]` in `libvlc_picture_new`).
    pub const fn to_fourcc(self) -> VlcFourcc {
        match self {
            Self::Argb => VLC_CODEC_ARGB,
            Self::Png => VLC_CODEC_PNG,
            Self::Jpg => VLC_CODEC_JPEG,
            Self::WebP => VLC_CODEC_WEBP,
            Self::Rgba => VLC_CODEC_RGBA,
        }
    }

    /// Maps an attachment FourCC supported by LibVLC (`PNG`, `JPEG`, `WEBP`) to [`LibvlcPictureType`].
    pub const fn from_attachment_fourcc(fcc: VlcFourcc) -> Option<Self> {
        match fcc.0 {
            x if x == VLC_CODEC_PNG.0 => Some(Self::Png),
            x if x == VLC_CODEC_JPEG.0 => Some(Self::Jpg),
            x if x == VLC_CODEC_WEBP.0 => Some(Self::WebP),
            _ => None,
        }
    }

    /// Maps any of the 5 supported [`LibvlcPictureType`] FourCCs back to the enum variant.
    pub const fn from_fourcc(fcc: VlcFourcc) -> Option<Self> {
        match fcc.0 {
            x if x == VLC_CODEC_ARGB.0 => Some(Self::Argb),
            x if x == VLC_CODEC_PNG.0 => Some(Self::Png),
            x if x == VLC_CODEC_JPEG.0 => Some(Self::Jpg),
            x if x == VLC_CODEC_WEBP.0 => Some(Self::WebP),
            x if x == VLC_CODEC_RGBA.0 => Some(Self::Rgba),
            _ => None,
        }
    }

    /// Returns `true` if the picture is stored as an uncompressed 32-bpp pixel buffer (`Argb` or `Rgba`).
    pub const fn has_uncompressed_stride(self) -> bool {
        matches!(self, Self::Argb | Self::Rgba)
    }
}

/// Video format description subset used by `libvlc_picture_t` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    /// Pixel/codec chroma (`i_chroma`).
    pub chroma: VlcFourcc,
    /// Full coded width in pixels (`i_width`).
    pub width: u32,
    /// Full coded height in pixels (`i_height`).
    pub height: u32,
    /// Visible width in pixels (`i_visible_width`).
    pub visible_width: u32,
    /// Visible height in pixels (`i_visible_height`).
    pub visible_height: u32,
}

impl VideoFormat {
    /// Initializes a zeroed `VideoFormat` with the given chroma (`video_format_Init`).
    pub const fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
        }
    }
}

/// Input picture metadata and raw pixel payload (`picture_t` subset).
#[derive(Debug, Clone, PartialEq)]
pub struct PictureInput {
    /// Video format of the source picture.
    pub format: VideoFormat,
    /// Display timestamp (`date`).
    pub date: VlcTick,
    /// Raw pixel planes / buffer payload.
    pub data: Vec<u8>,
}

/// Input stream attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputAttachment {
    /// Attachment filename/identifier (`psz_name`).
    pub name: String,
    /// MIME media type (`psz_mime`).
    pub mime: String,
    /// Human-readable description (`psz_description`).
    pub description: String,
    /// Raw attachment payload bytes (`p_data`, `i_data`).
    pub data: Vec<u8>,
}

impl InputAttachment {
    /// Creates a new attachment (`vlc_input_attachment_New`).
    pub fn new(
        name: impl Into<String>,
        mime: impl Into<String>,
        description: impl Into<String>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            name: name.into(),
            mime: mime.into(),
            description: description.into(),
            data,
        }
    }
}

/// Export hook abstracting `picture_Export` from `vlc_picture.h`.
pub trait PictureExporter {
    /// Exports `input` to `codec` using signed override dimensions (`< 0` = keep original,
    /// `0` = preserve aspect ratio from the other dimension, `> 0` = target dimension).
    fn export(
        &self,
        input: &PictureInput,
        codec: VlcFourcc,
        override_width: i32,
        override_height: i32,
        crop: bool,
    ) -> VlcResult<(VlcFrame, VideoFormat)>;
}

impl<F> PictureExporter for F
where
    F: Fn(&PictureInput, VlcFourcc, i32, i32, bool) -> VlcResult<(VlcFrame, VideoFormat)>,
{
    fn export(
        &self,
        input: &PictureInput,
        codec: VlcFourcc,
        override_width: i32,
        override_height: i32,
        crop: bool,
    ) -> VlcResult<(VlcFrame, VideoFormat)> {
        (self)(input, codec, override_width, override_height, crop)
    }
}

/// Converts an internal `VlcTick` to LibVLC microsecond time (`libvlc_time_from_vlc_tick`).
pub const fn libvlc_time_from_vlc_tick(tick: VlcTick) -> LibvlcTime {
    if tick == VLC_TICK_INVALID {
        return VLC_TICK_INVALID;
    }
    let whole_us = (tick / CLOCK_FREQ).saturating_mul(1_000_000);
    let rem_us = ((tick % CLOCK_FREQ) * 1_000_000) / CLOCK_FREQ;
    whole_us.saturating_add(rem_us)
}

/// Maps an image MIME type string to a VLC FourCC (`image_Mime2Fourcc`).
pub fn image_mime_to_fourcc(mime: &str) -> VlcFourcc {
    match mime {
        "image/png" => VLC_CODEC_PNG,
        "image/jpeg" => VLC_CODEC_JPEG,
        "image/webp" => VLC_CODEC_WEBP,
        "image/bmp" | "image/x-bmp" | "image/x-bitmap" | "image/x-ms-bmp" => VLC_CODEC_BMP,
        "image/gif" => VLC_CODEC_GIF,
        "image/tiff" => VLC_CODEC_TIFF,
        "image/svg+xml" => VLC_CODEC_SVG,
        "image/qoi" => VLC_CODEC_QOI,
        _ => VLC_CODEC_NONE,
    }
}

/// Returns `true` if `fcc` is supported by LibVLC attachment pictures (`IsSupportedByLibVLC`).
pub const fn is_supported_by_libvlc(fcc: VlcFourcc) -> bool {
    matches!(
        fcc.0,
        x if x == VLC_CODEC_PNG.0 || x == VLC_CODEC_JPEG.0 || x == VLC_CODEC_WEBP.0
    )
}

#[derive(Debug)]
struct LibvlcPictureInner {
    pic_type: LibvlcPictureType,
    converted: VlcFrame,
    fmt: VideoFormat,
    time: LibvlcTime,
    attachment: Option<Arc<InputAttachment>>,
}

/// Thread-safe reference-counted LibVLC picture (`libvlc_picture_t`).
#[derive(Debug, Clone)]
pub struct LibvlcPicture {
    inner: Arc<LibvlcPictureInner>,
}

impl LibvlcPicture {
    /// Creates a new `LibvlcPicture` by exporting `input` into `pic_type` (`libvlc_picture_new`).
    ///
    /// When both `width` and `height` are `0`, the exporter receives `(-1, -1)` so the original
    /// media dimensions are preserved, matching upstream `lib/picture.c`.
    pub fn new(
        input: &PictureInput,
        pic_type: LibvlcPictureType,
        width: u32,
        height: u32,
        crop: bool,
        exporter: &dyn PictureExporter,
    ) -> VlcResult<Self> {
        let format = pic_type.to_fourcc();
        let (export_width, export_height) = translate_export_dimensions(width, height)?;
        let (converted, fmt) = exporter.export(input, format, export_width, export_height, crop)?;

        Ok(Self {
            inner: Arc::new(LibvlcPictureInner {
                pic_type,
                converted,
                fmt,
                time: libvlc_time_from_vlc_tick(input.date),
                attachment: None,
            }),
        })
    }

    /// Creates a `LibvlcPicture` wrapping an embedded `InputAttachment`
    /// (`libvlc_picture_from_attachment`).
    ///
    /// Returns `None` if the attachment's MIME type is not PNG, JPEG, or WebP.
    pub fn from_attachment(attachment: Arc<InputAttachment>) -> Option<Self> {
        let fcc = image_mime_to_fourcc(&attachment.mime);
        if !is_supported_by_libvlc(fcc) {
            return None;
        }
        let pic_type = LibvlcPictureType::from_attachment_fourcc(fcc)?;
        let converted = VlcFrame::new(attachment.data.clone());

        Some(Self {
            inner: Arc::new(LibvlcPictureInner {
                pic_type,
                converted,
                fmt: VideoFormat::init(VLC_CODEC_NONE),
                time: VLC_TICK_INVALID,
                attachment: Some(attachment),
            }),
        })
    }

    /// Increments the atomic reference count and returns a new handle (`libvlc_picture_retain`).
    pub fn retain(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Returns the current strong reference count.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Writes the picture buffer to `path` (`libvlc_picture_save`).
    pub fn save(&self, path: impl AsRef<Path>) -> VlcResult<()> {
        fs::write(path, &self.inner.converted.data).map_err(|e| VlcError::Io(e.to_string()))
    }

    /// Returns the encoded or pixel image buffer slice (`libvlc_picture_get_buffer`).
    pub fn buffer(&self) -> &[u8] {
        &self.inner.converted.data
    }

    /// Returns the picture type (`libvlc_picture_type`).
    pub fn picture_type(&self) -> LibvlcPictureType {
        self.inner.pic_type
    }

    /// Returns the byte stride per line (`libvlc_picture_get_stride`).
    ///
    /// Only valid for uncompressed `Argb` and `Rgba` pictures; returns `VlcError::InvalidArg`
    /// for compressed image types (`Png`, `Jpg`, `WebP`).
    pub fn stride(&self) -> VlcResult<u32> {
        if !self.inner.pic_type.has_uncompressed_stride() {
            return Err(VlcError::InvalidArg(
                "libvlc_picture_get_stride requires ARGB or RGBA picture type".into(),
            ));
        }
        self.inner
            .fmt
            .width
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("picture stride overflows u32".into()))
    }

    /// Returns the visible width in pixels (`libvlc_picture_get_width`).
    pub fn width(&self) -> u32 {
        self.inner.fmt.visible_width
    }

    /// Returns the visible height in pixels (`libvlc_picture_get_height`).
    pub fn height(&self) -> u32 {
        self.inner.fmt.visible_height
    }

    /// Returns the generation timestamp in microseconds (`libvlc_picture_get_time`).
    pub fn time(&self) -> LibvlcTime {
        self.inner.time
    }

    /// Returns the backing input attachment if this picture came from an attachment.
    pub fn attachment(&self) -> Option<&Arc<InputAttachment>> {
        self.inner.attachment.as_ref()
    }
}

/// Translates LibVLC unsigned dimensions into `picture_Export` signed conventions.
pub fn translate_export_dimensions(width: u32, height: u32) -> VlcResult<(i32, i32)> {
    if width == 0 && height == 0 {
        return Ok((-1, -1));
    }
    let w = i32::try_from(width)
        .map_err(|_| VlcError::InvalidArg("width exceeds i32::MAX".into()))?;
    let h = i32::try_from(height)
        .map_err(|_| VlcError::InvalidArg("height exceeds i32::MAX".into()))?;
    Ok((w, h))
}

/// Owned list of [`LibvlcPicture`] items (`libvlc_picture_list_t`).
#[derive(Debug, Clone, Default)]
pub struct LibvlcPictureList {
    pictures: Vec<LibvlcPicture>,
}

impl LibvlcPictureList {
    /// Builds a picture list from input attachments, filtering out unsupported MIME types
    /// (`libvlc_picture_list_from_attachments`).
    pub fn from_attachments(attachments: &[Arc<InputAttachment>]) -> VlcResult<Self> {
        let mut pictures = Vec::new();
        pictures
            .try_reserve(attachments.len())
            .map_err(|_| VlcError::NoMem)?;

        for attachment in attachments {
            if let Some(pic) = LibvlcPicture::from_attachment(Arc::clone(attachment)) {
                pictures.push(pic);
            }
        }
        Ok(Self { pictures })
    }

    /// Returns the number of pictures in the list (`libvlc_picture_list_count`).
    pub fn count(&self) -> usize {
        self.pictures.len()
    }

    /// Returns `true` if the list contains no pictures.
    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }

    /// Returns a borrowed reference to the picture at `index` (`libvlc_picture_list_at`).
    pub fn at(&self, index: usize) -> Option<&LibvlcPicture> {
        self.pictures.get(index)
    }
}

/// C-style wrapper for [`LibvlcPicture::new`].
pub fn libvlc_picture_new(
    input: &PictureInput,
    pic_type: LibvlcPictureType,
    width: u32,
    height: u32,
    crop: bool,
    exporter: &dyn PictureExporter,
) -> VlcResult<LibvlcPicture> {
    LibvlcPicture::new(input, pic_type, width, height, crop, exporter)
}

/// C-style wrapper for [`LibvlcPicture::retain`].
pub fn libvlc_picture_retain(pic: &LibvlcPicture) -> LibvlcPicture {
    pic.retain()
}

/// C-style wrapper releasing a `LibvlcPicture` handle (`libvlc_picture_release`).
pub fn libvlc_picture_release(pic: LibvlcPicture) {
    drop(pic);
}

/// C-style wrapper for [`LibvlcPicture::save`].
pub fn libvlc_picture_save(pic: &LibvlcPicture, path: impl AsRef<Path>) -> VlcResult<()> {
    pic.save(path)
}

/// C-style wrapper for [`LibvlcPicture::buffer`].
pub fn libvlc_picture_get_buffer(pic: &LibvlcPicture) -> &[u8] {
    pic.buffer()
}

/// C-style wrapper for [`LibvlcPicture::picture_type`].
pub fn libvlc_picture_type(pic: &LibvlcPicture) -> LibvlcPictureType {
    pic.picture_type()
}

/// C-style wrapper for [`LibvlcPicture::stride`].
pub fn libvlc_picture_get_stride(pic: &LibvlcPicture) -> VlcResult<u32> {
    pic.stride()
}

/// C-style wrapper for [`LibvlcPicture::width`].
pub fn libvlc_picture_get_width(pic: &LibvlcPicture) -> u32 {
    pic.width()
}

/// C-style wrapper for [`LibvlcPicture::height`].
pub fn libvlc_picture_get_height(pic: &LibvlcPicture) -> u32 {
    pic.height()
}

/// C-style wrapper for [`LibvlcPicture::time`].
pub fn libvlc_picture_get_time(pic: &LibvlcPicture) -> LibvlcTime {
    pic.time()
}

/// C-style wrapper for [`LibvlcPictureList::from_attachments`].
pub fn libvlc_picture_list_from_attachments(
    attachments: &[Arc<InputAttachment>],
) -> VlcResult<LibvlcPictureList> {
    LibvlcPictureList::from_attachments(attachments)
}

/// C-style wrapper for [`LibvlcPictureList::count`].
pub fn libvlc_picture_list_count(list: &LibvlcPictureList) -> usize {
    list.count()
}

/// C-style wrapper for [`LibvlcPictureList::at`].
pub fn libvlc_picture_list_at(list: &LibvlcPictureList, index: usize) -> Option<&LibvlcPicture> {
    list.at(index)
}

/// C-style wrapper destroying an optional picture list (`libvlc_picture_list_destroy`).
pub fn libvlc_picture_list_destroy(list: Option<LibvlcPictureList>) {
    drop(list);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_new_translates_zero_dimensions_and_metadata() {
        let input = PictureInput {
            format: VideoFormat {
                chroma: VLC_CODEC_RGBA,
                width: 640,
                height: 480,
                visible_width: 640,
                visible_height: 480,
            },
            date: vlc_tick_from_ms(1250),
            data: vec![1, 2, 3, 4],
        };

        let seen_dims = std::cell::Cell::new(None);
        let pic = libvlc_picture_new(
            &input,
            LibvlcPictureType::Rgba,
            0,
            0,
            true,
            &|src: &PictureInput, codec: VlcFourcc, w: i32, h: i32, crop: bool| {
                seen_dims.set(Some((codec, w, h, crop)));
                let mut fmt = src.format;
                fmt.chroma = codec;
                Ok((VlcFrame::new(vec![0xAA; 16]), fmt))
            },
        )
        .expect("export should succeed");

        assert_eq!(seen_dims.get(), Some((VLC_CODEC_RGBA, -1, -1, true)));
        assert_eq!(libvlc_picture_type(&pic), LibvlcPictureType::Rgba);
        assert_eq!(libvlc_picture_get_width(&pic), 640);
        assert_eq!(libvlc_picture_get_height(&pic), 480);
        assert_eq!(libvlc_picture_get_stride(&pic), Ok(640 * 4));
        assert_eq!(libvlc_picture_get_time(&pic), 1_250_000);
        assert_eq!(libvlc_picture_get_buffer(&pic).len(), 16);
    }

    #[test]
    fn picture_retain_release_and_compressed_stride_guard() {
        let att = Arc::new(InputAttachment::new(
            "cover.png",
            "image/png",
            "Album Cover",
            vec![0x89, b'P', b'N', b'G'],
        ));
        let pic = LibvlcPicture::from_attachment(Arc::clone(&att)).expect("PNG is supported");
        assert_eq!(pic.ref_count(), 1);
        assert_eq!(pic.picture_type(), LibvlcPictureType::Png);
        assert_eq!(pic.time(), VLC_TICK_INVALID);
        assert!(pic.stride().is_err());

        let retained = libvlc_picture_retain(&pic);
        assert_eq!(pic.ref_count(), 2);
        libvlc_picture_release(retained);
        assert_eq!(pic.ref_count(), 1);
        assert_eq!(pic.attachment().map(|a| a.name.as_str()), Some("cover.png"));
    }

    #[test]
    fn picture_list_filters_attachments_by_supported_mime() {
        let attachments = vec![
            Arc::new(InputAttachment::new("a.jpg", "image/jpeg", "", vec![1, 2])),
            Arc::new(InputAttachment::new("b.bmp", "image/bmp", "", vec![3, 4])),
            Arc::new(InputAttachment::new("c.webp", "image/webp", "", vec![5, 6])),
            Arc::new(InputAttachment::new("d.txt", "text/plain", "", vec![7, 8])),
        ];

        let list = libvlc_picture_list_from_attachments(&attachments).expect("list succeeds");
        assert_eq!(libvlc_picture_list_count(&list), 2);
        assert_eq!(
            libvlc_picture_list_at(&list, 0).map(libvlc_picture_type),
            Some(LibvlcPictureType::Jpg)
        );
        assert_eq!(
            libvlc_picture_list_at(&list, 1).map(libvlc_picture_type),
            Some(LibvlcPictureType::WebP)
        );
        assert!(libvlc_picture_list_at(&list, 2).is_none());
        libvlc_picture_list_destroy(Some(list));
    }

    #[test]
    fn picture_save_writes_exact_bytes_to_disk() {
        let att = Arc::new(InputAttachment::new(
            "thumb.webp",
            "image/webp",
            "",
            b"RIFF\x00\x00\x00\x00WEBP".to_vec(),
        ));
        let pic = LibvlcPicture::from_attachment(att).expect("WebP is supported");

        let mut tmp_path = std::env::temp_dir();
        tmp_path.push(format!("vlc_rust_picture_c_test_{}.webp", std::process::id()));
        libvlc_picture_save(&pic, &tmp_path).expect("save succeeds");
        let saved = fs::read(&tmp_path).expect("read back saved file");
        let _ = fs::remove_file(&tmp_path);
        assert_eq!(saved, b"RIFF\x00\x00\x00\x00WEBP");
    }
}
