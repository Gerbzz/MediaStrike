//! Pure-Rust port of `videolan/vlc` `modules/access/dtv/bdagraph.hpp`.
//!
//! DirectShow Broadcast Driver Architecture (BDA) graph builder declarations,
//! TBS PLP tuner extension types, COM initialization RAII guard, thread-safe
//! `BDAOutput` sample queue, and `BDAGraph` / `ISampleGrabberCB` state and
//! tuning interfaces.
//!
//! Upstream provenance:
//! - File: `modules/access/dtv/bdagraph.hpp`
//! - Copyright (C) 2007 the VideoLAN team (Author: Ken Self)
//! - License: GPL-2.0-or-later (compatible with VLC module/core licensing)

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Windows-compatible 128-bit GUID/CLSID representation (`GUID` / `CLSID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// Constructs a new [`Guid`] from raw Windows GUID fields.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Returns `true` if this GUID is all zeroes (`CLSID_NULL`).
    pub const fn is_null(&self) -> bool {
        self.data1 == 0
            && self.data2 == 0
            && self.data3 == 0
            && matches!(self.data4, [0, 0, 0, 0, 0, 0, 0, 0])
    }

    /// Serializes the GUID into its 16-byte little-endian Windows wire layout.
    pub const fn to_le_bytes(&self) -> [u8; 16] {
        let d1 = self.data1.to_le_bytes();
        let d2 = self.data2.to_le_bytes();
        let d3 = self.data3.to_le_bytes();
        [
            d1[0], d1[1], d1[2], d1[3], d2[0], d2[1], d3[0], d3[1], self.data4[0], self.data4[1],
            self.data4[2], self.data4[3], self.data4[4], self.data4[5], self.data4[6],
            self.data4[7],
        ]
    }
}

/// Null GUID (`CLSID_NULL`).
pub const CLSID_NULL: Guid = Guid::new(0, 0, 0, [0; 8]);

/// TBS BDA tuner extension property set GUID (`KSPROPSETID_BdaTunerExtensionProperties`).
pub const KSPROPSETID_BDA_TUNER_EXTENSION_PROPERTIES: Guid = Guid::new(
    0xfaa8_f3e5,
    0x31d4,
    0x4e41,
    [0x88, 0xef, 0xd9, 0xeb, 0x71, 0x6f, 0x6e, 0xc9],
);

/// TBS BDA PLP info property ID (`KSPROPERTY_BDA_PLPINFO`).
pub const KSPROPERTY_BDA_PLPINFO: u32 = 22;

/// Standard DirectShow BDA network provider CLSIDs used by `BDAGraph::GetSystem`.
pub const CLSID_DVBT_NETWORK_PROVIDER: Guid = Guid::new(
    0x216c_62df,
    0x6d7f,
    0x4e9a,
    [0x85, 0x71, 0x05, 0xf1, 0x4e, 0xdb, 0x76, 0x6a],
);
pub const CLSID_DVBC_NETWORK_PROVIDER: Guid = Guid::new(
    0xdc0c_0fe7,
    0x0485,
    0x4266,
    [0xb9, 0x3f, 0x68, 0xfb, 0xf8, 0x0e, 0xd8, 0x34],
);
pub const CLSID_DVBS_NETWORK_PROVIDER: Guid = Guid::new(
    0xfa4b_375a,
    0x45b4,
    0x4d45,
    [0x84, 0x40, 0x26, 0x39, 0x57, 0xb1, 0x16, 0x23],
);
pub const CLSID_ATSC_NETWORK_PROVIDER: Guid = Guid::new(
    0x0dad_19f3,
    0x7d8a,
    0x4094,
    [0x83, 0x20, 0x9c, 0x42, 0xe8, 0x05, 0x7e, 0xf0],
);
pub const CLSID_DIGITAL_CABLE_NETWORK_TYPE: Guid = Guid::new(
    0x1438_27ab,
    0xf77b,
    0x498d,
    [0x81, 0xca, 0x5a, 0x00, 0x7a, 0xec, 0x28, 0xbf],
);

/// DTV delivery system bitmask flags matching `dtv.h` (`DTV_DELIVERY_*`).
pub const DTV_DELIVERY_DVB_C: u32 = 1 << 0;
pub const DTV_DELIVERY_DVB_S: u32 = 1 << 1;
pub const DTV_DELIVERY_DVB_S2: u32 = 1 << 2;
pub const DTV_DELIVERY_DVB_T: u32 = 1 << 3;
pub const DTV_DELIVERY_DVB_T2: u32 = 1 << 4;
pub const DTV_DELIVERY_ATSC: u32 = 1 << 5;
pub const DTV_DELIVERY_CQAM: u32 = 1 << 6;

/// COM apartment initialization flags (`COINIT_*`).
pub const COINIT_MULTITHREADED: u32 = 0x0;
pub const COINIT_APARTMENTTHREADED: u32 = 0x2;
pub const COINIT_DISABLE_OLE1DDE: u32 = 0x4;
pub const COINIT_SPEED_OVER_MEMORY: u32 = 0x8;

/// Maximum number of Physical Layer Pipe IDs stored in [`TbsPlpInfo`].
pub const TBS_PLP_MAX_IDS: usize = 256;

/// Wire size in bytes of `TBS_PLP_INFO` (4 header bytes + 256-byte ID list).
pub const TBS_PLP_INFO_SIZE: usize = 4 + TBS_PLP_MAX_IDS;

/// Physical Layer Pipe (PLP) info structure for TBS DVB-T2 tuners (`TBS_PLP_INFO`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TbsPlpInfo {
    /// Relative PLP ID to select (`plpId`).
    pub plp_id: u8,
    /// Number of valid PLP IDs in `plp_id_list` (`plpCount`).
    pub plp_count: u8,
    /// Reserved byte 1 (`plpResered1` in upstream header).
    pub plp_reserved1: u8,
    /// Reserved byte 2 (`plpResered2` in upstream header; memory size set to 4).
    pub plp_reserved2: u8,
    /// List of available relative PLP IDs (`plpIdList`).
    pub plp_id_list: [u8; TBS_PLP_MAX_IDS],
}

impl Default for TbsPlpInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl TbsPlpInfo {
    /// Creates a zero-initialized `TbsPlpInfo`.
    pub const fn new() -> Self {
        Self {
            plp_id: 0,
            plp_count: 0,
            plp_reserved1: 0,
            plp_reserved2: 0,
            plp_id_list: [0u8; TBS_PLP_MAX_IDS],
        }
    }

    /// Returns the slice of valid PLP IDs up to `plp_count`.
    pub fn active_plp_ids(&self) -> &[u8] {
        let count = (self.plp_count as usize).min(TBS_PLP_MAX_IDS);
        &self.plp_id_list[..count]
    }

    /// Encodes the struct into its 260-byte packed layout.
    pub fn to_bytes(&self) -> [u8; TBS_PLP_INFO_SIZE] {
        let mut out = [0u8; TBS_PLP_INFO_SIZE];
        out[0] = self.plp_id;
        out[1] = self.plp_count;
        out[2] = self.plp_reserved1;
        out[3] = self.plp_reserved2;
        out[4..].copy_from_slice(&self.plp_id_list);
        out
    }

    /// Decodes a `TbsPlpInfo` from a 260-byte buffer.
    pub fn from_bytes(bytes: &[u8]) -> VlcResult<Self> {
        if bytes.len() < TBS_PLP_INFO_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "TbsPlpInfo requires {TBS_PLP_INFO_SIZE} bytes, got {}",
                bytes.len()
            )));
        }
        let mut info = Self::new();
        info.plp_id = bytes[0];
        info.plp_count = bytes[1];
        info.plp_reserved1 = bytes[2];
        info.plp_reserved2 = bytes[3];
        info.plp_id_list
            .copy_from_slice(&bytes[4..TBS_PLP_INFO_SIZE]);
        Ok(info)
    }
}

/// RAII guard for COM apartment initialization (`struct ComContext`).
#[derive(Debug)]
pub struct ComContext {
    mode: u32,
    initialized: bool,
}

impl ComContext {
    /// Initializes a COM context with the given `COINIT_*` mode flags.
    pub fn new(mode: u32) -> VlcResult<Self> {
        let invalid_flags =
            !(COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE | COINIT_SPEED_OVER_MEMORY);
        if (mode & invalid_flags) != 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid COM initialization mode flags: 0x{mode:x}"
            )));
        }
        Ok(Self {
            mode,
            initialized: true,
        })
    }

    /// Returns the `COINIT_*` mode flags used to initialize this context.
    pub const fn mode(&self) -> u32 {
        self.mode
    }

    /// Returns whether this guard currently holds an active initialization.
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }
}

impl Drop for ComContext {
    fn drop(&mut self) {
        self.initialized = false;
    }
}

/// Default timeout in milliseconds when a negative timeout is passed to [`BdaOutput::pop`].
pub const BDA_OUTPUT_DEFAULT_TIMEOUT_MS: u64 = 250;

/// Thread-safe FIFO buffer queue between the DirectShow SampleGrabber callback
/// and VLC's `dvb_read` consumer (`class BDAOutput`).
#[derive(Debug)]
pub struct BdaOutput {
    queue: Mutex<VecDeque<VlcFrame>>,
    wait: Condvar,
}

impl Default for BdaOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl BdaOutput {
    /// Creates an empty [`BdaOutput`] queue.
    pub fn new() -> Self {
        Self {
            queue: Mutex::new(VecDeque::new()),
            wait: Condvar::new(),
        }
    }

    /// Appends a sample frame to the tail of the queue and wakes one waiting reader.
    pub fn push(&self, frame: VlcFrame) {
        if frame.data.is_empty() {
            return;
        }
        let mut guard = match self.queue.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.push_back(frame);
        self.wait.notify_one();
    }

    /// Pops up to `buf.len()` bytes from the queued frames, waiting up to `timeout_ms`.
    ///
    /// Matches upstream `BDAOutput::Pop`: if `timeout_ms < 0`, defaults to 250 ms.
    /// Returns `Err(VlcError::Timeout)` if no data arrives before the deadline.
    pub fn pop(&self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<usize> {
        let effective_ms = if timeout_ms < 0 {
            BDA_OUTPUT_DEFAULT_TIMEOUT_MS
        } else {
            timeout_ms as u64
        };
        let deadline = Instant::now() + Duration::from_millis(effective_ms);

        let mut guard = match self.queue.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        while guard.is_empty() {
            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let remaining = deadline.saturating_duration_since(now);
            let (next_guard, wait_res) = match self.wait.wait_timeout(guard, remaining) {
                Ok(pair) => pair,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard = next_guard;
            if guard.is_empty() && wait_res.timed_out() {
                return Err(VlcError::Timeout);
            }
        }

        let mut copied = 0usize;
        while copied < buf.len() {
            let Some(front) = guard.front_mut() else {
                break;
            };
            let take = (buf.len() - copied).min(front.data.len());
            buf[copied..copied + take].copy_from_slice(&front.data[..take]);
            copied += take;
            if take == front.data.len() {
                guard.pop_front();
            } else {
                front.data.drain(..take);
            }
        }

        Ok(copied)
    }

    /// Drops all queued frames (`BDAOutput::Empty`).
    pub fn empty(&self) {
        let mut guard = match self.queue.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.clear();
    }

    /// Returns the number of queued frames currently buffered.
    pub fn len(&self) -> usize {
        let guard = match self.queue.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.len()
    }

    /// Returns `true` if no frames are currently buffered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Spectral inversion mode (`SetInversion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SpectralInversion {
    Normal = 0,
    Inverted = 1,
    #[default]
    Automatic = -1,
}

impl SpectralInversion {
    /// Converts VLC's integer inversion code (`0`, `1`, `-1`) to [`SpectralInversion`].
    pub fn from_vlc_int(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Normal),
            1 => Ok(Self::Inverted),
            -1 => Ok(Self::Automatic),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid spectral inversion value: {value}"
            ))),
        }
    }
}

