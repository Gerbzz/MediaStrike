//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/omxil.h`.
//!
//! Original upstream file: `modules/codec/omxil/omxil.h`
//! Copyright (C) 2010 VLC authors and VideoLAN
//! Authors: Gildas Bazin <gbazin@videolan.org>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum OpenMAX IL component/role string length including NUL terminator (`OMX_MAX_STRINGNAME_SIZE`).
pub const OMX_MAX_STRINGNAME_SIZE: usize = 128;

/// Maximum number of candidate OMX components tracked in `DecoderSys::ppsz_components` (`MAX_COMPONENTS_LIST_SIZE`).
pub const MAX_COMPONENTS_LIST_SIZE: usize = 32;

/// OpenMAX IL tick clock frequency in ticks per second (`OMX_TICKS_PER_SECOND`).
pub const OMX_TICKS_PER_SECOND: i64 = 1_000_000;

/// Wildcard port index (`OMX_ALL`).
pub const OMX_ALL: u32 = 0xFFFF_FFFF;

/// Standard OpenMAX IL specification version constants (1.1.1 / 1.1.2 baseline).
pub const OMX_VERSION_MAJOR: u8 = 1;
pub const OMX_VERSION_MINOR: u8 = 1;
pub const OMX_VERSION_REV: u8 = 1;
pub const OMX_VERSION_STEP: u8 = 0;

/// Buffer ownership constant matching C `BUF_STATE_NOT_OWNED`.
pub const BUF_STATE_NOT_OWNED: u32 = 0;
/// Buffer ownership constant matching C `BUF_STATE_OWNED`.
pub const BUF_STATE_OWNED: u32 = 1;

/// OpenMAX IL buffer flags (`OMX_BUFFERFLAG_*`).
pub const OMX_BUFFERFLAG_EOS: u32 = 0x0000_0001;
pub const OMX_BUFFERFLAG_STARTTIME: u32 = 0x0000_0002;
pub const OMX_BUFFERFLAG_DECODEONLY: u32 = 0x0000_0004;
pub const OMX_BUFFERFLAG_DATACORRUPT: u32 = 0x0000_0008;
pub const OMX_BUFFERFLAG_ENDOFFRAME: u32 = 0x0000_0010;
pub const OMX_BUFFERFLAG_SYNCFRAME: u32 = 0x0000_0020;
pub const OMX_BUFFERFLAG_EXTRADATA: u32 = 0x0000_0040;
pub const OMX_BUFFERFLAG_CODECCONFIG: u32 = 0x0000_0080;

/// OpenMAX IL codec quirk bitflags (`OMXCODEC_*` from `omxil_utils.h`).
pub const OMXCODEC_NO_QUIRKS: u32 = 0;
pub const OMXCODEC_QUIRKS_NEED_CSD: u32 = 0x1;
pub const OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING: u32 = 0x2;
pub const OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED: u32 = 0x4;
pub const OMXCODEC_AUDIO_QUIRKS_NEED_CHANNELS: u32 = 0x8;

/// Buffer ownership state for OpenMAX IL buffers (`BUF_STATE_NOT_OWNED` / `BUF_STATE_OWNED`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum BufState {
    #[default]
    NotOwned = BUF_STATE_NOT_OWNED,
    Owned = BUF_STATE_OWNED,
}

impl BufState {
    /// Converts a raw integer ownership state into `BufState`.
    pub const fn from_u32(val: u32) -> Option<Self> {
        match val {
            BUF_STATE_NOT_OWNED => Some(Self::NotOwned),
            BUF_STATE_OWNED => Some(Self::Owned),
            _ => None,
        }
    }
}

/// Split 64-bit OpenMAX timestamp representation used when `OMX_SKIP64BIT` / `RPI_OMX` is active.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxTicksSplit {
    pub n_low_part: u32,
    pub n_high_part: u32,
}

/// Converts a split 32-bit pair (`OMX_TICKS` under `OMX_SKIP64BIT`) to a signed 64-bit tick value (`FromOmxTicks`).
pub const fn from_omx_ticks_split(value: OmxTicksSplit) -> i64 {
    ((value.n_high_part as i64) << 32) | (value.n_low_part as i64)
}

/// Converts a signed 64-bit tick value into a split 32-bit pair (`ToOmxTicks` under `OMX_SKIP64BIT`).
pub const fn to_omx_ticks_split(value: i64) -> OmxTicksSplit {
    OmxTicksSplit {
        n_low_part: (value & 0xFFFF_FFFF) as u32,
        n_high_part: ((value >> 32) & 0xFFFF_FFFF) as u32,
    }
}

