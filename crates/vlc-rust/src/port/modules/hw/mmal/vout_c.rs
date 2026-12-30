//! Pure-Rust port of `videolan/vlc` `modules/hw/mmal/vout.c` — MMAL-based video
//! output and window plugin for Raspberry Pi VideoCore.
//!
//! Upstream provenance:
//! - Source file: `modules/hw/mmal/vout.c`
//! - Copyright © 2014 jusst technologies GmbH
//! - Authors: Dennis Hamester, Julian Scheel, John Cox
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Maximum number of buffers simultaneously in transit to the MMAL renderer.
pub const MAX_BUFFERS_IN_TRANSIT: usize = 1;

/// Maximum number of HDMI display modes queried from VideoCore TV service.
pub const VC_TV_MAX_MODE_IDS: usize = 127;

/// Module option name for VideoCore dispmanx layer.
pub const MMAL_LAYER_NAME: &str = "mmal-layer";
/// Short description for `mmal-layer`.
pub const MMAL_LAYER_TEXT: &str = "VideoCore layer where the video is displayed.";
/// Long description for `mmal-layer`.
pub const MMAL_LAYER_LONGTEXT: &str =
    "VideoCore layer where the video is displayed. Subpictures are displayed directly above and a black background directly below.";

/// Module option name for fullscreen output device selection.
pub const MMAL_DISPLAY_NAME: &str = "mmal-display";
/// Short description for `mmal-display`.
pub const MMAL_DISPLAY_TEXT: &str = "Output device for Rpi fullscreen.";
/// Long description for `mmal-display`.
pub const MMAL_DISPLAY_LONGTEXT: &str =
    "Output device for Rpi fullscreen. Valid values are HDMI-1,HDMI-2.  By default HDMI-1.";

/// Module option name for matching HDMI refresh rate to video frame rate.
pub const MMAL_ADJUST_REFRESHRATE_NAME: &str = "mmal-adjust-refreshrate";
/// Short description for `mmal-adjust-refreshrate`.
pub const MMAL_ADJUST_REFRESHRATE_TEXT: &str = "Adjust HDMI refresh rate to the video.";

/// Module option name for forcing interlaced HDMI output mode.
pub const MMAL_NATIVE_INTERLACED: &str = "mmal-native-interlaced";
/// Short description for `mmal-native-interlaced`.
pub const MMAL_NATIVE_INTERLACE_TEXT: &str = "Force interlaced HDMI mode.";
/// Long description for `mmal-native-interlaced`.
pub const MMAL_NATIVE_INTERLACE_LONGTEXT: &str =
    "Force the HDMI output into an interlaced video mode for interlaced video content.";

/// Ideal rendering phase target at roughly 25% of frame duration.
pub const PHASE_OFFSET_TARGET: f64 = 0.25;

/// Number of displayed frames between phase-sync checks.
pub const PHASE_CHECK_INTERVAL: i32 = 100;

/// Maximum simultaneous subpicture overlays.
pub const SUBS_MAX: usize = 4;

/// Default buffer count for opaque MMAL zero-copy pipelines.
pub const NUM_OPAQUE_BUFFERS: u32 = 30;
/// Default buffer count for software-copied I420 buffers.
pub const NUM_COPY_BUFFERS: u32 = 2;
/// Default ISP input buffer count.
pub const NUM_ISP_INPUT_BUFFERS: u32 = 30;
/// Default ISP output buffer count.
pub const NUM_ISP_OUTPUT_BUFFERS: u32 = 2;

/// MMAL component name for the default video renderer.
pub const MMAL_COMPONENT_DEFAULT_VIDEO_RENDERER: &str = "vc.ril.video_render";
/// MMAL component name for the ISP resizer.
pub const MMAL_COMPONENT_ISP_RESIZER: &str = "vc.ril.isp";

/// DispmanX primary LCD display ID.
pub const DISPMANX_ID_MAIN_LCD: i32 = 0;
/// DispmanX auxiliary LCD display ID.
pub const DISPMANX_ID_AUX_LCD: i32 = 1;
/// DispmanX default HDMI display ID.
pub const DISPMANX_ID_HDMI: i32 = 2;
/// DispmanX SDTV display ID.
pub const DISPMANX_ID_SDTV: i32 = 3;
/// DispmanX HDMI0 display ID (`hdmi-1`).
pub const DISPMANX_ID_HDMI0: i32 = 2;
/// DispmanX HDMI1 display ID (`hdmi-2`).
pub const DISPMANX_ID_HDMI1: i32 = 7;

/// VLC FourCC for RGBA.
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
/// VLC FourCC for BGRA.
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
/// VLC FourCC for ARGB.
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
/// VLC FourCC for ABGR.
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
/// VLC FourCC for planar YUV 4:2:0.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// VLC FourCC for 10-bit little-endian planar YUV 4:2:0.
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
/// VLC FourCC for opaque MMAL VideoCore buffers.
pub const VLC_CODEC_MMAL_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"MMAL");

/// MMAL encoding FourCC for opaque VideoCore buffers.
pub const MMAL_ENCODING_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"OPQV");
/// MMAL encoding FourCC for planar I420.
pub const MMAL_ENCODING_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Mono-planar RGBA chromas accepted by the VZC subpicture blender (`hw_mmal_vzc_subpicture_chromas`).
pub const HW_MMAL_VZC_SUBPICTURE_CHROMAS: [VlcFourcc; 4] = [
    VLC_CODEC_RGBA,
    VLC_CODEC_BGRA,
    VLC_CODEC_ARGB,
    VLC_CODEC_ABGR,
];

/// MMAL buffer header flag indicating end of frame.
pub const MMAL_BUFFER_HEADER_FLAG_FRAME_END: u32 = 1 << 2;
/// MMAL event command code for component/port error events.
pub const MMAL_EVENT_ERROR: u32 = u32::from_le_bytes(*b"ERRO");

/// MMAL display region field bitmasks.
pub const MMAL_DISPLAY_SET_NONE: u32 = 0;
pub const MMAL_DISPLAY_SET_NUM: u32 = 1 << 0;
pub const MMAL_DISPLAY_SET_FULLSCREEN: u32 = 1 << 1;
pub const MMAL_DISPLAY_SET_TRANSFORM: u32 = 1 << 2;
pub const MMAL_DISPLAY_SET_DISPLAY: u32 = 1 << 3;
pub const MMAL_DISPLAY_SET_SRC_RECT: u32 = 1 << 4;
pub const MMAL_DISPLAY_SET_DEST_RECT: u32 = 1 << 5;
pub const MMAL_DISPLAY_SET_LAYER: u32 = 1 << 6;
pub const MMAL_DISPLAY_SET_COPYPROTECT: u32 = 1 << 7;
pub const MMAL_DISPLAY_SET_ALPHA: u32 = 1 << 8;

/// Alpha flag matching upstream `0xff | (1 << 29)` (`DISPMANX_FLAGS_ALPHA_FIXED_ALL_PIXELS`).
pub const MMAL_DISPLAY_ALPHA_OPAQUE_FIXED: u32 = 0xff | (1 << 29);

/// MMAL status codes (`MMAL_STATUS_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmalStatus {
    #[default]
    Success,
    Enomem,
    Enospc,
    Einval,
    Enosys,
    Eio,
    Eagain,
    Other(u32),
}

impl MmalStatus {
    /// Human-readable status string matching `mmal_status_to_string`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Success => "SUCCESS",
            Self::Enomem => "ENOMEM",
            Self::Enospc => "ENOSPC",
            Self::Einval => "EINVAL",
            Self::Enosys => "ENOSYS",
            Self::Eio => "EIO",
            Self::Eagain => "EAGAIN",
            Self::Other(_) => "UNKNOWN",
        }
    }

    /// Converts an MMAL status code into a `VlcError`.
    pub fn to_vlc_error(self) -> VlcError {
        match self {
            Self::Success => VlcError::Generic("unexpected MMAL_SUCCESS".to_string()),
            Self::Enomem => VlcError::NoMem,
            Self::Einval => VlcError::InvalidArg("MMAL invalid argument".to_string()),
            Self::Enosys => VlcError::Unsupported("MMAL operation not supported".to_string()),
            Self::Eio | Self::Enospc => VlcError::Io(format!("MMAL status {}", self.as_str())),
            Self::Eagain => VlcError::Timeout,
            Self::Other(code) => VlcError::Generic(format!("MMAL error 0x{code:08x}")),
        }
    }
}

impl fmt::Display for MmalStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Other(code) => write!(f, "OTHER(0x{code:08x})"),
            _ => write!(f, "{}", self.as_str()),
        }
    }
}

