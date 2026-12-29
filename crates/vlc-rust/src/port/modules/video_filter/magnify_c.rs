//! Pure-Rust port of VLC's `modules/video_filter/magnify.c`
//! ("Magnify/Zoom interactive video filter").
//!
//! Upstream provenance: `videolan/vlc` (`modules/video_filter/magnify.c`),
//! Copyright (C) 2005-2009 VLC authors and VideoLAN (Antoine Cellerier),
//! licensed under GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::{
    VlcError, VlcFourcc, VlcResult, VlcTick, VLC_TICK_0, VLC_TICK_INVALID, vlc_tick_from_ms,
};

/// Module description string matching `vlc_module_begin()` in `magnify.c`.
pub const MODULE_DESCRIPTION: &str = "Magnify/Zoom interactive video filter";
/// Module short name matching `set_shortname()` in `magnify.c`.
pub const MODULE_SHORTNAME: &str = "Magnify";

/// Downscale divisor for the top-left interactive visualization thumbnail (`VIS_ZOOM`).
pub const VIS_ZOOM: i32 = 4;
/// Base fixed-point zoom denominator (`ZOOM_FACTOR`, where `8` == 1.0x zoom).
pub const ZOOM_FACTOR: i32 = 8;
/// Initial zoom level (`2 * ZOOM_FACTOR` == 2.0x zoom).
pub const DEFAULT_ZOOM: i32 = 2 * ZOOM_FACTOR;
/// Default mouse hide timeout in milliseconds when not overridden.
pub const DEFAULT_HIDE_TIMEOUT_MS: i64 = 1000;

/// Luma plane index (`Y_PLANE`).
pub const Y_PLANE: usize = 0;

/// Planar YUV and grayscale FOURCC constants accepted by `magnify.c`.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

const HIDE_ZOOM_BITMAP: &str = concat!(
    "X   X XXXXX XXXX  XXXXX   XXXXX  XXX   XXX  XX XXL",
    "X   X   X   X   X X          X  X   X X   X X X XL",
    "XXXXX   X   X   X XXXX      X   X   X X   X X   XL",
    "X   X   X   X   X X        X    X   X X   X X   XL",
    "X   X XXXXX XXXX  XXXXX   XXXXX  XXX   XXX  X   XL",
);

const SHOW_ZOOM_BITMAP: &str = concat!(
    " XXXX X   X  XXX  X   X   XXXXX  XXX   XXX  XX XXL",
    "X     X   X X   X X   X      X  X   X X   X X X XL",
    " XXX  XXXXX X   X X X X     X   X   X X   X X   XL",
    "    X X   X X   X X X X    X    X   X X   X X   XL",
    "XXXX  X   X  XXX   X X    XXXXX  XXX   XXX  X   XL",
);

static TICK_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns a monotonic microsecond [`VlcTick`] matching `vlc_tick_now()`.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = TICK_EPOCH.get_or_init(Instant::now);
    VLC_TICK_0.saturating_add(epoch.elapsed().as_micros() as VlcTick)
}