/// OpenMAX IL specification version (`OMX_VERSIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxVersion {
    pub major: u8,
    pub minor: u8,
    pub revision: u8,
    pub step: u8,
}

impl Default for OmxVersion {
    fn default() -> Self {
        Self {
            major: OMX_VERSION_MAJOR,
            minor: OMX_VERSION_MINOR,
            revision: OMX_VERSION_REV,
            step: OMX_VERSION_STEP,
        }
    }
}

/// Safe opaque handle to an OpenMAX IL component instance (`OMX_HANDLETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxHandle(pub u64);

/// Port direction (`OMX_DIRTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxDirection {
    #[default]
    Input = 0,
    Output = 1,
}

/// Port domain (`OMX_PORTDOMAINTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxPortDomain {
    Audio = 0,
    #[default]
    Video = 1,
    Image = 2,
    Other = 3,
}

/// OpenMAX IL component state (`OMX_STATETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxState {
    Invalid = 0,
    #[default]
    Loaded = 1,
    Idle = 2,
    Executing = 3,
    Pause = 4,
    WaitForResources = 5,
}

/// OpenMAX IL command (`OMX_COMMANDTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxCommand {
    StateSet = 0,
    Flush = 1,
    PortDisable = 2,
    PortEnable = 3,
    MarkBuffer = 4,
}

/// OpenMAX IL event notification type (`OMX_EVENTTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxEventType {
    CmdComplete = 0,
    Error = 1,
    Mark = 2,
    PortSettingsChanged = 3,
    BufferFlag = 4,
    ResourcesAcquired = 5,
    ComponentResumed = 6,
    DynamicResourcesAvailable = 7,
    PortFormatDetected = 8,
}

/// OpenMAX IL error code (`OMX_ERRORTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxError {
    #[default]
    None = 0,
    InsufficientResources = 0x8000_1000,
    Undefined = 0x8000_1001,
    InvalidComponentName = 0x8000_1002,
    ComponentNotFound = 0x8000_1003,
    InvalidComponent = 0x8000_1004,
    BadParameter = 0x8000_1005,
    NotImplemented = 0x8000_1006,
    Underflow = 0x8000_1007,
    Overflow = 0x8000_1008,
    Hardware = 0x8000_1009,
    InvalidState = 0x8000_100A,
    StreamCorrupt = 0x8000_100B,
    PortsNotCompatible = 0x8000_100C,
    ResourcesLost = 0x8000_100D,
    NoMore = 0x8000_100E,
    VersionMismatch = 0x8000_100F,
    NotReady = 0x8000_1010,
    Timeout = 0x8000_1011,
    SameState = 0x8000_1012,
    ResourcesPreempted = 0x8000_1013,
    IncorrectStateTransition = 0x8000_1017,
    IncorrectStateOperation = 0x8000_1018,
    UnsupportedSetting = 0x8000_1019,
    UnsupportedIndex = 0x8000_101A,
    BadPortIndex = 0x8000_101B,
    PortUnpopulated = 0x8000_101C,
}

impl OmxError {
    /// Converts this OpenMAX error into a `VlcResult<()>`.
    pub fn into_vlc_result(self) -> VlcResult<()> {
        match self {
            Self::None => Ok(()),
            Self::InsufficientResources => Err(VlcError::NoMem),
            Self::Timeout => Err(VlcError::Timeout),
            Self::ComponentNotFound | Self::NoMore => {
                Err(VlcError::NotFound(format!("OMX error: {self:?}")))
            }
            Self::NotImplemented | Self::UnsupportedSetting | Self::UnsupportedIndex => {
                Err(VlcError::Unsupported(format!("OMX error: {self:?}")))
            }
            Self::BadParameter | Self::BadPortIndex | Self::InvalidComponentName => {
                Err(VlcError::InvalidArg(format!("OMX error: {self:?}")))
            }
            other => Err(VlcError::Generic(format!("OMX error: {other:?}"))),
        }
    }
}

/// OpenMAX IL buffer header (`OMX_BUFFERHEADERTYPE`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxBufferHeader {
    pub data: Vec<u8>,
    pub n_alloc_len: u32,
    pub n_filled_len: u32,
    pub n_offset: u32,
    pub app_private_state: BufState,
    pub platform_private_index: Option<usize>,
    pub n_tick_count: u32,
    pub n_time_stamp: VlcTick,
    pub n_flags: u32,
    pub n_output_port_index: u32,
    pub n_input_port_index: u32,
}

