//! Pure-Rust port of `videolan/vlc` `modules/video_filter/freeze.c` (Freezing interactive video filter).
//!
//! Upstream provenance:
//! - File: `modules/video_filter/freeze.c`
//! - Copyright (C) 2013 Vianney Boyer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later as distributed in VLC.
//!
//! This filter interactively freezes regions of a planar YUV video frame clicked or
//! dragged with the left mouse button. Each pixel in the luma coordinate grid receives
//! a countdown timer (100 frames on initial click, 50 frames while dragging) with a
//! soft circular falloff outside a minimum radius of `width / 15`. Frozen pixel values
//! across all planes are cached on activation and overlaid onto subsequent frames until
//! their per-pixel countdown expires.

#![allow(dead_code)]

use crate::prelude::*;

/// Configuration prefix from upstream `freeze.c` (`#define CFG_PREFIX "freeze-"`).
pub const CFG_PREFIX: &str = "freeze-";

/// Module description from upstream `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Freezing interactive video filter";

/// Module shortname from upstream `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "Freeze";

/// Luma plane index (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// First chroma plane index (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// Second chroma plane index (`V_PLANE`).
pub const V_PLANE: usize = 2;
/// Alpha plane index (`A_PLANE`).
pub const A_PLANE: usize = 3;

/// Left mouse button index (`MOUSE_BUTTON_LEFT`).
pub const MOUSE_BUTTON_LEFT: u8 = 0;
/// Middle/center mouse button index (`MOUSE_BUTTON_CENTER`).
pub const MOUSE_BUTTON_CENTER: u8 = 1;
/// Right mouse button index (`MOUSE_BUTTON_RIGHT`).
pub const MOUSE_BUTTON_RIGHT: u8 = 2;

/// Initial countdown duration (in frames) when the left mouse button is newly pressed.
pub const FREEZE_PRESS_TIMEOUT: i16 = 100;
/// Countdown duration (in frames) while the left mouse button remains held/dragged.
pub const FREEZE_HOLD_TIMEOUT: i16 = 50;
/// Divisor applied to luma width to compute the minimum freeze brush radius (`width / 15`).
pub const FREEZE_RADIUS_DIVISOR: usize = 15;

/// Euclidean-style non-negative modulo matching upstream `MOD(a, b)`.
pub const fn vlc_mod(a: i32, b: i32) -> i32 {
    if b == 0 {
        0
    } else {
        ((a % b) + b) % b
    }
}

/// Mouse state (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub x: i32,
    pub y: i32,
    pub pressed: u32,
}

impl VlcMouse {
    /// Creates a new mouse state at `(x, y)` with the given button bitmask.
    pub const fn new(x: i32, y: i32, pressed: u32) -> Self {
        Self { x, y, pressed }
    }

    /// Returns a bitmask for a given button index.
    pub const fn button_mask(button: u8) -> u32 {
        if button < 32 { 1u32 << button } else { 0 }
    }

    /// Checks whether `button` is currently pressed (`vlc_mouse_IsPressed`).
    pub const fn is_pressed(&self, button: u8) -> bool {
        (self.pressed & Self::button_mask(button)) != 0
    }

    /// Checks whether the left mouse button is pressed (`vlc_mouse_IsLeftPressed`).
    pub const fn is_left_pressed(&self) -> bool {
        self.is_pressed(MOUSE_BUTTON_LEFT)
    }

    /// Checks whether `button` transitioned from unpressed in `old` to pressed in `new`
    /// (`vlc_mouse_HasPressed`).
    pub const fn has_pressed(old: &Self, new: &Self, button: u8) -> bool {
        let mask = Self::button_mask(button);
        ((!old.pressed & new.pressed) & mask) != 0
    }
}

/// Chroma layout descriptor (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: u8,
    pub pixel_size: u8,
    pub pixel_bits: u8,
    pub is_yuv: bool,
    pub subsampling: [(u32, u32); 4],
}

/// Returns whether a FourCC corresponds to a YUV pixel format (`vlc_fourcc_IsYUV`).
pub fn vlc_fourcc_is_yuv(fourcc: VlcFourcc) -> bool {
    vlc_fourcc_get_chroma_description(fourcc)
        .map(|d| d.is_yuv)
        .unwrap_or(false)
}

