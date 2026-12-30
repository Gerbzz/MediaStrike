//! Pure-Rust port of `videolan/vlc` `modules/access/screen/screen.c`
//! (Screen capture access/demux module).
//!
//! Upstream provenance:
//! - Source: `modules/access/screen/screen.c` (with shared definitions from `screen.h`)
//! - Copyright (C) 2004-2008 VLC authors and VideoLAN
//! - Authors: Gildas Bazin <gbazin@videolan.org>,
//!   Antoine Cellerier <dionoea at videolan dot org>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::collections::HashMap;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Upstream module descriptor metadata (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_DESCRIPTION: &str = "Screen Input";
pub const MODULE_SHORTNAME: &str = "Screen";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_ACCESS";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: &[&str] = &["screen"];

/// Upstream UI option descriptions (`FPS_TEXT`, `FRAGS_TEXT`, `TOP_TEXT`, etc.).
pub const FPS_TEXT: &str = "Frame rate";
pub const FPS_LONGTEXT: &str = "Desired frame rate for the capture.";

pub const FRAGS_TEXT: &str = "Capture fragment size";
pub const FRAGS_LONGTEXT: &str = "Optimize the capture by fragmenting the screen in chunks \
of predefined height (16 might be a good value, and 0 means disabled).";

pub const TOP_TEXT: &str = "Region top row";
pub const TOP_LONGTEXT: &str = "Ordinate of the capture region in pixels.";

pub const LEFT_TEXT: &str = "Region left column";
pub const LEFT_LONGTEXT: &str = "Abscissa of the capture region in pixels.";

pub const WIDTH_TEXT: &str = "Capture region width";
pub const HEIGHT_TEXT: &str = "Capture region height";

pub const FOLLOW_MOUSE_TEXT: &str = "Follow the mouse";
pub const FOLLOW_MOUSE_LONGTEXT: &str = "Follow the mouse when capturing a subscreen.";

pub const MOUSE_TEXT: &str = "Mouse pointer image";
pub const MOUSE_LONGTEXT: &str =
    "If specified, will use the image to draw the mouse pointer on the capture.";

pub const DISPLAY_ID_TEXT: &str = "Display ID";
pub const DISPLAY_ID_LONGTEXT: &str =
    "Display ID. If not specified, main display ID is used.";

pub const INDEX_TEXT: &str = "Screen index";
pub const INDEX_LONGTEXT: &str =
    "Index of screen (1, 2, 3, ...). Alternative to Display ID.";

/// Upstream platform-dependent default frame rate (`SCREEN_FPS`).
pub const SCREEN_FPS_WINDOWS: f32 = 1.0;
pub const SCREEN_FPS_DEFAULT: f32 = 5.0;

#[cfg(target_os = "windows")]
pub const SCREEN_FPS: f32 = SCREEN_FPS_WINDOWS;
#[cfg(not(target_os = "windows"))]
pub const SCREEN_FPS: f32 = SCREEN_FPS_DEFAULT;

/// Default `"live-caching"` in milliseconds (`DEFAULT_PTS_DELAY / 1000` in VLC).
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// Common video chroma FourCC codes used by screen capture backends and mouse overlay.
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGB16: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB15: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_RGB8: VlcFourcc = VlcFourcc::from_bytes(*b"RGB2");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

/// Option kind for module option descriptor entries.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ScreenOptionKind {
    Float,
    Integer,
    Bool,
    LoadFile,
}

/// Static descriptor for a VLC module configuration option.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ScreenOptionDesc {
    pub name: &'static str,
    pub kind: ScreenOptionKind,
    pub text: &'static str,
    pub longtext: Option<&'static str>,
}