impl OmxBufferHeader {
    /// Creates a new buffer header backed by `alloc_len` zeroed bytes.
    pub fn new(alloc_len: usize) -> Self {
        Self {
            data: vec![0u8; alloc_len],
            n_alloc_len: alloc_len as u32,
            ..Self::default()
        }
    }

    /// Returns the valid payload slice `[n_offset .. n_offset + n_filled_len]`, clamped safely.
    pub fn payload(&self) -> &[u8] {
        let start = (self.n_offset as usize).min(self.data.len());
        let end = start.saturating_add(self.n_filled_len as usize).min(self.data.len());
        &self.data[start..end]
    }
}

/// Thread-safe FIFO buffer queue mirroring `OmxFifo` and `OMX_FIFO_*` macros.
#[derive(Debug)]
pub struct OmxFifo {
    queue: Mutex<VecDeque<OmxBufferHeader>>,
    wait: Condvar,
    offset: usize,
}

impl Default for OmxFifo {
    fn default() -> Self {
        Self::new(0)
    }
}

impl OmxFifo {
    /// Initializes an `OmxFifo` with the given link field offset (`OMX_FIFO_INIT`).
    pub fn new(offset: usize) -> Self {
        Self {
            queue: Mutex::new(VecDeque::new()),
            wait: Condvar::new(),
            offset,
        }
    }

    /// Returns the configured link offset mirroring `OmxFifo::offset`.
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Pushes a buffer header to the tail of the FIFO and signals one waiter (`OMX_FIFO_PUT`).
    pub fn put(&self, buffer: OmxBufferHeader) {
        let mut guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        guard.push_back(buffer);
        self.wait.notify_one();
    }

    /// Checks whether a buffer is currently queued (`OMX_FIFO_PEEK` non-null check).
    pub fn peek_present(&self) -> bool {
        let guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        !guard.is_empty()
    }

    /// Clones the front buffer without removing it (`OMX_FIFO_PEEK`).
    pub fn peek(&self) -> Option<OmxBufferHeader> {
        let guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        guard.front().cloned()
    }

    /// Pops a buffer immediately if one is available, without blocking.
    pub fn try_get(&self) -> Option<OmxBufferHeader> {
        let mut guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        guard.pop_front()
    }

    /// Waits up to `timeout` for a buffer to become available and pops it (`OMX_FIFO_GET_TIMEOUT`).
    pub fn get_timeout(&self, timeout: Duration) -> Option<OmxBufferHeader> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        while guard.is_empty() {
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            let (next_guard, wait_res) = self
                .wait
                .wait_timeout(guard, deadline.saturating_duration_since(now))
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() && guard.is_empty() {
                return None;
            }
        }
        guard.pop_front()
    }

    /// Returns the number of queued buffers.
    pub fn len(&self) -> usize {
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Returns `true` if the FIFO has no queued buffers.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drains all queued buffers and returns how many were removed.
    pub fn clear(&self) -> usize {
        let mut guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        let count = guard.len();
        guard.clear();
        count
    }
}

/// Video port format metadata (`OMX_VIDEO_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxVideoPortDefinition {
    pub c_mime_type: String,
    pub n_frame_width: u32,
    pub n_frame_height: u32,
    pub n_stride: i32,
    pub n_slice_height: u32,
    pub n_bitrate: u32,
    pub x_framerate: u32,
    pub b_flag_error_concealment: bool,
    pub e_compression_format: u32,
    pub e_color_format: u32,
}

/// Audio port format metadata (`OMX_AUDIO_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxAudioPortDefinition {
    pub c_mime_type: String,
    pub b_flag_error_concealment: bool,
    pub e_encoding: u32,
}

/// Image port format metadata (`OMX_IMAGE_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxImagePortDefinition {
    pub c_mime_type: String,
    pub n_frame_width: u32,
    pub n_frame_height: u32,
    pub n_stride: i32,
    pub n_slice_height: u32,
    pub b_flag_error_concealment: bool,
    pub e_compression_format: u32,
    pub e_color_format: u32,
}

/// Other port format metadata (`OMX_OTHER_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxOtherPortDefinition {
    pub e_format: u32,
}

