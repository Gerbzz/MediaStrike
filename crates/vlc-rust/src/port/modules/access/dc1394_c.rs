//! Pure-Rust port of `videolan/vlc` `modules/access/dc1394.c` (IIDC / DCAM FireWire input module).
//!
//! Upstream provenance:
//! - Source file: `modules/access/dc1394.c` (~767 LOC)
//! - Copyright (C) 2006-2009 VideoLAN
//! - Authors: Xant Majere, Rob Shortt, Frederic Benoist
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module ports the option parser (`process_options`), camera discovery (`FindCamera`),
//! device lifecycle (`Open` / `Close`), video frame acquisition (`GrabVideo` / `Demux`),
//! demuxer control queries (`Control`), and UYVY pixel helper (`MovePixelUYVY`) into
//! self-contained safe pure Rust using `std` and `crate::prelude::*`.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Maximum number of IEEE 1394 host controllers supported (`MAX_IEEE1394_HOSTS`).
pub const MAX_IEEE1394_HOSTS: usize = 32;

/// Maximum number of camera nodes on an IEEE 1394 bus (`MAX_CAMERA_NODES`).
pub const MAX_CAMERA_NODES: usize = 32;

/// Module metadata matching `vlc_module_begin()` in `modules/access/dc1394.c`.
pub const MODULE_SHORTNAME: &str = "DC1394";
pub const MODULE_DESCRIPTION: &str = "IIDC Digital Camera (FireWire) input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;

/// Packed YUV 4:2:2 FourCC (`VLC_CODEC_UYVY`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");

/// Default demuxer PTS delay (`DEFAULT_PTS_DELAY`, 300 ms).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Minimum sleep interval when no frame is ready (`VLC_HARD_MIN_SLEEP`, 10 ms).
pub const VLC_HARD_MIN_SLEEP: VlcTick = vlc_tick_from_ms(10);

/// Diagnostic log severity emitted by the DC1394 access demuxer.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Dc1394LogLevel {
    Debug,
    Error,
}

/// Structured diagnostic log entry corresponding to `msg_Dbg` / `msg_Err`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Dc1394Log {
    pub level: Dc1394LogLevel,
    pub message: String,
}

impl Dc1394Log {
    fn dbg(message: impl Into<String>) -> Self {
        Self {
            level: Dc1394LogLevel::Debug,
            message: message.into(),
        }
    }

    fn err(message: impl Into<String>) -> Self {
        Self {
            level: Dc1394LogLevel::Error,
            message: message.into(),
        }
    }
}

/// Error codes mirroring `dc1394error_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Dc1394Error {
    Failure(String),
    NoBandwidth,
    InvalidHandle,
    CameraNotFound,
    Unsupported(String),
}

impl fmt::Display for Dc1394Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failure(msg) => write!(f, "dc1394 failure: {msg}"),
            Self::NoBandwidth => write!(f, "dc1394 no IEEE 1394 iso bandwidth"),
            Self::InvalidHandle => write!(f, "invalid dc1394 camera handle"),
            Self::CameraNotFound => write!(f, "dc1394 camera not found"),
            Self::Unsupported(msg) => write!(f, "dc1394 unsupported: {msg}"),
        }
    }
}

impl std::error::Error for Dc1394Error {}

impl From<Dc1394Error> for VlcError {
    fn from(err: Dc1394Error) -> Self {
        match err {
            Dc1394Error::CameraNotFound => VlcError::NotFound(err.to_string()),
            Dc1394Error::Unsupported(msg) => VlcError::Unsupported(msg),
            other => VlcError::Generic(other.to_string()),
        }
    }
}

/// Pixel format parsed from `format=...` option tokens.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Dc1394PixelFormat {
    Yuv411,
    Yuv422,
    Yuv444,
    Rgb8,
    Mono8,
    Mono16,
}

impl Dc1394PixelFormat {
    /// Parse an upstream format string token (`YUV411`, `YUV422`, `YUV444`, `RGB8`, `MONO8`, `MONO16`).
    pub fn parse_prefix(s: &str) -> Option<Self> {
        if s.starts_with("YUV411") {
            Some(Self::Yuv411)
        } else if s.starts_with("YUV422") {
            Some(Self::Yuv422)
        } else if s.starts_with("YUV444") {
            Some(Self::Yuv444)
        } else if s.starts_with("RGB8") {
            Some(Self::Rgb8)
        } else if s.starts_with("MONO8") {
            Some(Self::Mono8)
        } else if s.starts_with("MONO16") {
            Some(Self::Mono16)
        } else {
            None
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Yuv411 => "YUV411",
            Self::Yuv422 => "YUV422",
            Self::Yuv444 => "YUV444",
            Self::Rgb8 => "RGB8",
            Self::Mono8 => "MONO8",
            Self::Mono16 => "MONO16",
        }
    }
}

/// Supported IIDC video modes (`dc1394video_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dc1394VideoMode {
    Mode160x120Yuv444,
    Mode320x240Yuv422,
    Mode640x480Yuv411,
    #[default]
    Mode640x480Yuv422,
    Mode640x480Rgb8,
    Mode640x480Mono8,
    Mode640x480Mono16,
}

impl Dc1394VideoMode {
    /// Frame dimensions `(width, height)` in pixels.
    pub const fn dimensions(self) -> (u32, u32) {
        match self {
            Self::Mode160x120Yuv444 => (160, 120),
            Self::Mode320x240Yuv422 => (320, 240),
            Self::Mode640x480Yuv411
            | Self::Mode640x480Yuv422
            | Self::Mode640x480Rgb8
            | Self::Mode640x480Mono8
            | Self::Mode640x480Mono16 => (640, 480),
        }
    }

    /// Native IIDC pixel format associated with the mode.
    pub const fn pixel_format(self) -> Dc1394PixelFormat {
        match self {
            Self::Mode160x120Yuv444 => Dc1394PixelFormat::Yuv444,
            Self::Mode320x240Yuv422 | Self::Mode640x480Yuv422 => Dc1394PixelFormat::Yuv422,
            Self::Mode640x480Yuv411 => Dc1394PixelFormat::Yuv411,
            Self::Mode640x480Rgb8 => Dc1394PixelFormat::Rgb8,
            Self::Mode640x480Mono8 => Dc1394PixelFormat::Mono8,
            Self::Mode640x480Mono16 => Dc1394PixelFormat::Mono16,
        }
    }
}

/// Supported IIDC framerates (`dc1394framerate_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dc1394Framerate {
    Fps1_875,
    Fps3_75,
    Fps7_5,
    #[default]
    Fps15,
    Fps30,
    Fps60,
}

