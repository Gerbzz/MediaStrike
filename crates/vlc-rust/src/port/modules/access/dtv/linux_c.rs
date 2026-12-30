//! Pure-Rust port of `videolan/vlc` `modules/access/dtv/linux.c` (Linux DVB API v5).
//!
//! Upstream provenance:
//! - Source file: `modules/access/dtv/linux.c` (and shared types/constants from `modules/access/dtv/dtv.h`)
//! - Original copyright: Copyright © 2011 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides a 100% safe, self-contained pure-Rust implementation of the
//! Linux DVB API v5 frontend, demuxer, DVR, DiSEqC, and EN 50221 CAM orchestration logic.
//! Kernel device-node interactions (`open`/`close`/`read`/`poll`/`ioctl`) are abstracted
//! behind [`DvbBackend`] so all protocol state machines, property builders, LNB/DiSEqC
//! calculations, PID table management, and delivery-system probing run portably and
//! deterministically without `unsafe` or FFI dependencies.

use std::collections::VecDeque;

use crate::prelude::{VlcError, VlcResult, VlcTick, vlc_tick_from_ms};

/// Compiled Linux DVB user-space API major version assumed by this port (`DVB_API_VERSION`).
pub const DVB_API_VERSION: u16 = 5;
/// Compiled Linux DVB user-space API minor version assumed by this port (`DVB_API_VERSION_MINOR`).
pub const DVB_API_VERSION_MINOR: u16 = 11;

/// Maximum number of properties in a single `FE_SET_PROPERTY` / `FE_GET_PROPERTY` call (`DTV_IOCTL_MAX_MSGS`).
pub const DTV_IOCTL_MAX_MSGS: usize = 64;

/// Maximum simultaneously filtered PIDs in non-budget (hardware demux) mode (`MAX_PIDS`).
pub const MAX_PIDS: usize = 256;

/// Default demux ring-buffer size requested via `DMX_SET_BUFFER_SIZE` (`1 << 20` = 1 MiB).
pub const DMX_DEFAULT_BUFFER_SIZE: u32 = 1 << 20;

/// Wildcard PID used to capture the full transport stream in budget mode.
pub const DVB_BUDGET_FULL_TS_PID: u16 = 0x2000;

/// Program Association Table PID used when opening the tap in non-budget mode.
pub const DVB_PAT_PID: u16 = 0x0000;

/// Checks whether the assumed Linux DVB API version is at least `5.<minor>` (`DVBv5(minor)`).
pub const fn dvb_v5(minor: u16) -> bool {
    DVB_API_VERSION > 5 || (DVB_API_VERSION == 5 && DVB_API_VERSION_MINOR >= minor)
}

/// Encodes a forward error correction fraction (`VLC_FEC(a, b)`).
pub const fn vlc_fec(a: u32, b: u32) -> u32 {
    (a << 16) | b
}

/// Automatic FEC selection sentinel (`VLC_FEC_AUTO`).
pub const VLC_FEC_AUTO: u32 = 0xFFFF_FFFF;

/// Encodes a guard interval fraction (`VLC_GUARD(a, b)`).
pub const fn vlc_guard(a: u32, b: u32) -> u32 {
    (a << 16) | b
}

/// Automatic guard interval selection sentinel (`VLC_GUARD_AUTO`).
pub const VLC_GUARD_AUTO: u32 = 0xFFFF_FFFF;

/// Digital TV delivery system bitmask flags (`dtv_delivery_t` from `dtv.h`).
pub mod dtv_delivery {
    pub const NONE: u32 = 0x0000_0000;
    pub const ATSC: u32 = 0x0000_0001;
    pub const CQAM: u32 = 0x0000_0002;

    pub const DVB_C: u32 = 0x0000_0010;
    pub const DVB_C2: u32 = 0x0000_0020;
    pub const DVB_S: u32 = 0x0000_0040;
    pub const DVB_S2: u32 = 0x0000_0080;
    pub const DVB_T: u32 = 0x0000_0100;
    pub const DVB_T2: u32 = 0x0000_0200;

    pub const ISDB_C: u32 = 0x0000_1000;
    pub const ISDB_S: u32 = 0x0000_2000;
    pub const ISDB_T: u32 = 0x0000_4000;

    pub const GROUP_G2: u32 = DVB_C2 | DVB_T2 | DVB_S2;
    pub const GROUP_SAT: u32 = DVB_S | DVB_S2 | ISDB_S;
    pub const GROUP_CABLE: u32 = DVB_C | DVB_C2 | CQAM | ISDB_C;
    pub const GROUP_TERRES: u32 = DVB_T | DVB_T2 | ATSC | ISDB_T;
}

/// Linux DVB frontend status flags (`fe_status_t`).
pub mod fe_status {
    pub const NONE: u32 = 0x00;
    pub const HAS_SIGNAL: u32 = 0x01;
    pub const HAS_CARRIER: u32 = 0x02;
    pub const HAS_VITERBI: u32 = 0x04;
    pub const HAS_SYNC: u32 = 0x08;
    pub const HAS_LOCK: u32 = 0x10;
    pub const TIMEDOUT: u32 = 0x20;
    pub const REINIT: u32 = 0x40;
}

/// Linux DVB frontend capability flags (`fe_caps_t`).
pub mod fe_caps {
    pub const FE_CAN_QAM_AUTO: u32 = 0x0002_0000;
    pub const FE_CAN_2G_MODULATION: u32 = 0x1000_0000;
}

/// Linux DVB legacy frontend type (`fe_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum FeType {
    Qpsk = 0,
    Qam = 1,
    Ofdm = 2,
    Atsc = 3,
}

/// Linux DVB modulation enum (`fe_modulation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum FeModulation {
    Qpsk = 0,
    Qam16 = 1,
    Qam32 = 2,
    Qam64 = 3,
    Qam128 = 4,
    Qam256 = 5,
    QamAuto = 6,
    Vsb8 = 7,
    Vsb16 = 8,
    Psk8 = 9,
    Apsk16 = 10,
    Apsk32 = 11,
    Dqpsk = 12,
    Qam4Nr = 13,
}

/// Linux DVB inner FEC code rate enum (`fe_code_rate_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum FeCodeRate {
    None = 0,
    Fec1_2 = 1,
    Fec2_3 = 2,
    Fec3_4 = 3,
    Fec4_5 = 4,
    Fec5_6 = 5,
    Fec6_7 = 6,
    Fec7_8 = 7,
    Fec8_9 = 8,
    Auto = 9,
    Fec3_5 = 10,
    Fec9_10 = 11,
    Fec2_5 = 12,
}

/// Linux DVB spectral inversion (`fe_spectral_inversion_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum FeInversion {
    Off = 0,
    On = 1,
    Auto = 2,
}

/// Linux DVB SEC voltage (`fe_sec_voltage_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum SecVoltage {
    Voltage13 = 0,
    Voltage18 = 1,
    Off = 2,
}

/// Linux DVB SEC continuous tone mode (`fe_sec_tone_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum SecToneMode {
    On = 0,
    Off = 1,
}

/// Linux DVB Mini-DiSEqC tone burst (`fe_sec_mini_cmd_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum SecMiniCmd {
    A = 0,
    B = 1,
}

/// Linux DVB-S2 pilot mode (`fe_pilot_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum FePilot {
    On = 0,
    Off = 1,
    Auto = 2,
}

/// Linux DVB-S2 rolloff factor (`fe_rolloff_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum FeRolloff {
    Rolloff35 = 0,
    Rolloff20 = 1,
    Rolloff25 = 2,
    Auto = 3,
}

/// Linux DVB OFDM transmit mode (`fe_transmit_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum FeTransmitMode {
    Mode2k = 0,
    Mode8k = 1,
    Auto = 2,
    Mode4k = 3,
    Mode1k = 4,
    Mode16k = 5,
    Mode32k = 6,
}

/// Linux DVB OFDM guard interval (`fe_guard_interval_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum FeGuardInterval {
    Guard1_32 = 0,
    Guard1_16 = 1,
    Guard1_8 = 2,
    Guard1_4 = 3,
    Auto = 4,
    Guard1_128 = 5,
    Guard19_128 = 6,
    Guard19_256 = 7,
}

/// Linux DVB-T hierarchy (`fe_hierarchy_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum FeHierarchy {
    None = 0,
    Hierarchy1 = 1,
    Hierarchy2 = 2,
    Hierarchy4 = 3,
    Auto = 4,
}

/// Linux DVB delivery system identifiers (`fe_delivery_system_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum FeDeliverySystem {
    Undefined = 0,
    DvbcAnnexA = 1,
    DvbcAnnexB = 2,
    Dvbt = 3,
    Dss = 4,
    Dvbs = 5,
    Dvbs2 = 6,
    Dvbh = 7,
    Isdbt = 8,
    Isdbs = 9,
    Isdbc = 10,
    Atsc = 11,
    Atscmh = 12,
    Dtmb = 13,
    Cmmb = 14,
    Dab = 15,
    Dvbt2 = 16,
    Turbo = 17,
    DvbcAnnexC = 18,
}

/// Linux DVB API v5 property commands (`DTV_*`).
pub mod dtv_cmd {
    pub const UNDEFINED: u32 = 0;
    pub const TUNE: u32 = 1;
    pub const CLEAR: u32 = 2;
    pub const FREQUENCY: u32 = 3;
    pub const MODULATION: u32 = 4;
    pub const BANDWIDTH_HZ: u32 = 5;
    pub const INVERSION: u32 = 6;
    pub const DISEQC_MASTER: u32 = 7;
    pub const SYMBOL_RATE: u32 = 8;
    pub const INNER_FEC: u32 = 9;
    pub const VOLTAGE: u32 = 10;
    pub const TONE: u32 = 11;
    pub const PILOT: u32 = 12;
    pub const ROLLOFF: u32 = 13;
    pub const DISEQC_SLAVE_REPLY: u32 = 14;
    pub const DELIVERY_SYSTEM: u32 = 17;