/// Returns `true` if `codec` matches `CASE_PLANAR_YUV` or `VLC_CODEC_GREY`.
pub const fn is_supported_codec(codec: VlcFourcc) -> bool {
    matches!(
        codec.0,
        x if x == VLC_CODEC_I420.0
            || x == VLC_CODEC_YV12.0
            || x == VLC_CODEC_I411.0
            || x == VLC_CODEC_I410.0
            || x == VLC_CODEC_I444.0
            || x == VLC_CODEC_YUVA.0
            || x == VLC_CODEC_I422.0
            || x == VLC_CODEC_GREY.0
    )
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct PlaneSubsampling {
    plane_count: usize,
    chroma_x_shift: u32,
    chroma_y_shift: u32,
}

const fn plane_subsampling(codec: VlcFourcc) -> Option<PlaneSubsampling> {
    if codec.0 == VLC_CODEC_GREY.0 {
        Some(PlaneSubsampling { plane_count: 1, chroma_x_shift: 0, chroma_y_shift: 0 })
    } else if codec.0 == VLC_CODEC_I420.0 || codec.0 == VLC_CODEC_YV12.0 {
        Some(PlaneSubsampling { plane_count: 3, chroma_x_shift: 1, chroma_y_shift: 1 })
    } else if codec.0 == VLC_CODEC_I422.0 {
        Some(PlaneSubsampling { plane_count: 3, chroma_x_shift: 1, chroma_y_shift: 0 })
    } else if codec.0 == VLC_CODEC_I411.0 {
        Some(PlaneSubsampling { plane_count: 3, chroma_x_shift: 2, chroma_y_shift: 0 })
    } else if codec.0 == VLC_CODEC_I410.0 {
        Some(PlaneSubsampling { plane_count: 3, chroma_x_shift: 2, chroma_y_shift: 2 })
    } else if codec.0 == VLC_CODEC_I444.0 {
        Some(PlaneSubsampling { plane_count: 3, chroma_x_shift: 0, chroma_y_shift: 0 })
    } else if codec.0 == VLC_CODEC_YUVA.0 {
        Some(PlaneSubsampling { plane_count: 4, chroma_x_shift: 0, chroma_y_shift: 0 })
    } else {
        None
    }
}

/// Mouse button indices matching `enum vlc_mouse_button` in `vlc_mouse.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum MouseButton {
    Left = 0,
    Center = 1,
    Right = 2,
    WheelUp = 3,
    WheelDown = 4,
    WheelLeft = 5,
    WheelRight = 6,
}

/// Mouse state matching `vlc_mouse_t` in `vlc_mouse.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub i_x: i32,
    pub i_y: i32,
    pub i_pressed: u32,
    pub b_double_click: bool,
}

impl VlcMouse {
    pub const fn new(i_x: i32, i_y: i32) -> Self {
        Self { i_x, i_y, i_pressed: 0, b_double_click: false }
    }

    pub fn set_pressed(&mut self, button: MouseButton) {
        self.i_pressed |= 1u32 << (button as u8);
    }

    pub fn set_released(&mut self, button: MouseButton) {
        self.i_pressed &= !(1u32 << (button as u8));
    }

    pub fn set_position(&mut self, i_x: i32, i_y: i32) {
        self.i_x = i_x;
        self.i_y = i_y;
    }

    pub const fn is_pressed(&self, button: MouseButton) -> bool {
        (self.i_pressed & (1u32 << (button as u8))) != 0
    }

    pub const fn is_left_pressed(&self) -> bool {
        self.is_pressed(MouseButton::Left)
    }

    pub const fn has_moved(old: &Self, new: &Self) -> bool {
        old.i_x != new.i_x || old.i_y != new.i_y
    }

    pub const fn has_pressed(old: &Self, new: &Self, button: MouseButton) -> bool {
        let mask = 1u32 << (button as u8);
        (old.i_pressed & mask) == 0 && (new.i_pressed & mask) != 0
    }

    pub const fn has_released(old: &Self, new: &Self, button: MouseButton) -> bool {
        let mask = 1u32 << (button as u8);
        (old.i_pressed & mask) != 0 && (new.i_pressed & mask) == 0
    }
}

/// Outcome of processing a mouse event in the magnify filter.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MouseResult {
    /// Mouse event was not consumed by the overlay; coordinates were remapped (`VLC_SUCCESS`).
    Passed,
    /// Mouse event was consumed by the magnify overlay (`VLC_EGENERIC`).
    Grabbed,
}

/// Video elementary stream format subset used by `magnify.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
}

impl VideoFormat {
    pub const fn new(i_chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            i_chroma,
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            i_x_offset: 0,
            i_y_offset: 0,
        }
    }

    /// Mirrors `es_format_IsSimilar` check on video format fields used by `magnify.c`.
    pub const fn is_similar(&self, other: &Self) -> bool {
        self.i_chroma.0 == other.i_chroma.0
            && self.i_width == other.i_width
            && self.i_height == other.i_height
            && self.i_visible_width == other.i_visible_width
            && self.i_visible_height == other.i_visible_height
    }
}

/// Single pixel plane matching VLC's `plane_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

impl Plane {
    pub fn new(visible_pitch: usize, visible_lines: usize) -> Self {
        Self {
            pixels: vec![0; visible_pitch.saturating_mul(visible_lines)],
            i_lines: visible_lines,
            i_pitch: visible_pitch,
            i_visible_lines: visible_lines,
            i_visible_pitch: visible_pitch,
        }
    }
}

