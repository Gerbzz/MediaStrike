//! Pure-Rust port of `videolan/vlc` `modules/access/screen/mac.c`
//! ("Screen capture module for the Mac").
//!
//! Upstream provenance:
//! - File: `modules/access/screen/mac.c` (paired with `modules/access/screen/screen.h`)
//! - Copyright (C) 2004 - 2013 VLC authors and VideoLAN
//! - Authors: FUJISAWA Tooru, Derk-Jan Hartman, Pierre d'Herbemont, Felix Paul Kühne
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module preserves the CoreGraphics display selection, subscreen tracking
//! (`FollowMouse`), XRGB (`RV32`) format setup, offscreen bitmap compositing,
//! and cursor hotspot coordinate conversion in 100% safe, self-contained Rust.

use crate::prelude::*;

/// VLC variable name for selecting a specific macOS `CGDirectDisplayID`.
pub const VAR_SCREEN_DISPLAY_ID: &str = "screen-display-id";

/// VLC variable name for selecting a 1-based screen index.
pub const VAR_SCREEN_INDEX: &str = "screen-index";

/// VLC variable name for capture frame rate in frames per second.
pub const VAR_SCREEN_FPS: &str = "screen-fps";

/// Default frame rate used by VLC's macOS screen module (`SCREEN_FPS`).
pub const DEFAULT_SCREEN_FPS: f32 = 5.0;

/// Fixed frame rate denominator matching `p_sys->fmt.video.i_frame_rate_base = 1000`.
pub const SCREEN_FRAME_RATE_BASE: u32 = 1000;

/// `VLC_CODEC_XRGB` (`VLC_FOURCC('R', 'V', '3', '2')`) from `include/vlc_fourcc.h`.
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");

/// Default CoreGraphics main display identifier (`kCGDirectMainDisplay` fallback).
pub const K_CG_DIRECT_MAIN_DISPLAY: CgDirectDisplayId = 0;

/// CoreGraphics registered cursor identifier passed to `CGSCreateRegisteredCursorImage`.
pub const GLOBAL_CURRENT_CURSOR_NAME: &str = "com.apple.coregraphics.GlobalCurrent";

/// Bytes per pixel for 32-bit `kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little`.
pub const BYTES_PER_PIXEL: usize = 4;

/// CoreGraphics display identifier (`CGDirectDisplayID`).
pub type CgDirectDisplayId = u32;

/// 2D point (`CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgPoint {
    pub x: f64,
    pub y: f64,
}

impl CgPoint {
    /// Creates a new `CgPoint`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D dimensions (`CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgSize {
    pub width: f64,
    pub height: f64,
}

impl CgSize {
    /// Creates a new `CgSize`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Axis-aligned rectangle (`CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgRect {
    pub origin: CgPoint,
    pub size: CgSize,
}

impl CgRect {
    /// Creates a new `CgRect` (`CGRectMake`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: CgPoint::new(x, y),
            size: CgSize::new(width, height),
        }
    }
}

/// Elementary video format properties populated by `screen_InitCapture`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenVideoFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl Default for ScreenVideoFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VLC_CODEC_XRGB,
            chroma: VLC_CODEC_XRGB,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: SCREEN_FRAME_RATE_BASE,
        }
    }
}

/// Captured pixel buffer in 32-bit little-endian premultiplied BGRA/XRGB layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    /// Creates a zero-initialized `RgbaImage` of the requested dimensions.
    pub fn new_zeroed(width: u32, height: u32) -> VlcResult<Self> {
        let len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(BYTES_PER_PIXEL))
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            pixels: vec![0u8; len],
        })
    }

    /// Creates an `RgbaImage` from a raw pixel buffer, validating byte length.
    pub fn from_pixels(width: u32, height: u32, pixels: Vec<u8>) -> VlcResult<Self> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(BYTES_PER_PIXEL))
            .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".into()))?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} bytes for {width}x{height} image, got {}",
                pixels.len()
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }
}

/// Cursor image and hotspot returned by `CGSCreateRegisteredCursorImage`.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorCapture {
    pub image: RgbaImage,
    pub hotspot: CgPoint,
}

/// Demux configuration matching `demux_sys_t` and VLC module variables read in `mac.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenConfig {
    pub display_id: u32,
    pub screen_index: u32,
    pub fps: f32,
    pub follow_mouse: bool,
    pub top: u32,
    pub left: u32,
    pub subscreen_width: u32,
    pub subscreen_height: u32,
}