/// 2D integer rectangle (`MMAL_RECT_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MmalRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// MMAL elementary stream type (`MMAL_ES_TYPE_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmalEsType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subpicture,
}

/// VLC video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// MMAL color space identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmalColorSpace {
    #[default]
    Unknown,
    ItuR601,
    ItuR709,
    ItuR2020,
    JpegYuv,
}

/// Maps VLC color space to MMAL color space (`vlc_to_mmal_color_space`).
pub const fn vlc_to_mmal_color_space(vlc_cs: VideoColorSpace) -> MmalColorSpace {
    match vlc_cs {
        VideoColorSpace::Undef => MmalColorSpace::Unknown,
        VideoColorSpace::Bt601 => MmalColorSpace::ItuR601,
        VideoColorSpace::Bt709 => MmalColorSpace::ItuR709,
        VideoColorSpace::Bt2020 => MmalColorSpace::ItuR2020,
    }
}

/// MMAL video format (`MMAL_VIDEO_FORMAT_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalVideoFormat {
    pub width: u32,
    pub height: u32,
    pub crop: MmalRect,
    pub par: VlcRational,
    pub frame_rate: VlcRational,
    pub color_space: MmalColorSpace,
}

/// MMAL elementary stream format (`MMAL_ES_FORMAT_T`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MmalEsFormat {
    pub es_type: MmalEsType,
    pub encoding: VlcFourcc,
    pub encoding_variant: u32,
    pub video: MmalVideoFormat,
}

/// MMAL display region parameters (`MMAL_DISPLAYREGION_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalDisplayRegion {
    pub display_num: i32,
    pub fullscreen: bool,
    pub src_rect: MmalRect,
    pub dest_rect: MmalRect,
    pub layer: i32,
    pub alpha: u32,
    pub set: u32,
}

/// MMAL audio/video latency target parameter (`MMAL_PARAMETER_AUDIO_LATENCY_TARGET_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MmalAudioLatencyTarget {
    pub enable: bool,
    pub filter: u32,
    pub target: u32,
    pub shift: i32,
    pub speed_factor: i32,
    pub inter_factor: i32,
    pub adj_cap: i32,
}

impl Default for MmalAudioLatencyTarget {
    fn default() -> Self {
        Self {
            enable: false,
            filter: 2,
            target: 4000,
            shift: 3,
            speed_factor: -135,
            inter_factor: 500,
            adj_cap: 20,
        }
    }
}

/// MMAL video render statistics (`MMAL_PARAMETER_VIDEO_RENDER_STATS_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalVideoRenderStats {
    pub valid: bool,
    pub match_count: u32,
    pub period: u32,
    pub phase: u32,
    pub hvs_status: u32,
}

/// MMAL buffer header (`MMAL_BUFFER_HEADER_T`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MmalBufferHeader {
    pub cmd: u32,
    pub data: Vec<u8>,
    pub length: u32,
    pub flags: u32,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub seq: u32,
    pub display_region: Option<MmalDisplayRegion>,
}

impl MmalBufferHeader {
    /// Resets transient payload metadata (`mmal_buffer_header_reset`).
    pub fn reset(&mut self) {
        self.cmd = 0;
        self.length = 0;
        self.flags = 0;
        self.pts = VLC_TICK_INVALID;
        self.dts = VLC_TICK_INVALID;
    }
}

/// Thread-safe FIFO queue of MMAL buffer headers (`MMAL_QUEUE_T`).
#[derive(Debug, Clone, Default)]
pub struct MmalQueue {
    inner: VecDeque<MmalBufferHeader>,
}

impl MmalQueue {
    /// Creates an empty buffer queue (`mmal_queue_create`).
    pub fn new() -> Self {
        Self {
            inner: VecDeque::new(),
        }
    }

    /// Pushes a buffer header to the back of the queue (`mmal_queue_put`).
    pub fn put(&mut self, buf: MmalBufferHeader) {
        self.inner.push_back(buf);
    }

    /// Pops the oldest buffer header from the queue (`mmal_queue_get` / `mmal_queue_wait`).
    pub fn get(&mut self) -> Option<MmalBufferHeader> {
        self.inner.pop_front()
    }

    /// Returns the number of queued buffers (`mmal_queue_length`).
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` if no buffers are queued.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

/// MMAL buffer pool (`MMAL_POOL_T`).
#[derive(Debug, Clone, Default)]
pub struct MmalPool {
    pub queue: MmalQueue,
    pub capacity: u32,
    pub buffer_size: u32,
    pub restuff_on_release: bool,
}

impl MmalPool {
    /// Allocates a pool with `num` buffers of `buffer_size` bytes (`mmal_pool_create` / `mmal_port_pool_create`).
    pub fn new(num: u32, buffer_size: u32) -> Self {
        let mut queue = MmalQueue::new();
        for _ in 0..num {
            queue.put(MmalBufferHeader {
                data: vec![0; buffer_size as usize],
                ..MmalBufferHeader::default()
            });
        }
        Self {
            queue,
            capacity: num,
            buffer_size,
            restuff_on_release: false,
        }
    }
}

/// MMAL component port (`MMAL_PORT_T`).
#[derive(Debug, Clone, Default)]
pub struct MmalPort {
    pub name: String,
    pub is_enabled: bool,
    pub format: MmalEsFormat,
    pub buffer_size: u32,
    pub buffer_size_recommended: u32,
    pub buffer_num: u32,
    pub zero_copy: bool,
    pub display_region: Option<MmalDisplayRegion>,
    pub latency_target: Option<MmalAudioLatencyTarget>,
    pub render_stats: MmalVideoRenderStats,
    pub sent_buffers: VecDeque<MmalBufferHeader>,
    pub error_log: Vec<String>,
}

impl MmalPort {
    /// Creates a new named MMAL port.
    pub fn new(name: impl Into<String>, recommended_buf_size: u32) -> Self {
        Self {
            name: name.into(),
            buffer_size_recommended: recommended_buf_size,
            ..Self::default()
        }
    }

    /// Enables the port (`mmal_port_enable`).
    pub fn enable(&mut self) -> MmalStatus {
        self.is_enabled = true;
        MmalStatus::Success
    }

    /// Disables the port (`mmal_port_disable`).
    pub fn disable(&mut self) -> MmalStatus {
        self.is_enabled = false;
        self.sent_buffers.clear();
        MmalStatus::Success
    }

    /// Commits port format (`mmal_port_format_commit`).
    pub fn format_commit(&mut self) -> MmalStatus {
        if self.format.es_type == MmalEsType::Unknown {
            return MmalStatus::Einval;
        }
        MmalStatus::Success
    }

    /// Sends a buffer to the port (`mmal_port_send_buffer`).
    pub fn send_buffer(&mut self, buf: MmalBufferHeader) -> MmalStatus {
        if !self.is_enabled {
            return MmalStatus::Einval;
        }
        self.sent_buffers.push_back(buf);
        MmalStatus::Success
    }

    /// Processes an incoming event buffer on a control port (`vd_control_port_cb` / `isp_control_port_cb`).
    pub fn handle_control_event(&mut self, buffer: MmalBufferHeader) {
        if buffer.cmd == MMAL_EVENT_ERROR && buffer.data.len() >= 4 {
            let code = u32::from_le_bytes([
                buffer.data[0],
                buffer.data[1],
                buffer.data[2],
                buffer.data[3],
            ]);
            let status = match code {
                0 => MmalStatus::Success,
                1 => MmalStatus::Enomem,
                2 => MmalStatus::Enospc,
                3 => MmalStatus::Einval,
                4 => MmalStatus::Enosys,
                5 => MmalStatus::Eio,
                6 => MmalStatus::Eagain,
                other => MmalStatus::Other(other),
            };
            self.error_log
                .push(format!("MMAL error {code:x} \"{}\"", status.as_str()));
        }
    }
}

/// MMAL component (`MMAL_COMPONENT_T`).
#[derive(Debug, Clone)]
pub struct MmalComponent {
    pub name: String,
    pub is_enabled: bool,
    pub control: MmalPort,
    pub input: Vec<MmalPort>,
    pub output: Vec<MmalPort>,
}

impl MmalComponent {
    /// Creates an MMAL component (`mmal_component_create`).
    pub fn create(name: &str) -> Result<Self, MmalStatus> {
        let control = MmalPort::new(format!("{name}:control"), 64);
        match name {
            MMAL_COMPONENT_DEFAULT_VIDEO_RENDERER => Ok(Self {
                name: name.to_string(),
                is_enabled: false,
                control,
                input: vec![MmalPort::new(format!("{name}:in:0"), 4096)],
                output: Vec::new(),
            }),
            MMAL_COMPONENT_ISP_RESIZER => Ok(Self {
                name: name.to_string(),
                is_enabled: false,
                control,
                input: vec![MmalPort::new(format!("{name}:in:0"), 4096)],
                output: vec![MmalPort::new(format!("{name}:out:0"), 4096)],
            }),
            _ => Err(MmalStatus::Enosys),
        }
    }

    /// Enables the component (`mmal_component_enable`).
    pub fn enable(&mut self) -> MmalStatus {
        self.is_enabled = true;
        MmalStatus::Success
    }

    /// Disables the component (`mmal_component_disable`).
    pub fn disable(&mut self) -> MmalStatus {
        self.is_enabled = false;
        MmalStatus::Success
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub space: VideoColorSpace,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VLC_CODEC_I420,
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 0,
            i_frame_rate_base: 1,
            space: VideoColorSpace::Undef,
        }
    }
}

/// Display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Window type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Mmal,
    Other,
}

/// Decoder device type (`vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDecoderDeviceType {
    #[default]
    Mmal,
    Other,
}

/// MMAL decoder device handle (`vlc_decoder_device` + `mmal_decoder_device_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MmalDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub is_cma: bool,
}

