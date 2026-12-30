//! Pure-Rust port of `videolan/vlc` `modules/access/screen/wayland.c`
//! ("Wayland screenshooter extension module for VLC media player").
//!
//! Upstream copyright and license provenance:
//! Copyright © 2014 Rémi Denis-Courmont
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! as published by the Free Software Foundation.

use std::fmt;

use crate::prelude::*;

/// Upstream VLC module metadata constants (`vlc_module_begin ()`).
pub const MODULE_SHORTNAME: &str = "Screen";
pub const MODULE_DESCRIPTION: &str = "Screen capture (with Wayland)";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "screen";
pub const CAPTURE_THREAD_NAME: &str = "vlc-scr-wayland";

/// Default configuration option values and bounds (`add_float`, `add_integer`, `change_integer_range`).
pub const DEFAULT_SCREEN_FPS: f32 = 2.0;
pub const DEFAULT_SCREEN_LEFT: i32 = 0;
pub const DEFAULT_SCREEN_TOP: i32 = 0;
pub const DEFAULT_SCREEN_WIDTH: i32 = 0;
pub const DEFAULT_SCREEN_HEIGHT: i32 = 0;
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;
pub const DEFAULT_PAGE_SIZE: usize = 4096;

pub const SCREEN_OFFSET_MIN: i32 = -32768;
pub const SCREEN_OFFSET_MAX: i32 = 32767;
pub const SCREEN_SIZE_MIN: i32 = 0;
pub const SCREEN_SIZE_MAX: i32 = 65535;

/// Minimum scaled rate threshold (`1000.f * sys->rate <= 0x1.p-30` in `Open`).
pub const MIN_SCALED_RATE: f32 = 1.0 / ((1_u64 << 30) as f32);

/// Wayland `wl_output::mode::current` flag (`WL_OUTPUT_MODE_CURRENT`).
pub const WL_OUTPUT_MODE_CURRENT: u32 = 0x1;

/// Wayland `wl_shm::format::xrgb8888` (`WL_SHM_FORMAT_XRGB8888`).
pub const WL_SHM_FORMAT_XRGB8888: u32 = 1;

/// VLC BGRX chroma FourCC (`VLC_CODEC_BGRX`).
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");

/// Wayland interface names bound in `registry_global_cb`.
pub const IFACE_WL_OUTPUT: &str = "wl_output";
pub const IFACE_WL_SHM: &str = "wl_shm";
pub const IFACE_SCREENSHOOTER: &str = "screenshooter";

/// Configuration inherited by `Open` via `var_Inherit*`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenCaptureConfig {
    /// `wl-display`: Wayland display socket name (`None` uses default display).
    pub wl_display: Option<String>,
    /// `screen-fps`: Capture frame rate in Hz.
    pub rate: f32,
    /// `screen-left`: Requested horizontal offset in pixels.
    pub x: i32,
    /// `screen-top`: Requested vertical offset in pixels.
    pub y: i32,
    /// `screen-width`: Requested capture width in pixels (`0` for full width).
    pub w: i32,
    /// `screen-height`: Requested capture height in pixels (`0` for full height).
    pub h: i32,
    /// `live-caching`: Live caching delay in milliseconds.
    pub live_caching_ms: i64,
    /// Host memory page size (`sysconf(_SC_PAGE_SIZE)`), used to compute `pagemask`.
    pub page_size: usize,
}

impl Default for ScreenCaptureConfig {
    fn default() -> Self {
        Self {
            wl_display: None,
            rate: DEFAULT_SCREEN_FPS,
            x: DEFAULT_SCREEN_LEFT,
            y: DEFAULT_SCREEN_TOP,
            w: DEFAULT_SCREEN_WIDTH,
            h: DEFAULT_SCREEN_HEIGHT,
            live_caching_ms: DEFAULT_LIVE_CACHING_MS,
            page_size: DEFAULT_PAGE_SIZE,
        }
    }
}

impl ScreenCaptureConfig {
    /// Computes `pagemask = page_size - 1`, clamping invalid non-power-of-two sizes safely.
    pub fn pagemask(&self) -> usize {
        if self.page_size.is_power_of_two() && self.page_size > 0 {
            self.page_size - 1
        } else {
            DEFAULT_PAGE_SIZE - 1
        }
    }