    pub const ISDBT_PARTIAL_RECEPTION: u32 = 18;
    pub const ISDBT_SOUND_BROADCASTING: u32 = 19;
    pub const ISDBT_SB_SUBCHANNEL_ID: u32 = 20;
    pub const ISDBT_SB_SEGMENT_IDX: u32 = 21;
    pub const ISDBT_SB_SEGMENT_COUNT: u32 = 22;
    pub const ISDBT_LAYER_ENABLED: u32 = 23;
    pub const ISDBT_LAYERA_FEC: u32 = 24;
    pub const ISDBT_LAYERA_MODULATION: u32 = 25;
    pub const ISDBT_LAYERA_SEGMENT_COUNT: u32 = 26;
    pub const ISDBT_LAYERA_TIME_INTERLEAVING: u32 = 27;
    pub const ISDBT_LAYERB_FEC: u32 = 28;
    pub const ISDBT_LAYERB_MODULATION: u32 = 29;
    pub const ISDBT_LAYERB_SEGMENT_COUNT: u32 = 30;
    pub const ISDBT_LAYERB_TIME_INTERLEAVING: u32 = 31;
    pub const ISDBT_LAYERC_FEC: u32 = 32;
    pub const ISDBT_LAYERC_MODULATION: u32 = 33;
    pub const ISDBT_LAYERC_SEGMENT_COUNT: u32 = 34;
    pub const ISDBT_LAYERC_TIME_INTERLEAVING: u32 = 35;

    pub const API_VERSION: u32 = 36;
    pub const CODE_RATE_HP: u32 = 37;
    pub const CODE_RATE_LP: u32 = 38;
    pub const GUARD_INTERVAL: u32 = 39;
    pub const TRANSMISSION_MODE: u32 = 40;
    pub const HIERARCHY: u32 = 41;

    pub const ISDBS_TS_ID: u32 = 42;
    pub const DVBT2_PLP_ID: u32 = 43;
    pub const STREAM_ID: u32 = 42;
    pub const ENUM_DELSYS: u32 = 44;
}

/// Linux DVB demux constants (`linux/dvb/dmx.h`).
pub mod dmx {
    pub const DMX_IN_FRONTEND: u32 = 0;
    pub const DMX_OUT_TS_TAP: u32 = 2;
    pub const DMX_OUT_TSDEMUX_TAP: u32 = 4;
    pub const DMX_PES_OTHER: u32 = 20;
    pub const DMX_IMMEDIATE_START: u32 = 4;
}

/// Parameters for `DMX_SET_PES_FILTER` (`struct dmx_pes_filter_params`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DmxPesFilterParams {
    pub pid: u16,
    pub input: u32,
    pub output: u32,
    pub pes_type: u32,
    pub flags: u32,
}

/// Single DVBv5 property (`struct dtv_property`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DtvProperty {
    pub cmd: u32,
    pub data: u32,
    pub buffer: Vec<u8>,
}

impl DtvProperty {
    pub fn new(cmd: u32, data: u32) -> Self {
        Self {
            cmd,
            data,
            buffer: Vec::new(),
        }
    }
}

/// Frontend information (`struct dvb_frontend_info`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbFrontendInfo {
    pub name: String,
    pub fe_type: FeType,
    pub frequency_min: u32,
    pub frequency_max: u32,
    pub frequency_stepsize: u32,
    pub frequency_tolerance: u32,
    pub symbol_rate_min: u32,
    pub symbol_rate_max: u32,
    pub symbol_rate_tolerance: u32,
    pub caps: u32,
}

impl Default for DvbFrontendInfo {
    fn default() -> Self {
        Self {
            name: String::new(),
            fe_type: FeType::Ofdm,
            frequency_min: 0,
            frequency_max: 0,
            frequency_stepsize: 0,
            frequency_tolerance: 0,
            symbol_rate_min: 0,
            symbol_rate_max: 0,
            symbol_rate_tolerance: 0,
            caps: 0,
        }
    }
}

/// Frontend event returned by `FE_GET_EVENT` (`struct dvb_frontend_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbFrontendEvent {
    pub status: u32,
}

/// DiSEqC master command frame (`struct dvb_diseqc_master_cmd`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbDiseqcMasterCmd {
    pub msg: [u8; 6],
    pub msg_len: u8,
}

/// Range capability bounds for frequency or symbol rate.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbRangeCaps {
    pub min: u32,
    pub max: u32,
    pub step: u32,
}

/// Frontend hardware capabilities (`dvb_device_caps_t` from `dtv.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbDeviceCaps {
    pub frequency: DvbRangeCaps,
    pub symbolrate: DvbRangeCaps,
    pub b_can_cam_auto: bool,
}

/// ISDB-T hierarchical transmission layer parameters (`isdbt_layer_t` from `dtv.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IsdbtLayer {
    pub modulation: Option<String>,
    pub code_rate: u32,
    pub segment_count: u8,
    pub time_interleaving: u8,
}

/// Lightweight EN 50221 CA PMT descriptor passed to [`DvbDevice::set_ca_pmt`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct En50221CapmtInfo {
    pub program_number: u16,
    pub version: u8,
    pub raw_pmt: Vec<u8>,
}

/// Runtime VLC configuration values consumed by `linux.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbConfig {
    /// `dvb-adapter` (default `0`).
    pub adapter: u8,
    /// `dvb-device` (default `0`).
    pub device: u8,
    /// `dvb-budget-mode` (default `false`).
    pub budget_mode: bool,
    /// `dvb-high-voltage` (default `false`).
    pub high_voltage: bool,
    /// `dvb-tone`: `-1` = auto, `0` = off, `1` = on (default `-1`).
    pub tone: i32,
    /// `dvb-satno` (1-based DiSEqC committed switch port, `0` = disabled).
    pub satno: u32,
    /// `dvb-uncommitted` (1-based DiSEqC 1.1 uncommitted switch port, `0` = disabled).
    pub uncommitted: u32,
}

impl Default for DvbConfig {
    fn default() -> Self {
        Self {
            adapter: 0,
            device: 0,
            budget_mode: false,
            high_voltage: false,
            tone: -1,
            satno: 0,
            uncommitted: 0,
        }
    }
}

/// Log severity mirroring VLC's `msg_Err`, `msg_Warn`, `msg_Info`, `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DvbLogLevel {
    Error,
    Warn,
    Info,
    Debug,
}

/// Recorded log message from DVB operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbLogEntry {
    pub level: DvbLogLevel,
    pub message: String,
}

/// Opaque handle representing an opened adapter directory or device node.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DvbNodeHandle(pub usize);

/// Poll readiness flags returned by [`DvbBackend::poll_nodes`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbPollResult {
    pub demux_ready: bool,
    pub frontend_event_ready: bool,
}

/// Outcome of [`DvbDevice::read`] matching `dvb_read()` return semantics in `linux.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DvbReadStatus {
    /// Read `n` bytes of Transport Stream data into the caller's buffer.
    Data(usize),
    /// No data available yet (`EAGAIN` / poll timeout / frontend overflow).
    Again,
    /// End-of-stream or fatal demux/frontend I/O error (`0` in C `dvb_read`).
    Eof,
}

/// Error kind from backend operations distinguishing `EAGAIN`/`EOVERFLOW` from generic I/O failures.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DvbBackendError {
    Again,
    Interrupted,
    Overflow,
    Io(String),
}

impl From<DvbBackendError> for VlcError {
    fn from(err: DvbBackendError) -> Self {
        match err {
            DvbBackendError::Again => VlcError::Timeout,
            DvbBackendError::Interrupted => VlcError::Io("interrupted".to_string()),
            DvbBackendError::Overflow => VlcError::Io("buffer overflow".to_string()),
            DvbBackendError::Io(msg) => VlcError::Io(msg),
        }
    }
}

/// Abstraction over Linux `/dev/dvb/adapter<N>/*` kernel nodes, `ioctl`, `poll`, and CAM.
///
/// Implementing this trait lets callers plug in either a native Linux ioctl wrapper or
/// an in-memory/simulated DVB frontend without any `unsafe` code in this module.
pub trait DvbBackend {
    fn open_adapter_dir(&mut self, adapter: u8) -> Result<DvbNodeHandle, DvbBackendError>;
    fn open_node(
        &mut self,
        dir: DvbNodeHandle,
        node_type: &str,
        device: u8,
        read_write: bool,
    ) -> Result<DvbNodeHandle, DvbBackendError>;
    fn close_node(&mut self, handle: DvbNodeHandle);

    fn dmx_set_buffer_size(&mut self, demux: DvbNodeHandle, size: u32) -> Result<(), DvbBackendError>;
    fn dmx_set_pes_filter(
        &mut self,
        demux: DvbNodeHandle,
        params: &DmxPesFilterParams,
    ) -> Result<(), DvbBackendError>;

    fn poll_nodes(
        &mut self,
        demux: DvbNodeHandle,
        frontend: Option<DvbNodeHandle>,
        timeout_ms: i32,
    ) -> Result<DvbPollResult, DvbBackendError>;
    fn read_demux(&mut self, demux: DvbNodeHandle, buf: &mut [u8]) -> Result<usize, DvbBackendError>;

    fn fe_get_event(&mut self, frontend: DvbNodeHandle) -> Result<DvbFrontendEvent, DvbBackendError>;
    fn fe_get_property(
        &mut self,
        frontend: DvbNodeHandle,
        props: &mut [DtvProperty],
    ) -> Result<(), DvbBackendError>;
    fn fe_set_property(
        &mut self,
        frontend: DvbNodeHandle,
        props: &[DtvProperty],
    ) -> Result<(), DvbBackendError>;
    fn fe_get_info(&mut self, frontend: DvbNodeHandle) -> Result<DvbFrontendInfo, DvbBackendError>;
    fn fe_read_signal_strength(&mut self, frontend: DvbNodeHandle) -> Result<u16, DvbBackendError>;
    fn fe_read_snr(&mut self, frontend: DvbNodeHandle) -> Result<u16, DvbBackendError>;
    fn fe_enable_high_lnb_voltage(
        &mut self,
        frontend: DvbNodeHandle,
        enable: bool,
    ) -> Result<(), DvbBackendError>;
    fn fe_diseqc_send_master_cmd(
        &mut self,
        frontend: DvbNodeHandle,
        cmd: &DvbDiseqcMasterCmd,
    ) -> Result<(), DvbBackendError>;
    fn fe_diseqc_send_burst(
        &mut self,
        frontend: DvbNodeHandle,
        burst: SecMiniCmd,
    ) -> Result<(), DvbBackendError>;

