//! Pure-Rust port of `videolan/vlc` `lib/picture_internal.h` (libvlc API picture management).
//!
//! Upstream provenance:
//! - File: `lib/picture_internal.h`
//! - Copyright (C) 1998-2018 VLC authors and VideoLAN
//! - Author: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use crate::prelude::*;

/// FourCC for JPEG images (`VLC_CODEC_JPEG`).
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
/// FourCC for PNG images (`VLC_CODEC_PNG`).
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
/// FourCC for packed 32-bit ARGB images (`VLC_CODEC_ARGB`).
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
/// FourCC for WebP images (`VLC_CODEC_WEBP`).
pub const VLC_CODEC_WEBP: VlcFourcc = VlcFourcc::from_bytes(*b"WEBP");
/// FourCC for packed 32-bit RGBA images (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// LibVLC exported picture encoding/pixel format (`libvlc_picture_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcPictureType {
    Argb = 0,
    Png = 1,
    Jpg = 2,
    WebP = 3,
    Rgba = 4,
}

impl LibvlcPictureType {
    /// Maps a `LibvlcPictureType` to its corresponding VLC FourCC (`table[]` in `lib/picture.c`).
    pub const fn to_fourcc(self) -> VlcFourcc {
        match self {
            Self::Argb => VLC_CODEC_ARGB,
            Self::Png => VLC_CODEC_PNG,
            Self::Jpg => VLC_CODEC_JPEG,
            Self::WebP => VLC_CODEC_WEBP,
            Self::Rgba => VLC_CODEC_RGBA,
        }
    }

    /// Maps a VLC FourCC back to a `LibvlcPictureType`, if supported.
    pub const fn from_fourcc(fcc: VlcFourcc) -> Option<Self> {
        if fcc.0 == VLC_CODEC_ARGB.0 {
            Some(Self::Argb)
        } else if fcc.0 == VLC_CODEC_PNG.0 {
            Some(Self::Png)
        } else if fcc.0 == VLC_CODEC_JPEG.0 {
            Some(Self::Jpg)
        } else if fcc.0 == VLC_CODEC_WEBP.0 {
            Some(Self::WebP)
        } else if fcc.0 == VLC_CODEC_RGBA.0 {
            Some(Self::Rgba)
        } else {
            None
        }
    }

    /// Returns `true` if this format stores uncompressed 32-bit pixels with a row stride.
    pub const fn is_raw_32bpp(self) -> bool {
        matches!(self, Self::Argb | Self::Rgba)
    }
}

/// Lightweight VLC object context corresponding to `vlc_object_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObject {
    pub name: String,
}

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Video format descriptor (`video_format_t`) used by core and exported pictures.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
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
    /// Initializes a `VideoFormat` for a given chroma and pixel dimensions.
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
        }
    }

    /// Effective visible width, falling back to `width` when `visible_width == 0`.
    pub const fn effective_visible_width(&self) -> u32 {
        if self.visible_width > 0 {
            self.visible_width
        } else {
            self.width
        }
    }

    /// Effective visible height, falling back to `height` when `visible_height == 0`.
    pub const fn effective_visible_height(&self) -> u32 {
        if self.visible_height > 0 {
            self.visible_height
        } else {
            self.height
        }
    }
}

/// Core decoded/encoded picture (`picture_t` input to `libvlc_picture_new`).
#[derive(Debug, Clone, PartialEq)]
pub struct CorePicture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub data: Vec<u8>,
    pub stride: usize,
}

impl CorePicture {
    /// Creates a new `CorePicture` with tightly packed or explicit row stride.
    pub fn new(format: VideoFormat, date: VlcTick, data: Vec<u8>, stride: usize) -> Self {
        Self {
            format,
            date,
            data,
            stride,
        }
    }
}

/// Input media attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