/// Complete list of options registered in `vlc_module_begin()` of `screen.c`.
pub const MODULE_OPTIONS: &[ScreenOptionDesc] = &[
    ScreenOptionDesc {
        name: "screen-fps",
        kind: ScreenOptionKind::Float,
        text: FPS_TEXT,
        longtext: Some(FPS_LONGTEXT),
    },
    ScreenOptionDesc {
        name: "screen-top",
        kind: ScreenOptionKind::Integer,
        text: TOP_TEXT,
        longtext: Some(TOP_LONGTEXT),
    },
    ScreenOptionDesc {
        name: "screen-left",
        kind: ScreenOptionKind::Integer,
        text: LEFT_TEXT,
        longtext: Some(LEFT_LONGTEXT),
    },
    ScreenOptionDesc {
        name: "screen-width",
        kind: ScreenOptionKind::Integer,
        text: WIDTH_TEXT,
        longtext: None,
    },
    ScreenOptionDesc {
        name: "screen-height",
        kind: ScreenOptionKind::Integer,
        text: HEIGHT_TEXT,
        longtext: None,
    },
    ScreenOptionDesc {
        name: "screen-follow-mouse",
        kind: ScreenOptionKind::Bool,
        text: FOLLOW_MOUSE_TEXT,
        longtext: Some(FOLLOW_MOUSE_LONGTEXT),
    },
    ScreenOptionDesc {
        name: "screen-mouse-image",
        kind: ScreenOptionKind::LoadFile,
        text: MOUSE_TEXT,
        longtext: Some(MOUSE_LONGTEXT),
    },
    ScreenOptionDesc {
        name: "screen-fragment-size",
        kind: ScreenOptionKind::Integer,
        text: FRAGS_TEXT,
        longtext: Some(FRAGS_LONGTEXT),
    },
    ScreenOptionDesc {
        name: "screen-display-id",
        kind: ScreenOptionKind::Integer,
        text: DISPLAY_ID_TEXT,
        longtext: Some(DISPLAY_ID_LONGTEXT),
    },
    ScreenOptionDesc {
        name: "screen-index",
        kind: ScreenOptionKind::Integer,
        text: INDEX_TEXT,
        longtext: Some(INDEX_LONGTEXT),
    },
];

/// Returns bits-per-pixel for common chromas (`vlc_fourcc_GetChromaBPP`).
pub const fn vlc_fourcc_get_chroma_bpp(chroma: VlcFourcc) -> u32 {
    match chroma {
        VLC_CODEC_RGBA | VLC_CODEC_BGRA | VLC_CODEC_ARGB | VLC_CODEC_ABGR | VLC_CODEC_RGB32 => 32,
        VLC_CODEC_RGB24 => 24,
        VLC_CODEC_RGB16 | VLC_CODEC_RGB15 => 16,
        VLC_CODEC_RGB8 | VLC_CODEC_GREY => 8,
        _ => 0,
    }
}

/// Converts a frame rate in Hz to the tick duration of one frame (`vlc_tick_rate_duration`).
///
/// Returns `0` for non-positive or non-finite frame rates.
pub fn vlc_tick_rate_duration(fps: f32) -> VlcTick {
    if !fps.is_finite() || fps <= 0.0 {
        return 0;
    }
    let ticks = (CLOCK_FREQ as f64 / f64::from(fps)).round();
    if ticks >= i64::MAX as f64 {
        i64::MAX
    } else if ticks <= 0.0 {
        0
    } else {
        ticks as VlcTick
    }
}

/// Converts a local filesystem path into a URI (`vlc_path2uri`).
///
/// Returns `None` if `path` is empty. If `path` already carries a URI scheme
/// (`<scheme>://`), it is returned unchanged.
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> Option<String> {
    if path.is_empty() {
        return None;
    }

    if let Some(pos) = path.find("://") {
        let candidate = &path[..pos];
        if !candidate.is_empty()
            && candidate
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
        {
            return Some(path.to_string());
        }
    }

    let scheme = scheme.unwrap_or("file");
    let normalized = path.replace('\\', "/");
    let mut uri = String::with_capacity(scheme.len() + 4 + normalized.len() * 2);
    uri.push_str(scheme);
    uri.push_str("://");

    let bytes = normalized.as_bytes();
    let is_windows_drive =
        bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';

    if is_windows_drive {
        uri.push('/');
    } else if !normalized.starts_with('/') {
        uri.push('/');
    }

    for (idx, &b) in bytes.iter().enumerate() {
        let keep_colon = is_windows_drive && idx == 1 && b == b':';
        if b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/')
            || keep_colon
        {
            uri.push(b as char);
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            uri.push('%');
            uri.push(HEX[(b >> 4) as usize] as char);
            uri.push(HEX[(b & 0x0f) as usize] as char);
        }
    }

    Some(uri)
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with the given chroma (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
        }
    }

    /// Resets format fields (`video_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: VideoFormat::default(),
        }
    }
}