    fn cam_init(&mut self, ca: DvbNodeHandle) -> Result<DvbNodeHandle, DvbBackendError>;
    fn cam_poll(&mut self, cam: DvbNodeHandle);
    fn cam_set_ca_pmt(&mut self, cam: DvbNodeHandle, capmt: &En50221CapmtInfo);
    fn cam_end(&mut self, cam: DvbNodeHandle);

    fn sleep_tick(&mut self, duration: VlcTick);
}

/// Maps a VLC modulation string (e.g. `"64QAM"`, `"8VSB"`, `"QPSK"`) to a Linux DVB
/// `FeModulation` discriminant, returning `def` if `str_opt` is `None` or unrecognized.
pub fn dvb_parse_modulation(str_opt: Option<&str>, def: u32) -> u32 {
    // Sorted lexicographically by key (matching `bsearch` table in `linux.c`).
    const MODS: &[(&str, u32)] = &[
        ("128QAM", FeModulation::Qam128 as u32),
        ("16APSK", FeModulation::Apsk16 as u32),
        ("16QAM", FeModulation::Qam16 as u32),
        ("16VSB", FeModulation::Vsb16 as u32),
        ("256QAM", FeModulation::Qam256 as u32),
        ("32APSK", FeModulation::Apsk32 as u32),
        ("32QAM", FeModulation::Qam32 as u32),
        ("64QAM", FeModulation::Qam64 as u32),
        ("8PSK", FeModulation::Psk8 as u32),
        ("8VSB", FeModulation::Vsb8 as u32),
        ("DQPSK", FeModulation::Dqpsk as u32),
        ("QAM", FeModulation::QamAuto as u32),
        ("QPSK", FeModulation::Qpsk as u32),
    ];

    match str_opt {
        Some(s) => match MODS.binary_search_by_key(&s, |&(k, _)| k) {
            Ok(idx) => MODS[idx].1,
            Err(_) => def,
        },
        None => def,
    }
}

/// Maps a VLC FEC code (`0`, `vlc_fec(a, b)`, or `VLC_FEC_AUTO`) to Linux `FeCodeRate`.
pub fn dvb_parse_fec(fec: u32) -> u32 {
    const RATES: &[(u32, u32)] = &[
        (0, FeCodeRate::None as u32),
        (vlc_fec(1, 2), FeCodeRate::Fec1_2 as u32),
        (vlc_fec(2, 3), FeCodeRate::Fec2_3 as u32),
        (vlc_fec(3, 4), FeCodeRate::Fec3_4 as u32),
        (vlc_fec(3, 5), FeCodeRate::Fec3_5 as u32),
        (vlc_fec(4, 5), FeCodeRate::Fec4_5 as u32),
        (vlc_fec(5, 6), FeCodeRate::Fec5_6 as u32),
        (vlc_fec(6, 7), FeCodeRate::Fec6_7 as u32),
        (vlc_fec(7, 8), FeCodeRate::Fec7_8 as u32),
        (vlc_fec(8, 9), FeCodeRate::Fec8_9 as u32),
        (vlc_fec(9, 10), FeCodeRate::Fec9_10 as u32),
        (VLC_FEC_AUTO, FeCodeRate::Auto as u32),
    ];

    match RATES.binary_search_by_key(&fec, |&(k, _)| k) {
        Ok(idx) => RATES[idx].1,
        Err(_) => FeCodeRate::Auto as u32,
    }
}

/// Maps a polarization character (`'H'`, `'L'`, `'R'`, `'V'`, or `'\0'`) to `SecVoltage`.
pub fn dvb_parse_polarization(pol: char) -> u32 {
    match pol {
        'H' | 'L' => SecVoltage::Voltage18 as u32,
        'R' | 'V' => SecVoltage::Voltage13 as u32,
        _ => SecVoltage::Off as u32,
    }
}

/// Maps VLC bandwidth integer (MHz, with `2` representing 1.712 MHz) to Hz (`dvb_parse_bandwidth`).
pub const fn dvb_parse_bandwidth(mhz: u32) -> u32 {
    match mhz {
        2 => 1_712_000,
        other => other.saturating_mul(1_000_000),
    }
}

/// Maps VLC transmission mode integer (`-1`, `1`, `2`, `4`, `8`, `16`, `32`) to `FeTransmitMode`.
pub fn dvb_parse_transmit_mode(mode: i32) -> u32 {
    match mode {
        -1 => FeTransmitMode::Auto as u32,
        1 if dvb_v5(3) => FeTransmitMode::Mode1k as u32,
        2 => FeTransmitMode::Mode2k as u32,
        4 => FeTransmitMode::Mode4k as u32,
        8 => FeTransmitMode::Mode8k as u32,
        16 if dvb_v5(3) => FeTransmitMode::Mode16k as u32,
        32 if dvb_v5(3) => FeTransmitMode::Mode32k as u32,
        _ => FeTransmitMode::Auto as u32,
    }
}

/// Maps VLC guard interval (`vlc_guard(a, b)` or `VLC_GUARD_AUTO`) to `FeGuardInterval`.
pub fn dvb_parse_guard(guard: u32) -> u32 {
    if guard == vlc_guard(1, 4) {
        FeGuardInterval::Guard1_4 as u32
    } else if guard == vlc_guard(1, 8) {
        FeGuardInterval::Guard1_8 as u32
    } else if guard == vlc_guard(1, 16) {
        FeGuardInterval::Guard1_16 as u32
    } else if guard == vlc_guard(1, 32) {
        FeGuardInterval::Guard1_32 as u32
    } else if dvb_v5(3) && guard == vlc_guard(1, 128) {
        FeGuardInterval::Guard1_128 as u32
    } else if dvb_v5(3) && guard == vlc_guard(19, 128) {
        FeGuardInterval::Guard19_128 as u32
    } else if dvb_v5(3) && guard == vlc_guard(19, 256) {
        FeGuardInterval::Guard19_256 as u32
    } else {
        FeGuardInterval::Auto as u32
    }
}

/// Maps VLC hierarchy (`-1`, `0`, `1`, `2`, `4`) to `FeHierarchy`.
pub fn dvb_parse_hierarchy(hierarchy: i32) -> u32 {
    match hierarchy {
        0 => FeHierarchy::None as u32,
        1 => FeHierarchy::Hierarchy1 as u32,
        2 => FeHierarchy::Hierarchy2 as u32,
        4 => FeHierarchy::Hierarchy4 as u32,
        _ => FeHierarchy::Auto as u32,
    }
}

/// Looks up default LNB local oscillator frequencies `(low_khz, high_khz)` for a downlink
/// frequency in kHz (matching the Ku, C-high, C-low, S, and L band table in `dvb_set_sec`).
pub fn dvb_lookup_lnb_band(freq_khz: u32) -> Option<(u32, u32)> {
    const BANDS: &[(u32, u32, u32, u32)] = &[
        (10_700, 13_250, 9_750, 10_600), // Ku band
        (4_500, 4_800, 5_950, 0),        // C band (high)
        (3_400, 4_200, 5_150, 0),        // C band (low)
        (2_500, 2_700, 3_650, 0),        // S band
        (950, 2_150, 0, 0),              // adjusted IF (L band)
    ];

    let mhz = freq_khz / 1000;
    for &(min_mhz, max_mhz, low_mhz, high_mhz) in BANDS {
        if mhz >= min_mhz && mhz <= max_mhz {
            return Some((low_mhz * 1000, high_mhz * 1000));
        }
    }
    None
}

/// Builds a 4-byte DiSEqC 1.0 committed (`0x38`) or 1.1 uncommitted (`0x39`) master command.
pub fn build_diseqc_cmd(
    command: u8,
    port_zero_based: u32,
    high_voltage: bool,
    tone_on: bool,
    repeated: bool,
) -> DvbDiseqcMasterCmd {
    let framing = if repeated { 0xE1 } else { 0xE0 };
    let port = (port_zero_based & 0x3) as u8;
    let byte3 = 0xF0
        | (port << 2)
        | (u8::from(high_voltage) << 1)
        | u8::from(tone_on);
    DvbDiseqcMasterCmd {
        msg: [framing, 0x10, command, byte3, 0, 0],
        msg_len: 4,
    }
}

/// Maps a Linux `FeDeliverySystem` discriminant (`DTV_ENUM_DELSYS` byte) to a `dtv_delivery` flag.
pub fn map_delsys_to_delivery_mask(sys: u32) -> u32 {
    match sys {
        x if x == FeDeliverySystem::DvbcAnnexA as u32 => dtv_delivery::DVB_C,
        x if x == FeDeliverySystem::DvbcAnnexB as u32 => dtv_delivery::CQAM,
        x if x == FeDeliverySystem::Dvbt as u32 => dtv_delivery::DVB_T,
        x if x == FeDeliverySystem::Dvbs as u32 => dtv_delivery::DVB_S,
        x if x == FeDeliverySystem::Dvbs2 as u32 => dtv_delivery::DVB_S2,
        x if x == FeDeliverySystem::Isdbt as u32 => dtv_delivery::ISDB_T,
        x if x == FeDeliverySystem::Isdbs as u32 => dtv_delivery::ISDB_S,
        x if x == FeDeliverySystem::Isdbc as u32 => dtv_delivery::ISDB_C,
        x if x == FeDeliverySystem::Atsc as u32 => dtv_delivery::ATSC,
        x if x == FeDeliverySystem::Dvbt2 as u32 => dtv_delivery::DVB_T2,
        x if x == FeDeliverySystem::DvbcAnnexC as u32 => dtv_delivery::ISDB_C,
        _ => dtv_delivery::NONE,
    }
}

/// Maps legacy `DvbFrontendInfo` (`FE_GET_INFO`) to a `dtv_delivery` bitmask.
pub fn map_frontend_info_to_systems(info: &DvbFrontendInfo) -> u32 {
    let mut systems = match info.fe_type {
        FeType::Qpsk => dtv_delivery::DVB_S,
        FeType::Qam => dtv_delivery::DVB_C,
        FeType::Ofdm => dtv_delivery::DVB_T,
        FeType::Atsc => dtv_delivery::ATSC | dtv_delivery::CQAM,
    };

    match info.fe_type {
        FeType::Qpsk | FeType::Qam | FeType::Ofdm => {
            if (info.caps & fe_caps::FE_CAN_2G_MODULATION) != 0 {
                systems |= systems << 1;
            }
        }
        FeType::Atsc => {}
    }

    if info.fe_type == FeType::Ofdm {
        systems |= dtv_delivery::ISDB_T;
    }

    systems
}

