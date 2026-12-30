//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/wingdi.c`.
//!
//! Original C header provenance:
//! - Upstream file: `modules/video_output/win32/wingdi.c`
//! - Copyright (C) 2002-2009 VLC authors and VideoLAN
//! - Authors: Gildas Bazin, Samuel Hocevar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Implements the Win32 / WinCE GDI video output display module (`"GDI"`, priority `110`),
//! including display capability negotiation (8->24, 16, 24, 32 bpp chromas), top-down
//! DIB section management, offscreen pixel buffer blitting (`BitBlt` / `StretchBlt`),
//! placement/size change handling, and safe resource cleanup.

use std::collections::HashMap;
use std::mem::size_of;

use crate::prelude::*;

/// VLC module subcategory (`SUBCAT_VIDEO_VOUT`).
pub const SUBCAT_VIDEO_VOUT: u32 = 301;
/// Module short name (`set_shortname("GDI")`).
pub const MODULE_SHORTNAME: &str = "GDI";
/// Module description (`set_description(N_("Windows GDI video output"))`).
pub const MODULE_DESCRIPTION: &str = "Windows GDI video output";
/// Module display callback priority (`set_callback_display(Open, 110)`).
pub const MODULE_PRIORITY: i32 = 110;
/// Default VLC video output window title prefix (`VOUT_TITLE`).
pub const VOUT_TITLE: &str = "VLC";

/// GDI `BI_RGB` uncompressed RGB bitmap compression flag.
pub const BI_RGB: u32 = 0;
/// GDI `DIB_RGB_COLORS` color table mode.
pub const DIB_RGB_COLORS: u32 = 0;
/// GDI `SRCCOPY` raster operation code.
pub const SRCCOPY: u32 = 0x00CC_0020;
/// GDI `COLORONCOLOR` stretch-blt mode.
pub const COLORONCOLOR: i32 = 3;
/// GDI stock object index for `BLACK_BRUSH`.
pub const BLACK_BRUSH: u32 = 4;
/// GDI `GetDeviceCaps` index for `BITSPIXEL`.
pub const BITSPIXEL: i32 = 12;
/// GDI `GetDeviceCaps` index for `PLANES`.
pub const PLANES: i32 = 14;

/// 16-bit little-endian RGB 5:5:5 chroma (`VLC_CODEC_RGB555LE`).
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
/// 24-bit RGB chroma (`VLC_CODEC_RGB24`).
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
/// 32-bit BGRA chroma (`VLC_CODEC_BGRA`).
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
/// 32-bit BGRX chroma (`VLC_CODEC_BGRX`).
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlipped,
    VFlipped,
    Transposed,
    AntiTransposed,
}

impl VideoOrientation {
    /// Returns true if width and height axes are swapped by this orientation.
    pub const fn swaps_dimensions(self) -> bool {
        matches!(
            self,
            Self::Rotated90 | Self::Rotated270 | Self::Transposed | Self::AntiTransposed
        )
    }
}

/// Video format descriptor (`video_format_t` subset needed by WinGDI).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub orientation: VideoOrientation,
    pub projection_mode: ProjectionMode,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VLC_CODEC_BGRX,
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            orientation: VideoOrientation::Normal,
            projection_mode: ProjectionMode::Rectangular,
        }
    }
}

impl VideoFormat {
    /// Applies rotation to `src` producing an unrotated display-oriented format
    /// (`video_format_ApplyRotation`).
    pub fn apply_rotation(src: &Self) -> Self {
        let mut dst = src.clone();
        Self::transform_to(&mut dst, VideoOrientation::Normal);
        dst
    }

    /// Transforms format dimensions/offsets to `target` orientation (`video_format_TransformTo`).
    pub fn transform_to(&mut self, target: VideoOrientation) {
        if self.orientation == target {
            return;
        }
        let swap_src = self.orientation.swaps_dimensions();
        let swap_dst = target.swaps_dimensions();
        if swap_src != swap_dst {
            std::mem::swap(&mut self.i_width, &mut self.i_height);
            std::mem::swap(&mut self.i_visible_width, &mut self.i_visible_height);
            std::mem::swap(&mut self.i_x_offset, &mut self.i_y_offset);
        }
        self.orientation = target;
    }
}

/// Picture pixel plane (`plane_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Plane {
    pub p_pixels: Vec<u8>,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_pixel_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

impl Plane {
    /// Allocates a zeroed plane with the given geometry.
    pub fn new(visible_width: usize, visible_height: usize, pixel_pitch: usize) -> Self {
        let pitch = visible_width.saturating_mul(pixel_pitch);
        let size = pitch.saturating_mul(visible_height);
        Self {
            p_pixels: vec![0; size],
            i_lines: visible_height,
            i_pitch: pitch,
            i_pixel_pitch: pixel_pitch,
            i_visible_lines: visible_height,
            i_visible_pitch: pitch,
        }
    }

