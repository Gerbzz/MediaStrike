//! Pure-Rust port of `videolan/vlc` `modules/access/screen/win32.c`.
//!
//! Original provenance:
//! - Source: `modules/access/screen/win32.c` (GDI Win32 screen capture module)
//! - Copyright (C) 2004-2011 VLC authors and VideoLAN
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This pure-Rust implementation preserves the GDI screen-capture state machine,
//! chroma/depth selection, DWORD-aligned DIB pitch calculation, multi-monitor
//! virtual-screen coordinate transforms, fragmented capture timing, follow-mouse
//! subscreen clamping, and cursor alpha-blending without `unsafe` or Win32 FFI.

use crate::prelude::*;

// ============================================================================
// Upstream VLC & Win32 GDI Constants
// ============================================================================

/// VLC 15-bit little-endian RGB chroma (`VLC_CODEC_RGB555LE`, Win32 16bpp BI_RGB).
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
/// VLC 24-bit packed RGB chroma (`VLC_CODEC_RGB24`).
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
/// VLC 32-bit BGRX chroma (`VLC_CODEC_BGRX`).
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
/// VLC 32-bit RGBA chroma (`VLC_CODEC_RGBA`, used for mouse cursor surfaces).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Win32 `BITMAPINFOHEADER` uncompressed RGB mode (`BI_RGB`).
pub const BI_RGB: u32 = 0;
/// Win32 `CreateDIBSection` RGB color table mode (`DIB_RGB_COLORS`).
pub const DIB_RGB_COLORS: u32 = 0;
/// Win32 `BitBlt` raster operation: direct source copy (`SRCCOPY`).
pub const SRCCOPY: u32 = 0x00CC_0020;
/// Win32 `BitBlt` flag: include layered windows (`CAPTUREBLT`).
pub const CAPTUREBLT: u32 = 0x4000_0000;

/// Win32 `GetSystemMetrics` index for virtual screen left origin (`SM_XVIRTUALSCREEN`).
pub const SM_XVIRTUALSCREEN: i32 = 76;
/// Win32 `GetSystemMetrics` index for virtual screen top origin (`SM_YVIRTUALSCREEN`).
pub const SM_YVIRTUALSCREEN: i32 = 77;
/// Win32 `GetSystemMetrics` index for virtual screen width (`SM_CXVIRTUALSCREEN`).
pub const SM_CXVIRTUALSCREEN: i32 = 78;
/// Win32 `GetSystemMetrics` index for virtual screen height (`SM_CYVIRTUALSCREEN`).
pub const SM_CYVIRTUALSCREEN: i32 = 79;
/// Win32 `GetDeviceCaps` index for color bits per pixel (`BITSPIXEL`).
pub const BITSPIXEL: i32 = 12;

/// VLC configuration variable name for vertical capture strip height.
pub const VAR_SCREEN_FRAGMENT_SIZE: &str = "screen-fragment-size";

// ============================================================================
// Core Geometry, Format & Win32 DIB Types
// ============================================================================

/// 2D integer point mirroring Win32 `POINT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Srgb,
}

/// Color quantization range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Win32 `BITMAPINFOHEADER` metadata matching `win32.c` `CaptureBlockNew`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BitmapInfoHeader {
    pub bi_size: u32,
    pub bi_width: i32,
    pub bi_height: i32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
    pub bi_x_pels_per_meter: i32,
    pub bi_y_pels_per_meter: i32,
    pub bi_clr_used: u32,
    pub bi_clr_important: u32,
}

impl BitmapInfoHeader {
    /// Byte size of a Win32 `BITMAPINFOHEADER` (`sizeof(BITMAPINFOHEADER)` = 40).
    pub const STRUCT_SIZE: u32 = 40;
}

/// Win32 `BITMAPINFO` wrapper (`bmiHeader`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BitmapInfo {
    pub bmi_header: BitmapInfoHeader,
}

/// Video format description (`video_format_t` subset used by `screen`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ScreenVideoFormat {
    pub chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub sar: VlcRational,
    pub transfer: TransferFunc,
    pub color_range: ColorRange,
}

