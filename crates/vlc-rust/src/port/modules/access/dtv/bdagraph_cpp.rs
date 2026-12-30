//! DirectShow Broadcast Driver Architecture (BDA) graph builder for Digital TV.
//!
//! Pure-Rust port of upstream `videolan/vlc` source file:
//! `modules/access/dtv/bdagraph.cpp` (and paired declarations from `bdagraph.hpp` / `dtv.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2007 the VideoLAN team
//! - Copyright (C) 2011 Rémi Denis-Courmont
//! - Copyright (C) 2012 John Freed
//! - Licensed under GPL-2.0-or-later / LGPL-2.1-or-later.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Windows / COM GUID representation (`CLSID` / `IID` / `GUID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self { data1, data2, data3, data4 }
    }

    pub const fn is_null(&self) -> bool {
        self.data1 == 0
            && self.data2 == 0
            && self.data3 == 0
            && self.data4[0] == 0
            && self.data4[1] == 0
            && self.data4[2] == 0
            && self.data4[3] == 0
            && self.data4[4] == 0
            && self.data4[5] == 0
            && self.data4[6] == 0
            && self.data4[7] == 0
    }
}

pub const CLSID_NULL: Guid = Guid::new(0, 0, 0, [0; 8]);

// Upstream GUID definitions from `modules/access/dtv/bdagraph.cpp` & `bdagraph.hpp`
pub const CLSID_DIGITAL_CABLE_NETWORK_TYPE: Guid =
    Guid::new(0x143827AB, 0xF77B, 0x498d, [0x81, 0xCA, 0x5A, 0x00, 0x7A, 0xEC, 0x28, 0xBF]);

pub const KSCATEGORY_BDA_TRANSPORT_INFORMATION: Guid =
    Guid::new(0xa2e3074f, 0x6c3d, 0x11d3, [0xb6, 0x53, 0x00, 0xc0, 0x4f, 0x79, 0x49, 0x8e]);
pub const KSCATEGORY_BDA_RECEIVER_COMPONENT: Guid =
    Guid::new(0xFD0A5AF4, 0xB41D, 0x11d2, [0x9c, 0x95, 0x00, 0xc0, 0x4f, 0x79, 0x71, 0xe0]);
pub const KSCATEGORY_BDA_NETWORK_TUNER: Guid =
    Guid::new(0x71985f48, 0x1ca1, 0x11d3, [0x9c, 0xc8, 0x00, 0xc0, 0x4f, 0x79, 0x71, 0xe0]);
pub const KSDATAFORMAT_SUBTYPE_BDA_MPEG2_TRANSPORT: Guid =
    Guid::new(0xF4AEB342, 0x0329, 0x4fdd, [0xA8, 0xFD, 0x4A, 0xFF, 0x49, 0x26, 0xC9, 0x78]);

pub const KSPROPSETID_BDA_TUNER_EXTENSION_PROPERTIES: Guid =
    Guid::new(0xfaa8f3e5, 0x31d4, 0x4e41, [0x88, 0xef, 0xd9, 0xeb, 0x71, 0x6f, 0x6e, 0xc9]);
pub const KSPROPERTY_BDA_PLPINFO: u32 = 22;

// Standard Windows DirectShow / BDA CLSIDs referenced by `bdagraph.cpp`
pub const CLSID_DVBT_NETWORK_PROVIDER: Guid =
    Guid::new(0x216C62DF, 0x6D7F, 0x4E9A, [0x85, 0x71, 0x05, 0xF1, 0x4E, 0xDB, 0x76, 0x6A]);
pub const CLSID_DVBC_NETWORK_PROVIDER: Guid =
    Guid::new(0xDC0C0FE7, 0x0485, 0x4266, [0xB9, 0x3F, 0x68, 0xFB, 0xF8, 0x0E, 0xD8, 0x34]);
pub const CLSID_DVBS_NETWORK_PROVIDER: Guid =
    Guid::new(0xFA4B375A, 0x45B4, 0x4D45, [0x84, 0x40, 0x26, 0x39, 0x57, 0xB1, 0x16, 0x23]);
pub const CLSID_ATSC_NETWORK_PROVIDER: Guid =
    Guid::new(0x0DAD2FDD, 0x5FD7, 0x11D3, [0x8F, 0x50, 0x00, 0xC0, 0x4F, 0x79, 0x71, 0xE2]);
pub const CLSID_FILTER_GRAPH: Guid =
    Guid::new(0xE436EBB3, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const CLSID_SAMPLE_GRABBER: Guid =
    Guid::new(0xC1F400A0, 0x3F08, 0x11D3, [0x9F, 0x0B, 0x00, 0x60, 0x08, 0x03, 0x9E, 0x37]);
pub const CLSID_MPEG2_DEMULTIPLEXER: Guid =
    Guid::new(0xAFB6C280, 0x2C41, 0x11D3, [0x8A, 0x60, 0x00, 0x00, 0xF8, 0x1E, 0x0E, 0x4A]);
pub const CLSID_SYSTEM_DEVICE_ENUM: Guid =
    Guid::new(0x62BE5D10, 0x60EB, 0x11D0, [0xBD, 0x3B, 0x00, 0xA0, 0xC9, 0x11, 0xCE, 0x86]);
pub const MEDIATYPE_STREAM: Guid =
    Guid::new(0xE436EB83, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const MEDIASUBTYPE_MPEG2_TRANSPORT: Guid =
    Guid::new(0xE06D8023, 0xDB46, 0x11CF, [0xB4, 0xD1, 0x00, 0x80, 0x5F, 0x6C, 0xBB, 0xEA]);

// Delivery system bitmask constants (`dtv_delivery_t` from `dtv.h`)
pub const DTV_DELIVERY_NONE: u32 = 0x0000_0000;
pub const DTV_DELIVERY_ATSC: u32 = 0x0000_0001;
pub const DTV_DELIVERY_CQAM: u32 = 0x0000_0002;
pub const DTV_DELIVERY_DVB_C: u32 = 0x0000_0010;
pub const DTV_DELIVERY_DVB_C2: u32 = 0x0000_0020;
pub const DTV_DELIVERY_DVB_S: u32 = 0x0000_0040;
pub const DTV_DELIVERY_DVB_S2: u32 = 0x0000_0080;
pub const DTV_DELIVERY_DVB_T: u32 = 0x0000_0100;
pub const DTV_DELIVERY_DVB_T2: u32 = 0x0000_0200;
pub const DTV_DELIVERY_ISDB_C: u32 = 0x0000_1000;
pub const DTV_DELIVERY_ISDB_S: u32 = 0x0000_2000;
pub const DTV_DELIVERY_ISDB_T: u32 = 0x0000_4000;

pub const DTV_DELGROUP_G2: u32 = DTV_DELIVERY_DVB_C2 | DTV_DELIVERY_DVB_T2 | DTV_DELIVERY_DVB_S2;
pub const DTV_DELGROUP_SAT: u32 = DTV_DELIVERY_DVB_S | DTV_DELIVERY_DVB_S2 | DTV_DELIVERY_ISDB_S;
pub const DTV_DELGROUP_CABLE: u32 =
    DTV_DELIVERY_DVB_C | DTV_DELIVERY_DVB_C2 | DTV_DELIVERY_CQAM | DTV_DELIVERY_ISDB_C;
pub const DTV_DELGROUP_TERRES: u32 =
    DTV_DELIVERY_DVB_T | DTV_DELIVERY_DVB_T2 | DTV_DELIVERY_ATSC | DTV_DELIVERY_ISDB_T;

pub const fn vlc_fec(a: u32, b: u32) -> u32 {
    (a << 16) | b
}
pub const VLC_FEC_AUTO: u32 = 0xFFFF_FFFF;

pub const fn vlc_guard(a: u32, b: u32) -> u32 {
    (a << 16) | b
}
pub const VLC_GUARD_AUTO: u32 = 0xFFFF_FFFF;

/// PLP info struct for TBS tuners (`TBS_PLP_INFO` from `bdagraph.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TbsPlpInfo {
    pub plp_id: u8,
    pub plp_count: u8,
    pub plp_reserved1: u8,
    pub plp_reserved2: u8,
    pub plp_id_list: [u8; 256],
}

impl Default for TbsPlpInfo {
    fn default() -> Self {
        Self {
            plp_id: 0,
            plp_count: 0,
            plp_reserved1: 0,
            plp_reserved2: 0,
            plp_id_list: [0u8; 256],
        }
    }
}

/// DirectShow `ModulationType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ModulationType {
    #[default]
    NotSet,
    Qpsk,
    Qam16,
    Qam32,
    Qam64,
    Qam128,
    Qam256,
}

/// DirectShow `BinaryConvolutionCodeRate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BinaryConvolutionCodeRate {
    #[default]
    NotSet,
    Rate1_2,
    Rate2_3,
    Rate3_4,
    Rate5_6,
    Rate7_8,
}

/// DirectShow `GuardInterval`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GuardInterval {
    #[default]
    NotSet,
    Guard1_4,
    Guard1_8,
    Guard1_16,
    Guard1_32,
}

