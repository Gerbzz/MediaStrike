//! Pure-Rust port of `videolan/vlc` `src/video_output/video_widgets.c`.
//!
//! OSD widgets manipulation functions (play/pause/speaker/mute icons and
//! horizontal/vertical sliders rendered as palettized YUVP subpicture regions).
//!
//! Upstream provenance:
//! - Original file: `src/video_output/video_widgets.c`
//! - Copyright (C) 2004-2010 VLC authors and VideoLAN
//! - Authors: Yoann Peronneau, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Drawing fill style: empty outline (`STYLE_EMPTY`).
pub const STYLE_EMPTY: i32 = 0;
/// Drawing fill style: solid fill (`STYLE_FILLED`).
pub const STYLE_FILLED: i32 = 1;

/// Blue RGB color constant (`RGB_BLUE`).
pub const RGB_BLUE: u32 = 0x2badde;
/// Orange RGB color constant (`RGB_ORANGE`).
pub const RGB_ORANGE: u32 = 0xf48b00;
/// Active OSD fill RGB color (`RGB_FILL`).
pub const RGB_FILL: u32 = RGB_ORANGE;

/// Palette index for transparent pixels (`COL_TRANSPARENT`).
pub const COL_TRANSPARENT: u8 = 0;
/// Palette index for opaque white pixels (`COL_WHITE`).
pub const COL_WHITE: u8 = 1;
/// Palette index for primary OSD fill pixels (`COL_FILL`).
pub const COL_FILL: u8 = 2;
/// Palette index for shaded OSD background pixels (`COL_FILL_SHADE`).
pub const COL_FILL_SHADE: u8 = 3;

/// Opaque alpha value (`STYLE_ALPHA_OPAQUE`).
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
/// Transparent alpha value (`STYLE_ALPHA_TRANSPARENT`).
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

/// Base margin ratio relative to the larger display dimension (`SLIDER_MARGIN_BASE`).
pub const SLIDER_MARGIN_BASE: f64 = 0.10;

/// Default OSD widget display duration in milliseconds (`VLC_TICK_FROM_MS(1200)`).
pub const OSD_WIDGET_DURATION_MS: i64 = 1200;

/// Maximum entries in a VLC video palette (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Palettized YUV chroma (`VLC_CODEC_YUVP`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");

/// OSD widget types (`vlc_osd_widget_type` from `include/vlc_vout_osd.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcOsdWidgetType {
    PlayIcon = 1,
    PauseIcon = 2,
    SpeakerIcon = 3,
    MuteIcon = 4,
    HorSlider = 5,
    VertSlider = 6,
}

impl TryFrom<u32> for VlcOsdWidgetType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            1 => Ok(Self::PlayIcon),
            2 => Ok(Self::PauseIcon),
            3 => Ok(Self::SpeakerIcon),
            4 => Ok(Self::MuteIcon),
            5 => Ok(Self::HorSlider),
            6 => Ok(Self::VertSlider),
            _ => Err(VlcError::InvalidArg(format!("unknown OSD widget type: {value}"))),
        }
    }
}

