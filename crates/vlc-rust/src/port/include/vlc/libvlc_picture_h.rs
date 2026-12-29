//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_picture.h`.
//!
//! Upstream provenance:
//! - Source: `include/vlc/libvlc_picture.h` (libvlc external picture API)
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - Authors: Hugo Beauzee-Luyssen
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use crate::prelude::*;

/// Picture encoding / pixel format exposed by the libVLC picture API
/// (`libvlc_picture_type_t`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcPictureType {
    /// 32-bit uncompressed ARGB pixel buffer.
    Argb = 0,
    /// PNG-encoded image buffer.
    Png = 1,
    /// JPEG-encoded image buffer.
    Jpg = 2,
    /// WebP-encoded image buffer.
    WebP = 3,
    /// 32-bit uncompressed RGBA pixel buffer.
    Rgba = 4,
}

#[allow(non_camel_case_types)]
pub type libvlc_picture_type_t = LibvlcPictureType;

#[allow(non_upper_case_globals)]
pub const libvlc_picture_Argb: LibvlcPictureType = LibvlcPictureType::Argb;
#[allow(non_upper_case_globals)]
pub const libvlc_picture_Png: LibvlcPictureType = LibvlcPictureType::Png;
#[allow(non_upper_case_globals)]
pub const libvlc_picture_Jpg: LibvlcPictureType = LibvlcPictureType::Jpg;
#[allow(non_upper_case_globals)]
pub const libvlc_picture_WebP: LibvlcPictureType = LibvlcPictureType::WebP;
#[allow(non_upper_case_globals)]
pub const libvlc_picture_Rgba: LibvlcPictureType = LibvlcPictureType::Rgba;

impl LibvlcPictureType {
    /// Returns the VLC FourCC corresponding to this picture type.
    pub const fn to_fourcc(self) -> VlcFourcc {
        match self {
            Self::Argb => VlcFourcc::from_bytes(*b"ARGB"),
            Self::Png => VlcFourcc::from_bytes(*b"png "),
            Self::Jpg => VlcFourcc::from_bytes(*b"jpeg"),
            Self::WebP => VlcFourcc::from_bytes(*b"WEBP"),
            Self::Rgba => VlcFourcc::from_bytes(*b"RGBA"),
        }
    }

    /// Maps a VLC FourCC to a `LibvlcPictureType`, if supported.
    pub const fn from_fourcc(fcc: VlcFourcc) -> Option<Self> {
        match &fcc.to_bytes() {
            b"ARGB" => Some(Self::Argb),
            b"png " => Some(Self::Png),
            b"jpeg" => Some(Self::Jpg),
            b"WEBP" => Some(Self::WebP),
            b"RGBA" => Some(Self::Rgba),
            _ => None,
        }
    }

    /// Maps an attachment MIME type supported by libVLC to a `LibvlcPictureType`.
    pub fn from_attachment_mime(mime: &str) -> Option<Self> {
        let normalized = mime.trim();
        if normalized.eq_ignore_ascii_case("image/png") {
            Some(Self::Png)
        } else if normalized.eq_ignore_ascii_case("image/jpeg")
            || normalized.eq_ignore_ascii_case("image/jpg")
        {
            Some(Self::Jpg)
        } else if normalized.eq_ignore_ascii_case("image/webp") {
            Some(Self::WebP)
        } else {
            None
        }
    }

    /// Returns `true` for raw uncompressed 32-bit pixel formats (`Argb` or `Rgba`).
    pub const fn is_uncompressed(self) -> bool {
        matches!(self, Self::Argb | Self::Rgba)
    }