/// Domain-specific format inside `OMX_PARAM_PORTDEFINITIONTYPE`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OmxPortFormat {
    Audio(OmxAudioPortDefinition),
    Video(OmxVideoPortDefinition),
    Image(OmxImagePortDefinition),
    Other(OmxOtherPortDefinition),
}

impl Default for OmxPortFormat {
    fn default() -> Self {
        Self::Video(OmxVideoPortDefinition::default())
    }
}

/// Port definition structure (`OMX_PARAM_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxParamPortDefinition {
    pub n_version: OmxVersion,
    pub n_port_index: u32,
    pub e_dir: OmxDirection,
    pub n_buffer_count_actual: u32,
    pub n_buffer_count_min: u32,
    pub n_buffer_size: u32,
    pub b_enabled: bool,
    pub b_populated: bool,
    pub e_domain: OmxPortDomain,
    pub format: OmxPortFormat,
    pub b_buffers_contiguous: bool,
    pub n_buffer_alignment: u32,
}

/// Tagged union mirroring `OmxFormatParam` from `omxil_utils.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OmxFormatParam {
    Common { n_port_index: u32, n_u32: u32 },
    Pcm { n_port_index: u32, n_channels: u32, n_sampling_rate: u32, n_bit_per_sample: u32 },
    Mp3 { n_port_index: u32, n_channels: u32, n_bit_rate: u32, n_sample_rate: u32 },
    Aac { n_port_index: u32, n_channels: u32, n_sample_rate: u32, n_bit_rate: u32, e_aac_profile: u32 },
    Vorbis { n_port_index: u32, n_channels: u32, n_sample_rate: u32, n_bit_rate: u32 },
    Wma { n_port_index: u32, n_channels: u16, n_bit_rate: u32, n_sampling_rate: u32 },
    Ra { n_port_index: u32, n_channels: u32, n_sampling_rate: u32, n_bits_per_frame: u32 },
    Adpcm { n_port_index: u32, n_channels: u32, n_sample_rate: u32, n_bits_per_sample: u32 },
    G723 { n_port_index: u32, n_channels: u32, b_dtx: bool },
    G726 { n_port_index: u32, n_channels: u32, e_g726_mode: u32 },
    G729 { n_port_index: u32, n_channels: u32, b_dtx: bool },
    Amr { n_port_index: u32, n_channels: u32, n_bit_rate: u32, e_amr_band_mode: u32 },
    H263 { n_port_index: u32, e_profile: u32, e_level: u32 },
    Mpeg2 { n_port_index: u32, e_profile: u32, e_level: u32 },
    Mpeg4 { n_port_index: u32, e_profile: u32, e_level: u32 },
    Wmv { n_port_index: u32, e_format: u32 },
    Rv { n_port_index: u32, e_format: u32 },
    Avc { n_port_index: u32, e_profile: u32, e_level: u32 },
}

impl Default for OmxFormatParam {
    fn default() -> Self {
        Self::Common {
            n_port_index: 0,
            n_u32: 0,
        }
    }
}

/// Elementary stream format descriptor referenced by `OmxPort::p_fmt` (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub video_width: u32,
    pub video_height: u32,
    pub video_sar: VlcRational,
    pub video_frame_rate: VlcRational,
    pub audio_channels: u8,
    pub audio_rate: u32,
    pub audio_bitspersample: u32,
    pub audio_blockalign: u32,
    pub extra: Vec<u8>,
}

/// OpenMAX IL port descriptor (`OmxPort`).
#[derive(Debug)]
pub struct OmxPort {
    pub b_valid: bool,
    pub i_port_index: u32,
    pub omx_handle: Option<OmxHandle>,
    pub definition: OmxParamPortDefinition,
    pub p_fmt: Option<EsFormat>,

    pub i_frame_size: u32,
    pub i_frame_stride: u32,
    pub i_frame_stride_chroma_div: u32,

    pub i_buffers: u32,
    pub pp_buffers: Vec<OmxBufferHeader>,

    pub fifo: OmxFifo,

    pub format_param: OmxFormatParam,

    pub b_reconfigure: bool,
    pub b_update_def: bool,
    pub b_direct: bool,
    pub b_flushed: bool,
}

impl Default for OmxPort {
    fn default() -> Self {
        Self::new(0)
    }
}