/// Looks up chroma description metadata (`vlc_fourcc_GetChromaDescription`).
pub fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    let b = fourcc.to_bytes();
    match &b {
        b"I420" | b"IYUV" | b"YV12" | b"J420" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            subsampling: [(1, 1), (2, 2), (2, 2), (1, 1)],
        }),
        b"I422" | b"J422" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            subsampling: [(1, 1), (2, 1), (2, 1), (1, 1)],
        }),
        b"I444" | b"J444" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            subsampling: [(1, 1), (1, 1), (1, 1), (1, 1)],
        }),
        b"I440" | b"J440" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            subsampling: [(1, 1), (1, 2), (1, 2), (1, 1)],
        }),
        b"I411" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            subsampling: [(1, 1), (4, 1), (4, 1), (1, 1)],
        }),
        b"I410" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            subsampling: [(1, 1), (4, 4), (4, 4), (1, 1)],
        }),
        b"YUVA" => Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            subsampling: [(1, 1), (1, 1), (1, 1), (1, 1)],
        }),
        // Semi-planar 8-bit YUV (2 planes: rejected by freeze.c since plane_count < 3)
        b"NV12" | b"NV21" | b"NV16" | b"NV61" | b"NV24" | b"NV42" => Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            subsampling: [(1, 1), (2, 2), (1, 1), (1, 1)],
        }),
        // Packed 8-bit YUV (1 plane: rejected by freeze.c since plane_count < 3)
        b"YUY2" | b"UYVY" | b"YVYU" | b"VYUY" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            pixel_bits: 16,
            is_yuv: true,
            subsampling: [(1, 1), (1, 1), (1, 1), (1, 1)],
        }),
        // High bit-depth planar YUV (pixel_size > 1: rejected by freeze.c)
        b"I0AL" | b"I0AB" | b"I2AL" | b"I2AB" | b"I4AL" | b"I4AB" | b"I0FL" | b"I0FB" => {
            Some(ChromaDescription {
                plane_count: 3,
                pixel_size: 2,
                pixel_bits: 10,
                is_yuv: true,
                subsampling: [(1, 1), (2, 2), (2, 2), (1, 1)],
            })
        }
        // Planar or packed RGB (non-YUV: rejected by freeze.c)
        b"RV24" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
            pixel_bits: 24,
            is_yuv: false,
            subsampling: [(1, 1), (1, 1), (1, 1), (1, 1)],
        }),
        b"RV32" | b"RGBA" | b"BGRA" | b"ARGB" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
            pixel_bits: 32,
            is_yuv: false,
            subsampling: [(1, 1), (1, 1), (1, 1), (1, 1)],
        }),
        b"GREY" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            subsampling: [(1, 1), (1, 1), (1, 1), (1, 1)],
        }),
        _ => None,
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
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

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
        }
    }
}

impl VideoFormat {
    /// Creates a video format with matching coded and visible dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(30, 1),
        }
    }

    /// Checks format compatibility (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.chroma != other.chroma {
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
        let lhs_sar = self.sar.num as u64 * other.sar.den as u64;
        let rhs_sar = other.sar.num as u64 * self.sar.den as u64;
        lhs_sar == rhs_sar
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Constructs a video elementary stream format.
    pub fn new_video(video: VideoFormat) -> Self {
        Self {
            cat: EsCategory::Video,
            codec: video.chroma,
            video,
        }
    }

    /// Checks elementary stream similarity (`es_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.cat != other.cat || self.codec != other.codec {
            return false;
        }
        match self.cat {
            EsCategory::Video => self.video.is_similar(&other.video),
            _ => true,
        }
    }
}