    /// Returns the canonical file extension for this picture type.
    pub const fn file_extension(self) -> &'static str {
        match self {
            Self::Argb => "argb",
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::WebP => "webp",
            Self::Rgba => "rgba",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct LibvlcPictureInner {
    picture_type: LibvlcPictureType,
    frame: VlcFrame,
    width: u32,
    height: u32,
    coded_width: u32,
}

/// Reference-counted picture handle (`libvlc_picture_t`).
///
/// Cloning (or calling [`libvlc_picture_retain`]) increments the atomic reference
/// count; dropping (or calling [`libvlc_picture_release`]) decrements it and
/// releases the underlying image buffer once the final reference is dropped.
#[derive(Debug, Clone, PartialEq)]
pub struct LibvlcPicture {
    inner: Arc<LibvlcPictureInner>,
}

#[allow(non_camel_case_types)]
pub type libvlc_picture_t = LibvlcPicture;

impl LibvlcPicture {
    /// Creates a new reference-counted picture with `coded_width == width`.
    pub fn new(
        picture_type: LibvlcPictureType,
        data: Vec<u8>,
        width: u32,
        height: u32,
        time: VlcTick,
    ) -> VlcResult<Self> {
        Self::with_coded_width(picture_type, data, width, height, width, time)
    }

    /// Creates a new reference-counted picture with an explicit coded line width
    /// (used for stride calculation on uncompressed `Argb`/`Rgba` pictures).
    pub fn with_coded_width(
        picture_type: LibvlcPictureType,
        data: Vec<u8>,
        width: u32,
        height: u32,
        coded_width: u32,
        time: VlcTick,
    ) -> VlcResult<Self> {
        if coded_width < width {
            return Err(VlcError::InvalidArg(format!(
                "coded_width ({coded_width}) must be >= width ({width})"
            )));
        }
        if picture_type.is_uncompressed() {
            let stride = (coded_width as usize)
                .checked_mul(4)
                .ok_or_else(|| VlcError::InvalidArg("picture stride overflow".into()))?;
            let required = stride
                .checked_mul(height as usize)
                .ok_or_else(|| VlcError::InvalidArg("picture buffer size overflow".into()))?;
            if data.len() < required {
                return Err(VlcError::InvalidArg(format!(
                    "raw picture buffer too small: got {} bytes, need at least {required}",
                    data.len()
                )));
            }
        } else if data.is_empty() {
            return Err(VlcError::InvalidArg(
                "encoded picture buffer cannot be empty".into(),
            ));
        }

        let mut frame = VlcFrame::new(data);
        frame.pts = time;

        Ok(Self {
            inner: Arc::new(LibvlcPictureInner {
                picture_type,
                frame,
                width,
                height,
                coded_width,
            }),
        })
    }

    /// Creates a picture from an encoded media attachment (PNG, JPEG, or WebP),
    /// mirroring `libvlc_picture_from_attachment` (`time = VLC_TICK_INVALID`).
    pub fn from_attachment(mime: &str, data: Vec<u8>) -> VlcResult<Self> {
        let picture_type = LibvlcPictureType::from_attachment_mime(mime).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported attachment MIME type: {mime}"))
        })?;
        Self::new(picture_type, data, 0, 0, VLC_TICK_INVALID)
    }

    /// Increments the atomic reference count and returns a new handle to the same picture.
    pub fn retain(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Returns the current strong reference count.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Saves the picture buffer verbatim to `path` in the format returned by [`Self::picture_type`].
    pub fn save(&self, path: impl AsRef<Path>) -> VlcResult<()> {
        let mut file = File::create(path.as_ref())
            .map_err(|e| VlcError::Io(format!("failed to create '{}': {e}", path.as_ref().display())))?;
        file.write_all(&self.inner.frame.data)
            .map_err(|e| VlcError::Io(format!("failed to write '{}': {e}", path.as_ref().display())))?;
        file.flush()
            .map_err(|e| VlcError::Io(format!("failed to flush '{}': {e}", path.as_ref().display())))?;
        Ok(())
    }

    /// Returns the immutable internal picture buffer, including any padding.
    pub fn buffer(&self) -> &[u8] {
        &self.inner.frame.data
    }

    /// Returns the picture type.
    pub fn picture_type(&self) -> LibvlcPictureType {
        self.inner.picture_type
    }

    /// Returns the image stride in bytes per line.
    ///
    /// Valid only for [`LibvlcPictureType::Argb`] and [`LibvlcPictureType::Rgba`].
    pub fn stride(&self) -> VlcResult<u32> {
        if !self.inner.picture_type.is_uncompressed() {
            return Err(VlcError::InvalidArg(format!(
                "stride is only defined for Argb/Rgba pictures, not {:?}",
                self.inner.picture_type
            )));
        }
        self.inner
            .coded_width
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("picture stride overflow".into()))
    }

    /// Returns the visible width of the image in pixels.
    pub fn width(&self) -> u32 {
        self.inner.width
    }

    /// Returns the visible height of the image in pixels.
    pub fn height(&self) -> u32 {
        self.inner.height
    }

    /// Returns the generation timestamp of the picture in microseconds (`VlcTick`).
    pub fn time(&self) -> VlcTick {
        self.inner.frame.pts
    }
}

/// Increments the reference count of `pic` and returns a retained handle
/// (`libvlc_picture_retain`).
pub fn libvlc_picture_retain(pic: &LibvlcPicture) -> LibvlcPicture {
    pic.retain()
}