/// Planar video picture matching VLC's `picture_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
}

impl Picture {
    /// Allocates a new zero-initialized picture for `format` (`filter_NewPicture` / `picture_NewFromFormat`).
    pub fn new(format: VideoFormat) -> VlcResult<Self> {
        let sub = plane_subsampling(format.i_chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("Unsupported chroma {}", format.i_chroma))
        })?;

        let mut planes = Vec::with_capacity(sub.plane_count);
        for idx in 0..sub.plane_count {
            let (vis_w, vis_h) = if idx == 0 || (sub.plane_count == 4 && idx == 3) {
                (format.i_visible_width as usize, format.i_visible_height as usize)
            } else {
                let x_div = 1usize << sub.chroma_x_shift;
                let y_div = 1usize << sub.chroma_y_shift;
                (
                    (format.i_visible_width as usize).div_ceil(x_div),
                    (format.i_visible_height as usize).div_ceil(y_div),
                )
            };
            planes.push(Plane::new(vis_w, vis_h));
        }

        Ok(Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
        })
    }

    /// Mirrors `picture_CopyPixels`: copies the overlapping visible rectangle per plane.
    pub fn copy_pixels_from(&mut self, src: &Self) {
        let n = self.planes.len().min(src.planes.len());
        for idx in 0..n {
            let dst_p = &mut self.planes[idx];
            let src_p = &src.planes[idx];
            let lines = dst_p
                .i_visible_lines
                .min(src_p.i_visible_lines)
                .min(dst_p.i_lines)
                .min(src_p.i_lines);
            let width = dst_p
                .i_visible_pitch
                .min(src_p.i_visible_pitch)
                .min(dst_p.i_pitch)
                .min(src_p.i_pitch);

            for row in 0..lines {
                let dst_off = row * dst_p.i_pitch;
                let src_off = row * src_p.i_pitch;
                dst_p.pixels[dst_off..dst_off + width]
                    .copy_from_slice(&src_p.pixels[src_off..src_off + width]);
            }
        }
    }

    /// Mirrors `picture_CopyProperties` / `CopyInfoAndRelease`.
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.date = src.date;
        self.b_force = src.b_force;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.i_nb_fields = src.i_nb_fields;
    }
}

/// Pure-Rust state for VLC's Magnify/Zoom interactive video filter (`filter_sys_t`).
#[derive(Debug, Clone)]
pub struct MagnifyFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub i_hide_timeout: VlcTick,
    pub i_zoom: i32,
    pub i_x: i32,
    pub i_y: i32,
    pub b_visible: bool,
    pub i_last_activity: VlcTick,
}

impl MagnifyFilter {
    /// Creates a new filter matching `Create()` in `magnify.c`.
    pub fn create(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        mouse_hide_timeout_ms: i64,
    ) -> VlcResult<Self> {
        Self::create_at(fmt_in, fmt_out, mouse_hide_timeout_ms, vlc_tick_now())
    }