impl Default for ScreenConfig {
    fn default() -> Self {
        Self {
            display_id: 0,
            screen_index: 0,
            fps: DEFAULT_SCREEN_FPS,
            follow_mouse: false,
            top: 0,
            left: 0,
            subscreen_width: 0,
            subscreen_height: 0,
        }
    }
}

/// Demux-level screen state mirroring `demux_sys_t` in `modules/access/screen/screen.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct DemuxSys {
    pub fmt: ScreenVideoFormat,
    pub fps: f32,
    pub follow_mouse: bool,
    pub screen_height: u32,
    pub screen_width: u32,
    pub top: u32,
    pub left: u32,
    pub height: u32,
    pub width: u32,
}

impl DemuxSys {
    /// Constructs a `DemuxSys` from `ScreenConfig`.
    pub fn from_config(config: &ScreenConfig) -> Self {
        Self {
            fmt: ScreenVideoFormat::default(),
            fps: config.fps,
            follow_mouse: config.follow_mouse,
            screen_height: 0,
            screen_width: 0,
            top: config.top,
            left: config.left,
            height: config.subscreen_height,
            width: config.subscreen_width,
        }
    }
}

/// Platform-private capture state mirroring `screen_data_t` in `mac.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenData {
    pub p_block: Option<VlcFrame>,
    pub width: i32,
    pub height: i32,
    pub screen_top: i32,
    pub screen_left: i32,
    pub screen_width: i32,
    pub screen_height: i32,
    pub rate: f32,
    pub display_id: CgDirectDisplayId,
    pub has_offscreen_context: bool,
    pub offscreen_rect: CgRect,
    pub offscreen_bitmap: Vec<u8>,
    pub offscreen_bitmap_size: usize,
}

/// Abstraction over macOS CoreGraphics / Quartz / CoreGraphicsServices APIs used by `mac.c`.
pub trait MacDisplayBackend {
    /// Returns the main display ID (`kCGDirectMainDisplay`).
    fn main_display_id(&self) -> CgDirectDisplayId;

    /// Returns online display IDs (`CGGetOnlineDisplayList`).
    fn online_display_list(&self) -> VlcResult<Vec<CgDirectDisplayId>>;

    /// Returns display bounds in global display coordinates (`CGDisplayBounds`).
    fn display_bounds(&self, display_id: CgDirectDisplayId) -> VlcResult<CgRect>;

    /// Returns the current global cursor position (`CGEventCreate` + `CGEventGetLocation`).
    fn cursor_location(&self) -> VlcResult<CgPoint>;

    /// Captures a display sub-rectangle (`CGDisplayCreateImageForRect`).
    ///
    /// Returning `Ok(None)` models a `NULL` `CGImageRef` ("no image!").
    fn capture_display_image(
        &self,
        display_id: CgDirectDisplayId,
        rect: CgRect,
    ) -> VlcResult<Option<RgbaImage>>;

    /// Returns the current connection ID (`CGSMainConnectionID`).
    fn main_connection_id(&self) -> i32;

    /// Returns the current registered cursor image and hotspot (`CGSCreateRegisteredCursorImage`).
    fn registered_cursor_image(
        &self,
        connection_id: i32,
        cursor_name: &str,
    ) -> VlcResult<Option<CursorCapture>>;
}

/// Active macOS screen capture session combining `DemuxSys`, `ScreenData`, and backend.
#[derive(Debug)]
pub struct MacScreenCapture<B: MacDisplayBackend> {
    pub sys: DemuxSys,
    pub data: ScreenData,
    pub backend: B,
    closed: bool,
}

impl<B: MacDisplayBackend> MacScreenCapture<B> {
    /// Initializes a screen capture session (`screen_InitCapture`).
    pub fn init(config: &ScreenConfig, backend: B) -> VlcResult<Self> {
        screen_init_capture(config, backend)
    }

    /// Captures one composited video frame (`screen_Capture`).
    pub fn capture(&mut self) -> VlcResult<Option<VlcFrame>> {
        if self.closed {
            return Err(VlcError::Generic("capture session already closed".into()));
        }
        screen_capture(&mut self.sys, &mut self.data, &self.backend)
    }

    /// Releases capture resources (`screen_CloseCapture`).
    pub fn close(&mut self) {
        screen_close_capture(&mut self.data);
        self.closed = true;
    }

