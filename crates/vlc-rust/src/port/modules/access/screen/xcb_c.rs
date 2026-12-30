//! Pure-Rust port of `videolan/vlc` `modules/access/screen/xcb.c`.
//!
//! X11/XCB screen and window capture demux module for MediaStrike (`vlc-rust`).
//!
//! # Upstream Provenance
//! - Upstream file: `modules/access/screen/xcb.c`
//! - Original copyright: Copyright © 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Module descriptor & option constants (from `vlc_module_begin ()`)
// ---------------------------------------------------------------------------

pub const MODULE_SHORTNAME: &str = "Screen";
pub const MODULE_DESCRIPTION: &str = "Screen capture (with X11/XCB)";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: &[&str] = &["screen", "window"];

pub const OPT_SCREEN_FPS: &str = "screen-fps";
pub const OPT_SCREEN_LEFT: &str = "screen-left";
pub const OPT_SCREEN_TOP: &str = "screen-top";
pub const OPT_SCREEN_WIDTH: &str = "screen-width";
pub const OPT_SCREEN_HEIGHT: &str = "screen-height";
pub const OPT_SCREEN_FOLLOW_MOUSE: &str = "screen-follow-mouse";
pub const OPT_X11_DISPLAY: &str = "x11-display";
pub const OPT_LIVE_CACHING: &str = "live-caching";

pub const FPS_TEXT: &str = "Frame rate";
pub const FPS_LONGTEXT: &str =
    "How many times the screen content should be refreshed per second.";

pub const LEFT_TEXT: &str = "Region left column";
pub const LEFT_LONGTEXT: &str = "Abscissa of the capture region in pixels.";

pub const TOP_TEXT: &str = "Region top row";
pub const TOP_LONGTEXT: &str = "Ordinate of the capture region in pixels.";

pub const WIDTH_TEXT: &str = "Capture region width";
pub const WIDTH_LONGTEXT: &str = "Pixel width of the capture region, or 0 for full width";

pub const HEIGHT_TEXT: &str = "Capture region height";
pub const HEIGHT_LONGTEXT: &str = "Pixel height of the capture region, or 0 for full height";

pub const FOLLOW_MOUSE_TEXT: &str = "Follow the mouse";
pub const FOLLOW_MOUSE_LONGTEXT: &str = "Follow the mouse when capturing a subscreen.";

pub const DEFAULT_FPS: f32 = 2.0;
pub const DEFAULT_LEFT: i16 = 0;
pub const DEFAULT_TOP: i16 = 0;
pub const DEFAULT_WIDTH: u16 = 0;
pub const DEFAULT_HEIGHT: u16 = 0;
pub const DEFAULT_FOLLOW_MOUSE: bool = false;
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

pub const COORD_MIN: i64 = -32768;
pub const COORD_MAX: i64 = 32767;
pub const DIM_MIN: i64 = 0;
pub const DIM_MAX: i64 = 65535;

/// Option metadata entry matching the upstream VLC module descriptor.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenOptionDescriptor {
    pub name: &'static str,
    pub short_text: &'static str,
    pub long_text: &'static str,
    pub default_value: VlcValue,
    pub int_range: Option<(i64, i64)>,
    pub safe: bool,
}

/// Returns the static option descriptors registered by `modules/access/screen/xcb.c`.
pub fn module_options() -> Vec<ScreenOptionDescriptor> {
    vec![
        ScreenOptionDescriptor {
            name: OPT_SCREEN_FPS,
            short_text: FPS_TEXT,
            long_text: FPS_LONGTEXT,
            default_value: VlcValue::Float(DEFAULT_FPS),
            int_range: None,
            safe: false,
        },
        ScreenOptionDescriptor {
            name: OPT_SCREEN_LEFT,
            short_text: LEFT_TEXT,
            long_text: LEFT_LONGTEXT,
            default_value: VlcValue::Int(i64::from(DEFAULT_LEFT)),
            int_range: Some((COORD_MIN, COORD_MAX)),
            safe: true,
        },
        ScreenOptionDescriptor {
            name: OPT_SCREEN_TOP,
            short_text: TOP_TEXT,
            long_text: TOP_LONGTEXT,
            default_value: VlcValue::Int(i64::from(DEFAULT_TOP)),
            int_range: Some((COORD_MIN, COORD_MAX)),
            safe: true,
        },
        ScreenOptionDescriptor {
            name: OPT_SCREEN_WIDTH,
            short_text: WIDTH_TEXT,
            long_text: WIDTH_LONGTEXT,
            default_value: VlcValue::Int(i64::from(DEFAULT_WIDTH)),
            int_range: Some((DIM_MIN, DIM_MAX)),
            safe: true,
        },
        ScreenOptionDescriptor {
            name: OPT_SCREEN_HEIGHT,
            short_text: HEIGHT_TEXT,
            long_text: HEIGHT_LONGTEXT,
            default_value: VlcValue::Int(i64::from(DEFAULT_HEIGHT)),
            int_range: Some((DIM_MIN, DIM_MAX)),
            safe: true,
        },
        ScreenOptionDescriptor {
            name: OPT_SCREEN_FOLLOW_MOUSE,
            short_text: FOLLOW_MOUSE_TEXT,
            long_text: FOLLOW_MOUSE_LONGTEXT,
            default_value: VlcValue::Bool(DEFAULT_FOLLOW_MOUSE),
            int_range: None,
            safe: false,
        },
    ]
}