    /// Deterministic creation with an explicit initial clock tick.
    pub fn create_at(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        mouse_hide_timeout_ms: i64,
        now: VlcTick,
    ) -> VlcResult<Self> {
        if !is_supported_codec(fmt_in.i_chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported chroma {}",
                fmt_in.i_chroma
            )));
        }
        if !fmt_in.is_similar(&fmt_out) {
            return Err(VlcError::InvalidArg(
                "Input and output format does not match".to_owned(),
            ));
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            i_hide_timeout: vlc_tick_from_ms(mouse_hide_timeout_ms.max(0)),
            i_zoom: DEFAULT_ZOOM,
            i_x: 0,
            i_y: 0,
            b_visible: true,
            i_last_activity: now,
        })
    }

    /// Filters `pic` using the current monotonic clock (`Filter()`).
    pub fn filter(&self, pic: &Picture) -> VlcResult<Picture> {
        self.filter_at(pic, vlc_tick_now())
    }

    /// Deterministic `Filter()` using caller-supplied `now` tick.
    pub fn filter_at(&self, pic: &Picture, now: VlcTick) -> VlcResult<Picture> {
        let mut outpic = Picture::new(self.fmt_out)?;
        let b_visible = self.b_visible;
        let o_x = self.i_x.max(0) as usize;
        let o_y = self.i_y.max(0) as usize;
        let o_zoom = self.i_zoom.max(ZOOM_FACTOR);

        // Background magnified image.
        if o_zoom != ZOOM_FACTOR {
            let mut crop_fmt = self.fmt_in;
            crop_fmt.i_visible_width =
                (((crop_fmt.i_visible_width as i32) * ZOOM_FACTOR / o_zoom) & !1).max(2) as u32;
            crop_fmt.i_width = crop_fmt.i_visible_width;
            crop_fmt.i_visible_height =
                (((crop_fmt.i_visible_height as i32) * ZOOM_FACTOR / o_zoom) & !1).max(2) as u32;
            crop_fmt.i_height = crop_fmt.i_visible_height;

            let converted =
                scale_picture_cropped(pic, &outpic, o_x, o_y, &crop_fmt, &self.fmt_out)?;
            outpic.copy_pixels_from(&converted);
        } else {
            outpic.copy_pixels_from(pic);
        }

        // Zoom area selector visualization.
        let v_h: i32;
        if b_visible {
            let mut vis_fmt = self.fmt_out;
            vis_fmt.i_visible_width =
                ((vis_fmt.i_visible_width as i32 / VIS_ZOOM) & !1).max(2) as u32;
            vis_fmt.i_width = vis_fmt.i_visible_width;
            vis_fmt.i_visible_height =
                ((vis_fmt.i_visible_height as i32 / VIS_ZOOM) & !1).max(2) as u32;
            vis_fmt.i_height = vis_fmt.i_visible_height;

            let converted = scale_picture_cropped(pic, pic, 0, 0, &pic.format, &vis_fmt)?;
            outpic.copy_pixels_from(&converted);

            let v_w = ((vis_fmt.i_visible_width as i32) * ZOOM_FACTOR / o_zoom)
                .min(vis_fmt.i_visible_width as i32 - 1)
                .max(1);
            let rect_h = ((vis_fmt.i_visible_height as i32) * ZOOM_FACTOR / o_zoom)
                .min(vis_fmt.i_visible_height as i32 - 1)
                .max(1);

            if let Some(y_plane) = outpic.planes.get_mut(Y_PLANE) {
                draw_rectangle(
                    y_plane,
                    (o_x as i32) / VIS_ZOOM,
                    (o_y as i32) / VIS_ZOOM,
                    v_w,
                    rect_h,
                );
            }

            v_h = vis_fmt.i_visible_height as i32 + 1;
        } else {
            v_h = 1;
        }

        // Small hide/show toggle text control.
        if b_visible || self.i_last_activity.saturating_add(self.i_hide_timeout) > now {
            if let Some(y_plane) = outpic.planes.get_mut(Y_PLANE) {
                draw_zoom_status(y_plane, 1, v_h, b_visible);
            }
        }

        // Zoom gauge.
        if b_visible {
            if let Some(y_plane) = outpic.planes.get_mut(Y_PLANE) {
                draw_zoom_gauge(y_plane, v_h, o_zoom);
            }
        }

        outpic.copy_properties_from(pic);
        Ok(outpic)
    }

    /// Processes a mouse event matching `Mouse()` in `magnify.c`.
    pub fn mouse(&mut self, new_mouse: &mut VlcMouse, old_mouse: &VlcMouse) -> MouseResult {
        self.mouse_at(new_mouse, old_mouse, vlc_tick_now())
    }

    /// Deterministic `Mouse()` using caller-supplied `now` tick.
    pub fn mouse_at(
        &mut self,
        new_mouse: &mut VlcMouse,
        old_mouse: &VlcMouse,
        now: VlcTick,
    ) -> MouseResult {
        let b_click = VlcMouse::has_pressed(old_mouse, new_mouse, MouseButton::Left);
        let b_pressed = new_mouse.is_left_pressed();
        let mut b_grab = false;

        let vis_w_full = self.fmt_in.i_visible_width as i32;
        let vis_h_full = self.fmt_in.i_visible_height as i32;

        if self.b_visible {
            let i_visu_width = vis_w_full / VIS_ZOOM;
            let i_visu_height = vis_h_full / VIS_ZOOM;

            if new_mouse.i_x >= 0
                && new_mouse.i_x < i_visu_width
                && new_mouse.i_y >= 0
                && new_mouse.i_y < i_visu_height
            {
                if b_pressed {
                    let v_w = vis_w_full * ZOOM_FACTOR / self.i_zoom;
                    let v_h = vis_h_full * ZOOM_FACTOR / self.i_zoom;

                    self.i_x = vlc_clip(
                        new_mouse.i_x * VIS_ZOOM - v_w / 2,
                        0,
                        vis_w_full - v_w - 1,
                    );
                    self.i_y = vlc_clip(
                        new_mouse.i_y * VIS_ZOOM - v_h / 2,
                        0,
                        vis_h_full - v_h - 1,
                    );
                    b_grab = true;
                }
            } else if new_mouse.i_x >= 0
                && new_mouse.i_x < 80
                && new_mouse.i_y >= i_visu_height
                && new_mouse.i_y < i_visu_height + 9
            {
                if b_click {
                    self.b_visible = false;
                    b_grab = true;
                }
            } else if new_mouse.i_x >= 0
                && new_mouse.i_y >= i_visu_height + 9
                && new_mouse.i_y <= i_visu_height + 90
            {
                let d = i_visu_height + 90 - new_mouse.i_y;
                if new_mouse.i_x <= d * d / 160 && b_pressed {
                    self.i_zoom =
                        ZOOM_FACTOR.max((80 + i_visu_height - new_mouse.i_y + 2) * ZOOM_FACTOR / 10);

                    let v_w = vis_w_full * ZOOM_FACTOR / self.i_zoom;
                    let v_h = vis_h_full * ZOOM_FACTOR / self.i_zoom;
                    self.i_x = vlc_clip(self.i_x, 0, vis_w_full - v_w - 1);
                    self.i_y = vlc_clip(self.i_y, 0, vis_h_full - v_h - 1);
                    b_grab = true;
                }
            }
        } else if new_mouse.i_x >= 0
            && new_mouse.i_x < 80
            && new_mouse.i_y >= 0
            && new_mouse.i_y <= 10
            && b_click
        {
            self.b_visible = true;
            b_grab = true;
        }

        if VlcMouse::has_moved(old_mouse, new_mouse) {
            self.i_last_activity = now;
        }

        if b_grab {
            return MouseResult::Grabbed;
        }

        new_mouse.i_x = self.i_x + new_mouse.i_x * ZOOM_FACTOR / self.i_zoom;
        new_mouse.i_y = self.i_y + new_mouse.i_y * ZOOM_FACTOR / self.i_zoom;
        MouseResult::Passed
    }

    /// VLC C-style return mapping (`Ok(())` for `VLC_SUCCESS`, `Err(VlcError::Generic)` when grabbed).
    pub fn mouse_vlc(&mut self, new_mouse: &mut VlcMouse, old_mouse: &VlcMouse) -> VlcResult<()> {
        match self.mouse(new_mouse, old_mouse) {
            MouseResult::Passed => Ok(()),
            MouseResult::Grabbed => Err(VlcError::Generic("mouse event grabbed".to_owned())),
        }
    }
}