/// Picture buffer (`picture_t`, used for `p_mouse` and `dst`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub data: Vec<u8>,
}

/// Opaque elementary stream identifier (`es_out_id_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct EsOutId(pub u64);

/// Elementary stream output sink (`es_out_t` subset used by `screen.c`).
pub trait EsOut {
    fn add(&mut self, fmt: &EsFormat) -> EsOutId;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, id: EsOutId, frame: VlcFrame);
}

/// In-memory `EsOut` implementation that records added ES formats, PCRs, and frames.
#[derive(Debug, Default)]
pub struct RecordingEsOut {
    next_id: u64,
    pub streams: Vec<(EsOutId, EsFormat)>,
    pub pcrs: Vec<VlcTick>,
    pub sent_frames: Vec<(EsOutId, VlcFrame)>,
}

impl RecordingEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl EsOut for RecordingEsOut {
    fn add(&mut self, fmt: &EsFormat) -> EsOutId {
        self.next_id += 1;
        let id = EsOutId(self.next_id);
        self.streams.push((id, fmt.clone()));
        id
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, id: EsOutId, frame: VlcFrame) {
        self.sent_frames.push((id, frame));
    }
}

/// Monotonic tick clock abstraction (`vlc_tick_now` / `vlc_tick_wait`).
pub trait TickClock {
    fn now(&self) -> VlcTick;
    fn wait_until(&mut self, deadline: VlcTick);
}

/// Real monotonic clock backed by `std::time::Instant` and `std::thread::sleep`.
#[derive(Debug, Copy, Clone, Default)]
pub struct SystemClock;

impl SystemClock {
    fn epoch() -> Instant {
        static EPOCH: OnceLock<Instant> = OnceLock::new();
        *EPOCH.get_or_init(Instant::now)
    }

    /// Returns monotonic VLC ticks (`vlc_tick_now`), anchored at `VLC_TICK_0`.
    pub fn tick_now() -> VlcTick {
        let us = Self::epoch()
            .elapsed()
            .as_micros()
            .min((i64::MAX - VLC_TICK_0) as u128) as i64;
        VLC_TICK_0.saturating_add(us)
    }
}

impl TickClock for SystemClock {
    fn now(&self) -> VlcTick {
        Self::tick_now()
    }

    fn wait_until(&mut self, deadline: VlcTick) {
        let now = self.now();
        if deadline > now {
            let delta_us = (deadline - now) as u64;
            thread::sleep(Duration::from_micros(delta_us));
        }
    }
}

/// Typed VLC variable store (`var_CreateGet*` / `var_Inherit*` in `screen.c`).
#[derive(Debug, Clone, Default)]
pub struct ScreenVars {
    vars: HashMap<String, VlcValue>,
}

impl ScreenVars {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a store pre-populated with all default option values from `screen.c`.
    pub fn with_defaults() -> Self {
        let mut s = Self::new();
        s.set("screen-fps", VlcValue::Float(SCREEN_FPS));
        s.set("screen-top", VlcValue::Int(0));
        s.set("screen-left", VlcValue::Int(0));
        s.set("screen-width", VlcValue::Int(0));
        s.set("screen-height", VlcValue::Int(0));
        s.set("screen-follow-mouse", VlcValue::Bool(false));
        s.set("screen-mouse-image", VlcValue::String(String::new()));
        s.set("screen-fragment-size", VlcValue::Int(0));
        s.set("screen-display-id", VlcValue::Int(0));
        s.set("screen-index", VlcValue::Int(0));
        s.set("live-caching", VlcValue::Int(DEFAULT_LIVE_CACHING_MS));
        s
    }