/// Active PID filter entry for non-budget mode (`d->pids[i]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct PidFilterSlot {
    handle: DvbNodeHandle,
    pid: u16,
}

/// Safe Rust representation of `struct dvb_device` from `modules/access/dtv/linux.c`.
pub struct DvbDevice<B: DvbBackend> {
    backend: B,
    config: DvbConfig,
    dir: DvbNodeHandle,
    demux: DvbNodeHandle,
    frontend: Option<DvbNodeHandle>,
    pids: Vec<Option<PidFilterSlot>>,
    cam: Option<DvbNodeHandle>,
    logs: Vec<DvbLogEntry>,
    closed: bool,
}

impl<B: DvbBackend> DvbDevice<B> {
    /// Opens the DVB adapter, demux/DVR node, and optional EN 50221 CAM (`dvb_open`).
    pub fn open(mut backend: B, config: DvbConfig) -> VlcResult<Self> {
        let mut logs = Vec::new();
        let dir = backend.open_adapter_dir(config.adapter).map_err(|e| {
            let msg = format!("cannot access adapter {}: {:?}", config.adapter, e);
            logs.push(DvbLogEntry {
                level: DvbLogLevel::Error,
                message: msg.clone(),
            });
            VlcError::Io(msg)
        })?;

        let mut pids = vec![None; MAX_PIDS];
        let demux = if config.budget_mode {
            let demux = match backend.open_node(dir, "demux", config.device, false) {
                Ok(h) => h,
                Err(e) => {
                    backend.close_node(dir);
                    return Err(VlcError::Io(format!(
                        "cannot access demultiplexer: {:?}",
                        e
                    )));
                }
            };

            if let Err(e) = backend.dmx_set_buffer_size(demux, DMX_DEFAULT_BUFFER_SIZE) {
                logs.push(DvbLogEntry {
                    level: DvbLogLevel::Warn,
                    message: format!("cannot expand demultiplexing buffer: {:?}", e),
                });
            }

            let param = DmxPesFilterParams {
                pid: DVB_BUDGET_FULL_TS_PID,
                input: dmx::DMX_IN_FRONTEND,
                output: dmx::DMX_OUT_TSDEMUX_TAP,
                pes_type: dmx::DMX_PES_OTHER,
                flags: dmx::DMX_IMMEDIATE_START,
            };
            if let Err(e) = backend.dmx_set_pes_filter(demux, &param) {
                backend.close_node(demux);
                backend.close_node(dir);
                return Err(VlcError::Io(format!(
                    "cannot setup TS demultiplexer: {:?}",
                    e
                )));
            }
            demux
        } else {
            pids.fill(None);
            match backend.open_node(dir, "dvr", config.device, false) {
                Ok(h) => h,
                Err(e) => {
                    backend.close_node(dir);
                    return Err(VlcError::Io(format!("cannot access DVR: {:?}", e)));
                }
            }
        };

        let cam = match backend.open_node(dir, "ca", config.device, true) {
            Ok(ca) => match backend.cam_init(ca) {
                Ok(cam_handle) => Some(cam_handle),
                Err(_) => {
                    backend.close_node(ca);
                    None
                }
            },
            Err(e) => {
                logs.push(DvbLogEntry {
                    level: DvbLogLevel::Debug,
                    message: format!("conditional access module not available: {:?}", e),
                });
                None
            }
        };

        Ok(Self {
            backend,
            config,
            dir,
            demux,
            frontend: None,
            pids,
            cam,
            logs,
            closed: false,
        })
    }

    /// Closes all opened PID demuxers, CAM, frontend, DVR/demux, and adapter dir (`dvb_close`).
    pub fn close(mut self) -> B {
        self.close_internal();
        self.backend
    }

    fn close_internal(&mut self) {
        if self.closed {
            return;
        }
        if !self.config.budget_mode {
            for slot in &mut self.pids {
                if let Some(entry) = slot.take() {
                    self.backend.close_node(entry.handle);
                }
            }
        }
        if let Some(cam) = self.cam.take() {
            self.backend.cam_end(cam);
        }
        if let Some(fe) = self.frontend.take() {
            self.backend.close_node(fe);
        }
        self.backend.close_node(self.demux);
        self.backend.close_node(self.dir);
        self.closed = true;
    }

    /// Returns accumulated diagnostic log messages.
    pub fn logs(&self) -> &[DvbLogEntry] {
        &self.logs
    }