impl Dc1394Framerate {
    /// Convert a parsed float framerate into `Dc1394Framerate`.
    pub fn from_f32(rate: f32) -> Option<Self> {
        if (rate - 1.875).abs() < 1e-4 {
            Some(Self::Fps1_875)
        } else if (rate - 3.75).abs() < 1e-4 {
            Some(Self::Fps3_75)
        } else if (rate - 7.5).abs() < 1e-4 {
            Some(Self::Fps7_5)
        } else if (rate - 15.0).abs() < 1e-4 {
            Some(Self::Fps15)
        } else if (rate - 30.0).abs() < 1e-4 {
            Some(Self::Fps30)
        } else if (rate - 60.0).abs() < 1e-4 {
            Some(Self::Fps60)
        } else {
            None
        }
    }

    /// Return the framerate as a floating-point frames-per-second value.
    pub const fn as_f32(self) -> f32 {
        match self {
            Self::Fps1_875 => 1.875,
            Self::Fps3_75 => 3.75,
            Self::Fps7_5 => 7.5,
            Self::Fps15 => 15.0,
            Self::Fps30 => 30.0,
            Self::Fps60 => 60.0,
        }
    }

    /// Return the framerate as a `VlcRational`.
    pub const fn as_rational(self) -> VlcRational {
        match self {
            Self::Fps1_875 => VlcRational::new(15, 8),
            Self::Fps3_75 => VlcRational::new(15, 4),
            Self::Fps7_5 => VlcRational::new(15, 2),
            Self::Fps15 => VlcRational::new(15, 1),
            Self::Fps30 => VlcRational::new(30, 1),
            Self::Fps60 => VlcRational::new(60, 1),
        }
    }
}

/// IEEE 1394 isochronous bus speed (`dc1394speed_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Dc1394IsoSpeed {
    Speed100,
    Speed200,
    #[default]
    Speed400,
    Speed800,
    Speed1600,
    Speed3200,
}

/// IIDC camera control feature identifier (`dc1394feature_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Dc1394Feature {
    Brightness,
    Exposure,
    Sharpness,
    WhiteBalance,
    Hue,
    Saturation,
    Gamma,
    Shutter,
    Gain,
    Iris,
    Focus,
    Zoom,
    Pan,
    Tilt,
}

/// Individual feature descriptor (`dc1394feature_info_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Dc1394FeatureInfo {
    pub id: Dc1394Feature,
    pub available: bool,
    pub min: u32,
    pub max: u32,
    pub value: u32,
}

/// Complete camera feature set (`dc1394featureset_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Dc1394FeatureSet {
    pub features: BTreeMap<Dc1394Feature, Dc1394FeatureInfo>,
}

impl Dc1394FeatureSet {
    /// Format human-readable summary equivalent to `dc1394_feature_print_all`.
    pub fn format_summary(&self) -> String {
        let mut out = String::new();
        for (feature, info) in &self.features {
            out.push_str(&format!(
                "{feature:?}: available={} value={} range=[{}, {}]\n",
                info.available, info.value, info.min, info.max
            ));
        }
        out
    }
}

/// Binary switch (`dc1394switch_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Dc1394Switch {
    Off,
    On,
}

/// Capture dequeue policy (`dc1394capture_policy_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Dc1394CapturePolicy {
    Wait,
    Poll,
}

/// Capture setup flags (`DC1394_CAPTURE_FLAGS_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dc1394CaptureFlags(pub u32);

impl Dc1394CaptureFlags {
    pub const CHANNEL_ALLOC: u32 = 0x0000_0001;
    pub const BANDWIDTH_ALLOC: u32 = 0x0000_0002;
    pub const DEFAULT: Self = Self(Self::CHANNEL_ALLOC | Self::BANDWIDTH_ALLOC);
    pub const AUTO_ISO: u32 = 0x0000_0004;
}

/// Enumerated camera identifier (`dc1394camera_id_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Dc1394CameraId {
    pub guid: u64,
    pub unit: u16,
}

/// Static camera metadata reported by `dc1394_camera_print_info`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Dc1394CameraInfo {
    pub guid: u64,
    pub vendor: String,
    pub model: String,
}

/// Opaque handle to an opened `dc1394camera_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Dc1394CameraHandle(pub u64);

/// Captured video frame (`dc1394video_frame_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Dc1394VideoFrame {
    pub frame_id: u64,
    pub size: [u32; 2],
    pub image: Vec<u8>,
    pub frames_behind: u32,
}

/// Elementary stream descriptor passed to `es_out_Add`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: VlcRational,
}

impl EsFormat {
    pub fn video(codec: VlcFourcc, width: u32, height: u32, frame_rate: VlcRational) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            width,
            height,
            frame_rate,
        }
    }
}

/// Opaque elementary stream identifier (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub u64);

/// Output sink abstraction mirroring VLC `es_out_t`.
pub trait Dc1394EsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> VlcResult<EsOutId>;
    fn set_pcr(&mut self, pts: VlcTick);
    fn send(&mut self, id: EsOutId, frame: VlcFrame) -> VlcResult<()>;
}

/// In-memory `es_out_t` implementation recording ES registrations, PCRs, and frames.
#[derive(Debug, Default)]
pub struct VecEsOut {
    next_id: u64,
    pub formats: Vec<(EsOutId, EsFormat)>,
    pub pcrs: Vec<VlcTick>,
    pub sent_frames: Vec<(EsOutId, VlcFrame)>,
}

impl VecEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Dc1394EsOut for VecEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> VlcResult<EsOutId> {
        self.next_id += 1;
        let id = EsOutId(self.next_id);
        self.formats.push((id, fmt.clone()));
        Ok(id)
    }

    fn set_pcr(&mut self, pts: VlcTick) {
        self.pcrs.push(pts);
    }

    fn send(&mut self, id: EsOutId, frame: VlcFrame) -> VlcResult<()> {
        self.sent_frames.push((id, frame));
        Ok(())
    }
}

/// Clock source abstraction mirroring `vlc_tick_now()`.
pub trait Dc1394Clock {
    fn now(&self) -> VlcTick;
}

/// System monotonic/epoch clock returning VLC microsecond ticks.
#[derive(Debug, Default, Copy, Clone)]
pub struct SystemDc1394Clock;

impl Dc1394Clock for SystemDc1394Clock {
    fn now(&self) -> VlcTick {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        VLC_TICK_0.saturating_add(elapsed.as_micros().min(i64::MAX as u128) as i64)
    }
}

/// Deterministic test clock whose tick value can be stepped explicitly.
#[derive(Debug, Copy, Clone)]
pub struct FixedDc1394Clock {
    pub tick: VlcTick,
}

impl Dc1394Clock for FixedDc1394Clock {
    fn now(&self) -> VlcTick {
        self.tick
    }
}

