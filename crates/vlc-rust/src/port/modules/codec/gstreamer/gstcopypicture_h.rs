//! Pure-Rust port of `videolan/vlc` `modules/codec/gstreamer/gstcopypicture.h`.
//!
//! Upstream header: `modules/codec/gstreamer/gstcopypicture.h`
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Author: Yann Lochet <yann@l0chet.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), matching the upstream VLC module header.
//!
//! Declares the plane-by-plane frame copy interface (`gst_CopyPicture`)
//! for transferring decoded `GstVideoFrame` buffers into VLC `picture_t`
//! surfaces when zero-copy buffer sharing is unavailable.

use crate::prelude::*;

/// Maximum number of planes supported by GStreamer `GstVideoFrame` (`GST_VIDEO_MAX_PLANES`).
pub const GST_VIDEO_MAX_PLANES: usize = 4;

/// Maximum number of planes supported by VLC `picture_t` (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Pure-Rust representation of a single VLC `plane_t` within `picture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    /// Backing pixel storage (`p_pixels`).
    pub pixels: Vec<u8>,
    /// Number of allocated scanlines (`i_lines`).
    pub lines: usize,
    /// Stride in bytes between consecutive scanlines (`i_pitch`).
    pub pitch: usize,
    /// Number of visible scanlines (`i_visible_lines`).
    pub visible_lines: usize,
    /// Visible byte width per scanline (`i_visible_pitch`).
    pub visible_pitch: usize,
    /// Byte stride between adjacent pixels (`i_pixel_pitch`).
    pub pixel_pitch: usize,
}

impl PicturePlane {
    /// Creates a zero-initialized `PicturePlane` with the given dimensions and stride.
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize, pixel_pitch: usize) -> Self {
        let len = lines.saturating_mul(pitch);
        Self {
            pixels: vec![0u8; len],
            lines,
            pitch,
            visible_lines,
            visible_pitch,
            pixel_pitch,
        }
    }
}

/// Pure-Rust representation of VLC `picture_t` sufficient for `gst_copy_picture`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Pixel format / chroma fourcc (`format.i_chroma`).
    pub chroma: VlcFourcc,
    /// Presentation timestamp (`date`).
    pub date: VlcTick,
    /// Image planes (`p[0..i_planes]`).
    pub planes: Vec<PicturePlane>,
}

impl Picture {
    /// Creates a new `Picture` from a chroma fourcc and plane descriptors.
    pub fn new(chroma: VlcFourcc, planes: Vec<PicturePlane>) -> Self {
        Self {
            chroma,
            date: VLC_TICK_INVALID,
            planes,
        }
    }

    /// Number of planes (`i_planes`).
    pub fn plane_count(&self) -> usize {
        self.planes.len()
    }
}

/// Pure-Rust representation of a single mapped plane in `GstVideoFrame`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVideoPlane {
    /// Mapped plane bytes (`GST_VIDEO_FRAME_PLANE_DATA`).
    pub data: Vec<u8>,
    /// Plane stride in bytes (`GST_VIDEO_FRAME_PLANE_STRIDE`).
    pub stride: usize,
    /// Component width in pixels (`GST_VIDEO_FRAME_COMP_WIDTH`).
    pub comp_width: usize,
    /// Component height in lines (`GST_VIDEO_FRAME_COMP_HEIGHT`).
    pub comp_height: usize,
    /// Component pixel stride in bytes (`GST_VIDEO_FRAME_COMP_PSTRIDE`).
    pub comp_pstride: usize,
}

impl GstVideoPlane {
    /// Active byte width per row (`COMP_WIDTH * COMP_PSTRIDE`).
    pub fn row_bytes(&self) -> VlcResult<usize> {
        self.comp_width
            .checked_mul(self.comp_pstride)
            .ok_or_else(|| VlcError::InvalidArg("plane row byte width overflow".to_string()))
    }
}

/// Pure-Rust representation of GStreamer `GstVideoFrame`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVideoFrame {
    /// Mapped video format fourcc.
    pub format: VlcFourcc,
    /// Frame width in pixels.
    pub width: usize,
    /// Frame height in pixels.
    pub height: usize,
    /// Presentation timestamp.
    pub pts: VlcTick,
    /// Decoding timestamp.
    pub dts: VlcTick,
    /// Mapped video planes.
    pub planes: Vec<GstVideoPlane>,
}