/// Lifecycle state of the BDA filter graph.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BdaGraphState {
    #[default]
    Idle,
    TunerReady,
    Built,
    Running,
    Destroyed,
}

/// DirectShow filter pin direction.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PinDirection {
    Input,
    Output,
}

/// Pure-Rust representation of a DirectShow `IPin`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BdaPin {
    pub name: String,
    pub direction: PinDirection,
    pub connected_to: Option<String>,
}

/// Pure-Rust representation of a DirectShow `IBaseFilter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BdaFilterNode {
    pub name: String,
    pub clsid: Guid,
    pub pins: Vec<BdaPin>,
}

impl BdaFilterNode {
    /// Creates a named filter node with the specified CLSID and pins.
    pub fn new(name: impl Into<String>, clsid: Guid, pins: Vec<BdaPin>) -> Self {
        Self {
            name: name.into(),
            clsid,
            pins,
        }
    }

    /// Finds a pin on this filter by exact name (`BDAGraph::FindPinOnFilter`).
    pub fn find_pin(&self, pin_name: &str) -> Option<&BdaPin> {
        self.pins.iter().find(|p| p.name == pin_name)
    }
}

/// Active tuning configuration captured by `SetCQAM` / `SetATSC` / `SetDVB*`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum BdaTuneRequest {
    Cqam {
        physical_channel: i32,
    },
    Atsc {
        physical_channel: i32,
    },
    Dvbt {
        frequency_khz: i32,
        fec_hp: u32,
        fec_lp: u32,
        bandwidth: i32,
        transmission: i32,
        guard: u32,
        hierarchy: i32,
    },
    Dvbt2 {
        frequency_khz: i32,
        fec: u32,
        bandwidth: i32,
        transmission: i32,
        guard: u32,
        plp: i32,
    },
    Dvbc {
        frequency_khz: i32,
        modulation: String,
        symbol_rate: i32,
    },
    Dvbs {
        frequency_khz: i32,
        symbol_rate: i32,
        fec: u32,
        inversion: SpectralInversion,
        polarization: char,
        low_osc_khz: i32,
        high_osc_khz: i32,
        switch_khz: i32,
    },
}