/// A single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zeroed plane with the given visible geometry and stride.
    pub fn new(visible_width: usize, visible_lines: usize, pixel_pitch: usize) -> Self {
        let visible_pitch = visible_width * pixel_pitch;
        let pitch = visible_pitch;
        let lines = visible_lines;
        Self {
            pixels: vec![0u8; lines * pitch],
            lines,
            pitch,
            pixel_pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// A decoded video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub pts: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub nb_fields: u32,
}

impl Picture {
    /// Allocates a picture buffer matching the supplied `VideoFormat`.
    pub fn from_format(format: VideoFormat) -> VlcResult<Self> {
        let desc = vlc_fourcc_get_chroma_description(format.chroma)
            .ok_or_else(|| VlcError::Unsupported(format!("unsupported chroma {}", format.chroma)))?;
        let mut planes = Vec::with_capacity(desc.plane_count as usize);
        for p in 0..desc.plane_count as usize {
            let (sx, sy) = desc.subsampling[p];
            let pw = (format.visible_width as usize).div_ceil(sx.max(1) as usize);
            let ph = (format.visible_height as usize).div_ceil(sy.max(1) as usize);
            planes.push(Plane::new(pw, ph, desc.pixel_size as usize));
        }
        Ok(Self {
            format,
            planes,
            pts: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: true,
            b_top_field_first: false,
            nb_fields: 2,
        })
    }

    /// Copies visible pixel bytes from `src` into `self` (`picture_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src: &Self) -> VlcResult<()> {
        if self.planes.len() != src.planes.len() {
            return Err(VlcError::InvalidArg(
                "plane count mismatch in picture_CopyPixels".into(),
            ));
        }
        for (dst_p, src_p) in self.planes.iter_mut().zip(src.planes.iter()) {
            let copy_lines = dst_p.visible_lines.min(src_p.visible_lines);
            let copy_bytes = dst_p.visible_pitch.min(src_p.visible_pitch);
            for r in 0..copy_lines {
                let src_off = r * src_p.pitch;
                let dst_off = r * dst_p.pitch;
                if src_off + copy_bytes > src_p.pixels.len()
                    || dst_off + copy_bytes > dst_p.pixels.len()
                {
                    return Err(VlcError::InvalidArg(
                        "plane buffer smaller than visible region".into(),
                    ));
                }
                dst_p.pixels[dst_off..dst_off + copy_bytes]
                    .copy_from_slice(&src_p.pixels[src_off..src_off + copy_bytes]);
            }
        }
        Ok(())
    }

    /// Copies picture timing and field properties (`picture_CopyProperties` / `CopyInfoAndRelease`).
    pub fn copy_info_from(&mut self, src: &Self) {
        self.pts = src.pts;
        self.b_force = src.b_force;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.nb_fields = src.nb_fields;
    }
}

/// Outcome of `FreezeFilter::mouse` matching upstream `freeze_mouse` return behavior.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MouseOutcome {
    /// Mouse coordinates were outside the active video area (`VLC_EGENERIC`).
    OutOfBounds,
    /// Filter had not yet processed its first frame (`VLC_SUCCESS`).
    Uninitialized,
    /// Mouse event processed against the luma freeze grid (`VLC_EGENERIC`).
    Processed,
}

/// State of the VLC freezing interactive video filter (`filter_sys_t` + `filter_t` formats).
#[derive(Debug, Clone)]
pub struct FreezeFilter {
    fmt_in: EsFormat,
    fmt_out: EsFormat,
    b_init: bool,
    planes: usize,
    height: Vec<usize>,
    width: Vec<usize>,
    visible_pitch: Vec<usize>,
    /// Cached frozen pixel values per plane (`pi_freezed_picture[p][r * width[p] + c]`).
    freezed_picture: Vec<Vec<u8>>,
    /// Per-luma-pixel remaining freeze frame count (`pi_freezing_countdown[r * width[Y_PLANE] + c]`).
    freezing_countdown: Vec<i16>,
    /// Per-luma-pixel cache-capture request flag (`pb_update_cache[r * width[Y_PLANE] + c]`).
    update_cache: Vec<bool>,
}

