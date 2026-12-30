//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/file_bitmap.cpp`
//! (and its interface declaration `modules/gui/skins2/src/file_bitmap.hpp`).
//!
//! # Upstream Provenance
//! - Original file: `modules/gui/skins2/src/file_bitmap.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use crate::prelude::*;

/// FourCC for 32-bit RGBA (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// FourCC for 32-bit BGRA (`VLC_CODEC_BGRA`).
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

/// Minimal video format descriptor mirroring VLC's `video_format_t` fields used by `FileBitmap`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

impl VideoFormat {
    /// Mirrors `video_format_Init(&fmt_out, chroma)`.
    pub const fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
        }
    }

    /// Mirrors `video_format_Clean(&fmt_out)`.
    pub fn clean(&mut self) {
        self.width = 0;
        self.height = 0;
    }
}

/// Minimal picture plane mirroring VLC's `plane_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub pixel_pitch: usize,
}

impl Plane {
    /// Creates a tightly packed 4-byte-per-pixel plane.
    pub fn new_rgba(width: u32, height: u32, pixels: Vec<u8>) -> VlcResult<Self> {
        let pitch = (width as usize)
            .checked_mul(4)
            .ok_or(VlcError::NoMem)?;
        let required = pitch
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        if pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: got {} bytes, need at least {}",
                pixels.len(),
                required
            )));
        }
        Ok(Self {
            pixels,
            pitch,
            lines: height as usize,
            pixel_pitch: 4,
        })
    }

    /// Creates a plane with an explicit row stride (`i_pitch`).
    pub fn with_pitch(width: u32, height: u32, pitch: usize, pixels: Vec<u8>) -> VlcResult<Self> {
        let row_bytes = (width as usize)
            .checked_mul(4)
            .ok_or(VlcError::NoMem)?;
        if pitch < row_bytes {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({pitch}) smaller than row width ({row_bytes})"
            )));
        }
        if height > 0 && width > 0 {
            let min_len = (height as usize - 1)
                .checked_mul(pitch)
                .and_then(|v| v.checked_add(row_bytes))
                .ok_or(VlcError::NoMem)?;
            if pixels.len() < min_len {
                return Err(VlcError::InvalidArg(format!(
                    "plane buffer too small for stride: got {} bytes, need at least {}",
                    pixels.len(),
                    min_len
                )));
            }
        }
        Ok(Self {
            pixels,
            pitch,
            lines: height as usize,
            pixel_pitch: 4,
        })
    }
}

/// Minimal decoded image frame mirroring VLC's `picture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Returns the primary plane (`pPic->p`).
    pub fn primary_plane(&self) -> Option<&Plane> {
        self.planes.first()
    }
}

/// Abstraction over VLC's `image_handler_t` / `image_ReadUrl`.
pub trait ImageHandler {
    /// Reads and decodes an image at `uri` into `fmt_out` (updating `fmt_out.width` and
    /// `fmt_out.height` on success). Returns `None` if decoding fails.
    fn read_url(&mut self, uri: &str, fmt_out: &mut VideoFormat) -> Option<Picture>;
}

/// Base animation and geometry metadata mirroring `GenericBitmap`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct BitmapAnimation {
    pub nb_frames: i32,
    pub frame_rate: i32,
    pub nb_loops: i32,
}

impl Default for BitmapAnimation {
    fn default() -> Self {
        Self {
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
        }
    }
}

/// Pure-Rust port of `FileBitmap` (`modules/gui/skins2/src/file_bitmap.cpp`).
///
/// Loads an image via [`ImageHandler`], converts RGBA pixels into premultiplied
/// BGRA bytes (`B, G, R, A`), and applies `0xRRGGBB` color-key transparency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileBitmap {
    width: u32,
    height: u32,
    animation: BitmapAnimation,
    data: Option<Vec<u8>>,
}