impl ScreenVideoFormat {
    /// Mirrors `video_format_Setup`.
    pub fn setup(
        &mut self,
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) {
        self.chroma = chroma;
        self.i_width = width;
        self.i_height = height;
        self.i_visible_width = visible_width;
        self.i_visible_height = visible_height;
        self.sar = VlcRational::new(sar_num, sar_den);
    }
}

/// Elementary stream format (`es_format_t` subset used by `screen`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ScreenEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: ScreenVideoFormat,
}

impl ScreenEsFormat {
    /// Mirrors `es_format_Init`.
    pub fn init(&mut self, cat: EsCategory, codec: VlcFourcc) {
        *self = Self {
            cat,
            codec,
            video: ScreenVideoFormat {
                chroma: codec,
                ..ScreenVideoFormat::default()
            },
        };
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: u32,
    pub pixels: Vec<u8>,
}

/// Picture buffer (`picture_t` subset used by `screen` cursor blending).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ScreenPicture {
    pub format: ScreenVideoFormat,
    pub planes: Vec<PicturePlane>,
}

impl ScreenPicture {
    /// Mirrors `picture_Setup` for packed RGB/BGRX/RGBA formats.
    pub fn setup(&mut self, fmt: &ScreenVideoFormat) {
        let bpp = bytes_per_pixel_for_chroma(fmt.chroma);
        let pitch = fmt.i_width as usize * bpp;
        self.format = fmt.clone();
        self.planes = vec![PicturePlane {
            pitch,
            visible_pitch: pitch,
            visible_lines: fmt.i_height,
            pixels: Vec::new(),
        }];
    }

    pub fn plane_count(&self) -> usize {
        self.planes.len()
    }
}

/// Capture operations table mirroring `struct screen_capture_operations`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ScreenCaptureMode {
    Gdi,
}

// ============================================================================
// Pure-Rust GDI Backend Abstraction
// ============================================================================

/// Safe pure-Rust abstraction over the Win32 GDI primitives used by `win32.c`.
pub trait GdiBackend {
    /// Returns `(virtual_x, virtual_y, virtual_width, virtual_height)` from `GetSystemMetrics`.
    fn virtual_screen_metrics(&self) -> (i32, i32, i32, i32);

    /// Returns `GetDeviceCaps(hdc_src, BITSPIXEL)`.
    fn bits_per_pixel(&self) -> VlcResult<i32>;

    /// Returns the current cursor position in Win32 screen coordinates (`GetCursorPos`).
    fn cursor_pos(&self) -> VlcResult<Point>;

    /// Copies a rectangle of pixels into `dst` starting at `(0, dst_y)` (`BitBlt`).
    fn bit_blt(
        &self,
        dst: &mut [u8],
        dst_pitch: usize,
        dst_x: i32,
        dst_y: i32,
        width: i32,
        height: i32,
        src_x: i32,
        src_y: i32,
        rop: u32,
    ) -> VlcResult<()>;
}

/// In-memory virtual desktop surface implementing `GdiBackend` for deterministic pure-Rust execution.
#[derive(Debug, Clone)]
pub struct VirtualGdiSurface {
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: i32,
    pub height: i32,
    pub device_bpp: i32,
    pub cursor: Point,
    pub pixels: Vec<u8>,
    pub bytes_per_pixel: usize,
}

impl VirtualGdiSurface {
    /// Creates a blank virtual desktop surface with given geometry and color depth.
    pub fn new(origin_x: i32, origin_y: i32, width: i32, height: i32, device_bpp: i32) -> Self {
        let effective_bpp = if device_bpp == 8 { 24 } else { device_bpp };
        let bytes_per_pixel = match effective_bpp {
            16 => 2,
            24 => 3,
            32 => 4,
            _ => 4,
        };
        let len = (width.max(0) as usize)
            .saturating_mul(height.max(0) as usize)
            .saturating_mul(bytes_per_pixel);
        Self {
            origin_x,
            origin_y,
            width,
            height,
            device_bpp,
            cursor: Point::default(),
            pixels: vec![0u8; len],
            bytes_per_pixel,
        }
    }
}