    /// Validates configuration constraints enforced in `Open()` and module option ranges.
    pub fn validate(&self) -> VlcResult<()> {
        if !self.rate.is_finite() || 1000.0_f32 * self.rate <= MIN_SCALED_RATE {
            return Err(VlcError::InvalidArg(format!(
                "invalid screen-fps rate: {}",
                self.rate
            )));
        }
        if !(SCREEN_OFFSET_MIN..=SCREEN_OFFSET_MAX).contains(&self.x) {
            return Err(VlcError::InvalidArg(format!(
                "screen-left {} outside [{SCREEN_OFFSET_MIN}, {SCREEN_OFFSET_MAX}]",
                self.x
            )));
        }
        if !(SCREEN_OFFSET_MIN..=SCREEN_OFFSET_MAX).contains(&self.y) {
            return Err(VlcError::InvalidArg(format!(
                "screen-top {} outside [{SCREEN_OFFSET_MIN}, {SCREEN_OFFSET_MAX}]",
                self.y
            )));
        }
        if !(SCREEN_SIZE_MIN..=SCREEN_SIZE_MAX).contains(&self.w) {
            return Err(VlcError::InvalidArg(format!(
                "screen-width {} outside [{SCREEN_SIZE_MIN}, {SCREEN_SIZE_MAX}]",
                self.w
            )));
        }
        if !(SCREEN_SIZE_MIN..=SCREEN_SIZE_MAX).contains(&self.h) {
            return Err(VlcError::InvalidArg(format!(
                "screen-height {} outside [{SCREEN_SIZE_MIN}, {SCREEN_SIZE_MAX}]",
                self.h
            )));
        }
        if self.page_size == 0 || !self.page_size.is_power_of_two() {
            return Err(VlcError::InvalidArg(format!(
                "page_size {} must be a positive power of two",
                self.page_size
            )));
        }
        Ok(())
    }
}

/// Output geometry event payload delivered to `output_geometry_cb`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaylandOutputGeometry {
    pub x: i32,
    pub y: i32,
    pub physical_width_mm: i32,
    pub physical_height_mm: i32,
    pub subpixel: i32,
    pub vendor: String,
    pub model: String,
    pub transform: i32,
}

/// Output mode event payload delivered to `output_mode_cb`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct WaylandOutputMode {
    pub flags: u32,
    pub width: i32,
    pub height: i32,
    pub refresh_mhz: i32,
}

/// Elementary stream video format produced by `output_mode_cb`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaylandEsFormat {
    pub id: u64,
    pub category: EsCategory,
    pub chroma: VlcFourcc,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub width: i32,
    pub height: i32,
    pub visible_width: i32,
    pub visible_height: i32,
}

/// Display error decoded by `DisplayError()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaylandDisplayError {
    None,
    Protocol {
        code: i32,
        interface: String,
        object_id: u32,
    },
    Fatal {
        errno: i32,
        message: String,
    },
}

impl WaylandDisplayError {
    pub fn is_error(&self) -> bool {
        !matches!(self, Self::None)
    }
}

impl fmt::Display for WaylandDisplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => write!(f, "no display error"),
            Self::Protocol {
                code,
                interface,
                object_id,
            } => write!(
                f,
                "display protocol error {code} on {interface} object {object_id}"
            ),
            Self::Fatal { errno, message } => {
                write!(f, "display fatal error ({errno}): {message}")
            }
        }
    }
}

/// Wayland registry singleton bindings discovered during `Open()`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WaylandRegistryState {
    pub output: Option<u32>,
    pub shm: Option<u32>,
    pub screenshooter: Option<u32>,
    pub removed: Vec<u32>,
}

impl WaylandRegistryState {
    /// Handles `registry_global_cb`, binding `wl_output`, `wl_shm`, and `screenshooter`.
    pub fn on_global(&mut self, name: u32, iface: &str, _version: u32) {
        match iface {
            IFACE_WL_OUTPUT => self.output = Some(name),
            IFACE_WL_SHM => self.shm = Some(name),
            IFACE_SCREENSHOOTER => self.screenshooter = Some(name),
            _ => {}
        }
    }

    /// Handles `registry_global_remove_cb`.
    pub fn on_global_remove(&mut self, name: u32) {
        self.removed.push(name);
        if self.output == Some(name) {
            self.output = None;
        }
        if self.shm == Some(name) {
            self.shm = None;
        }
        if self.screenshooter == Some(name) {
            self.screenshooter = None;
        }
    }