// ---------------------------------------------------------------------------
// VLC Chroma FourCC Constants (matching `include/vlc_fourcc.h`)
// ---------------------------------------------------------------------------

pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");
pub const VLC_CODEC_RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565BE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565LE;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555BE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555LE;

// ---------------------------------------------------------------------------
// XCB Protocol Primitives & Backend Trait
// ---------------------------------------------------------------------------

pub type XcbWindowId = u32;
pub type XcbPixmapId = u32;
pub type XcbShmSegId = u32;
pub type XcbDrawableId = u32;
pub type EsId = u64;

/// `xcb_format_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbPixmapFormat {
    pub depth: u8,
    pub bits_per_pixel: u8,
    pub scanline_pad: u8,
}

/// `xcb_screen_t` (fields relevant to root-window capture)
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbScreen {
    pub root: XcbWindowId,
    pub width_in_pixels: u16,
    pub height_in_pixels: u16,
    pub root_depth: u8,
}

/// `xcb_setup_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbSetup {
    pub screens: Vec<XcbScreen>,
    pub pixmap_formats: Vec<XcbPixmapFormat>,
}

/// `xcb_get_geometry_reply_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbGeometry {
    pub root: XcbWindowId,
    pub depth: u8,
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
}

/// `xcb_query_pointer_reply_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbPointer {
    pub win_x: i16,
    pub win_y: i16,
}

/// `xcb_composite_query_version_reply_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbCompositeVersion {
    pub major_version: u32,
    pub minor_version: u32,
}

/// `xcb_composite_redirect_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum XcbCompositeRedirect {
    Automatic,
    Manual,
}

/// `xcb_image_format_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum XcbImageFormat {
    XYBitmap,
    XYPixmap,
    ZPixmap,
}

/// Pure-Rust abstraction of an XCB connection (`xcb_connection_t`).
pub trait XcbBackend {
    fn has_error(&self) -> bool;
    fn setup(&self) -> &XcbSetup;
    fn default_screen_number(&self) -> usize;
    fn check_shm(&mut self) -> bool;
    fn composite_query_version(
        &mut self,
        client_major: u32,
        client_minor: u32,
    ) -> Option<XcbCompositeVersion>;
    fn composite_redirect_window(
        &mut self,
        window: XcbWindowId,
        update: XcbCompositeRedirect,
    ) -> VlcResult<()>;
    fn generate_id(&mut self) -> u32;
    fn get_geometry(&mut self, drawable: XcbDrawableId) -> Option<XcbGeometry>;
    fn query_pointer(&mut self, window: XcbWindowId) -> Option<XcbPointer>;
    fn free_pixmap(&mut self, pixmap: XcbPixmapId);
    fn composite_name_window_pixmap(
        &mut self,
        window: XcbWindowId,
        pixmap: XcbPixmapId,
    ) -> VlcResult<()>;
    fn create_pixmap(
        &mut self,
        depth: u8,
        pixmap: XcbPixmapId,
        drawable: XcbDrawableId,
        width: u16,
        height: u16,
    ) -> VlcResult<()>;
    fn get_image_shm(
        &mut self,
        drawable: XcbDrawableId,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        segment: XcbShmSegId,
    ) -> Option<Vec<u8>>;
    fn get_image(
        &mut self,
        format: XcbImageFormat,
        drawable: XcbDrawableId,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        plane_mask: u32,
    ) -> Option<Vec<u8>>;
    fn flush(&mut self);
}

// ---------------------------------------------------------------------------
// Video / ES Format & Demux Output Abstractions
// ---------------------------------------------------------------------------

/// Video elementary stream descriptor matching `video_format_t` fields used by `InitES`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub bits_per_pixel: u8,
}

/// Elementary stream descriptor (`es_format_t`) passed to `es_out_Add`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

/// Pure-Rust `es_out_t` sink trait.
pub trait DemuxOutput {
    fn es_out_add(&mut self, fmt: &EsFormat) -> Option<EsId>;
    fn es_out_del(&mut self, id: EsId);
    fn es_out_set_pcr(&mut self, pcr: VlcTick);
    fn es_out_send(&mut self, id: EsId, frame: VlcFrame);
}