/// 4-byte YUVA/RGBA palette (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub i_entries: usize,
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            i_entries: 0,
            palette: [[0u8; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

/// Converts 8-bit RGB components to BT.601 studio-range YUV (`RGB2YUV`).
#[inline]
pub fn rgb_to_yuv(r: u8, g: u8, b: u8) -> [u8; 3] {
    let r = f64::from(r);
    let g = f64::from(g);
    let b = f64::from(b);
    let y = (0.257 * r) + (0.504 * g) + (0.098 * b) + 16.0;
    let u = -(0.148 * r) - (0.291 * g) + (0.439 * b) + 128.0;
    let v = (0.439 * r) - (0.368 * g) - (0.071 * b) + 128.0;
    [
        y.clamp(0.0, 255.0) as u8,
        u.clamp(0.0, 255.0) as u8,
        v.clamp(0.0, 255.0) as u8,
    ]
}

/// Converts a 24-bit `0xRRGGBB` value to YUV (`HEX2YUV`).
#[inline]
pub fn hex_to_yuv(rgb: u32) -> [u8; 3] {
    let r = ((rgb >> 16) & 0xFF) as u8;
    let g = ((rgb >> 8) & 0xFF) as u8;
    let b = (rgb & 0xFF) as u8;
    rgb_to_yuv(r, g, b)
}

/// Sets a single palette entry to the YUV conversion of `rgb` plus `alpha` (`SET_PALETTE_COLOR`).
#[inline]
pub fn set_palette_color(palette: &mut VideoPalette, id: usize, rgb: u32, alpha: u8) {
    if id < VIDEO_PALETTE_COLORS_MAX {
        let [y, u, v] = hex_to_yuv(rgb);
        palette.palette[id] = [y, u, v, alpha];
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar: VlcRational,
    pub palette: Option<VideoPalette>,
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with a chroma FourCC (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            i_chroma: chroma,
            i_width: 0,
            i_height: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_sar: VlcRational::new(1, 1),
            palette: None,
        }
    }
}

/// Single planar image buffer (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PicturePlane {
    pub p_pixels: Vec<u8>,
    pub i_pitch: usize,
    pub i_lines: usize,
    pub i_visible_pitch: usize,
    pub i_visible_lines: usize,
}

impl PicturePlane {
    /// Allocates a zeroed plane for the given dimensions.
    pub fn new(width: u32, height: u32) -> Self {
        let w = width as usize;
        let h = height as usize;
        let len = w.saturating_mul(h);
        Self {
            p_pixels: vec![0u8; len],
            i_pitch: w,
            i_lines: h,
            i_visible_pitch: w,
            i_visible_lines: h,
        }
    }
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub plane: PicturePlane,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub i_x: i32,
    pub i_y: i32,
}

impl SubpictureRegion {
    /// Allocates a new region from `fmt` (`subpicture_region_New`).
    pub fn new(fmt: VideoFormat) -> Self {
        let plane = PicturePlane::new(fmt.i_width, fmt.i_height);
        Self {
            fmt,
            plane,
            b_absolute: false,
            b_in_window: false,
            i_x: 0,
            i_y: 0,
        }
    }
}

/// Subpicture updater private state (`osdwidget_spu_updater_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OsdWidgetSys {
    pub widget_type: VlcOsdWidgetType,
    pub value: i32,
}

/// Display configuration passed to [`osd_widget_update`] (`vlc_spu_updater_configuration`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpuUpdaterConfiguration {
    pub display_width: u32,
    pub display_height: u32,
}

/// Subpicture (`subpicture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Subpicture {
    pub i_channel: i32,
    pub regions: Vec<SubpictureRegion>,
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
    pub b_fade: bool,
    pub i_original_picture_width: u32,
    pub i_original_picture_height: u32,
    pub updater_sys: OsdWidgetSys,
}

impl Subpicture {
    /// Creates a new subpicture bound to an OSD widget updater (`subpicture_New`).
    pub fn new(updater_sys: OsdWidgetSys) -> Self {
        Self {
            i_channel: 0,
            regions: Vec::new(),
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
            b_ephemer: false,
            b_fade: false,
            i_original_picture_width: 0,
            i_original_picture_height: 0,
            updater_sys,
        }
    }
}

/// Host abstraction for `vout_thread_t` OSD operations (`var_InheritBool`, `vlc_tick_now`, `vout_PutSubpicture`).
pub trait VoutOsdHost {
    fn osd_enabled(&self) -> bool;
    fn tick_now(&self) -> VlcTick;
    fn put_subpicture(&mut self, subpic: Subpicture);
}

/// Concrete in-memory `vout_thread_t` OSD sink for testing and pure-Rust callers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutOsdState {
    pub osd_enabled: bool,
    pub current_tick: VlcTick,
    pub subpictures: Vec<Subpicture>,
}

impl Default for VoutOsdState {
    fn default() -> Self {
        Self {
            osd_enabled: true,
            current_tick: VLC_TICK_0,
            subpictures: Vec::new(),
        }
    }
}

impl VoutOsdHost for VoutOsdState {
    fn osd_enabled(&self) -> bool {
        self.osd_enabled
    }

    fn tick_now(&self) -> VlcTick {
        self.current_tick
    }

    fn put_subpicture(&mut self, subpic: Subpicture) {
        self.subpictures.push(subpic);
    }
}

#[inline]
fn set_pixel(r: &mut SubpictureRegion, x: i32, y: i32, color: u8) {
    if x < 0 || y < 0 {
        return;
    }
    let ux = x as usize;
    let uy = y as usize;
    let pitch = r.plane.i_pitch;
    if ux >= pitch || uy >= r.plane.i_lines {
        return;
    }
    if let Some(idx) = uy.checked_mul(pitch).and_then(|row| row.checked_add(ux)) {
        if let Some(px) = r.plane.p_pixels.get_mut(idx) {
            *px = color;
        }
    }
}