impl GdiBackend for VirtualGdiSurface {
    fn virtual_screen_metrics(&self) -> (i32, i32, i32, i32) {
        (self.origin_x, self.origin_y, self.width, self.height)
    }

    fn bits_per_pixel(&self) -> VlcResult<i32> {
        Ok(self.device_bpp)
    }

    fn cursor_pos(&self) -> VlcResult<Point> {
        Ok(self.cursor)
    }

    fn bit_blt(
        &self,
        dst: &mut [u8],
        dst_pitch: usize,
        dst_x: i32,
        dst_y: i32,
        width: i32,
        height: i32,
        src_x: i32,
        src_y: i32,
        rop: u32,
    ) -> VlcResult<()> {
        if rop & SRCCOPY == 0 || width < 0 || height < 0 || dst_x < 0 || dst_y < 0 {
            return Err(VlcError::Generic("error during BitBlt()".to_string()));
        }

        let src_pitch = (self.width.max(0) as usize).saturating_mul(self.bytes_per_pixel);
        for row in 0..height {
            let sy = src_y - self.origin_y + row;
            let dy = dst_y + row;
            if sy < 0 || sy >= self.height || dy < 0 {
                continue;
            }
            let dst_row_start = (dy as usize).saturating_mul(dst_pitch);
            let src_row_start = (sy as usize).saturating_mul(src_pitch);
            for col in 0..width {
                let sx = src_x - self.origin_x + col;
                let dx = dst_x + col;
                if sx < 0 || sx >= self.width || dx < 0 {
                    continue;
                }
                let src_off = src_row_start + (sx as usize) * self.bytes_per_pixel;
                let dst_off = dst_row_start + (dx as usize) * self.bytes_per_pixel;
                if src_off + self.bytes_per_pixel <= self.pixels.len()
                    && dst_off + self.bytes_per_pixel <= dst.len()
                {
                    dst[dst_off..dst_off + self.bytes_per_pixel]
                        .copy_from_slice(&self.pixels[src_off..src_off + self.bytes_per_pixel]);
                }
            }
        }
        Ok(())
    }
}

// ============================================================================
// Screen Capture State (`screen_data_t` and `demux_sys_t`)
// ============================================================================

/// Internal GDI capture state mirroring `screen_data_t`.
#[derive(Debug, Clone, Default)]
pub struct ScreenData {
    pub bmi: BitmapInfo,
    /// Coordinates of the primary display's top-left corner relative to the virtual screen origin.
    pub ptl: Point,
    /// DWORD-aligned scanline stride in bytes.
    pub pitch: usize,
    pub i_fragment_size: i32,
    pub i_fragment: i32,
    pub p_block: Option<VlcFrame>,
    pub has_blend: bool,
    pub active_dc: bool,
}

/// Demuxer state mirroring `demux_sys_t` from `screen.h` / `win32.c`.
#[derive(Debug, Clone)]
pub struct ScreenDemuxSys {
    pub fmt: ScreenEsFormat,
    pub f_fps: f32,
    pub i_next_date: VlcTick,
    pub i_incr: VlcTick,
    pub i_start: VlcTick,

    // SCREEN_SUBSCREEN fields
    pub b_follow_mouse: bool,
    pub i_screen_height: u32,
    pub i_screen_width: u32,
    pub i_top: u32,
    pub i_left: u32,
    pub i_height: u32,
    pub i_width: u32,
    pub subscreen_enabled: bool,

    // SCREEN_MOUSE fields
    pub p_mouse: Option<ScreenPicture>,
    pub dst: ScreenPicture,

    /// Emulates `var_CreateGetInteger(p_demux, "screen-fragment-size")`.
    pub fragment_size_var: i32,

    pub p_data: Option<ScreenData>,
    pub ops: Option<ScreenCaptureMode>,
}

impl Default for ScreenDemuxSys {
    fn default() -> Self {
        Self {
            fmt: ScreenEsFormat::default(),
            f_fps: 1.0,
            i_next_date: VLC_TICK_INVALID,
            i_incr: 0,
            i_start: VLC_TICK_INVALID,
            b_follow_mouse: false,
            i_screen_height: 0,
            i_screen_width: 0,
            i_top: 0,
            i_left: 0,
            i_height: 0,
            i_width: 0,
            subscreen_enabled: true,
            p_mouse: None,
            dst: ScreenPicture::default(),
            fragment_size_var: 0,
            p_data: None,
            ops: None,
        }
    }
}