/// Safe abstraction over `libdc1394` V2 C API calls used by `modules/access/dc1394.c`.
pub trait Dc1394Backend {
    fn enumerate_cameras(&mut self) -> Result<Vec<Dc1394CameraId>, Dc1394Error>;
    fn open_camera(&mut self, guid: u64) -> Result<Dc1394CameraHandle, Dc1394Error>;
    fn reset_bus(&mut self, handle: Dc1394CameraHandle) -> Result<(), Dc1394Error>;
    fn camera_reset(&mut self, handle: Dc1394CameraHandle) -> Result<(), Dc1394Error>;
    fn camera_info(&self, handle: Dc1394CameraHandle) -> Result<Dc1394CameraInfo, Dc1394Error>;
    fn feature_get_all(&self, handle: Dc1394CameraHandle) -> Result<Dc1394FeatureSet, Dc1394Error>;
    fn feature_set_value(
        &mut self,
        handle: Dc1394CameraHandle,
        feature: Dc1394Feature,
        value: u32,
    ) -> Result<(), Dc1394Error>;
    fn video_set_framerate(
        &mut self,
        handle: Dc1394CameraHandle,
        framerate: Dc1394Framerate,
    ) -> Result<(), Dc1394Error>;
    fn video_set_mode(
        &mut self,
        handle: Dc1394CameraHandle,
        mode: Dc1394VideoMode,
    ) -> Result<(), Dc1394Error>;
    fn video_set_iso_speed(
        &mut self,
        handle: Dc1394CameraHandle,
        speed: Dc1394IsoSpeed,
    ) -> Result<(), Dc1394Error>;
    fn capture_setup(
        &mut self,
        handle: Dc1394CameraHandle,
        num_dma_buffers: u32,
        flags: Dc1394CaptureFlags,
    ) -> Result<(), Dc1394Error>;
    fn video_set_transmission(
        &mut self,
        handle: Dc1394CameraHandle,
        power: Dc1394Switch,
    ) -> Result<(), Dc1394Error>;
    fn capture_dequeue(
        &mut self,
        handle: Dc1394CameraHandle,
        policy: Dc1394CapturePolicy,
    ) -> Result<Option<Dc1394VideoFrame>, Dc1394Error>;
    fn capture_enqueue(
        &mut self,
        handle: Dc1394CameraHandle,
        frame_id: u64,
    ) -> Result<(), Dc1394Error>;
    fn capture_stop(&mut self, handle: Dc1394CameraHandle) -> Result<(), Dc1394Error>;
    fn free_camera(&mut self, handle: Dc1394CameraHandle);
}

/// Simulated camera entry stored in `MemoryDc1394Backend`.
#[derive(Debug, Clone)]
pub struct MemoryCameraDevice {
    pub id: Dc1394CameraId,
    pub info: Dc1394CameraInfo,
    pub features: Dc1394FeatureSet,
    pub framerate: Dc1394Framerate,
    pub video_mode: Dc1394VideoMode,
    pub iso_speed: Dc1394IsoSpeed,
    pub dma_buffers: u32,
    pub capture_active: bool,
    pub transmission: Dc1394Switch,
    pub bus_resets: u32,
    pub camera_resets: u32,
    pub pending_frames: VecDeque<Dc1394VideoFrame>,
    pub recycled_frame_ids: Vec<u64>,
    pub fail_capture_no_bandwidth: bool,
}

impl MemoryCameraDevice {
    pub fn new(guid: u64, vendor: impl Into<String>, model: impl Into<String>) -> Self {
        let mut features = Dc1394FeatureSet::default();
        features.features.insert(
            Dc1394Feature::Brightness,
            Dc1394FeatureInfo {
                id: Dc1394Feature::Brightness,
                available: true,
                min: 0,
                max: 1023,
                value: 128,
            },
        );
        features.features.insert(
            Dc1394Feature::Focus,
            Dc1394FeatureInfo {
                id: Dc1394Feature::Focus,
                available: true,
                min: 0,
                max: 1023,
                value: 0,
            },
        );

        Self {
            id: Dc1394CameraId { guid, unit: 0 },
            info: Dc1394CameraInfo {
                guid,
                vendor: vendor.into(),
                model: model.into(),
            },
            features,
            framerate: Dc1394Framerate::Fps15,
            video_mode: Dc1394VideoMode::Mode640x480Yuv422,
            iso_speed: Dc1394IsoSpeed::Speed400,
            dma_buffers: 0,
            capture_active: false,
            transmission: Dc1394Switch::Off,
            bus_resets: 0,
            camera_resets: 0,
            pending_frames: VecDeque::new(),
            recycled_frame_ids: Vec::new(),
            fail_capture_no_bandwidth: false,
        }
    }
}

/// Deterministic in-memory `Dc1394Backend` modeling up to `MAX_CAMERA_NODES` FireWire cameras.
#[derive(Debug, Default)]
pub struct MemoryDc1394Backend {
    next_handle: u64,
    pub devices: Vec<MemoryCameraDevice>,
    open_handles: BTreeMap<Dc1394CameraHandle, usize>,
}

impl MemoryDc1394Backend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_device(&mut self, device: MemoryCameraDevice) -> VlcResult<()> {
        if self.devices.len() >= MAX_CAMERA_NODES {
            return Err(VlcError::Generic(format!(
                "exceeded MAX_CAMERA_NODES ({MAX_CAMERA_NODES})"
            )));
        }
        self.devices.push(device);
        Ok(())
    }

    pub fn device_for_handle(&self, handle: Dc1394CameraHandle) -> Option<&MemoryCameraDevice> {
        let idx = *self.open_handles.get(&handle)?;
        self.devices.get(idx)
    }

    pub fn device_for_handle_mut(
        &mut self,
        handle: Dc1394CameraHandle,
    ) -> Option<&mut MemoryCameraDevice> {
        let idx = *self.open_handles.get(&handle)?;
        self.devices.get_mut(idx)
    }
}

impl Dc1394Backend for MemoryDc1394Backend {
    fn enumerate_cameras(&mut self) -> Result<Vec<Dc1394CameraId>, Dc1394Error> {
        Ok(self.devices.iter().map(|d| d.id).collect())
    }

    fn open_camera(&mut self, guid: u64) -> Result<Dc1394CameraHandle, Dc1394Error> {
        let idx = self
            .devices
            .iter()
            .position(|d| d.id.guid == guid)
            .ok_or(Dc1394Error::CameraNotFound)?;
        self.next_handle += 1;
        let handle = Dc1394CameraHandle(self.next_handle);
        self.open_handles.insert(handle, idx);
        Ok(handle)
    }