    /// Copies visible lines and columns from `src` (`plane_CopyPixels`).
    pub fn copy_pixels(&mut self, src: &Self) {
        let lines = self.i_visible_lines.min(src.i_visible_lines);
        let line_bytes = self.i_visible_pitch.min(src.i_visible_pitch);

        for y in 0..lines {
            let src_start = y.saturating_mul(src.i_pitch);
            let dst_start = y.saturating_mul(self.i_pitch);
            let src_end = src_start.saturating_add(line_bytes);
            let dst_end = dst_start.saturating_add(line_bytes);
            if src_end <= src.p_pixels.len() && dst_end <= self.p_pixels.len() {
                self.p_pixels[dst_start..dst_end]
                    .copy_from_slice(&src.p_pixels[src_start..src_end]);
            }
        }
    }
}

/// Video picture frame (`picture_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

/// Subpicture render placeholder (`vlc_render_subpicture`).
#[derive(Debug, Clone, Default)]
pub struct RenderSubpicture {
    pub regions: usize,
}

/// Display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Display configuration (`vout_display_cfg_t` subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutDisplayCfg {
    pub display_width: u32,
    pub display_height: u32,
    pub window_title: String,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            display_width: 0,
            display_height: 0,
            window_title: String::new(),
        }
    }
}

/// Video output display context (`vout_display_t`).
#[derive(Debug, Clone)]
pub struct VoutDisplay {
    pub force: bool,
    pub source: VideoFormat,
    pub cfg: VoutDisplayCfg,
    pub place: VoutDisplayPlace,
}

/// Win32 `RECT` structure.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Win32 `BITMAPINFOHEADER` structure.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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

impl Default for BitmapInfoHeader {
    fn default() -> Self {
        Self {
            bi_size: size_of::<Self>() as u32,
            bi_width: 0,
            bi_height: 0,
            bi_planes: 0,
            bi_bit_count: 0,
            bi_compression: BI_RGB,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        }
    }
}

/// Win32 `BITMAPINFO` structure.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct BitmapInfo {
    pub bmi_header: BitmapInfoHeader,
    pub bmi_colors: [u32; 1],
}

/// Opaque handle to a Win32 window (`HWND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Hwnd(pub u64);

/// Opaque handle to a Win32 GDI device context (`HDC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Hdc(pub u64);

/// Opaque handle to a Win32 GDI bitmap (`HBITMAP`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Hbitmap(pub u64);

/// Opaque handle to a Win32 GDI brush (`HBRUSH`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Hbrush(pub u64);

/// Win32 common event thread / window wrapper (`struct event_thread_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CommonWindowState {
    pub hwnd: Hwnd,
    pub display_size_updates: u64,
    pub is_open: bool,
}

/// Abstraction over Win32 GDI primitives used by `wingdi.c`.
pub trait GdiBackend {
    fn common_window_init(&mut self, vd: &VoutDisplay, is_hw: bool) -> VlcResult<CommonWindowState>;
    fn common_window_clean(&mut self, wnd: &mut CommonWindowState);
    fn common_video_hwnd(&self, wnd: &CommonWindowState) -> Hwnd;
    fn common_display_size_changed(&mut self, wnd: &mut CommonWindowState);
    fn set_window_title(&mut self, vd: &mut VoutDisplay, title: &str);

    fn get_dc(&mut self, hwnd: Hwnd) -> VlcResult<Hdc>;
    fn release_dc(&mut self, hwnd: Hwnd, hdc: Hdc);
    fn get_device_caps(&self, hdc: Hdc, index: i32) -> i32;
    fn get_stock_brush(&self, object_id: u32) -> Hbrush;
    fn fill_rect(&mut self, hdc: Hdc, rect: Rect, brush: Hbrush) -> bool;

    fn create_compatible_dc(&mut self, hdc: Hdc) -> VlcResult<Hdc>;
    fn delete_dc(&mut self, hdc: Hdc) -> bool;
    fn create_dib_section(
        &mut self,
        hdc: Hdc,
        bmi: &BitmapInfo,
        usage: u32,
    ) -> VlcResult<(Hbitmap, usize)>;
    fn delete_object(&mut self, obj: Hbitmap) -> bool;
    fn select_object(&mut self, hdc: Hdc, bmp: Hbitmap) -> Option<Hbitmap>;
    fn upload_dib_pixels(&mut self, bmp: Hbitmap, pixels: &[u8]) -> VlcResult<()>;

