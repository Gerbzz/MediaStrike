//! Pure-Rust port of `videolan/vlc` `modules/codec/gstreamer/gstcopypicture.c`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Author: Yann Lochet <yann@l0chet.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream `videolan/vlc` provenance.

use crate::prelude::*;

/// Maximum number of planes in a VLC picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Maximum number of planes in a GStreamer video frame (`GST_VIDEO_MAX_PLANES`).
pub const GST_VIDEO_MAX_PLANES: usize = 4;

/// Maximum number of components in a GStreamer video frame (`GST_VIDEO_MAX_COMPONENTS`).
pub const GST_VIDEO_MAX_COMPONENTS: usize = 4;

/// Description of a single planar graphic buffer in a VLC picture (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    /// Plane pixel data (`p_pixels`).
    pub pixels: Vec<u8>,
    /// Number of lines, including margins (`i_lines`).
    pub lines: usize,
    /// Number of bytes per line, including margins (`i_pitch`).
    pub pitch: usize,
    /// Size of a macropixel in bytes, typically 1 (`i_pixel_pitch`).
    pub pixel_pitch: usize,
    /// Number of visible lines (`i_visible_lines`).
    pub visible_lines: usize,
    /// Number of bytes for visible pixels per line (`i_visible_pitch`).
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane buffer with the given line count, pitch, and pixel pitch.
    pub fn new(lines: usize, pitch: usize, pixel_pitch: usize) -> VlcResult<Self> {
        let total = lines
            .checked_mul(pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane buffer size overflow".into()))?;
        Ok(Self {
            pixels: vec![0u8; total],
            lines,
            pitch,
            pixel_pitch,
            visible_lines: lines,
            visible_pitch: pitch,
        })
    }
}

/// Pure-Rust representation of a VLC video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Allocated planes (`p[0..i_planes]`).
    pub planes: Vec<Plane>,
    /// Display timestamp (`date`).
    pub date: VlcTick,
    /// Force picture display (`b_force`).
    pub force: bool,
    /// Still frame flag (`b_still`).
    pub still: bool,
    /// Progressive frame flag (`b_progressive`).
    pub progressive: bool,
    /// Top field first flag (`b_top_field_first`).
    pub top_field_first: bool,
    /// Multiview left-eye flag (`b_multiview_left_eye`).
    pub multiview_left_eye: bool,
    /// Number of displayed fields (`i_nb_fields`).
    pub nb_fields: u32,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            planes: Vec::new(),
            date: VLC_TICK_INVALID,
            force: false,
            still: false,
            progressive: false,
            top_field_first: false,
            multiview_left_eye: false,
            nb_fields: 0,
        }
    }
}

impl Picture {
    /// Creates a new `Picture` from its planes, verifying it does not exceed `PICTURE_PLANE_MAX`.
    pub fn new(planes: Vec<Plane>) -> VlcResult<Self> {
        if planes.len() > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "picture plane count {} exceeds PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})",
                planes.len()
            )));
        }
        Ok(Self {
            planes,
            ..Self::default()
        })
    }

    /// Returns the number of allocated planes (`i_planes`).
    pub fn plane_count(&self) -> usize {
        self.planes.len()
    }
}

/// Per-plane data and component geometry extracted from a `GstVideoFrame`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GstVideoPlane {
    /// Plane buffer data (`GST_VIDEO_FRAME_PLANE_DATA`).
    pub data: Vec<u8>,
    /// Plane line stride in bytes (`GST_VIDEO_FRAME_PLANE_STRIDE`).
    pub stride: usize,
    /// Component width in samples (`GST_VIDEO_FRAME_COMP_WIDTH`).
    pub comp_width: usize,
    /// Component height in lines (`GST_VIDEO_FRAME_COMP_HEIGHT`).
    pub comp_height: usize,
    /// Component pixel stride in bytes (`GST_VIDEO_FRAME_COMP_PSTRIDE`).
    pub comp_pstride: usize,
}

impl GstVideoPlane {
    /// Constructs a `GstVideoPlane` descriptor.
    pub fn new(
        data: Vec<u8>,
        stride: usize,
        comp_width: usize,
        comp_height: usize,
        comp_pstride: usize,
    ) -> Self {
        Self {
            data,
            stride,
            comp_width,
            comp_height,
            comp_pstride,
        }
    }

    /// Returns the active byte width per row (`comp_width * comp_pstride`), or `None` on overflow.
    pub fn row_byte_width(&self) -> Option<usize> {
        self.comp_width.checked_mul(self.comp_pstride)
    }
}