    /// True when all three required singletons are bound.
    pub fn is_complete(&self) -> bool {
        self.output.is_some() && self.shm.is_some() && self.screenshooter.is_some()
    }
}

/// Shared memory buffer geometry computed in `Shoot()`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct ShmBufferLayout {
    pub width: i32,
    pub height: i32,
    pub pitch: u32,
    pub aligned_size: usize,
    pub skip_bytes: usize,
    pub format: u32,
}

/// Computes `pitch`, page-aligned allocation `size`, and crop `skip` bytes as in `Shoot()`.
///
/// Upstream allocates one extra scanline (`height + 1`) to guard against overflow when
/// `screen-left > 0`, then rounds up to the nearest page boundary via `pagemask`.
pub fn compute_shm_buffer_layout(
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    pagemask: usize,
) -> VlcResult<ShmBufferLayout> {
    if width <= 0 || height <= 0 {
        return Err(VlcError::InvalidArg(format!(
            "capture dimensions must be positive, got {width}x{height}"
        )));
    }
    let w_u = width as u32;
    let h_u = height as u32;
    let pitch = w_u
        .checked_mul(4)
        .ok_or_else(|| VlcError::InvalidArg("pitch overflow".to_string()))?;
    let rows = (h_u as usize)
        .checked_add(1)
        .ok_or_else(|| VlcError::InvalidArg("height overflow".to_string()))?;
    let raw_size = (pitch as usize)
        .checked_mul(rows)
        .ok_or_else(|| VlcError::InvalidArg("buffer size overflow".to_string()))?;
    let aligned_size = raw_size
        .checked_add(pagemask)
        .map(|s| s & !pagemask)
        .ok_or_else(|| VlcError::InvalidArg("aligned buffer size overflow".to_string()))?;

    let skip_pixels = (y as i64) * (width as i64) + (x as i64);
    let skip_bytes = if skip_pixels > 0 {
        (skip_pixels as usize)
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("skip offset overflow".to_string()))?
    } else {
        0
    };

    if skip_bytes > aligned_size {
        return Err(VlcError::InvalidArg(format!(
            "crop skip ({skip_bytes} bytes) exceeds buffer size ({aligned_size} bytes)"
        )));
    }

    Ok(ShmBufferLayout {
        width,
        height,
        pitch,
        aligned_size,
        skip_bytes,
        format: WL_SHM_FORMAT_XRGB8888,
    })
}

/// Computes the poll timeout interval in milliseconds (`lroundf(CLOCK_FREQ / (rate * 1000.f))`).
pub fn compute_poll_interval_ms(rate: f32) -> VlcResult<u32> {
    if !rate.is_finite() || 1000.0_f32 * rate <= MIN_SCALED_RATE {
        return Err(VlcError::InvalidArg(format!("invalid fps rate: {rate}")));
    }
    let ms = ((CLOCK_FREQ as f32) / (rate * 1000.0_f32)).round();
    if !ms.is_finite() || ms < 0.0 || ms > (u32::MAX as f32) {
        return Err(VlcError::InvalidArg(format!(
            "poll interval out of range for rate {rate}"
        )));
    }
    Ok(ms as u32)
}

/// Demux control queries handled in `Control()`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DemuxControlQuery {
    GetPosition,
    GetLength,
    GetTime,
    GetFps,
    CanPause,
    SetPauseState(bool),
    GetPtsDelay,
    CanControlPace,
    CanControlRate,
    CanSeek,
}

/// Value returned by `Control()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResult {
    Position(f32),
    Length(VlcTick),
    Time(VlcTick),
    Fps(f32),
    Bool(bool),
    PtsDelay(VlcTick),
}

/// Events emitted by a Wayland display backend during `roundtrip` / `dispatch_pending`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaylandEvent {
    RegistryGlobal {
        name: u32,
        interface: String,
        version: u32,
    },
    RegistryGlobalRemove {
        name: u32,
    },
    OutputGeometry(WaylandOutputGeometry),
    OutputMode(WaylandOutputMode),
    ScreenshooterDone,
}