/// DirectShow `TransmissionMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransmissionMode {
    #[default]
    NotSet,
    Mode2K,
    Mode8K,
}

/// DirectShow `HierarchyAlpha`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum HierarchyAlpha {
    #[default]
    NotSet,
    Alpha1,
    Alpha2,
    Alpha4,
}

/// DirectShow `Polarisation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Polarisation {
    #[default]
    NotSet,
    LinearH,
    LinearV,
    CircularL,
    CircularR,
}

/// DirectShow `SpectralInversion`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SpectralInversion {
    #[default]
    NotSet,
    Automatic,
    Normal,
    Inverted,
}

/// DirectShow `DVBSystemType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DvbSystemType {
    #[default]
    Terrestrial,
    Cable,
    Satellite,
}

/// DirectShow `OAFilterState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FilterState {
    #[default]
    Stopped,
    Paused,
    Running,
}

/// DirectShow `PIN_DIRECTION`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PinDirection {
    #[default]
    Input,
    Output,
}

/// ISDB-T layer descriptor (`isdbt_layer_t` from `dtv.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IsdbtLayer {
    pub modulation: String,
    pub code_rate: u32,
    pub segment_count: u8,
    pub time_interleaving: u8,
}

/// Device capability bounds (`dvb_device_caps_t` from `dtv.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbAxisCaps {
    pub min: u32,
    pub max: u32,
    pub step: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbDeviceCaps {
    pub frequency: DvbAxisCaps,
    pub symbolrate: DvbAxisCaps,
    pub can_cam_auto: bool,
}

pub fn dvb_parse_modulation(mod_str: &str) -> ModulationType {
    match mod_str {
        "16QAM" => ModulationType::Qam16,
        "32QAM" => ModulationType::Qam32,
        "64QAM" => ModulationType::Qam64,
        "128QAM" => ModulationType::Qam128,
        "256QAM" => ModulationType::Qam256,
        _ => ModulationType::NotSet,
    }
}

pub fn dvb_parse_fec(fec: u32) -> BinaryConvolutionCodeRate {
    const FEC_1_2: u32 = vlc_fec(1, 2);
    const FEC_2_3: u32 = vlc_fec(2, 3);
    const FEC_3_4: u32 = vlc_fec(3, 4);
    const FEC_5_6: u32 = vlc_fec(5, 6);
    const FEC_7_8: u32 = vlc_fec(7, 8);
    match fec {
        FEC_1_2 => BinaryConvolutionCodeRate::Rate1_2,
        FEC_2_3 => BinaryConvolutionCodeRate::Rate2_3,
        FEC_3_4 => BinaryConvolutionCodeRate::Rate3_4,
        FEC_5_6 => BinaryConvolutionCodeRate::Rate5_6,
        FEC_7_8 => BinaryConvolutionCodeRate::Rate7_8,
        _ => BinaryConvolutionCodeRate::NotSet,
    }
}

pub fn dvb_parse_guard(guard: u32) -> GuardInterval {
    const GUARD_1_4: u32 = vlc_guard(1, 4);
    const GUARD_1_8: u32 = vlc_guard(1, 8);
    const GUARD_1_16: u32 = vlc_guard(1, 16);
    const GUARD_1_32: u32 = vlc_guard(1, 32);
    match guard {
        GUARD_1_4 => GuardInterval::Guard1_4,
        GUARD_1_8 => GuardInterval::Guard1_8,
        GUARD_1_16 => GuardInterval::Guard1_16,
        GUARD_1_32 => GuardInterval::Guard1_32,
        _ => GuardInterval::NotSet,
    }
}

pub fn dvb_parse_transmission(transmit: i32) -> TransmissionMode {
    match transmit {
        2 => TransmissionMode::Mode2K,
        8 => TransmissionMode::Mode8K,
        _ => TransmissionMode::NotSet,
    }
}

pub fn dvb_parse_hierarchy(hierarchy: i32) -> HierarchyAlpha {
    match hierarchy {
        1 => HierarchyAlpha::Alpha1,
        2 => HierarchyAlpha::Alpha2,
        4 => HierarchyAlpha::Alpha4,
        _ => HierarchyAlpha::NotSet,
    }
}

pub fn dvb_parse_polarization(pol: char) -> Polarisation {
    match pol {
        'H' => Polarisation::LinearH,
        'V' => Polarisation::LinearV,
        'L' => Polarisation::CircularL,
        'R' => Polarisation::CircularR,
        _ => Polarisation::NotSet,
    }
}

pub fn dvb_parse_inversion(inversion: i32) -> SpectralInversion {
    match inversion {
        0 => SpectralInversion::Normal,
        1 => SpectralInversion::Inverted,
        -1 => SpectralInversion::Automatic,
        _ => SpectralInversion::NotSet,
    }
}

/// Thread-safe FIFO block queue mirroring `BDAOutput`.
#[derive(Debug)]
pub struct BdaOutput {
    state: Mutex<BdaOutputQueue>,
    wait: Condvar,
}

#[derive(Debug, Default)]
struct BdaOutputQueue {
    blocks: VecDeque<Vec<u8>>,
    front_offset: usize,
}

impl Default for BdaOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl BdaOutput {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(BdaOutputQueue::default()),
            wait: Condvar::new(),
        }
    }

    /// Appends a sample buffer to the tail of the queue and wakes a waiting reader.
    pub fn push(&self, block: Vec<u8>) {
        if block.is_empty() {
            return;
        }
        let mut queue = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        queue.blocks.push_back(block);
        self.wait.notify_one();
    }

    /// Convenience helper accepting a `VlcFrame`.
    pub fn push_frame(&self, frame: VlcFrame) {
        self.push(frame.data);
    }

    /// Pops up to `buf.len()` bytes, waiting up to `ms` milliseconds (`ms < 0` defaults to `250`).
    pub fn pop(&self, buf: &mut [u8], ms: i32) -> VlcResult<usize> {
        let wait_ms = if ms < 0 { 250u64 } else { ms as u64 };
        let deadline = Instant::now() + Duration::from_millis(wait_ms);

        let mut queue = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        while queue.blocks.is_empty() {
            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let remaining = deadline.saturating_duration_since(now);
            let (guard, timeout_res) = match self.wait.wait_timeout(queue, remaining) {
                Ok(res) => res,
                Err(poisoned) => poisoned.into_inner(),
            };
            queue = guard;
            if queue.blocks.is_empty() && timeout_res.timed_out() {
                return Err(VlcError::Timeout);
            }
        }

        if buf.is_empty() {
            return Ok(0);
        }

        let queue = &mut *queue;
        let mut written = 0usize;
        while written < buf.len() {
            let Some(front) = queue.blocks.front() else {
                break;
            };
            let front_len = front.len();
            let avail = front_len.saturating_sub(queue.front_offset);
            if avail == 0 {
                queue.blocks.pop_front();
                queue.front_offset = 0;
                continue;
            }
            let to_copy = (buf.len() - written).min(avail);
            let start = queue.front_offset;
            let end = start + to_copy;
            buf[written..written + to_copy].copy_from_slice(&front[start..end]);
            written += to_copy;
            queue.front_offset = end;

            if queue.front_offset >= front_len {
                queue.blocks.pop_front();
                queue.front_offset = 0;
            }
        }

        Ok(written)
    }

    /// Discards all queued blocks.
    pub fn empty(&self) {
        let mut queue = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        queue.blocks.clear();
        queue.front_offset = 0;
    }

    /// Returns total unread bytes currently buffered.
    pub fn buffered_bytes(&self) -> usize {
        let queue = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let total: usize = queue.blocks.iter().map(Vec::len).sum();
        total.saturating_sub(queue.front_offset)
    }
}

/// Configuration variables queried from the VLC object (`var_Get*` / `var_Inherit*`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbConfig {
    pub adapter: i64,
    pub network_name: Option<String>,
    pub physical_channel: i64,
    pub minor_channel: i64,
    pub major_channel: i64,
    pub azimuth: i64,
    pub elevation: i64,
    pub longitude: i64,
    pub network_id: i64,
    pub input_range: Option<String>,
}

impl Default for DvbConfig {
    fn default() -> Self {
        Self {
            adapter: -1,
            network_name: None,
            physical_channel: 0,
            minor_channel: 0,
            major_channel: 0,
            azimuth: 0,
            elevation: 0,
            longitude: 0,
            network_id: 0,
            input_range: None,
        }
    }
}

/// Locator parameters across BDA network types (`ILocator` subclasses).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BdaLocator {
    pub carrier_frequency_khz: Option<i64>,
    pub physical_channel: Option<i64>,
    pub bandwidth: Option<i64>,
    pub symbol_rate: Option<i64>,
    pub modulation: ModulationType,
    pub inner_fec_rate: BinaryConvolutionCodeRate,
    pub lp_inner_fec_rate: BinaryConvolutionCodeRate,
    pub guard: GuardInterval,
    pub mode: TransmissionMode,
    pub hierarchy_alpha: HierarchyAlpha,
    pub physical_layer_pipe_id: Option<i64>,
    pub polarisation: Polarisation,
    pub azimuth: Option<i64>,
    pub elevation: Option<i64>,
    pub west_position: bool,
    pub orbital_position: Option<i64>,
}