impl FileBitmap {
    /// Constructs a `FileBitmap` matching `FileBitmap::FileBitmap(...)`.
    ///
    /// - `file_name`: local filesystem path or URI containing `"://"`.
    /// - `alpha_color`: transparency color key in `0x00RRGGBB` format.
    /// - `nb_frames`, `fps`, `nb_loops`: animation parameters forwarded to `GenericBitmap`.
    ///
    /// If URI conversion fails or [`ImageHandler::read_url`] returns `None`, this returns
    /// `Ok(bitmap)` with `width == 0`, `height == 0`, and `data() == None` (matching the
    /// upstream constructor's early return). Returns `Err(VlcError::NoMem)` if
    /// `width * height * 4` overflows `u32` (mirroring upstream `mul_overflow` -> `bad_alloc`).
    pub fn new<H: ImageHandler + ?Sized>(
        image_handler: &mut H,
        file_name: &str,
        alpha_color: u32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> VlcResult<Self> {
        let animation = BitmapAnimation {
            nb_frames,
            frame_rate: fps,
            nb_loops,
        };

        let mut fmt_out = VideoFormat::init(VLC_CODEC_RGBA);

        let uri_name = if file_name.contains("://") {
            file_name.to_owned()
        } else {
            match path_to_uri(file_name) {
                Some(uri) => uri,
                None => {
                    return Ok(Self {
                        width: 0,
                        height: 0,
                        animation,
                        data: None,
                    });
                }
            }
        };

        let pic = match image_handler.read_url(&uri_name, &mut fmt_out) {
            Some(p) => p,
            None => {
                fmt_out.clean();
                return Ok(Self {
                    width: 0,
                    height: 0,
                    animation,
                    data: None,
                });
            }
        };

        let width = fmt_out.width;
        let height = fmt_out.height;
        fmt_out.clean();

        let data = Self::convert_picture_to_premultiplied_bgra(&pic, width, height, alpha_color)?;

        Ok(Self {
            width,
            height,
            animation,
            data: Some(data),
        })
    }

    /// Convenience constructor with upstream default animation parameters (`nbFrames = 1, fps = 0, nbLoops = 0`).
    pub fn with_defaults<H: ImageHandler + ?Sized>(
        image_handler: &mut H,
        file_name: &str,
        alpha_color: u32,
    ) -> VlcResult<Self> {
        Self::new(image_handler, file_name, alpha_color, 1, 0, 0)
    }

    /// Converts an RGBA `Picture` into a tightly packed premultiplied BGRA buffer
    /// with `0xRRGGBB` color-key alpha zeroing.
    pub fn convert_picture_to_premultiplied_bgra(
        pic: &Picture,
        width: u32,
        height: u32,
        alpha_color: u32,
    ) -> VlcResult<Vec<u8>> {
        let size_u32 = width
            .checked_mul(height)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        let size = usize::try_from(size_u32).map_err(|_| VlcError::NoMem)?;

        if width == 0 || height == 0 {
            return Ok(Vec::new());
        }

        let plane = pic.primary_plane().ok_or_else(|| {
            VlcError::InvalidArg("decoded picture has no primary plane".to_owned())
        })?;

        let w = width as usize;
        let h = height as usize;
        let row_bytes = w.checked_mul(4).ok_or(VlcError::NoMem)?;
        if plane.pitch < row_bytes {
            return Err(VlcError::InvalidArg(format!(
                "picture pitch ({}) is smaller than width*4 ({row_bytes})",
                plane.pitch
            )));
        }
        let min_src_len = (h - 1)
            .checked_mul(plane.pitch)
            .and_then(|off| off.checked_add(row_bytes))
            .ok_or(VlcError::NoMem)?;
        if plane.pixels.len() < min_src_len {
            return Err(VlcError::InvalidArg(format!(
                "picture buffer too small: {} < {min_src_len}",
                plane.pixels.len()
            )));
        }

        let mut out = vec![0u8; size];
        let mut dst_idx = 0usize;

        for y in 0..h {
            let row_start = y * plane.pitch;
            let row = &plane.pixels[row_start..row_start + row_bytes];
            for px in row.chunks_exact(4) {
                let r = u32::from(px[0]);
                let g = u32::from(px[1]);
                let b = u32::from(px[2]);
                let a = px[3];
                let a32 = u32::from(a);

                out[dst_idx] = (b * a32 / 255) as u8;
                out[dst_idx + 1] = (g * a32 / 255) as u8;
                out[dst_idx + 2] = (r * a32 / 255) as u8;

                // Transparent pixel ?
                let rgb = (r << 16) | (g << 8) | b;
                out[dst_idx + 3] = if alpha_color == rgb { 0 } else { a };
                dst_idx += 4;
            }
        }

        Ok(out)
    }

    /// Mirrors `FileBitmap::getWidth()`.
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Mirrors `FileBitmap::getHeight()`.
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Mirrors `GenericBitmap::getNbFrames()`.
    pub const fn nb_frames(&self) -> i32 {
        self.animation.nb_frames
    }

    /// Mirrors `GenericBitmap::getFrameRate()`.
    pub const fn frame_rate(&self) -> i32 {
        self.animation.frame_rate
    }

    /// Mirrors `GenericBitmap::getNbLoops()`.
    pub const fn nb_loops(&self) -> i32 {
        self.animation.nb_loops
    }

    /// Mirrors `FileBitmap::getData()`.
    pub fn data(&self) -> Option<&[u8]> {
        self.data.as_deref()
    }

    /// Mirrors `FileBitmap::getData()` including the upstream `msg_Warn` diagnostic
    /// `"FileBitmap::getData() returns NULL"` when no buffer was loaded.
    pub fn get_data_with_warn(&self, warn: &mut dyn FnMut(&str)) -> Option<&[u8]> {
        if self.data.is_none() {
            warn("FileBitmap::getData() returns NULL");
        }
        self.data.as_deref()
    }
}

/// Pure-Rust approximation of `vlc_path2uri(path, NULL)` for local filesystem paths.
///
/// Returns `None` for empty inputs.
pub fn path_to_uri(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }

    let normalized = path.replace('\\', "/");
    let mut uri = String::with_capacity(normalized.len() + 8);
    uri.push_str("file://");

    let bytes = normalized.as_bytes();
    let is_windows_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';

    if !normalized.starts_with('/') {
        uri.push('/');
    }

    for (idx, &byte) in bytes.iter().enumerate() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/')
            || (is_windows_drive && idx == 1 && byte == b':');
        if keep {
            uri.push(byte as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(uri, "%{byte:02X}");
        }
    }

    Some(uri)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockImageHandler {
        recorded_uris: Vec<String>,
        response: Option<(u32, u32, Picture)>,
    }

    impl ImageHandler for MockImageHandler {
        fn read_url(&mut self, uri: &str, fmt_out: &mut VideoFormat) -> Option<Picture> {
            assert_eq!(fmt_out.chroma, VLC_CODEC_RGBA);
            self.recorded_uris.push(uri.to_owned());
            if let Some((w, h, pic)) = self.response.take() {
                fmt_out.width = w;
                fmt_out.height = h;
                Some(pic)
            } else {
                None
            }
        }
    }

    #[test]
    fn test_rgba_to_premultiplied_bgra_with_stride() {
        // 2x2 image with pitch = 12 (4 bytes padding per row)
        // Row 0: (255, 0, 0, 255), (0, 255, 128, 128) + padding
        // Row 1: (100, 150, 200, 0), (200, 100, 50, 255) + padding
        let pixels = vec![
            255, 0, 0, 255, 0, 255, 128, 128, 99, 99, 99, 99, // row 0
            100, 150, 200, 0, 200, 100, 50, 255, 77, 77, 77, 77, // row 1
        ];
        let plane = Plane::with_pitch(2, 2, 12, pixels).expect("valid plane");
        let pic = Picture {
            format: VideoFormat {
                chroma: VLC_CODEC_RGBA,
                width: 2,
                height: 2,
            },
            planes: vec![plane],
        };
        let mut handler = MockImageHandler {
            recorded_uris: Vec::new(),
            response: Some((2, 2, pic)),
        };

        let bmp = FileBitmap::new(&mut handler, "file:///skin/btn.png", 0x010203, 4, 24, 1)
            .expect("bitmap should construct");

        assert_eq!(bmp.width(), 2);
        assert_eq!(bmp.height(), 2);
        assert_eq!(bmp.nb_frames(), 4);
        assert_eq!(bmp.frame_rate(), 24);
        assert_eq!(bmp.nb_loops(), 1);

        let data = bmp.data().expect("data should be present");
        assert_eq!(
            data,
            &[
                // Pixel (0, 0): B=0, G=0, R=255, A=255
                0, 0, 255, 255,
                // Pixel (1, 0): B=128*128/255=64, G=255*128/255=128, R=0, A=128
                64, 128, 0, 128,
                // Pixel (0, 1): A=0 -> premultiplied RGB all 0, A=0
                0, 0, 0, 0,
                // Pixel (1, 1): B=50, G=100, R=200, A=255
                50, 100, 200, 255,
            ]
        );
    }