/// Safe pure-Rust abstraction over the Wayland client display & screenshooter protocol.
pub trait WaylandBackend {
    /// Connects to the Wayland display (`wl_display_connect`).
    fn connect(&mut self, display_name: Option<&str>) -> VlcResult<()>;
    /// Disconnects and destroys protocol objects (`wl_display_disconnect`).
    fn disconnect(&mut self);
    /// Queries display error status (`wl_display_get_error` / `wl_display_get_protocol_error`).
    fn display_error(&self) -> WaylandDisplayError;
    /// Performs a synchronous roundtrip (`wl_display_roundtrip`), returning queued events.
    fn roundtrip(&mut self) -> VlcResult<Vec<WaylandEvent>>;
    /// Requests a screenshot into an SHM buffer of the specified layout (`screenshooter_shoot`).
    fn shoot_frame(&mut self, output_id: u32, screenshooter_id: u32, layout: ShmBufferLayout) -> VlcResult<Vec<u8>>;
    /// Flushes outgoing requests (`wl_display_flush`).
    fn flush(&mut self) -> VlcResult<()>;
    /// Dispatches pending incoming events (`wl_display_dispatch_pending`).
    fn dispatch_pending(&mut self) -> VlcResult<Vec<WaylandEvent>>;
}

/// Output delivered by a capture iteration (`es_out_SetPCR` + `es_out_Send`).
#[derive(Debug, Clone, PartialEq)]
pub struct CapturedFramePacket {
    pub es_id: u64,
    pub pcr: VlcTick,
    pub frame: VlcFrame,
}

/// State corresponding to `demux_sys_t` in `modules/access/screen/wayland.c`.
#[derive(Debug)]
pub struct WaylandScreenDemux<B: WaylandBackend> {
    backend: B,
    config: ScreenCaptureConfig,
    registry: WaylandRegistryState,
    pagemask: usize,
    width: i32,
    height: i32,
    done: bool,
    start: VlcTick,
    es: Option<WaylandEsFormat>,
    next_es_id: u64,
    removed_es_ids: Vec<u64>,
    last_geometry: Option<WaylandOutputGeometry>,
    poll_interval_ms: u32,
    closed: bool,
}

impl<B: WaylandBackend> WaylandScreenDemux<B> {
    /// Opens and initializes the Wayland screen capture demuxer (`Open()`).
    pub fn open(
        mut backend: B,
        config: ScreenCaptureConfig,
        now: VlcTick,
    ) -> VlcResult<Self> {
        config.validate()?;
        let poll_interval_ms = compute_poll_interval_ms(config.rate)?;

        backend.connect(config.wl_display.as_deref())?;

        let pagemask = config.pagemask();
        let mut demux = Self {
            backend,
            config,
            registry: WaylandRegistryState::default(),
            pagemask,
            width: 0,
            height: 0,
            done: false,
            start: now,
            es: None,
            next_es_id: 1,
            removed_es_ids: Vec::new(),
            last_geometry: None,
            poll_interval_ms,
            closed: false,
        };

        // Roundtrip #1: discover registry globals (`wl_output`, `wl_shm`, `screenshooter`).
        let registry_events = match demux.backend.roundtrip() {
            Ok(ev) => ev,
            Err(e) => {
                demux.backend.disconnect();
                return Err(e);
            }
        };
        demux.process_events(&registry_events);

        if !demux.registry.is_complete() {
            demux.backend.disconnect();
            return Err(VlcError::Unsupported(
                "screenshooter extension not supported".to_string(),
            ));
        }

        // Roundtrip #2: receive initial `wl_output` geometry and mode callbacks.
        let output_events = match demux.backend.roundtrip() {
            Ok(ev) => ev,
            Err(e) => {
                demux.backend.disconnect();
                return Err(e);
            }
        };
        demux.process_events(&output_events);

        let err = demux.backend.display_error();
        if err.is_error() {
            demux.backend.disconnect();
            return Err(VlcError::Generic(err.to_string()));
        }

        Ok(demux)
    }

    /// Processes Wayland events through the `registry_*`, `output_*`, and `screenshooter_*` callbacks.
    pub fn process_events(&mut self, events: &[WaylandEvent]) {
        for event in events {
            match event {
                WaylandEvent::RegistryGlobal {
                    name,
                    interface,
                    version,
                } => self.registry.on_global(*name, interface, *version),
                WaylandEvent::RegistryGlobalRemove { name } => {
                    self.registry.on_global_remove(*name);
                }
                WaylandEvent::OutputGeometry(geom) => {
                    self.output_geometry_cb(geom.clone());
                }
                WaylandEvent::OutputMode(mode) => {
                    self.output_mode_cb(*mode);
                }
                WaylandEvent::ScreenshooterDone => {
                    self.done = true;
                }
            }
        }
    }