impl InputAttachment {
    /// Creates a shared reference-counted attachment handle (`vlc_input_attachment_Hold` model).
    pub fn new(
        name: impl Into<String>,
        mime: impl Into<String>,
        description: impl Into<String>,
        data: Vec<u8>,
    ) -> Arc<Self> {
        Arc::new(Self {
            name: name.into(),
            mime: mime.into(),
            description: description.into(),
            data,
        })
    }
}

/// Opaque LibVLC picture (`libvlc_picture_t`).
///
/// Managed via `Arc<LibvlcPicture>` for thread-safe `retain`/`release` semantics.
#[derive(Debug, Clone, PartialEq)]
pub struct LibvlcPicture {
    picture_type: LibvlcPictureType,
    converted: VlcFrame,
    format: VideoFormat,
    time: VlcTick,
    attachment: Option<Arc<InputAttachment>>,
}

impl LibvlcPicture {
    /// Returns the image buffer (`libvlc_picture_get_buffer`).
    pub fn buffer(&self) -> &[u8] {
        &self.converted.data
    }

    /// Returns the underlying converted `VlcFrame` (`block_t`).
    pub fn converted_frame(&self) -> &VlcFrame {
        &self.converted
    }

    /// Returns the picture type (`libvlc_picture_type`).
    pub const fn picture_type(&self) -> LibvlcPictureType {
        self.picture_type
    }

    /// Returns the row stride in bytes (`libvlc_picture_get_stride`).
    ///
    /// Only valid for `LibvlcPictureType::Argb` and `LibvlcPictureType::Rgba`.
    pub fn stride(&self) -> VlcResult<u32> {
        if !self.picture_type.is_raw_32bpp() {
            return Err(VlcError::InvalidArg(
                "stride is only defined for ARGB and RGBA pictures".to_string(),
            ));
        }
        self.format
            .width
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("picture stride overflow".to_string()))
    }

    /// Returns the visible width in pixels (`libvlc_picture_get_width`).
    pub const fn width(&self) -> u32 {
        self.format.visible_width
    }

    /// Returns the visible height in pixels (`libvlc_picture_get_height`).
    pub const fn height(&self) -> u32 {
        self.format.visible_height
    }

    /// Returns the picture timestamp in VLC ticks/microseconds (`libvlc_picture_get_time`).
    pub const fn time(&self) -> VlcTick {
        self.time
    }

    /// Returns the backing input attachment if created from an attachment.
    pub fn attachment(&self) -> Option<&Arc<InputAttachment>> {
        self.attachment.as_ref()
    }

    /// Saves the converted picture buffer to `path` (`libvlc_picture_save`).
    pub fn save_to_path(&self, path: &Path) -> VlcResult<()> {
        let mut file = File::create(path).map_err(|e| VlcError::Io(e.to_string()))?;
        file.write_all(&self.converted.data)
            .map_err(|e| VlcError::Io(e.to_string()))
    }
}

/// Increments the reference count of a `LibvlcPicture` (`libvlc_picture_retain`).
pub fn libvlc_picture_retain(pic: &Arc<LibvlcPicture>) -> Arc<LibvlcPicture> {
    Arc::clone(pic)
}

/// List of `LibvlcPicture` handles (`libvlc_picture_list_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibvlcPictureList {
    pictures: Vec<Arc<LibvlcPicture>>,
}

impl LibvlcPictureList {
    /// Returns the number of pictures in the list (`libvlc_picture_list_count`).
    pub fn count(&self) -> usize {
        self.pictures.len()
    }

    /// Returns `true` if the list contains no pictures.
    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }

    /// Returns a reference to the picture at `index` (`libvlc_picture_list_at`).
    pub fn at(&self, index: usize) -> Option<&Arc<LibvlcPicture>> {
        self.pictures.get(index)
    }

    /// Returns the underlying slice of pictures.
    pub fn as_slice(&self) -> &[Arc<LibvlcPicture>] {
        &self.pictures
    }
}