/// In-memory `DemuxOutput` collector useful for tests and headless verification.
#[derive(Debug, Default)]
pub struct RecordingDemuxOutput {
    next_id: u64,
    pub active_streams: HashMap<EsId, EsFormat>,
    pub deleted_streams: Vec<EsId>,
    pub pcrs: Vec<VlcTick>,
    pub frames: Vec<(EsId, VlcFrame)>,
}

impl RecordingDemuxOutput {
    pub fn new() -> Self {
        Self::default()
    }
}

impl DemuxOutput for RecordingDemuxOutput {
    fn es_out_add(&mut self, fmt: &EsFormat) -> Option<EsId> {
        self.next_id += 1;
        let id = self.next_id;
        self.active_streams.insert(id, *fmt);
        Some(id)
    }

    fn es_out_del(&mut self, id: EsId) {
        self.active_streams.remove(&id);
        self.deleted_streams.push(id);
    }

    fn es_out_set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn es_out_send(&mut self, id: EsId, frame: VlcFrame) {
        self.frames.push((id, frame));
    }
}

// ---------------------------------------------------------------------------
// Configuration, Capture Mode, and Control Queries
// ---------------------------------------------------------------------------

/// Access MRL shortcut mode (`screen://` vs `window://`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ScreenCaptureMode {
    Screen,
    Window { location: String },
}

/// Configuration variables inherited during `Open()`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenConfig {
    pub x11_display: Option<String>,
    pub fps: f32,
    pub left: i16,
    pub top: i16,
    pub width: u16,
    pub height: u16,
    pub follow_mouse: bool,
    pub live_caching_ms: i64,
}

impl Default for ScreenConfig {
    fn default() -> Self {
        Self {
            x11_display: None,
            fps: DEFAULT_FPS,
            left: DEFAULT_LEFT,
            top: DEFAULT_TOP,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            follow_mouse: DEFAULT_FOLLOW_MOUSE,
            live_caching_ms: DEFAULT_LIVE_CACHING_MS,
        }
    }
}

impl ScreenConfig {
    /// Builds a `ScreenConfig` from dynamic VLC option values, clamping integer ranges
    /// identically to the upstream `change_integer_range` declarations.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(VlcValue::String(s)) = vars.get(OPT_X11_DISPLAY) {
            cfg.x11_display = Some(s.clone());
        }
        if let Some(VlcValue::Float(fps)) = vars.get(OPT_SCREEN_FPS) {
            cfg.fps = *fps;
        }
        if let Some(VlcValue::Int(v)) = vars.get(OPT_SCREEN_LEFT) {
            cfg.left = (*v).clamp(COORD_MIN, COORD_MAX) as i16;
        }
        if let Some(VlcValue::Int(v)) = vars.get(OPT_SCREEN_TOP) {
            cfg.top = (*v).clamp(COORD_MIN, COORD_MAX) as i16;
        }
        if let Some(VlcValue::Int(v)) = vars.get(OPT_SCREEN_WIDTH) {
            cfg.width = (*v).clamp(DIM_MIN, DIM_MAX) as u16;
        }
        if let Some(VlcValue::Int(v)) = vars.get(OPT_SCREEN_HEIGHT) {
            cfg.height = (*v).clamp(DIM_MIN, DIM_MAX) as u16;
        }
        if let Some(VlcValue::Bool(b)) = vars.get(OPT_SCREEN_FOLLOW_MOUSE) {
            cfg.follow_mouse = *b;
        }
        if let Some(VlcValue::Int(ms)) = vars.get(OPT_LIVE_CACHING) {
            cfg.live_caching_ms = *ms;
        }
        cfg
    }
}

/// Control queries supported by `Control()` in `modules/access/screen/xcb.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlQuery {
    GetPosition,
    GetLength,
    GetTime,
    GetPtsDelay,
    CanPause,
    CanControlPace,
    CanControlRate,
    CanSeek,
    SetPauseState(bool),
    Unsupported(i32),
}

/// Return payload for `Control()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResult {
    Position(f32),
    Tick(VlcTick),
    Bool(bool),
    Ack,
}

/// Resolved capture rectangle after geometry clamping and mouse-follow calculation.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CaptureRegion {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

// ---------------------------------------------------------------------------
// Core Pure-Rust Logic Ported from `modules/access/screen/xcb.c`
// ---------------------------------------------------------------------------

/// Selects the `screen_num`-th screen from `XcbSetup::screens`.
pub fn select_screen(setup: &XcbSetup, screen_num: usize) -> Option<&XcbScreen> {
    setup.screens.get(screen_num)
}