#[inline]
fn vlc_clip(val: i32, min_val: i32, max_val: i32) -> i32 {
    let hi = max_val.max(min_val);
    val.clamp(min_val, hi)
}

/// Draws the "HIDE ZOOM" or "SHOW ZOOM" bitmap label (`DrawZoomStatus` in `magnify.c`).
pub fn draw_zoom_status(plane: &mut Plane, offset_x: i32, offset_y: i32, visible: bool) {
    let bitmap = if visible { HIDE_ZOOM_BITMAP } else { SHOW_ZOOM_BITMAP };
    let width = plane.i_visible_pitch as i32;
    let height = plane.i_lines as i32;
    let pitch = plane.i_pitch;

    let mut x = offset_x;
    let mut y = offset_y;

    for ch in bitmap.bytes() {
        match ch {
            b'X' => {
                if x >= 0 && y >= 0 && x < width && y < height {
                    let idx = (y as usize) * pitch + (x as usize);
                    if idx < plane.pixels.len() {
                        plane.pixels[idx] = 0xff;
                    }
                }
                x += 1;
            }
            b' ' => {
                x += 1;
            }
            b'L' => {
                x = offset_x;
                y += 1;
            }
            _ => {}
        }
    }
}

/// Draws a 1-pixel white outline rectangle (`DrawRectangle` in `magnify.c`).
pub fn draw_rectangle(plane: &mut Plane, x: i32, y: i32, w: i32, h: i32) {
    let width = plane.i_visible_pitch as i32;
    let height = plane.i_visible_lines as i32;
    if x < 0 || y < 0 || w <= 0 || h <= 0 || x + w > width || y + h > height {
        return;
    }

    let ux = x as usize;
    let uy = y as usize;
    let uw = w as usize;
    let uh = h as usize;
    let pitch = plane.i_pitch;

    // Top line.
    let top = uy * pitch + ux;
    plane.pixels[top..top + uw].fill(0xff);

    // Left and right edges.
    for dy in 1..uh.saturating_sub(1) {
        let row = (uy + dy) * pitch + ux;
        plane.pixels[row] = 0xff;
        plane.pixels[row + uw - 1] = 0xff;
    }

    // Bottom line.
    let bottom = (uy + uh - 1) * pitch + ux;
    plane.pixels[bottom..bottom + uw].fill(0xff);
}