/// Decrements the reference count of `pic`, releasing the picture when the count
/// reaches zero (`libvlc_picture_release`).
pub fn libvlc_picture_release(pic: LibvlcPicture) {
    drop(pic);
}

/// Saves `pic` to `path` (`libvlc_picture_save`).
pub fn libvlc_picture_save(pic: &LibvlcPicture, path: impl AsRef<Path>) -> VlcResult<()> {
    pic.save(path)
}

/// Returns the immutable internal byte buffer of `pic` (`libvlc_picture_get_buffer`).
pub fn libvlc_picture_get_buffer(pic: &LibvlcPicture) -> &[u8] {
    pic.buffer()
}

/// Returns the [`LibvlcPictureType`] of `pic` (`libvlc_picture_type`).
pub fn libvlc_picture_type(pic: &LibvlcPicture) -> LibvlcPictureType {
    pic.picture_type()
}

/// Returns the row stride in bytes for `Argb` or `Rgba` pictures
/// (`libvlc_picture_get_stride`).
pub fn libvlc_picture_get_stride(pic: &LibvlcPicture) -> VlcResult<u32> {
    pic.stride()
}

/// Returns the width of `pic` in pixels (`libvlc_picture_get_width`).
pub fn libvlc_picture_get_width(pic: &LibvlcPicture) -> u32 {
    pic.width()
}

/// Returns the height of `pic` in pixels (`libvlc_picture_get_height`).
pub fn libvlc_picture_get_height(pic: &LibvlcPicture) -> u32 {
    pic.height()
}

/// Returns the time at which `pic` was generated, in microseconds (`libvlc_picture_get_time`).
pub fn libvlc_picture_get_time(pic: &LibvlcPicture) -> VlcTick {
    pic.time()
}

/// Owning list of [`LibvlcPicture`] handles (`libvlc_picture_list_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibvlcPictureList {
    pictures: Vec<LibvlcPicture>,
}

#[allow(non_camel_case_types)]
pub type libvlc_picture_list_t = LibvlcPictureList;

impl LibvlcPictureList {
    /// Creates an empty picture list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a picture list from an existing vector of pictures.
    pub fn from_pictures(pictures: Vec<LibvlcPicture>) -> Self {
        Self { pictures }
    }

    /// Appends a picture handle to the list.
    pub fn push(&mut self, pic: LibvlcPicture) {
        self.pictures.push(pic);
    }

    /// Returns the number of pictures in the list.
    pub fn count(&self) -> usize {
        self.pictures.len()
    }

    /// Returns `true` if the list contains no pictures.
    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }

    /// Returns a borrowed reference to the picture at `index` tied to the lifetime
    /// of this list (mirroring libVLC's non-owning weak reference contract).
    pub fn at(&self, index: usize) -> Option<&LibvlcPicture> {
        self.pictures.get(index)
    }

    /// Returns an iterator over the pictures in the list.
    pub fn iter(&self) -> std::slice::Iter<'_, LibvlcPicture> {
        self.pictures.iter()
    }
}

impl From<Vec<LibvlcPicture>> for LibvlcPictureList {
    fn from(pictures: Vec<LibvlcPicture>) -> Self {
        Self { pictures }
    }
}

impl<'a> IntoIterator for &'a LibvlcPictureList {
    type Item = &'a LibvlcPicture;
    type IntoIter = std::slice::Iter<'a, LibvlcPicture>;

    fn into_iter(self) -> Self::IntoIter {
        self.pictures.iter()
    }
}

/// Returns the number of pictures in `list` (`libvlc_picture_list_count`).
pub fn libvlc_picture_list_count(list: &LibvlcPictureList) -> usize {
    list.count()
}

/// Returns a borrowed reference to the picture at `index` (`libvlc_picture_list_at`).
pub fn libvlc_picture_list_at(list: &LibvlcPictureList, index: usize) -> Option<&LibvlcPicture> {
    list.at(index)
}