impl Default for MmalDecoderDevice {
    fn default() -> Self {
        Self {
            device_type: VlcDecoderDeviceType::Mmal,
            is_cma: true,
        }
    }
}

/// Display configuration (`vout_display_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutDisplayConfig {
    pub display_width: u32,
    pub display_height: u32,
    pub window_type: VlcWindowType,
    pub display_id: i32,
}

impl Default for VoutDisplayConfig {
    fn default() -> Self {
        Self {
            display_width: 1920,
            display_height: 1080,
            window_type: VlcWindowType::Mmal,
            display_id: DISPMANX_ID_HDMI,
        }
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub data: Vec<u8>,
    pub mmal_opaque_buf: Option<MmalBufferHeader>,
    pub subpic_bufs: Vec<MmalBufferHeader>,
}

/// Rendered subpicture region (`struct subpicture_region_rendered`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubpictureRegionRendered {
    pub picture: Picture,
    pub place: VoutDisplayPlace,
    pub i_alpha: u8,
}

/// Rendered subpicture list (`vlc_render_subpicture`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcRenderSubpicture {
    pub regions: Vec<SubpictureRegionRendered>,
}

/// Subpicture region stash (`subpic_reg_stash_t` from `subpic.h`).
#[derive(Debug, Clone, Default)]
pub struct SubpicRegStash {
    pub port: Option<MmalPort>,
    pub display_id: i32,
    pub layer: u32,
    pub dest_rect: MmalRect,
    pub alpha: u32,
    pub seq: u32,
    pub open: bool,
    pub last_pts: VlcTick,
}

impl SubpicRegStash {
    /// Opens a subpicture stash (`hw_mmal_subpic_open`).
    pub fn open(&mut self, port: MmalPort, display_id: i32, layer: u32) -> MmalStatus {
        self.port = Some(port);
        self.display_id = display_id;
        self.layer = layer;
        self.open = true;
        MmalStatus::Success
    }

    /// Updates a subpicture region (`hw_mmal_subpic_update`).
    /// Returns `Ok(true)` if a subpicture buffer was applied, `Ok(false)` when none was present.
    pub fn update(
        &mut self,
        sub_buf: Option<MmalBufferHeader>,
        fmt: &VideoFormat,
        scale_out: &MmalRect,
        pts: VlcTick,
    ) -> Result<bool, MmalStatus> {
        let Some(buf) = sub_buf else {
            return Ok(false);
        };
        let Some(port) = self.port.as_mut() else {
            return Err(MmalStatus::Einval);
        };
        if !port.is_enabled {
            port.enable();
        }
        let _ = (fmt, scale_out);
        self.dest_rect = *scale_out;
        self.seq = buf.seq;
        self.last_pts = pts;
        let status = port.send_buffer(buf);
        if status != MmalStatus::Success {
            return Err(status);
        }
        Ok(true)
    }

    /// Closes the subpicture stash (`hw_mmal_subpic_close`).
    pub fn close(&mut self) {
        if let Some(port) = self.port.as_mut() {
            if port.is_enabled {
                port.disable();
            }
        }
        self.port = None;
        self.open = false;
    }
}

/// Subpicture renderer slot (`vout_subpic_t`).
#[derive(Debug, Clone, Default)]
pub struct VoutSubpic {
    pub component: Option<MmalComponent>,
    pub sub: SubpicRegStash,
}

/// ISP resizer sub-pipeline state (`struct vout_isp_conf_s`).
#[derive(Debug, Clone, Default)]
pub struct VoutIspConf {
    pub component: Option<MmalComponent>,
    pub out_q: Option<MmalQueue>,
    pub in_pool: Option<MmalPool>,
    pub out_pool: Option<MmalPool>,
    pub pending: bool,
}

impl VoutIspConf {
    /// Empties any buffered ISP output frames (`isp_empty_out_q`).
    pub fn empty_out_q(&mut self) {
        if let Some(q) = self.out_q.as_mut() {
            while q.get().is_some() {}
        }
    }

    /// Flushes ISP input and output ports and clears queued outputs (`isp_flush`).
    pub fn flush(&mut self) {
        if let Some(comp) = self.component.as_mut() {
            if let Some(input) = comp.input.get_mut(0) {
                if !input.is_enabled {
                    input.disable();
                }
            }
            if let Some(output) = comp.output.get_mut(0) {
                if output.is_enabled {
                    output.disable();
                }
            }
        }
        self.empty_out_q();
        self.pending = false;
    }

    /// Enables ISP ports and primes output buffers (`isp_prepare`).
    pub fn prepare(&mut self) -> MmalStatus {
        let Some(comp) = self.component.as_mut() else {
            return MmalStatus::Einval;
        };
        let Some(output) = comp.output.get_mut(0) else {
            return MmalStatus::Einval;
        };
        if !output.is_enabled {
            let err = output.enable();
            if err != MmalStatus::Success {
                return err;
            }
        }
        if let Some(out_pool) = self.out_pool.as_mut() {
            while let Some(buf) = out_pool.queue.get() {
                let err = output.send_buffer(buf);
                if err != MmalStatus::Success {
                    return err;
                }
            }
        }
        let Some(input) = comp.input.get_mut(0) else {
            return MmalStatus::Einval;
        };
        if !input.is_enabled {
            let err = input.enable();
            if err != MmalStatus::Success {
                return err;
            }
        }
        MmalStatus::Success
    }

    /// Releases all ISP resources (`isp_close`).
    pub fn close(&mut self) {
        if self.component.is_none() {
            return;
        }
        self.flush();
        if let Some(comp) = self.component.as_mut() {
            if comp.control.is_enabled {
                comp.control.disable();
            }
        }
        if self.out_q.is_some() {
            self.empty_out_q();
            self.out_q = None;
        }
        self.out_pool = None;
        self.in_pool = None;
        self.component = None;
    }

    /// Sets up the ISP resizer component (`isp_setup`).
    pub fn setup(&mut self, fmt: &VideoFormat) -> MmalStatus {
        let mut comp = match MmalComponent::create(MMAL_COMPONENT_ISP_RESIZER) {
            Ok(c) => c,
            Err(err) => return err,
        };
        if comp.control.enable() != MmalStatus::Success {
            self.component = Some(comp);
            self.close();
            return MmalStatus::Einval;
        }

        if let Some(input) = comp.input.get_mut(0) {
            display_set_format(fmt, &mut input.format, false);
            input.zero_copy = true;
            let err = input.format_commit();
            if err != MmalStatus::Success {
                self.component = Some(comp);
                self.close();
                return err;
            }
            input.buffer_size = input.buffer_size_recommended;
            input.buffer_num = NUM_ISP_INPUT_BUFFERS;
        }

        self.in_pool = Some(MmalPool::new(NUM_ISP_INPUT_BUFFERS, 0));
        self.out_q = Some(MmalQueue::new());

        if let Some(output) = comp.output.get_mut(0) {
            display_set_format(fmt, &mut output.format, true);
            output.zero_copy = true;
            let err = output.format_commit();
            if err != MmalStatus::Success {
                self.component = Some(comp);
                self.close();
                return err;
            }
            output.buffer_size = output.buffer_size_recommended;
            output.buffer_num = NUM_ISP_OUTPUT_BUFFERS;
            let mut out_pool = MmalPool::new(output.buffer_num, output.buffer_size);
            out_pool.restuff_on_release = true;
            self.out_pool = Some(out_pool);
        }

        self.component = Some(comp);
        let err = self.prepare();
        if err != MmalStatus::Success {
            self.close();
            return err;
        }
        MmalStatus::Success
    }