// ============================================================================
// Pure-Rust Ported Functions from `win32.c`
// ============================================================================

/// Mirrors `vlc_tick_rate_duration(float rate)` from `<vlc_tick.h>`.
pub fn vlc_tick_rate_duration(rate: f32) -> VlcTick {
    if rate <= 0.0 || !rate.is_finite() {
        return 0;
    }
    ((CLOCK_FREQ as f64) / (rate as f64)).round() as VlcTick
}

/// Converts Win32 cursor/screen coordinates (primary display origin) into
/// virtual-screen coordinates (virtual desktop top-left origin).
///
/// Mirrors `FromScreenCoordinates` in `win32.c`.
pub fn from_screen_coordinates(sys: &ScreenDemuxSys, point: &mut Point) -> VlcResult<()> {
    let data = sys.p_data.as_ref().ok_or(VlcError::NoObj)?;
    point.x += data.ptl.x;
    point.y += data.ptl.y;
    Ok(())
}

/// Converts virtual-screen coordinates into Win32 screen coordinates
/// relative to the primary display origin.
///
/// Mirrors `ToScreenCoordinates` in `win32.c`.
pub fn to_screen_coordinates(sys: &ScreenDemuxSys, point: &mut Point) -> VlcResult<()> {
    let data = sys.p_data.as_ref().ok_or(VlcError::NoObj)?;
    point.x -= data.ptl.x;
    point.y -= data.ptl.y;
    Ok(())
}

/// Updates the subscreen capture window `(i_left, i_top)` to stay centered on `(x, y)`
/// within `[0, i_screen_width - i_width]` and `[0, i_screen_height - i_height]`.
///
/// Mirrors `FollowMouse` referenced by `win32.c`.
pub fn follow_mouse(sys: &mut ScreenDemuxSys, x: i32, y: i32) {
    let mut i_x = x - (sys.i_width as i32) / 2;
    if i_x < 0 {
        i_x = 0;
    }
    sys.i_left = (i_x as u32).min(sys.i_screen_width.saturating_sub(sys.i_width));

    let mut i_y = y - (sys.i_height as i32) / 2;
    if i_y < 0 {
        i_y = 0;
    }
    sys.i_top = (i_y as u32).min(sys.i_screen_height.saturating_sub(sys.i_height));
}

/// Initializes GDI screen capture state (`screen_InitCaptureGDI`).
pub fn screen_init_capture_gdi(
    sys: &mut ScreenDemuxSys,
    backend: &dyn GdiBackend,
) -> VlcResult<()> {
    let mut bits_per_pixel = backend.bits_per_pixel()?;

    if bits_per_pixel == 8 {
        // We don't handle 256 color palettes, so let BitBlt() perform the
        // conversion from 256 color palettes for us.
        bits_per_pixel = 24;
    }

    let chroma = match bits_per_pixel {
        16 => VLC_CODEC_RGB555LE, // Yes it is really 15 bits (when using BI_RGB)
        24 => VLC_CODEC_RGB24,
        32 => VLC_CODEC_BGRX,
        other => {
            return Err(VlcError::Generic(format!("unknown screen depth {other}")));
        }
    };

    let (x_virtual, y_virtual, screen_width, screen_height) = backend.virtual_screen_metrics();
    if screen_width <= 0 || screen_height <= 0 {
        return Err(VlcError::Generic(format!(
            "invalid virtual screen dimensions {screen_width}x{screen_height}"
        )));
    }

    let w = screen_width as u32;
    let h = screen_height as u32;

    sys.fmt.init(EsCategory::Video, chroma);
    sys.fmt.video.setup(chroma, w, h, w, h, 1, 1);
    sys.fmt.video.transfer = TransferFunc::Srgb;
    sys.fmt.video.color_range = ColorRange::Full;

    sys.i_screen_width = w;
    sys.i_screen_height = h;
    if sys.i_width == 0 {
        sys.i_width = w;
    }
    if sys.i_height == 0 {
        sys.i_height = h;
    }

    let pitch = (((screen_width as usize * bits_per_pixel as usize) + 31) & !31) >> 3;

    let data = ScreenData {
        bmi: BitmapInfo::default(),
        ptl: Point {
            x: -x_virtual,
            y: -y_virtual,
        },
        pitch,
        i_fragment_size: 0,
        i_fragment: 0,
        p_block: None,
        has_blend: false,
        active_dc: true,
    };

    sys.p_data = Some(data);
    sys.ops = Some(ScreenCaptureMode::Gdi);

    Ok(())
}