    pub fn set(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    pub fn get_float(&self, name: &str, default: f32) -> f32 {
        match self.vars.get(name) {
            Some(VlcValue::Float(v)) => *v,
            Some(VlcValue::Int(v)) => *v as f32,
            _ => default,
        }
    }

    pub fn get_integer(&self, name: &str, default: i64) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Float(v)) => *v as i64,
            _ => default,
        }
    }

    pub fn get_bool(&self, name: &str, default: bool) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => *v,
            Some(VlcValue::Int(v)) => *v != 0,
            _ => default,
        }
    }

    pub fn inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    pub fn inherit_integer(&self, name: &str, default: i64) -> i64 {
        self.get_integer(name, default)
    }
}

/// Demux private state (`demux_sys_t` in `screen.h` / `screen.c`).
#[derive(Debug, Clone, Default)]
pub struct DemuxSys {
    pub fmt: EsFormat,
    pub es: Option<EsOutId>,
    pub fps: f32,
    pub next_date: VlcTick,
    pub incr: VlcTick,
    pub start: VlcTick,
    pub follow_mouse: bool,
    pub screen_height: u32,
    pub screen_width: u32,
    pub top: u32,
    pub left: u32,
    pub height: u32,
    pub width: u32,
    pub mouse: Option<Picture>,
    pub dst: Option<Picture>,
    pub fragment_size: u32,
    pub display_id: u32,
    pub screen_index: u32,
}

impl DemuxSys {
    /// Updates `left` and `top` to keep the subscreen centered on `(x, y)`
    /// clamped within `[0, screen_width - width]` x `[0, screen_height - height]`
    /// (`FollowMouse` in `screen.c`).
    pub fn follow_mouse_at(&mut self, x: i32, y: i32) {
        let half_w = i64::from(self.width / 2);
        let half_h = i64::from(self.height / 2);

        let centered_x = (i64::from(x) - half_w).max(0) as u64;
        let max_left = u64::from(self.screen_width.saturating_sub(self.width));
        self.left = centered_x.min(max_left) as u32;

        let centered_y = (i64::from(y) - half_h).max(0) as u64;
        let max_top = u64::from(self.screen_height.saturating_sub(self.height));
        self.top = centered_y.min(max_top) as u32;
    }
}

/// Platform capture operations (`struct screen_capture_operations` in `screen.h`).
pub trait ScreenCaptureOps {
    /// Captures a single frame block (`ops->capture`), returning `None` if no frame is available.
    fn capture(&mut self, sys: &mut DemuxSys) -> Option<VlcFrame>;

    /// Releases backend-specific resources (`ops->close`).
    fn close(&mut self);
}

/// Platform capture initializer (`screen_InitCapture` and optional mouse image loader).
pub trait ScreenBackend {
    /// Initializes capture hardware/display state and populates `sys.fmt` (`screen_InitCapture`).
    fn init_capture(&mut self, sys: &mut DemuxSys) -> VlcResult<Box<dyn ScreenCaptureOps>>;

    /// Loads an RGBA mouse pointer image from `url` (`image_ReadUrl`).
    fn load_mouse_image(&mut self, url: &str) -> VlcResult<Picture> {
        Err(VlcError::Unsupported(format!(
            "mouse pointer image loading not available for {url}"
        )))
    }
}

/// Result status of a single `Demux` iteration (`VLC_DEMUXER_SUCCESS` = 1).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    /// Frame was captured and dispatched (or skipped cleanly on empty capture).
    Success = 1,
}

/// Control query codes handled by `Control()` in `screen.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxQuery {
    CanPause,
    CanSeek,
    CanControlPace,
    GetPtsDelay,
    GetTime,
    Other(i32),
}

/// Reply payload produced by `Control()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlReply {
    Bool(bool),
    Tick(VlcTick),
}

/// Pure-Rust representation of the `screen.c` demux/access instance.
pub struct ScreenDemux<C: TickClock = SystemClock, O: EsOut = RecordingEsOut> {
    pub sys: DemuxSys,
    ops: Option<Box<dyn ScreenCaptureOps>>,
    vars: ScreenVars,
    clock: C,
    out: Option<O>,
}