    /// Returns an immutable reference to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    fn log(&mut self, level: DvbLogLevel, message: impl Into<String>) {
        self.logs.push(DvbLogEntry {
            level,
            message: message.into(),
        });
    }

    fn log_frontend_status(&mut self, status: u32) {
        self.log(DvbLogLevel::Debug, "frontend status:");
        const FLAGS: &[(u32, &str)] = &[
            (fe_status::HAS_SIGNAL, "HAS_SIGNAL"),
            (fe_status::HAS_CARRIER, "HAS_CARRIER"),
            (fe_status::HAS_VITERBI, "HAS_VITERBI"),
            (fe_status::HAS_SYNC, "HAS_SYNC"),
            (fe_status::HAS_LOCK, "HAS_LOCK"),
            (fe_status::TIMEDOUT, "TIMEDOUT"),
            (fe_status::REINIT, "REINIT"),
        ];
        for &(bit, name) in FLAGS {
            if (status & bit) != 0 {
                self.log(DvbLogLevel::Debug, format!("\t{name}"));
            }
        }
    }

    /// Polls and reads Transport Stream data from the tuner (`dvb_read`).
    pub fn read(&mut self, buf: &mut [u8], timeout_ms: i32) -> DvbReadStatus {
        if self.closed {
            return DvbReadStatus::Eof;
        }
        if let Some(cam) = self.cam {
            self.backend.cam_poll(cam);
        }

        let poll = match self.backend.poll_nodes(self.demux, self.frontend, timeout_ms) {
            Ok(res) => res,
            Err(_) => return DvbReadStatus::Again,
        };

        if !poll.demux_ready && !poll.frontend_event_ready {
            return DvbReadStatus::Again;
        }

        if poll.frontend_event_ready {
            if let Some(fe) = self.frontend {
                match self.backend.fe_get_event(fe) {
                    Ok(ev) => self.log_frontend_status(ev.status),
                    Err(DvbBackendError::Overflow) => {
                        self.log(DvbLogLevel::Error, "cannot dequeue events fast enough!");
                        return DvbReadStatus::Again;
                    }
                    Err(e) => {
                        self.log(
                            DvbLogLevel::Error,
                            format!("cannot dequeue frontend event: {:?}", e),
                        );
                        return DvbReadStatus::Eof;
                    }
                }
            }
        }

        if poll.demux_ready {
            match self.backend.read_demux(self.demux, buf) {
                Ok(n) => return DvbReadStatus::Data(n),
                Err(DvbBackendError::Again | DvbBackendError::Interrupted) => {
                    return DvbReadStatus::Again;
                }
                Err(DvbBackendError::Overflow) => {
                    self.log(DvbLogLevel::Error, "cannot demux data fast enough!");
                    return DvbReadStatus::Again;
                }
                Err(e) => {
                    self.log(DvbLogLevel::Error, format!("cannot demux: {:?}", e));
                    return DvbReadStatus::Eof;
                }
            }
        }

        DvbReadStatus::Again
    }

    /// Adds a MPEG-TS PID filter in non-budget mode (`dvb_add_pid`).
    pub fn add_pid(&mut self, pid: u16) -> VlcResult<()> {
        if self.config.budget_mode {
            return Ok(());
        }

        if self
            .pids
            .iter()
            .any(|slot| matches!(slot, Some(entry) if entry.pid == pid))
        {
            return Ok(());
        }

        let Some(free_idx) = self.pids.iter().position(Option::is_none) else {
            self.log(
                DvbLogLevel::Error,
                format!("cannot add PID 0x{pid:04x}: too many open PIDs"),
            );
            return Err(VlcError::Io("EMFILE: too many PID filters".to_string()));
        };

        let fd = match self
            .backend
            .open_node(self.dir, "demux", self.config.device, false)
        {
            Ok(h) => h,
            Err(e) => {
                self.log(
                    DvbLogLevel::Error,
                    format!("cannot add PID 0x{pid:04x}: {:?}", e),
                );
                return Err(e.into());
            }
        };

        let param = DmxPesFilterParams {
            pid,
            input: dmx::DMX_IN_FRONTEND,
            output: dmx::DMX_OUT_TS_TAP,
            pes_type: dmx::DMX_PES_OTHER,
            flags: dmx::DMX_IMMEDIATE_START,
        };

        if let Err(e) = self.backend.dmx_set_pes_filter(fd, &param) {
            self.backend.close_node(fd);
            self.log(
                DvbLogLevel::Error,
                format!("cannot add PID 0x{pid:04x}: {:?}", e),
            );
            return Err(e.into());
        }

        self.pids[free_idx] = Some(PidFilterSlot { handle: fd, pid });
        Ok(())
    }

    /// Removes a previously added PID filter (`dvb_remove_pid`).
    pub fn remove_pid(&mut self, pid: u16) {
        if self.config.budget_mode {
            return;
        }
        for slot in &mut self.pids {
            if let Some(entry) = slot {
                if entry.pid == pid {
                    self.backend.close_node(entry.handle);
                    *slot = None;
                    return;
                }
            }
        }
    }

    /// Checks whether `pid` is currently passed through to the demuxer (`dvb_get_pid_state`).
    pub fn get_pid_state(&self, pid: u16) -> bool {
        if self.config.budget_mode {
            return true;
        }
        self.pids
            .iter()
            .any(|slot| matches!(slot, Some(entry) if entry.pid == pid))
    }

    fn open_frontend(&mut self) -> VlcResult<DvbNodeHandle> {
        if let Some(fe) = self.frontend {
            return Ok(fe);
        }
        let fe = self
            .backend
            .open_node(self.dir, "frontend", self.config.device, true)
            .map_err(|e| {
                self.log(
                    DvbLogLevel::Error,
                    format!("cannot access frontend: {:?}", e),
                );
                VlcError::from(e)
            })?;
        self.frontend = Some(fe);
        Ok(fe)
    }

    /// Detects supported delivery systems as a [`dtv_delivery`] bitmask (`dvb_enum_systems`).
    pub fn enum_systems(&mut self) -> u32 {
        let Ok(fe) = self.open_frontend() else {
            return dtv_delivery::NONE;
        };

        if dvb_v5(5) {
            let mut props = [
                DtvProperty::new(dtv_cmd::API_VERSION, 0),
                DtvProperty::new(dtv_cmd::ENUM_DELSYS, 0),
            ];
            if self.backend.fe_get_property(fe, &mut props).is_ok() {
                let api_ver = props[0].data;
                self.log(
                    DvbLogLevel::Debug,
                    format!(
                        "probing frontend (kernel API v{}.{}, user API v{}.{})",
                        api_ver >> 8,
                        api_ver & 0xFF,
                        DVB_API_VERSION,
                        DVB_API_VERSION_MINOR
                    ),
                );

                let mut systems = dtv_delivery::NONE;
                for &sys_byte in &props[1].buffer {
                    let sys = u32::from(sys_byte);
                    let mask = map_delsys_to_delivery_mask(sys);
                    if mask == dtv_delivery::NONE {
                        self.log(
                            DvbLogLevel::Warn,
                            format!("unknown delivery system {sys}"),
                        );
                        continue;
                    }
                    self.log(DvbLogLevel::Debug, format!(" system {sys}"));
                    systems |= mask;
                }
                return systems;
            }
            self.log(
                DvbLogLevel::Error,
                "cannot enumerate frontend systems; falling back to legacy info",
            );
        }

        let mut ver_prop = [DtvProperty::new(dtv_cmd::API_VERSION, 0)];
        if let Err(e) = self.backend.fe_get_property(fe, &mut ver_prop) {
            self.log(
                DvbLogLevel::Error,
                format!("unsupported kernel DVB version 3 or older ({:?})", e),
            );
            return dtv_delivery::NONE;
        }

        let api_ver = ver_prop[0].data;
        self.log(
            DvbLogLevel::Debug,
            format!(
                "probing frontend (kernel API v{}.{}, user API v{}.{})",
                api_ver >> 8,
                api_ver & 0xFF,
                DVB_API_VERSION,
                DVB_API_VERSION_MINOR
            ),
        );

        let info = match self.backend.fe_get_info(fe) {
            Ok(i) => i,
            Err(e) => {
                self.log(
                    DvbLogLevel::Error,
                    format!("cannot get frontend info: {:?}", e),
                );
                return dtv_delivery::NONE;
            }
        };

        self.log(DvbLogLevel::Debug, format!(" name {}", info.name));
        self.log(
            DvbLogLevel::Debug,
            format!(
                " type {:?}, capabilities 0x{:08X}",
                info.fe_type, info.caps
            ),
        );
        self.log(
            DvbLogLevel::Debug,
            format!(
                " frequencies {} to {}",
                info.frequency_min, info.frequency_max
            ),
        );
        self.log(
            DvbLogLevel::Debug,
            format!(
                " ({} tolerance, {} per step)",
                info.frequency_tolerance, info.frequency_stepsize
            ),
        );
        self.log(
            DvbLogLevel::Debug,
            format!(
                " bauds rates {} to {}",
                info.symbol_rate_min, info.symbol_rate_max
            ),
        );
        self.log(
            DvbLogLevel::Debug,
            format!(" ({} tolerance)", info.symbol_rate_tolerance),
        );

        map_frontend_info_to_systems(&info)
    }

    /// Reads normalized signal strength in `[0.0, 1.0]` (`dvb_get_signal_strength`).
    pub fn get_signal_strength(&mut self) -> f32 {
        let Some(fe) = self.frontend else {
            return 0.0;
        };
        match self.backend.fe_read_signal_strength(fe) {
            Ok(strength) => f32::from(strength) / 65535.0,
            Err(_) => 0.0,
        }
    }

    /// Reads normalized signal-to-noise ratio in `[0.0, 1.0]` (`dvb_get_snr`).
    pub fn get_snr(&mut self) -> f32 {
        let Some(fe) = self.frontend else {
            return 0.0;
        };
        match self.backend.fe_read_snr(fe) {
            Ok(snr) => f32::from(snr) / 65535.0,
            Err(_) => 0.0,
        }
    }

    /// Sends a CA PMT to the EN 50221 CAM if attached (`dvb_set_ca_pmt`).
    pub fn set_ca_pmt(&mut self, capmt: &En50221CapmtInfo) -> bool {
        if let Some(cam) = self.cam {
            self.backend.cam_set_ca_pmt(cam, capmt);
            true
        } else {
            false
        }
    }

    fn set_props(&mut self, pairs: &[(u32, u32)]) -> VlcResult<()> {
        if pairs.len() > DTV_IOCTL_MAX_MSGS {
            return Err(VlcError::InvalidArg(format!(
                "too many DTV properties ({} > {DTV_IOCTL_MAX_MSGS})",
                pairs.len()
            )));
        }
        let fe = self.frontend.ok_or(VlcError::NoObj)?;
        let props: Vec<DtvProperty> = pairs
            .iter()
            .map(|&(cmd, val)| {
                self.log(
                    DvbLogLevel::Debug,
                    format!("setting property {:2} to {}", cmd, val),
                );
                DtvProperty::new(cmd, val)
            })
            .collect();

        self.backend.fe_set_property(fe, &props).map_err(|e| {
            self.log(
                DvbLogLevel::Error,
                format!("cannot set frontend tuning parameters: {:?}", e),
            );
            VlcError::from(e)
        })
    }

    fn set_prop(&mut self, cmd: u32, val: u32) -> VlcResult<()> {
        self.set_props(&[(cmd, val)])
    }

    /// Sets spectral inversion (`dvb_set_inversion`: `0` = off, `1` = on, else auto).
    pub fn set_inversion(&mut self, v: i32) -> VlcResult<()> {
        let inv = match v {
            0 => FeInversion::Off as u32,
            1 => FeInversion::On as u32,
            _ => FeInversion::Auto as u32,
        };
        self.set_prop(dtv_cmd::INVERSION, inv)
    }

    /// Triggers frontend tuning (`dvb_tune`).
    pub fn tune(&mut self) -> VlcResult<()> {
        self.set_prop(dtv_cmd::TUNE, 0)
    }

    /// Populates hardware frequency/symbolrate bounds (`dvb_fill_device_caps`).
    pub fn fill_device_caps(&mut self) -> VlcResult<DvbDeviceCaps> {
        let fe = self.frontend.ok_or(VlcError::NoObj)?;
        let info = self.backend.fe_get_info(fe).map_err(|e| {
            self.log(
                DvbLogLevel::Error,
                format!("cannot get frontend info: {:?}", e),
            );
            VlcError::from(e)
        })?;

        Ok(DvbDeviceCaps {
            frequency: DvbRangeCaps {
                min: info.frequency_min,
                max: info.frequency_max,
                step: 0,
            },
            symbolrate: DvbRangeCaps {
                min: info.symbol_rate_min,
                max: info.symbol_rate_max,
                step: 0,
            },
            b_can_cam_auto: (info.caps & fe_caps::FE_CAN_QAM_AUTO) != 0,
        })
    }

    /// Configures DVB-C tuning parameters (`dvb_set_dvbc`).
    pub fn set_dvbc(
        &mut self,
        freq: u32,
        modstr: Option<&str>,
        srate: u32,
        fec: u32,
    ) -> VlcResult<()> {
        let modulation = dvb_parse_modulation(modstr, FeModulation::QamAuto as u32);
        let fec = dvb_parse_fec(fec);
        self.open_frontend()?;
        self.set_props(&[
            (dtv_cmd::CLEAR, 0),
            (
                dtv_cmd::DELIVERY_SYSTEM,
                FeDeliverySystem::DvbcAnnexA as u32,
            ),
            (dtv_cmd::FREQUENCY, freq),
            (dtv_cmd::MODULATION, modulation),
            (dtv_cmd::SYMBOL_RATE, srate),
            (dtv_cmd::INNER_FEC, fec),
        ])
    }

    /// Configures satellite LNB voltage, 22 kHz tone, and DiSEqC 1.0/1.1 switching (`dvb_set_sec`).
    pub fn set_sec(
        &mut self,
        freq_hz: u64,
        pol: char,
        mut lowf: u32,
        mut highf: u32,
        switchf: u32,
    ) -> VlcResult<()> {
        let mut freq = (freq_hz / 1000) as u32;
        let fe = self.frontend.ok_or(VlcError::NoObj)?;

        let high_voltage = self.config.high_voltage;
        if high_voltage {
            if let Err(e) = self.backend.fe_enable_high_lnb_voltage(fe, high_voltage) {
                self.log(
                    DvbLogLevel::Error,
                    format!("cannot enable high LNB voltage: {:?}", e),
                );
            }
        } else {
            let _ = self.backend.fe_enable_high_lnb_voltage(fe, high_voltage);
        }

        if lowf == 0 {
            match dvb_lookup_lnb_band(freq) {
                Some((low, high)) => {
                    lowf = low;
                    highf = high;
                }
                None => {
                    self.log(
                        DvbLogLevel::Error,
                        format!("no known band for frequency {freq} kHz"),
                    );
                }
            }
            self.log(
                DvbLogLevel::Debug,
                format!("selected LNB low: {lowf} kHz, LNB high: {highf} kHz"),
            );
        }

        let high = highf != 0 && freq > switchf;
        let lo_freq = if high { highf } else { lowf };
        freq = freq.abs_diff(lo_freq);
        if freq >= 0x7FFF_FFFF {
            return Err(VlcError::InvalidArg(
                "IF frequency exceeds 31-bit signed range".to_string(),
            ));
        }

        let tone = match self.config.tone {
            0 => SecToneMode::Off as u32,
            1 => SecToneMode::On as u32,
            _ => {
                if high {
                    SecToneMode::On as u32
                } else {
                    SecToneMode::Off as u32
                }
            }
        };

        let voltage = dvb_parse_polarization(pol);
        self.set_props(&[
            (dtv_cmd::TONE, SecToneMode::Off as u32),
            (dtv_cmd::VOLTAGE, voltage),
        ])?;

        if self.config.satno > 0 {
            let satno = (self.config.satno - 1) & 3;
            let high_v = voltage == SecVoltage::Voltage18 as u32;
            let tone_on = tone == SecToneMode::On as u32;

            let cmd = build_diseqc_cmd(0x38, satno, high_v, tone_on, false);
            self.backend.sleep_tick(vlc_tick_from_ms(15));

            if self.config.uncommitted > 0 {
                let uncommitted = (self.config.uncommitted - 1) & 3;
                let mut uncmd = build_diseqc_cmd(0x39, uncommitted, high_v, tone_on, false);
                self.backend
                    .fe_diseqc_send_master_cmd(fe, &uncmd)
                    .map_err(|e| {
                        self.log(
                            DvbLogLevel::Error,
                            format!("cannot send uncommitted DiSEqC command: {:?}", e),
                        );
                        VlcError::from(e)
                    })?;

                uncmd.msg[0] = 0xE1;
                self.backend
                    .fe_diseqc_send_master_cmd(fe, &uncmd)
                    .map_err(|e| {
                        self.log(
                            DvbLogLevel::Error,
                            format!(
                                "cannot send repeated uncommitted DiSEqC command: {:?}",
                                e
                            ),
                        );
                        VlcError::from(e)
                    })?;

                self.backend.sleep_tick(vlc_tick_from_ms(125));
            }

            self.backend
                .fe_diseqc_send_master_cmd(fe, &cmd)
                .map_err(|e| {
                    self.log(
                        DvbLogLevel::Error,
                        format!("cannot send committed DiSEqC command: {:?}", e),
                    );
                    VlcError::from(e)
                })?;
            self.backend.sleep_tick(vlc_tick_from_ms(54 + 15));

            let burst = if (satno & 1) != 0 {
                SecMiniCmd::B
            } else {
                SecMiniCmd::A
            };
            self.backend.fe_diseqc_send_burst(fe, burst).map_err(|e| {
                self.log(
                    DvbLogLevel::Error,
                    format!("cannot send Mini-DiSEqC tone burst: {:?}", e),
                );
                VlcError::from(e)
            })?;
            self.backend.sleep_tick(vlc_tick_from_ms(15));
        }

        self.set_props(&[(dtv_cmd::FREQUENCY, freq), (dtv_cmd::TONE, tone)])
    }

    /// Configures DVB-S tuning parameters (`dvb_set_dvbs`).
    pub fn set_dvbs(&mut self, freq_hz: u64, srate: u32, fec: u32) -> VlcResult<()> {
        let freq = (freq_hz / 1000) as u32;
        let fec = dvb_parse_fec(fec);
        self.open_frontend()?;
        self.set_props(&[
            (dtv_cmd::CLEAR, 0),
            (dtv_cmd::DELIVERY_SYSTEM, FeDeliverySystem::Dvbs as u32),
            (dtv_cmd::FREQUENCY, freq),
            (dtv_cmd::SYMBOL_RATE, srate),
            (dtv_cmd::INNER_FEC, fec),
        ])
    }

    /// Configures DVB-S2 tuning parameters (`dvb_set_dvbs2`).
    #[allow(clippy::too_many_arguments)]
    pub fn set_dvbs2(
        &mut self,
        freq_hz: u64,
        modstr: Option<&str>,
        srate: u32,
        fec: u32,
        pilot: i32,
        rolloff: i32,
        sid: u8,
    ) -> VlcResult<()> {
        let freq = (freq_hz / 1000) as u32;
        let modulation = dvb_parse_modulation(modstr, FeModulation::Qpsk as u32);
        let fec = dvb_parse_fec(fec);
        let pilot = match pilot {
            0 => FePilot::Off as u32,
            1 => FePilot::On as u32,
            _ => FePilot::Auto as u32,
        };
        let rolloff = match rolloff {
            20 => FeRolloff::Rolloff20 as u32,
            25 => FeRolloff::Rolloff25 as u32,
            35 => FeRolloff::Rolloff35 as u32,
            // Upstream `linux.c` mistakenly wrote `PILOT_AUTO` here; `FeRolloff::Auto` is used.
            _ => FeRolloff::Auto as u32,
        };

        self.open_frontend()?;
        if dvb_v5(8) {
            self.set_props(&[
                (dtv_cmd::CLEAR, 0),
                (dtv_cmd::DELIVERY_SYSTEM, FeDeliverySystem::Dvbs2 as u32),
                (dtv_cmd::FREQUENCY, freq),
                (dtv_cmd::MODULATION, modulation),
                (dtv_cmd::SYMBOL_RATE, srate),
                (dtv_cmd::INNER_FEC, fec),
                (dtv_cmd::PILOT, pilot),
                (dtv_cmd::ROLLOFF, rolloff),
                (dtv_cmd::STREAM_ID, u32::from(sid)),
            ])
        } else {
            if sid != 0 {
                self.log(
                    DvbLogLevel::Error,
                    "DVB-S2 stream ID support not compiled-in",
                );
                return Err(VlcError::Unsupported(
                    "DVB-S2 stream ID requires DVBv5.8+".to_string(),
                ));
            }
            self.set_props(&[
                (dtv_cmd::CLEAR, 0),
                (dtv_cmd::DELIVERY_SYSTEM, FeDeliverySystem::Dvbs2 as u32),
                (dtv_cmd::FREQUENCY, freq),
                (dtv_cmd::MODULATION, modulation),
                (dtv_cmd::SYMBOL_RATE, srate),
                (dtv_cmd::INNER_FEC, fec),
                (dtv_cmd::PILOT, pilot),
                (dtv_cmd::ROLLOFF, rolloff),
            ])
        }
    }

    /// Configures DVB-T tuning parameters (`dvb_set_dvbt`).
    #[allow(clippy::too_many_arguments)]
    pub fn set_dvbt(
        &mut self,
        freq: u32,
        modstr: Option<&str>,
        fec_hp: u32,
        fec_lp: u32,
        bandwidth: u32,
        transmit_mode: i32,
        guard: u32,
        hierarchy: i32,
    ) -> VlcResult<()> {
        let modulation = dvb_parse_modulation(modstr, FeModulation::QamAuto as u32);
        let fec_hp = dvb_parse_fec(fec_hp);
        let fec_lp = dvb_parse_fec(fec_lp);
        let bandwidth = dvb_parse_bandwidth(bandwidth);
        let transmit_mode = dvb_parse_transmit_mode(transmit_mode);
        let guard = dvb_parse_guard(guard);
        let hierarchy = dvb_parse_hierarchy(hierarchy);

        self.open_frontend()?;
        self.set_props(&[
            (dtv_cmd::CLEAR, 0),
            (dtv_cmd::DELIVERY_SYSTEM, FeDeliverySystem::Dvbt as u32),
            (dtv_cmd::FREQUENCY, freq),
            (dtv_cmd::MODULATION, modulation),
            (dtv_cmd::CODE_RATE_HP, fec_hp),
            (dtv_cmd::CODE_RATE_LP, fec_lp),
            (dtv_cmd::BANDWIDTH_HZ, bandwidth),
            (dtv_cmd::TRANSMISSION_MODE, transmit_mode),
            (dtv_cmd::GUARD_INTERVAL, guard),
            (dtv_cmd::HIERARCHY, hierarchy),
        ])
    }

    /// Configures DVB-T2 tuning parameters (`dvb_set_dvbt2`).
    #[allow(clippy::too_many_arguments)]
    pub fn set_dvbt2(
        &mut self,
        freq: u32,
        modstr: Option<&str>,
        fec: u32,
        bandwidth: u32,
        transmit_mode: i32,
        guard: u32,
        plp: u8,
    ) -> VlcResult<()> {
        if !dvb_v5(3) {
            self.log(DvbLogLevel::Error, "DVB-T2 support not compiled-in");
            return Err(VlcError::Unsupported(
                "DVB-T2 requires DVBv5.3+".to_string(),
            ));
        }

        let modulation = dvb_parse_modulation(modstr, FeModulation::QamAuto as u32);
        let fec = dvb_parse_fec(fec);
        let bandwidth = dvb_parse_bandwidth(bandwidth);
        let transmit_mode = dvb_parse_transmit_mode(transmit_mode);
        let guard = dvb_parse_guard(guard);
        let stream_cmd = if dvb_v5(8) {
            dtv_cmd::STREAM_ID
        } else {
            dtv_cmd::DVBT2_PLP_ID
        };

        self.open_frontend()?;
        self.set_props(&[
            (dtv_cmd::CLEAR, 0),
            (dtv_cmd::DELIVERY_SYSTEM, FeDeliverySystem::Dvbt2 as u32),
            (dtv_cmd::FREQUENCY, freq),
            (dtv_cmd::MODULATION, modulation),
            (dtv_cmd::INNER_FEC, fec),
            (dtv_cmd::BANDWIDTH_HZ, bandwidth),
            (dtv_cmd::TRANSMISSION_MODE, transmit_mode),
            (dtv_cmd::GUARD_INTERVAL, guard),
            (stream_cmd, u32::from(plp)),
        ])
    }

    /// Configures ISDB-C tuning parameters (`dvb_set_isdbc`).
    pub fn set_isdbc(
        &mut self,
        freq: u32,
        modstr: Option<&str>,
        srate: u32,
        fec: u32,
    ) -> VlcResult<()> {
        let modulation = dvb_parse_modulation(modstr, FeModulation::QamAuto as u32);
        let fec = dvb_parse_fec(fec);
        let delsys = if dvb_v5(5) {
            FeDeliverySystem::DvbcAnnexC as u32
        } else {
            FeDeliverySystem::DvbcAnnexA as u32
        };

        self.open_frontend()?;
        self.set_props(&[
            (dtv_cmd::CLEAR, 0),
            (dtv_cmd::DELIVERY_SYSTEM, delsys),
            (dtv_cmd::FREQUENCY, freq),
            (dtv_cmd::MODULATION, modulation),
            (dtv_cmd::SYMBOL_RATE, srate),
            (dtv_cmd::INNER_FEC, fec),
        ])
    }

    /// Configures ISDB-S tuning parameters (`dvb_set_isdbs`).
    pub fn set_isdbs(&mut self, freq_hz: u64, ts_id: u16) -> VlcResult<()> {
        let freq = (freq_hz / 1000) as u32;
        let id_cmd = if dvb_v5(8) {
            dtv_cmd::STREAM_ID
        } else {
            dtv_cmd::ISDBS_TS_ID
        };

        self.open_frontend()?;
        self.set_props(&[
            (dtv_cmd::CLEAR, 0),
            (dtv_cmd::DELIVERY_SYSTEM, FeDeliverySystem::Isdbs as u32),
            (dtv_cmd::FREQUENCY, freq),
            (id_cmd, u32::from(ts_id)),
        ])
    }

    fn set_isdbt_layer(&mut self, layer_index: u32, layer: &IsdbtLayer) -> VlcResult<()> {
        let modulation =
            dvb_parse_modulation(layer.modulation.as_deref(), FeModulation::QamAuto as u32);
        let fec = dvb_parse_fec(layer.code_rate);
        let count = u32::from(layer.segment_count);
        let ti = u32::from(layer.time_interleaving);

        let stride = dtv_cmd::ISDBT_LAYERB_FEC - dtv_cmd::ISDBT_LAYERA_FEC;
        let offset = layer_index * stride;

        self.set_props(&[
            (dtv_cmd::DELIVERY_SYSTEM, FeDeliverySystem::Isdbt as u32),
            (dtv_cmd::ISDBT_LAYERA_FEC + offset, fec),
            (dtv_cmd::ISDBT_LAYERA_MODULATION + offset, modulation),
            (dtv_cmd::ISDBT_LAYERA_SEGMENT_COUNT + offset, count),
            (dtv_cmd::ISDBT_LAYERA_TIME_INTERLEAVING + offset, ti),
        ])
    }

    /// Configures ISDB-T tuning parameters across layers A, B, and C (`dvb_set_isdbt`).
    pub fn set_isdbt(
        &mut self,
        freq: u32,
        bandwidth: u32,
        transmit_mode: i32,
        guard: u32,
        layers: &[IsdbtLayer; 3],
    ) -> VlcResult<()> {
        let bandwidth = dvb_parse_bandwidth(bandwidth);
        let _transmit_mode = dvb_parse_transmit_mode(transmit_mode);
        let guard = dvb_parse_guard(guard);

        self.open_frontend()?;
        self.set_props(&[
            (dtv_cmd::CLEAR, 0),
            (dtv_cmd::DELIVERY_SYSTEM, FeDeliverySystem::Isdbt as u32),
            (dtv_cmd::FREQUENCY, freq),
            (dtv_cmd::BANDWIDTH_HZ, bandwidth),
            (dtv_cmd::GUARD_INTERVAL, guard),
            (dtv_cmd::ISDBT_LAYER_ENABLED, 0x7),
        ])?;

        for (idx, layer) in layers.iter().enumerate() {
            self.set_isdbt_layer(idx as u32, layer)?;
        }
        Ok(())
    }

    /// Configures ATSC tuning parameters (`dvb_set_atsc`).
    pub fn set_atsc(&mut self, freq: u32, modstr: Option<&str>) -> VlcResult<()> {
        let modulation = dvb_parse_modulation(modstr, FeModulation::Vsb8 as u32);
        self.open_frontend()?;
        self.set_props(&[
            (dtv_cmd::CLEAR, 0),
            (dtv_cmd::DELIVERY_SYSTEM, FeDeliverySystem::Atsc as u32),
            (dtv_cmd::FREQUENCY, freq),
            (dtv_cmd::MODULATION, modulation),
        ])
    }

    /// Configures Clear-QAM (DVB-C Annex B) tuning parameters (`dvb_set_cqam`).
    pub fn set_cqam(&mut self, freq: u32, modstr: Option<&str>) -> VlcResult<()> {
        let modulation = dvb_parse_modulation(modstr, FeModulation::QamAuto as u32);
        self.open_frontend()?;
        self.set_props(&[
            (dtv_cmd::CLEAR, 0),
            (
                dtv_cmd::DELIVERY_SYSTEM,
                FeDeliverySystem::DvbcAnnexB as u32,
            ),
            (dtv_cmd::FREQUENCY, freq),
            (dtv_cmd::MODULATION, modulation),
        ])
    }
}