/// Maps an image MIME type to its VLC FourCC (`image_Mime2Fourcc`).
pub fn image_mime_to_fourcc(mime: &str) -> VlcFourcc {
    let base = mime.split(';').next().unwrap_or("").trim();
    if base.eq_ignore_ascii_case("image/png") || base.eq_ignore_ascii_case("image/x-png") {
        VLC_CODEC_PNG
    } else if base.eq_ignore_ascii_case("image/jpeg")
        || base.eq_ignore_ascii_case("image/jpg")
        || base.eq_ignore_ascii_case("image/pjpeg")
    {
        VLC_CODEC_JPEG
    } else if base.eq_ignore_ascii_case("image/webp") {
        VLC_CODEC_WEBP
    } else {
        VlcFourcc(0)
    }
}

/// Checks whether a FourCC is supported as an attachment picture (`IsSupportedByLibVLC`).
pub const fn is_supported_attachment_fourcc(fcc: VlcFourcc) -> bool {
    fcc.0 == VLC_CODEC_PNG.0 || fcc.0 == VLC_CODEC_JPEG.0 || fcc.0 == VLC_CODEC_WEBP.0
}

/// Resolves target export dimensions `(out_w, out_h)` and source crop rectangle `(cx, cy, cw, ch)`
/// following LibVLC's `width == 0 && height == 0` -> source size convention and aspect cropping.
fn resolve_export_geometry(
    src_fmt: &VideoFormat,
    req_width: u32,
    req_height: u32,
    crop: bool,
) -> VlcResult<(u32, u32, u32, u32, u32, u32)> {
    let src_w = src_fmt.effective_visible_width();
    let src_h = src_fmt.effective_visible_height();
    if src_w == 0 || src_h == 0 {
        return Err(VlcError::InvalidArg(
            "source picture has zero visible dimensions".to_string(),
        ));
    }

    let (out_w, out_h) = match (req_width, req_height) {
        (0, 0) => (src_w, src_h),
        (w, 0) => {
            let scaled_h = ((u64::from(src_h) * u64::from(w)) / u64::from(src_w)).max(1);
            let h = u32::try_from(scaled_h)
                .map_err(|_| VlcError::InvalidArg("computed height overflow".to_string()))?;
            (w, h)
        }
        (0, h) => {
            let scaled_w = ((u64::from(src_w) * u64::from(h)) / u64::from(src_h)).max(1);
            let w = u32::try_from(scaled_w)
                .map_err(|_| VlcError::InvalidArg("computed width overflow".to_string()))?;
            (w, h)
        }
        (w, h) => (w, h),
    };

    let mut crop_x = src_fmt.x_offset;
    let mut crop_y = src_fmt.y_offset;
    let mut crop_w = src_w;
    let mut crop_h = src_h;

    if crop && (u64::from(src_w) * u64::from(out_h) != u64::from(out_w) * u64::from(src_h)) {
        // Aspect-preserving centered crop matching target aspect ratio out_w / out_h.
        if u64::from(src_w) * u64::from(out_h) > u64::from(out_w) * u64::from(src_h) {
            let new_w = ((u64::from(src_h) * u64::from(out_w)) / u64::from(out_h)).max(1) as u32;
            crop_x = crop_x.saturating_add((src_w - new_w) / 2);
            crop_w = new_w;
        } else {
            let new_h = ((u64::from(src_w) * u64::from(out_h)) / u64::from(out_w)).max(1) as u32;
            crop_y = crop_y.saturating_add((src_h - new_h) / 2);
            crop_h = new_h;
        }
    }

    Ok((out_w, out_h, crop_x, crop_y, crop_w, crop_h))
}