/// DirectShow `ISampleGrabberCB` callback trait.
pub trait SampleGrabberCb {
    fn add_ref(&mut self) -> u32;
    fn release(&mut self) -> u32;
    fn sample_cb(&self, time_sec: f64, sample: &[u8]) -> VlcResult<()>;
    fn buffer_cb(&self, time_sec: f64, buffer: &[u8]) -> VlcResult<()>;
}

/// Pure-Rust DirectShow BDA filter graph builder and sample grabber (`class BDAGraph`).
#[derive(Debug)]
pub struct BdaGraph {
    ul_cbrc: u32,
    clsid_network_type: Guid,
    l_tuner_used: i32,
    systems: u32,
    d_graph_register: u32,
    state: BdaGraphState,
    inversion: SpectralInversion,
    signal_strength: f32,
    signal_noise_ratio: f32,
    output: BdaOutput,
    tune_request: Option<BdaTuneRequest>,
    network_provider: Option<BdaFilterNode>,
    tuner_device: Option<BdaFilterNode>,
    capture_device: Option<BdaFilterNode>,
    sample_grabber: Option<BdaFilterNode>,
    mpeg_demux: Option<BdaFilterNode>,
    transport_info: Option<BdaFilterNode>,
}

impl Default for BdaGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl BdaGraph {
    /// Network provider enumeration order used by [`Self::get_next_network_type`].
    const NETWORK_TYPES: [Guid; 5] = [
        CLSID_DVBT_NETWORK_PROVIDER,
        CLSID_DVBC_NETWORK_PROVIDER,
        CLSID_DVBS_NETWORK_PROVIDER,
        CLSID_ATSC_NETWORK_PROVIDER,
        CLSID_DIGITAL_CABLE_NETWORK_TYPE,
    ];