impl OmxPort {
    /// Creates an initialized `OmxPort` for the given OMX port index.
    pub fn new(port_index: u32) -> Self {
        Self {
            b_valid: false,
            i_port_index: port_index,
            omx_handle: None,
            definition: OmxParamPortDefinition {
                n_port_index: port_index,
                ..OmxParamPortDefinition::default()
            },
            p_fmt: None,
            i_frame_size: 0,
            i_frame_stride: 0,
            i_frame_stride_chroma_div: 0,
            i_buffers: 0,
            pp_buffers: Vec::new(),
            fifo: OmxFifo::default(),
            format_param: OmxFormatParam::default(),
            b_reconfigure: false,
            b_update_def: false,
            b_direct: false,
            b_flushed: false,
        }
    }

    /// Allocates `count` buffer headers of `buffer_size` bytes on this port.
    pub fn allocate_buffers(&mut self, count: usize, buffer_size: usize) {
        self.pp_buffers.clear();
        self.pp_buffers.reserve(count);
        for idx in 0..count {
            let mut hdr = OmxBufferHeader::new(buffer_size);
            hdr.platform_private_index = Some(idx);
            match self.definition.e_dir {
                OmxDirection::Input => hdr.n_input_port_index = self.i_port_index,
                OmxDirection::Output => hdr.n_output_port_index = self.i_port_index,
            }
            self.pp_buffers.push(hdr);
        }
        self.i_buffers = self.pp_buffers.len() as u32;
        self.definition.n_buffer_count_actual = self.i_buffers;
        self.definition.n_buffer_size = buffer_size as u32;
        self.definition.b_populated = count > 0;
    }

    /// Frees all allocated buffer headers and drains the port FIFO.
    pub fn free_buffers(&mut self) {
        self.fifo.clear();
        self.pp_buffers.clear();
        self.i_buffers = 0;
        self.definition.b_populated = false;
    }

    /// Returns `true` if the port is valid, enabled, and populated with at least one buffer.
    pub fn is_ready(&self) -> bool {
        self.b_valid && self.definition.b_enabled && self.definition.b_populated && self.i_buffers > 0
    }
}

/// Queued OpenMAX IL callback event (`OmxEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OmxEvent {
    pub event: OmxEventType,
    pub data_1: u32,
    pub data_2: u32,
    pub event_data: Option<Vec<u8>>,
}

/// Thread-safe event queue (`OmxEventQueue`).
#[derive(Debug, Default)]
pub struct OmxEventQueue {
    events: Mutex<VecDeque<OmxEvent>>,
    cond: Condvar,
}

impl OmxEventQueue {
    /// Initializes an empty `OmxEventQueue` (`InitOmxEventQueue`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Posts an event onto the queue and wakes waiters (`PostOmxEvent`).
    pub fn post(&self, event: OmxEventType, data_1: u32, data_2: u32, event_data: Option<Vec<u8>>) {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.push_back(OmxEvent {
            event,
            data_1,
            data_2,
            event_data,
        });
        self.cond.notify_all();
    }

