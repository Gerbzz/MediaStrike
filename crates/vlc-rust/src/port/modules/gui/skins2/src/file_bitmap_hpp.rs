//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/file_bitmap.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/file_bitmap.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Number of bytes per pixel in a linear `FileBitmap` buffer (`B, G, R, A`).
pub const BYTES_PER_PIXEL: usize = 4;

/// Default frame count matching `FileBitmap(..., int nbFrames = 1, ...)`.
pub const DEFAULT_NB_FRAMES: i32 = 1;

/// Default frame rate matching `FileBitmap(..., int fps = 0, ...)`.
pub const DEFAULT_FPS: i32 = 0;

/// Default loop count matching `FileBitmap(..., int nbLoops = 0)`.
pub const DEFAULT_NB_LOOPS: i32 = 0;

/// 24-bit `0xRRGGBB` mask for transparency color matching.
pub const TRANSPARENT_COLOR_MASK: u32 = 0x00FF_FFFF;

/// Generic interface for skins2 bitmaps (`GenericBitmap` from `generic_bitmap.hpp`).
pub trait GenericBitmap {
    /// Get the width of the bitmap in pixels.
    fn width(&self) -> i32;

    /// Get the height of the bitmap in pixels.
    fn height(&self) -> i32;

    /// Get a linear buffer containing the image data.
    ///
    /// Each pixel is stored in 4 bytes in the order `B, G, R, A`.
    /// Returns `None` if no pixel buffer has been loaded.
    fn data(&self) -> Option<&[u8]>;

    /// Get the number of frames in the bitmap.
    fn nb_frames(&self) -> i32 {
        DEFAULT_NB_FRAMES
    }

    /// Get the number of frames per second (for animated bitmaps).
    fn frame_rate(&self) -> i32 {
        DEFAULT_FPS
    }

    /// Get the number of loops (for animated bitmaps).
    fn nb_loops(&self) -> i32 {
        DEFAULT_NB_LOOPS
    }
}

/// Construction parameters mirroring the C++ `FileBitmap` constructor arguments.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FileBitmapDesc {
    /// Source file path or URI.
    pub file_name: String,
    /// Transparency color in `0xRRGGBB` format.
    pub transparent_color: u32,
    /// Number of animation frames (default `1`).
    pub nb_frames: i32,
    /// Animation frame rate in frames per second (default `0`).
    pub fps: i32,
    /// Animation loop count (default `0`).
    pub nb_loops: i32,
}

impl FileBitmapDesc {
    /// Create a descriptor using VLC's default animation parameters (`nbFrames = 1`, `fps = 0`, `nbLoops = 0`).
    pub fn new(file_name: impl Into<String>, transparent_color: u32) -> Self {
        Self {
            file_name: file_name.into(),
            transparent_color,
            nb_frames: DEFAULT_NB_FRAMES,
            fps: DEFAULT_FPS,
            nb_loops: DEFAULT_NB_LOOPS,
        }
    }
}

/// Bitmap loaded from a file (`FileBitmap` in `modules/gui/skins2/src/file_bitmap.hpp`).
///
/// Pixel data is stored linearly as 4 bytes per pixel in `B, G, R, A` order
/// with RGB channels premultiplied by alpha and pixels matching `aColor`
/// (`0xRRGGBB`) forced to alpha `0`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FileBitmap {
    file_name: String,
    transparent_color: u32,
    nb_frames: i32,
    frame_rate: i32,
    nb_loops: i32,
    width: i32,
    height: i32,
    data: Option<Vec<u8>>,
}