    /// Constructs a new idle [`BdaGraph`].
    pub fn new() -> Self {
        Self {
            ul_cbrc: 0,
            clsid_network_type: CLSID_NULL,
            l_tuner_used: -1,
            systems: 0,
            d_graph_register: 0,
            state: BdaGraphState::Idle,
            inversion: SpectralInversion::Automatic,
            signal_strength: 0.0,
            signal_noise_ratio: 0.0,
            output: BdaOutput::new(),
            tune_request: None,
            network_provider: None,
            tuner_device: None,
            capture_device: None,
            sample_grabber: None,
            mpeg_demux: None,
            transport_info: None,
        }
    }

    /// Maps a BDA network provider CLSID to a `DTV_DELIVERY_*` bitmask (`BDAGraph::GetSystem`).
    pub fn get_system(clsid: &Guid) -> u32 {
        if *clsid == CLSID_DVBT_NETWORK_PROVIDER {
            DTV_DELIVERY_DVB_T
        } else if *clsid == CLSID_DVBC_NETWORK_PROVIDER {
            DTV_DELIVERY_DVB_C
        } else if *clsid == CLSID_DVBS_NETWORK_PROVIDER {
            DTV_DELIVERY_DVB_S
        } else if *clsid == CLSID_ATSC_NETWORK_PROVIDER {
            DTV_DELIVERY_ATSC
        } else if *clsid == CLSID_DIGITAL_CABLE_NETWORK_TYPE {
            DTV_DELIVERY_CQAM
        } else {
            0
        }
    }

    /// Iterates network provider CLSIDs (`BDAGraph::GetNextNetworkType`).
    pub fn get_next_network_type(&self, current: &Guid) -> Option<Guid> {
        if current.is_null() {
            return Some(Self::NETWORK_TYPES[0]);
        }
        let pos = Self::NETWORK_TYPES.iter().position(|g| g == current)?;
        Self::NETWORK_TYPES.get(pos + 1).copied()
    }

    /// Returns the active network type CLSID (`clsid_network_type`).
    pub const fn network_type(&self) -> Guid {
        self.clsid_network_type
    }

    /// Returns the active tuner device index (`l_tuner_used`), or `-1` if unset.
    pub const fn tuner_used(&self) -> i32 {
        self.l_tuner_used
    }

    /// Returns the discovered delivery systems bitmask (`systems`).
    pub const fn systems(&self) -> u32 {
        self.systems
    }

    /// Returns the current lifecycle state of the filter graph.
    pub const fn state(&self) -> BdaGraphState {
        self.state
    }

    /// Returns the last configured tune request, if any.
    pub fn tune_request(&self) -> Option<&BdaTuneRequest> {
        self.tune_request.as_ref()
    }

    /// Returns a reference to the underlying [`BdaOutput`] sample buffer.
    pub const fn output(&self) -> &BdaOutput {
        &self.output
    }