/// Deterministic in-memory DVB backend for simulation, testing, and non-Linux hosts.
#[derive(Debug, Default)]
pub struct MockDvbBackend {
    next_handle: usize,
    pub open_nodes: Vec<(DvbNodeHandle, String)>,
    pub closed_handles: Vec<DvbNodeHandle>,
    pub buffer_sizes: Vec<u32>,
    pub pes_filters: Vec<(DvbNodeHandle, DmxPesFilterParams)>,
    pub property_batches: Vec<Vec<(u32, u32)>>,
    pub diseqc_cmds: Vec<DvbDiseqcMasterCmd>,
    pub diseqc_bursts: Vec<SecMiniCmd>,
    pub high_lnb_voltage: Option<bool>,
    pub slept_ticks: Vec<VlcTick>,
    pub cam_pmts: Vec<En50221CapmtInfo>,
    pub cam_polls: usize,

    pub api_version: u32,
    pub enum_delsys_bytes: Vec<u8>,
    pub fail_enum_delsys: bool,
    pub frontend_info: DvbFrontendInfo,
    pub signal_strength: u16,
    pub snr: u16,
    pub ts_chunks: VecDeque<Vec<u8>>,
    pub fe_events: VecDeque<DvbFrontendEvent>,
    pub ca_present: bool,
    pub fail_demux_open: bool,
}