    /// Returns whether the capture session has been explicitly closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

/// Ports `FollowMouse` from `modules/access/screen/screen.c` (invoked by `mac.c` under `SCREEN_SUBSCREEN`).
pub fn follow_mouse(sys: &mut DemuxSys, cursor_x: i32, cursor_y: i32) {
    let half_w = (sys.width / 2) as i32;
    let x = (cursor_x - half_w).max(0) as u32;
    sys.left = x.min(sys.screen_width.saturating_sub(sys.width));

    let half_h = (sys.height / 2) as i32;
    let y = (cursor_y - half_h).max(0) as u32;
    sys.top = y.min(sys.screen_height.saturating_sub(sys.height));
}

/// Ports `screen_InitCapture` from `modules/access/screen/mac.c`.
pub fn screen_init_capture<B: MacDisplayBackend>(
    config: &ScreenConfig,
    backend: B,
) -> VlcResult<MacScreenCapture<B>> {
    let mut sys = DemuxSys::from_config(config);
    let mut display_id = backend.main_display_id();
    let rate = config.fps;

    if let Ok(ids) = backend.online_display_list() {
        if config.display_id > 0 {
            for &id in &ids {
                if id == config.display_id {
                    display_id = id;
                    break;
                }
            }
        } else if config.screen_index > 0 && (config.screen_index as usize) <= ids.len() {
            display_id = ids[(config.screen_index - 1) as usize];
        }
    }

    let rect = backend.display_bounds(display_id)?;
    let screen_left = rect.origin.x as i32;
    let screen_top = rect.origin.y as i32;
    let screen_width = rect.size.width.max(0.0) as i32;
    let screen_height = rect.size.height.max(0.0) as i32;

    let (width, height) = if sys.width > 0 && sys.height > 0 {
        (sys.width as i32, sys.height as i32)
    } else {
        (screen_width, screen_height)
    };

    sys.screen_width = screen_width.max(0) as u32;
    sys.screen_height = screen_height.max(0) as u32;
    if sys.width == 0 || sys.height == 0 {
        sys.width = sys.screen_width;
        sys.height = sys.screen_height;
    }

    let fmt_width = rect.size.width.max(0.0) as u32;
    let fmt_height = rect.size.height.max(0.0) as u32;
    let frame_rate = if rate.is_finite() && rate > 0.0 {
        (1000.0 * rate) as u32
    } else {
        0
    };

    sys.fmt = ScreenVideoFormat {
        category: EsCategory::Video,
        codec: VLC_CODEC_XRGB,
        chroma: VLC_CODEC_XRGB,
        width: fmt_width,
        height: fmt_height,
        visible_width: fmt_width,
        visible_height: fmt_height,
        sar_num: 1,
        sar_den: 1,
        frame_rate,
        frame_rate_base: SCREEN_FRAME_RATE_BASE,
    };

    let data = ScreenData {
        p_block: None,
        width,
        height,
        screen_top,
        screen_left,
        screen_width,
        screen_height,
        rate,
        display_id,
        has_offscreen_context: false,
        offscreen_rect: CgRect::default(),
        offscreen_bitmap: Vec::new(),
        offscreen_bitmap_size: 0,
    };

    Ok(MacScreenCapture {
        sys,
        data,
        backend,
        closed: false,
    })
}

/// Ports `screen_CloseCapture` from `modules/access/screen/mac.c`.
pub fn screen_close_capture(data: &mut ScreenData) {
    data.has_offscreen_context = false;
    data.offscreen_rect = CgRect::default();
    data.offscreen_bitmap.clear();
    data.offscreen_bitmap.shrink_to_fit();
    data.offscreen_bitmap_size = 0;
    data.p_block = None;
}

/// Computes the CoreGraphics bottom-left cursor rectangle from `mac.c`.
pub fn compute_cursor_rect(
    cursor_pos: CgPoint,
    subscreen_left: u32,
    subscreen_top: u32,
    offscreen_height: f64,
    cursor_width: f64,
    cursor_height: f64,
    hotspot: CgPoint,
) -> CgRect {
    let origin_x = cursor_pos.x - f64::from(subscreen_left) - hotspot.x;
    let origin_y = offscreen_height
        - (cursor_pos.y + cursor_height - f64::from(subscreen_top) - hotspot.y);
    CgRect::new(origin_x, origin_y, cursor_width, cursor_height)
}

/// Ports `screen_Capture` from `modules/access/screen/mac.c`.
pub fn screen_capture<B: MacDisplayBackend>(
    sys: &mut DemuxSys,
    data: &mut ScreenData,
    backend: &B,
) -> VlcResult<Option<VlcFrame>> {
    let mut cursor_pos = backend.cursor_location()?;
    cursor_pos.x -= f64::from(data.screen_left);
    cursor_pos.y -= f64::from(data.screen_top);

    if sys.follow_mouse {
        follow_mouse(sys, cursor_pos.x as i32, cursor_pos.y as i32);
    }

    let capture_rect = CgRect::new(
        f64::from(sys.left),
        f64::from(sys.top),
        f64::from(data.width.max(0)),
        f64::from(data.height.max(0)),
    );

    let Some(image) = backend.capture_display_image(data.display_id, capture_rect)? else {
        return Ok(None);
    };

    if !data.has_offscreen_context {
        let offscreen_size = (sys.fmt.width as usize)
            .checked_mul(sys.fmt.height as usize)
            .and_then(|n| n.checked_mul(BYTES_PER_PIXEL))
            .ok_or(VlcError::NoMem)?;

        data.offscreen_bitmap_size = offscreen_size;
        data.offscreen_bitmap = vec![0u8; offscreen_size];
        data.offscreen_rect =
            CgRect::new(0.0, 0.0, f64::from(sys.fmt.width), f64::from(sys.fmt.height));
        data.has_offscreen_context = true;
    }

    let dst_w = sys.fmt.width as usize;
    let dst_h = sys.fmt.height as usize;

    // Draw captured screen image into offscreen bitmap (`CGContextDrawImage`).
    data.offscreen_bitmap.fill(0);
    blit_image_top_down(
        &mut data.offscreen_bitmap,
        dst_w,
        dst_h,
        &image,
        0,
        0,
        false,
    );

    // Fetch cursor image (`CGSCreateRegisteredCursorImage`) and composite over screen.
    let cid = backend.main_connection_id();
    if let Some(cursor) = backend.registered_cursor_image(cid, GLOBAL_CURRENT_CURSOR_NAME)? {
        let cw = f64::from(cursor.image.width);
        let ch = f64::from(cursor.image.height);
        let cursor_rect = compute_cursor_rect(
            cursor_pos,
            sys.left,
            sys.top,
            data.offscreen_rect.size.height,
            cw,
            ch,
            cursor.hotspot,
        );

        // Convert CoreGraphics bottom-left origin.y to top-down bitmap row index.
        let top_y = (data.offscreen_rect.size.height - (cursor_rect.origin.y + cursor_rect.size.height))
            .round() as isize;
        let left_x = cursor_rect.origin.x.round() as isize;

        blit_image_top_down(
            &mut data.offscreen_bitmap,
            dst_w,
            dst_h,
            &cursor.image,
            left_x,
            top_y,
            true,
        );
    }

    Ok(Some(VlcFrame::new(data.offscreen_bitmap.clone())))
}

/// Blits or premultiplied-alpha-composites `src` into `dst` (little-endian BGRA/XRGB).
fn blit_image_top_down(
    dst: &mut [u8],
    dst_w: usize,
    dst_h: usize,
    src: &RgbaImage,
    dst_x: isize,
    dst_y: isize,
    alpha_blend: bool,
) {
    let src_w = src.width as isize;
    let src_h = src.height as isize;
    if dst_w == 0 || dst_h == 0 || src_w <= 0 || src_h <= 0 {
        return;
    }

    let dst_w_i = dst_w as isize;
    let dst_h_i = dst_h as isize;

    let x_start = dst_x.max(0);
    let y_start = dst_y.max(0);
    let x_end = (dst_x + src_w).min(dst_w_i);
    let y_end = (dst_y + src_h).min(dst_h_i);

    if x_start >= x_end || y_start >= y_end {
        return;
    }

    for dy in y_start..y_end {
        let sy = (dy - dst_y) as usize;
        for dx in x_start..x_end {
            let sx = (dx - dst_x) as usize;
            let src_idx = (sy * (src.width as usize) + sx) * BYTES_PER_PIXEL;
            let dst_idx = ((dy as usize) * dst_w + (dx as usize)) * BYTES_PER_PIXEL;

            if !alpha_blend {
                dst[dst_idx..dst_idx + BYTES_PER_PIXEL]
                    .copy_from_slice(&src.pixels[src_idx..src_idx + BYTES_PER_PIXEL]);
            } else {
                let sb = u16::from(src.pixels[src_idx]);
                let sg = u16::from(src.pixels[src_idx + 1]);
                let sr = u16::from(src.pixels[src_idx + 2]);
                let sa = u16::from(src.pixels[src_idx + 3]);

                if sa == 255 {
                    dst[dst_idx..dst_idx + BYTES_PER_PIXEL]
                        .copy_from_slice(&src.pixels[src_idx..src_idx + BYTES_PER_PIXEL]);
                } else if sa > 0 {
                    let inv_a = 255 - sa;
                    let db = u16::from(dst[dst_idx]);
                    let dg = u16::from(dst[dst_idx + 1]);
                    let dr = u16::from(dst[dst_idx + 2]);
                    let da = u16::from(dst[dst_idx + 3]);

                    dst[dst_idx] = (sb + (db * inv_a + 127) / 255).min(255) as u8;
                    dst[dst_idx + 1] = (sg + (dg * inv_a + 127) / 255).min(255) as u8;
                    dst[dst_idx + 2] = (sr + (dr * inv_a + 127) / 255).min(255) as u8;
                    dst[dst_idx + 3] = (sa + (da * inv_a + 127) / 255).min(255) as u8;
                }
            }
        }
    }
}

/// Deterministic in-memory mock implementation of [`MacDisplayBackend`] for testing and headless execution.
#[derive(Debug, Clone)]
pub struct VirtualMacDisplayBackend {
    pub main_display: CgDirectDisplayId,
    pub displays: Vec<(CgDirectDisplayId, CgRect, RgbaImage)>,
    pub cursor_pos: CgPoint,
    pub cursor: Option<CursorCapture>,
    pub connection_id: i32,
}

impl MacDisplayBackend for VirtualMacDisplayBackend {
    fn main_display_id(&self) -> CgDirectDisplayId {
        self.main_display
    }