/// Destroys `list` and releases all contained pictures (`libvlc_picture_list_destroy`).
///
/// Passing `None` is a safe no-op, matching `libvlc_picture_list_destroy(NULL)`.
pub fn libvlc_picture_list_destroy(list: Option<LibvlcPictureList>) {
    drop(list);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_types_fourcc_and_mime_roundtrip() {
        let cases = [
            (LibvlcPictureType::Argb, *b"ARGB", true, "argb"),
            (LibvlcPictureType::Png, *b"png ", false, "png"),
            (LibvlcPictureType::Jpg, *b"jpeg", false, "jpg"),
            (LibvlcPictureType::WebP, *b"WEBP", false, "webp"),
            (LibvlcPictureType::Rgba, *b"RGBA", true, "rgba"),
        ];
        for (ty, fourcc, uncompressed, ext) in cases {
            assert_eq!(ty.to_fourcc(), VlcFourcc::from_bytes(fourcc));
            assert_eq!(LibvlcPictureType::from_fourcc(ty.to_fourcc()), Some(ty));
            assert_eq!(ty.is_uncompressed(), uncompressed);
            assert_eq!(ty.file_extension(), ext);
        }

        assert_eq!(
            LibvlcPictureType::from_attachment_mime("image/png"),
            Some(LibvlcPictureType::Png)
        );
        assert_eq!(
            LibvlcPictureType::from_attachment_mime("IMAGE/JPEG"),
            Some(LibvlcPictureType::Jpg)
        );
        assert_eq!(
            LibvlcPictureType::from_attachment_mime("image/webp"),
            Some(LibvlcPictureType::WebP)
        );
        assert_eq!(LibvlcPictureType::from_attachment_mime("image/gif"), None);
    }

    #[test]
    fn picture_refcount_stride_and_metadata() {
        // 4x2 RGBA buffer with coded_width=8 (32-byte stride, 64 bytes total)
        let raw = vec![0xAAu8; 8 * 4 * 2];
        let pic = LibvlcPicture::with_coded_width(
            LibvlcPictureType::Rgba,
            raw.clone(),
            4,
            2,
            8,
            vlc_tick_from_ms(250),
        )
        .expect("valid raw picture");

        assert_eq!(pic.ref_count(), 1);
        let retained = libvlc_picture_retain(&pic);
        assert_eq!(pic.ref_count(), 2);
        assert_eq!(libvlc_picture_type(&retained), LibvlcPictureType::Rgba);
        assert_eq!(libvlc_picture_get_width(&retained), 4);
        assert_eq!(libvlc_picture_get_height(&retained), 2);
        assert_eq!(libvlc_picture_get_stride(&retained), Ok(32));
        assert_eq!(libvlc_picture_get_time(&retained), 250_000);
        assert_eq!(libvlc_picture_get_buffer(&retained), raw.as_slice());

        libvlc_picture_release(retained);
        assert_eq!(pic.ref_count(), 1);

        // Compressed pictures must reject stride queries
        let png = LibvlcPicture::from_attachment("image/png", vec![0x89, 0x50, 0x4E, 0x47])
            .expect("valid png attachment");
        assert_eq!(libvlc_picture_get_time(&png), VLC_TICK_INVALID);
        assert!(matches!(
            libvlc_picture_get_stride(&png),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn picture_validation_rejects_invalid_buffers() {
        // Truncated Argb buffer
        let err = LibvlcPicture::new(LibvlcPictureType::Argb, vec![0u8; 12], 2, 2, 0)
            .expect_err("truncated raw buffer must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        // coded_width < width
        let err = LibvlcPicture::with_coded_width(
            LibvlcPictureType::Rgba,
            vec![0u8; 64],
            4,
            2,
            2,
            0,
        )
        .expect_err("coded_width smaller than width must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        // Empty encoded buffer
        let err = LibvlcPicture::new(LibvlcPictureType::Jpg, Vec::new(), 10, 10, 0)
            .expect_err("empty encoded buffer must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn picture_save_and_list_lifecycle() {
        let payload = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        let pic = LibvlcPicture::new(LibvlcPictureType::Jpg, payload.clone(), 1, 1, 1_500_000)
            .expect("valid jpg");

        let mut path = std::env::temp_dir();
        path.push(format!("vlc_rust_libvlc_picture_test_{}.jpg", std::process::id()));
        libvlc_picture_save(&pic, &path).expect("save should succeed");
        let read_back = std::fs::read(&path).expect("saved file should be readable");
        let _ = std::fs::remove_file(&path);
        assert_eq!(read_back, payload);

        let mut list = LibvlcPictureList::new();
        list.push(libvlc_picture_retain(&pic));
        assert_eq!(pic.ref_count(), 2);
        assert_eq!(libvlc_picture_list_count(&list), 1);
        assert_eq!(
            libvlc_picture_list_at(&list, 0).map(libvlc_picture_get_time),
            Some(1_500_000)
        );
        assert!(libvlc_picture_list_at(&list, 1).is_none());

        libvlc_picture_list_destroy(None);
        libvlc_picture_list_destroy(Some(list));
        assert_eq!(pic.ref_count(), 1);
    }
}