/// Draws a rectangle at the given position in `r` (`DrawRect`).
///
/// It may be filled (`fill == STYLE_FILLED`) or empty (`fill == STYLE_EMPTY`).
pub fn draw_rect(
    r: &mut SubpictureRegion,
    fill: i32,
    color: u8,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
) {
    if x1 > x2 || y1 > y2 {
        return;
    }

    if fill == STYLE_FILLED {
        let pitch = r.plane.i_pitch;
        let lines = r.plane.i_lines;
        if pitch == 0 || lines == 0 {
            return;
        }
        let max_x = (pitch - 1) as i32;
        let max_y = (lines - 1) as i32;
        let cx1 = x1.clamp(0, max_x);
        let cx2 = x2.clamp(0, max_x);
        let cy1 = y1.clamp(0, max_y);
        let cy2 = y2.clamp(0, max_y);
        if cx1 > cx2 || cy1 > cy2 {
            return;
        }

        let ux1 = cx1 as usize;
        let ux2 = cx2 as usize;
        let uy1 = cy1 as usize;
        let uy2 = cy2 as usize;

        if ux1 == 0 && ux2 + 1 == r.plane.i_visible_pitch && pitch == r.plane.i_visible_pitch {
            let start = pitch * uy1;
            let count = pitch * (uy2 - uy1 + 1);
            let end = start.saturating_add(count).min(r.plane.p_pixels.len());
            if start < end {
                r.plane.p_pixels[start..end].fill(color);
            }
        } else {
            let row_len = ux2 - ux1 + 1;
            for y in uy1..=uy2 {
                let start = ux1 + pitch * y;
                let end = start.saturating_add(row_len).min(r.plane.p_pixels.len());
                if start < end {
                    r.plane.p_pixels[start..end].fill(color);
                }
            }
        }
    } else {
        draw_rect(r, STYLE_FILLED, color, x1, y1, x1, y2);
        draw_rect(r, STYLE_FILLED, color, x2, y1, x2, y2);
        draw_rect(r, STYLE_FILLED, color, x1, y1, x2, y1);
        draw_rect(r, STYLE_FILLED, color, x1, y2, x2, y2);
    }
}

/// Draws a triangle at the given position in `r` (`DrawTriangle`).
///
/// It may be filled (`fill == STYLE_FILLED`) or empty (`fill == STYLE_EMPTY`).
pub fn draw_triangle(
    r: &mut SubpictureRegion,
    fill: i32,
    color: u8,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
) {
    let mid = y1 + (y2 - y1) / 2;
    let b_swap = x1 > x2;

    for y in y1..=mid {
        let h = y - y1;
        if fill == STYLE_FILLED {
            let w = if b_swap {
                (x1 - h).max(x2)
            } else {
                (x1 + h).min(x2)
            };
            let (rx1, rx2) = if b_swap { (w, x1) } else { (x1, w) };
            draw_rect(r, STYLE_FILLED, color, rx1, y, rx2, y);
            draw_rect(r, STYLE_FILLED, color, rx1, y2 - h, rx2, y2 - h);
        } else {
            let tip_x = x1 + if b_swap { -h } else { h };
            set_pixel(r, x1, y, color);
            set_pixel(r, tip_x, y, color);
            set_pixel(r, x1, y2 - h, color);
            set_pixel(r, tip_x, y2 - h, color);
        }
    }
}

/// Creates a palettized YUVP subpicture region at `(x, y)` with dimensions `(width, height)` (`OSDRegion`).
pub fn osd_region(x: i32, y: i32, width: u32, height: u32) -> Option<SubpictureRegion> {
    if width == 0 || height == 0 {
        return None;
    }

    let mut palette = VideoPalette::default();
    set_palette_color(&mut palette, COL_WHITE as usize, 0xffffff, STYLE_ALPHA_OPAQUE);
    set_palette_color(&mut palette, COL_TRANSPARENT as usize, 0xffffff, STYLE_ALPHA_TRANSPARENT);
    set_palette_color(&mut palette, COL_FILL as usize, RGB_FILL, 0xA0);
    set_palette_color(&mut palette, COL_FILL_SHADE as usize, RGB_FILL, 0x25);
    palette.i_entries = 4;

    let mut fmt = VideoFormat::init(VLC_CODEC_YUVP);
    fmt.i_width = width;
    fmt.i_visible_width = width;
    fmt.i_height = height;
    fmt.i_visible_height = height;
    fmt.i_sar = VlcRational::new(1, 1);
    fmt.palette = Some(palette);

    let mut region = SubpictureRegion::new(fmt);
    region.i_x = x;
    region.i_y = y;

    Some(region)
}