impl GstVideoFrame {
    /// Creates a new `GstVideoFrame` with invalid timestamps.
    pub fn new(format: VlcFourcc, width: usize, height: usize, planes: Vec<GstVideoPlane>) -> Self {
        Self {
            format,
            width,
            height,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            planes,
        }
    }
}

/// Computes the minimum buffer size in bytes required to access `copy_lines`
/// scanlines of `row_bytes` width at `stride`.
fn required_buffer_bytes(copy_lines: usize, stride: usize, row_bytes: usize) -> VlcResult<usize> {
    if copy_lines == 0 || row_bytes == 0 {
        return Ok(0);
    }
    let last_row_offset = (copy_lines - 1)
        .checked_mul(stride)
        .ok_or_else(|| VlcError::InvalidArg("plane stride offset overflow".to_string()))?;
    last_row_offset
        .checked_add(row_bytes)
        .ok_or_else(|| VlcError::InvalidArg("plane buffer size overflow".to_string()))
}

/// Copies frame data from a `GstVideoFrame` into a downstream VLC `Picture`.
///
/// Mirrors `void gst_CopyPicture( picture_t *p_pic, GstVideoFrame *p_frame )`
/// declared in `modules/codec/gstreamer/gstcopypicture.h`.
///
/// Copies each plane line-by-line up to `min(dst.lines, src.comp_height)` rows,
/// handling independent source and destination strides safely. Validates all
/// planes before mutating `pic`.
pub fn gst_copy_picture(pic: &mut Picture, frame: &GstVideoFrame) -> VlcResult<()> {
    let plane_count = pic.planes.len();
    if plane_count > PICTURE_PLANE_MAX {
        return Err(VlcError::InvalidArg(format!(
            "destination picture has {plane_count} planes, exceeding PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})"
        )));
    }
    if frame.planes.len() < plane_count {
        return Err(VlcError::InvalidArg(format!(
            "source GstVideoFrame has {} planes, fewer than destination picture's {plane_count}",
            frame.planes.len()
        )));
    }

    // Pre-validate every plane before mutating destination pixel buffers.
    for (plane_idx, (dst, src)) in pic.planes.iter().zip(frame.planes.iter()).enumerate() {
        let row_bytes = src.row_bytes()?;
        let copy_lines = dst.lines.min(src.comp_height);
        if copy_lines == 0 || row_bytes == 0 {
            continue;
        }
        if row_bytes > src.stride {
            return Err(VlcError::InvalidArg(format!(
                "plane {plane_idx}: row width ({row_bytes}) exceeds source stride ({})",
                src.stride
            )));
        }
        if row_bytes > dst.pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane {plane_idx}: row width ({row_bytes}) exceeds destination pitch ({})",
                dst.pitch
            )));
        }
        let src_needed = required_buffer_bytes(copy_lines, src.stride, row_bytes)?;
        if src.data.len() < src_needed {
            return Err(VlcError::InvalidArg(format!(
                "plane {plane_idx}: source buffer len {} < required {src_needed}",
                src.data.len()
            )));
        }
        let dst_needed = required_buffer_bytes(copy_lines, dst.pitch, row_bytes)?;
        if dst.pixels.len() < dst_needed {
            return Err(VlcError::InvalidArg(format!(
                "plane {plane_idx}: destination buffer len {} < required {dst_needed}",
                dst.pixels.len()
            )));
        }
    }

    for (dst, src) in pic.planes.iter_mut().zip(frame.planes.iter()) {
        let row_bytes = src.row_bytes()?;
        let copy_lines = dst.lines.min(src.comp_height);
        if copy_lines == 0 || row_bytes == 0 {
            continue;
        }
        for line in 0..copy_lines {
            let src_off = line * src.stride;
            let dst_off = line * dst.pitch;
            dst.pixels[dst_off..dst_off + row_bytes]
                .copy_from_slice(&src.data[src_off..src_off + row_bytes]);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_single_plane_with_different_strides() {
        let fourcc = VlcFourcc::from_bytes(*b"BGRA");
        // 2x2 BGRA image: row_bytes = 2 * 4 = 8, src stride = 12, dst pitch = 16
        let src_data = vec![
            1, 2, 3, 4, 5, 6, 7, 8, 0xAA, 0xAA, 0xAA, 0xAA,
            9, 10, 11, 12, 13, 14, 15, 16, 0xBB, 0xBB, 0xBB, 0xBB,
        ];
        let frame = GstVideoFrame::new(
            fourcc,
            2,
            2,
            vec![GstVideoPlane {
                data: src_data,
                stride: 12,
                comp_width: 2,
                comp_height: 2,
                comp_pstride: 4,
            }],
        );
        let mut pic = Picture::new(fourcc, vec![PicturePlane::new(2, 16, 2, 8, 4)]);

        gst_copy_picture(&mut pic, &frame).expect("single-plane copy should succeed");

        assert_eq!(&pic.planes[0].pixels[0..8], &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(&pic.planes[0].pixels[8..16], &[0; 8]);
        assert_eq!(&pic.planes[0].pixels[16..24], &[9, 10, 11, 12, 13, 14, 15, 16]);
        assert_eq!(&pic.planes[0].pixels[24..32], &[0; 8]);
    }

    #[test]
    fn copy_multi_plane_i420_clamps_to_min_lines() {
        let fourcc = VlcFourcc::from_bytes(*b"I420");
        // Y: 4x3 in src, dst has 2 lines -> should copy 2 lines.
        // U, V: 2x2 in src, dst has 2 lines.
        let y_src = vec![
            10, 11, 12, 13, 0xFF,
            20, 21, 22, 23, 0xFF,
            30, 31, 32, 33, 0xFF,
        ];
        let u_src = vec![40, 41, 42, 43];
        let v_src = vec![50, 51, 52, 53];

        let frame = GstVideoFrame::new(
            fourcc,
            4,
            3,
            vec![
                GstVideoPlane {
                    data: y_src,
                    stride: 5,
                    comp_width: 4,
                    comp_height: 3,
                    comp_pstride: 1,
                },
                GstVideoPlane {
                    data: u_src,
                    stride: 2,
                    comp_width: 2,
                    comp_height: 2,
                    comp_pstride: 1,
                },
                GstVideoPlane {
                    data: v_src,
                    stride: 2,
                    comp_width: 2,
                    comp_height: 2,
                    comp_pstride: 1,
                },
            ],
        );

        let mut pic = Picture::new(
            fourcc,
            vec![
                PicturePlane::new(2, 4, 2, 4, 1),
                PicturePlane::new(2, 2, 2, 2, 1),
                PicturePlane::new(2, 2, 2, 2, 1),
            ],
        );

        gst_copy_picture(&mut pic, &frame).expect("I420 copy should succeed");

        assert_eq!(pic.planes[0].pixels, vec![10, 11, 12, 13, 20, 21, 22, 23]);
        assert_eq!(pic.planes[1].pixels, vec![40, 41, 42, 43]);
        assert_eq!(pic.planes[2].pixels, vec![50, 51, 52, 53]);
    }

    #[test]
    fn rejects_invalid_plane_count_and_leaves_picture_untouched() {
        let fourcc = VlcFourcc::from_bytes(*b"NV12");
        let frame = GstVideoFrame::new(
            fourcc,
            2,
            2,
            vec![GstVideoPlane {
                data: vec![1, 2, 3, 4],
                stride: 2,
                comp_width: 2,
                comp_height: 2,
                comp_pstride: 1,
            }],
        );
        let mut pic = Picture::new(
            fourcc,
            vec![
                PicturePlane::new(2, 2, 2, 2, 1),
                PicturePlane::new(1, 2, 1, 2, 1),
            ],
        );

        let err = gst_copy_picture(&mut pic, &frame).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(pic.planes[0].pixels, vec![0, 0, 0, 0]);
    }

    #[test]
    fn rejects_insufficient_stride_atomically_across_planes() {
        let fourcc = VlcFourcc::from_bytes(*b"I420");
        let frame = GstVideoFrame::new(
            fourcc,
            4,
            2,
            vec![
                GstVideoPlane {
                    data: vec![9; 8],
                    stride: 4,
                    comp_width: 4,
                    comp_height: 2,
                    comp_pstride: 1,
                },
                GstVideoPlane {
                    data: vec![7; 2],
                    stride: 1, // smaller than comp_width * comp_pstride (2)
                    comp_width: 2,
                    comp_height: 1,
                    comp_pstride: 1,
                },
            ],
        );
        let mut pic = Picture::new(
            fourcc,
            vec![
                PicturePlane::new(2, 4, 2, 4, 1),
                PicturePlane::new(1, 2, 1, 2, 1),
            ],
        );

        let err = gst_copy_picture(&mut pic, &frame).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        // Plane 0 must remain untouched because pre-validation failed on plane 1.
        assert_eq!(pic.planes[0].pixels, vec![0; 8]);
    }
}