/// Parses a `window://` MRL location (`strtoul(location, &end, 0)` with `<= 0xffffffff`).
pub fn parse_window_xid(location: &str) -> VlcResult<XcbWindowId> {
    let trimmed = location.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg(format!("bad X11 drawable {location}")));
    }

    let parsed = if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X"))
    {
        u64::from_str_radix(hex, 16)
    } else if trimmed.starts_with('0') && trimmed.len() > 1 {
        u64::from_str_radix(&trimmed[1..], 8)
    } else {
        trimmed.parse::<u64>()
    };

    match parsed {
        Ok(val) if val <= u64::from(u32::MAX) => Ok(val as u32),
        _ => Err(VlcError::InvalidArg(format!("bad X11 drawable {location}"))),
    }
}

/// Maps an X11 pixmap depth and `bits_per_pixel` to the VLC chroma FourCC (`InitES`).
pub fn resolve_pixmap_chroma(
    formats: &[XcbPixmapFormat],
    depth: u8,
) -> Option<(VlcFourcc, u8)> {
    for fmt in formats {
        if fmt.depth != depth {
            continue;
        }
        let chroma = match (fmt.depth, fmt.bits_per_pixel) {
            (32, 32) => Some(VLC_CODEC_ARGB),
            (24, 32) => Some(VLC_CODEC_XRGB),
            (24, 24) => Some(VLC_CODEC_RGB24),
            (16, 16) => Some(VLC_CODEC_RGB565),
            (15, 16) => Some(VLC_CODEC_RGB555),
            (8, 8) => Some(VLC_CODEC_RGB233),
            _ => None,
        };
        if let Some(c) = chroma {
            return Some((c, fmt.bits_per_pixel));
        }
    }
    None
}

/// Computes the effective `(x, y, width, height)` capture region for a frame (`Demux`).
pub fn compute_capture_region(
    geo: &XcbGeometry,
    req_x: i16,
    req_y: i16,
    req_w: u16,
    req_h: u16,
    follow_mouse: bool,
    pointer: Option<XcbPointer>,
) -> Option<CaptureRegion> {
    if follow_mouse {
        let ptr = pointer?;
        let geo_w = i32::from(geo.width);
        let geo_h = i32::from(geo.height);
        if geo_w == 0 || geo_h == 0 {
            return None;
        }

        let w = if req_w == 0 || req_w > geo.width {
            geo_w
        } else {
            i32::from(req_w)
        };
        let half_w = w / 2;
        let x = {
            let px = i32::from(ptr.win_x);
            if px < half_w {
                0
            } else if px >= geo_w - half_w {
                geo_w - w
            } else {
                px - half_w
            }
        };

        let h = if req_h == 0 || req_h > geo.height {
            geo_h
        } else {
            i32::from(req_h)
        };
        let half_h = h / 2;
        let y = {
            let py = i32::from(ptr.win_y);
            if py < half_h {
                0
            } else if py >= geo_h - half_h {
                geo_h - h
            } else {
                py - half_h
            }
        };

        Some(CaptureRegion {
            x,
            y,
            width: w as u32,
            height: h as u32,
        })
    } else {
        let x = i32::from(req_x);
        let max_w = i32::from(geo.width) - x;
        if max_w <= 0 {
            return None;
        }
        let w = if req_w == 0 || i32::from(req_w) > max_w {
            max_w as u32
        } else {
            u32::from(req_w)
        };

        let y = i32::from(req_y);
        let max_h = i32::from(geo.height) - y;
        if max_h <= 0 {
            return None;
        }
        let h = if req_h == 0 || i32::from(req_h) > max_h {
            max_h as u32
        } else {
            u32::from(req_h)
        };

        Some(CaptureRegion {
            x,
            y,
            width: w,
            height: h,
        })
    }
}

/// Pure-Rust equivalent of `demux_sys_t`.
#[derive(Debug)]
pub struct ScreenDemuxSys<B: XcbBackend> {
    pub conn: B,
    pub es: Option<EsId>,
    pub rate: f32,
    pub window: XcbWindowId,
    pub pixmap: XcbPixmapId,
    pub segment: XcbShmSegId,
    pub x: i16,
    pub y: i16,
    pub w: u16,
    pub h: u16,
    /// Actual bytes per pixel once `InitES` succeeds (bits per pixel `/ 8`).
    pub bpp: u8,
    pub shm: bool,
    pub follow_mouse: bool,
    pub cur_w: u16,
    pub cur_h: u16,
    pub interval: VlcTick,
    pub live_caching_ms: i64,
}