/// Creates the region for an OSD slider (`OSDSlider`).
///
/// Supported types: [`VlcOsdWidgetType::HorSlider`] and [`VlcOsdWidgetType::VertSlider`].
pub fn osd_slider(
    widget_type: VlcOsdWidgetType,
    position: i32,
    visible_width: u32,
    visible_height: u32,
) -> Option<SubpictureRegion> {
    let size = visible_width.max(visible_height);
    let margin = (f64::from(size) * SLIDER_MARGIN_BASE) as u32;
    let margin_bottom = (f64::from(margin) * 0.2) as u32;
    let margin_right = (f64::from(margin) * 0.5) as u32;
    let i_padding = 1.0_f64.min(f64::from(size) * 0.25) as u32;

    let (x, y, width, height) = if widget_type == VlcOsdWidgetType::HorSlider {
        let width = (i64::from(visible_width) - 2 * i64::from(margin)).max(1) as u32;
        let height = (f64::from(visible_height) * 0.01).max(1.0) as u32;
        let x = margin.min(visible_width.saturating_sub(width));
        let y = (i64::from(visible_height) - i64::from(margin_bottom)).max(0) as u32;
        (x, y, width, height)
    } else {
        let width = (f64::from(visible_width) * 0.010).max(1.0) as u32;
        let height = (i64::from(visible_height) - 2 * i64::from(margin)).max(1) as u32;
        let x = (i64::from(visible_width) - i64::from(margin_right)).max(0) as u32;
        let y = margin.min(visible_height.saturating_sub(height));
        (x, y, width, height)
    };

    if width < 1 + 2 * i_padding || height < 1 + 2 * i_padding {
        return None;
    }

    let mut r = osd_region(x as i32, y as i32, width, height)?;

    let i_pad = i_padding as i32;
    let w_i32 = width as i32;
    let h_i32 = height as i32;
    let pos = position.clamp(0, 100);

    let pos_x = i_pad;
    let pos_yend = h_i32 - 1 - i_pad;

    let (pos_y, pos_xend) = if widget_type == VlcOsdWidgetType::HorSlider {
        (i_pad, pos_x + (w_i32 - 2 * i_pad) * pos / 100)
    } else {
        (h_i32 - (h_i32 - 2 * i_pad) * pos / 100, w_i32 - 1 - i_pad)
    };

    // One full fill is faster than drawing outline.
    draw_rect(&mut r, STYLE_FILLED, COL_FILL_SHADE, 0, 0, w_i32 - 1, h_i32 - 1);
    draw_rect(&mut r, STYLE_FILLED, COL_FILL, pos_x, pos_y, pos_xend, pos_yend);

    Some(r)
}

/// Creates the region for an OSD icon (`OSDIcon`).
///
/// Supported types: [`VlcOsdWidgetType::PlayIcon`], [`VlcOsdWidgetType::PauseIcon`],
/// [`VlcOsdWidgetType::SpeakerIcon`], and [`VlcOsdWidgetType::MuteIcon`].
pub fn osd_icon(
    widget_type: VlcOsdWidgetType,
    visible_width: u32,
    visible_height: u32,
) -> Option<SubpictureRegion> {
    const SIZE_RATIO: u32 = 20;
    const MARGIN_RATIO: u32 = 14;

    let size = visible_width.max(visible_height);
    if size < SIZE_RATIO {
        return None;
    }

    let width = size / SIZE_RATIO;
    let height = width;
    let margin = size / MARGIN_RATIO;
    let x = visible_width as i32 - margin as i32 - width as i32;
    let y = margin as i32;

    let mut r = osd_region(
        x.max(0),
        y.min(visible_height as i32 - height as i32),
        width,
        height,
    )?;

    let w_i32 = width as i32;
    let h_i32 = height as i32;
    draw_rect(&mut r, STYLE_FILLED, COL_TRANSPARENT, 0, 0, w_i32 - 1, h_i32 - 1);

    match widget_type {
        VlcOsdWidgetType::PauseIcon => {
            let bar_width = w_i32 / 3;
            draw_rect(&mut r, STYLE_FILLED, COL_WHITE, 0, 0, bar_width - 1, h_i32 - 1);
            draw_rect(
                &mut r,
                STYLE_FILLED,
                COL_WHITE,
                w_i32 - bar_width,
                0,
                w_i32 - 1,
                h_i32 - 1,
            );
        }
        VlcOsdWidgetType::PlayIcon => {
            let mid = h_i32 >> 1;
            let delta = (w_i32 - mid) >> 1;
            let y2 = ((h_i32 - 1) >> 1) * 2;
            draw_triangle(&mut r, STYLE_FILLED, COL_WHITE, delta, 0, w_i32 - delta, y2);
        }
        _ => {
            let mid = h_i32 >> 1;
            let delta = (w_i32 - mid) >> 1;
            let y2 = ((h_i32 - 1) >> 1) * 2;
            draw_rect(
                &mut r,
                STYLE_FILLED,
                COL_WHITE,
                delta,
                mid / 2,
                w_i32 - delta,
                h_i32 - 1 - mid / 2,
            );
            draw_triangle(&mut r, STYLE_FILLED, COL_WHITE, w_i32 - delta, 0, delta, y2);
            if widget_type == VlcOsdWidgetType::MuteIcon {
                for y1 in 0..h_i32 {
                    draw_rect(
                        &mut r,
                        STYLE_FILLED,
                        COL_FILL,
                        y1,
                        y1,
                        (y1 + delta).min(w_i32 - 1),
                        y1,
                    );
                }
            }
        }
    }

    Some(r)
}