impl MockDvbBackend {
    pub fn new() -> Self {
        Self {
            next_handle: 1,
            api_version: (5 << 8) | 11,
            ..Self::default()
        }
    }

    fn alloc_handle(&mut self, label: impl Into<String>) -> DvbNodeHandle {
        let h = DvbNodeHandle(self.next_handle);
        self.next_handle += 1;
        self.open_nodes.push((h, label.into()));
        h
    }
}

impl DvbBackend for MockDvbBackend {
    fn open_adapter_dir(&mut self, adapter: u8) -> Result<DvbNodeHandle, DvbBackendError> {
        Ok(self.alloc_handle(format!("/dev/dvb/adapter{adapter}")))
    }

    fn open_node(
        &mut self,
        _dir: DvbNodeHandle,
        node_type: &str,
        device: u8,
        _read_write: bool,
    ) -> Result<DvbNodeHandle, DvbBackendError> {
        if node_type == "ca" && !self.ca_present {
            return Err(DvbBackendError::Io("ENOENT".to_string()));
        }
        if (node_type == "demux" || node_type == "dvr") && self.fail_demux_open {
            return Err(DvbBackendError::Io("EACCES".to_string()));
        }
        Ok(self.alloc_handle(format!("{node_type}{device}")))
    }

    fn close_node(&mut self, handle: DvbNodeHandle) {
        self.closed_handles.push(handle);
    }

    fn dmx_set_buffer_size(
        &mut self,
        _demux: DvbNodeHandle,
        size: u32,
    ) -> Result<(), DvbBackendError> {
        self.buffer_sizes.push(size);
        Ok(())
    }

    fn dmx_set_pes_filter(
        &mut self,
        demux: DvbNodeHandle,
        params: &DmxPesFilterParams,
    ) -> Result<(), DvbBackendError> {
        self.pes_filters.push((demux, *params));
        Ok(())
    }

    fn poll_nodes(
        &mut self,
        _demux: DvbNodeHandle,
        frontend: Option<DvbNodeHandle>,
        _timeout_ms: i32,
    ) -> Result<DvbPollResult, DvbBackendError> {
        let demux_ready = !self.ts_chunks.is_empty();
        let frontend_event_ready = frontend.is_some() && !self.fe_events.is_empty();
        Ok(DvbPollResult {
            demux_ready,
            frontend_event_ready,
        })
    }

    fn read_demux(&mut self, _demux: DvbNodeHandle, buf: &mut [u8]) -> Result<usize, DvbBackendError> {
        match self.ts_chunks.pop_front() {
            Some(chunk) => {
                let n = chunk.len().min(buf.len());
                buf[..n].copy_from_slice(&chunk[..n]);
                Ok(n)
            }
            None => Err(DvbBackendError::Again),
        }
    }

    fn fe_get_event(&mut self, _frontend: DvbNodeHandle) -> Result<DvbFrontendEvent, DvbBackendError> {
        self.fe_events.pop_front().ok_or(DvbBackendError::Again)
    }

    fn fe_get_property(
        &mut self,
        _frontend: DvbNodeHandle,
        props: &mut [DtvProperty],
    ) -> Result<(), DvbBackendError> {
        if self.fail_enum_delsys && props.iter().any(|p| p.cmd == dtv_cmd::ENUM_DELSYS) {
            return Err(DvbBackendError::Io("EINVAL".to_string()));
        }
        for prop in props {
            match prop.cmd {
                dtv_cmd::API_VERSION => prop.data = self.api_version,
                dtv_cmd::ENUM_DELSYS => prop.buffer = self.enum_delsys_bytes.clone(),
                _ => {}
            }
        }
        Ok(())
    }

    fn fe_set_property(
        &mut self,
        _frontend: DvbNodeHandle,
        props: &[DtvProperty],
    ) -> Result<(), DvbBackendError> {
        self.property_batches
            .push(props.iter().map(|p| (p.cmd, p.data)).collect());
        Ok(())
    }

    fn fe_get_info(&mut self, _frontend: DvbNodeHandle) -> Result<DvbFrontendInfo, DvbBackendError> {
        Ok(self.frontend_info.clone())
    }

    fn fe_read_signal_strength(&mut self, _frontend: DvbNodeHandle) -> Result<u16, DvbBackendError> {
        Ok(self.signal_strength)
    }

    fn fe_read_snr(&mut self, _frontend: DvbNodeHandle) -> Result<u16, DvbBackendError> {
        Ok(self.snr)
    }