/// Converts/crops/scales packed 32bpp `ARGB` or `RGBA` pixels into `target_fmt`.
fn convert_raw_32bpp(
    pic: &CorePicture,
    target_fcc: VlcFourcc,
    out_w: u32,
    out_h: u32,
    crop_x: u32,
    crop_y: u32,
    crop_w: u32,
    crop_h: u32,
) -> VlcResult<Vec<u8>> {
    let src_fcc = pic.format.chroma;
    if src_fcc.0 != VLC_CODEC_ARGB.0 && src_fcc.0 != VLC_CODEC_RGBA.0 {
        return Err(VlcError::Unsupported(format!(
            "cannot convert source chroma {} to {} without codec pipeline",
            src_fcc, target_fcc
        )));
    }

    let end_x = crop_x
        .checked_add(crop_w)
        .ok_or_else(|| VlcError::InvalidArg("horizontal crop range overflow".to_string()))?;
    let end_y = crop_y
        .checked_add(crop_h)
        .ok_or_else(|| VlcError::InvalidArg("vertical crop range overflow".to_string()))?;

    let min_src_stride = (pic.format.width.max(end_x) as usize)
        .checked_mul(4)
        .ok_or_else(|| VlcError::InvalidArg("source stride overflow".to_string()))?;
    let src_stride = if pic.stride == 0 {
        min_src_stride
    } else if pic.stride < min_src_stride {
        return Err(VlcError::InvalidArg(
            "source stride smaller than visible width".to_string(),
        ));
    } else {
        pic.stride
    };

    let required_rows = end_y as usize;
    let required_bytes = required_rows
        .checked_sub(1)
        .and_then(|r| r.checked_mul(src_stride))
        .and_then(|off| off.checked_add((end_x as usize).saturating_mul(4)))
        .ok_or_else(|| VlcError::InvalidArg("source buffer size overflow".to_string()))?;
    if pic.data.len() < required_bytes {
        return Err(VlcError::InvalidArg(
            "source picture buffer smaller than declared dimensions".to_string(),
        ));
    }

    let out_len = (out_w as usize)
        .checked_mul(out_h as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or(VlcError::NoMem)?;
    let mut out = vec![0u8; out_len];
    let same_layout = src_fcc.0 == target_fcc.0;

    for dy in 0..out_h {
        let sy = crop_y + ((u64::from(dy) * u64::from(crop_h)) / u64::from(out_h)) as u32;
        let row_base = (sy as usize) * src_stride;
        let dst_row_base = (dy as usize) * (out_w as usize) * 4;
        for dx in 0..out_w {
            let sx = crop_x + ((u64::from(dx) * u64::from(crop_w)) / u64::from(out_w)) as u32;
            let s_off = row_base + (sx as usize) * 4;
            let d_off = dst_row_base + (dx as usize) * 4;
            if same_layout {
                out[d_off..d_off + 4].copy_from_slice(&pic.data[s_off..s_off + 4]);
            } else if src_fcc.0 == VLC_CODEC_ARGB.0 && target_fcc.0 == VLC_CODEC_RGBA.0 {
                // ARGB [A, R, G, B] -> RGBA [R, G, B, A]
                out[d_off] = pic.data[s_off + 1];
                out[d_off + 1] = pic.data[s_off + 2];
                out[d_off + 2] = pic.data[s_off + 3];
                out[d_off + 3] = pic.data[s_off];
            } else {
                // RGBA [R, G, B, A] -> ARGB [A, R, G, B]
                out[d_off] = pic.data[s_off + 3];
                out[d_off + 1] = pic.data[s_off];
                out[d_off + 2] = pic.data[s_off + 1];
                out[d_off + 3] = pic.data[s_off + 2];
            }
        }
    }

    Ok(out)
}

/// Wraps a core `CorePicture` (`picture_t`) into a `LibvlcPicture` (`libvlc_picture_t`).
///
/// Mirrors `libvlc_picture_new` from `lib/picture_internal.h`:
/// - Leaves the input picture unmodified and untouched in ownership/refcount.
/// - Translates `(width == 0 && height == 0)` to native source dimensions.
/// - Converts the picture into the requested format and stores it in a `VlcFrame` (`block_t`).
pub fn libvlc_picture_new(
    _obj: Option<&VlcObject>,
    pic: &CorePicture,
    format: LibvlcPictureType,
    width: u32,
    height: u32,
    crop: bool,
) -> VlcResult<Arc<LibvlcPicture>> {
    let target_fcc = format.to_fourcc();
    let (out_w, out_h, crop_x, crop_y, crop_w, crop_h) =
        resolve_export_geometry(&pic.format, width, height, crop)?;

    let payload = if format.is_raw_32bpp() {
        convert_raw_32bpp(
            pic, target_fcc, out_w, out_h, crop_x, crop_y, crop_w, crop_h,
        )?
    } else if pic.format.chroma.0 == target_fcc.0
        && out_w == pic.format.effective_visible_width()
        && out_h == pic.format.effective_visible_height()
        && !pic.data.is_empty()
    {
        pic.data.clone()
    } else {
        return Err(VlcError::Unsupported(format!(
            "cannot transcode {} ({}x{}) to {} ({}x{}) without external image encoder",
            pic.format.chroma,
            pic.format.effective_visible_width(),
            pic.format.effective_visible_height(),
            target_fcc,
            out_w,
            out_h
        )));
    };

    let mut frame = VlcFrame::new(payload);
    frame.pts = pic.date;
    frame.dts = pic.date;

    let out_fmt = VideoFormat {
        chroma: target_fcc,
        width: out_w,
        height: out_h,
        visible_width: out_w,
        visible_height: out_h,
        x_offset: 0,
        y_offset: 0,
        sar: pic.format.sar,
    };

    Ok(Arc::new(LibvlcPicture {
        picture_type: format,
        converted: frame,
        format: out_fmt,
        time: pic.date,
        attachment: None,
    }))
}

/// Converts a single `InputAttachment` into a `LibvlcPicture` if its MIME type is supported.
fn libvlc_picture_from_attachment(attachment: &Arc<InputAttachment>) -> Option<Arc<LibvlcPicture>> {
    let fcc = image_mime_to_fourcc(&attachment.mime);
    if !is_supported_attachment_fourcc(fcc) {
        return None;
    }
    let picture_type = LibvlcPictureType::from_fourcc(fcc)?;
    let converted = VlcFrame::new(attachment.data.clone());
    Some(Arc::new(LibvlcPicture {
        picture_type,
        converted,
        format: VideoFormat::default(),
        time: VLC_TICK_INVALID,
        attachment: Some(Arc::clone(attachment)),
    }))
}

/// Builds a `LibvlcPictureList` from a slice of `InputAttachment` handles.
///
/// Mirrors `libvlc_picture_list_from_attachments` from `lib/picture_internal.h`,
/// filtering out attachments whose MIME types are not supported by LibVLC
/// (only PNG, JPEG, and WebP are included).
pub fn libvlc_picture_list_from_attachments(
    attachments: &[Arc<InputAttachment>],
) -> LibvlcPictureList {
    let mut pictures = Vec::with_capacity(attachments.len());
    for attachment in attachments {
        if let Some(pic) = libvlc_picture_from_attachment(attachment) {
            pictures.push(pic);
        }
    }
    LibvlcPictureList { pictures }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_picture_type_fourcc_mapping_and_stride_rules() {
        assert_eq!(LibvlcPictureType::Jpg.to_fourcc(), VLC_CODEC_JPEG);
        assert_eq!(LibvlcPictureType::Png.to_fourcc(), VLC_CODEC_PNG);
        assert_eq!(LibvlcPictureType::Argb.to_fourcc(), VLC_CODEC_ARGB);
        assert_eq!(LibvlcPictureType::WebP.to_fourcc(), VLC_CODEC_WEBP);
        assert_eq!(LibvlcPictureType::Rgba.to_fourcc(), VLC_CODEC_RGBA);

        for ty in [
            LibvlcPictureType::Argb,
            LibvlcPictureType::Png,
            LibvlcPictureType::Jpg,
            LibvlcPictureType::WebP,
            LibvlcPictureType::Rgba,
        ] {
            assert_eq!(LibvlcPictureType::from_fourcc(ty.to_fourcc()), Some(ty));
        }

        assert_eq!(image_mime_to_fourcc("image/PNG; charset=binary"), VLC_CODEC_PNG);
        assert_eq!(image_mime_to_fourcc("image/jpeg"), VLC_CODEC_JPEG);
        assert_eq!(image_mime_to_fourcc("image/webp"), VLC_CODEC_WEBP);
        assert!(!is_supported_attachment_fourcc(VLC_CODEC_ARGB));
    }

    #[test]
    fn test_libvlc_picture_new_argb_to_rgba_and_crop() {
        // 4x2 ARGB image: left half red (A=255,R=200,G=10,B=20), right half blue (A=255,R=0,G=0,B=250).
        let mut data = Vec::with_capacity(4 * 2 * 4);
        for _y in 0..2 {
            for x in 0..4 {
                if x < 2 {
                    data.extend_from_slice(&[255, 200, 10, 20]);
                } else {
                    data.extend_from_slice(&[255, 0, 0, 250]);
                }
            }
        }
        let src = CorePicture::new(
            VideoFormat::new(VLC_CODEC_ARGB, 4, 2),
            vlc_tick_from_ms(1250),
            data,
            16,
        );

        let obj = VlcObject::new("snapshot");
        // (0, 0) preserves source dimensions (4x2) and converts ARGB -> RGBA.
        let full = libvlc_picture_new(Some(&obj), &src, LibvlcPictureType::Rgba, 0, 0, false)
            .expect("ARGB -> RGBA conversion should succeed");
        assert_eq!(full.width(), 4);
        assert_eq!(full.height(), 2);
        assert_eq!(full.stride(), Ok(16));
        assert_eq!(full.time(), vlc_tick_from_ms(1250));
        assert_eq!(&full.buffer()[0..4], &[200, 10, 20, 255]);
        assert_eq!(&full.buffer()[8..12], &[0, 0, 250, 255]);

        // Retain increments refcount cleanly.
        let retained = libvlc_picture_retain(&full);
        assert_eq!(Arc::strong_count(&full), 2);
        drop(retained);

        // Cropped 2x2 from 4x2 takes the center columns [1, 2] (left red, right blue).
        let cropped = libvlc_picture_new(None, &src, LibvlcPictureType::Rgba, 2, 2, true)
            .expect("cropped ARGB -> RGBA conversion should succeed");
        assert_eq!(cropped.width(), 2);
        assert_eq!(cropped.height(), 2);
        assert_eq!(cropped.stride(), Ok(8));
        assert_eq!(&cropped.buffer()[0..4], &[200, 10, 20, 255]);
        assert_eq!(&cropped.buffer()[4..8], &[0, 0, 250, 255]);
    }

    #[test]
    fn test_libvlc_picture_list_from_attachments_filters_supported_mimes() {
        let attachments = vec![
            InputAttachment::new("cover.jpg", "image/jpeg", "Front cover", vec![0xFF, 0xD8]),
            InputAttachment::new("notes.txt", "text/plain", "Ignored text", vec![1, 2, 3]),
            InputAttachment::new("icon.png", "image/png", "Disc icon", vec![0x89, 0x50]),
            InputAttachment::new("thumb.webp", "image/webp", "Thumbnail", vec![0x52, 0x49]),
        ];

        let list = libvlc_picture_list_from_attachments(&attachments);
        assert_eq!(list.count(), 3);
        assert_eq!(list.at(0).unwrap().picture_type(), LibvlcPictureType::Jpg);
        assert_eq!(list.at(0).unwrap().buffer(), &[0xFF, 0xD8]);
        assert_eq!(list.at(0).unwrap().time(), VLC_TICK_INVALID);
        assert!(list.at(0).unwrap().stride().is_err());

        assert_eq!(list.at(1).unwrap().picture_type(), LibvlcPictureType::Png);
        assert_eq!(list.at(2).unwrap().picture_type(), LibvlcPictureType::WebP);
        assert!(list.at(3).is_none());
    }
}