/// Rebuilds the OSD widget subpicture region for the current display size (`OSDWidgetUpdate`).
pub fn osd_widget_update(subpic: &mut Subpicture, cfg: &SpuUpdaterConfiguration) {
    subpic.regions.clear();
    subpic.i_original_picture_width = cfg.display_width;
    subpic.i_original_picture_height = cfg.display_height;

    let sys = subpic.updater_sys;
    let region = match sys.widget_type {
        VlcOsdWidgetType::HorSlider | VlcOsdWidgetType::VertSlider => {
            osd_slider(sys.widget_type, sys.value, cfg.display_width, cfg.display_height)
        }
        _ => osd_icon(sys.widget_type, cfg.display_width, cfg.display_height),
    };

    if let Some(mut r) = region {
        r.b_absolute = true;
        r.b_in_window = true;
        subpic.regions.push(r);
    }
}

/// Creates and submits an OSD widget subpicture if OSD is enabled (`OSDWidget`).
pub fn osd_widget<H: VoutOsdHost + ?Sized>(
    vout: &mut H,
    channel: i32,
    widget_type: VlcOsdWidgetType,
    mut position: i32,
) {
    if !vout.osd_enabled() {
        return;
    }

    if matches!(
        widget_type,
        VlcOsdWidgetType::HorSlider | VlcOsdWidgetType::VertSlider
    ) {
        position = position.clamp(0, 100);
    }

    let sys = OsdWidgetSys {
        widget_type,
        value: position,
    };
    let mut subpic = Subpicture::new(sys);
    subpic.i_channel = channel;
    subpic.i_start = vout.tick_now();
    subpic.i_stop = subpic.i_start + vlc_tick_from_ms(OSD_WIDGET_DURATION_MS);
    subpic.b_ephemer = true;
    subpic.b_fade = true;

    vout.put_subpicture(subpic);
}

/// Displays a slider on the video output (`vout_OSDSlider`).
pub fn vout_osd_slider<H: VoutOsdHost + ?Sized>(
    vout: &mut H,
    channel: i32,
    position: i32,
    widget_type: VlcOsdWidgetType,
) {
    osd_widget(vout, channel, widget_type, position);
}