fn draw_zoom_gauge(plane: &mut Plane, v_h: i32, o_zoom: i32) {
    if v_h < 0 {
        return;
    }
    let pitch = plane.i_pitch;
    let max_lines = plane.i_lines as i32;

    let top_y = v_h + 9;
    if top_y >= 0 && top_y < max_lines {
        let row = (top_y as usize) * pitch;
        let len = 41usize.min(plane.i_visible_pitch).min(pitch);
        if row + len <= plane.pixels.len() {
            plane.pixels[row..row + len].fill(0xff);
        }
    }

    for y in (v_h + 10)..(v_h + 90) {
        if y < 0 || y >= max_lines {
            continue;
        }
        let d = v_h + 90 - y;
        let i_width = ((d * d) / 160).max(0) as usize;
        let clamped_w = i_width.min(plane.i_visible_pitch).min(pitch);
        if clamped_w == 0 {
            continue;
        }
        let row = (y as usize) * pitch;
        if row + clamped_w > plane.pixels.len() {
            continue;
        }

        if (80 - y + v_h) * ZOOM_FACTOR / 10 < o_zoom {
            plane.pixels[row..row + clamped_w].fill(0xff);
        } else {
            plane.pixels[row] = 0xff;
            plane.pixels[row + clamped_w - 1] = 0xff;
        }
    }
}