    fn reset_bus(&mut self, handle: Dc1394CameraHandle) -> Result<(), Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        dev.bus_resets += 1;
        Ok(())
    }

    fn camera_reset(&mut self, handle: Dc1394CameraHandle) -> Result<(), Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        dev.camera_resets += 1;
        Ok(())
    }

    fn camera_info(&self, handle: Dc1394CameraHandle) -> Result<Dc1394CameraInfo, Dc1394Error> {
        let dev = self
            .device_for_handle(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        Ok(dev.info.clone())
    }

    fn feature_get_all(&self, handle: Dc1394CameraHandle) -> Result<Dc1394FeatureSet, Dc1394Error> {
        let dev = self
            .device_for_handle(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        Ok(dev.features.clone())
    }

    fn feature_set_value(
        &mut self,
        handle: Dc1394CameraHandle,
        feature: Dc1394Feature,
        value: u32,
    ) -> Result<(), Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        let info = dev
            .features
            .features
            .get_mut(&feature)
            .ok_or_else(|| Dc1394Error::Unsupported(format!("feature {feature:?} unavailable")))?;
        if value < info.min || value > info.max {
            return Err(Dc1394Error::Failure(format!(
                "feature {feature:?} value {value} out of range [{}, {}]",
                info.min, info.max
            )));
        }
        info.value = value;
        Ok(())
    }

    fn video_set_framerate(
        &mut self,
        handle: Dc1394CameraHandle,
        framerate: Dc1394Framerate,
    ) -> Result<(), Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        dev.framerate = framerate;
        Ok(())
    }

    fn video_set_mode(
        &mut self,
        handle: Dc1394CameraHandle,
        mode: Dc1394VideoMode,
    ) -> Result<(), Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        dev.video_mode = mode;
        Ok(())
    }

    fn video_set_iso_speed(
        &mut self,
        handle: Dc1394CameraHandle,
        speed: Dc1394IsoSpeed,
    ) -> Result<(), Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        dev.iso_speed = speed;
        Ok(())
    }

    fn capture_setup(
        &mut self,
        handle: Dc1394CameraHandle,
        num_dma_buffers: u32,
        _flags: Dc1394CaptureFlags,
    ) -> Result<(), Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        if dev.fail_capture_no_bandwidth {
            return Err(Dc1394Error::NoBandwidth);
        }
        dev.dma_buffers = num_dma_buffers;
        dev.capture_active = true;
        Ok(())
    }

    fn video_set_transmission(
        &mut self,
        handle: Dc1394CameraHandle,
        power: Dc1394Switch,
    ) -> Result<(), Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        dev.transmission = power;
        Ok(())
    }

    fn capture_dequeue(
        &mut self,
        handle: Dc1394CameraHandle,
        _policy: Dc1394CapturePolicy,
    ) -> Result<Option<Dc1394VideoFrame>, Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        if !dev.capture_active || dev.transmission != Dc1394Switch::On {
            return Err(Dc1394Error::Failure(
                "capture/transmission is not active".to_string(),
            ));
        }
        Ok(dev.pending_frames.pop_front())
    }

    fn capture_enqueue(
        &mut self,
        handle: Dc1394CameraHandle,
        frame_id: u64,
    ) -> Result<(), Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        dev.recycled_frame_ids.push(frame_id);
        Ok(())
    }

    fn capture_stop(&mut self, handle: Dc1394CameraHandle) -> Result<(), Dc1394Error> {
        let dev = self
            .device_for_handle_mut(handle)
            .ok_or(Dc1394Error::InvalidHandle)?;
        dev.capture_active = false;
        Ok(())
    }

    fn free_camera(&mut self, handle: Dc1394CameraHandle) {
        self.open_handles.remove(&handle);
    }
}

/// Parsed DC1394 MRL options (`demux_sys_t` configuration fields).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Dc1394Options {
    pub selected_camera: i32,
    pub selected_uid: u64,
    pub dma_buffers: u32,
    pub reset_bus: bool,
    pub video_device: Option<String>,
    pub video_mode: Dc1394VideoMode,
    pub width: u32,
    pub height: u32,
    pub frame_rate: Dc1394Framerate,
    pub brightness: u32,
    pub focus: u32,
}

impl Default for Dc1394Options {
    fn default() -> Self {
        Self {
            selected_camera: -1,
            selected_uid: 0,
            dma_buffers: 1,
            reset_bus: false,
            video_device: None,
            video_mode: Dc1394VideoMode::Mode640x480Yuv422,
            width: 640,
            height: 480,
            frame_rate: Dc1394Framerate::Fps15,
            brightness: 200,
            focus: 0,
        }
    }
}