    /// Sets spectral inversion (`BDAGraph::SetInversion`).
    pub fn set_inversion(&mut self, inversion: i32) -> VlcResult<()> {
        self.inversion = SpectralInversion::from_vlc_int(inversion)?;
        Ok(())
    }

    /// Returns the current spectral inversion mode.
    pub const fn inversion(&self) -> SpectralInversion {
        self.inversion
    }

    /// Returns the current signal strength (`BDAGraph::GetSignalStrength`).
    pub const fn get_signal_strength(&self) -> f32 {
        self.signal_strength
    }

    /// Returns the current signal-to-noise ratio (`BDAGraph::GetSignalNoiseRatio`).
    pub const fn get_signal_noise_ratio(&self) -> f32 {
        self.signal_noise_ratio
    }

    /// Updates cached signal quality readings.
    pub fn set_signal_metrics(&mut self, strength: f32, snr: f32) {
        self.signal_strength = strength;
        self.signal_noise_ratio = snr;
    }

    /// Probes supported BDA delivery systems (`BDAGraph::EnumSystems`).
    pub fn enum_systems(&mut self) -> u32 {
        let mut cursor = CLSID_NULL;
        while let Some(next) = self.get_next_network_type(&cursor) {
            let _ = self.check(&next);
            cursor = next;
        }
        if self.state != BdaGraphState::Idle && self.state != BdaGraphState::Destroyed {
            let _ = self.destroy();
        }
        self.systems
    }

    /// Checks whether `network_type` is a recognized BDA network provider and records its bitmask.
    pub fn check(&mut self, network_type: &Guid) -> VlcResult<()> {
        let sys = Self::get_system(network_type);
        if sys == 0 {
            return Err(VlcError::Unsupported(
                "unsupported BDA network provider GUID".into(),
            ));
        }
        self.systems |= sys;
        Ok(())
    }

    /// Configures the tuner for `network_type` (`BDAGraph::SetUpTuner`).
    pub fn set_up_tuner(&mut self, network_type: &Guid) -> VlcResult<()> {
        self.check(network_type)?;
        if self.clsid_network_type != *network_type {
            self.clsid_network_type = *network_type;
            self.l_tuner_used = 0;
        }
        self.state = BdaGraphState::TunerReady;
        Ok(())
    }

    /// Builds the logical DirectShow filter chain (`BDAGraph::Build`).
    pub fn build(&mut self) -> VlcResult<()> {
        if self.clsid_network_type.is_null() {
            return Err(VlcError::InvalidArg(
                "network type must be configured before Build".into(),
            ));
        }

        self.network_provider = Some(BdaFilterNode::new(
            "BDA Network Provider",
            self.clsid_network_type,
            vec![BdaPin {
                name: "Antenna Out".into(),
                direction: PinDirection::Output,
                connected_to: Some("BDA Tuner".into()),
            }],
        ));
        self.tuner_device = Some(BdaFilterNode::new(
            "BDA Tuner",
            CLSID_NULL,
            vec![
                BdaPin {
                    name: "Input0".into(),
                    direction: PinDirection::Input,
                    connected_to: Some("BDA Network Provider".into()),
                },
                BdaPin {
                    name: "MPEG2 Transport".into(),
                    direction: PinDirection::Output,
                    connected_to: Some("BDA Capture".into()),
                },
            ],
        ));
        self.capture_device = Some(BdaFilterNode::new(
            "BDA Capture",
            CLSID_NULL,
            vec![
                BdaPin {
                    name: "MPEG2 Transport".into(),
                    direction: PinDirection::Input,
                    connected_to: Some("BDA Tuner".into()),
                },
                BdaPin {
                    name: "MPEG2 Transport Out".into(),
                    direction: PinDirection::Output,
                    connected_to: Some("Sample Grabber".into()),
                },
            ],
        ));
        self.sample_grabber = Some(BdaFilterNode::new(
            "Sample Grabber",
            CLSID_NULL,
            vec![
                BdaPin {
                    name: "In".into(),
                    direction: PinDirection::Input,
                    connected_to: Some("BDA Capture".into()),
                },
                BdaPin {
                    name: "Out".into(),
                    direction: PinDirection::Output,
                    connected_to: Some("MPEG-2 Demultiplexer".into()),
                },
            ],
        ));
        self.mpeg_demux = Some(BdaFilterNode::new(
            "MPEG-2 Demultiplexer",
            CLSID_NULL,
            vec![BdaPin {
                name: "MPEG-2 Stream".into(),
                direction: PinDirection::Input,
                connected_to: Some("Sample Grabber".into()),
            }],
        ));
        self.transport_info = Some(BdaFilterNode::new(
            "BDA Transport Information Filter",
            CLSID_NULL,
            vec![BdaPin {
                name: "IB Input".into(),
                direction: PinDirection::Input,
                connected_to: Some("MPEG-2 Demultiplexer".into()),
            }],
        ));

        self.register()?;
        self.state = BdaGraphState::Built;
        Ok(())
    }