/// BDA tuning space state (`ITuningSpace` / `IDVBTuningSpace2` / `IDVBSTuningSpace`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TuningSpace {
    pub unique_name: String,
    pub network_type: Guid,
    pub system_type: DvbSystemType,
    pub low_oscillator: Option<i64>,
    pub high_oscillator: Option<i64>,
    pub lnb_switch: Option<i64>,
    pub spectral_inversion: SpectralInversion,
    pub network_id: Option<i64>,
    pub input_range: Option<String>,
    pub default_locator: BdaLocator,
}

/// BDA tune request state (`ITuneRequest` / `IDVBTuneRequest` / `IATSCChannelTuneRequest` / `IDigitalCableTuneRequest`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TuneRequest {
    pub onid: i64,
    pub sid: i64,
    pub tsid: i64,
    pub channel: Option<i64>,
    pub minor_channel: Option<i64>,
    pub locator: BdaLocator,
}

/// Pin descriptor on a DirectShow filter (`IPin` + `PIN_INFO`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BdaPin {
    pub name: String,
    pub direction: PinDirection,
    pub connected_to: Option<String>,
}

/// DirectShow filter descriptor (`IBaseFilter`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BdaFilter {
    pub name: String,
    pub category: Guid,
    pub pins: Vec<BdaPin>,
}

/// Media type configured on the DirectShow Sample Grabber (`AM_MEDIA_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GrabberMediaType {
    pub major_type: Guid,
    pub sub_type: Guid,
}

/// Platform/driver backend abstraction for DirectShow BDA operations.
///
/// Implementations may bridge to Windows COM/DirectShow or provide an in-memory
/// deterministic simulation for testing without BDA hardware.
pub trait BdaBackend {
    fn create_filter_graph(&mut self) -> VlcResult<()>;
    fn destroy_filter_graph(&mut self);
    fn create_network_provider(&mut self, network_type: Guid) -> VlcResult<BdaFilter>;
    fn enum_tuning_spaces(&self, network_type: Guid) -> VlcResult<Vec<TuningSpace>>;
    fn validate_tune_request(&self, request: &TuneRequest) -> VlcResult<()>;
    fn list_category_filters(&self, category: Guid) -> VlcResult<Vec<BdaFilter>>;
    fn add_filter(&mut self, filter: &BdaFilter) -> VlcResult<()>;
    fn remove_filter(&mut self, filter_name: &str) -> VlcResult<()>;
    fn connect_pins(
        &mut self,
        upstream_filter: &str,
        upstream_pin: &str,
        downstream_filter: &str,
        downstream_pin: &str,
        media_type: Option<GrabberMediaType>,
    ) -> VlcResult<()>;
    fn set_tbs_plp_property(&mut self, tuner_filter: &str, plp_info: &TbsPlpInfo) -> VlcResult<()>;
    fn run_graph(&mut self) -> VlcResult<FilterState>;
    fn get_graph_state(&mut self, timeout_ms: u32) -> VlcResult<FilterState>;
    fn stop_when_ready(&mut self) -> VlcResult<()>;
    fn get_signal_strength(&self) -> VlcResult<i64>;
    fn register_rot(&mut self) -> VlcResult<u32>;
    fn deregister_rot(&mut self, cookie: u32);
}

/// Default backend when no Windows DirectShow/BDA driver bridge is attached.
#[derive(Debug, Default)]
pub struct NullBdaBackend;

impl BdaBackend for NullBdaBackend {
    fn create_filter_graph(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "DirectShow BDA graph requires a Windows BDA backend".into(),
        ))
    }

    fn destroy_filter_graph(&mut self) {}

    fn create_network_provider(&mut self, _network_type: Guid) -> VlcResult<BdaFilter> {
        Err(VlcError::Unsupported(
            "DirectShow network provider unavailable".into(),
        ))
    }

    fn enum_tuning_spaces(&self, _network_type: Guid) -> VlcResult<Vec<TuningSpace>> {
        Ok(Vec::new())
    }

    fn validate_tune_request(&self, _request: &TuneRequest) -> VlcResult<()> {
        Err(VlcError::Unsupported("no active BDA tuning space".into()))
    }

    fn list_category_filters(&self, _category: Guid) -> VlcResult<Vec<BdaFilter>> {
        Ok(Vec::new())
    }

    fn add_filter(&mut self, _filter: &BdaFilter) -> VlcResult<()> {
        Err(VlcError::Unsupported("no filter graph".into()))
    }

    fn remove_filter(&mut self, _filter_name: &str) -> VlcResult<()> {
        Ok(())
    }

    fn connect_pins(
        &mut self,
        _upstream_filter: &str,
        _upstream_pin: &str,
        _downstream_filter: &str,
        _downstream_pin: &str,
        _media_type: Option<GrabberMediaType>,
    ) -> VlcResult<()> {
        Err(VlcError::Unsupported("no filter graph".into()))
    }

    fn set_tbs_plp_property(&mut self, _tuner_filter: &str, _plp_info: &TbsPlpInfo) -> VlcResult<()> {
        Err(VlcError::Unsupported("no IKsPropertySet".into()))
    }

    fn run_graph(&mut self) -> VlcResult<FilterState> {
        Err(VlcError::Unsupported("no media control".into()))
    }

    fn get_graph_state(&mut self, _timeout_ms: u32) -> VlcResult<FilterState> {
        Ok(FilterState::Stopped)
    }

    fn stop_when_ready(&mut self) -> VlcResult<()> {
        Ok(())
    }

    fn get_signal_strength(&self) -> VlcResult<i64> {
        Err(VlcError::Unsupported("no scanning tuner".into()))
    }

    fn register_rot(&mut self) -> VlcResult<u32> {
        Err(VlcError::Unsupported("ROT unavailable".into()))
    }

    fn deregister_rot(&mut self, _cookie: u32) {}
}

/// Main DirectShow BDA filter graph builder (`BDAGraph` from `bdagraph.cpp`).
pub struct BdaGraph {
    config: DvbConfig,
    backend: Box<dyn BdaBackend + Send>,
    clsid_network_type: Guid,
    l_tuner_used: i64,
    systems: u32,
    d_graph_register: u32,
    output: BdaOutput,

    has_filter_graph: bool,
    network_provider: Option<BdaFilter>,
    tuner_device: Option<BdaFilter>,
    capture_device: Option<BdaFilter>,
    sample_grabber: Option<BdaFilter>,
    mpeg_demux: Option<BdaFilter>,
    transport_info: Option<BdaFilter>,

    has_scanning_tuner: bool,
    tuning_space: Option<TuningSpace>,
    tune_request: Option<TuneRequest>,
    grabber_media_type: Option<GrabberMediaType>,
    grabber_buffer_samples: bool,
    grabber_one_shot: bool,
    grabber_callback_registered: bool,
    media_state: FilterState,
    last_tbs_plp: Option<TbsPlpInfo>,
}

impl BdaGraph {
    /// Creates a new `BdaGraph` using the default `NullBdaBackend`.
    pub fn new(config: DvbConfig) -> Self {
        Self::with_backend(config, Box::new(NullBdaBackend))
    }

    /// Creates a new `BdaGraph` with a caller-supplied `BdaBackend`.
    pub fn with_backend(config: DvbConfig, backend: Box<dyn BdaBackend + Send>) -> Self {
        Self {
            config,
            backend,
            clsid_network_type: CLSID_NULL,
            l_tuner_used: -1,
            systems: 0,
            d_graph_register: 0,
            output: BdaOutput::new(),
            has_filter_graph: false,
            network_provider: None,
            tuner_device: None,
            capture_device: None,
            sample_grabber: None,
            mpeg_demux: None,
            transport_info: None,
            has_scanning_tuner: false,
            tuning_space: None,
            tune_request: None,
            grabber_media_type: None,
            grabber_buffer_samples: false,
            grabber_one_shot: false,
            grabber_callback_registered: false,
            media_state: FilterState::Stopped,
            last_tbs_plp: None,
        }
    }

    /// Maps a BDA network provider CLSID to a `DTV_DELIVERY_*` bitmask (`BDAGraph::GetSystem`).
    pub fn get_system(clsid: &Guid) -> u32 {
        let mut sys = DTV_DELIVERY_NONE;
        if *clsid == CLSID_DVBT_NETWORK_PROVIDER {
            sys = DTV_DELIVERY_DVB_T;
        }
        if *clsid == CLSID_DVBC_NETWORK_PROVIDER {
            sys = DTV_DELIVERY_DVB_C;
        }
        if *clsid == CLSID_DVBS_NETWORK_PROVIDER {
            sys = DTV_DELIVERY_DVB_S;
        }
        if *clsid == CLSID_ATSC_NETWORK_PROVIDER {
            sys = DTV_DELIVERY_ATSC;
        }
        if *clsid == CLSID_DIGITAL_CABLE_NETWORK_TYPE {
            sys = DTV_DELIVERY_CQAM;
        }
        sys
    }