impl Dc1394Options {
    /// Port of `process_options( demux_t *p_demux )` from `modules/access/dc1394.c`.
    ///
    /// Parses colon-separated MRL options such as:
    /// `size=640x480:format=YUV422:fps=30:brightness=250:focus=12:buffers=4:camera=0:resetbus:uid=0x1234`
    pub fn parse(location: &str, logs: &mut Vec<Dc1394Log>) -> VlcResult<Self> {
        let mut opts = Self::default();
        let mut in_size: Option<&'static str> = None;
        let mut in_fmt: Option<Dc1394PixelFormat> = None;

        for token in location.split(':').filter(|t| !t.is_empty()) {
            let mut matched_size = false;
            if let Some(val) = token.strip_prefix("size=") {
                matched_size = true;
                if val.starts_with("160x120") {
                    let msg = "video size of 160x120 is actually disabled for lack of chroma support. It will be released ASAP, until then try an higher size (320x240 and 640x480 are fully supported)";
                    logs.push(Dc1394Log::err(msg));
                    return Err(VlcError::Unsupported(msg.to_string()));
                } else if val.starts_with("320x240") {
                    in_size = Some("320x240");
                    opts.width = 320;
                    opts.height = 240;
                } else if val.starts_with("640x480") {
                    in_size = Some("640x480");
                    opts.width = 640;
                    opts.height = 480;
                } else {
                    let msg = format!(
                        "This program currently suppots frame sizes of 160x120, 320x240, and 640x480. Please specify one of them. You have specified {val}."
                    );
                    logs.push(Dc1394Log::err(msg.clone()));
                    return Err(VlcError::InvalidArg(msg));
                }
                logs.push(Dc1394Log::dbg(format!("Requested video size : {val}")));
            }

            if let Some(val) = token.strip_prefix("format=") {
                match Dc1394PixelFormat::parse_prefix(val) {
                    Some(fmt) => {
                        in_fmt = Some(fmt);
                        logs.push(Dc1394Log::dbg(format!("Requested video format : {val}")));
                    }
                    None => {
                        let msg = format!("Invalid format {val}.");
                        logs.push(Dc1394Log::err(msg.clone()));
                        return Err(VlcError::InvalidArg(msg));
                    }
                }
            } else if let Some(val) = token.strip_prefix("fps=") {
                let parsed = val.parse::<f32>().ok().and_then(Dc1394Framerate::from_f32);
                match parsed {
                    Some(fps) => {
                        opts.frame_rate = fps;
                        logs.push(Dc1394Log::dbg(format!("Requested frame rate : {val}")));
                    }
                    None => {
                        let msg = format!(
                            "This program supports framerates of 1.875, 3.75, 7.5, 15, 30, 60. Please specify one of them. You have specified {val}."
                        );
                        logs.push(Dc1394Log::err(msg.clone()));
                        return Err(VlcError::InvalidArg(msg));
                    }
                }
            } else if token.starts_with("resetbus") {
                opts.reset_bus = true;
            } else if let Some(val) = token.strip_prefix("brightness=") {
                opts.brightness = val.parse::<u32>().map_err(|_| {
                    let msg = format!(
                        "Bad brightness value '{val}', must be an unsigned integer."
                    );
                    logs.push(Dc1394Log::err(msg.clone()));
                    VlcError::InvalidArg(msg)
                })?;
            } else if let Some(val) = token.strip_prefix("buffers=") {
                let in_buf = val.parse::<i32>().unwrap_or(0);
                if in_buf < 1 {
                    let msg = "DMA buffers must be 1 or greater.";
                    logs.push(Dc1394Log::err(msg));
                    return Err(VlcError::InvalidArg(msg.to_string()));
                }
                opts.dma_buffers = in_buf as u32;
            } else if let Some(val) = token.strip_prefix("camera=") {
                let cam = val.parse::<u32>().map_err(|_| {
                    let msg = format!(
                        "Bad camera number '{val}', must be an unsigned integer."
                    );
                    logs.push(Dc1394Log::err(msg.clone()));
                    VlcError::InvalidArg(msg)
                })?;
                opts.selected_camera = i32::try_from(cam).map_err(|_| {
                    let msg = format!("Bad camera number '{val}', out of range.");
                    logs.push(Dc1394Log::err(msg.clone()));
                    VlcError::InvalidArg(msg)
                })?;
            } else if let Some(val) = token.strip_prefix("vdev=") {
                opts.video_device = Some(val.to_string());
                logs.push(Dc1394Log::dbg(format!("Using video device '{val}'.")));
            } else if let Some(val) = token.strip_prefix("focus=") {
                opts.focus = val.parse::<u32>().map_err(|_| {
                    let msg = format!("Bad focus value '{val}', must be an unsigned integer.");
                    logs.push(Dc1394Log::err(msg.clone()));
                    VlcError::InvalidArg(msg)
                })?;
            } else if let Some(val) = token.strip_prefix("uid=") {
                let hex_str = val
                    .strip_prefix("0x")
                    .or_else(|| val.strip_prefix("0X"))
                    .unwrap_or(val);
                if hex_str.is_empty() {
                    let msg = format!("Bad uid value '{val}', expected hex 64-bit integer.");
                    logs.push(Dc1394Log::err(msg.clone()));
                    return Err(VlcError::InvalidArg(msg));
                }
                opts.selected_uid = u64::from_str_radix(hex_str, 16).map_err(|_| {
                    let msg = format!("Bad uid value '{val}', expected hex 64-bit integer.");
                    logs.push(Dc1394Log::err(msg.clone()));
                    VlcError::InvalidArg(msg)
                })?;
            } else if !matched_size {
                // Unknown tokens are ignored by upstream `process_options`.
            }
        }

        // The mode is a combination of size and format and not every format
        // is supported by every size.
        match in_size {
            Some("160x120") => {
                if matches!(in_fmt, Some(fmt) if fmt != Dc1394PixelFormat::Yuv444) {
                    logs.push(Dc1394Log::err("160x120 only supports YUV444 - forcing"));
                }
                opts.video_mode = Dc1394VideoMode::Mode160x120Yuv444;
            }
            Some("320x240") => {
                if matches!(in_fmt, Some(fmt) if fmt != Dc1394PixelFormat::Yuv422) {
                    logs.push(Dc1394Log::err("320x240 only supports YUV422 - forcing"));
                }
                opts.video_mode = Dc1394VideoMode::Mode320x240Yuv422;
            }
            _ => {
                // 640x480 default
                opts.video_mode = match in_fmt {
                    Some(Dc1394PixelFormat::Rgb8) => Dc1394VideoMode::Mode640x480Rgb8,
                    Some(Dc1394PixelFormat::Mono8) => Dc1394VideoMode::Mode640x480Mono8,
                    Some(Dc1394PixelFormat::Mono16) => Dc1394VideoMode::Mode640x480Mono16,
                    Some(Dc1394PixelFormat::Yuv411) => Dc1394VideoMode::Mode640x480Yuv411,
                    Some(Dc1394PixelFormat::Yuv422) | Some(Dc1394PixelFormat::Yuv444) | None => {
                        Dc1394VideoMode::Mode640x480Yuv422
                    }
                };
            }
        }

        Ok(opts)
    }
}

/// Demux control queries handled in `Control()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlQuery {
    CanPause,
    CanSeek,
    CanControlPace,
    GetPtsDelay,
    GetTime,
}

/// Demux control query response (`Control()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlReply {
    Bool(bool),
    Tick(VlcTick),
}

/// Result of a single `Demux()` iteration.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStep {
    /// A frame was captured and delivered to `es_out`.
    FrameDelivered,
    /// No frame was available; caller should pause `sleep_hint` (`VLC_HARD_MIN_SLEEP`) before retrying.
    NoFrame { sleep_hint: VlcTick },
}

/// Lifecycle state of the DC1394 access demuxer.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Dc1394State {
    Closed,
    Open,
}

/// Pure-Rust port of `demux_sys_t` and the `Open`/`Close`/`Demux`/`Control` callbacks.
#[derive(Debug)]
pub struct Dc1394Demux<B: Dc1394Backend, C: Dc1394Clock = SystemDc1394Clock> {
    backend: B,
    clock: C,
    state: Dc1394State,
    options: Dc1394Options,
    num_cameras: u32,
    camera: Option<Dc1394CameraHandle>,
    camera_info: Option<Dc1394CameraInfo>,
    features: Dc1394FeatureSet,
    es_video: Option<EsOutId>,
    capture_started: bool,
    transmission_started: bool,
    logs: Vec<Dc1394Log>,
}

impl<B: Dc1394Backend> Dc1394Demux<B, SystemDc1394Clock> {
    /// Create a new closed demuxer instance using the system clock.
    pub fn new(backend: B) -> Self {
        Self::with_clock(backend, SystemDc1394Clock)
    }
}