    /// Reconciles active ISP state against whether ISP is needed (`isp_check`).
    pub fn check(&mut self, fmt: &VideoFormat) -> MmalStatus {
        let has_isp = self.component.is_some();
        let wants_isp = false;

        if has_isp == wants_isp {
            MmalStatus::Success
        } else if has_isp {
            self.flush();
            let all_returned = match (&self.out_pool, &self.component) {
                (Some(pool), Some(comp)) => comp
                    .output
                    .first()
                    .is_some_and(|out| pool.queue.len() == out.buffer_num as usize),
                _ => true,
            };
            if all_returned {
                self.close();
            }
            MmalStatus::Success
        } else {
            self.setup(fmt)
        }
    }
}

/// HDMI scan mode (`HDMI_NONINTERLACED` / `HDMI_INTERLACED`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum HdmiScanMode {
    #[default]
    NonInterlaced,
    Interlaced,
}

/// HDMI output mode (`HDMI_MODE_OFF` / `HDMI_MODE_HDMI` / `HDMI_MODE_DVI`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum HdmiMode {
    #[default]
    Off,
    Dvi,
    Hdmi,
}

/// Supported HDMI TV mode entry (`TV_SUPPORTED_MODE_NEW_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TvSupportedModeNew {
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub scan_mode: HdmiScanMode,
    pub group: u32,
    pub code: u32,
}

/// Current TV display state (`TV_DISPLAY_STATE_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TvDisplayState {
    pub state: u32,
    pub hdmi_mode: HdmiMode,
    pub hdmi_mode_code: u32,
    pub hdmi_group: u32,
    pub hdmi_width: u32,
    pub hdmi_height: u32,
    pub sdtv_width: u32,
    pub sdtv_height: u32,
}

/// Abstraction over Broadcom `vc_tv_*` and `vc_gencmd` VideoCore services.
pub trait TvService {
    /// Queries display state (`vc_tv_get_display_state_id`).
    fn get_display_state(&self, display_id: i32) -> Result<TvDisplayState, MmalStatus>;
    /// Lists supported HDMI modes (`vc_tv_hdmi_get_supported_modes_new_id`).
    fn get_supported_modes(&self, display_id: i32, group: u32) -> Vec<TvSupportedModeNew>;
    /// Switches explicit HDMI mode (`vc_tv_hdmi_power_on_explicit_new_id`).
    fn hdmi_power_on_explicit(&mut self, display_id: i32, mode: HdmiMode, group: u32, code: u32);
    /// Issues `vc_gencmd("hvs_update_fields <c>")` and returns whether it succeeded.
    fn hvs_update_fields(&mut self, mode: char) -> bool;
    /// Registers TV service resolution callback (`vc_tv_register_callback`).
    fn register_callback(&mut self);
    /// Unregisters TV service resolution callback (`vc_tv_unregister_callback_full`).
    fn unregister_callback(&mut self);
}

/// Default in-memory TV service state for headless execution and unit tests.
#[derive(Debug, Clone, Default)]
pub struct MockTvService {
    pub display_state: Option<TvDisplayState>,
    pub supported_modes: Vec<TvSupportedModeNew>,
    pub power_on_calls: Vec<(i32, HdmiMode, u32, u32)>,
    pub hvs_field_history: Vec<char>,
    pub hvs_update_ok: bool,
    pub callback_registered: bool,
}

impl MockTvService {
    /// Creates an HDMI-enabled TV service stub.
    pub fn with_hdmi(width: u32, height: u32, mode_code: u32) -> Self {
        Self {
            display_state: Some(TvDisplayState {
                state: 0x01,
                hdmi_mode: HdmiMode::Hdmi,
                hdmi_mode_code: mode_code,
                hdmi_group: 1,
                hdmi_width: width,
                hdmi_height: height,
                sdtv_width: 0,
                sdtv_height: 0,
            }),
            supported_modes: Vec::new(),
            power_on_calls: Vec::new(),
            hvs_field_history: Vec::new(),
            hvs_update_ok: true,
            callback_registered: false,
        }
    }
}

impl TvService for MockTvService {
    fn get_display_state(&self, _display_id: i32) -> Result<TvDisplayState, MmalStatus> {
        self.display_state.ok_or(MmalStatus::Eio)
    }

    fn get_supported_modes(&self, _display_id: i32, _group: u32) -> Vec<TvSupportedModeNew> {
        self.supported_modes
            .iter()
            .take(VC_TV_MAX_MODE_IDS)
            .copied()
            .collect()
    }

    fn hdmi_power_on_explicit(&mut self, display_id: i32, mode: HdmiMode, group: u32, code: u32) {
        self.power_on_calls.push((display_id, mode, group, code));
        if let Some(state) = self.display_state.as_mut() {
            state.hdmi_mode = mode;
            state.hdmi_group = group;
            state.hdmi_mode_code = code;
        }
    }

    fn hvs_update_fields(&mut self, mode: char) -> bool {
        self.hvs_field_history.push(mode);
        self.hvs_update_ok
    }

    fn register_callback(&mut self) {
        self.callback_registered = true;
    }

    fn unregister_callback(&mut self) {
        self.callback_registered = false;
    }
}

/// Configuration options read from VLC variables on open/reconfigure.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MmalVoutConfig {
    pub layer: i32,
    pub adjust_refresh_rate: bool,
    pub native_interlaced: bool,
    pub display_name: String,
}

impl Default for MmalVoutConfig {
    fn default() -> Self {
        Self {
            layer: 1,
            adjust_refresh_rate: false,
            native_interlaced: false,
            display_name: "auto".to_string(),
        }
    }
}

/// Returns `true` if `chroma` is an opaque hardware MMAL chroma (`hw_mmal_chroma_is_mmal`).
pub fn hw_mmal_chroma_is_mmal(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_MMAL_OPAQUE
}

/// Returns `true` if software copy into a 2D MMAL buffer is required (`want_copy`).
pub fn want_copy(fmt: &VideoFormat) -> bool {
    fmt.i_chroma == VLC_CODEC_I420 || fmt.i_chroma == VLC_CODEC_I420_10L
}

/// Returns the preferred chroma requested from the vout core (`req_chroma`).
pub fn req_chroma(fmt: &VideoFormat) -> VlcFourcc {
    if hw_mmal_chroma_is_mmal(fmt.i_chroma) || want_copy(fmt) {
        fmt.i_chroma
    } else {
        VLC_CODEC_I420
    }
}

/// Maps VLC chroma FourCC to MMAL picture encoding (`vout_vlc_to_mmal_pic_fourcc`).
pub fn vout_vlc_to_mmal_pic_fourcc(fcc: VlcFourcc) -> VlcFourcc {
    if fcc == VLC_CODEC_MMAL_OPAQUE {
        MMAL_ENCODING_OPAQUE
    } else {
        MMAL_ENCODING_I420
    }
}

/// Populates an `MmalEsFormat` from a VLC `VideoFormat` (`display_set_format`).
///
/// Rounds `width` up to a multiple of 32 and `height` up to a multiple of 16,
/// sets crop to the exact (or visible when `is_intermediate` is true) dimensions,
/// and falls back to 1:1 SAR when either SAR numerator or denominator is zero.
pub fn display_set_format(fmt: &VideoFormat, es_fmt: &mut MmalEsFormat, is_intermediate: bool) {
    let w = if is_intermediate {
        fmt.i_visible_width
    } else {
        fmt.i_width
    };
    let h = if is_intermediate {
        fmt.i_visible_height
    } else {
        fmt.i_height
    };

    es_fmt.es_type = MmalEsType::Video;
    es_fmt.encoding = if is_intermediate {
        MMAL_ENCODING_I420
    } else {
        vout_vlc_to_mmal_pic_fourcc(fmt.i_chroma)
    };
    es_fmt.encoding_variant = 0;

    es_fmt.video.width = w.saturating_add(31) & !31;
    es_fmt.video.height = h.saturating_add(15) & !15;
    es_fmt.video.crop = MmalRect {
        x: 0,
        y: 0,
        width: w as i32,
        height: h as i32,
    };
    if fmt.i_sar_num == 0 || fmt.i_sar_den == 0 {
        es_fmt.video.par = VlcRational::new(1, 1);
    } else {
        es_fmt.video.par = VlcRational::new(fmt.i_sar_num, fmt.i_sar_den);
    }
    es_fmt.video.frame_rate = VlcRational::new(fmt.i_frame_rate, fmt.i_frame_rate_base);
    es_fmt.video.color_space = vlc_to_mmal_color_space(fmt.space);
}