    /// Enumerates BDA network provider CLSIDs in upstream order (`BDAGraph::GetNextNetworkType`).
    pub fn get_next_network_type(clsid: &mut Guid) -> VlcResult<()> {
        if *clsid == CLSID_NULL {
            *clsid = CLSID_DVBC_NETWORK_PROVIDER;
            return Ok(());
        }
        if *clsid == CLSID_DVBC_NETWORK_PROVIDER {
            *clsid = CLSID_DVBT_NETWORK_PROVIDER;
            return Ok(());
        }
        if *clsid == CLSID_DVBT_NETWORK_PROVIDER {
            *clsid = CLSID_DVBS_NETWORK_PROVIDER;
            return Ok(());
        }
        if *clsid == CLSID_DVBS_NETWORK_PROVIDER {
            *clsid = CLSID_ATSC_NETWORK_PROVIDER;
            return Ok(());
        }
        *clsid = CLSID_NULL;
        Err(VlcError::NotFound("no further BDA network types".into()))
    }

    /// Probes all BDA network types and returns the supported delivery system bitmask (`BDAGraph::EnumSystems`).
    pub fn enum_systems(&mut self) -> u32 {
        let mut clsid_network_provider = CLSID_NULL;
        while Self::get_next_network_type(&mut clsid_network_provider).is_ok() {
            let _ = self.check(clsid_network_provider);
        }
        if self.has_filter_graph {
            let _ = self.destroy();
        }
        self.systems
    }

    /// Signal-to-noise ratio (`BDAGraph::GetSignalNoiseRatio` - unimplemented upstream).
    pub fn get_signal_noise_ratio(&self) -> f32 {
        0.0
    }

    /// Signal strength scaled to `l_strength / 100.0`, preserving `-1.0` sentinel (`BDAGraph::GetSignalStrength`).
    pub fn get_signal_strength(&self) -> f32 {
        if !self.has_scanning_tuner {
            return 0.0;
        }
        match self.backend.get_signal_strength() {
            Ok(-1) => -1.0,
            Ok(strength) => strength as f32 / 100.0,
            Err(_) => 0.0,
        }
    }

    /// Builds and starts the BDA filter graph, retrying up to 10 times (`BDAGraph::SubmitTuneRequest`).
    pub fn submit_tune_request(&mut self) -> VlcResult<()> {
        let mut last_err = VlcError::Generic("SubmitTuneRequest failed".into());
        for _ in 0..10 {
            self.build()?;
            match self.start() {
                Ok(()) => return Ok(()),
                Err(err) => {
                    last_err = err;
                }
            }
        }
        Err(last_err)
    }

    /// Configures Clear QAM tuning (`BDAGraph::SetCQAM`).
    pub fn set_cqam(&mut self, l_frequency: i64) -> VlcResult<()> {
        let l_physical_channel = self.config.physical_channel;
        let l_minor_channel = self.config.minor_channel;

        self.check(CLSID_DIGITAL_CABLE_NETWORK_TYPE)?;
        if !self.has_scanning_tuner {
            return Err(VlcError::Generic("SetCQAM: Cannot get scanning tuner".into()));
        }

        let mut req = self.tune_request.clone().unwrap_or_default();
        let mut locator = BdaLocator::default();
        if l_physical_channel > 0 {
            locator.physical_channel = Some(l_physical_channel);
        }
        if l_frequency > 0 {
            locator.carrier_frequency_khz = Some(l_frequency);
        }
        if l_minor_channel > 0 {
            req.minor_channel = Some(l_minor_channel);
        }
        req.locator = locator;

        let _ = self.backend.validate_tune_request(&req);
        self.tune_request = Some(req);
        Ok(())
    }

    /// Configures ATSC tuning (`BDAGraph::SetATSC`).
    pub fn set_atsc(&mut self, l_frequency: i64) -> VlcResult<()> {
        let l_major_channel = self.config.major_channel;
        let l_minor_channel = self.config.minor_channel;
        let l_physical_channel = self.config.physical_channel;

        self.check(CLSID_ATSC_NETWORK_PROVIDER)?;
        if !self.has_scanning_tuner {
            return Err(VlcError::Generic("SetATSC: Cannot get scanning tuner".into()));
        }

        let mut req = self.tune_request.clone().unwrap_or_default();
        let mut locator = BdaLocator::default();
        if l_frequency > 0 {
            locator.carrier_frequency_khz = Some(l_frequency);
        }
        if l_major_channel > 0 {
            req.channel = Some(l_major_channel);
        }
        if l_minor_channel > 0 {
            req.minor_channel = Some(l_minor_channel);
        }
        if l_physical_channel > 0 {
            locator.physical_channel = Some(l_physical_channel);
        }
        req.locator = locator;

        let _ = self.backend.validate_tune_request(&req);
        self.tune_request = Some(req);
        Ok(())
    }

    /// Configures DVB-T tuning (`BDAGraph::SetDVBT`).
    #[allow(clippy::too_many_arguments)]
    pub fn set_dvbt(
        &mut self,
        l_frequency: i64,
        fec_hp: u32,
        fec_lp: u32,
        l_bandwidth: i64,
        transmission: i32,
        guard: u32,
        hierarchy: i32,
    ) -> VlcResult<()> {
        let i_hp_fec = dvb_parse_fec(fec_hp);
        let i_lp_fec = dvb_parse_fec(fec_lp);
        let i_guard = dvb_parse_guard(guard);
        let i_transmission = dvb_parse_transmission(transmission);
        let i_hierarchy = dvb_parse_hierarchy(hierarchy);

        self.check(CLSID_DVBT_NETWORK_PROVIDER)?;
        if !self.has_scanning_tuner {
            return Err(VlcError::Generic("SetDVBT: Cannot get scanning tuner".into()));
        }

        let mut req = self.tune_request.clone().unwrap_or_default();
        req.onid = -1;
        req.sid = -1;
        req.tsid = -1;

        let ts = self
            .tuning_space
            .as_mut()
            .ok_or_else(|| VlcError::Generic("SetDVBT: cannot get tuning space".into()))?;
        ts.system_type = DvbSystemType::Terrestrial;

        let mut locator = BdaLocator::default();
        if l_frequency > 0 {
            locator.carrier_frequency_khz = Some(l_frequency);
        }
        if l_bandwidth > 0 {
            locator.bandwidth = Some(l_bandwidth);
        }
        if i_hp_fec != BinaryConvolutionCodeRate::NotSet {
            locator.inner_fec_rate = i_hp_fec;
        }
        if i_lp_fec != BinaryConvolutionCodeRate::NotSet {
            locator.lp_inner_fec_rate = i_lp_fec;
        }
        if i_guard != GuardInterval::NotSet {
            locator.guard = i_guard;
        }
        if i_transmission != TransmissionMode::NotSet {
            locator.mode = i_transmission;
        }
        if i_hierarchy != HierarchyAlpha::NotSet {
            locator.hierarchy_alpha = i_hierarchy;
        }
        req.locator = locator;

        let _ = self.backend.validate_tune_request(&req);
        self.tune_request = Some(req);
        Ok(())
    }

    /// Configures DVB-T2 tuning including TBS tuner `Input0` PLP workaround (`BDAGraph::SetDVBT2`).
    pub fn set_dvbt2(
        &mut self,
        l_frequency: i64,
        fec: u32,
        l_bandwidth: i64,
        transmission: i32,
        guard: u32,
        plp: i32,
    ) -> VlcResult<()> {
        let i_fec = dvb_parse_fec(fec);
        let i_guard = dvb_parse_guard(guard);
        let i_transmission = dvb_parse_transmission(transmission);
        let l_plp = plp as i64;

        self.check(CLSID_DVBT_NETWORK_PROVIDER)?;
        if !self.has_scanning_tuner {
            return Err(VlcError::Generic("SetDVBT2: Cannot get scanning tuner".into()));
        }

        let mut req = self.tune_request.clone().unwrap_or_default();
        req.onid = -1;
        req.sid = -1;
        req.tsid = -1;

        let ts = self
            .tuning_space
            .as_mut()
            .ok_or_else(|| VlcError::Generic("SetDVBT2: cannot get tuning space".into()))?;
        ts.system_type = DvbSystemType::Terrestrial;

        let mut locator = BdaLocator::default();
        if l_frequency > 0 {
            locator.carrier_frequency_khz = Some(l_frequency);
        }
        if l_bandwidth > 0 {
            locator.bandwidth = Some(l_bandwidth);
        }
        if i_fec != BinaryConvolutionCodeRate::NotSet {
            locator.inner_fec_rate = i_fec;
            locator.lp_inner_fec_rate = i_fec;
        }
        if i_guard != GuardInterval::NotSet {
            locator.guard = i_guard;
        }
        if i_transmission != TransmissionMode::NotSet {
            locator.mode = i_transmission;
        }
        if l_plp > 0 {
            locator.physical_layer_pipe_id = Some(l_plp);
        }
        req.locator = locator;

        let _ = self.backend.validate_tune_request(&req);
        self.tune_request = Some(req);

        // TBS tuner PLP set workaround on `Input0` pin
        if let Some(tuner) = &self.tuner_device {
            if Self::find_pin_on_filter(tuner, "Input0").is_some() {
                let mut plp_info = TbsPlpInfo::default();
                plp_info.plp_id = plp as u8;
                let _ = self.backend.set_tbs_plp_property(&tuner.name, &plp_info);
                self.last_tbs_plp = Some(plp_info);
            }
        }

        Ok(())
    }