impl<B: Dc1394Backend, C: Dc1394Clock> Dc1394Demux<B, C> {
    /// Create a new closed demuxer instance with an explicit clock source.
    pub fn with_clock(backend: B, clock: C) -> Self {
        Self {
            backend,
            clock,
            state: Dc1394State::Closed,
            options: Dc1394Options::default(),
            num_cameras: 0,
            camera: None,
            camera_info: None,
            features: Dc1394FeatureSet::default(),
            es_video: None,
            capture_started: false,
            transmission_started: false,
            logs: Vec::new(),
        }
    }

    /// Borrow the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Mutably borrow the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Return the parsed active options.
    pub fn options(&self) -> &Dc1394Options {
        &self.options
    }

    /// Return the discovered camera count.
    pub fn num_cameras(&self) -> u32 {
        self.num_cameras
    }

    /// Return the active camera info if opened.
    pub fn camera_info(&self) -> Option<&Dc1394CameraInfo> {
        self.camera_info.as_ref()
    }

    /// Return the captured feature set from the opened camera.
    pub fn features(&self) -> &Dc1394FeatureSet {
        &self.features
    }

    /// Return the registered video elementary stream ID.
    pub fn video_es_id(&self) -> Option<EsOutId> {
        self.es_video
    }

    /// Return current open/closed lifecycle state.
    pub fn state(&self) -> Dc1394State {
        self.state
    }

    /// Return accumulated diagnostic logs.
    pub fn logs(&self) -> &[Dc1394Log] {
        &self.logs
    }

    /// Port of `FindCamera( demux_sys_t *sys, demux_t *p_demux )`.
    fn find_camera(&mut self) -> VlcResult<()> {
        self.logs
            .push(Dc1394Log::dbg("Scanning for ieee1394 ports ..."));

        let list = self.backend.enumerate_cameras().map_err(|e| {
            self.logs
                .push(Dc1394Log::err("Can not ennumerate cameras"));
            VlcError::from(e)
        })?;

        if list.is_empty() {
            self.logs.push(Dc1394Log::err("Can not find cameras"));
            return Err(VlcError::NotFound("Can not find cameras".to_string()));
        }

        self.num_cameras = list.len() as u32;
        self.logs
            .push(Dc1394Log::dbg(format!("Found {} dc1394 cameras.", list.len())));

        let guid = if self.options.selected_uid != 0 {
            match list.iter().find(|c| c.guid == self.options.selected_uid) {
                Some(cam) => cam.guid,
                None => {
                    let msg = format!(
                        "Can't find camera with uid : 0x{:x}.",
                        self.options.selected_uid
                    );
                    self.logs.push(Dc1394Log::err(msg.clone()));
                    return Err(VlcError::NotFound(msg));
                }
            }
        } else if self.options.selected_camera >= list.len() as i32 {
            let msg = format!(
                "There are not this many cameras. ({}/{})",
                self.options.selected_camera, self.num_cameras
            );
            self.logs.push(Dc1394Log::err(msg.clone()));
            return Err(VlcError::NotFound(msg));
        } else if self.options.selected_camera >= 0 {
            list[self.options.selected_camera as usize].guid
        } else {
            list[0].guid
        };

        let handle = self.backend.open_camera(guid).map_err(|e| {
            self.logs.push(Dc1394Log::err("No camera found !!"));
            VlcError::from(e)
        })?;
        self.camera = Some(handle);
        Ok(())
    }

    /// Port of `Open( vlc_object_t *p_this )`.
    pub fn open<O: Dc1394EsOut>(&mut self, location: &str, out: &mut O) -> VlcResult<()> {
        if self.state == Dc1394State::Open {
            self.close();
        }
        self.logs.clear();

        let opts = Dc1394Options::parse(location, &mut self.logs).map_err(|e| {
            self.logs.push(Dc1394Log::err(format!(
                "Bad MRL, please check the option line (MRL was: {location})"
            )));
            e
        })?;
        self.options = opts;

        self.find_camera()?;

        let handle = match self.camera {
            Some(h) => h,
            None => {
                self.logs.push(Dc1394Log::err("No camera found !!"));
                return Err(VlcError::NotFound("No camera found !!".to_string()));
            }
        };

        if let Err(err) = self.open_configured_camera(handle, out) {
            self.close();
            return Err(err);
        }

        self.state = Dc1394State::Open;
        Ok(())
    }

    fn open_configured_camera<O: Dc1394EsOut>(
        &mut self,
        handle: Dc1394CameraHandle,
        out: &mut O,
    ) -> VlcResult<()> {
        if self.options.reset_bus {
            if self.backend.reset_bus(handle).is_err() {
                self.logs
                    .push(Dc1394Log::err("Unable to reset IEEE 1394 bus"));
                return Err(VlcError::Generic("Unable to reset IEEE 1394 bus".into()));
            }
            self.logs
                .push(Dc1394Log::dbg("Successfully reset IEEE 1394 bus"));
        }

        if self.backend.camera_reset(handle).is_err() {
            self.logs.push(Dc1394Log::err("Unable to reset camera"));
            return Err(VlcError::Generic("Unable to reset camera".into()));
        }

        let info = self.backend.camera_info(handle).map_err(|_| {
            self.logs.push(Dc1394Log::err("Unable to print camera info"));
            VlcError::Generic("Unable to print camera info".into())
        })?;
        self.camera_info = Some(info);

        let features = self.backend.feature_get_all(handle).map_err(|_| {
            self.logs.push(Dc1394Log::err("Unable to get feature set"));
            VlcError::Generic("Unable to get feature set".into())
        })?;
        self.features = features;

        if self.options.focus != 0 {
            if self
                .backend
                .feature_set_value(handle, Dc1394Feature::Focus, self.options.focus)
                .is_err()
            {
                self.logs.push(Dc1394Log::err(format!(
                    "Unable to set initial focus to {}",
                    self.options.focus
                )));
            } else {
                self.logs.push(Dc1394Log::dbg(format!(
                    "Initial focus set to {}",
                    self.options.focus
                )));
            }
        }

        // Note: upstream `dc1394.c` passed `DC1394_FEATURE_FOCUS` here when setting
        // `brightness` (a copy-paste typo in C). In Rust we target `Dc1394Feature::Brightness`
        // so initial focus is not overwritten.
        if self
            .backend
            .feature_set_value(handle, Dc1394Feature::Brightness, self.options.brightness)
            .is_err()
        {
            self.logs.push(Dc1394Log::err(format!(
                "Unable to set initial brightness to {}",
                self.options.brightness
            )));
        } else {
            self.logs.push(Dc1394Log::dbg(format!(
                "Initial brightness set to {}",
                self.options.brightness
            )));
        }

        if self
            .backend
            .video_set_framerate(handle, self.options.frame_rate)
            .is_err()
        {
            self.logs.push(Dc1394Log::err("Unable to set framerate"));
            return Err(VlcError::Generic("Unable to set framerate".into()));
        }

        if self
            .backend
            .video_set_mode(handle, self.options.video_mode)
            .is_err()
        {
            self.logs.push(Dc1394Log::err("Unable to set video mode"));
            return Err(VlcError::Generic("Unable to set video mode".into()));
        }

        if self
            .backend
            .video_set_iso_speed(handle, Dc1394IsoSpeed::Speed400)
            .is_err()
        {
            self.logs.push(Dc1394Log::err("Unable to set iso speed"));
            return Err(VlcError::Generic("Unable to set iso speed".into()));
        }

        match self.backend.capture_setup(
            handle,
            self.options.dma_buffers,
            Dc1394CaptureFlags::DEFAULT,
        ) {
            Ok(()) => {
                self.capture_started = true;
            }
            Err(Dc1394Error::NoBandwidth) => {
                let msg = "No bandwidth: try adding the \"resetbus\" option";
                self.logs.push(Dc1394Log::err(msg));
                return Err(VlcError::Generic(msg.into()));
            }
            Err(_) => {
                let msg = "Unable to setup capture";
                self.logs.push(Dc1394Log::err(msg));
                return Err(VlcError::Generic(msg.into()));
            }
        }

        let fmt = EsFormat::video(
            VLC_CODEC_UYVY,
            self.options.width,
            self.options.height,
            self.options.frame_rate.as_rational(),
        );
        self.logs.push(Dc1394Log::dbg(format!(
            "Added new video es {} {}x{}",
            fmt.codec, fmt.width, fmt.height
        )));

        let es_id = out.add_es(&fmt)?;
        self.es_video = Some(es_id);

        if self
            .backend
            .video_set_transmission(handle, Dc1394Switch::On)
            .is_err()
        {
            let msg = "Unable to start camera iso transmission";
            self.logs.push(Dc1394Log::err(msg));
            return Err(VlcError::Generic(msg.into()));
        }
        self.transmission_started = true;
        self.logs.push(Dc1394Log::dbg("Set iso transmission"));

        Ok(())
    }