    /// Pops the oldest event without blocking.
    pub fn try_pop(&self) -> Option<OmxEvent> {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).pop_front()
    }

    /// Waits up to `timeout` for any event (`WaitForOmxEvent`).
    pub fn wait_timeout(&self, timeout: Duration) -> Option<OmxEvent> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        while guard.is_empty() {
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            let (next_guard, wait_res) = self
                .cond
                .wait_timeout(guard, deadline.saturating_duration_since(now))
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() && guard.is_empty() {
                return None;
            }
        }
        guard.pop_front()
    }

    /// Waits up to `timeout` for an event matching `specific_event` (`WaitForSpecificOmxEvent`).
    pub fn wait_for_specific_timeout(
        &self,
        specific_event: OmxEventType,
        timeout: Duration,
    ) -> Option<OmxEvent> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(idx) = guard.iter().position(|e| e.event == specific_event) {
                return guard.remove(idx);
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            let (next_guard, wait_res) = self
                .cond
                .wait_timeout(guard, deadline.saturating_duration_since(now))
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() {
                return guard
                    .iter()
                    .position(|e| e.event == specific_event)
                    .and_then(|idx| guard.remove(idx));
            }
        }
    }

    /// Returns the number of pending events.
    pub fn len(&self) -> usize {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Returns `true` if no events are pending.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Discards all pending events (`DeinitOmxEventQueue`).
    pub fn clear(&self) {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

/// Fractional timestamp accumulator mirroring VLC `date_t` (`end_date` in `decoder_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcDate {
    pub date: VlcTick,
    pub i_divider_num: u32,
    pub i_divider_den: u32,
    pub i_remainder: u32,
}

impl VlcDate {
    /// Initializes a `VlcDate` with numerator/denominator sample rate (`date_Init`).
    pub fn init(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_divider_num: divider_num,
            i_divider_den: divider_den,
            i_remainder: 0,
        }
    }

    /// Sets the current timestamp and resets the fractional remainder (`date_Set`).
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.i_remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the date by `nb_samples` samples and returns the updated timestamp (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.i_divider_num == 0 || self.date == VLC_TICK_INVALID {
            return self.date;
        }
        let dividend = (nb_samples as u128)
            .saturating_mul(CLOCK_FREQ as u128)
            .saturating_mul(self.i_divider_den as u128);
        let div_num = self.i_divider_num as u128;
        let quot = dividend / div_num;
        let rem = (dividend % div_num) as u32;

        self.date = self.date.saturating_add(quot as i64);
        let sum_rem = (self.i_remainder as u64) + (rem as u64);
        if sum_rem >= self.i_divider_num as u64 {
            self.date = self.date.saturating_add(1);
            self.i_remainder = (sum_rem - self.i_divider_num as u64) as u32;
        } else {
            self.i_remainder = sum_rem as u32;
        }
        self.date
    }

    /// Updates the rate while rescaling the fractional remainder (`date_Change`).
    pub fn change(&mut self, new_num: u32, new_den: u32) {
        if self.i_divider_num != 0 {
            let scaled = (self.i_remainder as u64).saturating_mul(new_num as u64)
                / (self.i_divider_num as u64);
            self.i_remainder = scaled as u32;
        } else {
            self.i_remainder = 0;
        }
        self.i_divider_num = new_num;
        self.i_divider_den = new_den;
    }
}

/// OpenMAX IL decoder/encoder descriptor (`decoder_sys_t` from `modules/codec/omxil/omxil.h`).
#[derive(Debug)]
pub struct DecoderSys {
    pub omx_handle: Option<OmxHandle>,

    pub b_enc: bool,

    pub psz_component: String,
    pub ppsz_components: Vec<String>,
    pub components: usize,
    pub i_quirks: u32,

    pub event_queue: OmxEventQueue,

    pub p_ports: Vec<OmxPort>,
    pub ports: usize,
    /// Input port descriptor (mirrors C `OmxPort in`).
    pub in_port: OmxPort,
    /// Output port descriptor (mirrors C `OmxPort out`).
    pub out_port: OmxPort,

    pub b_error: bool,

    pub b_aspect_ratio_handled: bool,

    pub end_date: VlcDate,

    /// Length of the NAL size field for H.264 (`i_nal_size_length`).
    pub i_nal_size_length: u8,
    pub b_use_pts: bool,
}

impl Default for DecoderSys {
    fn default() -> Self {
        Self::new(false)
    }
}

impl DecoderSys {
    /// Creates a new `DecoderSys` instance initialized for decoding (`b_enc = false`) or encoding (`b_enc = true`).
    pub fn new(b_enc: bool) -> Self {
        Self {
            omx_handle: None,
            b_enc,
            psz_component: String::new(),
            ppsz_components: Vec::new(),
            components: 0,
            i_quirks: OMXCODEC_NO_QUIRKS,
            event_queue: OmxEventQueue::new(),
            p_ports: Vec::new(),
            ports: 0,
            in_port: OmxPort::new(0),
            out_port: OmxPort::new(1),
            b_error: false,
            b_aspect_ratio_handled: false,
            end_date: VlcDate::default(),
            i_nal_size_length: 0,
            b_use_pts: true,
        }
    }