/// Scales a cropped region `(src_x_yplane, src_y_yplane)` of `src` into `dst_fmt` using
/// bilinear interpolation per plane (replacing `image_Convert` in `magnify.c`).
fn scale_picture_cropped(
    src: &Picture,
    ref_pic: &Picture,
    src_x_yplane: usize,
    src_y_yplane: usize,
    src_fmt: &VideoFormat,
    dst_fmt: &VideoFormat,
) -> VlcResult<Picture> {
    let mut dst = Picture::new(*dst_fmt)?;
    let ref_y_lines = ref_pic
        .planes
        .get(Y_PLANE)
        .map(|p| p.i_visible_lines.max(1))
        .unwrap_or(1);
    let ref_y_pitch = ref_pic
        .planes
        .get(Y_PLANE)
        .map(|p| p.i_visible_pitch.max(1))
        .unwrap_or(1);

    let fmt_y_w = src.format.i_visible_width.max(1) as usize;
    let fmt_y_h = src.format.i_visible_height.max(1) as usize;

    let n = src.planes.len().min(dst.planes.len());
    for i_plane in 0..n {
        let src_p = &src.planes[i_plane];
        let ref_p = &ref_pic.planes[i_plane];
        let dst_p = &mut dst.planes[i_plane];

        let o_yp = src_y_yplane * ref_p.i_visible_lines / ref_y_lines;
        let o_xp = src_x_yplane * ref_p.i_visible_pitch / ref_y_pitch;

        let crop_w = ((src_fmt.i_visible_width as usize) * src_p.i_visible_pitch / fmt_y_w).max(1);
        let crop_h = ((src_fmt.i_visible_height as usize) * src_p.i_visible_lines / fmt_y_h).max(1);

        let dst_w = dst_p.i_visible_pitch;
        let dst_h = dst_p.i_visible_lines;
        if dst_w == 0 || dst_h == 0 || src_p.i_visible_pitch == 0 || src_p.i_visible_lines == 0 {
            continue;
        }

        let max_sx = src_p.i_visible_pitch - 1;
        let max_sy = src_p.i_visible_lines - 1;

        for dy in 0..dst_h {
            // Fixed-point 16.16 coordinate within the cropped source window.
            let sy_fp = if dst_h > 1 && crop_h > 1 {
                ((dy as u64) * ((crop_h - 1) as u64) << 16) / ((dst_h - 1) as u64)
            } else {
                0
            };
            let sy0 = (o_yp + ((sy_fp >> 16) as usize)).min(max_sy);
            let sy1 = (sy0 + 1).min(max_sy);
            let fy = (sy_fp & 0xffff) as u32;
            let inv_fy = 65536 - fy;

            let row0 = sy0 * src_p.i_pitch;
            let row1 = sy1 * src_p.i_pitch;
            let dst_row = dy * dst_p.i_pitch;

            for dx in 0..dst_w {
                let sx_fp = if dst_w > 1 && crop_w > 1 {
                    ((dx as u64) * ((crop_w - 1) as u64) << 16) / ((dst_w - 1) as u64)
                } else {
                    0
                };
                let sx0 = (o_xp + ((sx_fp >> 16) as usize)).min(max_sx);
                let sx1 = (sx0 + 1).min(max_sx);
                let fx = (sx_fp & 0xffff) as u32;
                let inv_fx = 65536 - fx;

                let p00 = src_p.pixels[row0 + sx0] as u64;
                let p10 = src_p.pixels[row0 + sx1] as u64;
                let p01 = src_p.pixels[row1 + sx0] as u64;
                let p11 = src_p.pixels[row1 + sx1] as u64;

                let top = p00 * (inv_fx as u64) + p10 * (fx as u64);
                let bot = p01 * (inv_fx as u64) + p11 * (fx as u64);
                let val = (top * (inv_fy as u64) + bot * (fy as u64) + (1u64 << 31)) >> 32;
                dst_p.pixels[dst_row + dx] = val.min(255) as u8;
            }
        }
    }

    Ok(dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_validation_and_defaults() {
        let i420 = VideoFormat::new(VLC_CODEC_I420, 320, 240);
        let grey = VideoFormat::new(VLC_CODEC_GREY, 320, 240);
        let rgba = VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 320, 240);

        let f = MagnifyFilter::create_at(i420, i420, 1000, 10_000).unwrap();
        assert_eq!(f.i_zoom, 2 * ZOOM_FACTOR);
        assert_eq!(f.i_x, 0);
        assert_eq!(f.i_y, 0);
        assert!(f.b_visible);
        assert_eq!(f.i_hide_timeout, vlc_tick_from_ms(1000));
        assert_eq!(f.i_last_activity, 10_000);

        assert!(MagnifyFilter::create_at(grey, grey, 500, 1).is_ok());
        assert!(matches!(
            MagnifyFilter::create_at(rgba, rgba, 500, 1),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            MagnifyFilter::create_at(i420, grey, 500, 1),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_mouse_toggle_and_coordinate_mapping() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 320, 240);
        let mut filter = MagnifyFilter::create_at(fmt, fmt, 1000, 100).unwrap();
        filter.i_x = 40;
        filter.i_y = 20;

        // Visible mode: clicking inside [0..80) x [60..69) hides the UI.
        let old = VlcMouse::new(10, 62);
        let mut click_hide = VlcMouse::new(10, 62);
        click_hide.set_pressed(MouseButton::Left);
        assert_eq!(filter.mouse_at(&mut click_hide, &old, 200), MouseResult::Grabbed);
        assert!(!filter.b_visible);

        // With UI hidden, moving outside [0..80)x[0..10] passes remapped coordinates.
        let mut moved = VlcMouse::new(100, 80);
        assert_eq!(filter.mouse_at(&mut moved, &click_hide, 300), MouseResult::Passed);
        assert_eq!(moved.i_x, 40 + 100 * ZOOM_FACTOR / DEFAULT_ZOOM);
        assert_eq!(moved.i_y, 20 + 80 * ZOOM_FACTOR / DEFAULT_ZOOM);
        assert_eq!(filter.i_last_activity, 300);

        // Clicking inside [0..80) x [0..=10] shows the UI again.
        let old_hidden = VlcMouse::new(15, 5);
        let mut click_show = VlcMouse::new(15, 5);
        click_show.set_pressed(MouseButton::Left);
        assert_eq!(
            filter.mouse_at(&mut click_show, &old_hidden, 400),
            MouseResult::Grabbed
        );
        assert!(filter.b_visible);
    }

    #[test]
    fn test_mouse_visu_pan_and_zoom_gauge() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 640, 480);
        let mut filter = MagnifyFilter::create_at(fmt, fmt, 1000, 100).unwrap();
        // i_visu_width = 160, i_visu_height = 120.
        // Click near center of thumbnail (80, 60) with 2x zoom (v_w=320, v_h=240).
        let old = VlcMouse::new(80, 60);
        let mut pan = VlcMouse::new(80, 60);
        pan.set_pressed(MouseButton::Left);
        assert_eq!(filter.mouse_at(&mut pan, &old, 200), MouseResult::Grabbed);
        assert_eq!(filter.i_x, 80 * VIS_ZOOM - 160);
        assert_eq!(filter.i_y, 60 * VIS_ZOOM - 120);

        // Drag on zoom gauge at y = 120 + 30 = 150, x = 5 (within (90-30)^2/160 = 22).
        let mut gauge = VlcMouse::new(5, 150);
        gauge.set_pressed(MouseButton::Left);
        assert_eq!(filter.mouse_at(&mut gauge, &old, 250), MouseResult::Grabbed);
        let expected_zoom = (80 + 120 - 150 + 2) * ZOOM_FACTOR / 10;
        assert_eq!(filter.i_zoom, expected_zoom);
        assert!(filter.i_x >= 0 && filter.i_y >= 0);
    }

    #[test]
    fn test_filter_renders_osd_and_respects_hide_timeout() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 320, 240);
        let mut pic = Picture::new(fmt).unwrap();
        // Fill Y plane with mid-gray (128) and UV planes with 128.
        for p in &mut pic.planes {
            p.pixels.fill(128);
        }
        pic.date = 42_000;

        let mut filter = MagnifyFilter::create_at(fmt, fmt, 1000, 1_000_000).unwrap();
        // Visible: thumbnail (80x60), white selection rect at (0,0), HIDE ZOOM at y=61, gauge at y=70.
        let out_visible = filter.filter_at(&pic, 1_100_000).unwrap();
        assert_eq!(out_visible.date, 42_000);
        let y_vis = &out_visible.planes[Y_PLANE];
        // Selection rectangle top-left pixel is 0xff.
        assert_eq!(y_vis.pixels[0], 0xff);
        // Zoom gauge top bar at y = 61 + 9 = 70 is 41 pixels of 0xff.
        let gauge_row = 70 * y_vis.i_pitch;
        assert_eq!(&y_vis.pixels[gauge_row..gauge_row + 41], &[0xff; 41]);

        // Hidden, within timeout: "SHOW ZOOM" status draws at (x=2, y=1) since char 1 of line 0 is 'X'.
        filter.b_visible = false;
        let out_within = filter.filter_at(&pic, 1_500_000).unwrap();
        let y_within = &out_within.planes[Y_PLANE];
        assert_eq!(y_within.pixels[1 * y_within.i_pitch + 2], 0xff);

        // Hidden, after timeout: no OSD status text drawn.
        let out_expired = filter.filter_at(&pic, 2_500_000).unwrap();
        let y_expired = &out_expired.planes[Y_PLANE];
        assert_eq!(y_expired.pixels[1 * y_expired.i_pitch + 2], 128);
    }
}