/// Releases GDI capture resources (`screen_CloseCapture`).
pub fn screen_close_capture(sys: &mut ScreenDemuxSys) {
    if let Some(mut data) = sys.p_data.take() {
        data.p_block = None;
        data.has_blend = false;
        data.active_dc = false;
    }
    sys.ops = None;
}

/// Allocates a new DIB-backed frame block and initializes `BITMAPINFOHEADER` and
/// fragment timing on first invocation (`CaptureBlockNew`).
pub fn capture_block_new(sys: &mut ScreenDemuxSys) -> VlcResult<VlcFrame> {
    let data = sys.p_data.as_mut().ok_or(VlcError::NoObj)?;
    let width = sys.fmt.video.i_width;
    let height = sys.fmt.video.i_height;
    if width == 0 || height == 0 {
        return Err(VlcError::InvalidArg("zero video dimensions".to_string()));
    }

    if data.bmi.bmi_header.bi_size == 0 {
        let bit_count = ((data.pitch * 8) / width as usize) as u16;
        data.bmi.bmi_header = BitmapInfoHeader {
            bi_size: BitmapInfoHeader::STRUCT_SIZE,
            bi_width: width as i32,
            bi_height: -(height as i32),
            bi_planes: 1,
            bi_bit_count: bit_count,
            bi_compression: BI_RGB,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };

        let i_val = sys.fragment_size_var;
        let h_i32 = height as i32;
        data.i_fragment_size = if i_val > 0 { i_val } else { h_i32 };
        if i_val > h_i32 {
            data.i_fragment_size = h_i32;
        }
        let frag_count = (h_i32 / data.i_fragment_size).max(1);
        sys.f_fps *= frag_count as f32;
        sys.i_incr = vlc_tick_rate_duration(sys.f_fps);
        data.i_fragment = 0;
        data.p_block = None;
    }

    let buffer_size = data
        .pitch
        .checked_mul(height as usize)
        .ok_or(VlcError::NoMem)?;

    Ok(VlcFrame::new(vec![0u8; buffer_size]))
}

/// Blends the RGBA mouse cursor onto the captured frame buffer (`RenderCursor`).
pub fn render_cursor(
    sys: &mut ScreenDemuxSys,
    cursor_x: i32,
    cursor_y: i32,
    dst_pixels: &mut [u8],
) -> VlcResult<()> {
    let pitch = sys.p_data.as_ref().ok_or(VlcError::NoObj)?.pitch;

    if sys.dst.plane_count() == 0 {
        sys.dst.setup(&sys.fmt.video);
    }
    if sys.dst.plane_count() == 0 {
        return Ok(());
    }

    // Bitmaps created by CreateDIBSection have stride rounded up to the nearest DWORD.
    sys.dst.planes[0].pitch = pitch;
    sys.dst.planes[0].visible_pitch = pitch;

    if let Some(data) = sys.p_data.as_mut() {
        data.has_blend = true;
    }

    let Some(mouse) = sys.p_mouse.as_ref() else {
        return Ok(());
    };
    let Some(mouse_plane) = mouse.planes.first() else {
        return Ok(());
    };

    let dst_x0 = if sys.subscreen_enabled {
        cursor_x - sys.i_left as i32
    } else {
        cursor_x
    };
    let dst_y0 = if sys.subscreen_enabled {
        cursor_y - sys.i_top as i32
    } else {
        cursor_y
    };

    blend_rgba_cursor(
        dst_pixels,
        pitch,
        sys.fmt.video.chroma,
        sys.fmt.video.i_width as i32,
        sys.fmt.video.i_height as i32,
        &mouse_plane.pixels,
        mouse_plane.pitch,
        mouse.format.i_width as i32,
        mouse.format.i_height as i32,
        dst_x0,
        dst_y0,
    );

    Ok(())
}

