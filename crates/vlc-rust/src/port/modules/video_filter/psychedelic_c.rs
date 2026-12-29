//! Pure-Rust port of `videolan/vlc` `modules/video_filter/psychedelic.c`.
//!
//! Original C module:
//! - File: `modules/video_filter/psychedelic.c`
//! - Copyright (C) 2000-2006 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>,
//!            Antoine Cellerier <dionoea -at- videolan -dot- org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the VLC "Psychedelic" video filter:
//! - Replaces U/V chrominance with a cycling rainbow gradient across scanlines
//!   that advances 16 steps per frame around the `(U, V)` perimeter `[0, 255]^2`.
//! - Preserves input Y luminance and overlays a bouncing, pulsing, horizontally/
//!   vertically flipped miniature copy of the input frame.

use crate::prelude::*;

/// Module metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_NAME: &str = "psychedelic";
pub const MODULE_SHORTNAME: &str = "Psychedelic";
pub const MODULE_DESCRIPTION: &str = "Psychedelic video filter";
pub const MODULE_SUBCATEGORY: &str = "video_vfilter";
pub const MODULE_SHORTCUT: &str = "psychedelic";

/// Plane indices matching VLC's `Y_PLANE`, `U_PLANE`, `V_PLANE`.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;

/// Initial and boundary constants from `Create()` and `Filter()`.
const INITIAL_X: i32 = 10;
const INITIAL_Y: i32 = 10;
const INITIAL_SCALE: i32 = 1;
const MIN_SCALE: i32 = 1;
const MAX_SCALE: i32 = 50;
const SCALE_DIVISOR: i32 = 150;
const FRAME_CHROMA_STEPS: usize = 16;

/// Minimal chroma descriptor matching `vlc_chroma_description_t` fields used by `Create`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: u8,
    pub pixel_size: u8,
    pub sub_w: u8,
    pub sub_h: u8,
}

/// Looks up basic planar geometry for common VLC fourcc chromas.
///
/// `Create()` requires `plane_count == 3 && pixel_size == 1`.
pub fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    match &fourcc.to_bytes() {
        b"I420" | b"IYUV" | b"YV12" | b"J420" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            sub_w: 2,
            sub_h: 2,
        }),
        b"I422" | b"J422" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            sub_w: 2,
            sub_h: 1,
        }),
        b"I444" | b"J444" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            sub_w: 1,
            sub_h: 1,
        }),
        b"I411" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            sub_w: 4,
            sub_h: 1,
        }),
        b"I410" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            sub_w: 4,
            sub_h: 4,
        }),
        b"NV12" | b"NV21" => Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            sub_w: 2,
            sub_h: 2,
        }),
        b"YUY2" | b"UYVY" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            sub_w: 2,
            sub_h: 1,
        }),
        b"RGBA" | b"BGRA" | b"ARGB" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
            sub_w: 1,
            sub_h: 1,
        }),
        b"I0AL" | b"I2AL" | b"I4AL" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 2,
            sub_w: 2,
            sub_h: 2,
        }),
        _ => None,
    }
}

/// Video format subset matching `video_format_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
        }
    }
}

/// Single image plane matching VLC's `plane_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
            visible_lines: visible_lines.min(lines),
            visible_pitch: visible_pitch.min(pitch),
        }
    }
}

/// Multi-plane picture buffer matching `picture_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Allocates a 3-plane YUV picture for the given `VideoFormat`.
    pub fn new(format: VideoFormat) -> VlcResult<Self> {
        let desc = vlc_fourcc_get_chroma_description(format.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("Unknown chroma ({})", format.chroma))
        })?;
        if desc.plane_count != 3 || desc.pixel_size != 1 {
            return Err(VlcError::Unsupported(format!(
                "Unsupported chroma ({})",
                format.chroma
            )));
        }
        let w = format.width as usize;
        let h = format.height as usize;
        let vw = (format.visible_width as usize).min(w);
        let vh = (format.visible_height as usize).min(h);

        let sub_w = desc.sub_w.max(1) as usize;
        let sub_h = desc.sub_h.max(1) as usize;
        let cw = w.div_ceil(sub_w);
        let ch = h.div_ceil(sub_h);
        let cvw = vw.div_ceil(sub_w);
        let cvh = vh.div_ceil(sub_h);

        Ok(Self {
            format,
            planes: vec![
                Plane::new(h, w, vh, vw),
                Plane::new(ch, cw, cvh, cvw),
                Plane::new(ch, cw, cvh, cvw),
            ],
        })
    }
}