impl FileBitmap {
    /// Construct an empty/unloaded `FileBitmap` (`m_width = 0`, `m_height = 0`, `m_pData = NULL`).
    pub fn new_empty(
        file_name: impl Into<String>,
        a_color: u32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> Self {
        Self {
            file_name: file_name.into(),
            transparent_color: a_color,
            nb_frames,
            frame_rate: fps,
            nb_loops,
            width: 0,
            height: 0,
            data: None,
        }
    }

    /// Construct a `FileBitmap` from decoded `R, G, B, A` pixel data, converting it
    /// into premultiplied `B, G, R, A` and applying `a_color` (`0xRRGGBB`) transparency.
    #[allow(clippy::too_many_arguments)]
    pub fn from_rgba(
        file_name: impl Into<String>,
        width: i32,
        height: i32,
        rgba: &[u8],
        pitch: usize,
        a_color: u32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> VlcResult<Self> {
        let w = usize::try_from(width)
            .map_err(|_| VlcError::InvalidArg(format!("negative bitmap width: {width}")))?;
        let h = usize::try_from(height)
            .map_err(|_| VlcError::InvalidArg(format!("negative bitmap height: {height}")))?;

        let bgra = rgba_to_premultiplied_bgra(rgba, w, h, pitch, a_color)?;

        Ok(Self {
            file_name: file_name.into(),
            transparent_color: a_color,
            nb_frames,
            frame_rate: fps,
            nb_loops,
            width,
            height,
            data: Some(bgra),
        })
    }

    /// Construct a `FileBitmap` from an existing linear `B, G, R, A` pixel buffer.
    #[allow(clippy::too_many_arguments)]
    pub fn from_bgra_raw(
        file_name: impl Into<String>,
        width: i32,
        height: i32,
        bgra: Vec<u8>,
        a_color: u32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> VlcResult<Self> {
        let expected_len = checked_bgra_buffer_len(width, height)?;
        if bgra.len() != expected_len {
            return Err(VlcError::InvalidArg(format!(
                "BGRA buffer length {} does not match {}x{}x4 ({})",
                bgra.len(),
                width,
                height,
                expected_len
            )));
        }

        Ok(Self {
            file_name: file_name.into(),
            transparent_color: a_color,
            nb_frames,
            frame_rate: fps,
            nb_loops,
            width,
            height,
            data: Some(bgra),
        })
    }

    /// Get the width of the bitmap (`FileBitmap::getWidth`).
    pub fn get_width(&self) -> i32 {
        self.width
    }

    /// Get the height of the bitmap (`FileBitmap::getHeight`).
    pub fn get_height(&self) -> i32 {
        self.height
    }

    /// Get a linear buffer containing the image data (`FileBitmap::getData`).
    ///
    /// Each pixel is stored in 4 bytes in the order `B, G, R, A`.
    pub fn get_data(&self) -> Option<&[u8]> {
        self.data.as_deref()
    }

    /// Get the number of frames in the bitmap (`GenericBitmap::getNbFrames`).
    pub fn get_nb_frames(&self) -> i32 {
        self.nb_frames
    }

    /// Get the frame rate of the bitmap (`GenericBitmap::getFrameRate`).
    pub fn get_frame_rate(&self) -> i32 {
        self.frame_rate
    }

    /// Get the loop count of the bitmap (`GenericBitmap::getNbLoops`).
    pub fn get_nb_loops(&self) -> i32 {
        self.nb_loops
    }

    /// Get the source filename or URI passed at construction.
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    /// Get the transparency color (`0xRRGGBB`) passed at construction.
    pub fn transparent_color(&self) -> u32 {
        self.transparent_color
    }

    /// Return `true` if pixel data is currently loaded.
    pub fn is_loaded(&self) -> bool {
        self.data.is_some()
    }

    /// Return the loaded pixel buffer length in bytes (`0` when unloaded).
    pub fn byte_len(&self) -> usize {
        self.data.as_ref().map_or(0, Vec::len)
    }
}

impl GenericBitmap for FileBitmap {
    fn width(&self) -> i32 {
        self.get_width()
    }

    fn height(&self) -> i32 {
        self.get_height()
    }

    fn data(&self) -> Option<&[u8]> {
        self.get_data()
    }

    fn nb_frames(&self) -> i32 {
        self.get_nb_frames()
    }

    fn frame_rate(&self) -> i32 {
        self.get_frame_rate()
    }

    fn nb_loops(&self) -> i32 {
        self.get_nb_loops()
    }
}

/// Compute `width * height * 4` safely, rejecting negative dimensions or overflow.
pub fn checked_bgra_buffer_len(width: i32, height: i32) -> VlcResult<usize> {
    let w = u32::try_from(width)
        .map_err(|_| VlcError::InvalidArg(format!("negative bitmap width: {width}")))?;
    let h = u32::try_from(height)
        .map_err(|_| VlcError::InvalidArg(format!("negative bitmap height: {height}")))?;

    w.checked_mul(BYTES_PER_PIXEL as u32)
        .and_then(|row_bytes| row_bytes.checked_mul(h))
        .and_then(|bytes| usize::try_from(bytes).ok())
        .and_then(|bytes| (bytes <= isize::MAX as usize).then_some(bytes))
        .ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "bitmap dimensions {width}x{height} overflow buffer size"
            ))
        })
}