impl<C: TickClock, O: EsOut> ScreenDemux<C, O> {
    /// Opens the screen capture demuxer (`Open` in `screen.c`).
    pub fn open(
        vars: ScreenVars,
        backend: &mut dyn ScreenBackend,
        mut out: O,
        clock: C,
    ) -> VlcResult<Self> {
        let fps = vars.get_float("screen-fps", SCREEN_FPS);
        let incr = vlc_tick_rate_duration(fps);
        if incr <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid screen-fps value: {fps}"
            )));
        }

        let top = parse_u32_var(&vars, "screen-top")?;
        let left = parse_u32_var(&vars, "screen-left")?;
        let width = parse_u32_var(&vars, "screen-width")?;
        let height = parse_u32_var(&vars, "screen-height")?;
        let fragment_size = parse_u32_var(&vars, "screen-fragment-size").unwrap_or(0);
        let display_id = parse_u32_var(&vars, "screen-display-id").unwrap_or(0);
        let screen_index = parse_u32_var(&vars, "screen-index").unwrap_or(0);

        let mut sys = DemuxSys {
            fmt: EsFormat::default(),
            es: None,
            fps,
            next_date: VLC_TICK_INVALID,
            incr,
            start: VLC_TICK_INVALID,
            follow_mouse: false,
            screen_height: 0,
            screen_width: 0,
            top,
            left,
            height,
            width,
            mouse: None,
            dst: None,
            fragment_size,
            display_id,
            screen_index,
        };

        let mut ops = backend.init_capture(&mut sys)?;

        if sys.left >= sys.fmt.video.width || sys.top >= sys.fmt.video.height {
            ops.close();
            return Err(VlcError::Generic(
                "subscreen left/top out of range".to_string(),
            ));
        }

        if sys.width == 0 {
            sys.width = sys.fmt.video.width - sys.left;
        }
        if sys.height == 0 {
            sys.height = sys.fmt.video.height - sys.top;
        }

        let right_overflow = sys
            .left
            .checked_add(sys.width)
            .is_none_or(|right| right > sys.fmt.video.width);
        let bottom_overflow = sys
            .top
            .checked_add(sys.height)
            .is_none_or(|bottom| bottom > sys.fmt.video.height);

        if right_overflow || bottom_overflow {
            ops.close();
            return Err(VlcError::Generic(
                "subscreen region overflows the screen".to_string(),
            ));
        }

        sys.screen_width = sys.fmt.video.width;
        sys.screen_height = sys.fmt.video.height;
        sys.fmt.video.width = sys.width;
        sys.fmt.video.visible_width = sys.width;
        sys.fmt.video.height = sys.height;
        sys.fmt.video.visible_height = sys.height;
        sys.follow_mouse = vars.get_bool("screen-follow-mouse", false);

        if let Some(mousefile) = vars.inherit_string("screen-mouse-image") {
            if let Some(mouse_url) = vlc_path2uri(&mousefile, None) {
                if let Ok(pic) = backend.load_mouse_image(&mouse_url) {
                    sys.mouse = Some(pic);
                }
            }
        }

        let es = out.add(&sys.fmt);
        sys.es = Some(es);
        sys.start = clock.now();

        Ok(Self {
            sys,
            ops: Some(ops),
            vars,
            clock,
            out: Some(out),
        })
    }

    /// Captures and outputs one screen frame (`Demux` in `screen.c`).
    pub fn demux(&mut self) -> VlcResult<DemuxStatus> {
        let es = self
            .sys
            .es
            .ok_or_else(|| VlcError::Generic("missing elementary stream".to_string()))?;
        let ops = self
            .ops
            .as_mut()
            .ok_or_else(|| VlcError::Generic("screen capture closed".to_string()))?;

        if self.sys.next_date == VLC_TICK_INVALID {
            self.sys.next_date = self.clock.now();
        }

        // Frame skipping if necessary
        let extra_frames = (self.clock.now() - self.sys.next_date) / self.sys.incr;
        self.sys.next_date = self
            .sys
            .next_date
            .saturating_add(extra_frames.saturating_mul(self.sys.incr));

        self.clock.wait_until(self.sys.next_date);

        let Some(mut block) = ops.capture(&mut self.sys) else {
            self.sys.next_date = self.sys.next_date.saturating_add(self.sys.incr);
            return Ok(DemuxStatus::Success);
        };

        // Ensure the output DTS matches our ticks if the capture took too long
        let extra_frames = (self.clock.now() - self.sys.next_date) / self.sys.incr;
        self.sys.next_date = self
            .sys
            .next_date
            .saturating_add(extra_frames.saturating_mul(self.sys.incr));

        let out = self
            .out
            .as_mut()
            .ok_or_else(|| VlcError::Generic("screen output closed".to_string()))?;

        block.dts = self.sys.next_date;
        block.pts = self.sys.next_date;

        out.set_pcr(block.pts);
        out.send(es, block);

        self.sys.next_date = self.sys.next_date.saturating_add(self.sys.incr);

        Ok(DemuxStatus::Success)
    }

    /// Handles demux control queries (`Control` in `screen.c`).
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxQuery::CanPause | DemuxQuery::CanSeek | DemuxQuery::CanControlPace => {
                Ok(DemuxControlReply::Bool(false))
            }
            DemuxQuery::GetPtsDelay => {
                let caching_ms = self
                    .vars
                    .inherit_integer("live-caching", DEFAULT_LIVE_CACHING_MS);
                Ok(DemuxControlReply::Tick(vlc_tick_from_ms(caching_ms)))
            }
            DemuxQuery::GetTime => Ok(DemuxControlReply::Tick(
                self.clock.now().saturating_sub(self.sys.start),
            )),
            DemuxQuery::Other(code) => Err(VlcError::Generic(format!(
                "unsupported demux control query: {code}"
            ))),
        }
    }

    /// Updates subscreen coordinates to follow the mouse (`FollowMouse` in `screen.c`).
    pub fn follow_mouse(&mut self, x: i32, y: i32) {
        self.sys.follow_mouse_at(x, y);
    }

    /// Provides read-only access to the `EsOut` sink.
    pub fn out(&self) -> Option<&O> {
        self.out.as_ref()
    }

    /// Provides read-only access to the clock.
    pub fn clock(&self) -> &C {
        &self.clock
    }

    /// Explicitly closes capture resources (`Close` in `screen.c`).
    pub fn close(mut self) -> O {
        if let Some(mut ops) = self.ops.take() {
            ops.close();
        }
        self.sys.mouse = None;
        self.sys.dst = None;
        self.out
            .take()
            .expect("elementary stream output missing on close")
    }
}