    /// Port of `GrabVideo( demux_t *p_demux )`.
    pub fn grab_video(&mut self) -> Option<VlcFrame> {
        let handle = self.camera?;

        let frame = match self
            .backend
            .capture_dequeue(handle, Dc1394CapturePolicy::Wait)
        {
            Ok(Some(f)) => f,
            Ok(None) => return None,
            Err(_) => {
                self.logs
                    .push(Dc1394Log::err("Unable to capture a frame"));
                return None;
            }
        };

        if frame.image.is_empty() {
            self.logs.push(Dc1394Log::err("Capture buffer empty"));
            let _ = self.backend.capture_enqueue(handle, frame.frame_id);
            return None;
        }

        let expected_size = (self.options.width as usize)
            .saturating_mul(self.options.height as usize)
            .saturating_mul(2);
        let declared_size = (frame.size[0] as usize)
            .saturating_mul(frame.size[1] as usize)
            .saturating_mul(2);
        let alloc_size = declared_size.max(expected_size);

        let mut buffer = vec![0u8; alloc_size];
        let copy_len = expected_size.min(frame.image.len()).min(buffer.len());
        buffer[..copy_len].copy_from_slice(&frame.image[..copy_len]);

        let now = self.clock.now();
        let mut out_frame = VlcFrame::new(buffer);
        out_frame.pts = now;
        out_frame.dts = now;

        let _ = self.backend.capture_enqueue(handle, frame.frame_id);
        Some(out_frame)
    }

    /// Port of `Demux( demux_t *p_demux )`.
    pub fn demux<O: Dc1394EsOut>(&mut self, out: &mut O) -> VlcResult<DemuxStep> {
        if self.state != Dc1394State::Open {
            return Err(VlcError::Generic("DC1394 demuxer is not open".into()));
        }
        let es_id = self
            .es_video
            .ok_or_else(|| VlcError::Generic("video ES is not initialized".into()))?;

        match self.grab_video() {
            Some(frame) => {
                out.set_pcr(frame.pts);
                out.send(es_id, frame)?;
                Ok(DemuxStep::FrameDelivered)
            }
            None => Ok(DemuxStep::NoFrame {
                sleep_hint: VLC_HARD_MIN_SLEEP,
            }),
        }
    }

    /// Port of `Control( demux_t *p_demux, int i_query, va_list args )`.
    pub fn control(&self, query: DemuxControlQuery) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControlQuery::CanPause
            | DemuxControlQuery::CanSeek
            | DemuxControlQuery::CanControlPace => Ok(DemuxControlReply::Bool(false)),
            DemuxControlQuery::GetPtsDelay => Ok(DemuxControlReply::Tick(DEFAULT_PTS_DELAY)),
            DemuxControlQuery::GetTime => Ok(DemuxControlReply::Tick(self.clock.now())),
        }
    }

    /// Port of `Close( vlc_object_t *p_this )`.
    pub fn close(&mut self) {
        if let Some(handle) = self.camera.take() {
            if self.transmission_started {
                if self
                    .backend
                    .video_set_transmission(handle, Dc1394Switch::Off)
                    .is_err()
                {
                    self.logs
                        .push(Dc1394Log::err("Unable to stop camera iso transmission"));
                }
                self.transmission_started = false;
            }
            if self.capture_started {
                let _ = self.backend.capture_stop(handle);
                self.capture_started = false;
            }
            self.backend.free_camera(handle);
        }
        self.es_video = None;
        self.camera_info = None;
        self.state = Dc1394State::Closed;
    }
}

impl<B: Dc1394Backend, C: Dc1394Clock> Drop for Dc1394Demux<B, C> {
    fn drop(&mut self) {
        self.close();
    }
}