/// Convert `R, G, B, A` pixels into premultiplied `B, G, R, A` while applying `a_color` (`0xRRGGBB`) colorkeying.
pub fn rgba_to_premultiplied_bgra(
    rgba: &[u8],
    width: usize,
    height: usize,
    pitch: usize,
    a_color: u32,
) -> VlcResult<Vec<u8>> {
    let row_bytes = width.checked_mul(BYTES_PER_PIXEL).ok_or_else(|| {
        VlcError::InvalidArg(format!("bitmap row width {width} overflows byte size"))
    })?;
    let total_bytes = row_bytes.checked_mul(height).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "bitmap dimensions {width}x{height} overflow buffer size"
        ))
    })?;

    if height == 0 || width == 0 {
        return Ok(Vec::with_capacity(total_bytes));
    }

    if pitch < row_bytes {
        return Err(VlcError::InvalidArg(format!(
            "source pitch {pitch} is smaller than row byte width {row_bytes}"
        )));
    }

    let required_src_len = pitch
        .checked_mul(height - 1)
        .and_then(|offset| offset.checked_add(row_bytes))
        .ok_or_else(|| VlcError::InvalidArg("source stride calculation overflow".to_string()))?;

    if rgba.len() < required_src_len {
        return Err(VlcError::InvalidArg(format!(
            "source RGBA buffer length {} is smaller than required {}",
            rgba.len(),
            required_src_len
        )));
    }

    let mut out = Vec::with_capacity(total_bytes);
    for y in 0..height {
        let row_start = y * pitch;
        let row = &rgba[row_start..row_start + row_bytes];
        for px in row.chunks_exact(BYTES_PER_PIXEL) {
            let r = px[0] as u32;
            let g = px[1] as u32;
            let b = px[2] as u32;
            let a = px[3] as u32;

            out.push(((b * a) / 255) as u8);
            out.push(((g * a) / 255) as u8);
            out.push(((r * a) / 255) as u8);

            let rgb = (r << 16) | (g << 8) | b;
            if a_color == rgb {
                out.push(0);
            } else {
                out.push(a as u8);
            }
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_bitmap_defaults_and_unloaded_data() {
        let bmp = FileBitmap::new_empty(
            "skin/button.png",
            0xFF00FF,
            DEFAULT_NB_FRAMES,
            DEFAULT_FPS,
            DEFAULT_NB_LOOPS,
        );
        assert_eq!(bmp.get_width(), 0);
        assert_eq!(bmp.get_height(), 0);
        assert_eq!(bmp.get_data(), None);
        assert!(!bmp.is_loaded());
        assert_eq!(bmp.byte_len(), 0);
        assert_eq!(bmp.get_nb_frames(), 1);
        assert_eq!(bmp.get_frame_rate(), 0);
        assert_eq!(bmp.get_nb_loops(), 0);
        assert_eq!(bmp.file_name(), "skin/button.png");
        assert_eq!(bmp.transparent_color(), 0xFF00FF);
    }

    #[test]
    fn from_rgba_converts_to_premultiplied_bgra_with_colorkey() {
        // 2x1 pixels with 2-byte extra row padding (pitch = 10)
        // Pixel 0: opaque magenta (255, 0, 255, 255) matching aColor = 0xFF00FF -> alpha forced to 0
        // Pixel 1: semi-transparent (255, 128, 0, 128) -> premultiplied BGRA
        let rgba = [
            255, 0, 255, 255, 255, 128, 0, 128, 0xAA, 0xBB,
        ];
        let bmp = FileBitmap::from_rgba(
            "theme/play.png",
            2,
            1,
            &rgba,
            10,
            0x00FF_00FF,
            4,
            15,
            2,
        )
        .expect("valid RGBA image");

        assert!(bmp.is_loaded());
        assert_eq!(bmp.get_width(), 2);
        assert_eq!(bmp.get_height(), 1);
        assert_eq!(bmp.byte_len(), 8);
        assert_eq!(bmp.get_nb_frames(), 4);
        assert_eq!(bmp.get_frame_rate(), 15);
        assert_eq!(bmp.get_nb_loops(), 2);

        let expected = [
            255,
            0,
            255,
            0, // colorkey hit -> alpha 0
            0,
            ((128u32 * 128u32) / 255) as u8,
            ((255u32 * 128u32) / 255) as u8,
            128,
        ];
        assert_eq!(bmp.get_data(), Some(expected.as_slice()));
    }

    #[test]
    fn rejects_negative_overflow_and_short_buffers() {
        assert!(matches!(
            checked_bgra_buffer_len(-1, 10),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            checked_bgra_buffer_len(i32::MAX, i32::MAX),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            FileBitmap::from_rgba("bad.png", 2, 2, &[0u8; 8], 8, 0, 1, 0, 0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            FileBitmap::from_bgra_raw("bad_raw.png", 2, 2, vec![0u8; 12], 0, 1, 0, 0),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn generic_bitmap_trait_matches_file_bitmap_accessors() {
        let bmp = FileBitmap::from_bgra_raw(
            "icon.png",
            1,
            2,
            vec![1, 2, 3, 255, 4, 5, 6, 128],
            0x0011_2233,
            3,
            24,
            1,
        )
        .expect("valid raw BGRA");

        let iface: &dyn GenericBitmap = &bmp;
        assert_eq!(iface.width(), 1);
        assert_eq!(iface.height(), 2);
        assert_eq!(iface.nb_frames(), 3);
        assert_eq!(iface.frame_rate(), 24);
        assert_eq!(iface.nb_loops(), 1);
        assert_eq!(iface.data(), Some([1, 2, 3, 255, 4, 5, 6, 128].as_slice()));
    }
}