/// Computes the MMAL source crop rectangle (`display_src_rect`).
pub fn display_src_rect(fmt: &VideoFormat) -> MmalRect {
    let wants_isp = false;
    MmalRect {
        x: if wants_isp { 0 } else { fmt.i_x_offset as i32 },
        y: if wants_isp { 0 } else { fmt.i_y_offset as i32 },
        width: fmt.i_visible_width as i32,
        height: fmt.i_visible_height as i32,
    }
}

/// Converts `VoutDisplayPlace` into `MmalRect` (`place_to_mmal_rect`).
pub const fn place_to_mmal_rect(place: VoutDisplayPlace) -> MmalRect {
    MmalRect {
        x: place.x,
        y: place.y,
        width: place.width as i32,
        height: place.height as i32,
    }
}

/// Updates an MMAL ES format from a picture if geometry/chroma changed (`hw_mmal_vlc_pic_to_mmal_fmt_update`).
pub fn vlc_pic_to_mmal_fmt_update(es_fmt: &mut MmalEsFormat, pic: &Picture) -> bool {
    let mut updated = MmalEsFormat::default();
    display_set_format(&pic.format, &mut updated, false);
    if es_fmt.encoding != updated.encoding
        || es_fmt.video.width != updated.video.width
        || es_fmt.video.height != updated.video.height
        || es_fmt.video.crop != updated.video.crop
        || es_fmt.video.par != updated.video.par
        || es_fmt.video.color_space != updated.video.color_space
    {
        *es_fmt = updated;
        true
    } else {
        es_fmt.video.frame_rate = updated.video.frame_rate;
        false
    }
}

/// Static lookup table mapping `mmal-display` option names to DispmanX display IDs.
const DISPLAY_NAME_TO_NUM: &[(&str, i32)] = &[
    ("auto", -1),
    ("hdmi-1", DISPMANX_ID_HDMI0),
    ("hdmi-2", DISPMANX_ID_HDMI1),
];

/// Resolves a display name (`"auto"`, `"hdmi-1"`, `"hdmi-2"`, case-insensitive) to a DispmanX ID (`find_display_num`).
///
/// Returns `-1` for `"auto"`, `DISPMANX_ID_HDMI0`/`DISPMANX_ID_HDMI1` for HDMI outputs,
/// and `-2` for unknown names.
pub fn find_display_num(name: &str) -> i32 {
    for &(entry_name, num) in DISPLAY_NAME_TO_NUM {
        if entry_name.eq_ignore_ascii_case(name) {
            return num;
        }
    }
    -2
}

/// MMAL vout display plugin state (`vout_display_t` + `vout_display_sys_t`).
#[derive(Debug, Clone)]
pub struct MmalVoutDisplay {
    pub cfg: VoutDisplayConfig,
    pub source: VideoFormat,
    pub fmt: VideoFormat,
    pub place: VoutDisplayPlace,
    pub options: MmalVoutConfig,
    pub subpicture_chromas: &'static [VlcFourcc],

    pub dec_dev: MmalDecoderDevice,
    pub component: Option<MmalComponent>,
    pub pool: Option<MmalPool>,
    pub i_planes: i32,

    pub buffers_in_transit: i32,
    pub num_buffers: u32,
    pub dest_rect: MmalRect,

    pub i_frame_rate_base: u32,
    pub i_frame_rate: u32,

    pub next_phase_check: i32,
    pub phase_offset: i32,
    pub layer: i32,

    pub adjust_refresh_rate: bool,
    pub native_interlaced: bool,
    pub b_top_field_first: bool,
    pub b_progressive: bool,
    pub force_config: bool,

    pub subs: [VoutSubpic; SUBS_MAX],
    pub subpic_bufs: [Option<MmalBufferHeader>; SUBS_MAX],
    pub isp: VoutIspConf,
    pub copy_pool: Option<MmalPool>,
    pub copy_buf: Option<MmalBufferHeader>,

    pub vzc_active: bool,
    pub vzc_is_cma: bool,
    pub info_logs: Vec<String>,
    pub warn_logs: Vec<String>,
    pub err_logs: Vec<String>,
}

impl MmalVoutDisplay {
    /// Opens and initializes the MMAL video output (`OpenMmalVout`).
    pub fn open(
        cfg: VoutDisplayConfig,
        source: VideoFormat,
        mut fmtp: VideoFormat,
        place: VoutDisplayPlace,
        dec_dev: Option<MmalDecoderDevice>,
        options: MmalVoutConfig,
    ) -> VlcResult<(Self, VideoFormat)> {
        if cfg.window_type != VlcWindowType::Mmal {
            return Err(VlcError::Unsupported(
                "MMAL vout requires VLC_WINDOW_TYPE_MMAL window".to_string(),
            ));
        }

        let dev = dec_dev.unwrap_or_default();
        if dev.device_type != VlcDecoderDeviceType::Mmal {
            return Err(VlcError::Generic("Missing MMAL decoder device".to_string()));
        }

        let needs_copy = !hw_mmal_chroma_is_mmal(source.i_chroma);
        let enc_in = if needs_copy {
            MMAL_ENCODING_I420
        } else {
            vout_vlc_to_mmal_pic_fourcc(source.i_chroma)
        };

        let mut comp = MmalComponent::create(MMAL_COMPONENT_DEFAULT_VIDEO_RENDERER)
            .map_err(|s| s.to_vlc_error())?;
        if comp.control.enable() != MmalStatus::Success {
            return Err(VlcError::Generic(
                "Failed to enable MMAL control port".to_string(),
            ));
        }

        let dest_rect = place_to_mmal_rect(place);
        let buffer_num;
        let copy_pool;

        {
            let input = comp
                .input
                .get_mut(0)
                .ok_or_else(|| VlcError::Generic("Missing renderer input port".to_string()))?;
            input.format.encoding = enc_in;
            input.format.encoding_variant = 0;
            display_set_format(&fmtp, &mut input.format, false);
            input.zero_copy = true;
            if input.format_commit() != MmalStatus::Success {
                return Err(VlcError::InvalidArg(
                    "Failed to commit format for renderer input port".to_string(),
                ));
            }
            input.buffer_size = input.buffer_size_recommended;
            if !needs_copy {
                input.buffer_num = NUM_OPAQUE_BUFFERS;
                copy_pool = None;
            } else {
                input.buffer_num = NUM_COPY_BUFFERS;
                copy_pool = Some(MmalPool::new(NUM_COPY_BUFFERS, input.buffer_size));
            }
            buffer_num = input.buffer_num;

            let region = MmalDisplayRegion {
                display_num: cfg.display_id,
                fullscreen: false,
                src_rect: display_src_rect(&fmtp),
                dest_rect,
                layer: options.layer,
                alpha: 0,
                set: MMAL_DISPLAY_SET_NUM
                    | MMAL_DISPLAY_SET_FULLSCREEN
                    | MMAL_DISPLAY_SET_SRC_RECT
                    | MMAL_DISPLAY_SET_DEST_RECT
                    | MMAL_DISPLAY_SET_LAYER,
            };
            input.display_region = Some(region);
            if input.enable() != MmalStatus::Success {
                return Err(VlcError::Generic(
                    "Failed to enable renderer input port".to_string(),
                ));
            }
        }

        if comp.enable() != MmalStatus::Success {
            return Err(VlcError::Generic(
                "Failed to enable renderer component".to_string(),
            ));
        }

        let pool = Some(MmalPool::new(buffer_num, 0));

        let mut subs: [VoutSubpic; SUBS_MAX] = Default::default();
        for (i, sub) in subs.iter_mut().enumerate() {
            let mut sub_comp = MmalComponent::create(MMAL_COMPONENT_DEFAULT_VIDEO_RENDERER)
                .map_err(|s| s.to_vlc_error())?;
            if sub_comp.control.enable() != MmalStatus::Success {
                return Err(VlcError::Generic(format!(
                    "Failed to enable control port on sub {i}"
                )));
            }
            let sub_port = sub_comp
                .input
                .first()
                .cloned()
                .ok_or_else(|| VlcError::Generic(format!("Missing sub {i} input port")))?;
            let sub_layer = (options.layer as i64 + i as i64 + 1).max(0) as u32;
            if sub.sub.open(sub_port, cfg.display_id, sub_layer) != MmalStatus::Success {
                return Err(VlcError::Generic(format!("Failed to open subpic {i}")));
            }
            if sub_comp.enable() != MmalStatus::Success {
                return Err(VlcError::Generic(format!(
                    "Failed to enable subpic component {i}"
                )));
            }
            sub.component = Some(sub_comp);
        }

        fmtp.i_chroma = req_chroma(&fmtp);

        let sys = Self {
            cfg,
            source,
            fmt: fmtp.clone(),
            place,
            options: options.clone(),
            subpicture_chromas: &HW_MMAL_VZC_SUBPICTURE_CHROMAS,
            dec_dev: dev,
            component: Some(comp),
            pool,
            i_planes: 1,
            buffers_in_transit: 0,
            num_buffers: buffer_num,
            dest_rect,
            i_frame_rate_base: 0,
            i_frame_rate: 0,
            next_phase_check: 0,
            phase_offset: 0,
            layer: options.layer,
            adjust_refresh_rate: options.adjust_refresh_rate,
            native_interlaced: options.native_interlaced,
            b_top_field_first: false,
            b_progressive: false,
            force_config: false,
            subs,
            subpic_bufs: Default::default(),
            isp: VoutIspConf::default(),
            copy_pool,
            copy_buf: None,
            vzc_active: false,
            vzc_is_cma: false,
            info_logs: Vec::new(),
            warn_logs: Vec::new(),
            err_logs: Vec::new(),
        };

        Ok((sys, fmtp))
    }