    /// Transitions the graph to running state (`BDAGraph::Start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if self.state != BdaGraphState::Built && self.state != BdaGraphState::Running {
            return Err(VlcError::Generic(
                "cannot start BDA graph before Build succeeds".into(),
            ));
        }
        self.state = BdaGraphState::Running;
        Ok(())
    }

    /// Tears down the filter graph and clears buffered output (`BDAGraph::Destroy`).
    pub fn destroy(&mut self) -> VlcResult<()> {
        self.deregister();
        self.output.empty();
        self.network_provider = None;
        self.tuner_device = None;
        self.capture_device = None;
        self.sample_grabber = None;
        self.mpeg_demux = None;
        self.transport_info = None;
        self.l_tuner_used = -1;
        self.state = BdaGraphState::Destroyed;
        Ok(())
    }

    /// Registers the graph in the Running Object Table (`BDAGraph::Register`).
    pub fn register(&mut self) -> VlcResult<()> {
        if self.d_graph_register == 0 {
            self.d_graph_register = 1;
        }
        Ok(())
    }

    /// Deregisters the graph from the Running Object Table (`BDAGraph::Deregister`).
    pub fn deregister(&mut self) {
        self.d_graph_register = 0;
    }

    /// Returns the Running Object Table cookie (`d_graph_register`).
    pub const fn graph_register_cookie(&self) -> u32 {
        self.d_graph_register
    }

    /// Returns a filter's name (`BDAGraph::GetFilterName`).
    pub fn get_filter_name<'a>(&self, filter: &'a BdaFilterNode) -> &'a str {
        &filter.name
    }

    /// Returns a pin's name (`BDAGraph::GetPinName`).
    pub fn get_pin_name<'a>(&self, pin: &'a BdaPin) -> &'a str {
        &pin.name
    }

    /// Finds a pin by name on the given filter (`BDAGraph::FindPinOnFilter`).
    pub fn find_pin_on_filter<'a>(
        &self,
        filter: &'a BdaFilterNode,
        pin_name: &str,
    ) -> Option<&'a BdaPin> {
        filter.find_pin(pin_name)
    }

    /// Connects two filter nodes by validating matching output/input pins (`BDAGraph::Connect`).
    pub fn connect(
        &self,
        upstream: &mut BdaFilterNode,
        downstream: &mut BdaFilterNode,
    ) -> VlcResult<()> {
        let out_pin = upstream
            .pins
            .iter_mut()
            .find(|p| p.direction == PinDirection::Output)
            .ok_or_else(|| VlcError::NotFound("upstream output pin not found".into()))?;
        let in_pin = downstream
            .pins
            .iter_mut()
            .find(|p| p.direction == PinDirection::Input)
            .ok_or_else(|| VlcError::NotFound("downstream input pin not found".into()))?;

        out_pin.connected_to = Some(downstream.name.clone());
        in_pin.connected_to = Some(upstream.name.clone());
        Ok(())
    }

    /// Submits the pending tune request, builds, and starts the graph (`BDAGraph::SubmitTuneRequest`).
    pub fn submit_tune_request(&mut self) -> VlcResult<()> {
        if self.tune_request.is_none() {
            return Err(VlcError::InvalidArg(
                "no tune request has been configured".into(),
            ));
        }
        if self.state != BdaGraphState::Built && self.state != BdaGraphState::Running {
            self.build()?;
        }
        self.start()
    }

    /// Configures a Clear-QAM tune request (`BDAGraph::SetCQAM`).
    pub fn set_cqam(&mut self, physical_channel: i32) -> VlcResult<()> {
        if physical_channel <= 0 {
            return Err(VlcError::InvalidArg(
                "CQAM physical channel must be positive".into(),
            ));
        }
        self.set_up_tuner(&CLSID_DIGITAL_CABLE_NETWORK_TYPE)?;
        self.tune_request = Some(BdaTuneRequest::Cqam { physical_channel });
        Ok(())
    }

    /// Configures an ATSC tune request (`BDAGraph::SetATSC`).
    pub fn set_atsc(&mut self, physical_channel: i32) -> VlcResult<()> {
        if physical_channel <= 0 {
            return Err(VlcError::InvalidArg(
                "ATSC physical channel must be positive".into(),
            ));
        }
        self.set_up_tuner(&CLSID_ATSC_NETWORK_PROVIDER)?;
        self.tune_request = Some(BdaTuneRequest::Atsc { physical_channel });
        Ok(())
    }

    /// Configures a DVB-T tune request (`BDAGraph::SetDVBT`).
    #[allow(clippy::too_many_arguments)]
    pub fn set_dvbt(
        &mut self,
        frequency_khz: i32,
        fec_hp: u32,
        fec_lp: u32,
        bandwidth: i32,
        transmission: i32,
        guard: u32,
        hierarchy: i32,
    ) -> VlcResult<()> {
        if frequency_khz <= 0 {
            return Err(VlcError::InvalidArg(
                "DVB-T frequency_khz must be positive".into(),
            ));
        }
        self.set_up_tuner(&CLSID_DVBT_NETWORK_PROVIDER)?;
        self.tune_request = Some(BdaTuneRequest::Dvbt {
            frequency_khz,
            fec_hp,
            fec_lp,
            bandwidth,
            transmission,
            guard,
            hierarchy,
        });
        Ok(())
    }

    /// Configures a DVB-T2 tune request (`BDAGraph::SetDVBT2`).
    pub fn set_dvbt2(
        &mut self,
        frequency_khz: i32,
        fec: u32,
        bandwidth: i32,
        transmission: i32,
        guard: u32,
        plp: i32,
    ) -> VlcResult<()> {
        if frequency_khz <= 0 {
            return Err(VlcError::InvalidArg(
                "DVB-T2 frequency_khz must be positive".into(),
            ));
        }
        self.set_up_tuner(&CLSID_DVBT_NETWORK_PROVIDER)?;
        self.systems |= DTV_DELIVERY_DVB_T2;
        self.tune_request = Some(BdaTuneRequest::Dvbt2 {
            frequency_khz,
            fec,
            bandwidth,
            transmission,
            guard,
            plp,
        });
        Ok(())
    }

    /// Configures a DVB-C tune request (`BDAGraph::SetDVBC`).
    pub fn set_dvbc(
        &mut self,
        frequency_khz: i32,
        modulation: &str,
        symbol_rate: i32,
    ) -> VlcResult<()> {
        if frequency_khz <= 0 || symbol_rate < 0 {
            return Err(VlcError::InvalidArg(
                "DVB-C requires positive frequency and non-negative symbol rate".into(),
            ));
        }
        self.set_up_tuner(&CLSID_DVBC_NETWORK_PROVIDER)?;
        self.tune_request = Some(BdaTuneRequest::Dvbc {
            frequency_khz,
            modulation: modulation.to_owned(),
            symbol_rate,
        });
        Ok(())
    }

    /// Configures a DVB-S / DVB-S2 tune request (`BDAGraph::SetDVBS`).
    #[allow(clippy::too_many_arguments)]
    pub fn set_dvbs(
        &mut self,
        frequency_khz: i32,
        symbol_rate: i32,
        fec: u32,
        inversion: i32,
        pol: char,
        low_osc_khz: i32,
        high_osc_khz: i32,
        switch_khz: i32,
    ) -> VlcResult<()> {
        if frequency_khz <= 0 || symbol_rate < 0 {
            return Err(VlcError::InvalidArg(
                "DVB-S requires positive frequency and non-negative symbol rate".into(),
            ));
        }
        let inv = SpectralInversion::from_vlc_int(inversion)?;
        self.inversion = inv;
        self.set_up_tuner(&CLSID_DVBS_NETWORK_PROVIDER)?;
        self.tune_request = Some(BdaTuneRequest::Dvbs {
            frequency_khz,
            symbol_rate,
            fec,
            inversion: inv,
            polarization: pol,
            low_osc_khz,
            high_osc_khz,
            switch_khz,
        });
        Ok(())
    }

    /// Pops transport stream bytes from the output sample queue (`BDAGraph::Pop`).
    pub fn pop(&self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<usize> {
        self.output.pop(buf, timeout_ms)
    }

    /// Accesses the built network provider filter node, if constructed.
    pub fn network_provider(&self) -> Option<&BdaFilterNode> {
        self.network_provider.as_ref()
    }

    /// Accesses the built tuner device node, if constructed.
    pub fn tuner_device(&self) -> Option<&BdaFilterNode> {
        self.tuner_device.as_ref()
    }

    /// Accesses the built capture device node, if constructed.
    pub fn capture_device(&self) -> Option<&BdaFilterNode> {
        self.capture_device.as_ref()
    }

    /// Accesses the built sample grabber node, if constructed.
    pub fn sample_grabber(&self) -> Option<&BdaFilterNode> {
        self.sample_grabber.as_ref()
    }

    /// Accesses the built MPEG-2 demultiplexer node, if constructed.
    pub fn mpeg_demux(&self) -> Option<&BdaFilterNode> {
        self.mpeg_demux.as_ref()
    }

    /// Accesses the built transport information filter node, if constructed.
    pub fn transport_info(&self) -> Option<&BdaFilterNode> {
        self.transport_info.as_ref()
    }
}