    /// Configures DVB-C tuning (`BDAGraph::SetDVBC`).
    pub fn set_dvbc(&mut self, l_frequency: i64, mod_str: &str, l_symbolrate: i64) -> VlcResult<()> {
        let i_qam_mod = dvb_parse_modulation(mod_str);

        self.check(CLSID_DVBC_NETWORK_PROVIDER)?;
        if !self.has_scanning_tuner {
            return Err(VlcError::Generic("SetDVBC: Cannot get scanning tuner".into()));
        }

        let mut req = self.tune_request.clone().unwrap_or_default();
        req.onid = -1;
        req.sid = -1;
        req.tsid = -1;

        let ts = self
            .tuning_space
            .as_mut()
            .ok_or_else(|| VlcError::Generic("SetDVBC: cannot get tuning space".into()))?;
        ts.system_type = DvbSystemType::Cable;

        let mut locator = BdaLocator::default();
        if l_frequency > 0 {
            locator.carrier_frequency_khz = Some(l_frequency);
        }
        if l_symbolrate > 0 {
            locator.symbol_rate = Some(l_symbolrate);
        }
        if i_qam_mod != ModulationType::NotSet {
            locator.modulation = i_qam_mod;
        }
        req.locator = locator;

        let _ = self.backend.validate_tune_request(&req);
        self.tune_request = Some(req);
        Ok(())
    }

    /// Sets spectral inversion for satellite tuners (`BDAGraph::SetInversion`).
    ///
    /// Upstream notes: DVB-T and DVB-C don't support spectral inversion, so `SetInversion`
    /// returns `Ok(())` for non-satellite network types so `dvb_tune` still proceeds.
    pub fn set_inversion(&mut self, inversion: i32) -> VlcResult<()> {
        let i_inversion = dvb_parse_inversion(inversion);
        if !self.has_scanning_tuner {
            return Err(VlcError::Generic("SetInversion: No scanning tuner".into()));
        }

        if (Self::get_system(&self.clsid_network_type) & DTV_DELGROUP_SAT) == 0 {
            return Ok(());
        }

        let ts = self
            .tuning_space
            .as_mut()
            .ok_or_else(|| VlcError::Generic("SetInversion: cannot get tuning space".into()))?;
        if i_inversion != SpectralInversion::NotSet {
            ts.spectral_inversion = i_inversion;
        }
        Ok(())
    }

    /// Configures DVB-S tuning (`BDAGraph::SetDVBS`).
    #[allow(clippy::too_many_arguments)]
    pub fn set_dvbs(
        &mut self,
        l_frequency: i64,
        l_symbolrate: i64,
        fec: u32,
        inversion: i32,
        pol: char,
        l_lnb_lof1: i64,
        l_lnb_lof2: i64,
        l_lnb_slof: i64,
    ) -> VlcResult<()> {
        let i_hp_fec = dvb_parse_fec(fec);
        let i_polar = dvb_parse_polarization(pol);
        let i_inversion = dvb_parse_inversion(inversion);

        let l_azimuth = self.config.azimuth;
        let l_elevation = self.config.elevation;
        let l_longitude = self.config.longitude;
        let l_network_id = self.config.network_id;
        let b_west = l_longitude < 0;
        let input_range = self
            .config
            .input_range
            .as_ref()
            .filter(|s| !s.is_empty())
            .cloned();

        self.check(CLSID_DVBS_NETWORK_PROVIDER)?;
        if !self.has_scanning_tuner {
            return Err(VlcError::Generic("SetDVBS: Cannot get scanning tuner".into()));
        }

        let mut req = self.tune_request.clone().unwrap_or_default();
        req.onid = -1;
        req.sid = -1;
        req.tsid = -1;

        let ts = self
            .tuning_space
            .as_mut()
            .ok_or_else(|| VlcError::Generic("SetDVBS: cannot get tuning space".into()))?;
        ts.system_type = DvbSystemType::Satellite;
        if l_lnb_lof1 > 0 {
            ts.low_oscillator = Some(l_lnb_lof1);
        }
        if l_lnb_slof > 0 {
            ts.lnb_switch = Some(l_lnb_slof);
        }
        if l_lnb_lof2 > 0 {
            ts.high_oscillator = Some(l_lnb_lof2);
        }
        if i_inversion != SpectralInversion::NotSet {
            ts.spectral_inversion = i_inversion;
        }
        if l_network_id > 0 {
            ts.network_id = Some(l_network_id);
        }
        if let Some(range) = input_range {
            ts.input_range = Some(range);
        }

        let mut locator = BdaLocator::default();
        if l_frequency > 0 {
            locator.carrier_frequency_khz = Some(l_frequency);
        }
        if l_symbolrate > 0 {
            locator.symbol_rate = Some(l_symbolrate);
        }
        if i_polar != Polarisation::NotSet {
            locator.polarisation = i_polar;
        }
        locator.modulation = ModulationType::Qpsk;
        if i_hp_fec != BinaryConvolutionCodeRate::NotSet {
            locator.inner_fec_rate = i_hp_fec;
        }
        if l_azimuth > 0 {
            locator.azimuth = Some(l_azimuth);
        }
        if l_elevation > 0 {
            locator.elevation = Some(l_elevation);
        }
        locator.west_position = b_west;
        locator.orbital_position = Some(l_longitude.saturating_abs());
        req.locator = locator;

        let _ = self.backend.validate_tune_request(&req);
        self.tune_request = Some(req);
        Ok(())
    }

    /// Reads bytes from the sample grabber queue (`BDAGraph::Pop`).
    pub fn pop(&self, buf: &mut [u8], ms: i32) -> VlcResult<usize> {
        self.output.pop(buf, ms)
    }

    /// Sample grabber callback (`BDAGraph::SampleCB`).
    pub fn sample_cb(&self, _is_discontinuity: bool, sample_data: &[u8]) -> VlcResult<()> {
        if !sample_data.is_empty() {
            self.output.push(sample_data.to_vec());
        }
        Ok(())
    }

    /// Sample grabber buffer callback (`BDAGraph::BufferCB` - returns error upstream).
    pub fn buffer_cb(&self, _date: f64, _buffer: &[u8]) -> VlcResult<()> {
        Err(VlcError::Unsupported("BufferCB not used; use SampleCB".into()))
    }

    /// Checks whether a tuner supports `clsid_this_network_type` (`BDAGraph::Check`).
    pub fn check(&mut self, clsid_this_network_type: Guid) -> VlcResult<()> {
        self.systems &= !Self::get_system(&clsid_this_network_type);

        if self.has_filter_graph {
            let _ = self.destroy();
        }

        self.backend.create_filter_graph()?;
        self.has_filter_graph = true;

        let net_provider = self.backend.create_network_provider(clsid_this_network_type)?;
        self.backend.add_filter(&net_provider)?;
        self.network_provider = Some(net_provider);

        let l_adapter = self.config.adapter;
        if self.l_tuner_used < 0 && l_adapter >= 0 {
            self.l_tuner_used = l_adapter - 1;
        }

        self.has_scanning_tuner = true;
        self.set_up_tuner(clsid_this_network_type)?;

        let upstream = self
            .network_provider
            .as_ref()
            .ok_or_else(|| VlcError::Generic("Check: missing network provider".into()))?
            .clone();
        let mut tuner_index = self.l_tuner_used;
        let tuner = self.find_filter(
            KSCATEGORY_BDA_NETWORK_TUNER,
            &mut tuner_index,
            &upstream,
        )?;
        self.l_tuner_used = tuner_index;
        self.tuner_device = Some(tuner);

        if l_adapter > 0 && self.l_tuner_used != l_adapter {
            return Err(VlcError::NotFound(format!(
                "Check: Tuner device {l_adapter} is not available"
            )));
        }

        self.systems |= Self::get_system(&clsid_this_network_type);
        self.clsid_network_type = clsid_this_network_type;
        Ok(())
    }