impl<B: XcbBackend> ScreenDemuxSys<B> {
    /// Probes and initializes the screen capture demuxer (`Open`).
    pub fn open(mut conn: B, mode: ScreenCaptureMode, config: ScreenConfig) -> VlcResult<Self> {
        if conn.has_error() {
            return Err(VlcError::Generic("XCB connection has error".into()));
        }

        let window = match mode {
            ScreenCaptureMode::Screen => {
                let snum = conn.default_screen_number();
                let scr = select_screen(conn.setup(), snum)
                    .ok_or_else(|| VlcError::Generic("bad X11 screen number".into()))?;
                scr.root
            }
            ScreenCaptureMode::Window { location } => {
                let xid = parse_window_xid(&location)?;
                let ver = conn.composite_query_version(0, 4).ok_or_else(|| {
                    VlcError::Unsupported("X Composite extension not available".into())
                })?;
                if ver.minor_version < 2 {
                    return Err(VlcError::Unsupported(
                        "X Composite extension not available".into(),
                    ));
                }
                conn.composite_redirect_window(xid, XcbCompositeRedirect::Automatic)?;
                xid
            }
        };

        let pixmap = conn.generate_id();
        let segment = conn.generate_id();
        let shm = conn.check_shm();

        let w = config.width;
        let h = config.height;
        // Following mouse is meaningless if width & height are dynamic.
        let follow_mouse = if w != 0 || h != 0 {
            config.follow_mouse
        } else {
            false
        };
        // X and Y are meaningless if following mouse.
        let (x, y) = if !follow_mouse {
            (config.left, config.top)
        } else {
            (0, 0)
        };

        if config.fps <= 0.0 || !config.fps.is_finite() {
            return Err(VlcError::InvalidArg("invalid screen-fps".into()));
        }
        let interval = ((CLOCK_FREQ as f64) / f64::from(config.fps)) as VlcTick;
        if interval <= 0 {
            return Err(VlcError::InvalidArg("screen-fps interval is zero".into()));
        }

        Ok(Self {
            conn,
            es: None,
            rate: config.fps,
            window,
            pixmap,
            segment,
            x,
            y,
            w,
            h,
            bpp: 0,
            shm,
            follow_mouse,
            cur_w: 0,
            cur_h: 0,
            interval,
            live_caching_ms: config.live_caching_ms,
        })
    }

    /// Initializes the video elementary stream (`InitES`) for the given dimensions and depth.
    pub fn init_es(
        &self,
        out: &mut dyn DemuxOutput,
        width: u16,
        height: u16,
        depth: u8,
    ) -> Option<(EsId, u8)> {
        let (chroma, bits_per_pixel) =
            resolve_pixmap_chroma(&self.conn.setup().pixmap_formats, depth)?;

        let frame_rate = (1000.0_f64 * f64::from(self.rate)).max(0.0) as u32;
        let fmt = EsFormat {
            category: EsCategory::Video,
            codec: chroma,
            video: VideoFormat {
                chroma,
                width: u32::from(width),
                height: u32::from(height),
                visible_width: u32::from(width),
                visible_height: u32::from(height),
                sar_num: 1,
                sar_den: 1,
                frame_rate,
                frame_rate_base: 1000,
                bits_per_pixel,
            },
        };

        out.es_out_add(&fmt).map(|id| (id, bits_per_pixel))
    }