/// Safe Rust port of `MovePixelUYVY` (present in `#if 0` inside `modules/access/dc1394.c`).
///
/// Copies a single logical pixel from index `spos` in a packed UYVY source buffer
/// to index `dpos` in a packed UYVY destination buffer.
pub fn move_pixel_uyvy(src: &[u8], spos: usize, dst: &mut [u8], dpos: usize) -> VlcResult<()> {
    let soff = spos
        .checked_mul(2)
        .ok_or_else(|| VlcError::InvalidArg("source pixel offset overflow".into()))?;
    let doff = dpos
        .checked_mul(2)
        .ok_or_else(|| VlcError::InvalidArg("destination pixel offset overflow".into()))?;

    if soff + 1 >= src.len() || doff + 1 >= dst.len() {
        return Err(VlcError::InvalidArg(
            "pixel offset out of UYVY buffer bounds".into(),
        ));
    }

    let (u, v, y) = if spos % 2 == 1 {
        if soff < 2 {
            return Err(VlcError::InvalidArg(
                "odd source pixel missing preceding U sample".into(),
            ));
        }
        (src[soff - 2], src[soff], src[soff + 1])
    } else {
        if soff + 2 >= src.len() {
            return Err(VlcError::InvalidArg(
                "even source pixel missing trailing V sample".into(),
            ));
        }
        (src[soff], src[soff + 2], src[soff + 1])
    };

    if dpos % 2 == 1 {
        dst[doff] = v;
        dst[doff + 1] = y;
    } else {
        dst[doff] = u;
        dst[doff + 1] = y;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_parse_defaults_and_full_mrl() {
        let mut logs = Vec::new();
        let defaults = Dc1394Options::parse("", &mut logs).expect("empty MRL uses defaults");
        assert_eq!(defaults.video_mode, Dc1394VideoMode::Mode640x480Yuv422);
        assert_eq!(defaults.width, 640);
        assert_eq!(defaults.height, 480);
        assert_eq!(defaults.frame_rate, Dc1394Framerate::Fps15);
        assert_eq!(defaults.brightness, 200);
        assert_eq!(defaults.dma_buffers, 1);
        assert!(!defaults.reset_bus);

        logs.clear();
        let custom = Dc1394Options::parse(
            "size=640x480:format=MONO16:fps=30:brightness=350:focus=42:buffers=4:camera=1:resetbus:uid=0x00aabbccddeeff01:vdev=/dev/video1394/0",
            &mut logs,
        )
        .expect("valid custom MRL");
        assert_eq!(custom.video_mode, Dc1394VideoMode::Mode640x480Mono16);
        assert_eq!(custom.frame_rate, Dc1394Framerate::Fps30);
        assert_eq!(custom.brightness, 350);
        assert_eq!(custom.focus, 42);
        assert_eq!(custom.dma_buffers, 4);
        assert_eq!(custom.selected_camera, 1);
        assert!(custom.reset_bus);
        assert_eq!(custom.selected_uid, 0x00aa_bbcc_ddee_ff01);
        assert_eq!(custom.video_device.as_deref(), Some("/dev/video1394/0"));
    }

    #[test]
    fn options_parse_rejects_disabled_and_invalid_values() {
        let mut logs = Vec::new();
        assert!(matches!(
            Dc1394Options::parse("size=160x120", &mut logs),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            Dc1394Options::parse("fps=24", &mut logs),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            Dc1394Options::parse("buffers=0", &mut logs),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            Dc1394Options::parse("format=NV12", &mut logs),
            Err(VlcError::InvalidArg(_))
        ));

        let forced_320 =
            Dc1394Options::parse("size=320x240:format=RGB8", &mut logs).expect("320x240 valid");
        assert_eq!(forced_320.video_mode, Dc1394VideoMode::Mode320x240Yuv422);
    }

    #[test]
    fn open_demux_control_and_close_lifecycle() {
        let mut backend = MemoryDc1394Backend::new();
        let mut cam0 = MemoryCameraDevice::new(0x1111_2222_3333_4444, "PointGrey", "Flea2");
        let frame_bytes = vec![0x80u8; 640 * 480 * 2];
        cam0.pending_frames.push_back(Dc1394VideoFrame {
            frame_id: 7,
            size: [640, 480],
            image: frame_bytes.clone(),
            frames_behind: 0,
        });
        backend.add_device(cam0).unwrap();

        let clock = FixedDc1394Clock {
            tick: vlc_tick_from_ms(1234),
        };
        let mut demux = Dc1394Demux::with_clock(backend, clock);
        let mut es_out = VecEsOut::new();

        demux
            .open(
                "uid=0x1111222233334444:fps=60:brightness=400:focus=25:buffers=3:resetbus",
                &mut es_out,
            )
            .expect("open succeeds");

        assert_eq!(demux.state(), Dc1394State::Open);
        assert_eq!(demux.num_cameras(), 1);
        assert_eq!(es_out.formats.len(), 1);
        assert_eq!(es_out.formats[0].1.codec, VLC_CODEC_UYVY);
        assert_eq!(
            demux.control(DemuxControlQuery::CanPause).unwrap(),
            DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxControlQuery::GetPtsDelay).unwrap(),
            DemuxControlReply::Tick(DEFAULT_PTS_DELAY)
        );
        assert_eq!(
            demux.control(DemuxControlQuery::GetTime).unwrap(),
            DemuxControlReply::Tick(vlc_tick_from_ms(1234))
        );

        assert_eq!(
            demux.demux(&mut es_out).unwrap(),
            DemuxStep::FrameDelivered
        );
        assert_eq!(es_out.pcrs, vec![vlc_tick_from_ms(1234)]);
        assert_eq!(es_out.sent_frames.len(), 1);
        assert_eq!(es_out.sent_frames[0].1.data.len(), frame_bytes.len());
        assert_eq!(es_out.sent_frames[0].1.pts, vlc_tick_from_ms(1234));

        assert_eq!(
            demux.demux(&mut es_out).unwrap(),
            DemuxStep::NoFrame {
                sleep_hint: VLC_HARD_MIN_SLEEP
            }
        );

        demux.close();
        assert_eq!(demux.state(), Dc1394State::Closed);
        let dev = &demux.backend().devices[0];
        assert_eq!(dev.bus_resets, 1);
        assert_eq!(dev.camera_resets, 1);
        assert_eq!(dev.dma_buffers, 3);
        assert_eq!(dev.transmission, Dc1394Switch::Off);
        assert!(!dev.capture_active);
        assert_eq!(dev.recycled_frame_ids, vec![7]);
    }

    #[test]
    fn no_bandwidth_cleans_up_camera_and_reports_resetbus_hint() {
        let mut backend = MemoryDc1394Backend::new();
        let mut cam = MemoryCameraDevice::new(0xAAAA_BBBB, "AVT", "Marlin");
        cam.fail_capture_no_bandwidth = true;
        backend.add_device(cam).unwrap();

        let mut demux = Dc1394Demux::new(backend);
        let mut es_out = VecEsOut::new();
        let err = demux.open("", &mut es_out).unwrap_err();
        assert!(err.to_string().contains("resetbus"));
        assert_eq!(demux.state(), Dc1394State::Closed);
        assert!(demux.video_es_id().is_none());
    }

    #[test]
    fn move_pixel_uyvy_copies_even_and_odd_pixels() {
        // Two UYVY macro-pixels: [U0, Y0, V0, Y1]
        let src = [10u8, 20, 30, 40];
        let mut dst = [0u8; 4];

        move_pixel_uyvy(&src, 0, &mut dst, 0).unwrap();
        move_pixel_uyvy(&src, 1, &mut dst, 1).unwrap();
        assert_eq!(dst, src);

        assert!(move_pixel_uyvy(&src, 2, &mut dst, 0).is_err());
    }
}