    fn fe_enable_high_lnb_voltage(
        &mut self,
        _frontend: DvbNodeHandle,
        enable: bool,
    ) -> Result<(), DvbBackendError> {
        self.high_lnb_voltage = Some(enable);
        Ok(())
    }

    fn fe_diseqc_send_master_cmd(
        &mut self,
        _frontend: DvbNodeHandle,
        cmd: &DvbDiseqcMasterCmd,
    ) -> Result<(), DvbBackendError> {
        self.diseqc_cmds.push(*cmd);
        Ok(())
    }

    fn fe_diseqc_send_burst(
        &mut self,
        _frontend: DvbNodeHandle,
        burst: SecMiniCmd,
    ) -> Result<(), DvbBackendError> {
        self.diseqc_bursts.push(burst);
        Ok(())
    }

    fn cam_init(&mut self, ca: DvbNodeHandle) -> Result<DvbNodeHandle, DvbBackendError> {
        Ok(ca)
    }

    fn cam_poll(&mut self, _cam: DvbNodeHandle) {
        self.cam_polls += 1;
    }

    fn cam_set_ca_pmt(&mut self, _cam: DvbNodeHandle, capmt: &En50221CapmtInfo) {
        self.cam_pmts.push(capmt.clone());
    }

    fn cam_end(&mut self, cam: DvbNodeHandle) {
        self.closed_handles.push(cam);
    }

    fn sleep_tick(&mut self, duration: VlcTick) {
        self.slept_ticks.push(duration);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modulation_fec_and_terrestrial_parsers() {
        assert_eq!(
            dvb_parse_modulation(Some("64QAM"), FeModulation::QamAuto as u32),
            FeModulation::Qam64 as u32
        );
        assert_eq!(
            dvb_parse_modulation(Some("8VSB"), FeModulation::QamAuto as u32),
            FeModulation::Vsb8 as u32
        );
        assert_eq!(
            dvb_parse_modulation(Some("UNKNOWN"), FeModulation::Qpsk as u32),
            FeModulation::Qpsk as u32
        );
        assert_eq!(dvb_parse_modulation(None, FeModulation::Vsb8 as u32), FeModulation::Vsb8 as u32);

        assert_eq!(dvb_parse_fec(0), FeCodeRate::None as u32);
        assert_eq!(dvb_parse_fec(vlc_fec(3, 4)), FeCodeRate::Fec3_4 as u32);
        assert_eq!(dvb_parse_fec(vlc_fec(9, 10)), FeCodeRate::Fec9_10 as u32);
        assert_eq!(dvb_parse_fec(VLC_FEC_AUTO), FeCodeRate::Auto as u32);
        assert_eq!(dvb_parse_fec(vlc_fec(1, 3)), FeCodeRate::Auto as u32);

        assert_eq!(dvb_parse_bandwidth(2), 1_712_000);
        assert_eq!(dvb_parse_bandwidth(8), 8_000_000);
        assert_eq!(dvb_parse_transmit_mode(8), FeTransmitMode::Mode8k as u32);
        assert_eq!(dvb_parse_transmit_mode(32), FeTransmitMode::Mode32k as u32);
        assert_eq!(dvb_parse_guard(vlc_guard(1, 8)), FeGuardInterval::Guard1_8 as u32);
        assert_eq!(dvb_parse_guard(vlc_guard(19, 256)), FeGuardInterval::Guard19_256 as u32);
        assert_eq!(dvb_parse_hierarchy(4), FeHierarchy::Hierarchy4 as u32);
        assert_eq!(dvb_parse_hierarchy(-1), FeHierarchy::Auto as u32);
        assert_eq!(dvb_parse_polarization('H'), SecVoltage::Voltage18 as u32);
        assert_eq!(dvb_parse_polarization('V'), SecVoltage::Voltage13 as u32);
        assert_eq!(dvb_parse_polarization('\0'), SecVoltage::Off as u32);
    }

    #[test]
    fn budget_and_pid_filtering_lifecycle() {
        let backend = MockDvbBackend::new();
        let budget_cfg = DvbConfig {
            adapter: 1,
            device: 0,
            budget_mode: true,
            ..DvbConfig::default()
        };
        let mut budget_dev = DvbDevice::open(backend, budget_cfg).expect("open budget device");
        assert!(budget_dev.get_pid_state(0x0100));
        budget_dev.add_pid(0x0100).expect("budget add_pid is a no-op");
        assert_eq!(budget_dev.backend().buffer_sizes, vec![DMX_DEFAULT_BUFFER_SIZE]);
        assert_eq!(budget_dev.backend().pes_filters[0].1.pid, DVB_BUDGET_FULL_TS_PID);
        let _ = budget_dev.close();

        let mut dev = DvbDevice::open(MockDvbBackend::new(), DvbConfig::default())
            .expect("open non-budget device");
        assert!(!dev.get_pid_state(0x0010));
        dev.add_pid(0x0010).expect("add pid 0x0010");
        dev.add_pid(0x0010).expect("duplicate pid is idempotent");
        assert!(dev.get_pid_state(0x0010));
        assert_eq!(dev.backend().pes_filters.len(), 1);
        dev.remove_pid(0x0010);
        assert!(!dev.get_pid_state(0x0010));
        let backend = dev.close();
        assert!(!backend.closed_handles.is_empty());
    }

    #[test]
    fn sec_lnb_band_and_diseqc_commands() {
        let cfg = DvbConfig {
            satno: 2,
            uncommitted: 3,
            high_voltage: true,
            ..DvbConfig::default()
        };
        let mut dev = DvbDevice::open(MockDvbBackend::new(), cfg).expect("open device");
        dev.set_dvbs2(12_544_000_000, Some("8PSK"), 22_000_000, vlc_fec(2, 3), 1, 25, 3)
            .expect("set dvbs2");
        // Ku-band: 12,544,000 kHz > switch 11,700,000 kHz -> high LO 10,600,000 kHz -> IF 1,944,000 kHz.
        dev.set_sec(12_544_000_000, 'H', 0, 0, 11_700_000)
            .expect("set sec");

        let b = dev.backend();
        assert_eq!(b.high_lnb_voltage, Some(true));
        // Uncommitted (first + repeat) + committed = 3 master DiSEqC commands.
        assert_eq!(b.diseqc_cmds.len(), 3);
        assert_eq!(b.diseqc_cmds[0].msg[..4], [0xE0, 0x10, 0x39, 0xFB]);
        assert_eq!(b.diseqc_cmds[1].msg[..4], [0xE1, 0x10, 0x39, 0xFB]);
        assert_eq!(b.diseqc_cmds[2].msg[..4], [0xE0, 0x10, 0x38, 0xF7]);
        assert_eq!(b.diseqc_bursts, vec![SecMiniCmd::B]);
        assert_eq!(
            b.slept_ticks,
            vec![
                vlc_tick_from_ms(15),
                vlc_tick_from_ms(125),
                vlc_tick_from_ms(69),
                vlc_tick_from_ms(15),
            ]
        );
        let last_batch = b.property_batches.last().expect("final tone/freq batch");
        assert_eq!(
            last_batch,
            &vec![
                (dtv_cmd::FREQUENCY, 1_944_000),
                (dtv_cmd::TONE, SecToneMode::On as u32),
            ]
        );
    }

    #[test]
    fn enum_systems_read_events_and_isdbt() {
        let mut backend = MockDvbBackend::new();
        backend.ca_present = true;
        backend.enum_delsys_bytes = vec![
            FeDeliverySystem::Dvbt as u8,
            FeDeliverySystem::Dvbt2 as u8,
            FeDeliverySystem::Atsc as u8,
        ];
        backend.signal_strength = 65535;
        backend.snr = 32768;
        backend
            .fe_events
            .push_back(DvbFrontendEvent {
                status: fe_status::HAS_SIGNAL | fe_status::HAS_LOCK,
            });
        backend.ts_chunks.push_back(vec![0x47, 0x40, 0x00, 0x10]);

        let mut dev = DvbDevice::open(backend, DvbConfig::default()).expect("open device");
        let sys = dev.enum_systems();
        assert_eq!(
            sys,
            dtv_delivery::DVB_T | dtv_delivery::DVB_T2 | dtv_delivery::ATSC
        );
        assert!((dev.get_signal_strength() - 1.0).abs() < 1e-6);
        assert!((dev.get_snr() - (32768.0 / 65535.0)).abs() < 1e-5);

        let mut pkt = [0u8; 188];
        assert_eq!(dev.read(&mut pkt, 10), DvbReadStatus::Data(4));
        assert_eq!(&pkt[..4], &[0x47, 0x40, 0x00, 0x10]);
        assert_eq!(dev.backend().cam_polls, 1);
        assert!(dev
            .logs()
            .iter()
            .any(|l| l.message.contains("HAS_LOCK")));

        // Legacy fallback when DTV_ENUM_DELSYS fails.
        dev.backend_mut().fail_enum_delsys = true;
        dev.backend_mut().frontend_info = DvbFrontendInfo {
            name: "Test OFDM".to_string(),
            fe_type: FeType::Ofdm,
            caps: fe_caps::FE_CAN_2G_MODULATION | fe_caps::FE_CAN_QAM_AUTO,
            ..DvbFrontendInfo::default()
        };
        let legacy_sys = dev.enum_systems();
        assert_eq!(
            legacy_sys,
            dtv_delivery::DVB_T | dtv_delivery::DVB_T2 | dtv_delivery::ISDB_T
        );
        let caps = dev.fill_device_caps().expect("fill caps");
        assert!(caps.b_can_cam_auto);

        let layers = [
            IsdbtLayer {
                modulation: Some("QPSK".to_string()),
                code_rate: vlc_fec(1, 2),
                segment_count: 1,
                time_interleaving: 4,
            },
            IsdbtLayer {
                modulation: Some("64QAM".to_string()),
                code_rate: vlc_fec(3, 4),
                segment_count: 12,
                time_interleaving: 2,
            },
            IsdbtLayer::default(),
        ];
        dev.set_isdbt(473_142_857, 6, 8, vlc_guard(1, 8), &layers)
            .expect("set isdbt");
        assert!(dev.set_ca_pmt(&En50221CapmtInfo {
            program_number: 1,
            version: 1,
            raw_pmt: vec![0x02],
        }));
    }
}