impl FreezeFilter {
    /// Opens and validates the freeze video filter (`Open`).
    pub fn open(fmt_in: EsFormat, fmt_out: EsFormat) -> VlcResult<Self> {
        if fmt_in.cat != EsCategory::Video || !fmt_in.is_similar(&fmt_out) {
            return Err(VlcError::Generic(
                "Input and output format does not match".into(),
            ));
        }

        let fourcc = fmt_in.video.chroma;
        let chroma = vlc_fourcc_get_chroma_description(fourcc).ok_or_else(|| {
            VlcError::Unsupported(format!("Unsupported chroma ({fourcc})"))
        })?;

        if chroma.pixel_size == 0
            || chroma.plane_count < 3
            || chroma.pixel_size > 1
            || !chroma.is_yuv
        {
            return Err(VlcError::Generic(format!(
                "Unsupported chroma ({fourcc})"
            )));
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            b_init: false,
            planes: 0,
            height: Vec::new(),
            width: Vec::new(),
            visible_pitch: Vec::new(),
            freezed_picture: Vec::new(),
            freezing_countdown: Vec::new(),
            update_cache: Vec::new(),
        })
    }

    /// Closes the filter and releases all internal buffers (`Close` / `freeze_free_allocated_data`).
    pub fn close(&mut self) {
        self.free_allocated_data();
        self.b_init = false;
    }

    /// Returns whether internal frame buffers have been allocated on the first frame.
    pub fn is_initialized(&self) -> bool {
        self.b_init
    }

    /// Returns the number of tracked planes (0 until first frame is filtered).
    pub fn plane_count(&self) -> usize {
        self.planes
    }

    /// Returns the remaining freeze countdown for luma pixel `(x, y)`, if initialized and in bounds.
    pub fn countdown_at(&self, x: usize, y: usize) -> Option<i16> {
        if !self.b_init || self.planes == 0 {
            return None;
        }
        let w = *self.width.get(Y_PLANE)?;
        let h = *self.height.get(Y_PLANE)?;
        if x >= w || y >= h {
            return None;
        }
        self.freezing_countdown.get(y * w + x).copied()
    }

    /// Returns whether luma pixel `(x, y)` is marked to refresh its freeze cache on the next frame.
    pub fn update_cache_at(&self, x: usize, y: usize) -> Option<bool> {
        if !self.b_init || self.planes == 0 {
            return None;
        }
        let w = *self.width.get(Y_PLANE)?;
        let h = *self.height.get(Y_PLANE)?;
        if x >= w || y >= h {
            return None;
        }
        self.update_cache.get(y * w + x).copied()
    }

    /// Filters a single input picture (`Filter`).
    pub fn filter(&mut self, pic_in: &Picture) -> VlcResult<Picture> {
        let mut pic_out = Picture::from_format(self.fmt_out.video.clone())?;

        if !self.b_init {
            self.allocate_data(pic_in)?;
            self.b_init = true;
        }

        self.validate_picture(pic_in)?;
        self.validate_picture(&pic_out)?;

        // Preset output pic: raw copy src to dst.
        pic_out.copy_pixels_from(pic_in)?;

        let h_y = self.height[Y_PLANE];
        let w_y = self.width[Y_PLANE];

        // Cache original picture pixels selected with mouse pointer.
        for p in 0..self.planes {
            let h_p = self.height[p];
            let w_p = self.width[p];
            let in_plane = &pic_in.planes[p];
            let cache_plane = &mut self.freezed_picture[p];

            for r in 0..h_p {
                let yr = (r * h_y) / h_p;
                let row_in = r * in_plane.pitch;
                let row_cache = r * w_p;
                let row_y = yr * w_y;

                for c in 0..w_p {
                    let yc = (c * w_y) / w_p;
                    if self.update_cache[row_y + yc] {
                        cache_plane[row_cache + c] =
                            in_plane.pixels[row_in + c * in_plane.pixel_pitch];
                    }
                }
            }
        }

        // Countdown freezed pixel delay & reset update_cache flag.
        for idx in 0..(h_y * w_y) {
            if self.freezing_countdown[idx] > 0 {
                self.freezing_countdown[idx] -= 1;
            }
            self.update_cache[idx] = false;
        }

        // Apply filter: draw freezed pixels over current picture.
        for p in 0..self.planes {
            let h_p = self.height[p];
            let w_p = self.width[p];
            let out_plane = &mut pic_out.planes[p];
            let cache_plane = &self.freezed_picture[p];

            for r in 0..h_p {
                let yr = (r * h_y) / h_p;
                let row_out = r * out_plane.pitch;
                let row_cache = r * w_p;
                let row_y = yr * w_y;

                for c in 0..w_p {
                    let yc = (c * w_y) / w_p;
                    if self.freezing_countdown[row_y + yc] > 0 {
                        out_plane.pixels[row_out + c * out_plane.pixel_pitch] =
                            cache_plane[row_cache + c];
                    }
                }
            }
        }

        pic_out.copy_info_from(pic_in);
        Ok(pic_out)
    }

    /// Processes a mouse event to mark pixels to freeze (`freeze_mouse`).
    pub fn mouse(&mut self, new_mouse: &VlcMouse, old_mouse: &VlcMouse) -> MouseOutcome {
        let fmt_in = &self.fmt_in.video;
        if new_mouse.x < 0
            || (new_mouse.x as u32) >= fmt_in.width
            || new_mouse.y < 0
            || (new_mouse.y as u32) >= fmt_in.height
        {
            return MouseOutcome::OutOfBounds;
        }

        if !self.b_init {
            return MouseOutcome::Uninitialized;
        }

        let base_timeout: i16 =
            if VlcMouse::has_pressed(old_mouse, new_mouse, MOUSE_BUTTON_LEFT) {
                FREEZE_PRESS_TIMEOUT
            } else if new_mouse.is_left_pressed() {
                FREEZE_HOLD_TIMEOUT
            } else {
                0
            };

        if base_timeout > 0 {
            let w_y = self.width[Y_PLANE];
            let h_y = self.height[Y_PLANE];
            let min_radius = (w_y / FREEZE_RADIUS_DIVISOR) as i64;
            let min_sq_radius = min_radius * min_radius;
            let mx = new_mouse.x as i64;
            let my = new_mouse.y as i64;

            for r in 0..h_y {
                let dy = my - r as i64;
                let dy_sq = dy * dy;
                let row_y = r * w_y;

                for c in 0..w_y {
                    let dx = mx - c as i64;
                    let sq_dist = (dx * dx + dy_sq - min_sq_radius).max(0);
                    let timeout = (base_timeout as i64 - sq_dist).max(0) as i16;
                    let idx = row_y + c;

                    if self.freezing_countdown[idx] == 0 && timeout > 0 {
                        self.update_cache[idx] = true;
                    }
                    if self.freezing_countdown[idx] < timeout {
                        self.freezing_countdown[idx] = timeout;
                    }
                }
            }
        }

        MouseOutcome::Processed
    }

    fn allocate_data(&mut self, pic_in: &Picture) -> VlcResult<()> {
        self.free_allocated_data();

        if pic_in.planes.is_empty() {
            return Err(VlcError::InvalidArg("picture has zero planes".into()));
        }

        let planes = pic_in.planes.len();
        let mut height = Vec::with_capacity(planes);
        let mut width = Vec::with_capacity(planes);
        let mut visible_pitch = Vec::with_capacity(planes);

        for (idx, plane) in pic_in.planes.iter().enumerate() {
            if plane.pixel_pitch == 0 || plane.visible_lines == 0 || plane.visible_pitch == 0 {
                self.free_allocated_data();
                return Err(VlcError::InvalidArg(format!(
                    "invalid plane {idx} geometry"
                )));
            }
            let w = plane.visible_pitch / plane.pixel_pitch;
            if w == 0 {
                self.free_allocated_data();
                return Err(VlcError::InvalidArg(format!(
                    "plane {idx} has zero pixel width"
                )));
            }
            visible_pitch.push(plane.visible_pitch);
            height.push(plane.visible_lines);
            width.push(w);
        }

        let y_count = height[Y_PLANE]
            .checked_mul(width[Y_PLANE])
            .ok_or(VlcError::NoMem)?;

        let freezing_countdown = vec![0i16; y_count];
        let update_cache = vec![false; y_count];

        let mut freezed_picture = Vec::with_capacity(planes);
        for p in 0..planes {
            let p_count = height[p].checked_mul(width[p]).ok_or(VlcError::NoMem)?;
            freezed_picture.push(vec![0u8; p_count]);
        }

        self.planes = planes;
        self.height = height;
        self.width = width;
        self.visible_pitch = visible_pitch;
        self.freezed_picture = freezed_picture;
        self.freezing_countdown = freezing_countdown;
        self.update_cache = update_cache;

        Ok(())
    }

    fn free_allocated_data(&mut self) {
        self.freezing_countdown.clear();
        self.update_cache.clear();
        self.freezed_picture.clear();
        self.planes = 0;
        self.height.clear();
        self.width.clear();
        self.visible_pitch.clear();
    }

    fn validate_picture(&self, pic: &Picture) -> VlcResult<()> {
        if pic.planes.len() != self.planes {
            return Err(VlcError::InvalidArg(
                "picture plane count does not match initialized filter".into(),
            ));
        }
        for p in 0..self.planes {
            let plane = &pic.planes[p];
            if plane.pixel_pitch == 0
                || plane.visible_lines < self.height[p]
                || plane.visible_pitch < self.width[p] * plane.pixel_pitch
            {
                return Err(VlcError::InvalidArg(format!(
                    "picture plane {p} smaller than filter state"
                )));
            }
            let min_bytes = (self.height[p] - 1) * plane.pitch
                + (self.width[p] - 1) * plane.pixel_pitch
                + 1;
            if plane.pixels.len() < min_bytes {
                return Err(VlcError::InvalidArg(format!(
                    "picture plane {p} buffer too small"
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_i420_format(width: u32, height: u32) -> EsFormat {
        let fourcc = VlcFourcc::from_bytes(*b"I420");
        EsFormat::new_video(VideoFormat::new(fourcc, width, height))
    }

    fn make_solid_i420_picture(width: u32, height: u32, y: u8, u: u8, v: u8, pts: VlcTick) -> Picture {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), width, height);
        let mut pic = Picture::from_format(fmt).expect("valid I420 picture");
        pic.planes[Y_PLANE].pixels.fill(y);
        pic.planes[U_PLANE].pixels.fill(u);
        pic.planes[V_PLANE].pixels.fill(v);
        pic.pts = pts;
        pic
    }

    #[test]
    fn open_rejects_mismatched_and_unsupported_formats() {
        let fmt_a = make_i420_format(64, 64);
        let fmt_b = make_i420_format(32, 64);
        assert!(FreezeFilter::open(fmt_a.clone(), fmt_b).is_err());

        let rgb_fmt = EsFormat::new_video(VideoFormat::new(
            VlcFourcc::from_bytes(*b"RV24"),
            64,
            64,
        ));
        assert!(FreezeFilter::open(rgb_fmt.clone(), rgb_fmt).is_err());

        let yuv10_fmt = EsFormat::new_video(VideoFormat::new(
            VlcFourcc::from_bytes(*b"I0AL"),
            64,
            64,
        ));
        assert!(FreezeFilter::open(yuv10_fmt.clone(), yuv10_fmt).is_err());

        let nv12_fmt = EsFormat::new_video(VideoFormat::new(
            VlcFourcc::from_bytes(*b"NV12"),
            64,
            64,
        ));
        assert!(FreezeFilter::open(nv12_fmt.clone(), nv12_fmt).is_err());

        assert!(FreezeFilter::open(fmt_a.clone(), fmt_a).is_ok());
    }

    #[test]
    fn mouse_before_init_and_out_of_bounds() {
        let fmt = make_i420_format(60, 60);
        let mut filter = FreezeFilter::open(fmt.clone(), fmt).expect("open filter");

        let old_m = VlcMouse::new(10, 10, 0);
        let oob_m = VlcMouse::new(60, 10, VlcMouse::button_mask(MOUSE_BUTTON_LEFT));
        assert_eq!(filter.mouse(&oob_m, &old_m), MouseOutcome::OutOfBounds);

        let neg_m = VlcMouse::new(-1, 5, VlcMouse::button_mask(MOUSE_BUTTON_LEFT));
        assert_eq!(filter.mouse(&neg_m, &old_m), MouseOutcome::OutOfBounds);

        let in_m = VlcMouse::new(30, 30, VlcMouse::button_mask(MOUSE_BUTTON_LEFT));
        assert_eq!(filter.mouse(&in_m, &old_m), MouseOutcome::Uninitialized);
        assert!(!filter.is_initialized());
    }

    #[test]
    fn freeze_caches_clicked_region_and_expires_after_countdown() {
        // 30x30 => min radius = 30 / 15 = 2 px; center at (15, 15) gets timeout = 100.
        let fmt = make_i420_format(30, 30);
        let mut filter = FreezeFilter::open(fmt.clone(), fmt).expect("open filter");

        // Frame 0 initializes buffers.
        let pic0 = make_solid_i420_picture(30, 30, 10, 20, 30, vlc_tick_from_ms(0));
        let out0 = filter.filter(&pic0).expect("filter frame 0");
        assert!(filter.is_initialized());
        assert_eq!(filter.plane_count(), 3);
        assert_eq!(out0.planes[Y_PLANE].pixels[15 * 30 + 15], 10);

        // Left-click at (15, 15): marks update_cache=true and sets countdown=100 at center.
        let old_m = VlcMouse::new(15, 15, 0);
        let click_m = VlcMouse::new(15, 15, VlcMouse::button_mask(MOUSE_BUTTON_LEFT));
        assert_eq!(filter.mouse(&click_m, &old_m), MouseOutcome::Processed);
        assert_eq!(filter.countdown_at(15, 15), Some(100));
        assert_eq!(filter.update_cache_at(15, 15), Some(true));
        // Far corner has sq_dist > 100 so timeout = 0.
        assert_eq!(filter.countdown_at(0, 0), Some(0));
        assert_eq!(filter.update_cache_at(0, 0), Some(false));

        // Frame 1 captures pixel value (42, 84, 126) into cache, decrements 100->99, and outputs it.
        let pic1 = make_solid_i420_picture(30, 30, 42, 84, 126, vlc_tick_from_ms(33));
        let out1 = filter.filter(&pic1).expect("filter frame 1");
        assert_eq!(out1.pts, vlc_tick_from_ms(33));
        assert_eq!(filter.countdown_at(15, 15), Some(99));
        assert_eq!(filter.update_cache_at(15, 15), Some(false));
        assert_eq!(out1.planes[Y_PLANE].pixels[15 * 30 + 15], 42);

        // Frame 2 has completely different input (200, 210, 220), but frozen center keeps (42, 84, 126)
        // while unfrozen corner (0, 0) shows the new frame pixels.
        let pic2 = make_solid_i420_picture(30, 30, 200, 210, 220, vlc_tick_from_ms(66));
        let out2 = filter.filter(&pic2).expect("filter frame 2");
        assert_eq!(out2.planes[Y_PLANE].pixels[15 * 30 + 15], 42);
        assert_eq!(out2.planes[U_PLANE].pixels[7 * 15 + 7], 84);
        assert_eq!(out2.planes[V_PLANE].pixels[7 * 15 + 7], 126);
        assert_eq!(out2.planes[Y_PLANE].pixels[0], 200);
        assert_eq!(filter.countdown_at(15, 15), Some(98));

        // Advance remaining 98 frames so countdown reaches 0 and live video resumes at (15, 15).
        let mut last_out = out2;
        for i in 0..98 {
            let pic_n = make_solid_i420_picture(
                30,
                30,
                200,
                210,
                220,
                vlc_tick_from_ms(100 + i * 33),
            );
            last_out = filter.filter(&pic_n).expect("filter subsequent frame");
        }
        assert_eq!(filter.countdown_at(15, 15), Some(0));
        assert_eq!(last_out.planes[Y_PLANE].pixels[15 * 30 + 15], 200);

        filter.close();
        assert!(!filter.is_initialized());
        assert_eq!(filter.plane_count(), 0);
    }

    #[test]
    fn hold_drag_uses_50_frame_timeout_without_overwriting_higher_countdown() {
        let fmt = make_i420_format(30, 30);
        let mut filter = FreezeFilter::open(fmt.clone(), fmt).expect("open filter");
        let pic = make_solid_i420_picture(30, 30, 55, 66, 77, VLC_TICK_0);
        filter.filter(&pic).expect("init frame");

        // Initial press at (15, 15) sets countdown 100.
        let unpressed = VlcMouse::new(15, 15, 0);
        let pressed = VlcMouse::new(15, 15, VlcMouse::button_mask(MOUSE_BUTTON_LEFT));
        filter.mouse(&pressed, &unpressed);
        assert_eq!(filter.countdown_at(15, 15), Some(100));

        // Dragging (button already pressed in old and new) sets timeout 50, preserving higher 100.
        let dragged = VlcMouse::new(16, 15, VlcMouse::button_mask(MOUSE_BUTTON_LEFT));
        filter.mouse(&dragged, &pressed);
        assert_eq!(filter.countdown_at(15, 15), Some(100));
        assert_eq!(vlc_mod(-3, 5), 2);
    }
}