    /// `output_geometry_cb` implementation.
    fn output_geometry_cb(&mut self, geom: WaylandOutputGeometry) {
        self.last_geometry = Some(geom);
    }

    /// `output_mode_cb` implementation: configures `es_format_t` for the current mode.
    fn output_mode_cb(&mut self, mode: WaylandOutputMode) {
        if (mode.flags & WL_OUTPUT_MODE_CURRENT) == 0 {
            return;
        }
        if mode.width <= self.config.x || mode.height <= self.config.y {
            return;
        }

        if let Some(prev) = self.es.take() {
            self.removed_es_ids.push(prev.id);
        }

        let visible_width = if self.config.w != 0 && mode.width > self.config.w + self.config.x {
            self.config.w
        } else {
            mode.width - self.config.x
        };

        let visible_height = if self.config.h != 0 && mode.height > self.config.h + self.config.y {
            self.config.h
        } else {
            mode.height - self.config.y
        };

        let frame_rate_num = (1000.0_f32 * self.config.rate).round().max(1.0) as u32;
        let es_id = self.next_es_id;
        self.next_es_id += 1;

        self.es = Some(WaylandEsFormat {
            id: es_id,
            category: EsCategory::Video,
            chroma: VLC_CODEC_BGRX,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(frame_rate_num, 1000),
            width: mode.width,
            height: visible_height,
            visible_width,
            visible_height,
        });
        self.width = mode.width;
        self.height = mode.height;
    }

    /// Captures one frame via `Shoot()` and slices off the region skip offset.
    pub fn shoot(&mut self, now: VlcTick) -> VlcResult<Option<CapturedFramePacket>> {
        if self.closed {
            return Err(VlcError::Generic("demuxer is closed".to_string()));
        }

        let display_err = self.backend.display_error();
        if display_err.is_error() {
            return Err(VlcError::Generic(display_err.to_string()));
        }

        let Some(es) = self.es.as_ref() else {
            return Ok(None);
        };
        let es_id = es.id;

        let output_id = self
            .registry
            .output
            .ok_or_else(|| VlcError::NoObj)?;
        let screenshooter_id = self
            .registry
            .screenshooter
            .ok_or_else(|| VlcError::NoObj)?;

        let layout = compute_shm_buffer_layout(
            self.width,
            self.height,
            self.config.x,
            self.config.y,
            self.pagemask,
        )?;

        self.done = false;
        let raw_buf = self
            .backend
            .shoot_frame(output_id, screenshooter_id, layout)?;

        // Wait via roundtrips until `screenshooter_done_cb` marks `done = true` (bounded by backend).
        while !self.done {
            let events = self.backend.roundtrip()?;
            if events.is_empty() && !self.done {
                return Err(VlcError::Timeout);
            }
            self.process_events(&events);
        }

        if raw_buf.len() < layout.skip_bytes {
            return Err(VlcError::Io(format!(
                "captured SHM buffer ({} bytes) smaller than crop offset ({} bytes)",
                raw_buf.len(),
                layout.skip_bytes
            )));
        }

        let cropped = raw_buf[layout.skip_bytes..].to_vec();
        let mut frame = VlcFrame::new(cropped);
        frame.pts = now;
        frame.dts = now;

        Ok(Some(CapturedFramePacket {
            es_id,
            pcr: now,
            frame,
        }))
    }

    /// Executes one iteration of the `Thread()` loop: display error check, shoot, flush, dispatch.
    pub fn step(&mut self, now: VlcTick) -> VlcResult<Option<CapturedFramePacket>> {
        let packet = self.shoot(now)?;
        self.backend.flush()?;
        let pending = self.backend.dispatch_pending()?;
        self.process_events(&pending);
        Ok(packet)
    }

    /// Handles `Control()` queries.
    pub fn control(&self, query: DemuxControlQuery, now: VlcTick) -> VlcResult<DemuxControlResult> {
        match query {
            DemuxControlQuery::GetPosition => Ok(DemuxControlResult::Position(0.0)),
            DemuxControlQuery::GetLength => Ok(DemuxControlResult::Length(0)),
            DemuxControlQuery::GetTime => {
                Ok(DemuxControlResult::Time(now.saturating_sub(self.start)))
            }
            DemuxControlQuery::GetFps => Ok(DemuxControlResult::Fps(self.config.rate)),
            DemuxControlQuery::CanPause => Ok(DemuxControlResult::Bool(false)),
            DemuxControlQuery::GetPtsDelay => Ok(DemuxControlResult::PtsDelay(vlc_tick_from_ms(
                self.config.live_caching_ms,
            ))),
            DemuxControlQuery::CanControlPace
            | DemuxControlQuery::CanControlRate
            | DemuxControlQuery::CanSeek => Ok(DemuxControlResult::Bool(false)),
            DemuxControlQuery::SetPauseState(_) => {
                Err(VlcError::Unsupported("pause is not supported".to_string()))
            }
        }
    }