/// Displays an icon on the video output (`vout_OSDIcon`).
pub fn vout_osd_icon<H: VoutOsdHost + ?Sized>(
    vout: &mut H,
    channel: i32,
    widget_type: VlcOsdWidgetType,
) {
    osd_widget(vout, channel, widget_type, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_hex_to_yuv_matches_bt601() {
        let region = osd_region(10, 20, 32, 16).expect("non-zero region must allocate");
        let palette = region.fmt.palette.expect("YUVP region has palette");
        assert_eq!(palette.i_entries, 4);
        assert_eq!(palette.palette[COL_WHITE as usize], [235, 128, 128, STYLE_ALPHA_OPAQUE]);
        assert_eq!(
            palette.palette[COL_TRANSPARENT as usize],
            [235, 128, 128, STYLE_ALPHA_TRANSPARENT]
        );
        assert_eq!(palette.palette[COL_FILL as usize], [148, 51, 183, 0xA0]);
        assert_eq!(palette.palette[COL_FILL_SHADE as usize], [148, 51, 183, 0x25]);
        assert_eq!(region.fmt.i_chroma, VLC_CODEC_YUVP);
        assert!(osd_region(0, 0, 0, 10).is_none());
        assert!(osd_region(0, 0, 10, 0).is_none());
    }

    #[test]
    fn slider_geometry_and_fill() {
        // 1920x1080 horizontal slider at 50%
        let hor = osd_slider(VlcOsdWidgetType::HorSlider, 50, 1920, 1080)
            .expect("1080p horizontal slider should build");
        assert_eq!(hor.fmt.i_width, 1536); // 1920 - 2 * 192
        assert_eq!(hor.fmt.i_height, 10); // 1080 * 0.01
        assert_eq!(hor.i_x, 192);
        assert_eq!(hor.i_y, 1042); // 1080 - floor(192 * 0.2) = 1080 - 38
        // Top-left corner (0,0) is shaded border; interior filled at (1, 1)
        assert_eq!(hor.plane.p_pixels[0], COL_FILL_SHADE);
        assert_eq!(hor.plane.p_pixels[1 + hor.plane.i_pitch], COL_FILL);

        // 1920x1080 vertical slider at 0% should only contain shade
        let vert_empty = osd_slider(VlcOsdWidgetType::VertSlider, 0, 1920, 1080)
            .expect("1080p vertical slider should build");
        assert_eq!(vert_empty.fmt.i_width, 19);
        assert_eq!(vert_empty.fmt.i_height, 696); // 1080 - 2 * 192
        assert!(vert_empty.plane.p_pixels.iter().all(|&p| p == COL_FILL_SHADE));

        // Too small display returns None
        assert!(osd_slider(VlcOsdWidgetType::HorSlider, 50, 10, 10).is_none());
    }

    #[test]
    fn icons_render_expected_pixels() {
        // Too small display returns None
        assert!(osd_icon(VlcOsdWidgetType::PlayIcon, 19, 10).is_none());

        let pause = osd_icon(VlcOsdWidgetType::PauseIcon, 1920, 1080)
            .expect("1080p pause icon should build");
        let w = pause.fmt.i_width as usize;
        assert_eq!(w, 96);
        assert_eq!(pause.fmt.i_height, 96);
        // Left bar, middle transparent gap, right bar
        assert_eq!(pause.plane.p_pixels[0], COL_WHITE);
        assert_eq!(pause.plane.p_pixels[w / 2], COL_TRANSPARENT);
        assert_eq!(pause.plane.p_pixels[w - 1], COL_WHITE);

        let mute = osd_icon(VlcOsdWidgetType::MuteIcon, 1920, 1080)
            .expect("1080p mute icon should build");
        // Diagonal slash uses COL_FILL
        assert_eq!(mute.plane.p_pixels[0], COL_FILL);
    }

    #[test]
    fn vout_osd_submission_and_updater() {
        let mut vout = VoutOsdState {
            osd_enabled: false,
            current_tick: 5_000_000,
            subpictures: Vec::new(),
        };
        vout_osd_slider(&mut vout, 1, 75, VlcOsdWidgetType::HorSlider);
        assert!(vout.subpictures.is_empty());

        vout.osd_enabled = true;
        vout_osd_slider(&mut vout, 2, 150, VlcOsdWidgetType::HorSlider);
        vout_osd_icon(&mut vout, 3, VlcOsdWidgetType::PlayIcon);
        assert_eq!(vout.subpictures.len(), 2);

        let slider_spu = &mut vout.subpictures[0];
        assert_eq!(slider_spu.i_channel, 2);
        assert_eq!(slider_spu.updater_sys.value, 100); // clipped to [0, 100]
        assert_eq!(slider_spu.i_start, 5_000_000);
        assert_eq!(slider_spu.i_stop, 6_200_000);
        assert!(slider_spu.b_ephemer);
        assert!(slider_spu.b_fade);

        let cfg = SpuUpdaterConfiguration {
            display_width: 1280,
            display_height: 720,
        };
        osd_widget_update(slider_spu, &cfg);
        assert_eq!(slider_spu.i_original_picture_width, 1280);
        assert_eq!(slider_spu.i_original_picture_height, 720);
        assert_eq!(slider_spu.regions.len(), 1);
        assert!(slider_spu.regions[0].b_absolute);
        assert!(slider_spu.regions[0].b_in_window);

        let icon_spu = &mut vout.subpictures[1];
        osd_widget_update(icon_spu, &cfg);
        assert_eq!(icon_spu.regions.len(), 1);
    }
}