    /// Updates `dest_rect` from `self.place` (`place_dest`).
    pub fn place_dest(&mut self) {
        self.dest_rect = place_to_mmal_rect(self.place);
    }

    /// Configures display region, SAR, and optional refresh-rate locking (`configure_display`).
    pub fn configure_display(&mut self, tv: &mut dyn TvService) -> VlcResult<()> {
        let _ = self.isp.check(&self.fmt);

        let Some(comp) = self.component.as_mut() else {
            return Err(VlcError::Generic("MMAL component not initialized".to_string()));
        };
        let Some(input) = comp.input.get_mut(0) else {
            return Err(VlcError::Generic("MMAL input port missing".to_string()));
        };

        input.format.video.par = VlcRational::new(self.source.i_sar_num, self.source.i_sar_den);
        let status = input.format_commit();
        if status != MmalStatus::Success {
            self.err_logs.push(format!(
                "Failed to commit format for input port {} ({status})",
                input.name
            ));
            return Err(VlcError::InvalidArg("MMAL format commit failed".to_string()));
        }

        self.dest_rect = place_to_mmal_rect(self.place);
        let display_region = MmalDisplayRegion {
            display_num: self.cfg.display_id,
            fullscreen: false,
            src_rect: display_src_rect(&self.fmt),
            dest_rect: self.dest_rect,
            layer: self.layer,
            alpha: MMAL_DISPLAY_ALPHA_OPAQUE_FIXED,
            set: MMAL_DISPLAY_SET_FULLSCREEN
                | MMAL_DISPLAY_SET_SRC_RECT
                | MMAL_DISPLAY_SET_DEST_RECT
                | MMAL_DISPLAY_SET_LAYER
                | MMAL_DISPLAY_SET_ALPHA,
        };
        if let Some(input) = self
            .component
            .as_mut()
            .and_then(|c| c.input.get_mut(0))
        {
            input.display_region = Some(display_region);
        }

        self.adjust_refresh_rate = self.options.adjust_refresh_rate;
        self.native_interlaced = self.options.native_interlaced;
        if self.adjust_refresh_rate {
            self.adjust_refresh_rate(tv);
            let _ = self.set_latency_target(true);
        }

        Ok(())
    }

    /// Handles window resize notifications (`SetDisplaySize`).
    pub fn set_display_size(
        &mut self,
        _width: u32,
        _height: u32,
        tv: &mut dyn TvService,
    ) -> VlcResult<()> {
        self.configure_display(tv)
    }

    /// Resets output picture format to source while normalizing chroma (`vd_reset_pictures`).
    pub fn vd_reset_pictures(&self, fmt: &mut VideoFormat) -> VlcResult<()> {
        *fmt = self.source.clone();
        fmt.i_chroma = req_chroma(fmt);
        Ok(())
    }

    /// Handles video placement change notifications (`vd_video_place_changed`).
    pub fn vd_video_place_changed(
        &mut self,
        place: Option<VoutDisplayPlace>,
        tv: &mut dyn TvService,
    ) -> VlcResult<()> {
        if let Some(p) = place {
            self.place = p;
        }
        self.configure_display(tv)
    }

    /// Handles source aspect or crop changes (`vd_aspect_changed`).
    pub fn vd_aspect_changed(
        &mut self,
        source: Option<VideoFormat>,
        tv: &mut dyn TvService,
    ) -> VlcResult<()> {
        if let Some(src) = source {
            self.source = src;
        }
        self.vd_video_place_changed(None, tv)
    }

    /// Imports up to `SUBS_MAX` rendered subpicture regions into `subpic_bufs` (`attach_subpics`).
    pub fn attach_subpics(&mut self, spic: &VlcRenderSubpicture) -> VlcResult<()> {
        if !self.vzc_active {
            self.vzc_is_cma = self.dec_dev.is_cma;
            self.vzc_active = true;
        }

        for (n, r) in spic.regions.iter().take(SUBS_MAX).enumerate() {
            let region = MmalDisplayRegion {
                display_num: self.cfg.display_id,
                fullscreen: false,
                src_rect: MmalRect {
                    x: 0,
                    y: 0,
                    width: r.picture.format.i_visible_width as i32,
                    height: r.picture.format.i_visible_height as i32,
                },
                dest_rect: MmalRect {
                    x: r.place.x,
                    y: r.place.y,
                    width: r.place.width as i32,
                    height: r.place.height as i32,
                },
                layer: self.layer + n as i32 + 1,
                alpha: r.i_alpha as u32,
                set: MMAL_DISPLAY_SET_SRC_RECT
                    | MMAL_DISPLAY_SET_DEST_RECT
                    | MMAL_DISPLAY_SET_ALPHA,
            };
            self.subpic_bufs[n] = Some(MmalBufferHeader {
                cmd: 0,
                data: r.picture.data.clone(),
                length: r.picture.data.len() as u32,
                flags: MMAL_BUFFER_HEADER_FLAG_FRAME_END,
                pts: r.picture.date,
                dts: VLC_TICK_INVALID,
                seq: if n == 0 { 1 } else { (n + 1) as u32 },
                display_region: Some(region),
            });
        }
        Ok(())
    }

    /// Prepares the picture and subpictures for display (`vd_prepare`).
    pub fn vd_prepare(
        &mut self,
        p_pic: &Picture,
        subpicture: Option<&VlcRenderSubpicture>,
        _date: VlcTick,
        tv: &mut dyn TvService,
    ) {
        if self.force_config
            || p_pic.format.i_frame_rate != self.i_frame_rate
            || p_pic.format.i_frame_rate_base != self.i_frame_rate_base
            || p_pic.b_progressive != self.b_progressive
            || p_pic.b_top_field_first != self.b_top_field_first
        {
            self.force_config = false;
            self.b_top_field_first = p_pic.b_top_field_first;
            self.b_progressive = p_pic.b_progressive;
            self.i_frame_rate = p_pic.format.i_frame_rate;
            self.i_frame_rate_base = p_pic.format.i_frame_rate_base;
            let _ = self.configure_display(tv);
        }

        if let Some(spic) = subpicture {
            let _ = self.attach_subpics(spic);
        }

        if want_copy(&self.fmt) {
            if self.copy_buf.take().is_some() {
                self.err_logs.push("Copy buf not NULL".to_string());
            }

            let mut buf = self
                .copy_pool
                .as_mut()
                .and_then(|pool| pool.queue.get())
                .unwrap_or_default();
            buf.data = p_pic.data.clone();
            buf.length = p_pic.data.len() as u32;
            buf.pts = p_pic.date;
            buf.flags = MMAL_BUFFER_HEADER_FLAG_FRAME_END;
            self.copy_buf = Some(buf);
        }

        let _ = self.isp.check(&self.fmt);
    }