    /// Sets the active OMX component name, enforcing the `OMX_MAX_STRINGNAME_SIZE` (128-byte incl. NUL) limit.
    pub fn set_component_name(&mut self, name: &str) -> VlcResult<()> {
        if name.len() >= OMX_MAX_STRINGNAME_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "OMX component name exceeds {} bytes",
                OMX_MAX_STRINGNAME_SIZE - 1
            )));
        }
        self.psz_component.clear();
        self.psz_component.push_str(name);
        Ok(())
    }

    /// Appends a candidate OMX component name to `ppsz_components` up to `MAX_COMPONENTS_LIST_SIZE`.
    pub fn add_component_candidate(&mut self, name: &str) -> VlcResult<()> {
        if name.len() >= OMX_MAX_STRINGNAME_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "OMX component name exceeds {} bytes",
                OMX_MAX_STRINGNAME_SIZE - 1
            )));
        }
        if self.ppsz_components.len() >= MAX_COMPONENTS_LIST_SIZE {
            return Err(VlcError::NoMem);
        }
        self.ppsz_components.push(name.to_owned());
        self.components = self.ppsz_components.len();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_buf_state_and_split_ticks() {
        assert_eq!(BUF_STATE_NOT_OWNED, 0);
        assert_eq!(BUF_STATE_OWNED, 1);
        assert_eq!(BufState::from_u32(BUF_STATE_NOT_OWNED), Some(BufState::NotOwned));
        assert_eq!(BufState::from_u32(BUF_STATE_OWNED), Some(BufState::Owned));
        assert_eq!(BufState::from_u32(2), None);

        let ticks: i64 = 0x1234_5678_9ABC_DEF0_u64 as i64;
        let split = to_omx_ticks_split(ticks);
        assert_eq!(split.n_low_part, 0x9ABC_DEF0);
        assert_eq!(split.n_high_part, 0x1234_5678);
        assert_eq!(from_omx_ticks_split(split), ticks);
    }

    #[test]
    fn test_omx_fifo_put_peek_get_and_timeout() {
        let fifo = OmxFifo::new(4);
        assert_eq!(fifo.offset(), 4);
        assert!(fifo.is_empty());
        assert!(!fifo.peek_present());
        assert_eq!(fifo.get_timeout(Duration::from_millis(1)), None);

        let mut hdr = OmxBufferHeader::new(16);
        hdr.n_filled_len = 4;
        hdr.data[..4].copy_from_slice(&[1, 2, 3, 4]);
        hdr.n_flags = OMX_BUFFERFLAG_SYNCFRAME;
        fifo.put(hdr);

        assert!(fifo.peek_present());
        assert_eq!(fifo.len(), 1);
        let popped = fifo.get_timeout(Duration::from_millis(1)).expect("buffer expected");
        assert_eq!(popped.payload(), &[1, 2, 3, 4]);
        assert_eq!(popped.n_flags, OMX_BUFFERFLAG_SYNCFRAME);
        assert!(fifo.is_empty());
    }

    #[test]
    fn test_omx_event_queue_specific_selection() {
        let q = OmxEventQueue::new();
        q.post(OmxEventType::BufferFlag, 1, OMX_BUFFERFLAG_EOS, None);
        q.post(OmxEventType::CmdComplete, OmxCommand::StateSet as u32, OmxState::Idle as u32, None);

        let cmd = q
            .wait_for_specific_timeout(OmxEventType::CmdComplete, Duration::from_millis(1))
            .expect("cmd complete expected");
        assert_eq!(cmd.data_1, OmxCommand::StateSet as u32);
        assert_eq!(cmd.data_2, OmxState::Idle as u32);

        // Remaining event is preserved in order.
        let rem = q.try_pop().expect("remaining buffer flag event");
        assert_eq!(rem.event, OmxEventType::BufferFlag);
        assert!(q.is_empty());
    }

    #[test]
    fn test_vlc_date_fractional_increment_and_decoder_sys() {
        // 48 kHz audio: 1024 samples per frame => 1024 * 1_000_000 / 48_000 = 21_333 + 1/3 us.
        let mut date = VlcDate::init(48_000, 1);
        date.set(VLC_TICK_0);
        let t1 = date.increment(1024);
        let t2 = date.increment(1024);
        let t3 = date.increment(1024);
        assert_eq!(t1 - VLC_TICK_0, 21_333);
        assert_eq!(t2 - t1, 21_333);
        assert_eq!(t3 - t2, 21_334); // accumulated 3 * (1/3) = +1 tick

        let mut sys = DecoderSys::new(false);
        sys.set_component_name("OMX.qcom.video.decoder.avc").unwrap();
        sys.add_component_candidate("OMX.qcom.video.decoder.avc").unwrap();
        assert_eq!(sys.components, 1);
        assert!(sys.set_component_name(&"x".repeat(OMX_MAX_STRINGNAME_SIZE)).is_err());

        sys.out_port.b_valid = true;
        sys.out_port.definition.b_enabled = true;
        sys.out_port.allocate_buffers(2, 4096);
        assert!(sys.out_port.is_ready());
        sys.out_port.free_buffers();
        assert!(!sys.out_port.is_ready());
    }
}