/// Captures one fragment (or full frame when `i_fragment_size == height`) via GDI `BitBlt`
/// (`screen_Capture`). Returns `Ok(Some(frame))` when all fragments of a frame have completed,
/// or `Ok(None)` when intermediate fragments are buffered.
pub fn screen_capture(
    sys: &mut ScreenDemuxSys,
    backend: &dyn GdiBackend,
) -> VlcResult<Option<VlcFrame>> {
    let need_new_block = sys
        .p_data
        .as_ref()
        .ok_or(VlcError::NoObj)?
        .i_fragment
        == 0;

    if need_new_block {
        let block = capture_block_new(sys)?;
        if let Some(data) = sys.p_data.as_mut() {
            data.p_block = Some(block);
        }
    }

    let mut pos = backend.cursor_pos()?;
    from_screen_coordinates(sys, &mut pos)?;

    if sys.subscreen_enabled && sys.b_follow_mouse {
        follow_mouse(sys, pos.x, pos.y);
    }

    let mut top_left = if sys.subscreen_enabled {
        Point {
            x: sys.i_left as i32,
            y: sys.i_top as i32,
        }
    } else {
        Point { x: 0, y: 0 }
    };
    to_screen_coordinates(sys, &mut top_left)?;

    let (frag_idx, frag_size, pitch, width, height) = {
        let data = sys.p_data.as_ref().ok_or(VlcError::NoObj)?;
        (
            data.i_fragment,
            data.i_fragment_size,
            data.pitch,
            sys.fmt.video.i_width as i32,
            sys.fmt.video.i_height as i32,
        )
    };

    {
        let data = sys.p_data.as_mut().ok_or(VlcError::NoObj)?;
        let block = data
            .p_block
            .as_mut()
            .ok_or_else(|| VlcError::Generic("cannot get block".to_string()))?;

        let y_offset = frag_idx * frag_size;
        backend.bit_blt(
            &mut block.data,
            pitch,
            0,
            y_offset,
            width,
            frag_size,
            top_left.x,
            top_left.y + y_offset,
            SRCCOPY | CAPTUREBLT,
        )?;

        data.i_fragment += 1;
    }

    let fragments_per_frame = (height / frag_size).max(1);
    let completed = {
        let data = sys.p_data.as_ref().ok_or(VlcError::NoObj)?;
        data.i_fragment % fragments_per_frame == 0
    };

    if completed {
        let mut block = {
            let data = sys.p_data.as_mut().ok_or(VlcError::NoObj)?;
            data.i_fragment = 0;
            data.p_block.take()
        }
        .ok_or_else(|| VlcError::Generic("missing completed capture block".to_string()))?;

        if sys.p_mouse.is_some() {
            let mut cursor_pos = backend.cursor_pos()?;
            from_screen_coordinates(sys, &mut cursor_pos)?;
            render_cursor(sys, cursor_pos.x, cursor_pos.y, &mut block.data)?;
        }

        return Ok(Some(block));
    }

    Ok(None)
}

// ============================================================================
// Internal Helpers
// ============================================================================

fn bytes_per_pixel_for_chroma(chroma: VlcFourcc) -> usize {
    if chroma == VLC_CODEC_RGB555LE {
        2
    } else if chroma == VLC_CODEC_RGB24 {
        3
    } else {
        4
    }
}