    /// Configures `tuning_space` and `tune_request` for `clsid_this_network_type` (`BDAGraph::SetUpTuner`).
    pub fn set_up_tuner(&mut self, clsid_this_network_type: Guid) -> VlcResult<()> {
        if !self.has_scanning_tuner {
            return Err(VlcError::Generic("SetUpTuner: Cannot find scanning tuner".into()));
        }

        let requested_name = self.config.network_name.as_deref().unwrap_or("");

        if let Some(ts) = &self.tuning_space {
            if ts.network_type == clsid_this_network_type
                && (requested_name.is_empty() || requested_name == ts.unique_name)
            {
                if self.tune_request.is_none() {
                    self.tune_request = Some(TuneRequest {
                        locator: ts.default_locator.clone(),
                        ..TuneRequest::default()
                    });
                }
                return Ok(());
            }
        }
        self.tuning_space = None;

        let spaces = self.backend.enum_tuning_spaces(clsid_this_network_type)?;
        let chosen = spaces
            .into_iter()
            .find(|ts| ts.network_type == clsid_this_network_type && !ts.unique_name.is_empty())
            .ok_or_else(|| {
                VlcError::NotFound("SetUpTuner: no matching tuning space found".into())
            })?;

        let req = TuneRequest {
            locator: chosen.default_locator.clone(),
            ..TuneRequest::default()
        };
        let _ = self.backend.validate_tune_request(&req);
        self.tuning_space = Some(chosen);
        self.tune_request = Some(req);
        Ok(())
    }

    /// Builds and wires the DirectShow BDA filter graph (`BDAGraph::Build`).
    pub fn build(&mut self) -> VlcResult<()> {
        if !self.has_scanning_tuner || self.tuner_device.is_none() {
            return Err(VlcError::Generic("Build: Scanning Tuner does not exist".into()));
        }
        if self.tune_request.is_none() {
            return Err(VlcError::Generic("Build: no tune request".into()));
        }
        let ts = self
            .tuning_space
            .as_ref()
            .ok_or_else(|| VlcError::Generic("Build: no tuning space".into()))?;
        self.clsid_network_type = ts.network_type;

        let tuner = self.tuner_device.clone().unwrap();
        let mut l_capture_used = -1;
        let capture = match self.find_filter(
            KSCATEGORY_BDA_RECEIVER_COMPONENT,
            &mut l_capture_used,
            &tuner,
        ) {
            Ok(cap) => cap,
            Err(_) => {
                // Some BDA drivers do not provide a Capture Device Filter:
                // connect Sample Grabber directly to the Tuner Device.
                tuner
            }
        };
        self.capture_device = Some(capture.clone());

        let sample_grabber = BdaFilter {
            name: "Sample Grabber".to_string(),
            category: CLSID_SAMPLE_GRABBER,
            pins: vec![
                BdaPin {
                    name: "In".to_string(),
                    direction: PinDirection::Input,
                    connected_to: None,
                },
                BdaPin {
                    name: "Out".to_string(),
                    direction: PinDirection::Output,
                    connected_to: None,
                },
            ],
        };
        self.backend.add_filter(&sample_grabber)?;
        self.sample_grabber = Some(sample_grabber.clone());

        let subtypes = [
            MEDIASUBTYPE_MPEG2_TRANSPORT,
            KSDATAFORMAT_SUBTYPE_BDA_MPEG2_TRANSPORT,
        ];
        let mut connected = Err(VlcError::Generic("Build: Cannot use capture device".into()));
        for subtype in subtypes {
            let media_type = GrabberMediaType {
                major_type: MEDIATYPE_STREAM,
                sub_type: subtype,
            };
            self.grabber_media_type = Some(media_type);
            if let Ok(()) = self.connect_with_media(&capture, &sample_grabber, Some(media_type)) {
                connected = Ok(());
                break;
            }
        }
        connected?;

        let mpeg_demux = BdaFilter {
            name: "Demux".to_string(),
            category: CLSID_MPEG2_DEMULTIPLEXER,
            pins: vec![
                BdaPin {
                    name: "MPEG-2 Stream".to_string(),
                    direction: PinDirection::Input,
                    connected_to: None,
                },
                BdaPin {
                    name: "TIF".to_string(),
                    direction: PinDirection::Output,
                    connected_to: None,
                },
            ],
        };
        self.backend.add_filter(&mpeg_demux)?;
        self.mpeg_demux = Some(mpeg_demux.clone());

        self.connect(&sample_grabber, &mpeg_demux)?;

        let mut l_tif_used = -1;
        let tif = self.find_filter(
            KSCATEGORY_BDA_TRANSPORT_INFORMATION,
            &mut l_tif_used,
            &mpeg_demux,
        )?;
        self.transport_info = Some(tif);

        self.grabber_buffer_samples = true;
        self.grabber_one_shot = false;
        self.grabber_callback_registered = true;

        self.d_graph_register = self.backend.register_rot().unwrap_or(0);
        Ok(())
    }

    /// Starts the filter graph via `IMediaControl` (`BDAGraph::Start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if !self.has_filter_graph {
            return Err(VlcError::Generic(
                "Start: Media Control has not been created".into(),
            ));
        }

        if let Ok(state) = self.backend.run_graph() {
            self.media_state = state;
            if state == FilterState::Running {
                return Ok(());
            }
        }

        let state = self.backend.get_graph_state(100)?;
        self.media_state = state;
        if state == FilterState::Running {
            return Ok(());
        }

        self.backend.stop_when_ready()?;
        self.media_state = FilterState::Stopped;
        Err(VlcError::Generic("Start: Graph not started".into()))
    }

    /// Lists filter friendly names in `category` (`BDAGraph::ListFilters`).
    pub fn list_filters(&self, category: Guid) -> VlcResult<Vec<String>> {
        let filters = self.backend.list_category_filters(category)?;
        Ok(filters.into_iter().map(|f| f.name).collect())
    }

    /// Searches `category` for the next filter after `*i_moniker_used` that connects to `upstream` (`BDAGraph::FindFilter`).
    pub fn find_filter(
        &mut self,
        category: Guid,
        i_moniker_used: &mut i64,
        upstream: &BdaFilter,
    ) -> VlcResult<BdaFilter> {
        let candidates = self.backend.list_category_filters(category)?;
        for (idx, candidate) in candidates.into_iter().enumerate() {
            let idx_i64 = idx as i64;
            if idx_i64 <= *i_moniker_used {
                continue;
            }
            *i_moniker_used = idx_i64;

            if self.backend.add_filter(&candidate).is_err() {
                continue;
            }
            if self.connect(upstream, &candidate).is_ok() {
                return Ok(candidate);
            }
            let _ = self.backend.remove_filter(&candidate.name);
        }

        Err(VlcError::NotFound("FindFilter: No filter connected".into()))
    }

    /// Connects the first free output pin on `upstream` to a free input pin on `downstream` (`BDAGraph::Connect`).
    pub fn connect(&mut self, upstream: &BdaFilter, downstream: &BdaFilter) -> VlcResult<()> {
        self.connect_with_media(upstream, downstream, None)
    }

    fn connect_with_media(
        &mut self,
        upstream: &BdaFilter,
        downstream: &BdaFilter,
        media_type: Option<GrabberMediaType>,
    ) -> VlcResult<()> {
        for up_pin in &upstream.pins {
            if up_pin.direction == PinDirection::Output && up_pin.connected_to.is_none() {
                for down_pin in &downstream.pins {
                    if down_pin.direction == PinDirection::Input && down_pin.connected_to.is_none()
                    {
                        if self
                            .backend
                            .connect_pins(
                                &upstream.name,
                                &up_pin.name,
                                &downstream.name,
                                &down_pin.name,
                                media_type,
                            )
                            .is_ok()
                        {
                            return Ok(());
                        }
                    }
                }
            }
        }
        Err(VlcError::NotFound("Connect: No pins connected".into()))
    }

    /// Finds the first pin on `filter` whose name contains `pin_name` (`BDAGraph::FindPinOnFilter`).
    pub fn find_pin_on_filter<'a>(filter: &'a BdaFilter, pin_name: &str) -> Option<&'a BdaPin> {
        filter.pins.iter().find(|pin| pin.name.contains(pin_name))
    }

    /// Tears down all filters and resets graph state (`BDAGraph::Destroy`).
    pub fn destroy(&mut self) -> VlcResult<()> {
        if self.has_filter_graph {
            let _ = self.backend.stop_when_ready();
        }
        self.media_state = FilterState::Stopped;

        if self.d_graph_register != 0 {
            self.backend.deregister_rot(self.d_graph_register);
            self.d_graph_register = 0;
        }

        self.output.empty();

        if let Some(f) = self.transport_info.take() {
            let _ = self.backend.remove_filter(&f.name);
        }
        if let Some(f) = self.mpeg_demux.take() {
            let _ = self.backend.remove_filter(&f.name);
        }
        self.grabber_callback_registered = false;
        self.grabber_buffer_samples = false;
        self.grabber_one_shot = false;
        self.grabber_media_type = None;

        if let Some(f) = self.sample_grabber.take() {
            let _ = self.backend.remove_filter(&f.name);
        }
        if let Some(f) = self.capture_device.take() {
            let _ = self.backend.remove_filter(&f.name);
        }
        if let Some(f) = self.tuner_device.take() {
            let _ = self.backend.remove_filter(&f.name);
        }
        self.has_scanning_tuner = false;
        if let Some(f) = self.network_provider.take() {
            let _ = self.backend.remove_filter(&f.name);
        }
        if self.has_filter_graph {
            self.backend.destroy_filter_graph();
            self.has_filter_graph = false;
        }

        self.d_graph_register = 0;
        self.l_tuner_used = -1;
        self.clsid_network_type = CLSID_NULL;
        Ok(())
    }

    pub fn systems(&self) -> u32 {
        self.systems
    }

    pub fn tuner_used(&self) -> i64 {
        self.l_tuner_used
    }

    pub fn network_type(&self) -> Guid {
        self.clsid_network_type
    }

    pub fn tune_request(&self) -> Option<&TuneRequest> {
        self.tune_request.as_ref()
    }

    pub fn tuning_space(&self) -> Option<&TuningSpace> {
        self.tuning_space.as_ref()
    }

    pub fn media_state(&self) -> FilterState {
        self.media_state
    }

    pub fn last_tbs_plp(&self) -> Option<&TbsPlpInfo> {
        self.last_tbs_plp.as_ref()
    }

    pub fn output(&self) -> &BdaOutput {
        &self.output
    }
}