    /// Pushes the prepared frame and subpicture overlays to the MMAL renderer (`vd_display`).
    pub fn vd_display(&mut self, p_pic: &Picture) {
        let mut failed = false;

        if let Some(comp) = self.component.as_mut() {
            if let Some(input) = comp.input.get_mut(0) {
                if !input.is_enabled && input.enable() != MmalStatus::Success {
                    self.err_logs.push("Input port enable failed".to_string());
                    failed = true;
                }

                if !failed {
                    if let Some(buf) = self.copy_buf.take() {
                        if input.send_buffer(buf) != MmalStatus::Success {
                            self.err_logs
                                .push("Send copy buffer to render input failed".to_string());
                            failed = true;
                        }
                    } else if self.isp.pending {
                        self.isp.pending = false;
                        if let Some(buf) = self.isp.out_q.as_mut().and_then(|q| q.get()) {
                            if input.send_buffer(buf) != MmalStatus::Success {
                                self.err_logs
                                    .push("Send ISP buffer to render input failed".to_string());
                                failed = true;
                            }
                        } else {
                            failed = true;
                        }
                    } else {
                        let mut pic_buf = p_pic.mmal_opaque_buf.clone().or_else(|| {
                            self.pool.as_mut().and_then(|pool| pool.queue.get())
                        });
                        if let Some(mut buf) = pic_buf.take() {
                            buf.pts = p_pic.date;
                            if vlc_pic_to_mmal_fmt_update(&mut input.format, p_pic)
                                && input.format_commit() != MmalStatus::Success
                            {
                                self.warn_logs
                                    .push("Input format commit failed".to_string());
                            }
                            if input.send_buffer(buf) != MmalStatus::Success {
                                self.err_logs
                                    .push("Send buffer to input failed".to_string());
                                failed = true;
                            }
                        } else {
                            self.err_logs
                                .push("Replicated buffer get fail".to_string());
                            failed = true;
                        }
                    }
                }
            }
        }

        if !failed {
            let is_mmal_pic = hw_mmal_chroma_is_mmal(p_pic.format.i_chroma);
            let mut subpic_idx = 0usize;
            for sub_no in 0..SUBS_MAX {
                let embedded_sub = if is_mmal_pic {
                    p_pic.subpic_bufs.get(sub_no).cloned()
                } else {
                    None
                };
                let chosen = if embedded_sub.is_some() {
                    embedded_sub
                } else {
                    let b = self.subpic_bufs.get_mut(subpic_idx).and_then(Option::take);
                    subpic_idx += 1;
                    b
                };

                match self.subs[sub_no].sub.update(
                    chosen,
                    &p_pic.format,
                    &self.dest_rect,
                    p_pic.date,
                ) {
                    Ok(false) => break,
                    Ok(true) => {}
                    Err(_) => break,
                }
            }
        }

        for slot in &mut self.subpic_bufs {
            *slot = None;
        }

        if self.next_phase_check == 0 && self.adjust_refresh_rate {
            self.maintain_phase_sync();
        }
        self.next_phase_check = (self.next_phase_check + 1) % PHASE_CHECK_INTERVAL;
    }

    /// Configures MMAL audio/video latency target (`set_latency_target`).
    pub fn set_latency_target(&mut self, enable: bool) -> VlcResult<()> {
        let Some(input) = self
            .component
            .as_mut()
            .and_then(|c| c.input.get_mut(0))
        else {
            return Err(VlcError::Generic("Missing MMAL input port".to_string()));
        };

        input.latency_target = Some(MmalAudioLatencyTarget {
            enable,
            filter: 2,
            target: 4000,
            shift: 3,
            speed_factor: -135,
            inter_factor: 500,
            adj_cap: 20,
        });
        Ok(())
    }

    /// Selects and applies the best matching HDMI refresh rate and HVS field mode (`adjust_refresh_rate`).
    pub fn adjust_refresh_rate(&mut self, tv: &mut dyn TvService) {
        if self.source.i_frame_rate == 0 || self.source.i_frame_rate_base == 0 {
            return;
        }
        let frame_rate =
            self.source.i_frame_rate as f64 / self.source.i_frame_rate_base as f64;
        if frame_rate <= 0.0 {
            return;
        }

        let Ok(display_state) = tv.get_display_state(self.cfg.display_id) else {
            return;
        };
        if display_state.hdmi_mode == HdmiMode::Off {
            return;
        }

        let supported_modes =
            tv.get_supported_modes(self.cfg.display_id, display_state.hdmi_group);

        let mut best_id: Option<usize> = None;
        let mut best_score = f64::INFINITY;

        for (i, mode) in supported_modes.iter().enumerate() {
            if !self.native_interlaced {
                if mode.width != display_state.hdmi_width
                    || mode.height != display_state.hdmi_height
                    || mode.scan_mode == HdmiScanMode::Interlaced
                {
                    continue;
                }
            } else {
                if mode.width != self.source.i_visible_width
                    || mode.height != self.source.i_visible_height
                {
                    continue;
                }
                let expected_scan = if self.b_progressive {
                    HdmiScanMode::NonInterlaced
                } else {
                    HdmiScanMode::Interlaced
                };
                if mode.scan_mode != expected_scan {
                    continue;
                }
            }

            let score = (mode.frame_rate as f64) % frame_rate;
            if best_id.is_none() || score < best_score {
                best_id = Some(i);
                best_score = score;
            }
        }

        if let Some(idx) = best_id {
            let best = supported_modes[idx];
            if display_state.hdmi_mode_code != best.code {
                self.info_logs.push(format!(
                    "Setting HDMI refresh rate to {}",
                    best.frame_rate
                ));
                tv.hdmi_power_on_explicit(
                    self.cfg.display_id,
                    HdmiMode::Hdmi,
                    best.group,
                    best.code,
                );
            }

            if self.native_interlaced && best.scan_mode == HdmiScanMode::Interlaced {
                let hvs_mode = if self.b_top_field_first { '1' } else { '2' };
                if !tv.hvs_update_fields(hvs_mode) {
                    self.warn_logs
                        .push("Could not set hvs field mode".to_string());
                } else {
                    self.info_logs.push(format!(
                        "Configured hvs field mode for interlaced {} playback",
                        if self.b_top_field_first { "tff" } else { "bff" }
                    ));
                }
            }
        }
    }

    /// Reads renderer phase stats and adjusts presentation phase toward 25% (`maintain_phase_sync`).
    pub fn maintain_phase_sync(&mut self) {
        if self.i_frame_rate == 0 || self.i_frame_rate_base == 0 {
            return;
        }
        let fps = self.i_frame_rate as f64 / self.i_frame_rate_base as f64;
        if fps <= 0.0 {
            return;
        }
        let frame_duration = (CLOCK_FREQ as f64 / fps) as i32;
        if frame_duration <= 0 {
            return;
        }

        let Some(render_stats) = self
            .component
            .as_ref()
            .and_then(|c| c.input.first())
            .map(|p| p.render_stats)
        else {
            return;
        };

        if !render_stats.valid {
            return;
        }

        let phase = render_stats.phase as f64;
        let fd = frame_duration as f64;
        if phase > 0.1 * fd && phase < 0.75 * fd {
            return;
        }

        let mut phase_offset = (fd * PHASE_OFFSET_TARGET) as i32 - render_stats.phase as i32;
        if phase_offset < 0 {
            phase_offset += frame_duration;
        } else {
            phase_offset %= frame_duration;
        }

        self.phase_offset += phase_offset;
        self.phase_offset %= frame_duration;

        // Reset the latency target so it does not get confused by the jump in offset.
        let _ = self.set_latency_target(false);
        let _ = self.set_latency_target(true);
    }

    /// Tears down all MMAL components, subpictures, ISP, and HVS interlaced mode (`CloseMmalVout`).
    pub fn close(&mut self, tv: &mut dyn TvService) {
        for slot in &mut self.subpic_bufs {
            *slot = None;
        }

        for sub in &mut self.subs {
            if let Some(comp) = sub.component.as_mut() {
                sub.sub.close();
                if comp.control.is_enabled {
                    comp.control.disable();
                }
                if comp.is_enabled {
                    comp.disable();
                }
                sub.component = None;
            }
        }

        self.copy_buf = None;
        self.copy_pool = None;

        if let Some(comp) = self.component.as_mut() {
            if let Some(input) = comp.input.get_mut(0) {
                if input.is_enabled {
                    input.disable();
                }
            }
            if comp.control.is_enabled {
                comp.control.disable();
            }
            if comp.is_enabled {
                comp.disable();
            }
        }

        self.pool = None;
        self.component = None;
        self.isp.close();
        self.vzc_active = false;

        if self.native_interlaced && !tv.hvs_update_fields('0') {
            self.warn_logs
                .push("Could not reset hvs field mode".to_string());
        }
    }
}

/// MMAL vout window plugin state (`vlc_window_t` for `OpenMmalWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MmalWindow {
    pub window_type: VlcWindowType,
    pub display_id: i32,
    pub display_name: String,
    pub width: u32,
    pub height: u32,
    pub enabled: bool,
    pub warnings: Vec<String>,
}