    fn set_stretch_blt_mode(&mut self, hdc: Hdc, mode: i32) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn stretch_blt(
        &mut self,
        hdc_dest: Hdc,
        x_dest: i32,
        y_dest: i32,
        w_dest: i32,
        h_dest: i32,
        hdc_src: Hdc,
        x_src: i32,
        y_src: i32,
        w_src: i32,
        h_src: i32,
        rop: u32,
    ) -> bool;
    #[allow(clippy::too_many_arguments)]
    fn bit_blt(
        &mut self,
        hdc_dest: Hdc,
        x_dest: i32,
        y_dest: i32,
        w_dest: i32,
        h_dest: i32,
        hdc_src: Hdc,
        x_src: i32,
        y_src: i32,
        rop: u32,
    ) -> bool;
}

/// Pure-Rust software GDI surface & device context simulator for deterministic operation
/// without Win32 FFI.
#[derive(Debug, Clone)]
pub struct SoftwareGdiBackend {
    pub screen_planes: i32,
    pub screen_bits_per_pixel: i32,
    pub framebuffer_width: u32,
    pub framebuffer_height: u32,
    pub framebuffer: Vec<u8>,
    pub last_stretch_mode: Option<i32>,
    pub last_blt_kind: Option<BltKind>,
    pub fail_dib_alloc: bool,
    pub fail_fill_rect: bool,
    next_id: u64,
    active_dcs: HashMap<Hdc, DcSurface>,
    bitmaps: HashMap<Hbitmap, DibSurface>,
    log_messages: Vec<String>,
}

/// Recorded blit operation kind for verification.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BltKind {
    BitBlt,
    StretchBlt,
}

#[derive(Debug, Clone)]
struct DcSurface {
    is_window_dc: bool,
    selected_bitmap: Option<Hbitmap>,
}

#[derive(Debug, Clone)]
struct DibSurface {
    width: u32,
    height: u32,
    bytes_per_pixel: usize,
    pixels: Vec<u8>,
}