    /// Executes one periodic capture iteration (`Demux`), returning `Ok(true)` if a frame was sent.
    pub fn demux_step(
        &mut self,
        out: &mut dyn DemuxOutput,
        timestamp: VlcTick,
    ) -> VlcResult<bool> {
        let Some(geo) = self.conn.get_geometry(self.window) else {
            return Err(VlcError::Generic(format!(
                "bad X11 drawable 0x{:08x}",
                self.window
            )));
        };

        let pointer = if self.follow_mouse {
            self.conn.query_pointer(self.window)
        } else {
            None
        };
        if self.follow_mouse && pointer.is_none() {
            return Ok(false);
        }

        let Some(region) = compute_capture_region(
            &geo,
            self.x,
            self.y,
            self.w,
            self.h,
            self.follow_mouse,
            pointer,
        ) else {
            return Ok(false);
        };

        let w = u16::try_from(region.width).unwrap_or(u16::MAX);
        let h = u16::try_from(region.height).unwrap_or(u16::MAX);

        if w != self.cur_w || h != self.cur_h {
            if let Some(old_es) = self.es.take() {
                out.es_out_del(old_es);
            }

            if self.window != geo.root {
                self.conn.free_pixmap(self.pixmap);
                self.conn
                    .composite_name_window_pixmap(self.window, self.pixmap)?;
                self.conn.create_pixmap(
                    geo.depth,
                    self.pixmap,
                    geo.root,
                    geo.width,
                    geo.height,
                )?;
            }

            if let Some((es_id, bits_per_pixel)) = self.init_es(out, w, h, geo.depth) {
                self.es = Some(es_id);
                self.cur_w = w;
                self.cur_h = h;
                self.bpp = bits_per_pixel / 8;
            }
        }

        let drawable = if self.window != geo.root {
            self.pixmap
        } else {
            self.window
        };

        let rx = i16::try_from(region.x).unwrap_or(i16::MIN);
        let ry = i16::try_from(region.y).unwrap_or(i16::MIN);

        let mut captured: Option<Vec<u8>> = None;
        if self.shm {
            let expected_size = usize::from(w)
                .checked_mul(usize::from(h))
                .and_then(|px| px.checked_mul(usize::from(self.bpp)));
            if expected_size.is_some() {
                captured = self
                    .conn
                    .get_image_shm(drawable, rx, ry, w, h, self.segment);
                self.conn.flush();
            }
        }

        if captured.is_none() {
            captured = self.conn.get_image(
                XcbImageFormat::ZPixmap,
                drawable,
                rx,
                ry,
                w,
                h,
                u32::MAX,
            );
        }

        let Some(data) = captured else {
            return Ok(false);
        };

        if let Some(es_id) = self.es {
            let mut frame = VlcFrame::new(data);
            frame.pts = timestamp;
            frame.dts = timestamp;
            out.es_out_set_pcr(frame.pts);
            out.es_out_send(es_id, frame);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Handles demux control queries (`Control`).
    pub fn control(&self, query: DemuxControlQuery) -> VlcResult<DemuxControlResult> {
        match query {
            DemuxControlQuery::GetPosition => Ok(DemuxControlResult::Position(0.0)),
            DemuxControlQuery::GetLength | DemuxControlQuery::GetTime => {
                Ok(DemuxControlResult::Tick(0))
            }
            DemuxControlQuery::GetPtsDelay => {
                Ok(DemuxControlResult::Tick(vlc_tick_from_ms(self.live_caching_ms)))
            }
            DemuxControlQuery::CanPause
            | DemuxControlQuery::CanControlPace
            | DemuxControlQuery::CanControlRate
            | DemuxControlQuery::CanSeek => Ok(DemuxControlResult::Bool(false)),
            DemuxControlQuery::SetPauseState(_) => Ok(DemuxControlResult::Ack),
            DemuxControlQuery::Unsupported(code) => Err(VlcError::Generic(format!(
                "unsupported demux control query {code}"
            ))),
        }
    }

    /// Releases resources associated with the demuxer (`Close`), returning the backend.
    pub fn close(mut self, out: Option<&mut dyn DemuxOutput>) -> B {
        if let (Some(out), Some(es_id)) = (out, self.es.take()) {
            out.es_out_del(es_id);
        }
        self.conn
    }
}

// ---------------------------------------------------------------------------
// Virtual In-Memory XCB Backend (for pure-Rust testing & simulation)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct VirtualXcbBackend {
    pub has_error: bool,
    pub setup: XcbSetup,
    pub default_screen: usize,
    pub shm_supported: bool,
    pub composite_version: Option<XcbCompositeVersion>,
    pub geometries: HashMap<XcbDrawableId, XcbGeometry>,
    pub pointer: Option<XcbPointer>,
    pub redirected_windows: Vec<(XcbWindowId, XcbCompositeRedirect)>,
    pub freed_pixmaps: Vec<XcbPixmapId>,
    pub named_window_pixmaps: Vec<(XcbWindowId, XcbPixmapId)>,
    pub created_pixmaps: Vec<(u8, XcbPixmapId, XcbDrawableId, u16, u16)>,
    pub shm_fails: bool,
    pub next_xid: u32,
    pub fill_byte: u8,
}

impl Default for VirtualXcbBackend {
    fn default() -> Self {
        let root = 0x0000_0100;
        let setup = XcbSetup {
            screens: vec![XcbScreen {
                root,
                width_in_pixels: 1920,
                height_in_pixels: 1080,
                root_depth: 24,
            }],
            pixmap_formats: vec![
                XcbPixmapFormat {
                    depth: 24,
                    bits_per_pixel: 32,
                    scanline_pad: 32,
                },
                XcbPixmapFormat {
                    depth: 32,
                    bits_per_pixel: 32,
                    scanline_pad: 32,
                },
            ],
        };
        let mut geometries = HashMap::new();
        geometries.insert(
            root,
            XcbGeometry {
                root,
                depth: 24,
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
        );
        Self {
            has_error: false,
            setup,
            default_screen: 0,
            shm_supported: true,
            composite_version: Some(XcbCompositeVersion {
                major_version: 0,
                minor_version: 4,
            }),
            geometries,
            pointer: Some(XcbPointer {
                win_x: 960,
                win_y: 540,
            }),
            redirected_windows: Vec::new(),
            freed_pixmaps: Vec::new(),
            named_window_pixmaps: Vec::new(),
            created_pixmaps: Vec::new(),
            shm_fails: false,
            next_xid: 0x0200_0001,
            fill_byte: 0xAA,
        }
    }
}

impl XcbBackend for VirtualXcbBackend {
    fn has_error(&self) -> bool {
        self.has_error
    }

    fn setup(&self) -> &XcbSetup {
        &self.setup
    }

    fn default_screen_number(&self) -> usize {
        self.default_screen
    }

    fn check_shm(&mut self) -> bool {
        self.shm_supported
    }