impl MmalWindow {
    /// Opens an MMAL window handle for the configured `mmal-display` option (`OpenMmalWindow`).
    pub fn open(display_name: impl Into<String>) -> Self {
        let display_name = display_name.into();
        let display_id_raw = find_display_num(&display_name);
        let display_id = if display_id_raw >= 0 {
            display_id_raw
        } else {
            DISPMANX_ID_HDMI
        };
        let mut warnings = Vec::new();
        if display_id_raw < -1 {
            warnings.push(format!("Unknown display device: '{display_name}'"));
        }

        Self {
            window_type: VlcWindowType::Mmal,
            display_id,
            display_name,
            width: 0,
            height: 0,
            enabled: false,
            warnings,
        }
    }

    /// Queries the current HDMI/SDTV resolution and reports it (`send_resolution`).
    pub fn send_resolution(&mut self, tv: &dyn TvService) -> VlcResult<(u32, u32)> {
        let state = tv
            .get_display_state(self.display_id)
            .map_err(|_| VlcError::Io("Failed to query display resolution".to_string()))?;

        if (state.state & 0xFF) != 0 {
            self.width = state.hdmi_width;
            self.height = state.hdmi_height;
            Ok((self.width, self.height))
        } else if (state.state & 0xFF00) != 0 {
            self.width = state.sdtv_width;
            self.height = state.sdtv_height;
            Ok((self.width, self.height))
        } else {
            Err(VlcError::InvalidArg(format!(
                "Invalid display state 0x{:x}",
                state.state
            )))
        }
    }

    /// Enables the MMAL window and registers the TV service callback (`EnableWindow`).
    pub fn enable(&mut self, tv: &mut dyn TvService) -> VlcResult<(u32, u32)> {
        let res = self.send_resolution(tv)?;
        tv.register_callback();
        self.enabled = true;
        Ok(res)
    }

    /// Disables the MMAL window and unregisters the TV service callback (`DisableWindow`).
    pub fn disable(&mut self, tv: &mut dyn TvService) {
        tv.unregister_callback();
        self.enabled = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_num_and_window_resolution_work() {
        assert_eq!(find_display_num("auto"), -1);
        assert_eq!(find_display_num("HDMI-1"), DISPMANX_ID_HDMI0);
        assert_eq!(find_display_num("hdmi-2"), DISPMANX_ID_HDMI1);
        assert_eq!(find_display_num("vga"), -2);

        let mut win = MmalWindow::open("hdmi-2");
        assert_eq!(win.display_id, DISPMANX_ID_HDMI1);
        assert!(win.warnings.is_empty());

        let mut tv = MockTvService::with_hdmi(1920, 1080, 16);
        let res = win.enable(&mut tv).expect("HDMI resolution should succeed");
        assert_eq!(res, (1920, 1080));
        assert!(tv.callback_registered);
        assert!(win.enabled);

        win.disable(&mut tv);
        assert!(!tv.callback_registered);
        assert!(!win.enabled);

        let bad_win = MmalWindow::open("unknown-out");
        assert_eq!(bad_win.display_id, DISPMANX_ID_HDMI);
        assert_eq!(bad_win.warnings.len(), 1);
    }

    #[test]
    fn chroma_and_format_alignment_match_upstream() {
        let fmt = VideoFormat {
            i_chroma: VLC_CODEC_I420_10L,
            i_width: 1920,
            i_height: 1080,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 1910,
            i_visible_height: 1070,
            i_sar_num: 0,
            i_sar_den: 1,
            i_frame_rate: 24000,
            i_frame_rate_base: 1001,
            space: VideoColorSpace::Bt709,
        };
        assert!(want_copy(&fmt));
        assert_eq!(req_chroma(&fmt), VLC_CODEC_I420_10L);
        assert_eq!(vout_vlc_to_mmal_pic_fourcc(VLC_CODEC_MMAL_OPAQUE), MMAL_ENCODING_OPAQUE);
        assert_eq!(vout_vlc_to_mmal_pic_fourcc(VLC_CODEC_I420), MMAL_ENCODING_I420);

        let mut es = MmalEsFormat::default();
        display_set_format(&fmt, &mut es, false);
        assert_eq!(es.video.width, 1920);
        assert_eq!(es.video.height, 1088); // 1080 rounded up to multiple of 16
        assert_eq!(es.video.crop.width, 1920);
        assert_eq!(es.video.crop.height, 1080);
        assert_eq!(es.video.par, VlcRational::new(1, 1));
        assert_eq!(es.video.color_space, MmalColorSpace::ItuR709);

        let mut es_inter = MmalEsFormat::default();
        display_set_format(&fmt, &mut es_inter, true);
        assert_eq!(es_inter.video.width, 1920); // 1910 rounded up to multiple of 32
        assert_eq!(es_inter.video.height, 1072); // 1070 rounded up to multiple of 16
        assert_eq!(es_inter.video.crop.width, 1910);
        assert_eq!(es_inter.video.crop.height, 1070);
    }

    #[test]
    fn refresh_rate_selection_and_interlaced_hvs_mode() {
        let cfg = VoutDisplayConfig::default();
        let source = VideoFormat {
            i_chroma: VLC_CODEC_I420,
            i_width: 1920,
            i_height: 1080,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 1920,
            i_visible_height: 1080,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 25,
            i_frame_rate_base: 1,
            space: VideoColorSpace::Bt709,
        };
        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let opts = MmalVoutConfig {
            layer: 2,
            adjust_refresh_rate: true,
            native_interlaced: true,
            display_name: "hdmi-1".to_string(),
        };

        let (mut vout, negotiated) =
            MmalVoutDisplay::open(cfg, source.clone(), source.clone(), place, None, opts)
                .expect("open should succeed");
        assert_eq!(negotiated.i_chroma, VLC_CODEC_I420);

        let mut tv = MockTvService::with_hdmi(1920, 1080, 16);
        tv.supported_modes = vec![
            TvSupportedModeNew {
                width: 1920,
                height: 1080,
                frame_rate: 60,
                scan_mode: HdmiScanMode::Interlaced,
                group: 1,
                code: 5,
            },
            TvSupportedModeNew {
                width: 1920,
                height: 1080,
                frame_rate: 50,
                scan_mode: HdmiScanMode::Interlaced,
                group: 1,
                code: 20,
            },
        ];

        let pic = Picture {
            format: source,
            date: vlc_tick_from_ms(40),
            b_progressive: false,
            b_top_field_first: true,
            data: vec![0x80; 64],
            mmal_opaque_buf: None,
            subpic_bufs: Vec::new(),
        };

        vout.vd_prepare(&pic, None, pic.date, &mut tv);
        assert_eq!(tv.power_on_calls, vec![(DISPMANX_ID_HDMI, HdmiMode::Hdmi, 1, 20)]);
        assert_eq!(tv.hvs_field_history, vec!['1']);

        vout.vd_display(&pic);
        let sent_count = vout
            .component
            .as_ref()
            .and_then(|c| c.input.first())
            .map_or(0, |p| p.sent_buffers.len());
        assert_eq!(sent_count, 1);

        vout.close(&mut tv);
        assert_eq!(tv.hvs_field_history, vec!['1', '0']);
        assert!(vout.component.is_none());
    }

    #[test]
    fn phase_sync_adjusts_only_outside_sweet_spot() {
        let cfg = VoutDisplayConfig::default();
        let source = VideoFormat {
            i_chroma: VLC_CODEC_MMAL_OPAQUE,
            i_width: 1280,
            i_height: 720,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 1280,
            i_visible_height: 720,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 50,
            i_frame_rate_base: 1,
            space: VideoColorSpace::Bt709,
        };
        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        };
        let (mut vout, _) = MmalVoutDisplay::open(
            cfg,
            source.clone(),
            source,
            place,
            None,
            MmalVoutConfig::default(),
        )
        .expect("open should succeed");

        vout.i_frame_rate = 50;
        vout.i_frame_rate_base = 1; // frame_duration = 20_000 us

        // Inside [0.1 * 20_000, 0.75 * 20_000] => [2_000, 15_000]: no change
        if let Some(input) = vout.component.as_mut().and_then(|c| c.input.get_mut(0)) {
            input.render_stats = MmalVideoRenderStats {
                valid: true,
                match_count: 1,
                period: 20_000,
                phase: 5_000,
                hvs_status: 0,
            };
        }
        vout.maintain_phase_sync();
        assert_eq!(vout.phase_offset, 0);

        // Outside sweet spot (phase = 1_000 < 2_000): moves toward 0.25 * 20_000 = 5_000 (+4_000)
        if let Some(input) = vout.component.as_mut().and_then(|c| c.input.get_mut(0)) {
            input.render_stats.phase = 1_000;
        }
        vout.maintain_phase_sync();
        assert_eq!(vout.phase_offset, 4_000);
    }
}