impl Drop for BdaGraph {
    fn drop(&mut self) {
        let _ = self.destroy();
        self.tuning_space = None;
        self.systems = 0;
    }
}

/// C-facing `dvb_device` wrapper (`struct dvb_device` & `dvb_*` functions in `bdagraph.cpp`).
pub struct DvbDevice {
    pub module: BdaGraph,
    pub frequency: u32,
    pub srate: u32,
    pub fec: u32,
    pub inversion: i8,
    pub pol: char,
    pub lowf: u32,
    pub highf: u32,
    pub switchf: u32,
}

pub fn dvb_open(config: DvbConfig) -> DvbDevice {
    DvbDevice {
        module: BdaGraph::new(config),
        frequency: 0,
        srate: 0,
        fec: VLC_FEC_AUTO,
        inversion: -1,
        pol: '\0',
        lowf: 0,
        highf: 0,
        switchf: 0,
    }
}

pub fn dvb_open_with_backend(config: DvbConfig, backend: Box<dyn BdaBackend + Send>) -> DvbDevice {
    DvbDevice {
        module: BdaGraph::with_backend(config, backend),
        frequency: 0,
        srate: 0,
        fec: VLC_FEC_AUTO,
        inversion: -1,
        pol: '\0',
        lowf: 0,
        highf: 0,
        switchf: 0,
    }
}

pub fn dvb_close(_d: DvbDevice) {}

pub fn dvb_read(d: &DvbDevice, buf: &mut [u8], ms: i32) -> VlcResult<usize> {
    d.module.pop(buf, ms)
}

pub fn dvb_add_pid(_d: &mut DvbDevice, _pid: u16) -> VlcResult<()> {
    Ok(())
}

pub fn dvb_remove_pid(_d: &mut DvbDevice, _pid: u16) {}

pub fn dvb_get_pid_state(_d: &DvbDevice, _pid: u16) -> bool {
    true
}

pub fn dvb_enum_systems(d: &mut DvbDevice) -> u32 {
    d.module.enum_systems()
}

pub fn dvb_get_signal_strength(d: &DvbDevice) -> f32 {
    d.module.get_signal_strength()
}

pub fn dvb_get_snr(d: &DvbDevice) -> f32 {
    d.module.get_signal_noise_ratio()
}

pub fn dvb_set_inversion(d: &mut DvbDevice, inversion: i32) -> VlcResult<()> {
    d.inversion = inversion as i8;
    d.module.set_inversion(i32::from(d.inversion))
}

pub fn dvb_tune(d: &mut DvbDevice) -> VlcResult<()> {
    d.module.submit_tune_request()
}

pub fn dvb_fill_device_caps(_d: &DvbDevice, _caps: &mut DvbDeviceCaps) -> VlcResult<()> {
    Err(VlcError::Unsupported(
        "dvb_fill_device_caps not supported on BDA".into(),
    ))
}

pub fn dvb_set_ca_pmt(_d: &mut DvbDevice, _capmt: &[u8]) -> bool {
    false
}

pub fn dvb_set_dvbc(
    d: &mut DvbDevice,
    freq: u32,
    mod_str: &str,
    srate: u32,
    _fec: u32,
) -> VlcResult<()> {
    d.module.set_dvbc((freq / 1000) as i64, mod_str, srate as i64)
}