    fn composite_query_version(
        &mut self,
        _client_major: u32,
        _client_minor: u32,
    ) -> Option<XcbCompositeVersion> {
        self.composite_version
    }

    fn composite_redirect_window(
        &mut self,
        window: XcbWindowId,
        update: XcbCompositeRedirect,
    ) -> VlcResult<()> {
        self.redirected_windows.push((window, update));
        Ok(())
    }

    fn generate_id(&mut self) -> u32 {
        let id = self.next_xid;
        self.next_xid += 1;
        id
    }

    fn get_geometry(&mut self, drawable: XcbDrawableId) -> Option<XcbGeometry> {
        self.geometries.get(&drawable).copied()
    }

    fn query_pointer(&mut self, _window: XcbWindowId) -> Option<XcbPointer> {
        self.pointer
    }

    fn free_pixmap(&mut self, pixmap: XcbPixmapId) {
        self.freed_pixmaps.push(pixmap);
    }

    fn composite_name_window_pixmap(
        &mut self,
        window: XcbWindowId,
        pixmap: XcbPixmapId,
    ) -> VlcResult<()> {
        self.named_window_pixmaps.push((window, pixmap));
        Ok(())
    }

    fn create_pixmap(
        &mut self,
        depth: u8,
        pixmap: XcbPixmapId,
        drawable: XcbDrawableId,
        width: u16,
        height: u16,
    ) -> VlcResult<()> {
        self.created_pixmaps
            .push((depth, pixmap, drawable, width, height));
        Ok(())
    }

    fn get_image_shm(
        &mut self,
        drawable: XcbDrawableId,
        _x: i16,
        _y: i16,
        width: u16,
        height: u16,
        _segment: XcbShmSegId,
    ) -> Option<Vec<u8>> {
        if self.shm_fails || !self.shm_supported {
            return None;
        }
        let depth = self
            .geometries
            .values()
            .next()
            .map(|g| g.depth)
            .unwrap_or(24);
        let (_, bpp) = resolve_pixmap_chroma(&self.setup.pixmap_formats, depth)?;
        let _ = drawable;
        let len = usize::from(width) * usize::from(height) * usize::from(bpp / 8);
        Some(vec![self.fill_byte; len])
    }

    fn get_image(
        &mut self,
        _format: XcbImageFormat,
        _drawable: XcbDrawableId,
        _x: i16,
        _y: i16,
        width: u16,
        height: u16,
        _plane_mask: u32,
    ) -> Option<Vec<u8>> {
        let depth = self
            .geometries
            .values()
            .next()
            .map(|g| g.depth)
            .unwrap_or(24);
        let (_, bpp) = resolve_pixmap_chroma(&self.setup.pixmap_formats, depth)?;
        let len = usize::from(width) * usize::from(height) * usize::from(bpp / 8);
        Some(vec![self.fill_byte ^ 0x55; len])
    }