    #[test]
    fn test_transparent_color_key_sets_alpha_zero() {
        let pixels = vec![
            0xFF, 0x00, 0xFF, 0xFF, // matches 0xFF00FF -> alpha forced to 0
            0x12, 0x34, 0x56, 0x80, // does not match -> alpha kept as 0x80
        ];
        let plane = Plane::new_rgba(2, 1, pixels).expect("valid plane");
        let pic = Picture {
            format: VideoFormat {
                chroma: VLC_CODEC_RGBA,
                width: 2,
                height: 1,
            },
            planes: vec![plane],
        };
        let mut handler = MockImageHandler {
            recorded_uris: Vec::new(),
            response: Some((2, 1, pic)),
        };

        let bmp = FileBitmap::with_defaults(&mut handler, "zip://skin.vlt/a.png", 0xFF00FF)
            .expect("bitmap should construct");
        let data = bmp.data().expect("data should exist");

        // First pixel premultiplied BGRA=(255,0,255) with A=0 due to color key match
        assert_eq!(&data[0..4], &[255, 0, 255, 0]);
        // Second pixel keeps alpha 0x80
        assert_eq!(data[7], 0x80);
    }

    #[test]
    fn test_path_to_uri_and_passthrough() {
        assert_eq!(
            path_to_uri("/usr/share/vlc/my skin.png").as_deref(),
            Some("file:///usr/share/vlc/my%20skin.png")
        );
        assert_eq!(
            path_to_uri(r"C:\Skins\play btn.png").as_deref(),
            Some("file:///C:/Skins/play%20btn.png")
        );
        assert_eq!(path_to_uri(""), None);

        let mut handler = MockImageHandler {
            recorded_uris: Vec::new(),
            response: None,
        };
        let _ = FileBitmap::with_defaults(&mut handler, r"C:\Skins\icon.png", 0).unwrap();
        let _ = FileBitmap::with_defaults(&mut handler, "http://example.com/icon.png", 0).unwrap();
        assert_eq!(
            handler.recorded_uris,
            vec![
                "file:///C:/Skins/icon.png".to_owned(),
                "http://example.com/icon.png".to_owned(),
            ]
        );
    }

    #[test]
    fn test_missing_image_returns_null_and_warns() {
        let mut handler = MockImageHandler {
            recorded_uris: Vec::new(),
            response: None,
        };
        let bmp = FileBitmap::with_defaults(&mut handler, "/nonexistent.png", 0)
            .expect("missing image returns empty bitmap");

        assert_eq!(bmp.width(), 0);
        assert_eq!(bmp.height(), 0);
        assert!(bmp.data().is_none());

        let mut logged = Vec::new();
        assert!(bmp.get_data_with_warn(&mut |msg| logged.push(msg.to_owned())).is_none());
        assert_eq!(logged, vec!["FileBitmap::getData() returns NULL"]);
    }

    #[test]
    fn test_dimension_mul_overflow_returns_nomem() {
        let pic = Picture {
            format: VideoFormat {
                chroma: VLC_CODEC_RGBA,
                width: u32::MAX,
                height: 2,
            },
            planes: Vec::new(),
        };
        let err = FileBitmap::convert_picture_to_premultiplied_bgra(&pic, u32::MAX, 2, 0)
            .expect_err("overflowing dimensions must fail");
        assert_eq!(err, VlcError::NoMem);
    }
}