    fn online_display_list(&self) -> VlcResult<Vec<CgDirectDisplayId>> {
        Ok(self.displays.iter().map(|(id, _, _)| *id).collect())
    }

    fn display_bounds(&self, display_id: CgDirectDisplayId) -> VlcResult<CgRect> {
        self.displays
            .iter()
            .find(|(id, _, _)| *id == display_id)
            .map(|(_, rect, _)| *rect)
            .ok_or_else(|| VlcError::NotFound(format!("display {display_id} not found")))
    }

    fn cursor_location(&self) -> VlcResult<CgPoint> {
        Ok(self.cursor_pos)
    }

    fn capture_display_image(
        &self,
        display_id: CgDirectDisplayId,
        rect: CgRect,
    ) -> VlcResult<Option<RgbaImage>> {
        let Some((_, _, full)) = self.displays.iter().find(|(id, _, _)| *id == display_id) else {
            return Ok(None);
        };
        let rw = rect.size.width.max(0.0) as u32;
        let rh = rect.size.height.max(0.0) as u32;
        if rw == 0 || rh == 0 {
            return Ok(None);
        }
        let mut out = RgbaImage::new_zeroed(rw, rh)?;
        let rx = rect.origin.x.max(0.0) as usize;
        let ry = rect.origin.y.max(0.0) as usize;
        let copy_w = (rw as usize).min((full.width as usize).saturating_sub(rx));
        let copy_h = (rh as usize).min((full.height as usize).saturating_sub(ry));
        for y in 0..copy_h {
            let src_start = ((ry + y) * (full.width as usize) + rx) * BYTES_PER_PIXEL;
            let dst_start = (y * (rw as usize)) * BYTES_PER_PIXEL;
            let bytes = copy_w * BYTES_PER_PIXEL;
            out.pixels[dst_start..dst_start + bytes]
                .copy_from_slice(&full.pixels[src_start..src_start + bytes]);
        }
        Ok(Some(out))
    }