/// Internal filter state mirroring `filter_sys_t` in `psychedelic.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PsychedelicFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub x: u32,
    pub y: u32,
    pub scale: u32,
    pub xinc: i32,
    pub yinc: i32,
    pub scaleinc: i32,
    pub u: u8,
    pub v: u8,
    pub last_scale_failed: bool,
}

impl PsychedelicFilter {
    /// Allocates and initializes a `PsychedelicFilter` (mirrors `Create()`).
    pub fn create(fmt_in: VideoFormat, fmt_out: VideoFormat) -> VlcResult<Self> {
        let desc = vlc_fourcc_get_chroma_description(fmt_in.chroma).ok_or_else(|| {
            VlcError::Generic(format!("Unsupported chroma ({})", fmt_in.chroma))
        })?;
        if desc.plane_count != 3 || desc.pixel_size != 1 {
            return Err(VlcError::Generic(format!(
                "Unsupported chroma ({})",
                fmt_in.chroma
            )));
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            x: INITIAL_X as u32,
            y: INITIAL_Y as u32,
            scale: INITIAL_SCALE as u32,
            xinc: 1,
            yinc: 1,
            scaleinc: 1,
            u: 0,
            v: 0,
            last_scale_failed: false,
        })
    }

    /// Processes a single frame (`Filter()`), returning a newly rendered `Picture`.
    pub fn filter(&mut self, pic: &Picture) -> VlcResult<Picture> {
        let mut outpic = Picture::new(self.fmt_out.clone())?;
        self.filter_into(pic, &mut outpic)?;
        Ok(outpic)
    }

    /// Processes `pic` into a caller-supplied `outpic` (mirrors `Filter(p_filter, p_pic, p_outpic)`).
    pub fn filter_into(&mut self, pic: &Picture, outpic: &mut Picture) -> VlcResult<()> {
        if pic.planes.len() < 3 || outpic.planes.len() < 3 {
            return Err(VlcError::InvalidArg(
                "psychedelic filter requires 3-plane YUV pictures".into(),
            ));
        }

        // Chrominance: fill U and V scanlines with perimeter-walking values.
        let mut u = self.u;
        let mut v = self.v;
        let u_lines = outpic.planes[U_PLANE].lines;
        let v_lines = outpic.planes[V_PLANE].lines;
        let u_pitch = outpic.planes[U_PLANE].pitch;
        let v_pitch = outpic.planes[V_PLANE].pitch;

        for row in 0..u_lines {
            let u_start = row * u_pitch;
            if let Some(slice) = outpic.planes[U_PLANE].pixels.get_mut(u_start..u_start + u_pitch) {
                slice.fill(u);
            }
            if row < v_lines {
                let v_start = row * v_pitch;
                if let Some(slice) =
                    outpic.planes[V_PLANE].pixels.get_mut(v_start..v_start + v_pitch)
                {
                    slice.fill(v);
                }
            }
            step_chroma_cycle(&mut u, &mut v);
        }

        // Luminance: plane_CopyPixels(&p_outpic->p[Y_PLANE], &p_pic->p[Y_PLANE]).
        plane_copy_pixels(&mut outpic.planes[Y_PLANE], &pic.planes[Y_PLANE]);

        // Image visualization: scale input frame to (out_w * scale / 150, out_h * scale / 150).
        let scaled_w = self.fmt_out.width.saturating_mul(self.scale) / SCALE_DIVISOR as u32;
        let scaled_h = self.fmt_out.height.saturating_mul(self.scale) / SCALE_DIVISOR as u32;

        if let Some(converted) = image_convert_scaled(pic, scaled_w, scaled_h) {
            self.last_scale_failed = false;
            self.overlay_plane(outpic, &converted, Y_PLANE, 2);
            self.overlay_plane(outpic, &converted, U_PLANE, 1);
            self.overlay_plane(outpic, &converted, V_PLANE, 1);
        } else {
            self.last_scale_failed = true;
        }

        self.advance_state();
        Ok(())
    }

    /// Overlays one converted plane onto `outpic` at `(self.x * b, self.y * b)` with
    /// optional horizontal/vertical flip matching the C `copyimage(plane, b)` macro.
    fn overlay_plane(&self, outpic: &mut Picture, converted: &Picture, plane: usize, b: usize) {
        let src = &converted.planes[plane];
        let dst = &mut outpic.planes[plane];

        let src_h = src.visible_lines;
        let src_w = src.visible_pitch;
        let base_x = (self.x as usize).saturating_mul(b);
        let base_y = (self.y as usize).saturating_mul(b);

        for y in 0..src_h {
            let ny = if self.yinc == 1 { y } else { src_h - y - 1 };
            let dst_y = base_y + ny;
            if dst_y >= dst.lines {
                continue;
            }
            for x in 0..src_w {
                let nx = if self.xinc == 1 { x } else { src_w - x - 1 };
                let dst_x = base_x + nx;
                if dst_x >= dst.pitch {
                    continue;
                }
                let src_idx = y * src.pitch + x;
                let dst_idx = dst_y * dst.pitch + dst_x;
                if let (Some(&px), Some(out_px)) =
                    (src.pixels.get(src_idx), dst.pixels.get_mut(dst_idx))
                {
                    *out_px = px;
                }
            }
        }
    }

    /// Advances `(x, y)`, `scale`, bounce directions, and `(u, v)` phase by one frame.
    fn advance_state(&mut self) {
        let mut x = (self.x as i64) + (self.xinc as i64);
        let mut y = (self.y as i64) + (self.yinc as i64);
        if x < 0 {
            x = 0;
        }
        if y < 0 {
            y = 0;
        }

        let mut scale = (self.scale as i32) + self.scaleinc;
        if scale >= MAX_SCALE {
            self.scaleinc = -1;
        }
        if scale <= MIN_SCALE {
            self.scaleinc = 1;
        }
        if scale < 0 {
            scale = 0;
        }

        let out_w = self.fmt_out.width as i64;
        let out_h = self.fmt_out.height as i64;
        let w = (out_w * (scale as i64)) / (SCALE_DIVISOR as i64);
        let h = (out_h * (scale as i64)) / (SCALE_DIVISOR as i64);

        if x * 2 + w >= out_w {
            self.xinc = -1;
        }
        if x <= 0 {
            self.xinc = 1;
        }

        if x * 2 + w >= out_w {
            x = ((out_w - w) / 2).max(0);
        }
        if y * 2 + h >= out_h {
            y = ((out_h - h) / 2).max(0);
        }

        if y * 2 + h >= out_h {
            self.yinc = -1;
        }
        if y <= 0 {
            self.yinc = 1;
        }

        self.x = x as u32;
        self.y = y as u32;
        self.scale = scale as u32;

        for _ in 0..FRAME_CHROMA_STEPS {
            step_chroma_cycle(&mut self.u, &mut self.v);
        }
    }
}