/// Pure-Rust representation of a mapped GStreamer video frame (`GstVideoFrame`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GstVideoFrame {
    /// Mapped planes of the GStreamer video frame.
    pub planes: Vec<GstVideoPlane>,
}

impl GstVideoFrame {
    /// Creates a new `GstVideoFrame`, verifying it does not exceed `GST_VIDEO_MAX_PLANES`.
    pub fn new(planes: Vec<GstVideoPlane>) -> VlcResult<Self> {
        if planes.len() > GST_VIDEO_MAX_PLANES {
            return Err(VlcError::InvalidArg(format!(
                "GStreamer plane count {} exceeds GST_VIDEO_MAX_PLANES ({GST_VIDEO_MAX_PLANES})",
                planes.len()
            )));
        }
        Ok(Self { planes })
    }
}

struct PlaneCopyPlan {
    row_bytes: usize,
    lines_to_copy: usize,
    src_stride: usize,
    dst_stride: usize,
}

/// Copy the frame data from the `GstVideoFrame` (from decoder)
/// to the `Picture` obtained from downstream in VLC.
///
/// Mirrors `gst_CopyPicture` in `modules/codec/gstreamer/gstcopypicture.c`.
/// As noted upstream, this function should be avoided as much as possible,
/// since it involves a complete frame copy.
pub fn gst_copy_picture(pic: &mut Picture, frame: &GstVideoFrame) -> VlcResult<()> {
    let num_planes = pic.planes.len();
    if num_planes > frame.planes.len() {
        return Err(VlcError::InvalidArg(format!(
            "picture expects {num_planes} plane(s), but GstVideoFrame only has {}",
            frame.planes.len()
        )));
    }

    // Validate all planes up front so an error never leaves `pic` partially written.
    let mut plans = Vec::with_capacity(num_planes);
    for (plane_idx, dst_plane) in pic.planes.iter().enumerate() {
        let src_plane = &frame.planes[plane_idx];
        let row_bytes = src_plane.row_byte_width().ok_or_else(|| {
            VlcError::InvalidArg(format!("plane {plane_idx}: row byte width overflow"))
        })?;
        let lines_to_copy = dst_plane.lines.min(src_plane.comp_height);

        if lines_to_copy > 0 && row_bytes > 0 {
            if lines_to_copy > 1
                && (row_bytes > src_plane.stride || row_bytes > dst_plane.pitch)
            {
                return Err(VlcError::InvalidArg(format!(
                    "plane {plane_idx}: row byte width ({row_bytes}) exceeds stride (src={}, dst={})",
                    src_plane.stride, dst_plane.pitch
                )));
            }

            let last_src_end = (lines_to_copy - 1)
                .checked_mul(src_plane.stride)
                .and_then(|off| off.checked_add(row_bytes))
                .ok_or_else(|| {
                    VlcError::InvalidArg(format!("plane {plane_idx}: source offset overflow"))
                })?;
            if last_src_end > src_plane.data.len() {
                return Err(VlcError::InvalidArg(format!(
                    "plane {plane_idx}: source buffer too small (need {last_src_end} bytes, have {})",
                    src_plane.data.len()
                )));
            }

            let last_dst_end = (lines_to_copy - 1)
                .checked_mul(dst_plane.pitch)
                .and_then(|off| off.checked_add(row_bytes))
                .ok_or_else(|| {
                    VlcError::InvalidArg(format!("plane {plane_idx}: destination offset overflow"))
                })?;
            if last_dst_end > dst_plane.pixels.len() {
                return Err(VlcError::InvalidArg(format!(
                    "plane {plane_idx}: destination buffer too small (need {last_dst_end} bytes, have {})",
                    dst_plane.pixels.len()
                )));
            }
        }

        plans.push(PlaneCopyPlan {
            row_bytes,
            lines_to_copy,
            src_stride: src_plane.stride,
            dst_stride: dst_plane.pitch,
        });
    }

    for (plane_idx, plan) in plans.into_iter().enumerate() {
        if plan.lines_to_copy == 0 || plan.row_bytes == 0 {
            continue;
        }
        let src_data = &frame.planes[plane_idx].data;
        let dst_pixels = &mut pic.planes[plane_idx].pixels;
        for line in 0..plan.lines_to_copy {
            let src_off = line * plan.src_stride;
            let dst_off = line * plan.dst_stride;
            dst_pixels[dst_off..dst_off + plan.row_bytes]
                .copy_from_slice(&src_data[src_off..src_off + plan.row_bytes]);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_i420_with_different_strides() {
        // 4x2 I420: Y (4x2), U (2x1), V (2x1) with asymmetric src strides and dst pitches.
        let y_src = vec![
            10, 11, 12, 13, 0xAA, 0xAA, 0xAA, 0xAA, // line 0 (stride 8)
            20, 21, 22, 23, 0xBB, 0xBB, 0xBB, 0xBB, // line 1
        ];
        let u_src = vec![30, 31, 0xCC, 0xCC];
        let v_src = vec![40, 41, 0xDD, 0xDD];

        let frame = GstVideoFrame::new(vec![
            GstVideoPlane::new(y_src, 8, 4, 2, 1),
            GstVideoPlane::new(u_src, 4, 2, 1, 1),
            GstVideoPlane::new(v_src, 4, 2, 1, 1),
        ])
        .unwrap();

        let mut pic = Picture::new(vec![
            Plane::new(2, 6, 1).unwrap(),
            Plane::new(1, 3, 1).unwrap(),
            Plane::new(1, 3, 1).unwrap(),
        ])
        .unwrap();
        pic.planes[0].pixels.fill(0xFE);

        gst_copy_picture(&mut pic, &frame).unwrap();

        assert_eq!(
            pic.planes[0].pixels,
            vec![
                10, 11, 12, 13, 0xFE, 0xFE, // line 0 + untouched dst padding
                20, 21, 22, 23, 0xFE, 0xFE, // line 1 + untouched dst padding
            ]
        );
        assert_eq!(pic.planes[1].pixels, vec![30, 31, 0]);
        assert_eq!(pic.planes[2].pixels, vec![40, 41, 0]);
    }

    #[test]
    fn copy_nv12_uses_comp_width_times_pstride() {
        // 4x2 NV12: plane 0 is 4x2 (pstride 1), plane 1 is interleaved UV (comp_width=2, pstride=2 -> 4 bytes/row).
        let y_src = vec![1, 2, 3, 4, 5, 6, 7, 8];
        let uv_src = vec![100, 101, 102, 103, 0xEE, 0xEE];

        let frame = GstVideoFrame::new(vec![
            GstVideoPlane::new(y_src, 4, 4, 2, 1),
            GstVideoPlane::new(uv_src, 6, 2, 1, 2),
        ])
        .unwrap();

        let mut pic = Picture::new(vec![
            Plane::new(2, 4, 1).unwrap(),
            Plane::new(1, 4, 2).unwrap(),
        ])
        .unwrap();

        gst_copy_picture(&mut pic, &frame).unwrap();

        assert_eq!(pic.planes[0].pixels, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(pic.planes[1].pixels, vec![100, 101, 102, 103]);
    }

    #[test]
    fn copy_clamps_lines_to_min_of_pic_and_frame() {
        let frame = GstVideoFrame::new(vec![GstVideoPlane::new(
            vec![1, 2, 3, 4, 5, 6],
            2,
            2,
            3,
            1,
        )])
        .unwrap();

        // Destination has fewer lines (2) than source (3).
        let mut pic = Picture::new(vec![Plane::new(2, 2, 1).unwrap()]).unwrap();
        gst_copy_picture(&mut pic, &frame).unwrap();
        assert_eq!(pic.planes[0].pixels, vec![1, 2, 3, 4]);

        // Source has fewer lines (1) than destination (3); trailing dst lines stay untouched.
        let short_frame =
            GstVideoFrame::new(vec![GstVideoPlane::new(vec![9, 8], 2, 2, 1, 1)]).unwrap();
        let mut tall_pic = Picture::new(vec![Plane::new(3, 2, 1).unwrap()]).unwrap();
        tall_pic.planes[0].pixels.fill(0x55);
        gst_copy_picture(&mut tall_pic, &short_frame).unwrap();
        assert_eq!(tall_pic.planes[0].pixels, vec![9, 8, 0x55, 0x55, 0x55, 0x55]);
    }

    #[test]
    fn copy_errors_do_not_partially_mutate_picture() {
        let frame = GstVideoFrame::new(vec![
            GstVideoPlane::new(vec![1, 2, 3, 4], 2, 2, 2, 1),
            GstVideoPlane::new(vec![9], 2, 2, 2, 1), // truncated plane 1
        ])
        .unwrap();

        let mut pic = Picture::new(vec![
            Plane::new(2, 2, 1).unwrap(),
            Plane::new(2, 2, 1).unwrap(),
        ])
        .unwrap();
        pic.planes[0].pixels.fill(0x77);

        let err = gst_copy_picture(&mut pic, &frame).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        // Plane 0 must remain untouched because validation runs before copying.
        assert_eq!(pic.planes[0].pixels, vec![0x77, 0x77, 0x77, 0x77]);
    }
}