#[allow(clippy::too_many_arguments)]
fn blend_rgba_cursor(
    dst: &mut [u8],
    dst_pitch: usize,
    dst_chroma: VlcFourcc,
    dst_w: i32,
    dst_h: i32,
    src_rgba: &[u8],
    src_pitch: usize,
    src_w: i32,
    src_h: i32,
    dst_x0: i32,
    dst_y0: i32,
) {
    let dst_bpp = bytes_per_pixel_for_chroma(dst_chroma);
    for sy in 0..src_h {
        let dy = dst_y0 + sy;
        if dy < 0 || dy >= dst_h {
            continue;
        }
        for sx in 0..src_w {
            let dx = dst_x0 + sx;
            if dx < 0 || dx >= dst_w {
                continue;
            }
            let src_off = (sy as usize) * src_pitch + (sx as usize) * 4;
            if src_off + 4 > src_rgba.len() {
                continue;
            }
            let sr = src_rgba[src_off] as u16;
            let sg = src_rgba[src_off + 1] as u16;
            let sb = src_rgba[src_off + 2] as u16;
            let sa = src_rgba[src_off + 3] as u16;
            if sa == 0 {
                continue;
            }
            let inv_a = 255 - sa;
            let dst_off = (dy as usize) * dst_pitch + (dx as usize) * dst_bpp;
            if dst_off + dst_bpp > dst.len() {
                continue;
            }

            if dst_chroma == VLC_CODEC_BGRX {
                let db = dst[dst_off] as u16;
                let dg = dst[dst_off + 1] as u16;
                let dr = dst[dst_off + 2] as u16;
                dst[dst_off] = ((sb * sa + db * inv_a) / 255) as u8;
                dst[dst_off + 1] = ((sg * sa + dg * inv_a) / 255) as u8;
                dst[dst_off + 2] = ((sr * sa + dr * inv_a) / 255) as u8;
            } else if dst_chroma == VLC_CODEC_RGB24 {
                let dr = dst[dst_off] as u16;
                let dg = dst[dst_off + 1] as u16;
                let db = dst[dst_off + 2] as u16;
                dst[dst_off] = ((sr * sa + dr * inv_a) / 255) as u8;
                dst[dst_off + 1] = ((sg * sa + dg * inv_a) / 255) as u8;
                dst[dst_off + 2] = ((sb * sa + db * inv_a) / 255) as u8;
            } else if dst_chroma == VLC_CODEC_RGB555LE {
                let px = u16::from_le_bytes([dst[dst_off], dst[dst_off + 1]]);
                let dr = ((px >> 10) & 0x1f) << 3;
                let dg = ((px >> 5) & 0x1f) << 3;
                let db = (px & 0x1f) << 3;
                let rr = ((sr * sa + dr * inv_a) / 255) >> 3;
                let rg = ((sg * sa + dg * inv_a) / 255) >> 3;
                let rb = ((sb * sa + db * inv_a) / 255) >> 3;
                let out = (rr << 10) | (rg << 5) | rb;
                let bytes = out.to_le_bytes();
                dst[dst_off] = bytes[0];
                dst[dst_off + 1] = bytes[1];
            }
        }
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_capture_gdi_depths_and_pitch() {
        // 8-bit palette promotes to 24-bit RGB24; width 5 -> 5*24=120 bits -> padded to 128 bits = 16 bytes
        let surface_8 = VirtualGdiSurface::new(-1920, -100, 5, 4, 8);
        let mut sys = ScreenDemuxSys::default();
        screen_init_capture_gdi(&mut sys, &surface_8).expect("8-bit should promote to 24-bit");
        assert_eq!(sys.fmt.video.chroma, VLC_CODEC_RGB24);
        assert_eq!(sys.fmt.video.transfer, TransferFunc::Srgb);
        assert_eq!(sys.fmt.video.color_range, ColorRange::Full);
        let data = sys.p_data.as_ref().unwrap();
        assert_eq!(data.pitch, 16);
        assert_eq!(data.ptl, Point { x: 1920, y: 100 });

        // 16-bit -> RGB555LE, 32-bit -> BGRX, unsupported -> Err
        let surface_16 = VirtualGdiSurface::new(0, 0, 4, 4, 16);
        let mut sys_16 = ScreenDemuxSys::default();
        screen_init_capture_gdi(&mut sys_16, &surface_16).unwrap();
        assert_eq!(sys_16.fmt.video.chroma, VLC_CODEC_RGB555LE);

        let surface_bad = VirtualGdiSurface::new(0, 0, 4, 4, 12);
        let mut sys_bad = ScreenDemuxSys::default();
        assert!(matches!(
            screen_init_capture_gdi(&mut sys_bad, &surface_bad),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn test_screen_coordinate_roundtrip() {
        let surface = VirtualGdiSurface::new(-1280, -240, 2560, 1080, 32);
        let mut sys = ScreenDemuxSys::default();
        screen_init_capture_gdi(&mut sys, &surface).unwrap();

        let original = Point { x: -640, y: -120 };
        let mut p = original;
        from_screen_coordinates(&sys, &mut p).unwrap();
        assert_eq!(p, Point { x: 640, y: 120 });

        to_screen_coordinates(&sys, &mut p).unwrap();
        assert_eq!(p, original);
    }

    #[test]
    fn test_fragmented_capture_and_timing() {
        let mut surface = VirtualGdiSurface::new(0, 0, 2, 4, 32);
        // Paint row 0..4 with distinguishable BGRX values
        for y in 0..4usize {
            for x in 0..2usize {
                let off = (y * 2 + x) * 4;
                surface.pixels[off] = (y as u8) * 10 + 1;
                surface.pixels[off + 1] = (x as u8) + 2;
                surface.pixels[off + 2] = 0xAA;
                surface.pixels[off + 3] = 0xFF;
            }
        }

        let mut sys = ScreenDemuxSys {
            f_fps: 10.0,
            fragment_size_var: 2,
            ..ScreenDemuxSys::default()
        };
        screen_init_capture_gdi(&mut sys, &surface).unwrap();

        // First fragment (rows 0..2) buffers and returns None
        let first = screen_capture(&mut sys, &surface).unwrap();
        assert!(first.is_none());
        // fps scaled by height / fragment_size = 4 / 2 = 2 -> 20.0 fps -> 50_000 us
        assert_eq!(sys.f_fps, 20.0);
        assert_eq!(sys.i_incr, 50_000);

        // Second fragment (rows 2..4) completes frame
        let frame = screen_capture(&mut sys, &surface)
            .unwrap()
            .expect("second fragment completes the frame");
        assert_eq!(frame.data, surface.pixels);
        assert_eq!(sys.p_data.as_ref().unwrap().i_fragment, 0);

        screen_close_capture(&mut sys);
        assert!(sys.p_data.is_none());
        assert!(sys.ops.is_none());
    }

    #[test]
    fn test_follow_mouse_and_render_cursor() {
        let mut surface = VirtualGdiSurface::new(0, 0, 4, 4, 32);
        surface.cursor = Point { x: 2, y: 1 };

        let mut sys = ScreenDemuxSys {
            b_follow_mouse: true,
            subscreen_enabled: true,
            i_width: 2,
            i_height: 2,
            ..ScreenDemuxSys::default()
        };
        screen_init_capture_gdi(&mut sys, &surface).unwrap();

        // 1x1 opaque red RGBA cursor
        sys.p_mouse = Some(ScreenPicture {
            format: ScreenVideoFormat {
                chroma: VLC_CODEC_RGBA,
                i_width: 1,
                i_height: 1,
                i_visible_width: 1,
                i_visible_height: 1,
                sar: VlcRational::new(1, 1),
                transfer: TransferFunc::Srgb,
                color_range: ColorRange::Full,
            },
            planes: vec![PicturePlane {
                pitch: 4,
                visible_pitch: 4,
                visible_lines: 1,
                pixels: vec![0xFF, 0x00, 0x00, 0xFF],
            }],
        });

        let frame = screen_capture(&mut sys, &surface)
            .unwrap()
            .expect("single-fragment capture returns frame");

        // FollowMouse centered (2, 1) with 2x2 subscreen -> left=1, top=0
        assert_eq!(sys.i_left, 1);
        assert_eq!(sys.i_top, 0);

        // Cursor rendered at (cursor_x - i_left, cursor_y - i_top) = (1, 1) in BGRX: [B=0, G=0, R=255]
        let pitch = sys.p_data.as_ref().unwrap().pitch;
        let px_off = 1 * pitch + 1 * 4;
        assert_eq!(&frame.data[px_off..px_off + 3], &[0x00, 0x00, 0xFF]);
    }
}