    fn flush(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pixmap_chroma_resolution_all_depths() {
        let formats = vec![
            XcbPixmapFormat { depth: 8, bits_per_pixel: 8, scanline_pad: 8 },
            XcbPixmapFormat { depth: 15, bits_per_pixel: 16, scanline_pad: 16 },
            XcbPixmapFormat { depth: 16, bits_per_pixel: 16, scanline_pad: 16 },
            XcbPixmapFormat { depth: 24, bits_per_pixel: 24, scanline_pad: 8 },
            XcbPixmapFormat { depth: 24, bits_per_pixel: 32, scanline_pad: 32 },
            XcbPixmapFormat { depth: 32, bits_per_pixel: 32, scanline_pad: 32 },
        ];

        assert_eq!(resolve_pixmap_chroma(&formats, 32), Some((VLC_CODEC_ARGB, 32)));
        assert_eq!(resolve_pixmap_chroma(&formats, 24), Some((VLC_CODEC_RGB24, 24)));
        assert_eq!(resolve_pixmap_chroma(&formats, 16), Some((VLC_CODEC_RGB565, 16)));
        assert_eq!(resolve_pixmap_chroma(&formats, 15), Some((VLC_CODEC_RGB555, 16)));
        assert_eq!(resolve_pixmap_chroma(&formats, 8), Some((VLC_CODEC_RGB233, 8)));
        assert_eq!(resolve_pixmap_chroma(&formats, 1), None);

        // 24-bit depth with 32 bpp maps to XRGB
        let xrgb_only = vec![XcbPixmapFormat { depth: 24, bits_per_pixel: 32, scanline_pad: 32 }];
        assert_eq!(resolve_pixmap_chroma(&xrgb_only, 24), Some((VLC_CODEC_XRGB, 32)));
    }

    #[test]
    fn test_capture_region_fixed_and_follow_mouse() {
        let geo = XcbGeometry {
            root: 1,
            depth: 24,
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };

        // Fixed region clamped to right/bottom edge
        let fixed = compute_capture_region(&geo, 1800, 1000, 300, 200, false, None);
        assert_eq!(
            fixed,
            Some(CaptureRegion { x: 1800, y: 1000, width: 120, height: 80 })
        );

        // Out-of-bounds origin returns None
        assert_eq!(compute_capture_region(&geo, 1920, 0, 100, 100, false, None), None);

        // Follow mouse near top-left clamps to (0, 0)
        let top_left = compute_capture_region(
            &geo,
            0,
            0,
            400,
            300,
            true,
            Some(XcbPointer { win_x: 50, win_y: 40 }),
        );
        assert_eq!(
            top_left,
            Some(CaptureRegion { x: 0, y: 0, width: 400, height: 300 })
        );

        // Follow mouse centered
        let centered = compute_capture_region(
            &geo,
            0,
            0,
            400,
            300,
            true,
            Some(XcbPointer { win_x: 960, win_y: 540 }),
        );
        assert_eq!(
            centered,
            Some(CaptureRegion { x: 760, y: 390, width: 400, height: 300 })
        );

        // Follow mouse near bottom-right clamps to (1520, 780)
        let bottom_right = compute_capture_region(
            &geo,
            0,
            0,
            400,
            300,
            true,
            Some(XcbPointer { win_x: 1900, win_y: 1070 }),
        );
        assert_eq!(
            bottom_right,
            Some(CaptureRegion { x: 1520, y: 780, width: 400, height: 300 })
        );
    }

    #[test]
    fn test_window_xid_parsing_and_composite_check() {
        assert_eq!(parse_window_xid("0x00400001"), Ok(0x0040_0001));
        assert_eq!(parse_window_xid("4194305"), Ok(4_194_305));
        assert_eq!(parse_window_xid("077"), Ok(63));
        assert!(parse_window_xid("0x100000000").is_err());
        assert!(parse_window_xid("not_a_window").is_err());

        let mut backend = VirtualXcbBackend::default();
        backend.composite_version = Some(XcbCompositeVersion {
            major_version: 0,
            minor_version: 1,
        });
        let res = ScreenDemuxSys::open(
            backend,
            ScreenCaptureMode::Window {
                location: "0x1234".to_string(),
            },
            ScreenConfig::default(),
        );
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
    }

    #[test]
    fn test_open_demux_resize_shm_fallback_and_control() {
        let mut backend = VirtualXcbBackend::default();
        let win_id: XcbWindowId = 0x0000_0200;
        backend.geometries.insert(
            win_id,
            XcbGeometry {
                root: 0x0000_0100,
                depth: 24,
                x: 10,
                y: 20,
                width: 640,
                height: 480,
            },
        );

        let config = ScreenConfig {
            fps: 10.0,
            width: 0,
            height: 0,
            follow_mouse: true, // forced false because width == 0 && height == 0
            live_caching_ms: 250,
            ..ScreenConfig::default()
        };

        let mut sys = ScreenDemuxSys::open(
            backend,
            ScreenCaptureMode::Window {
                location: format!("0x{win_id:x}"),
            },
            config,
        )
        .expect("window open should succeed");

        assert!(!sys.follow_mouse);
        assert_eq!(sys.interval, 100_000);
        assert_eq!(
            sys.control(DemuxControlQuery::GetPtsDelay).unwrap(),
            DemuxControlResult::Tick(vlc_tick_from_ms(250))
        );
        assert_eq!(
            sys.control(DemuxControlQuery::CanSeek).unwrap(),
            DemuxControlResult::Bool(false)
        );

        let mut out = RecordingDemuxOutput::new();
        assert!(sys.demux_step(&mut out, VLC_TICK_0 + 1_000).unwrap());
        assert_eq!(sys.cur_w, 640);
        assert_eq!(sys.cur_h, 480);
        assert_eq!(sys.bpp, 4);
        assert_eq!(out.frames.len(), 1);
        assert_eq!(out.frames[0].1.data.len(), 640 * 480 * 4);
        assert_eq!(out.frames[0].1.pts, VLC_TICK_0 + 1_000);

        // Simulate SHM failure fallback + window resize
        sys.conn.shm_fails = true;
        sys.conn.geometries.get_mut(&win_id).unwrap().width = 320;
        sys.conn.geometries.get_mut(&win_id).unwrap().height = 240;

        assert!(sys.demux_step(&mut out, VLC_TICK_0 + 101_000).unwrap());
        assert_eq!(sys.cur_w, 320);
        assert_eq!(sys.cur_h, 240);
        assert_eq!(out.deleted_streams.len(), 1);
        assert_eq!(out.frames.len(), 2);
        assert_eq!(out.frames[1].1.data.len(), 320 * 240 * 4);
        assert_eq!(out.frames[1].1.data[0], 0xAA ^ 0x55);

        let _backend = sys.close(Some(&mut out));
        assert!(out.active_streams.is_empty());
    }
}