    /// Closes the demuxer and disconnects from the Wayland display (`Close()`).
    pub fn close(&mut self) {
        if !self.closed {
            self.backend.disconnect();
            self.closed = true;
        }
    }

    pub fn current_es(&self) -> Option<&WaylandEsFormat> {
        self.es.as_ref()
    }

    pub fn removed_es_ids(&self) -> &[u64] {
        &self.removed_es_ids
    }

    pub fn last_geometry(&self) -> Option<&WaylandOutputGeometry> {
        self.last_geometry.as_ref()
    }

    pub fn registry(&self) -> &WaylandRegistryState {
        &self.registry
    }

    pub fn poll_interval_ms(&self) -> u32 {
        self.poll_interval_ms
    }

    pub fn dimensions(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Debug)]
    struct MockWaylandBackend {
        connected: bool,
        error: WaylandDisplayError,
        roundtrips: VecDeque<Vec<WaylandEvent>>,
        pending: VecDeque<Vec<WaylandEvent>>,
        last_layout: Option<ShmBufferLayout>,
    }

    impl MockWaylandBackend {
        fn new(roundtrips: Vec<Vec<WaylandEvent>>) -> Self {
            Self {
                connected: false,
                error: WaylandDisplayError::None,
                roundtrips: roundtrips.into(),
                pending: VecDeque::new(),
                last_layout: None,
            }
        }
    }

    impl WaylandBackend for MockWaylandBackend {
        fn connect(&mut self, _display_name: Option<&str>) -> VlcResult<()> {
            self.connected = true;
            Ok(())
        }

        fn disconnect(&mut self) {
            self.connected = false;
        }

        fn display_error(&self) -> WaylandDisplayError {
            self.error.clone()
        }

        fn roundtrip(&mut self) -> VlcResult<Vec<WaylandEvent>> {
            Ok(self.roundtrips.pop_front().unwrap_or_default())
        }

        fn shoot_frame(
            &mut self,
            _output_id: u32,
            _screenshooter_id: u32,
            layout: ShmBufferLayout,
        ) -> VlcResult<Vec<u8>> {
            self.last_layout = Some(layout);
            let mut buf = vec![0xAA_u8; layout.aligned_size];
            if layout.aligned_size > layout.skip_bytes {
                buf[layout.skip_bytes] = 0x55;
            }
            Ok(buf)
        }

        fn flush(&mut self) -> VlcResult<()> {
            Ok(())
        }

        fn dispatch_pending(&mut self) -> VlcResult<Vec<WaylandEvent>> {
            Ok(self.pending.pop_front().unwrap_or_default())
        }
    }

    fn standard_globals() -> Vec<WaylandEvent> {
        vec![
            WaylandEvent::RegistryGlobal {
                name: 1,
                interface: IFACE_WL_OUTPUT.to_string(),
                version: 2,
            },
            WaylandEvent::RegistryGlobal {
                name: 2,
                interface: IFACE_WL_SHM.to_string(),
                version: 1,
            },
            WaylandEvent::RegistryGlobal {
                name: 3,
                interface: IFACE_SCREENSHOOTER.to_string(),
                version: 1,
            },
        ]
    }

    #[test]
    fn test_shm_buffer_layout_and_poll_interval() {
        // 1920x1080 with pagemask 4095, crop (10, 20)
        let layout = compute_shm_buffer_layout(1920, 1080, 10, 20, 4095).unwrap();
        assert_eq!(layout.pitch, 7680);
        // 7680 * 1081 = 8_302_080; rounded up to 4096 boundary = 8_302_592
        assert_eq!(layout.aligned_size, 8_302_592);
        assert_eq!(layout.skip_bytes, ((20 * 1920 + 10) * 4) as usize);
        assert_eq!(layout.format, WL_SHM_FORMAT_XRGB8888);

        // At 2.0 fps: CLOCK_FREQ / (2.0 * 1000) = 500 ms
        assert_eq!(compute_poll_interval_ms(2.0).unwrap(), 500);
        assert!(compute_poll_interval_ms(0.0).is_err());
    }

    #[test]
    fn test_open_requires_all_screenshooter_globals() {
        let incomplete_globals = vec![WaylandEvent::RegistryGlobal {
            name: 1,
            interface: IFACE_WL_OUTPUT.to_string(),
            version: 1,
        }];
        let backend = MockWaylandBackend::new(vec![incomplete_globals]);
        let err = WaylandScreenDemux::open(backend, ScreenCaptureConfig::default(), VLC_TICK_0)
            .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn test_mode_configuration_shoot_and_control() {
        let output_events = vec![
            WaylandEvent::OutputGeometry(WaylandOutputGeometry {
                x: 0,
                y: 0,
                physical_width_mm: 520,
                physical_height_mm: 320,
                subpixel: 0,
                vendor: "TestVendor".to_string(),
                model: "TestMonitor".to_string(),
                transform: 0,
            }),
            // Non-current mode should be ignored
            WaylandEvent::OutputMode(WaylandOutputMode {
                flags: 0,
                width: 800,
                height: 600,
                refresh_mhz: 60000,
            }),
            // Current mode should configure ES
            WaylandEvent::OutputMode(WaylandOutputMode {
                flags: WL_OUTPUT_MODE_CURRENT,
                width: 1920,
                height: 1080,
                refresh_mhz: 60000,
            }),
        ];

        let backend = MockWaylandBackend::new(vec![
            standard_globals(),
            output_events,
            vec![WaylandEvent::ScreenshooterDone],
        ]);

        let cfg = ScreenCaptureConfig {
            rate: 30.0,
            x: 100,
            y: 50,
            w: 640,
            h: 480,
            live_caching_ms: 250,
            ..Default::default()
        };

        let start = vlc_tick_from_sec(10);
        let mut demux = WaylandScreenDemux::open(backend, cfg, start).unwrap();

        let es = demux.current_es().unwrap();
        assert_eq!(es.chroma, VLC_CODEC_BGRX);
        assert_eq!(es.width, 1920);
        assert_eq!(es.visible_width, 640);
        assert_eq!(es.visible_height, 480);
        assert_eq!(es.height, 480);
        assert_eq!(es.frame_rate, VlcRational::new(30_000, 1000));

        let capture_ts = vlc_tick_from_sec(12);
        let pkt = demux.step(capture_ts).unwrap().unwrap();
        assert_eq!(pkt.pcr, capture_ts);
        assert_eq!(pkt.frame.pts, capture_ts);
        assert_eq!(pkt.frame.dts, capture_ts);
        assert_eq!(pkt.frame.data[0], 0x55);

        assert_eq!(
            demux.control(DemuxControlQuery::GetTime, capture_ts).unwrap(),
            DemuxControlResult::Time(vlc_tick_from_sec(2))
        );
        assert_eq!(
            demux
                .control(DemuxControlQuery::GetPtsDelay, capture_ts)
                .unwrap(),
            DemuxControlResult::PtsDelay(vlc_tick_from_ms(250))
        );
        assert_eq!(
            demux.control(DemuxControlQuery::CanSeek, capture_ts).unwrap(),
            DemuxControlResult::Bool(false)
        );

        demux.close();
        assert!(demux.is_closed());
    }

    #[test]
    fn test_display_protocol_error_aborts_shoot() {
        let output_events = vec![WaylandEvent::OutputMode(WaylandOutputMode {
            flags: WL_OUTPUT_MODE_CURRENT,
            width: 1280,
            height: 720,
            refresh_mhz: 60000,
        })];
        let mut backend = MockWaylandBackend::new(vec![standard_globals(), output_events]);
        backend.error = WaylandDisplayError::None;
        let mut demux =
            WaylandScreenDemux::open(backend, ScreenCaptureConfig::default(), VLC_TICK_0).unwrap();

        demux.backend.error = WaylandDisplayError::Protocol {
            code: 7,
            interface: IFACE_SCREENSHOOTER.to_string(),
            object_id: 3,
        };
        let err = demux.shoot(vlc_tick_from_sec(1)).unwrap_err();
        assert!(matches!(err, VlcError::Generic(msg) if msg.contains("screenshooter")));
    }
}