impl<C: TickClock, O: EsOut> Drop for ScreenDemux<C, O> {
    fn drop(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            ops.close();
        }
    }
}

fn parse_u32_var(vars: &ScreenVars, name: &str) -> VlcResult<u32> {
    let val = vars.get_integer(name, 0);
    u32::try_from(val)
        .map_err(|_| VlcError::Generic(format!("{name} value out of range: {val}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Debug, Clone)]
    struct MockClock {
        now: Rc<Cell<VlcTick>>,
        capture_cost: VlcTick,
    }

    impl MockClock {
        fn new(start: VlcTick, capture_cost: VlcTick) -> Self {
            Self {
                now: Rc::new(Cell::new(start)),
                capture_cost,
            }
        }

        fn advance(&self, dt: VlcTick) {
            self.now.set(self.now.get().saturating_add(dt));
        }
    }

    impl TickClock for MockClock {
        fn now(&self) -> VlcTick {
            self.now.get()
        }

        fn wait_until(&mut self, deadline: VlcTick) {
            if deadline > self.now.get() {
                self.now.set(deadline);
            }
        }
    }

    struct MockCaptureOps {
        clock: MockClock,
        frames_to_emit: Vec<Option<Vec<u8>>>,
        closed: Rc<Cell<bool>>,
    }

    impl ScreenCaptureOps for MockCaptureOps {
        fn capture(&mut self, _sys: &mut DemuxSys) -> Option<VlcFrame> {
            self.clock.advance(self.clock.capture_cost);
            if self.frames_to_emit.is_empty() {
                return Some(VlcFrame::new(vec![1, 2, 3, 4]));
            }
            self.frames_to_emit.remove(0).map(VlcFrame::new)
        }

        fn close(&mut self) {
            self.closed.set(true);
        }
    }

    struct MockBackend {
        width: u32,
        height: u32,
        chroma: VlcFourcc,
        clock: MockClock,
        frames: Vec<Option<Vec<u8>>>,
        closed: Rc<Cell<bool>>,
        mouse_pic: Option<Picture>,
    }

    impl ScreenBackend for MockBackend {
        fn init_capture(&mut self, sys: &mut DemuxSys) -> VlcResult<Box<dyn ScreenCaptureOps>> {
            sys.fmt.category = EsCategory::Video;
            sys.fmt.codec = self.chroma;
            sys.fmt.video = VideoFormat {
                chroma: self.chroma,
                width: self.width,
                height: self.height,
                visible_width: self.width,
                visible_height: self.height,
            };
            Ok(Box::new(MockCaptureOps {
                clock: self.clock.clone(),
                frames_to_emit: std::mem::take(&mut self.frames),
                closed: Rc::clone(&self.closed),
            }))
        }

        fn load_mouse_image(&mut self, _url: &str) -> VlcResult<Picture> {
            self.mouse_pic
                .clone()
                .ok_or_else(|| VlcError::NotFound("no mock mouse image".to_string()))
        }
    }

    #[test]
    fn test_subscreen_validation_and_defaults() {
        let clock = MockClock::new(1_000_000, 0);
        let closed = Rc::new(Cell::new(false));

        // 1. Out-of-range left/top closes backend ops and fails.
        let mut vars = ScreenVars::with_defaults();
        vars.set("screen-left", VlcValue::Int(1920));
        let mut backend = MockBackend {
            width: 1920,
            height: 1080,
            chroma: VLC_CODEC_BGRA,
            clock: clock.clone(),
            frames: vec![],
            closed: Rc::clone(&closed),
            mouse_pic: None,
        };
        assert!(ScreenDemux::open(vars, &mut backend, RecordingEsOut::new(), clock.clone()).is_err());
        assert!(closed.get());

        // 2. Overflowing width fails cleanly.
        let closed2 = Rc::new(Cell::new(false));
        let mut vars = ScreenVars::with_defaults();
        vars.set("screen-left", VlcValue::Int(1000));
        vars.set("screen-width", VlcValue::Int(1000));
        let mut backend2 = MockBackend {
            width: 1920,
            height: 1080,
            chroma: VLC_CODEC_BGRA,
            clock: clock.clone(),
            frames: vec![],
            closed: Rc::clone(&closed2),
            mouse_pic: None,
        };
        assert!(ScreenDemux::open(vars, &mut backend2, RecordingEsOut::new(), clock.clone()).is_err());
        assert!(closed2.get());

        // 3. Zero width/height defaults to remaining screen extent.
        let closed3 = Rc::new(Cell::new(false));
        let mut vars = ScreenVars::with_defaults();
        vars.set("screen-left", VlcValue::Int(120));
        vars.set("screen-top", VlcValue::Int(80));
        vars.set("screen-follow-mouse", VlcValue::Bool(true));
        let mut backend3 = MockBackend {
            width: 1920,
            height: 1080,
            chroma: VLC_CODEC_BGRA,
            clock: clock.clone(),
            frames: vec![],
            closed: Rc::clone(&closed3),
            mouse_pic: None,
        };
        let demux = ScreenDemux::open(vars, &mut backend3, RecordingEsOut::new(), clock).unwrap();
        assert_eq!(demux.sys.screen_width, 1920);
        assert_eq!(demux.sys.screen_height, 1080);
        assert_eq!(demux.sys.width, 1800);
        assert_eq!(demux.sys.height, 1000);
        assert_eq!(demux.sys.fmt.video.visible_width, 1800);
        assert_eq!(demux.sys.fmt.video.visible_height, 1000);
        assert!(demux.sys.follow_mouse);
        demux.close();
        assert!(closed3.get());
    }

    #[test]
    fn test_follow_mouse_clamping() {
        let mut sys = DemuxSys {
            screen_width: 1920,
            screen_height: 1080,
            width: 640,
            height: 480,
            ..Default::default()
        };

        sys.follow_mouse_at(100, 100);
        assert_eq!((sys.left, sys.top), (0, 0));

        sys.follow_mouse_at(960, 540);
        assert_eq!((sys.left, sys.top), (640, 300));

        sys.follow_mouse_at(5000, 5000);
        assert_eq!((sys.left, sys.top), (1280, 600));

        sys.follow_mouse_at(-50, -50);
        assert_eq!((sys.left, sys.top), (0, 0));
    }

    #[test]
    fn test_demux_frame_skipping_and_pcr() {
        // 5 fps => incr = 200_000 us. Capture costs 450_000 us (2 extra frames skipped).
        let clock = MockClock::new(1_000_000, 450_000);
        let closed = Rc::new(Cell::new(false));
        let mut vars = ScreenVars::with_defaults();
        vars.set("screen-fps", VlcValue::Float(5.0));

        let mut backend = MockBackend {
            width: 800,
            height: 600,
            chroma: VLC_CODEC_RGB32,
            clock: clock.clone(),
            frames: vec![Some(vec![0xaa, 0xbb]), None, Some(vec![0xcc, 0xdd])],
            closed,
            mouse_pic: None,
        };

        let mut demux =
            ScreenDemux::open(vars, &mut backend, RecordingEsOut::new(), clock).unwrap();
        assert_eq!(demux.sys.incr, 200_000);

        // Frame 1: next_date starts at 1_000_000, capture takes 450_000 => skips 2 frames => pts = 1_400_000
        assert_eq!(demux.demux().unwrap(), DemuxStatus::Success);
        // Frame 2 (None): next_date was 1_600_000, capture returns None => advances to 1_800_000 without sending
        assert_eq!(demux.demux().unwrap(), DemuxStatus::Success);
        // Frame 3: clock is at 2_050_000, next_date advances by 1 extra frame to 2_000_000, capture takes 450_000 => 2_400_000
        assert_eq!(demux.demux().unwrap(), DemuxStatus::Success);

        let out = demux.close();
        assert_eq!(out.pcrs, vec![1_400_000, 2_400_000]);
        assert_eq!(out.sent_frames.len(), 2);
        assert_eq!(out.sent_frames[0].1.pts, 1_400_000);
        assert_eq!(out.sent_frames[0].1.dts, 1_400_000);
        assert_eq!(out.sent_frames[1].1.pts, 2_400_000);
    }

    #[test]
    fn test_control_queries_and_helpers() {
        let clock = MockClock::new(500_000, 0);
        let closed = Rc::new(Cell::new(false));
        let mut vars = ScreenVars::with_defaults();
        vars.set("live-caching", VlcValue::Int(250));
        vars.set(
            "screen-mouse-image",
            VlcValue::String(r"C:\icons\my cursor.png".to_string()),
        );

        let mut backend = MockBackend {
            width: 640,
            height: 480,
            chroma: VLC_CODEC_RGBA,
            clock: clock.clone(),
            frames: vec![],
            closed,
            mouse_pic: Some(Picture {
                format: VideoFormat::init(VLC_CODEC_RGBA),
                data: vec![255; 16],
            }),
        };

        let demux =
            ScreenDemux::open(vars, &mut backend, RecordingEsOut::new(), clock.clone()).unwrap();
        assert!(demux.sys.mouse.is_some());
        assert_eq!(
            demux.control(DemuxQuery::CanPause).unwrap(),
            DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::CanSeek).unwrap(),
            DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::CanControlPace).unwrap(),
            DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay).unwrap(),
            DemuxControlReply::Tick(vlc_tick_from_ms(250))
        );

        clock.advance(123_456);
        assert_eq!(
            demux.control(DemuxQuery::GetTime).unwrap(),
            DemuxControlReply::Tick(123_456)
        );
        assert!(demux.control(DemuxQuery::Other(999)).is_err());

        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_RGBA), 32);
        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_RGB24), 24);
        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_RGB16), 16);
        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_GREY), 8);
        assert_eq!(vlc_tick_rate_duration(5.0), 200_000);
        assert_eq!(vlc_tick_rate_duration(0.0), 0);
        assert_eq!(
            vlc_path2uri(r"C:\icons\my cursor.png", None).as_deref(),
            Some("file:///C:/icons/my%20cursor.png")
        );
        assert_eq!(
            vlc_path2uri("file:///tmp/pointer.png", None).as_deref(),
            Some("file:///tmp/pointer.png")
        );
        assert_eq!(vlc_path2uri("", None), None);
    }
}