/// Advances `(u, v)` one step clockwise/counterclockwise along the boundary of `[0, 255]^2`.
#[inline]
pub fn step_chroma_cycle(u: &mut u8, v: &mut u8) {
    if *v == 0 && *u != 0 {
        *u -= 1;
    } else if *u == 0xff {
        *v -= 1;
    } else if *v == 0xff {
        *u += 1;
    } else if *u == 0 {
        *v += 1;
    }
}

/// Copies visible pixels from `src` plane to `dst` plane (mirrors `plane_CopyPixels`).
pub fn plane_copy_pixels(dst: &mut Plane, src: &Plane) {
    let lines = dst.visible_lines.min(src.visible_lines);
    let pitch = dst.visible_pitch.min(src.visible_pitch);
    for y in 0..lines {
        let src_start = y * src.pitch;
        let dst_start = y * dst.pitch;
        if let (Some(s), Some(d)) = (
            src.pixels.get(src_start..src_start + pitch),
            dst.pixels.get_mut(dst_start..dst_start + pitch),
        ) {
            d.copy_from_slice(s);
        }
    }
}

/// Nearest-neighbor planar scaler mirroring `image_Convert` for the scaled overlay.
fn image_convert_scaled(src: &Picture, target_w: u32, target_h: u32) -> Option<Picture> {
    if target_w == 0 || target_h == 0 {
        return None;
    }
    let mut fmt = src.format.clone();
    fmt.width = target_w;
    fmt.height = target_h;
    fmt.visible_width = target_w;
    fmt.visible_height = target_h;

    let mut dst = Picture::new(fmt).ok()?;
    for (s_plane, d_plane) in src.planes.iter().zip(dst.planes.iter_mut()) {
        let sw = s_plane.visible_pitch;
        let sh = s_plane.visible_lines;
        let dw = d_plane.visible_pitch;
        let dh = d_plane.visible_lines;
        if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
            return None;
        }
        for dy in 0..dh {
            let sy = (dy * sh) / dh;
            for dx in 0..dw {
                let sx = (dx * sw) / dw;
                let s_idx = sy * s_plane.pitch + sx;
                let d_idx = dy * d_plane.pitch + dx;
                if let (Some(&px), Some(out)) =
                    (s_plane.pixels.get(s_idx), d_plane.pixels.get_mut(d_idx))
                {
                    *out = px;
                }
            }
        }
    }
    Some(dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i420_fourcc() -> VlcFourcc {
        VlcFourcc::from_bytes(*b"I420")
    }

    #[test]
    fn create_validates_three_plane_single_byte_chroma() {
        let fmt = VideoFormat::new(i420_fourcc(), 320, 240);
        let filter = PsychedelicFilter::create(fmt.clone(), fmt).expect("I420 should succeed");
        assert_eq!(filter.x, 10);
        assert_eq!(filter.y, 10);
        assert_eq!(filter.scale, 1);
        assert_eq!(filter.xinc, 1);
        assert_eq!(filter.yinc, 1);
        assert_eq!(filter.scaleinc, 1);
        assert_eq!((filter.u, filter.v), (0, 0));

        let rgba = VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 320, 240);
        assert!(PsychedelicFilter::create(rgba.clone(), rgba).is_err());

        let nv12 = VideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 320, 240);
        assert!(PsychedelicFilter::create(nv12.clone(), nv12).is_err());
    }

    #[test]
    fn chroma_cycle_traces_full_perimeter_of_u8_square() {
        let mut u = 0u8;
        let mut v = 0u8;
        // Total perimeter points on [0, 255]^2 is 4 * 255 = 1020 steps.
        for _ in 0..255 {
            step_chroma_cycle(&mut u, &mut v);
        }
        assert_eq!((u, v), (0, 255));

        for _ in 0..255 {
            step_chroma_cycle(&mut u, &mut v);
        }
        assert_eq!((u, v), (255, 255));

        for _ in 0..255 {
            step_chroma_cycle(&mut u, &mut v);
        }
        assert_eq!((u, v), (255, 0));

        for _ in 0..255 {
            step_chroma_cycle(&mut u, &mut v);
        }
        assert_eq!((u, v), (0, 0));
    }

    #[test]
    fn filter_preserves_luma_gradients_chroma_and_bounces_scale() {
        let fmt = VideoFormat::new(i420_fourcc(), 300, 180);
        let mut filter = PsychedelicFilter::create(fmt.clone(), fmt.clone()).unwrap();

        let mut pic = Picture::new(fmt).unwrap();
        // Fill input Y plane with distinct pattern.
        for (i, px) in pic.planes[Y_PLANE].pixels.iter_mut().enumerate() {
            *px = (i % 251) as u8;
        }

        let out = filter.filter(&pic).unwrap();
        assert!(!filter.last_scale_failed);
        // Scale 1 at 300x180 -> 2x1 overlay at x=10*2=20, y=10*2=20; surrounding Y matches input.
        assert_eq!(out.planes[Y_PLANE].pixels[0], pic.planes[Y_PLANE].pixels[0]);
        // First U/V scanline starts at (0, 0); second scanline stepped to (0, 1).
        assert_eq!(out.planes[U_PLANE].pixels[0], 0);
        assert_eq!(out.planes[V_PLANE].pixels[0], 0);
        assert_eq!(out.planes[V_PLANE].pixels[out.planes[V_PLANE].pitch], 1);
        // After 1 frame, state advanced by 16 chroma steps and x, y, scale incremented.
        assert_eq!((filter.u, filter.v), (0, 16));
        assert_eq!(filter.x, 11);
        assert_eq!(filter.y, 11);
        assert_eq!(filter.scale, 2);

        // Run until scale reaches MAX_SCALE (50) and reverses direction.
        for _ in 0..48 {
            let _ = filter.filter(&pic).unwrap();
        }
        assert_eq!(filter.scale, 50);
        assert_eq!(filter.scaleinc, -1);
    }

    #[test]
    fn tiny_frame_handles_zero_scaled_size_without_panicking() {
        let fmt = VideoFormat::new(i420_fourcc(), 16, 16);
        let mut filter = PsychedelicFilter::create(fmt.clone(), fmt.clone()).unwrap();
        let pic = Picture::new(fmt).unwrap();

        // At scale=1, 16 * 1 / 150 == 0, so scaling returns None and sets last_scale_failed.
        let out = filter.filter(&pic).unwrap();
        assert!(filter.last_scale_failed);
        assert_eq!(out.planes[U_PLANE].lines, 8);
        assert_eq!((filter.u, filter.v), (0, 16));
    }
}