    fn main_connection_id(&self) -> i32 {
        self.connection_id
    }

    fn registered_cursor_image(
        &self,
        _connection_id: i32,
        cursor_name: &str,
    ) -> VlcResult<Option<CursorCapture>> {
        if cursor_name != GLOBAL_CURRENT_CURSOR_NAME {
            return Ok(None);
        }
        Ok(self.cursor.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_solid_image(width: u32, height: u32, bgra: [u8; 4]) -> RgbaImage {
        let mut pixels = Vec::with_capacity((width * height) as usize * BYTES_PER_PIXEL);
        for _ in 0..(width * height) {
            pixels.extend_from_slice(&bgra);
        }
        RgbaImage::from_pixels(width, height, pixels).expect("valid dimensions")
    }

    #[test]
    fn init_selects_display_by_id_or_index_and_configures_xrgb_format() {
        let backend = VirtualMacDisplayBackend {
            main_display: 10,
            displays: vec![
                (10, CgRect::new(0.0, 0.0, 1920.0, 1080.0), make_solid_image(16, 16, [10, 20, 30, 255])),
                (42, CgRect::new(1920.0, 0.0, 1280.0, 720.0), make_solid_image(16, 16, [40, 50, 60, 255])),
            ],
            cursor_pos: CgPoint::new(100.0, 100.0),
            cursor: None,
            connection_id: 1,
        };

        // Explicit display_id takes precedence over screen_index.
        let cfg_by_id = ScreenConfig {
            display_id: 42,
            screen_index: 1,
            fps: 30.0,
            ..ScreenConfig::default()
        };
        let cap_id = MacScreenCapture::init(&cfg_by_id, backend.clone()).expect("init by id");
        assert_eq!(cap_id.data.display_id, 42);
        assert_eq!(cap_id.data.screen_left, 1920);
        assert_eq!(cap_id.sys.fmt.codec, VLC_CODEC_XRGB);
        assert_eq!(cap_id.sys.fmt.width, 1280);
        assert_eq!(cap_id.sys.fmt.height, 720);
        assert_eq!(cap_id.sys.fmt.frame_rate, 30_000);
        assert_eq!(cap_id.sys.fmt.frame_rate_base, 1000);

        // 1-based screen_index selects the 2nd display when display_id == 0.
        let cfg_by_idx = ScreenConfig {
            display_id: 0,
            screen_index: 2,
            fps: 12.5,
            ..ScreenConfig::default()
        };
        let cap_idx = MacScreenCapture::init(&cfg_by_idx, backend).expect("init by index");
        assert_eq!(cap_idx.data.display_id, 42);
        assert_eq!(cap_idx.sys.fmt.frame_rate, 12_500);
    }

    #[test]
    fn capture_composites_cursor_with_hotspot_and_cg_y_flip() {
        // 8x6 screen filled with [10, 20, 30, 255], display offset at (100, 50).
        let screen_img = make_solid_image(8, 6, [10, 20, 30, 255]);
        // 2x2 opaque red cursor ([0, 0, 255, 255]) with hotspot at (1, 1).
        let cursor_img = make_solid_image(2, 2, [0, 0, 255, 255]);
        let backend = VirtualMacDisplayBackend {
            main_display: 1,
            displays: vec![(1, CgRect::new(100.0, 50.0, 8.0, 6.0), screen_img)],
            // Global cursor at (104, 53) -> local (4, 3); hotspot (1, 1) -> top-left at (3, 2).
            cursor_pos: CgPoint::new(104.0, 53.0),
            cursor: Some(CursorCapture {
                image: cursor_img,
                hotspot: CgPoint::new(1.0, 1.0),
            }),
            connection_id: 7,
        };

        let mut cap = MacScreenCapture::init(&ScreenConfig::default(), backend).expect("init");
        let frame = cap.capture().expect("capture ok").expect("frame some");
        assert_eq!(frame.data.len(), 8 * 6 * BYTES_PER_PIXEL);

        // Pixel at (3, 2) must be red from cursor, pixel at (0, 0) remains background.
        let bg_idx = 0;
        let cur_idx = (2 * 8 + 3) * BYTES_PER_PIXEL;
        assert_eq!(&frame.data[bg_idx..bg_idx + 4], &[10, 20, 30, 255]);
        assert_eq!(&frame.data[cur_idx..cur_idx + 4], &[0, 0, 255, 255]);

        cap.close();
        assert!(cap.is_closed());
        assert!(cap.capture().is_err());
    }

    #[test]
    fn follow_mouse_clamps_subscreen_within_display_bounds() {
        let screen_img = make_solid_image(10, 10, [1, 2, 3, 255]);
        let backend = VirtualMacDisplayBackend {
            main_display: 1,
            displays: vec![(1, CgRect::new(0.0, 0.0, 10.0, 10.0), screen_img)],
            cursor_pos: CgPoint::new(9.0, 9.0),
            cursor: None,
            connection_id: 1,
        };
        let cfg = ScreenConfig {
            follow_mouse: true,
            subscreen_width: 4,
            subscreen_height: 4,
            ..ScreenConfig::default()
        };
        let mut cap = MacScreenCapture::init(&cfg, backend).expect("init");
        let _ = cap.capture().expect("capture ok");
        assert_eq!(cap.sys.left, 6);
        assert_eq!(cap.sys.top, 6);

        follow_mouse(&mut cap.sys, 0, 0);
        assert_eq!(cap.sys.left, 0);
        assert_eq!(cap.sys.top, 0);
    }
}