pub fn dvb_set_dvbs(d: &mut DvbDevice, freq: u64, srate: u32, fec: u32) -> VlcResult<()> {
    d.frequency = (freq / 1000) as u32;
    d.srate = srate;
    d.fec = fec;
    d.module.set_dvbs(
        i64::from(d.frequency),
        i64::from(d.srate),
        d.fec,
        i32::from(d.inversion),
        d.pol,
        i64::from(d.lowf),
        i64::from(d.highf),
        i64::from(d.switchf),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dvb_set_dvbs2(
    _d: &mut DvbDevice,
    _freq: u64,
    _mod_str: &str,
    _srate: u32,
    _fec: u32,
    _pilot: i32,
    _rolloff: i32,
    _sid: u8,
) -> VlcResult<()> {
    Err(VlcError::Unsupported("DVB-S2 not supported in BDA".into()))
}

pub fn dvb_set_sec(
    d: &mut DvbDevice,
    freq: u64,
    pol: char,
    lowf: u32,
    highf: u32,
    switchf: u32,
) -> VlcResult<()> {
    d.frequency = (freq / 1000) as u32;
    d.pol = pol;
    d.lowf = lowf;
    d.highf = highf;
    d.switchf = switchf;
    d.module.set_dvbs(
        i64::from(d.frequency),
        i64::from(d.srate),
        d.fec,
        i32::from(d.inversion),
        d.pol,
        i64::from(d.lowf),
        i64::from(d.highf),
        i64::from(d.switchf),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dvb_set_dvbt(
    d: &mut DvbDevice,
    freq: u32,
    _mod_str: &str,
    fec_hp: u32,
    fec_lp: u32,
    bandwidth: u32,
    transmission: i32,
    guard: u32,
    hierarchy: i32,
) -> VlcResult<()> {
    d.module.set_dvbt(
        (freq / 1000) as i64,
        fec_hp,
        fec_lp,
        bandwidth as i64,
        transmission,
        guard,
        hierarchy,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dvb_set_dvbt2(
    d: &mut DvbDevice,
    freq: u32,
    _mod_str: &str,
    fec: u32,
    bandwidth: u32,
    transmission: i32,
    guard: u32,
    plp: u8,
) -> VlcResult<()> {
    d.module.set_dvbt2(
        (freq / 1000) as i64,
        fec,
        bandwidth as i64,
        transmission,
        guard,
        i32::from(plp),
    )
}

pub fn dvb_set_isdbc(
    _d: &mut DvbDevice,
    _freq: u32,
    _mod_str: &str,
    _srate: u32,
    _fec: u32,
) -> VlcResult<()> {
    Err(VlcError::Unsupported("ISDB-C not supported in BDA".into()))
}

pub fn dvb_set_isdbs(_d: &mut DvbDevice, _freq: u64, _ts_id: u16) -> VlcResult<()> {
    Err(VlcError::Unsupported("ISDB-S not supported in BDA".into()))
}

pub fn dvb_set_isdbt(
    _d: &mut DvbDevice,
    _freq: u32,
    _bandwidth: u32,
    _transmit_mode: i32,
    _guard: u32,
    _layers: &[IsdbtLayer; 3],
) -> VlcResult<()> {
    Err(VlcError::Unsupported("ISDB-T not supported in BDA".into()))
}

pub fn dvb_set_atsc(d: &mut DvbDevice, freq: u32, _mod_str: &str) -> VlcResult<()> {
    d.module.set_atsc((freq / 1000) as i64)
}

pub fn dvb_set_cqam(d: &mut DvbDevice, freq: u32, _mod_str: &str) -> VlcResult<()> {
    d.module.set_cqam((freq / 1000) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBdaBackend {
        running: bool,
        signal_strength: i64,
        tbs_plp_set: Option<u8>,
        filters_added: Vec<String>,
        rot_cookie: u32,
    }

    impl MockBdaBackend {
        fn new(signal_strength: i64) -> Self {
            Self {
                running: false,
                signal_strength,
                tbs_plp_set: None,
                filters_added: Vec::new(),
                rot_cookie: 0,
            }
        }
    }

    impl BdaBackend for MockBdaBackend {
        fn create_filter_graph(&mut self) -> VlcResult<()> {
            Ok(())
        }

        fn destroy_filter_graph(&mut self) {
            self.running = false;
            self.filters_added.clear();
        }

        fn create_network_provider(&mut self, network_type: Guid) -> VlcResult<BdaFilter> {
            Ok(BdaFilter {
                name: "Network Provider".into(),
                category: network_type,
                pins: vec![BdaPin {
                    name: "Antenna Out".into(),
                    direction: PinDirection::Output,
                    connected_to: None,
                }],
            })
        }

        fn enum_tuning_spaces(&self, network_type: Guid) -> VlcResult<Vec<TuningSpace>> {
            Ok(vec![TuningSpace {
                unique_name: "TestSpace".into(),
                network_type,
                system_type: DvbSystemType::Terrestrial,
                ..TuningSpace::default()
            }])
        }

        fn validate_tune_request(&self, _request: &TuneRequest) -> VlcResult<()> {
            Ok(())
        }

        fn list_category_filters(&self, category: Guid) -> VlcResult<Vec<BdaFilter>> {
            if category == KSCATEGORY_BDA_NETWORK_TUNER {
                Ok(vec![BdaFilter {
                    name: "TBS Tuner".into(),
                    category,
                    pins: vec![
                        BdaPin {
                            name: "Input0".into(),
                            direction: PinDirection::Input,
                            connected_to: None,
                        },
                        BdaPin {
                            name: "MPEG2 Transport".into(),
                            direction: PinDirection::Output,
                            connected_to: None,
                        },
                    ],
                }])
            } else if category == KSCATEGORY_BDA_RECEIVER_COMPONENT {
                Ok(vec![BdaFilter {
                    name: "BDA Capture".into(),
                    category,
                    pins: vec![
                        BdaPin {
                            name: "MPEG2 Transport In".into(),
                            direction: PinDirection::Input,
                            connected_to: None,
                        },
                        BdaPin {
                            name: "MPEG2 Transport Out".into(),
                            direction: PinDirection::Output,
                            connected_to: None,
                        },
                    ],
                }])
            } else if category == KSCATEGORY_BDA_TRANSPORT_INFORMATION {
                Ok(vec![BdaFilter {
                    name: "BDA MPEG2 Transport Information Filter".into(),
                    category,
                    pins: vec![BdaPin {
                        name: "IB Input".into(),
                        direction: PinDirection::Input,
                        connected_to: None,
                    }],
                }])
            } else {
                Ok(Vec::new())
            }
        }

        fn add_filter(&mut self, filter: &BdaFilter) -> VlcResult<()> {
            self.filters_added.push(filter.name.clone());
            Ok(())
        }

        fn remove_filter(&mut self, filter_name: &str) -> VlcResult<()> {
            self.filters_added.retain(|f| f != filter_name);
            Ok(())
        }

        fn connect_pins(
            &mut self,
            _upstream_filter: &str,
            _upstream_pin: &str,
            _downstream_filter: &str,
            _downstream_pin: &str,
            _media_type: Option<GrabberMediaType>,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn set_tbs_plp_property(
            &mut self,
            _tuner_filter: &str,
            plp_info: &TbsPlpInfo,
        ) -> VlcResult<()> {
            self.tbs_plp_set = Some(plp_info.plp_id);
            Ok(())
        }

        fn run_graph(&mut self) -> VlcResult<FilterState> {
            self.running = true;
            Ok(FilterState::Running)
        }

        fn get_graph_state(&mut self, _timeout_ms: u32) -> VlcResult<FilterState> {
            Ok(if self.running {
                FilterState::Running
            } else {
                FilterState::Stopped
            })
        }

        fn stop_when_ready(&mut self) -> VlcResult<()> {
            self.running = false;
            Ok(())
        }

        fn get_signal_strength(&self) -> VlcResult<i64> {
            Ok(self.signal_strength)
        }

        fn register_rot(&mut self) -> VlcResult<u32> {
            self.rot_cookie = 42;
            Ok(self.rot_cookie)
        }

        fn deregister_rot(&mut self, _cookie: u32) {
            self.rot_cookie = 0;
        }
    }

    #[test]
    fn parse_dvb_parameters_match_upstream() {
        assert_eq!(dvb_parse_modulation("64QAM"), ModulationType::Qam64);
        assert_eq!(dvb_parse_modulation("QPSK"), ModulationType::NotSet);

        assert_eq!(dvb_parse_fec(vlc_fec(3, 4)), BinaryConvolutionCodeRate::Rate3_4);
        assert_eq!(dvb_parse_fec(VLC_FEC_AUTO), BinaryConvolutionCodeRate::NotSet);

        assert_eq!(dvb_parse_guard(vlc_guard(1, 16)), GuardInterval::Guard1_16);
        assert_eq!(dvb_parse_transmission(8), TransmissionMode::Mode8K);
        assert_eq!(dvb_parse_hierarchy(2), HierarchyAlpha::Alpha2);
        assert_eq!(dvb_parse_polarization('V'), Polarisation::LinearV);
        assert_eq!(dvb_parse_inversion(-1), SpectralInversion::Automatic);
    }

    #[test]
    fn network_type_enumeration_and_system_bits() {
        let mut clsid = CLSID_NULL;
        let mut visited = Vec::new();
        while BdaGraph::get_next_network_type(&mut clsid).is_ok() {
            visited.push(BdaGraph::get_system(&clsid));
        }
        assert_eq!(
            visited,
            vec![
                DTV_DELIVERY_DVB_C,
                DTV_DELIVERY_DVB_T,
                DTV_DELIVERY_DVB_S,
                DTV_DELIVERY_ATSC,
            ]
        );
        assert!(clsid.is_null());
        assert_eq!(
            BdaGraph::get_system(&CLSID_DIGITAL_CABLE_NETWORK_TYPE),
            DTV_DELIVERY_CQAM
        );
    }

    #[test]
    fn bda_output_fifo_partial_reads_and_timeout() {
        let out = BdaOutput::new();
        assert_eq!(out.pop(&mut [0u8; 4], 0), Err(VlcError::Timeout));

        out.push(vec![1, 2, 3, 4]);
        out.push(vec![5, 6]);
        assert_eq!(out.buffered_bytes(), 6);

        let mut buf = [0u8; 3];
        assert_eq!(out.pop(&mut buf, 0).unwrap(), 3);
        assert_eq!(buf, [1, 2, 3]);
        assert_eq!(out.buffered_bytes(), 3);

        let mut rest = [0u8; 5];
        assert_eq!(out.pop(&mut rest, 0).unwrap(), 3);
        assert_eq!(&rest[..3], &[4, 5, 6]);
        assert_eq!(out.buffered_bytes(), 0);
    }

    #[test]
    fn dvb_t2_tune_and_signal_strength_workflow() {
        let config = DvbConfig {
            adapter: 0,
            network_name: Some("TestSpace".into()),
            ..DvbConfig::default()
        };
        let mut dev = dvb_open_with_backend(config, Box::new(MockBdaBackend::new(8250)));

        let systems = dvb_enum_systems(&mut dev);
        assert_eq!(
            systems,
            DTV_DELIVERY_DVB_C | DTV_DELIVERY_DVB_T | DTV_DELIVERY_DVB_S | DTV_DELIVERY_ATSC
        );

        dvb_set_dvbt2(&mut dev, 474_000_000, "", vlc_fec(2, 3), 8, 8, vlc_guard(1, 8), 3)
            .unwrap();
        assert_eq!(dev.module.last_tbs_plp().map(|p| p.plp_id), Some(3));
        assert_eq!(
            dev.module
                .tune_request()
                .and_then(|r| r.locator.carrier_frequency_khz),
            Some(474_000)
        );
        // SetInversion on terrestrial must succeed without altering satellite state
        dvb_set_inversion(&mut dev, 1).unwrap();
        dvb_tune(&mut dev).unwrap();
        assert_eq!(dev.module.media_state(), FilterState::Running);
        assert!((dvb_get_signal_strength(&dev) - 82.5).abs() < 0.001);

        dev.module.sample_cb(false, &[0x47, 0x40, 0x00, 0x10]).unwrap();
        let mut ts_buf = [0u8; 4];
        assert_eq!(dvb_read(&dev, &mut ts_buf, 0).unwrap(), 4);
        assert_eq!(ts_buf[0], 0x47);

        dvb_close(dev);
    }

    #[test]
    fn dvbs_longitude_and_sec_cache() {
        let config = DvbConfig {
            longitude: -192,
            azimuth: 180,
            elevation: 35,
            network_id: 1,
            input_range: Some("10700-12750".into()),
            ..DvbConfig::default()
        };
        let mut dev = dvb_open_with_backend(config, Box::new(MockBdaBackend::new(-1)));
        dvb_set_dvbs(&mut dev, 11_720_000, 27_500, vlc_fec(3, 4)).unwrap();
        dvb_set_sec(&mut dev, 11_720_000, 'H', 9_750_000, 10_600_000, 11_700_000).unwrap();

        let req = dev.module.tune_request().unwrap();
        assert_eq!(req.locator.carrier_frequency_khz, Some(11_720));
        assert_eq!(req.locator.polarisation, Polarisation::LinearH);
        assert!(req.locator.west_position);
        assert_eq!(req.locator.orbital_position, Some(192));
        assert_eq!(dvb_get_signal_strength(&dev), -1.0);
        assert_eq!(dvb_get_snr(&dev), 0.0);
    }
}