impl SampleGrabberCb for BdaGraph {
    fn add_ref(&mut self) -> u32 {
        self.ul_cbrc = self.ul_cbrc.saturating_add(1);
        self.ul_cbrc
    }

    fn release(&mut self) -> u32 {
        self.ul_cbrc = self.ul_cbrc.saturating_sub(1);
        self.ul_cbrc
    }

    fn sample_cb(&self, time_sec: f64, sample: &[u8]) -> VlcResult<()> {
        self.buffer_cb(time_sec, sample)
    }

    fn buffer_cb(&self, time_sec: f64, buffer: &[u8]) -> VlcResult<()> {
        if buffer.is_empty() {
            return Ok(());
        }
        let mut frame = VlcFrame::new(buffer.to_vec());
        if time_sec.is_finite() && time_sec >= 0.0 {
            frame.pts = VLC_TICK_0.saturating_add((time_sec * CLOCK_FREQ as f64) as i64);
        }
        self.output.push(frame);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tbs_plp_info_roundtrip_and_guid_constants() {
        assert_eq!(KSPROPERTY_BDA_PLPINFO, 22);
        assert_eq!(
            KSPROPSETID_BDA_TUNER_EXTENSION_PROPERTIES.to_le_bytes().len(),
            16
        );
        assert!(CLSID_NULL.is_null());

        let mut info = TbsPlpInfo::new();
        info.plp_id = 3;
        info.plp_count = 2;
        info.plp_id_list[0] = 1;
        info.plp_id_list[1] = 3;
        assert_eq!(info.active_plp_ids(), &[1, 3]);

        let raw = info.to_bytes();
        assert_eq!(raw.len(), TBS_PLP_INFO_SIZE);
        let decoded = TbsPlpInfo::from_bytes(&raw).expect("valid TbsPlpInfo bytes");
        assert_eq!(decoded, info);
    }

    #[test]
    fn bda_output_fifo_partial_reads_and_timeout() {
        let output = BdaOutput::new();
        let mut scratch = [0u8; 4];
        assert_eq!(output.pop(&mut scratch, 0), Err(VlcError::Timeout));

        output.push(VlcFrame::new(vec![1, 2, 3, 4, 5]));
        output.push(VlcFrame::new(vec![6, 7]));

        let n1 = output.pop(&mut scratch, 1).expect("first pop");
        assert_eq!(n1, 4);
        assert_eq!(scratch, [1, 2, 3, 4]);

        let mut tail = [0u8; 8];
        let n2 = output.pop(&mut tail, 1).expect("second pop");
        assert_eq!(n2, 3);
        assert_eq!(&tail[..3], &[5, 6, 7]);
        assert!(output.is_empty());
    }

    #[test]
    fn bda_graph_tuning_build_callback_and_destroy() {
        let _com = ComContext::new(COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
            .expect("valid COM context");
        let mut graph = BdaGraph::new();
        assert_eq!(graph.state(), BdaGraphState::Idle);
        assert_eq!(graph.add_ref(), 1);
        assert_eq!(graph.release(), 0);

        let sys_mask = graph.enum_systems();
        assert_ne!(sys_mask & DTV_DELIVERY_DVB_T, 0);
        assert_ne!(sys_mask & DTV_DELIVERY_ATSC, 0);
        assert_ne!(sys_mask & DTV_DELIVERY_CQAM, 0);

        graph
            .set_dvbt2(546_000, 0, 8, 8, 0, 1)
            .expect("set_dvbt2 succeeds");
        graph.submit_tune_request().expect("submit_tune_request");
        assert_eq!(graph.state(), BdaGraphState::Running);
        assert_eq!(graph.graph_register_cookie(), 1);

        let tuner = graph.tuner_device().expect("tuner built");
        assert!(graph.find_pin_on_filter(tuner, "MPEG2 Transport").is_some());

        graph
            .buffer_cb(0.5, &[0x47, 0x40, 0x00, 0x10])
            .expect("buffer_cb");
        let mut ts_pkt = [0u8; 4];
        assert_eq!(graph.pop(&mut ts_pkt, 1).expect("pop ts"), 4);
        assert_eq!(ts_pkt, [0x47, 0x40, 0x00, 0x10]);

        graph.destroy().expect("destroy");
        assert_eq!(graph.state(), BdaGraphState::Destroyed);
        assert_eq!(graph.graph_register_cookie(), 0);
        assert!(graph.output().is_empty());
    }

    #[test]
    fn bda_graph_validation_errors() {
        let mut graph = BdaGraph::new();
        assert!(graph.submit_tune_request().is_err());
        assert!(graph.set_cqam(0).is_err());
        assert!(graph.set_dvbc(500_000, "256QAM", -1).is_err());
        assert!(graph.set_inversion(42).is_err());
        assert!(ComContext::new(0x100).is_err());
    }
}