impl SoftwareGdiBackend {
    /// Creates a new software GDI backend with the given display dimensions and pixel depth.
    pub fn new(width: u32, height: u32, bits_per_pixel: i32) -> Self {
        let bpp = ((bits_per_pixel.max(8) + 7) / 8) as usize;
        Self {
            screen_planes: 1,
            screen_bits_per_pixel: bits_per_pixel,
            framebuffer_width: width,
            framebuffer_height: height,
            framebuffer: vec![0; (width as usize).saturating_mul(height as usize).saturating_mul(bpp)],
            last_stretch_mode: None,
            last_blt_kind: None,
            fail_dib_alloc: false,
            fail_fill_rect: false,
            next_id: 1,
            active_dcs: HashMap::new(),
            bitmaps: HashMap::new(),
            log_messages: Vec::new(),
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Returns recorded diagnostic messages emitted during lifecycle calls.
    pub fn logs(&self) -> &[String] {
        &self.log_messages
    }

    /// Returns the number of currently live device contexts.
    pub fn open_dc_count(&self) -> usize {
        self.active_dcs.len()
    }

    /// Returns the number of currently live DIB bitmaps.
    pub fn live_bitmap_count(&self) -> usize {
        self.bitmaps.len()
    }

    fn read_pixel(&self, bmp: &DibSurface, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x as u32 >= bmp.width || y as u32 >= bmp.height {
            return [0, 0, 0, 0];
        }
        let bpp = bmp.bytes_per_pixel;
        let idx = ((y as usize).saturating_mul(bmp.width as usize).saturating_add(x as usize))
            .saturating_mul(bpp);
        let mut out = [0u8; 4];
        for c in 0..bpp.min(4) {
            if let Some(&v) = bmp.pixels.get(idx + c) {
                out[c] = v;
            }
        }
        out
    }

    fn write_fb_pixel(&mut self, x: i32, y: i32, bpp: usize, px: [u8; 4]) {
        if x < 0
            || y < 0
            || x as u32 >= self.framebuffer_width
            || y as u32 >= self.framebuffer_height
        {
            return;
        }
        let fb_bpp = ((self.screen_bits_per_pixel.max(8) + 7) / 8) as usize;
        let idx = ((y as usize)
            .saturating_mul(self.framebuffer_width as usize)
            .saturating_add(x as usize))
        .saturating_mul(fb_bpp);
        let copy_c = bpp.min(fb_bpp).min(4);
        for (c, val) in px.iter().take(copy_c).enumerate() {
            if let Some(slot) = self.framebuffer.get_mut(idx + c) {
                *slot = *val;
            }
        }
    }
}

impl GdiBackend for SoftwareGdiBackend {
    fn common_window_init(&mut self, _vd: &VoutDisplay, _is_hw: bool) -> VlcResult<CommonWindowState> {
        let hwnd = Hwnd(self.alloc_id());
        Ok(CommonWindowState {
            hwnd,
            display_size_updates: 0,
            is_open: true,
        })
    }

    fn common_window_clean(&mut self, wnd: &mut CommonWindowState) {
        wnd.is_open = false;
    }

    fn common_video_hwnd(&self, wnd: &CommonWindowState) -> Hwnd {
        wnd.hwnd
    }

    fn common_display_size_changed(&mut self, wnd: &mut CommonWindowState) {
        wnd.display_size_updates = wnd.display_size_updates.saturating_add(1);
    }

    fn set_window_title(&mut self, vd: &mut VoutDisplay, title: &str) {
        vd.cfg.window_title = title.to_string();
    }

    fn get_dc(&mut self, _hwnd: Hwnd) -> VlcResult<Hdc> {
        let hdc = Hdc(self.alloc_id());
        self.active_dcs.insert(
            hdc,
            DcSurface {
                is_window_dc: true,
                selected_bitmap: None,
            },
        );
        Ok(hdc)
    }

    fn release_dc(&mut self, _hwnd: Hwnd, hdc: Hdc) {
        if let Some(dc) = self.active_dcs.get(&hdc) {
            if dc.is_window_dc {
                self.active_dcs.remove(&hdc);
            }
        }
    }

    fn get_device_caps(&self, _hdc: Hdc, index: i32) -> i32 {
        match index {
            PLANES => self.screen_planes,
            BITSPIXEL => self.screen_bits_per_pixel,
            _ => 0,
        }
    }

    fn get_stock_brush(&self, object_id: u32) -> Hbrush {
        Hbrush(u64::from(object_id))
    }

    fn fill_rect(&mut self, hdc: Hdc, rect: Rect, brush: Hbrush) -> bool {
        if self.fail_fill_rect || !self.active_dcs.contains_key(&hdc) {
            return false;
        }
        let fill_byte = if brush.0 == u64::from(BLACK_BRUSH) {
            0x00
        } else {
            0xFF
        };
        let fb_bpp = ((self.screen_bits_per_pixel.max(8) + 7) / 8) as usize;
        let x0 = rect.left.max(0) as u32;
        let y0 = rect.top.max(0) as u32;
        let x1 = (rect.right.max(0) as u32).min(self.framebuffer_width);
        let y1 = (rect.bottom.max(0) as u32).min(self.framebuffer_height);
        for y in y0..y1 {
            for x in x0..x1 {
                let idx = ((y as usize)
                    .saturating_mul(self.framebuffer_width as usize)
                    .saturating_add(x as usize))
                .saturating_mul(fb_bpp);
                let end = idx.saturating_add(fb_bpp).min(self.framebuffer.len());
                self.framebuffer[idx..end].fill(fill_byte);
            }
        }
        true
    }

    fn create_compatible_dc(&mut self, _hdc: Hdc) -> VlcResult<Hdc> {
        let hdc = Hdc(self.alloc_id());
        self.active_dcs.insert(
            hdc,
            DcSurface {
                is_window_dc: false,
                selected_bitmap: None,
            },
        );
        Ok(hdc)
    }

    fn delete_dc(&mut self, hdc: Hdc) -> bool {
        self.active_dcs.remove(&hdc).is_some()
    }

    fn create_dib_section(
        &mut self,
        _hdc: Hdc,
        bmi: &BitmapInfo,
        usage: u32,
    ) -> VlcResult<(Hbitmap, usize)> {
        if self.fail_dib_alloc || usage != DIB_RGB_COLORS {
            return Err(VlcError::NoMem);
        }
        let width = bmi.bmi_header.bi_width.max(0) as u32;
        let height = bmi.bmi_header.bi_height.unsigned_abs();
        let bpp = ((bmi.bmi_header.bi_bit_count as usize) + 7) / 8;
        if bpp == 0 {
            return Err(VlcError::InvalidArg("invalid biBitCount".to_string()));
        }
        let byte_len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(bpp);
        let bmp = Hbitmap(self.alloc_id());
        self.bitmaps.insert(
            bmp,
            DibSurface {
                width,
                height,
                bytes_per_pixel: bpp,
                pixels: vec![0; byte_len],
            },
        );
        Ok((bmp, byte_len))
    }

    fn delete_object(&mut self, obj: Hbitmap) -> bool {
        for dc in self.active_dcs.values_mut() {
            if dc.selected_bitmap == Some(obj) {
                dc.selected_bitmap = None;
            }
        }
        self.bitmaps.remove(&obj).is_some()
    }

    fn select_object(&mut self, hdc: Hdc, bmp: Hbitmap) -> Option<Hbitmap> {
        if !self.bitmaps.contains_key(&bmp) {
            return None;
        }
        let dc = self.active_dcs.get_mut(&hdc)?;
        let prev = dc.selected_bitmap;
        dc.selected_bitmap = Some(bmp);
        prev
    }

    fn upload_dib_pixels(&mut self, bmp: Hbitmap, pixels: &[u8]) -> VlcResult<()> {
        let surf = self
            .bitmaps
            .get_mut(&bmp)
            .ok_or_else(|| VlcError::NoObj)?;
        let n = surf.pixels.len().min(pixels.len());
        surf.pixels[..n].copy_from_slice(&pixels[..n]);
        Ok(())
    }

    fn set_stretch_blt_mode(&mut self, _hdc: Hdc, mode: i32) -> i32 {
        let prev = self.last_stretch_mode.unwrap_or(0);
        self.last_stretch_mode = Some(mode);
        prev
    }

    fn stretch_blt(
        &mut self,
        hdc_dest: Hdc,
        x_dest: i32,
        y_dest: i32,
        w_dest: i32,
        h_dest: i32,
        hdc_src: Hdc,
        x_src: i32,
        y_src: i32,
        w_src: i32,
        h_src: i32,
        _rop: u32,
    ) -> bool {
        if !self.active_dcs.contains_key(&hdc_dest) {
            return false;
        }
        let Some(src_bmp_handle) = self.active_dcs.get(&hdc_src).and_then(|d| d.selected_bitmap)
        else {
            return false;
        };
        let Some(src_bmp) = self.bitmaps.get(&src_bmp_handle).cloned() else {
            return false;
        };
        if w_dest <= 0 || h_dest <= 0 || w_src <= 0 || h_src <= 0 {
            return false;
        }
        for dy in 0..h_dest {
            let sy = y_src + ((dy as i64 * h_src as i64) / h_dest as i64) as i32;
            for dx in 0..w_dest {
                let sx = x_src + ((dx as i64 * w_src as i64) / w_dest as i64) as i32;
                let px = self.read_pixel(&src_bmp, sx, sy);
                self.write_fb_pixel(x_dest + dx, y_dest + dy, src_bmp.bytes_per_pixel, px);
            }
        }
        self.last_blt_kind = Some(BltKind::StretchBlt);
        true
    }

    fn bit_blt(
        &mut self,
        hdc_dest: Hdc,
        x_dest: i32,
        y_dest: i32,
        w_dest: i32,
        h_dest: i32,
        hdc_src: Hdc,
        x_src: i32,
        y_src: i32,
        _rop: u32,
    ) -> bool {
        if !self.active_dcs.contains_key(&hdc_dest) {
            return false;
        }
        let Some(src_bmp_handle) = self.active_dcs.get(&hdc_src).and_then(|d| d.selected_bitmap)
        else {
            return false;
        };
        let Some(src_bmp) = self.bitmaps.get(&src_bmp_handle).cloned() else {
            return false;
        };
        if w_dest <= 0 || h_dest <= 0 {
            return false;
        }
        for dy in 0..h_dest {
            for dx in 0..w_dest {
                let px = self.read_pixel(&src_bmp, x_src + dx, y_src + dy);
                self.write_fb_pixel(x_dest + dx, y_dest + dy, src_bmp.bytes_per_pixel, px);
            }
        }
        self.last_blt_kind = Some(BltKind::BitBlt);
        true
    }
}

/// Private state for the WinGDI video output (`vout_display_sys_t`).
#[derive(Debug, Clone)]
pub struct VoutDisplaySys {
    pub video_wnd: CommonWindowState,
    pub place_changed: bool,
    pub off_dc: Option<Hdc>,
    pub off_bitmap: Option<Hbitmap>,
    pub pic_buf: Plane,
    pub bmi_info: BitmapInfo,
}

/// Active WinGDI video output display instance (`Open` .. `Close` lifecycle).
#[derive(Debug, Clone)]
pub struct WinGdiDisplay {
    pub vd: VoutDisplay,
    pub sys: VoutDisplaySys,
}

impl WinGdiDisplay {
    /// Opens and initializes the WinGDI video output (`Open` in `wingdi.c`).
    pub fn open(
        mut vd: VoutDisplay,
        fmtp: &mut VideoFormat,
        backend: &mut impl GdiBackend,
    ) -> VlcResult<Self> {
        if !vd.force && vd.source.projection_mode != ProjectionMode::Rectangular {
            return Err(VlcError::Unsupported(
                "WinGDI only supports rectangular projection unless forced".to_string(),
            ));
        }

        let video_wnd = backend.common_window_init(&vd, false)?;
        let mut display = Self {
            vd,
            sys: VoutDisplaySys {
                video_wnd,
                place_changed: false,
                off_dc: None,
                off_bitmap: None,
                pic_buf: Plane::default(),
                bmi_info: BitmapInfo::default(),
            },
        };

        if let Err(err) = display.init(fmtp, backend) {
            display.close(backend);
            return Err(err);
        }

        let title = format!("{VOUT_TITLE} (WinGDI output)");
        backend.set_window_title(&mut display.vd, &title);

        Ok(display)
    }

    /// Closes the display and frees all GDI and window resources (`Close` in `wingdi.c`).
    pub fn close(mut self, backend: &mut impl GdiBackend) {
        self.clean(backend);
        backend.common_window_clean(&mut self.sys.video_wnd);
    }

    /// Clears the display background (`ChangeSize` in `wingdi.c`).
    ///
    /// Returns `Ok(())` when `FillRect` succeeds, or `Err` if `FillRect` fails (0).
    fn change_size(&self, hdc: Hdc, backend: &mut impl GdiBackend) -> VlcResult<()> {
        let display = Rect {
            left: 0,
            right: self.vd.cfg.display_width as i32,
            top: 0,
            bottom: self.vd.cfg.display_height as i32,
        };
        let brush = backend.get_stock_brush(BLACK_BRUSH);
        if backend.fill_rect(hdc, display, brush) {
            Ok(())
        } else {
            Err(VlcError::Generic("FillRect failed".to_string()))
        }
    }

    /// Reallocates the top-down DIB section if visible dimensions changed (`ChangePlace` in `wingdi.c`).
    fn change_place(&mut self, hdc: Hdc, backend: &mut impl GdiBackend) -> VlcResult<()> {
        let fmt_rot = VideoFormat::apply_rotation(&self.vd.source);

        let target_w = fmt_rot.i_visible_width as i32;
        let target_h = -(fmt_rot.i_visible_height as i32);

        if self.sys.bmi_info.bmi_header.bi_width != target_w
            || self.sys.bmi_info.bmi_header.bi_height != target_h
        {
            if let Some(old_bmp) = self.sys.off_bitmap.take() {
                backend.delete_object(old_bmp);
            }

            self.sys.bmi_info.bmi_header.bi_width = target_w;
            self.sys.bmi_info.bmi_header.bi_height = target_h;

            let (bmp, _byte_len) =
                backend.create_dib_section(hdc, &self.sys.bmi_info, DIB_RGB_COLORS)?;
            self.sys.off_bitmap = Some(bmp);

            let pixel_pitch =
                (usize::from(self.sys.bmi_info.bmi_header.bi_bit_count) + 7) / 8;
            let visible_w = fmt_rot.i_visible_width as usize;
            let visible_h = fmt_rot.i_visible_height as usize;
            let pitch = visible_w.saturating_mul(pixel_pitch);

            self.sys.pic_buf = Plane {
                p_pixels: vec![0; pitch.saturating_mul(visible_h)],
                i_pixel_pitch: pixel_pitch,
                i_pitch: pitch,
                i_visible_pitch: pitch,
                i_lines: visible_h,
                i_visible_lines: visible_h,
            };
        }

        Ok(())
    }

    /// Initializes the offscreen compatible DC, chroma format, and DIB buffer (`Init` in `wingdi.c`).
    fn init(&mut self, fmt: &mut VideoFormat, backend: &mut impl GdiBackend) -> VlcResult<()> {
        let hwnd = backend.common_video_hwnd(&self.sys.video_wnd);
        let window_dc = backend.get_dc(hwnd)?;

        let mut i_depth =
            backend.get_device_caps(window_dc, PLANES) * backend.get_device_caps(window_dc, BITSPIXEL);

        fmt.transform_to(VideoOrientation::Normal);

        if i_depth == 8 {
            // We don't handle 256 color palettes, so let BitBlt()/StretchBlt()
            // perform the conversion to 256 color palettes for us.
            i_depth = 24;
        }

        match i_depth {
            16 => fmt.i_chroma = VLC_CODEC_RGB555LE,
            24 => fmt.i_chroma = VLC_CODEC_RGB24,
            32 => {
                if self.vd.source.i_chroma == VLC_CODEC_BGRA {
                    fmt.i_chroma = VLC_CODEC_BGRA;
                } else {
                    fmt.i_chroma = VLC_CODEC_BGRX;
                }
            }
            other => {
                backend.release_dc(hwnd, window_dc);
                return Err(VlcError::Unsupported(format!(
                    "screen depth {other} not supported"
                )));
            }
        }

        self.sys.bmi_info.bmi_header = BitmapInfoHeader {
            bi_size: size_of::<BitmapInfoHeader>() as u32,
            bi_planes: 1,
            bi_bit_count: i_depth as u16,
            bi_compression: BI_RGB,
            ..BitmapInfoHeader::default()
        };

        let off_dc = match backend.create_compatible_dc(window_dc) {
            Ok(dc) => dc,
            Err(e) => {
                backend.release_dc(hwnd, window_dc);
                return Err(e);
            }
        };
        self.sys.off_dc = Some(off_dc);

        let mut res = self.change_size(window_dc, backend);
        if res.is_ok() {
            res = self.change_place(window_dc, backend);
        }
        if res.is_err() {
            if let Some(dc) = self.sys.off_dc.take() {
                backend.delete_dc(dc);
            }
        }

        backend.release_dc(hwnd, window_dc);
        res
    }

    /// Releases offscreen GDI DC and bitmap (`Clean` in `wingdi.c`).
    fn clean(&mut self, backend: &mut impl GdiBackend) {
        if let Some(dc) = self.sys.off_dc.take() {
            backend.delete_dc(dc);
        }
        if let Some(bmp) = self.sys.off_bitmap.take() {
            backend.delete_object(bmp);
        }
    }

    /// Prepares the offscreen DIB buffer before display (`Prepare` in `wingdi.c`).
    pub fn prepare(
        &mut self,
        picture: &Picture,
        _subpic: Option<&RenderSubpicture>,
        _date: VlcTick,
        backend: &mut impl GdiBackend,
    ) -> VlcResult<()> {
        if self.sys.place_changed {
            let hwnd = backend.common_video_hwnd(&self.sys.video_wnd);
            let hdc = backend.get_dc(hwnd)?;
            let err_size = self.change_size(hdc, backend);
            let err_place = self.change_place(hdc, backend);
            backend.release_dc(hwnd, hdc);

            err_size?;
            err_place?;
            self.sys.place_changed = false;
        }

        let bih = &self.sys.bmi_info.bmi_header;
        if picture.format.i_visible_width as i32 != bih.bi_width
            || picture.format.i_visible_height as i32 != -bih.bi_height
        {
            return Err(VlcError::InvalidArg(format!(
                "picture visible size {}x{} does not match DIB {}x{}",
                picture.format.i_visible_width,
                picture.format.i_visible_height,
                bih.bi_width,
                -bih.bi_height
            )));
        }

        if let Some(src_plane) = picture.planes.first() {
            self.sys.pic_buf.copy_pixels(src_plane);
            if let Some(bmp) = self.sys.off_bitmap {
                backend.upload_dib_pixels(bmp, &self.sys.pic_buf.p_pixels)?;
            }
        }

        Ok(())
    }

    /// Blits the prepared offscreen DIB onto the window DC (`Display` in `wingdi.c`).
    pub fn display(&self, _picture: &Picture, backend: &mut impl GdiBackend) -> VlcResult<()> {
        let hwnd = backend.common_video_hwnd(&self.sys.video_wnd);
        let hdc = backend.get_dc(hwnd)?;

        if let (Some(off_dc), Some(off_bmp)) = (self.sys.off_dc, self.sys.off_bitmap) {
            backend.select_object(off_dc, off_bmp);

            let fmt_rot = VideoFormat::apply_rotation(&self.vd.source);
            if self.vd.place.width != fmt_rot.i_visible_width
                || self.vd.place.height != fmt_rot.i_visible_height
            {
                backend.set_stretch_blt_mode(hdc, COLORONCOLOR);
                backend.stretch_blt(
                    hdc,
                    self.vd.place.x,
                    self.vd.place.y,
                    self.vd.place.width as i32,
                    self.vd.place.height as i32,
                    off_dc,
                    fmt_rot.i_x_offset as i32,
                    fmt_rot.i_y_offset as i32,
                    fmt_rot.i_visible_width as i32,
                    fmt_rot.i_visible_height as i32,
                    SRCCOPY,
                );
            } else {
                backend.bit_blt(
                    hdc,
                    self.vd.place.x,
                    self.vd.place.y,
                    self.vd.place.width as i32,
                    self.vd.place.height as i32,
                    off_dc,
                    fmt_rot.i_x_offset as i32,
                    fmt_rot.i_y_offset as i32,
                    SRCCOPY,
                );
            }
        }

        backend.release_dc(hwnd, hdc);
        Ok(())
    }

    /// Handles display size changes (`SetDisplaySize` in `wingdi.c`).
    pub fn set_display_size(
        &mut self,
        _width: u32,
        _height: u32,
        backend: &mut impl GdiBackend,
    ) -> VlcResult<()> {
        backend.common_display_size_changed(&mut self.sys.video_wnd);
        Ok(())
    }

    /// Marks the placement dirty so the next `prepare` updates size and DIB (`PlacementChanged` in `wingdi.c`).
    pub fn placement_changed(&mut self, _place: &VoutDisplayPlace) -> VlcResult<()> {
        self.sys.place_changed = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_vd(w: u32, h: u32) -> VoutDisplay {
        VoutDisplay {
            force: false,
            source: VideoFormat {
                i_chroma: VLC_CODEC_BGRX,
                i_width: w,
                i_height: h,
                i_x_offset: 0,
                i_y_offset: 0,
                i_visible_width: w,
                i_visible_height: h,
                orientation: VideoOrientation::Normal,
                projection_mode: ProjectionMode::Rectangular,
            },
            cfg: VoutDisplayCfg {
                display_width: w,
                display_height: h,
                window_title: String::new(),
            },
            place: VoutDisplayPlace {
                x: 0,
                y: 0,
                width: w,
                height: h,
            },
        }
    }

    #[test]
    fn open_rejects_non_rectangular_unless_forced() {
        let mut backend = SoftwareGdiBackend::new(64, 64, 32);
        let mut vd = sample_vd(64, 64);
        vd.source.projection_mode = ProjectionMode::Equirectangular;
        let mut fmt = vd.source.clone();

        let err = WinGdiDisplay::open(vd.clone(), &mut fmt, &mut backend);
        assert!(matches!(err, Err(VlcError::Unsupported(_))));

        vd.force = true;
        let disp = WinGdiDisplay::open(vd, &mut fmt, &mut backend).expect("forced open");
        assert_eq!(disp.vd.cfg.window_title, "VLC (WinGDI output)");
        disp.close(&mut backend);
        assert_eq!(backend.open_dc_count(), 0);
        assert_eq!(backend.live_bitmap_count(), 0);
    }

    #[test]
    fn init_maps_screen_depths_and_rejects_unsupported() {
        for (bpp, src_chroma, expected_chroma, expected_bits) in [
            (8, VLC_CODEC_BGRX, VLC_CODEC_RGB24, 24u16),
            (16, VLC_CODEC_BGRX, VLC_CODEC_RGB555LE, 16u16),
            (24, VLC_CODEC_BGRX, VLC_CODEC_RGB24, 24u16),
            (32, VLC_CODEC_BGRX, VLC_CODEC_BGRX, 32u16),
            (32, VLC_CODEC_BGRA, VLC_CODEC_BGRA, 32u16),
        ] {
            let mut backend = SoftwareGdiBackend::new(16, 16, bpp);
            let mut vd = sample_vd(16, 16);
            vd.source.i_chroma = src_chroma;
            let mut fmt = vd.source.clone();

            let disp = WinGdiDisplay::open(vd, &mut fmt, &mut backend).expect("open depth");
            assert_eq!(fmt.i_chroma, expected_chroma);
            assert_eq!(disp.sys.bmi_info.bmi_header.bi_bit_count, expected_bits);
            assert_eq!(disp.sys.bmi_info.bmi_header.bi_width, 16);
            assert_eq!(disp.sys.bmi_info.bmi_header.bi_height, -16);
            disp.close(&mut backend);
        }

        let mut bad_backend = SoftwareGdiBackend::new(16, 16, 12);
        let vd = sample_vd(16, 16);
        let mut fmt = vd.source.clone();
        assert!(matches!(
            WinGdiDisplay::open(vd, &mut fmt, &mut bad_backend),
            Err(VlcError::Unsupported(_))
        ));
        assert_eq!(bad_backend.open_dc_count(), 0);
    }

    #[test]
    fn prepare_and_display_bitblt_and_stretchblt() {
        let mut backend = SoftwareGdiBackend::new(8, 8, 32);
        let vd = sample_vd(4, 4);
        let mut fmt = vd.source.clone();
        let mut disp = WinGdiDisplay::open(vd, &mut fmt, &mut backend).expect("open");

        let mut src_plane = Plane::new(4, 4, 4);
        for px in src_plane.p_pixels.chunks_exact_mut(4) {
            px.copy_from_slice(&[0x10, 0x20, 0x30, 0xFF]);
        }
        let pic = Picture {
            format: fmt,
            planes: vec![src_plane],
        };

        disp.prepare(&pic, None, VLC_TICK_0, &mut backend)
            .expect("prepare");
        disp.display(&pic, &mut backend).expect("bitblt display");
        assert_eq!(backend.last_blt_kind, Some(BltKind::BitBlt));
        assert_eq!(&backend.framebuffer[0..4], &[0x10, 0x20, 0x30, 0xFF]);

        // Resize placement -> StretchBlt path with COLORONCOLOR
        disp.vd.place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 8,
            height: 8,
        };
        disp.placement_changed(&disp.vd.place.clone())
            .expect("place changed");
        disp.prepare(&pic, None, VLC_TICK_0 + 1000, &mut backend)
            .expect("prepare after place change");
        assert!(!disp.sys.place_changed);
        disp.display(&pic, &mut backend).expect("stretchblt display");
        assert_eq!(backend.last_blt_kind, Some(BltKind::StretchBlt));
        assert_eq!(backend.last_stretch_mode, Some(COLORONCOLOR));

        disp.close(&mut backend);
    }
}
