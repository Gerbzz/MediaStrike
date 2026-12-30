//! Pure-Rust port of `videolan/vlc` `modules/access/dvb/linux_dvb.c`.
//!
//! Functions to control a DVB card under Linux with v4l2 / Linux DVB API v3/v5.
//!
//! Upstream provenance:
//! - Original file: `modules/access/dvb/linux_dvb.c` (and declarations from `dvb.h` / `scan.h`)
//! - Copyright (C) 1998-2010 VLC authors and VideoLAN
//! - Authors: Damien Lucas, Johan Bilien, Jean-Paul Saman, Christopher Ross,
//!   Christophe Massiot, David Kaplan
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Format template for the Linux DVB demux device node (`/dev/dvb/adapter%d/demux%d`).
pub const DMX_DEVICE_FMT: &str = "/dev/dvb/adapter{}/demux{}";
/// Format template for the Linux DVB frontend device node (`/dev/dvb/adapter%d/frontend%d`).
pub const FRONTEND_DEVICE_FMT: &str = "/dev/dvb/adapter{}/frontend{}";
/// Format template for the Linux DVB DVR device node (`/dev/dvb/adapter%d/dvr%d`).
pub const DVR_DEVICE_FMT: &str = "/dev/dvb/adapter{}/dvr{}";

/// Maximum C buffer size used when formatting DVB device paths in `linux_dvb.c`.
pub const DVB_DEVICE_PATH_MAX: usize = 128;

/// Frontend lock timeout (`FRONTEND_LOCK_TIMEOUT = 10000000` us = 10 s).
pub const FRONTEND_LOCK_TIMEOUT: VlcTick = vlc_tick_from_sec(10);

/// Maximum number of demux filters (`MAX_DEMUX` in `dvb.h`).
pub const MAX_DEMUX: usize = 256;
/// MPEG-TS packet size (`TS_PACKET_SIZE` in `dvb.h`).
pub const TS_PACKET_SIZE: usize = 188;

/// Demux filter type constants from `dvb.h`.
pub const VIDEO0_TYPE: i32 = 1;
pub const AUDIO0_TYPE: i32 = 2;
pub const TELETEXT0_TYPE: i32 = 3;
pub const SUBTITLE0_TYPE: i32 = 4;
pub const PCR0_TYPE: i32 = 5;
pub const TYPE_INTERVAL: i32 = 5;
pub const OTHER_TYPE: i32 = 21;

/// DMX filter flag `DMX_IMMEDIATE_START`.
pub const DMX_IMMEDIATE_START: u32 = 4;

/// Formats `/dev/dvb/adapter<adapter>/demux<device>`, mirroring `snprintf(dmx, 128, DMX, ...)`.
pub fn dmx_device_path(adapter: u32, device: u32) -> (String, bool) {
    format_dvb_path("demux", adapter, device)
}

/// Formats `/dev/dvb/adapter<adapter>/frontend<device>`, mirroring `snprintf(frontend, 128, FRONTEND, ...)`.
pub fn frontend_device_path(adapter: u32, device: u32) -> (String, bool) {
    format_dvb_path("frontend", adapter, device)
}

/// Formats `/dev/dvb/adapter<adapter>/dvr<device>`, mirroring `snprintf(dvr, 128, DVR, ...)`.
pub fn dvr_device_path(adapter: u32, device: u32) -> (String, bool) {
    format_dvb_path("dvr", adapter, device)
}

fn format_dvb_path(kind: &str, adapter: u32, device: u32) -> (String, bool) {
    let full = format!("/dev/dvb/adapter{adapter}/{kind}{device}");
    if full.len() >= DVB_DEVICE_PATH_MAX {
        let truncated = full.chars().take(DVB_DEVICE_PATH_MAX - 1).collect();
        (truncated, true)
    } else {
        (full, false)
    }
}

/// Linux DVB frontend type (`fe_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FeType {
    #[default]
    Qpsk,
    Qam,
    Ofdm,
    Atsc,
}

impl FeType {
    /// Returns the human-readable tuner standard string used in `FrontendOpen` diagnostics.
    pub const fn as_standard_str(self) -> &'static str {
        match self {
            Self::Qpsk => "DVB-S",
            Self::Qam => "DVB-C",
            Self::Ofdm => "DVB-T",
            Self::Atsc => "ATSC",
        }
    }
}

/// Linux DVB frontend status bitmask (`fe_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct FeStatus(pub u32);

impl FeStatus {
    pub const NONE: Self = Self(0);
    pub const FE_HAS_SIGNAL: u32 = 0x01;
    pub const FE_HAS_CARRIER: u32 = 0x02;
    pub const FE_HAS_VITERBI: u32 = 0x04;
    pub const FE_HAS_SYNC: u32 = 0x08;
    pub const FE_HAS_LOCK: u32 = 0x10;
    pub const FE_TIMEDOUT: u32 = 0x20;
    pub const FE_REINIT: u32 = 0x40;

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) != 0
    }

    pub const fn xor(self, other: Self) -> Self {
        Self(self.0 ^ other.0)
    }
}

/// Linux DVB frontend capability bitmask (`fe_caps_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct FeCaps(pub u32);

impl FeCaps {
    pub const FE_IS_STUPID: u32 = 0;
    pub const FE_CAN_INVERSION_AUTO: u32 = 0x1;
    pub const FE_CAN_FEC_1_2: u32 = 0x2;
    pub const FE_CAN_FEC_2_3: u32 = 0x4;
    pub const FE_CAN_FEC_3_4: u32 = 0x8;
    pub const FE_CAN_FEC_4_5: u32 = 0x10;
    pub const FE_CAN_FEC_5_6: u32 = 0x20;
    pub const FE_CAN_FEC_6_7: u32 = 0x40;
    pub const FE_CAN_FEC_7_8: u32 = 0x80;
    pub const FE_CAN_FEC_8_9: u32 = 0x100;
    pub const FE_CAN_FEC_AUTO: u32 = 0x200;
    pub const FE_CAN_QPSK: u32 = 0x400;
    pub const FE_CAN_QAM_16: u32 = 0x800;
    pub const FE_CAN_QAM_32: u32 = 0x1000;
    pub const FE_CAN_QAM_64: u32 = 0x2000;
    pub const FE_CAN_QAM_128: u32 = 0x4000;
    pub const FE_CAN_QAM_256: u32 = 0x8000;
    pub const FE_CAN_QAM_AUTO: u32 = 0x10000;
    pub const FE_CAN_TRANSMISSION_MODE_AUTO: u32 = 0x20000;
    pub const FE_CAN_BANDWIDTH_AUTO: u32 = 0x40000;
    pub const FE_CAN_GUARD_INTERVAL_AUTO: u32 = 0x80000;
    pub const FE_CAN_HIERARCHY_AUTO: u32 = 0x100000;
    pub const FE_CAN_8VSB: u32 = 0x200000;
    pub const FE_CAN_16VSB: u32 = 0x400000;
    pub const FE_HAS_EXTENDED_CAPS: u32 = 0x800000;
    pub const FE_CAN_TURBO_FEC: u32 = 0x8000000;
    pub const FE_CAN_2G_MODULATION: u32 = 0x10000000;
    pub const FE_CAN_RECOVER: u32 = 0x40000000;
    pub const FE_CAN_MUTE_TS: u32 = 0x80000000;

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) != 0
    }
}

/// Spectral inversion (`fe_spectral_inversion_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FeSpectralInversion {
    InversionOff,
    InversionOn,
    #[default]
    InversionAuto,
}

/// LNB SEC voltage (`fe_sec_voltage_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FeSecVoltage {
    SecVoltage13,
    SecVoltage18,
    #[default]
    SecVoltageOff,
}

/// LNB SEC continuous tone mode (`fe_sec_tone_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FeSecToneMode {
    SecToneOn,
    #[default]
    SecToneOff,
}

/// DiSEqC mini-burst selection (`fe_sec_mini_cmd_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FeSecMiniCmd {
    SecMiniA,
    SecMiniB,
}

/// Inner FEC code rate (`fe_code_rate_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FeCodeRate {
    #[default]
    FecNone,
    Fec1_2,
    Fec2_3,
    Fec3_4,
    Fec4_5,
    Fec5_6,
    Fec6_7,
    Fec7_8,
    Fec8_9,
    FecAuto,
}

/// Constellation / modulation (`fe_modulation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FeModulation {
    Qpsk,
    Qam16,
    Qam32,
    Qam64,
    Qam128,
    Qam256,
    #[default]
    QamAuto,
    Vsb8,
    Vsb16,
}

/// OFDM channel bandwidth (`fe_bandwidth_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FeBandwidth {
    Bandwidth8Mhz,
    Bandwidth7Mhz,
    Bandwidth6Mhz,
    #[default]
    BandwidthAuto,
}

/// OFDM transmission mode (`fe_transmit_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FeTransmitMode {
    TransmissionMode2k,
    TransmissionMode8k,
    #[default]
    TransmissionModeAuto,
}

/// OFDM guard interval (`fe_guard_interval_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FeGuardInterval {
    GuardInterval1_32,
    GuardInterval1_16,
    GuardInterval1_8,
    GuardInterval1_4,
    #[default]
    GuardIntervalAuto,
}

/// OFDM hierarchy (`fe_hierarchy_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FeHierarchy {
    HierarchyNone,
    Hierarchy1,
    Hierarchy2,
    Hierarchy4,
    #[default]
    HierarchyAuto,
}

/// Demux input source (`dmx_input_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DmxInput {
    #[default]
    DmxInFrontend,
    DmxInDvr,
}

/// Demux output sink (`dmx_output_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DmxOutput {
    DmxOutDecoder,
    DmxOutTap,
    #[default]
    DmxOutTsTap,
    DmxOutTsDemuxTap,
}

/// Demux PES filter stream type (`dmx_pes_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DmxPesType {
    DmxPesAudio0,
    DmxPesVideo0,
    DmxPesTeletext0,
    DmxPesSubtitle0,
    DmxPesPcr0,
    DmxPesAudio1,
    DmxPesVideo1,
    DmxPesTeletext1,
    DmxPesSubtitle1,
    DmxPesPcr1,
    DmxPesAudio2,
    DmxPesVideo2,
    DmxPesTeletext2,
    DmxPesSubtitle2,
    DmxPesPcr2,
    DmxPesAudio3,
    DmxPesVideo3,
    DmxPesTeletext3,
    DmxPesSubtitle3,
    DmxPesPcr3,
    #[default]
    DmxPesOther,
}

/// Parameters passed to `DMX_SET_PES_FILTER` (`struct dmx_pes_filter_params`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DmxPesFilterParams {
    pub pid: u16,
    pub input: DmxInput,
    pub output: DmxOutput,
    pub pes_type: DmxPesType,
    pub flags: u32,
}

/// DiSEqC master command (`struct dvb_diseqc_master_cmd`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbDiseqcMasterCmd {
    pub msg: [u8; 6],
    pub msg_len: u8,
}

/// DiSEqC command wrapper with optional post-send delay (`struct diseqc_cmd_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DiseqcCmd {
    pub cmd: DvbDiseqcMasterCmd,
    pub wait: u32,
}

/// Frontend device descriptor (`struct dvb_frontend_info`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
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
    pub notifier_delay: u32,
    pub caps: FeCaps,
}

/// Per-standard tuning parameters union (`dvb_frontend_parameters::u`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FrontendTuningUnion {
    Qpsk {
        symbol_rate: u32,
        fec_inner: FeCodeRate,
    },
    Qam {
        symbol_rate: u32,
        fec_inner: FeCodeRate,
        modulation: FeModulation,
    },
    Ofdm {
        bandwidth: FeBandwidth,
        code_rate_hp: FeCodeRate,
        code_rate_lp: FeCodeRate,
        constellation: FeModulation,
        transmission_mode: FeTransmitMode,
        guard_interval: FeGuardInterval,
        hierarchy_information: FeHierarchy,
    },
    Vsb {
        modulation: FeModulation,
    },
}

/// Frontend tuning request (`struct dvb_frontend_parameters`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbFrontendParameters {
    pub frequency: u32,
    pub inversion: FeSpectralInversion,
    pub u: FrontendTuningUnion,
}

/// Frontend status event (`struct dvb_frontend_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbFrontendEvent {
    pub status: FeStatus,
    pub parameters: Option<DvbFrontendParameters>,
}

/// Frontend signal statistics (`frontend_statistic_t` in `dvb.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FrontendStatistic {
    pub snr: i32,
    pub ber: i32,
    pub signal_strength: i32,
}

/// Frontend lock/carrier/signal booleans (`frontend_status_t` in `dvb.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FrontendStatus {
    pub has_signal: bool,
    pub has_carrier: bool,
    pub has_lock: bool,
}

/// Internal frontend handle state (`struct frontend_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Frontend {
    pub last_status: FeStatus,
    pub info: DvbFrontendInfo,
}

/// Linux DVB system state (`dvb_sys_t` in `dvb.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbSys {
    pub dvr_handle: i32,
    pub frontend_handle: i32,
    pub frontend: Option<Frontend>,
}

impl Default for DvbSys {
    fn default() -> Self {
        Self {
            dvr_handle: -1,
            frontend_handle: -1,
            frontend: None,
        }
    }
}

/// Scan type (`scan_type_t` in `scan.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ScanType {
    #[default]
    None,
    DvbT,
    DvbS,
    DvbC,
}

/// Scanlist format (`scan_parameter_t::scanlist_format` in `scan.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ScanListFormat {
    #[default]
    FormatDvbV3,
    FormatDvbV5,
}

/// Frequency scan bounds (`scan_parameter_t::frequency` in `scan.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ScanFrequencyRange {
    pub min: u32,
    pub max: u32,
    pub step: u32,
}

/// Bandwidth scan bounds (`scan_parameter_t::bandwidth` in `scan.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ScanBandwidthRange {
    pub min: u32,
    pub max: u32,
}

/// Scan parameters populated by `FrontendFillScanParameter` (`scan_parameter_t` in `scan.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ScanParameter {
    pub scan_type: ScanType,
    pub exhaustive: bool,
    pub use_nit: bool,
    pub free_only: bool,
    pub modulation_set: bool,
    pub symbolrate: u32,
    pub frequency: ScanFrequencyRange,
    pub bandwidth: ScanBandwidthRange,
    pub scanlist_file: Option<String>,
    pub scanlist_format: ScanListFormat,
}

/// Log severity level for `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DvbLogLevel {
    Dbg,
    Warn,
    Err,
}

/// Recorded log message from DVB control operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbLogEntry {
    pub level: DvbLogLevel,
    pub message: String,
}

/// VLC access object variable store and logger abstraction (`vlc_object_t *p_access`).
#[derive(Debug, Clone, Default)]
pub struct DvbAccessObject {
    vars: HashMap<String, VlcValue>,
    sysdata_dir: Option<String>,
    logs: Vec<DvbLogEntry>,
}

impl DvbAccessObject {
    /// Creates an access variable context initialized with `linux_dvb.c` defaults.
    pub fn new() -> Self {
        let mut vars = HashMap::new();
        vars.insert("dvb-adapter".to_string(), VlcValue::Int(0));
        vars.insert("dvb-device".to_string(), VlcValue::Int(0));
        vars.insert("dvb-probe".to_string(), VlcValue::Bool(true));
        vars.insert("dvb-inversion".to_string(), VlcValue::Int(2));
        vars.insert("dvb-voltage".to_string(), VlcValue::Int(13));
        vars.insert("dvb-tone".to_string(), VlcValue::Int(-1));
        vars.insert("dvb-frequency".to_string(), VlcValue::Int(0));
        vars.insert("dvb-lnb-slof".to_string(), VlcValue::Int(0));
        vars.insert("dvb-lnb-lof1".to_string(), VlcValue::Int(0));
        vars.insert("dvb-lnb-lof2".to_string(), VlcValue::Int(0));
        vars.insert("dvb-high-voltage".to_string(), VlcValue::Bool(false));
        vars.insert("dvb-satno".to_string(), VlcValue::Int(0));
        vars.insert("dvb-srate".to_string(), VlcValue::Int(27_500_000));
        vars.insert("dvb-bandwidth".to_string(), VlcValue::Int(0));
        vars.insert("dvb-transmission".to_string(), VlcValue::Int(0));
        vars.insert("dvb-hierarchy".to_string(), VlcValue::Int(0));
        Self {
            vars,
            sysdata_dir: Some("/usr/share/vlc".to_string()),
            logs: Vec::new(),
        }
    }

    pub fn set_sysdata_dir(&mut self, dir: Option<String>) {
        self.sysdata_dir = dir;
    }

    pub fn config_get_sys_path(&self, subdir: &str) -> Option<String> {
        self.sysdata_dir.as_ref().map(|base| {
            let trimmed = base.trim_end_matches('/');
            if subdir.is_empty() {
                trimmed.to_string()
            } else {
                format!("{trimmed}/{subdir}")
            }
        })
    }

    pub fn var_set_integer(&mut self, name: &str, value: i64) {
        self.vars.insert(name.to_string(), VlcValue::Int(value));
    }

    pub fn var_get_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    pub fn var_set_bool(&mut self, name: &str, value: bool) {
        self.vars.insert(name.to_string(), VlcValue::Bool(value));
    }

    pub fn var_get_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => *v,
            _ => false,
        }
    }

    pub fn var_set_string(&mut self, name: &str, value: impl Into<String>) {
        self.vars
            .insert(name.to_string(), VlcValue::String(value.into()));
    }

    pub fn var_inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn msg_dbg(&mut self, message: impl Into<String>) {
        self.logs.push(DvbLogEntry {
            level: DvbLogLevel::Dbg,
            message: message.into(),
        });
    }

    pub fn msg_warn(&mut self, message: impl Into<String>) {
        self.logs.push(DvbLogEntry {
            level: DvbLogLevel::Warn,
            message: message.into(),
        });
    }

    pub fn msg_err(&mut self, message: impl Into<String>) {
        self.logs.push(DvbLogEntry {
            level: DvbLogLevel::Err,
            message: message.into(),
        });
    }

    pub fn logs(&self) -> &[DvbLogEntry] {
        &self.logs
    }
}

/// Device I/O error classification for DVB backend operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DvbIoError {
    /// Non-blocking `EWOULDBLOCK` / `EAGAIN` when draining `FE_GET_EVENT`.
    WouldBlock,
    /// Underlying OS or hardware error description.
    Errno(String),
}

/// Pure-Rust device backend trait abstracting Linux DVB `open`/`close`/`ioctl`/`fcntl` calls.
pub trait DvbBackend {
    fn open_frontend(&mut self, path: &str) -> Result<i32, DvbIoError>;
    fn open_demux(&mut self, path: &str) -> Result<i32, DvbIoError>;
    fn open_dvr(&mut self, path: &str) -> Result<i32, DvbIoError>;
    fn close_fd(&mut self, fd: i32);
    fn set_nonblock(&mut self, fd: i32) -> Result<(), DvbIoError>;

    fn fe_get_info(&mut self, fd: i32) -> Result<DvbFrontendInfo, DvbIoError>;
    fn fe_get_event(&mut self, fd: i32) -> Result<DvbFrontendEvent, DvbIoError>;
    fn fe_set_frontend(&mut self, fd: i32, params: &DvbFrontendParameters) -> Result<(), DvbIoError>;

    fn fe_read_ber(&mut self, fd: i32) -> Result<i32, DvbIoError>;
    fn fe_read_signal_strength(&mut self, fd: i32) -> Result<i32, DvbIoError>;
    fn fe_read_snr(&mut self, fd: i32) -> Result<i32, DvbIoError>;

    fn fe_set_tone(&mut self, fd: i32, tone: FeSecToneMode) -> Result<(), DvbIoError>;
    fn fe_set_voltage(&mut self, fd: i32, voltage: FeSecVoltage) -> Result<(), DvbIoError>;
    fn fe_enable_high_lnb_voltage(&mut self, fd: i32, enable: bool) -> Result<(), DvbIoError>;
    fn fe_diseqc_send_master_cmd(&mut self, fd: i32, cmd: &DvbDiseqcMasterCmd) -> Result<(), DvbIoError>;
    fn fe_diseqc_send_burst(&mut self, fd: i32, cmd: FeSecMiniCmd) -> Result<(), DvbIoError>;

    fn dmx_set_pes_filter(&mut self, fd: i32, params: &DmxPesFilterParams) -> Result<(), DvbIoError>;
    fn dmx_stop(&mut self, fd: i32) -> Result<(), DvbIoError>;

    fn sleep_tick(&mut self, duration: VlcTick);
}

/// Deterministic in-memory DVB backend suitable for pure-Rust simulation and unit testing.
#[derive(Debug, Clone)]
pub struct InMemoryDvbBackend {
    next_fd: i32,
    pub frontend_info: DvbFrontendInfo,
    pub events: VecDeque<DvbFrontendEvent>,
    pub ber: Result<i32, DvbIoError>,
    pub signal_strength: Result<i32, DvbIoError>,
    pub snr: Result<i32, DvbIoError>,
    pub high_lnb_voltage_supported: bool,
    pub nonblock_fails: bool,
    pub opened_paths: Vec<(i32, String)>,
    pub closed_fds: Vec<i32>,
    pub tuned_params: Vec<DvbFrontendParameters>,
    pub tones_set: Vec<FeSecToneMode>,
    pub voltages_set: Vec<FeSecVoltage>,
    pub diseqc_cmds: Vec<DvbDiseqcMasterCmd>,
    pub diseqc_bursts: Vec<FeSecMiniCmd>,
    pub pes_filters: Vec<(i32, DmxPesFilterParams)>,
    pub stopped_demux_fds: Vec<i32>,
    pub slept_ticks: Vec<VlcTick>,
    pub fail_open_frontend: Option<String>,
    pub fail_set_frontend: Option<String>,
}

impl Default for InMemoryDvbBackend {
    fn default() -> Self {
        Self {
            next_fd: 10,
            frontend_info: DvbFrontendInfo {
                name: "Virtual DVB Frontend".to_string(),
                fe_type: FeType::Qpsk,
                frequency_min: 950_000,
                frequency_max: 2_150_000,
                frequency_stepsize: 1_000,
                frequency_tolerance: 0,
                symbol_rate_min: 1_000_000,
                symbol_rate_max: 45_000_000,
                symbol_rate_tolerance: 500,
                notifier_delay: 0,
                caps: FeCaps(
                    FeCaps::FE_CAN_INVERSION_AUTO
                        | FeCaps::FE_CAN_FEC_AUTO
                        | FeCaps::FE_CAN_QPSK
                        | FeCaps::FE_CAN_QAM_AUTO,
                ),
            },
            events: VecDeque::new(),
            ber: Ok(0),
            signal_strength: Ok(42_000),
            snr: Ok(31_500),
            high_lnb_voltage_supported: true,
            nonblock_fails: false,
            opened_paths: Vec::new(),
            closed_fds: Vec::new(),
            tuned_params: Vec::new(),
            tones_set: Vec::new(),
            voltages_set: Vec::new(),
            diseqc_cmds: Vec::new(),
            diseqc_bursts: Vec::new(),
            pes_filters: Vec::new(),
            stopped_demux_fds: Vec::new(),
            slept_ticks: Vec::new(),
            fail_open_frontend: None,
            fail_set_frontend: None,
        }
    }
}

impl InMemoryDvbBackend {
    fn alloc_fd(&mut self, path: &str) -> i32 {
        let fd = self.next_fd;
        self.next_fd += 1;
        self.opened_paths.push((fd, path.to_string()));
        fd
    }
}

impl DvbBackend for InMemoryDvbBackend {
    fn open_frontend(&mut self, path: &str) -> Result<i32, DvbIoError> {
        if let Some(err) = &self.fail_open_frontend {
            return Err(DvbIoError::Errno(err.clone()));
        }
        Ok(self.alloc_fd(path))
    }

    fn open_demux(&mut self, path: &str) -> Result<i32, DvbIoError> {
        Ok(self.alloc_fd(path))
    }

    fn open_dvr(&mut self, path: &str) -> Result<i32, DvbIoError> {
        Ok(self.alloc_fd(path))
    }

    fn close_fd(&mut self, fd: i32) {
        self.closed_fds.push(fd);
    }

    fn set_nonblock(&mut self, _fd: i32) -> Result<(), DvbIoError> {
        if self.nonblock_fails {
            Err(DvbIoError::Errno("EINVAL".to_string()))
        } else {
            Ok(())
        }
    }

    fn fe_get_info(&mut self, _fd: i32) -> Result<DvbFrontendInfo, DvbIoError> {
        Ok(self.frontend_info.clone())
    }

    fn fe_get_event(&mut self, _fd: i32) -> Result<DvbFrontendEvent, DvbIoError> {
        self.events.pop_front().ok_or(DvbIoError::WouldBlock)
    }

    fn fe_set_frontend(&mut self, _fd: i32, params: &DvbFrontendParameters) -> Result<(), DvbIoError> {
        if let Some(err) = &self.fail_set_frontend {
            return Err(DvbIoError::Errno(err.clone()));
        }
        self.tuned_params.push(*params);
        Ok(())
    }

    fn fe_read_ber(&mut self, _fd: i32) -> Result<i32, DvbIoError> {
        self.ber.clone()
    }

    fn fe_read_signal_strength(&mut self, _fd: i32) -> Result<i32, DvbIoError> {
        self.signal_strength.clone()
    }

    fn fe_read_snr(&mut self, _fd: i32) -> Result<i32, DvbIoError> {
        self.snr.clone()
    }

    fn fe_set_tone(&mut self, _fd: i32, tone: FeSecToneMode) -> Result<(), DvbIoError> {
        self.tones_set.push(tone);
        Ok(())
    }

    fn fe_set_voltage(&mut self, _fd: i32, voltage: FeSecVoltage) -> Result<(), DvbIoError> {
        self.voltages_set.push(voltage);
        Ok(())
    }

    fn fe_enable_high_lnb_voltage(&mut self, _fd: i32, enable: bool) -> Result<(), DvbIoError> {
        if !self.high_lnb_voltage_supported && enable {
            Err(DvbIoError::Errno("EOPNOTSUPP".to_string()))
        } else {
            Ok(())
        }
    }

    fn fe_diseqc_send_master_cmd(&mut self, _fd: i32, cmd: &DvbDiseqcMasterCmd) -> Result<(), DvbIoError> {
        self.diseqc_cmds.push(*cmd);
        Ok(())
    }

    fn fe_diseqc_send_burst(&mut self, _fd: i32, cmd: FeSecMiniCmd) -> Result<(), DvbIoError> {
        self.diseqc_bursts.push(cmd);
        Ok(())
    }

    fn dmx_set_pes_filter(&mut self, fd: i32, params: &DmxPesFilterParams) -> Result<(), DvbIoError> {
        self.pes_filters.push((fd, *params));
        Ok(())
    }

    fn dmx_stop(&mut self, fd: i32) -> Result<(), DvbIoError> {
        self.stopped_demux_fds.push(fd);
        Ok(())
    }

    fn sleep_tick(&mut self, duration: VlcTick) {
        self.slept_ticks.push(duration);
    }
}

/// Opens the frontend device and determines its capabilities (`FrontendOpen`).
pub fn frontend_open<B: DvbBackend>(
    access: &mut DvbAccessObject,
    sys: &mut DvbSys,
    backend: &mut B,
    access_scheme: &str,
) -> VlcResult<()> {
    let adapter = access.var_get_integer("dvb-adapter").max(0) as u32;
    let device = access.var_get_integer("dvb-device").max(0) as u32;
    let probe = access.var_get_bool("dvb-probe");

    let (frontend_path, truncated) = frontend_device_path(adapter, device);
    if truncated {
        access.msg_err("snprintf() truncated string for FRONTEND");
    }

    let mut frontend = Frontend::default();
    access.msg_dbg(format!("Opening device {frontend_path}"));
    let fd = match backend.open_frontend(&frontend_path) {
        Ok(fd) => fd,
        Err(err) => {
            let detail = match err {
                DvbIoError::WouldBlock => "EWOULDBLOCK".to_string(),
                DvbIoError::Errno(e) => e,
            };
            access.msg_err(format!("FrontEndOpen: opening device failed: {detail}"));
            return Err(VlcError::Generic(format!("opening frontend failed: {detail}")));
        }
    };

    sys.frontend_handle = fd;
    sys.frontend = Some(frontend.clone());

    if probe {
        if let Err(err) = frontend_info(access, sys, backend) {
            backend.close_fd(sys.frontend_handle);
            sys.frontend_handle = -1;
            sys.frontend = None;
            return Err(err);
        }

        let fe_type = sys
            .frontend
            .as_ref()
            .map(|f| f.info.fe_type)
            .unwrap_or(FeType::Qpsk);
        let real_name = fe_type.as_standard_str();

        let expected = if (access_scheme.starts_with("qpsk")
            || access_scheme.starts_with("dvb-s")
            || access_scheme.starts_with("satellite"))
            && fe_type != FeType::Qpsk
        {
            Some("DVB-S")
        } else if (access_scheme.starts_with("cable") || access_scheme.starts_with("dvb-c"))
            && fe_type != FeType::Qam
        {
            Some("DVB-C")
        } else if (access_scheme.starts_with("terrestrial") || access_scheme.starts_with("dvb-t"))
            && fe_type != FeType::Ofdm
        {
            Some("DVB-T")
        } else if access_scheme.starts_with("atsc") && fe_type != FeType::Atsc {
            Some("ATSC")
        } else {
            None
        };

        if let Some(expected_str) = expected {
            access.msg_err(format!(
                "requested type {expected_str} not supported by {real_name} tuner"
            ));
            backend.close_fd(sys.frontend_handle);
            sys.frontend_handle = -1;
            sys.frontend = None;
            return Err(VlcError::Generic(format!(
                "requested type {expected_str} not supported by {real_name} tuner"
            )));
        }
    } else {
        access.msg_dbg("using default values for frontend info");
        access.msg_dbg(format!("method of access is {access_scheme}"));

        frontend.info.fe_type = if access_scheme.starts_with("qpsk") || access_scheme.starts_with("dvb-s") {
            FeType::Qpsk
        } else if access_scheme.starts_with("cable") || access_scheme.starts_with("dvb-c") {
            FeType::Qam
        } else if access_scheme.starts_with("terrestrial") || access_scheme.starts_with("dvb-t") {
            FeType::Ofdm
        } else if access_scheme.starts_with("atsc") {
            FeType::Atsc
        } else {
            FeType::Qpsk
        };

        sys.frontend = Some(frontend);
    }

    Ok(())
}

/// Closes the frontend device (`FrontendClose`).
pub fn frontend_close<B: DvbBackend>(
    _access: &mut DvbAccessObject,
    sys: &mut DvbSys,
    backend: &mut B,
) {
    if sys.frontend.is_some() {
        if sys.frontend_handle >= 0 {
            backend.close_fd(sys.frontend_handle);
            sys.frontend_handle = -1;
        }
        sys.frontend = None;
    }
}

/// Tunes the active frontend (`FrontendSet`).
pub fn frontend_set<B: DvbBackend>(
    access: &mut DvbAccessObject,
    sys: &mut DvbSys,
    backend: &mut B,
) -> VlcResult<()> {
    let fe_type = sys
        .frontend
        .as_ref()
        .ok_or(VlcError::NoObj)?
        .info
        .fe_type;

    match fe_type {
        FeType::Qpsk => {
            if let Err(e) = frontend_set_qpsk(access, sys, backend) {
                access.msg_err("DVB-S tuning error");
                return Err(e);
            }
        }
        FeType::Qam => {
            if let Err(e) = frontend_set_qam(access, sys, backend) {
                access.msg_err("DVB-C tuning error");
                return Err(e);
            }
        }
        FeType::Ofdm => {
            if let Err(e) = frontend_set_ofdm(access, sys, backend) {
                access.msg_err("DVB-T tuning error");
                return Err(e);
            }
        }
        FeType::Atsc => {
            if let Err(e) = frontend_set_atsc(access, sys, backend) {
                access.msg_err("ATSC tuning error");
                return Err(e);
            }
        }
    }

    if let Some(fe) = sys.frontend.as_mut() {
        fe.last_status = FeStatus::empty();
    }
    Ok(())
}

/// Polls pending frontend events and logs status transitions (`FrontendPoll`).
pub fn frontend_poll<B: DvbBackend>(
    access: &mut DvbAccessObject,
    sys: &mut DvbSys,
    backend: &mut B,
) {
    loop {
        let event = match backend.fe_get_event(sys.frontend_handle) {
            Ok(ev) => ev,
            Err(DvbIoError::WouldBlock) => return,
            Err(DvbIoError::Errno(e)) => {
                access.msg_err(format!("frontend event error: {e}"));
                return;
            }
        };

        let status = event.status;
        let last_status = match sys.frontend.as_mut() {
            Some(fe) => {
                let prev = fe.last_status;
                fe.last_status = status;
                prev
            }
            None => return,
        };
        let diff = status.xor(last_status);

        if diff.contains(FeStatus::FE_HAS_SIGNAL) {
            if status.contains(FeStatus::FE_HAS_SIGNAL) {
                access.msg_dbg("frontend has acquired signal");
            } else {
                access.msg_dbg("frontend has lost signal");
            }
        }

        if diff.contains(FeStatus::FE_HAS_CARRIER) {
            if status.contains(FeStatus::FE_HAS_CARRIER) {
                access.msg_dbg("frontend has acquired carrier");
            } else {
                access.msg_dbg("frontend has lost carrier");
            }
        }

        if diff.contains(FeStatus::FE_HAS_VITERBI) {
            if status.contains(FeStatus::FE_HAS_VITERBI) {
                access.msg_dbg("frontend has acquired stable FEC");
            } else {
                access.msg_dbg("frontend has lost FEC");
            }
        }

        if diff.contains(FeStatus::FE_HAS_SYNC) {
            if status.contains(FeStatus::FE_HAS_SYNC) {
                access.msg_dbg("frontend has acquired sync");
            } else {
                access.msg_dbg("frontend has lost sync");
            }
        }

        if diff.contains(FeStatus::FE_HAS_LOCK) {
            if status.contains(FeStatus::FE_HAS_LOCK) {
                access.msg_dbg("frontend has acquired lock");
                if let Ok(stat) = frontend_get_statistic(sys, backend) {
                    if stat.ber >= 0 {
                        access.msg_dbg(format!("- Bit error rate: {}", stat.ber));
                    }
                    if stat.signal_strength >= 0 {
                        access.msg_dbg(format!("- Signal strength: {}", stat.signal_strength));
                    }
                    if stat.snr >= 0 {
                        access.msg_dbg(format!("- SNR: {}", stat.snr));
                    }
                }
            } else {
                access.msg_dbg("frontend has lost lock");
            }
        }

        if diff.contains(FeStatus::FE_REINIT) && status.contains(FeStatus::FE_REINIT) {
            access.msg_warn("reiniting frontend");
            let _ = frontend_set(access, sys, backend);
        }
    }
}

/// Reads BER, signal strength, and SNR while locked (`FrontendGetStatistic`).
pub fn frontend_get_statistic<B: DvbBackend>(
    sys: &DvbSys,
    backend: &mut B,
) -> VlcResult<FrontendStatistic> {
    let fe = sys.frontend.as_ref().ok_or(VlcError::NoObj)?;
    if !fe.last_status.contains(FeStatus::FE_HAS_LOCK) {
        return Err(VlcError::Generic("frontend has no lock".to_string()));
    }

    let ber = backend.fe_read_ber(sys.frontend_handle).unwrap_or(-1);
    let signal_strength = backend
        .fe_read_signal_strength(sys.frontend_handle)
        .unwrap_or(-1);
    let snr = backend.fe_read_snr(sys.frontend_handle).unwrap_or(-1);

    Ok(FrontendStatistic {
        snr,
        ber,
        signal_strength,
    })
}

/// Extracts current boolean signal/carrier/lock status (`FrontendGetStatus`).
pub fn frontend_get_status(sys: &DvbSys) -> FrontendStatus {
    match sys.frontend.as_ref() {
        Some(fe) => FrontendStatus {
            has_signal: fe.last_status.contains(FeStatus::FE_HAS_SIGNAL),
            has_carrier: fe.last_status.contains(FeStatus::FE_HAS_CARRIER),
            has_lock: fe.last_status.contains(FeStatus::FE_HAS_LOCK),
        },
        None => FrontendStatus::default(),
    }
}

fn scan_parameters_dvb_s(
    access: &DvbAccessObject,
    frontend: &Frontend,
    scan: &mut ScanParameter,
) -> VlcResult<()> {
    scan.scan_type = ScanType::DvbS;
    scan.frequency.min = frontend.info.frequency_min;
    scan.frequency.max = frontend.info.frequency_max;

    if let Some(name) = access.var_inherit_string("dvb-satellite") {
        scan.scanlist_file = access
            .config_get_sys_path("dvb/dvb-s")
            .map(|data_dir| format!("{data_dir}/{name}"));
        scan.scanlist_format = ScanListFormat::FormatDvbV3;
    }

    Ok(())
}

fn scan_parameters_dvb_c(
    access: &DvbAccessObject,
    frontend: &Frontend,
    scan: &mut ScanParameter,
) -> VlcResult<()> {
    scan.scan_type = ScanType::DvbC;
    scan.exhaustive = false;
    scan.frequency.min = frontend.info.frequency_min;
    scan.frequency.max = frontend.info.frequency_max;
    scan.frequency.step = frontend.info.frequency_stepsize;
    scan.modulation_set = frontend.info.caps.contains(FeCaps::FE_CAN_QAM_AUTO);
    scan.symbolrate = access.var_get_integer("dvb-srate").max(0) as u32;
    Ok(())
}

fn scan_parameters_dvb_t(
    access: &DvbAccessObject,
    frontend: &Frontend,
    scan: &mut ScanParameter,
) -> VlcResult<()> {
    scan.scan_type = ScanType::DvbT;
    scan.exhaustive = false;
    scan.scanlist_file = access.var_inherit_string("dvb-scanlist");
    scan.scanlist_format = ScanListFormat::FormatDvbV5;
    scan.frequency.min = frontend.info.frequency_min;
    scan.frequency.max = frontend.info.frequency_max;
    scan.frequency.step = frontend.info.frequency_stepsize;
    Ok(())
}

/// Populates scan parameters for DVB-T/C/S (`FrontendFillScanParameter`).
pub fn frontend_fill_scan_parameter(
    access: &mut DvbAccessObject,
    sys: &DvbSys,
    scan: &mut ScanParameter,
) -> VlcResult<()> {
    let frontend = sys.frontend.as_ref().ok_or(VlcError::NoObj)?;
    match frontend.info.fe_type {
        FeType::Ofdm => scan_parameters_dvb_t(access, frontend, scan),
        FeType::Qam => scan_parameters_dvb_c(access, frontend, scan),
        FeType::Qpsk => scan_parameters_dvb_s(access, frontend, scan),
        FeType::Atsc => {
            access.msg_err("frontend scanning not supported");
            Err(VlcError::Unsupported(
                "frontend scanning not supported".to_string(),
            ))
        }
    }
}

fn frontend_info<B: DvbBackend>(
    access: &mut DvbAccessObject,
    sys: &mut DvbSys,
    backend: &mut B,
) -> VlcResult<()> {
    let info = match backend.fe_get_info(sys.frontend_handle) {
        Ok(info) => info,
        Err(err) => {
            let detail = match err {
                DvbIoError::WouldBlock => "EWOULDBLOCK".to_string(),
                DvbIoError::Errno(e) => e,
            };
            access.msg_err(format!("frontend info request error: {detail}"));
            return Err(VlcError::Generic(format!(
                "frontend info request error: {detail}"
            )));
        }
    };

    access.msg_dbg("Frontend Info:");
    access.msg_dbg(format!("  name = {}", info.name));
    match info.fe_type {
        FeType::Qpsk => access.msg_dbg("  type = QPSK (DVB-S)"),
        FeType::Qam => access.msg_dbg("  type = QAM (DVB-C)"),
        FeType::Ofdm => access.msg_dbg("  type = OFDM (DVB-T)"),
        FeType::Atsc => access.msg_dbg("  type = ATSC (USA)"),
    }
    access.msg_dbg(format!("  frequency_min = {} (kHz)", info.frequency_min));
    access.msg_dbg(format!("  frequency_max = {} (kHz)", info.frequency_max));
    access.msg_dbg(format!(
        "  frequency_stepsize = {}",
        info.frequency_stepsize
    ));
    access.msg_dbg(format!(
        "  frequency_tolerance = {}",
        info.frequency_tolerance
    ));
    access.msg_dbg(format!("  symbol_rate_min = {} (kHz)", info.symbol_rate_min));
    access.msg_dbg(format!("  symbol_rate_max = {} (kHz)", info.symbol_rate_max));
    access.msg_dbg(format!(
        "  symbol_rate_tolerance (ppm) = {}",
        info.symbol_rate_tolerance
    ));
    access.msg_dbg(format!("  notifier_delay (ms) = {}", info.notifier_delay));

    access.msg_dbg("Frontend Info capability list:");
    if info.caps.0 == FeCaps::FE_IS_STUPID {
        access.msg_dbg("  no capabilities - frontend is stupid!");
    }
    const CAP_LABELS: &[(u32, &str)] = &[
        (FeCaps::FE_CAN_INVERSION_AUTO, "  inversion auto"),
        (FeCaps::FE_CAN_FEC_1_2, "  forward error correction 1/2"),
        (FeCaps::FE_CAN_FEC_2_3, "  forward error correction 2/3"),
        (FeCaps::FE_CAN_FEC_3_4, "  forward error correction 3/4"),
        (FeCaps::FE_CAN_FEC_4_5, "  forward error correction 4/5"),
        (FeCaps::FE_CAN_FEC_5_6, "  forward error correction 5/6"),
        (FeCaps::FE_CAN_FEC_6_7, "  forward error correction 6/7"),
        (FeCaps::FE_CAN_FEC_7_8, "  forward error correction 7/8"),
        (FeCaps::FE_CAN_FEC_8_9, "  forward error correction 8/9"),
        (FeCaps::FE_CAN_FEC_AUTO, "  forward error correction auto"),
        (FeCaps::FE_CAN_QPSK, "  QPSK modulation"),
        (FeCaps::FE_CAN_QAM_16, "  QAM 16 modulation"),
        (FeCaps::FE_CAN_QAM_32, "  QAM 32 modulation"),
        (FeCaps::FE_CAN_QAM_64, "  QAM 64 modulation"),
        (FeCaps::FE_CAN_QAM_128, "  QAM 128 modulation"),
        (FeCaps::FE_CAN_QAM_256, "  QAM 256 modulation"),
        (FeCaps::FE_CAN_QAM_AUTO, "  QAM auto modulation"),
        (
            FeCaps::FE_CAN_TRANSMISSION_MODE_AUTO,
            "  transmission mode auto",
        ),
        (FeCaps::FE_CAN_BANDWIDTH_AUTO, "  bandwidth mode auto"),
        (
            FeCaps::FE_CAN_GUARD_INTERVAL_AUTO,
            "  guard interval mode auto",
        ),
        (FeCaps::FE_CAN_HIERARCHY_AUTO, "  hierarchy mode auto"),
        (FeCaps::FE_CAN_8VSB, "  8-level VSB modulation"),
        (FeCaps::FE_CAN_16VSB, "  16-level VSB modulation"),
        (FeCaps::FE_HAS_EXTENDED_CAPS, "  extended capabilities"),
        (FeCaps::FE_CAN_TURBO_FEC, "  Turbo FEC modulation"),
        (
            FeCaps::FE_CAN_2G_MODULATION,
            "  2nd generation modulation (DVB-S2)",
        ),
        (FeCaps::FE_CAN_RECOVER, "  cable unplug recovery"),
        (FeCaps::FE_CAN_MUTE_TS, "  spurious TS muting"),
    ];
    for &(flag, label) in CAP_LABELS {
        if info.caps.contains(flag) {
            access.msg_dbg(label);
        }
    }
    access.msg_dbg("End of capability list");

    if let Some(fe) = sys.frontend.as_mut() {
        fe.info = info;
    }
    Ok(())
}

/// Decodes `"dvb-inversion"` (`DecodeInversion`).
pub fn decode_inversion(access: &mut DvbAccessObject) -> FeSpectralInversion {
    let val = access.var_get_integer("dvb-inversion");
    access.msg_dbg(format!("using inversion={val}"));
    match val {
        0 => FeSpectralInversion::InversionOff,
        1 => FeSpectralInversion::InversionOn,
        2 => FeSpectralInversion::InversionAuto,
        _ => {
            access.msg_dbg("dvb has inversion not set, using auto");
            FeSpectralInversion::InversionAuto
        }
    }
}

/// Decodes `"dvb-voltage"` (`DecodeVoltage`).
pub fn decode_voltage(access: &DvbAccessObject) -> FeSecVoltage {
    match access.var_get_integer("dvb-voltage") {
        0 => FeSecVoltage::SecVoltageOff,
        13 => FeSecVoltage::SecVoltage13,
        18 => FeSecVoltage::SecVoltage18,
        _ => FeSecVoltage::SecVoltageOff,
    }
}

/// Decodes `"dvb-tone"` (`DecodeTone`).
pub fn decode_tone(access: &DvbAccessObject) -> FeSecToneMode {
    match access.var_get_integer("dvb-tone") {
        0 => FeSecToneMode::SecToneOff,
        1 => FeSecToneMode::SecToneOn,
        _ => FeSecToneMode::SecToneOff,
    }
}

fn do_diseqc<B: DvbBackend>(
    access: &mut DvbAccessObject,
    sys: &DvbSys,
    backend: &mut B,
) -> VlcResult<()> {
    let frequency = access.var_get_integer("dvb-frequency");
    let lnb_slof = access.var_get_integer("dvb-lnb-slof");
    let tone_val = access.var_get_integer("dvb-tone");

    if tone_val == -1 {
        let computed = if frequency >= lnb_slof { 1 } else { 0 };
        access.var_set_integer("dvb-tone", computed);
    }

    let fe_voltage = decode_voltage(access);
    let fe_tone = decode_tone(access);

    if let Err(err) = backend.fe_set_tone(sys.frontend_handle, FeSecToneMode::SecToneOff) {
        access.msg_err(format!("switching tone off error: {err:?}"));
        return Err(VlcError::Generic("switching tone off failed".to_string()));
    }

    if let Err(err) = backend.fe_set_voltage(sys.frontend_handle, fe_voltage) {
        access.msg_err(format!("voltage error: {err:?}"));
        return Err(VlcError::Generic("setting LNB voltage failed".to_string()));
    }

    let high_voltage = access.var_get_bool("dvb-high-voltage");
    if let Err(err) = backend.fe_enable_high_lnb_voltage(sys.frontend_handle, high_voltage) {
        if high_voltage {
            access.msg_err(format!("high LNB voltage error: {err:?}"));
        }
    }

    backend.sleep_tick(vlc_tick_from_ms(15));

    let satno = access.var_get_integer("dvb-satno");
    if satno > 0 && satno < 5 {
        let mut cmd = DiseqcCmd {
            cmd: DvbDiseqcMasterCmd {
                msg: [0xe0, 0x10, 0x38, 0xf0, 0x00, 0x00],
                msg_len: 4,
            },
            wait: 0,
        };

        let sat_idx = (satno - 1) as u8;
        cmd.cmd.msg[3] = 0xf0
            | ((sat_idx.wrapping_mul(4)) & 0x0c)
            | if fe_voltage == FeSecVoltage::SecVoltage13 {
                0
            } else {
                2
            }
            | if fe_tone == FeSecToneMode::SecToneOn {
                1
            } else {
                0
            };

        if let Err(err) = backend.fe_diseqc_send_master_cmd(sys.frontend_handle, &cmd.cmd) {
            access.msg_err(format!("master command sending error: {err:?}"));
            return Err(VlcError::Generic("DiSEqC master command failed".to_string()));
        }

        backend.sleep_tick(vlc_tick_from_ms(15 + i64::from(cmd.wait)));

        let burst = if ((satno - 1) % 2) != 0 {
            FeSecMiniCmd::SecMiniB
        } else {
            FeSecMiniCmd::SecMiniA
        };
        if let Err(err) = backend.fe_diseqc_send_burst(sys.frontend_handle, burst) {
            access.msg_err(format!("burst sending error: {err:?}"));
            return Err(VlcError::Generic("DiSEqC burst failed".to_string()));
        }

        backend.sleep_tick(vlc_tick_from_ms(15));
    }

    if let Err(err) = backend.fe_set_tone(sys.frontend_handle, fe_tone) {
        let label = if fe_tone == FeSecToneMode::SecToneOn {
            "on"
        } else {
            "off"
        };
        access.msg_err(format!("switching tone {label} error: {err:?}"));
        return Err(VlcError::Generic("switching tone failed".to_string()));
    }

    backend.sleep_tick(vlc_tick_from_ms(50));
    Ok(())
}

fn drain_frontend_events<B: DvbBackend>(sys: &DvbSys, backend: &mut B) {
    while backend.fe_get_event(sys.frontend_handle).is_ok() {}
}

fn frontend_set_qpsk<B: DvbBackend>(
    access: &mut DvbAccessObject,
    sys: &DvbSys,
    backend: &mut B,
) -> VlcResult<()> {
    let mut frequency = access.var_get_integer("dvb-frequency");
    let mut lnb_slof = 0_i64;
    let lnb_lof1;
    let mut lnb_lof2 = 0_i64;

    let val = access.var_get_integer("dvb-lnb-lof1");
    if val == 0 {
        if (950_000..=2_150_000).contains(&frequency) {
            access.msg_dbg(format!("frequency {frequency} is in IF-band"));
            lnb_lof1 = 0;
        } else if (2_500_000..=2_700_000).contains(&frequency) {
            access.msg_dbg(format!("frequency {frequency} is in S-band"));
            lnb_lof1 = 3_650_000;
        } else if (3_400_000..=4_200_000).contains(&frequency) {
            access.msg_dbg(format!("frequency {frequency} is in C-band (lower)"));
            lnb_lof1 = 5_150_000;
        } else if (4_500_000..=4_800_000).contains(&frequency) {
            access.msg_dbg(format!("frequency {frequency} is in C-band (higher)"));
            lnb_lof1 = 5_950_000;
        } else if (10_700_000..=13_250_000).contains(&frequency) {
            access.msg_dbg(format!("frequency {frequency} is in Ku-band"));
            lnb_lof1 = 9_750_000;
            lnb_lof2 = 10_600_000;
            lnb_slof = 11_700_000;
        } else {
            access.msg_err(format!("frequency {frequency} is out of any known band"));
            access.msg_err("specify dvb-lnb-lof1 manually for the local oscillator frequency");
            return Err(VlcError::InvalidArg(format!(
                "frequency {frequency} out of known satellite bands"
            )));
        }

        access.var_set_integer("dvb-lnb-lof1", lnb_lof1);
        access.var_set_integer("dvb-lnb-lof2", lnb_lof2);
        access.var_set_integer("dvb-lnb-slof", lnb_slof);
    } else {
        lnb_lof1 = val;
        lnb_lof2 = access.var_get_integer("dvb-lnb-lof2");
        lnb_slof = access.var_get_integer("dvb-lnb-slof");
    }

    if lnb_slof != 0 && frequency >= lnb_slof {
        frequency -= lnb_lof2;
    } else {
        frequency -= lnb_lof1;
    }

    let abs_frequency = frequency.unsigned_abs() as u32;
    let inversion = decode_inversion(access);
    let symbol_rate = access.var_get_integer("dvb-srate").max(0) as u32;

    let fep = DvbFrontendParameters {
        frequency: abs_frequency,
        inversion,
        u: FrontendTuningUnion::Qpsk {
            symbol_rate,
            fec_inner: FeCodeRate::FecNone,
        },
    };

    do_diseqc(access, sys, backend)?;
    drain_frontend_events(sys, backend);

    if let Err(err) = backend.fe_set_frontend(sys.frontend_handle, &fep) {
        access.msg_err(format!("frontend error: {err:?}"));
        return Err(VlcError::Generic("FE_SET_FRONTEND failed".to_string()));
    }

    Ok(())
}

fn frontend_set_qam<B: DvbBackend>(
    access: &mut DvbAccessObject,
    sys: &DvbSys,
    backend: &mut B,
) -> VlcResult<()> {
    let info = sys.frontend.as_ref().ok_or(VlcError::NoObj)?.info.clone();
    let frequency = access.var_get_integer("dvb-frequency").max(0) as u32;
    let inversion = decode_inversion(access);

    let srate_val = access.var_get_integer("dvb-srate").max(0) as u32;
    let symbol_rate = if srate_val < info.symbol_rate_max && srate_val > info.symbol_rate_min {
        srate_val
    } else {
        0
    };

    let fep = DvbFrontendParameters {
        frequency,
        inversion,
        u: FrontendTuningUnion::Qam {
            symbol_rate,
            fec_inner: FeCodeRate::FecNone,
            modulation: FeModulation::QamAuto,
        },
    };

    drain_frontend_events(sys, backend);

    if let Err(err) = backend.fe_set_frontend(sys.frontend_handle, &fep) {
        access.msg_err(format!("frontend error: {err:?}"));
        return Err(VlcError::Generic("FE_SET_FRONTEND failed".to_string()));
    }

    Ok(())
}

/// Decodes `"dvb-bandwidth"` (`DecodeBandwidth`).
pub fn decode_bandwidth(access: &mut DvbAccessObject) -> FeBandwidth {
    let bandwidth = access.var_get_integer("dvb-bandwidth");
    access.msg_dbg(format!("using bandwidth={bandwidth}"));
    match bandwidth {
        0 => FeBandwidth::BandwidthAuto,
        6 => FeBandwidth::Bandwidth6Mhz,
        7 => FeBandwidth::Bandwidth7Mhz,
        8 => FeBandwidth::Bandwidth8Mhz,
        _ => {
            access.msg_dbg("terrestrial dvb has bandwidth not set, using auto");
            FeBandwidth::BandwidthAuto
        }
    }
}

/// Decodes `"dvb-transmission"` (`DecodeTransmission`).
pub fn decode_transmission(access: &mut DvbAccessObject) -> FeTransmitMode {
    let transmission = access.var_get_integer("dvb-transmission");
    access.msg_dbg(format!("using transmission={transmission}"));
    match transmission {
        0 => FeTransmitMode::TransmissionModeAuto,
        2 => FeTransmitMode::TransmissionMode2k,
        8 => FeTransmitMode::TransmissionMode8k,
        _ => {
            access.msg_dbg("terrestrial dvb has transmission mode not set, using auto");
            FeTransmitMode::TransmissionModeAuto
        }
    }
}

/// Decodes `"dvb-hierarchy"` (`DecodeHierarchy`).
pub fn decode_hierarchy(access: &mut DvbAccessObject) -> FeHierarchy {
    let hierarchy = access.var_get_integer("dvb-hierarchy");
    access.msg_dbg(format!("using hierarchy={hierarchy}"));
    match hierarchy {
        -1 => FeHierarchy::HierarchyNone,
        0 => FeHierarchy::HierarchyAuto,
        1 => FeHierarchy::Hierarchy1,
        2 => FeHierarchy::Hierarchy2,
        4 => FeHierarchy::Hierarchy4,
        _ => {
            access.msg_dbg("terrestrial dvb has hierarchy not set, using auto");
            FeHierarchy::HierarchyAuto
        }
    }
}

fn frontend_set_ofdm<B: DvbBackend>(
    access: &mut DvbAccessObject,
    sys: &DvbSys,
    backend: &mut B,
) -> VlcResult<()> {
    let frequency = access.var_get_integer("dvb-frequency").max(0) as u32;
    let inversion = decode_inversion(access);
    let bandwidth = decode_bandwidth(access);
    let transmission_mode = decode_transmission(access);
    let hierarchy_information = decode_hierarchy(access);

    let fep = DvbFrontendParameters {
        frequency,
        inversion,
        u: FrontendTuningUnion::Ofdm {
            bandwidth,
            code_rate_hp: FeCodeRate::FecNone,
            code_rate_lp: FeCodeRate::FecNone,
            constellation: FeModulation::QamAuto,
            transmission_mode,
            guard_interval: FeGuardInterval::GuardIntervalAuto,
            hierarchy_information,
        },
    };

    drain_frontend_events(sys, backend);

    if let Err(err) = backend.fe_set_frontend(sys.frontend_handle, &fep) {
        access.msg_err(format!("frontend error: {err:?}"));
        return Err(VlcError::Generic("FE_SET_FRONTEND failed".to_string()));
    }

    Ok(())
}

fn frontend_set_atsc<B: DvbBackend>(
    access: &mut DvbAccessObject,
    sys: &DvbSys,
    backend: &mut B,
) -> VlcResult<()> {
    let frequency = access.var_get_integer("dvb-frequency").max(0) as u32;
    let fep = DvbFrontendParameters {
        frequency,
        inversion: FeSpectralInversion::InversionAuto,
        u: FrontendTuningUnion::Vsb {
            modulation: FeModulation::Vsb8,
        },
    };

    drain_frontend_events(sys, backend);

    if let Err(err) = backend.fe_set_frontend(sys.frontend_handle, &fep) {
        access.msg_err(format!("frontend error: {err:?}"));
        return Err(VlcError::Generic("FE_SET_FRONTEND failed".to_string()));
    }

    Ok(())
}

/// Maps VLC demux stream type indices (`1..=21+`) to Linux DVB PES filter types.
pub const fn dmx_pes_type_from_index(stream_type: i32) -> (DmxPesType, &'static str) {
    match stream_type {
        1 => (DmxPesType::DmxPesVideo0, "DMX_PES_VIDEO0"),
        2 => (DmxPesType::DmxPesAudio0, "DMX_PES_AUDIO0"),
        3 => (DmxPesType::DmxPesTeletext0, "DMX_PES_TELETEXT0"),
        4 => (DmxPesType::DmxPesSubtitle0, "DMX_PES_SUBTITLE0"),
        5 => (DmxPesType::DmxPesPcr0, "DMX_PES_PCR0"),
        6 => (DmxPesType::DmxPesVideo1, "DMX_PES_VIDEO1"),
        7 => (DmxPesType::DmxPesAudio1, "DMX_PES_AUDIO1"),
        8 => (DmxPesType::DmxPesTeletext1, "DMX_PES_TELETEXT1"),
        9 => (DmxPesType::DmxPesSubtitle1, "DMX_PES_SUBTITLE1"),
        10 => (DmxPesType::DmxPesPcr1, "DMX_PES_PCR1"),
        11 => (DmxPesType::DmxPesVideo2, "DMX_PES_VIDEO2"),
        12 => (DmxPesType::DmxPesAudio2, "DMX_PES_AUDIO2"),
        13 => (DmxPesType::DmxPesTeletext2, "DMX_PES_TELETEXT2"),
        14 => (DmxPesType::DmxPesSubtitle2, "DMX_PES_SUBTITLE2"),
        15 => (DmxPesType::DmxPesPcr2, "DMX_PES_PCR2"),
        16 => (DmxPesType::DmxPesVideo3, "DMX_PES_VIDEO3"),
        17 => (DmxPesType::DmxPesAudio3, "DMX_PES_AUDIO3"),
        18 => (DmxPesType::DmxPesTeletext3, "DMX_PES_TELETEXT3"),
        19 => (DmxPesType::DmxPesSubtitle3, "DMX_PES_SUBTITLE3"),
        20 => (DmxPesType::DmxPesPcr3, "DMX_PES_PCR3"),
        _ => (DmxPesType::DmxPesOther, "DMX_PES_OTHER"),
    }
}

/// Controls the demux device to add a PES filter (`DMXSetFilter`).
pub fn dmx_set_filter<B: DvbBackend>(
    access: &mut DvbAccessObject,
    backend: &mut B,
    pid: u16,
    stream_type: i32,
) -> VlcResult<i32> {
    let adapter = access.var_get_integer("dvb-adapter").max(0) as u32;
    let device = access.var_get_integer("dvb-device").max(0) as u32;
    let (dmx_path, truncated) = dmx_device_path(adapter, device);
    if truncated {
        access.msg_err("snprintf() truncated string for DMX");
    }

    access.msg_dbg(format!("Opening device {dmx_path}"));
    let fd = match backend.open_demux(&dmx_path) {
        Ok(fd) => fd,
        Err(err) => {
            access.msg_err(format!("DMXSetFilter: opening device failed: {err:?}"));
            return Err(VlcError::Generic("DMXSetFilter: opening device failed".to_string()));
        }
    };

    let (pes_type, pes_name) = dmx_pes_type_from_index(stream_type);
    access.msg_dbg(format!("DMXSetFilter: {pes_name} for PID {pid}"));

    let filter_params = DmxPesFilterParams {
        pid,
        input: DmxInput::DmxInFrontend,
        output: DmxOutput::DmxOutTsTap,
        pes_type,
        flags: DMX_IMMEDIATE_START,
    };

    if let Err(err) = backend.dmx_set_pes_filter(fd, &filter_params) {
        access.msg_err(format!("setting demux PES filter failed: {err:?}"));
        return Err(VlcError::Generic("setting demux PES filter failed".to_string()));
    }

    Ok(fd)
}

/// Stops and closes a demux PES filter (`DMXUnsetFilter`).
pub fn dmx_unset_filter<B: DvbBackend>(
    access: &mut DvbAccessObject,
    backend: &mut B,
    fd: i32,
) -> VlcResult<()> {
    if let Err(err) = backend.dmx_stop(fd) {
        access.msg_err(format!("stopping demux failed: {err:?}"));
        return Err(VlcError::Generic("stopping demux failed".to_string()));
    }

    access.msg_dbg(format!("DMXUnsetFilter: closing demux {fd}"));
    backend.close_fd(fd);
    Ok(())
}

/// Opens the Linux DVB DVR device (`DVROpen`).
pub fn dvr_open<B: DvbBackend>(
    access: &mut DvbAccessObject,
    sys: &mut DvbSys,
    backend: &mut B,
) -> VlcResult<()> {
    let adapter = access.var_get_integer("dvb-adapter").max(0) as u32;
    let device = access.var_get_integer("dvb-device").max(0) as u32;
    let (dvr_path, truncated) = dvr_device_path(adapter, device);
    if truncated {
        access.msg_err("snprintf() truncated string for DVR");
    }

    access.msg_dbg(format!("Opening device {dvr_path}"));
    let fd = match backend.open_dvr(&dvr_path) {
        Ok(fd) => fd,
        Err(err) => {
            access.msg_err(format!("DVROpen: opening device failed: {err:?}"));
            return Err(VlcError::Generic("DVROpen: opening device failed".to_string()));
        }
    };

    if let Err(err) = backend.set_nonblock(fd) {
        access.msg_warn(format!("DVROpen: couldn't set non-blocking mode: {err:?}"));
    }

    sys.dvr_handle = fd;
    Ok(())
}

/// Closes the Linux DVB DVR device (`DVRClose`).
pub fn dvr_close<B: DvbBackend>(
    _access: &mut DvbAccessObject,
    sys: &mut DvbSys,
    backend: &mut B,
) {
    if sys.dvr_handle >= 0 {
        backend.close_fd(sys.dvr_handle);
        sys.dvr_handle = -1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_paths_and_pes_filter_mapping() {
        assert_eq!(
            frontend_device_path(0, 1),
            ("/dev/dvb/adapter0/frontend1".to_string(), false)
        );
        assert_eq!(
            dmx_device_path(2, 0),
            ("/dev/dvb/adapter2/demux0".to_string(), false)
        );
        assert_eq!(
            dvr_device_path(1, 3),
            ("/dev/dvb/adapter1/dvr3".to_string(), false)
        );

        assert_eq!(
            dmx_pes_type_from_index(VIDEO0_TYPE),
            (DmxPesType::DmxPesVideo0, "DMX_PES_VIDEO0")
        );
        assert_eq!(
            dmx_pes_type_from_index(15),
            (DmxPesType::DmxPesPcr2, "DMX_PES_PCR2")
        );
        assert_eq!(
            dmx_pes_type_from_index(OTHER_TYPE),
            (DmxPesType::DmxPesOther, "DMX_PES_OTHER")
        );
        assert_eq!(
            dmx_pes_type_from_index(99),
            (DmxPesType::DmxPesOther, "DMX_PES_OTHER")
        );
    }

    #[test]
    fn frontend_open_probing_and_mismatch_guard() {
        let mut access = DvbAccessObject::new();
        access.var_set_integer("dvb-adapter", 1);
        access.var_set_integer("dvb-device", 2);

        let mut backend = InMemoryDvbBackend::default();
        backend.frontend_info.fe_type = FeType::Ofdm;

        let mut sys = DvbSys::default();
        let err = frontend_open(&mut access, &mut sys, &mut backend, "dvb-s")
            .expect_err("DVB-S scheme on OFDM tuner must fail");
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(sys.frontend.is_none());
        assert_eq!(backend.closed_fds.len(), 1);

        frontend_open(&mut access, &mut sys, &mut backend, "dvb-t")
            .expect("DVB-T scheme on OFDM tuner must succeed");
        assert_eq!(
            sys.frontend.as_ref().unwrap().info.fe_type,
            FeType::Ofdm
        );
        frontend_close(&mut access, &mut sys, &mut backend);
        assert!(sys.frontend.is_none());
        assert_eq!(sys.frontend_handle, -1);
    }

    #[test]
    fn qpsk_band_auto_selection_and_diseqc_command() {
        let mut access = DvbAccessObject::new();
        access.var_set_integer("dvb-frequency", 12_544_000);
        access.var_set_integer("dvb-srate", 22_000_000);
        access.var_set_integer("dvb-voltage", 18);
        access.var_set_integer("dvb-tone", -1);
        access.var_set_integer("dvb-satno", 2);

        let mut backend = InMemoryDvbBackend::default();
        backend.frontend_info.fe_type = FeType::Qpsk;
        let mut sys = DvbSys::default();
        frontend_open(&mut access, &mut sys, &mut backend, "dvb-s").unwrap();

        frontend_set(&mut access, &mut sys, &mut backend).unwrap();

        // Ku-band upper (>= 11.7 GHz) -> lof2 = 10.6 GHz -> IF = 1_944_000 kHz, tone = 1
        assert_eq!(access.var_get_integer("dvb-lnb-lof1"), 9_750_000);
        assert_eq!(access.var_get_integer("dvb-lnb-lof2"), 10_600_000);
        assert_eq!(access.var_get_integer("dvb-lnb-slof"), 11_700_000);
        assert_eq!(access.var_get_integer("dvb-tone"), 1);

        assert_eq!(backend.tuned_params.len(), 1);
        assert_eq!(backend.tuned_params[0].frequency, 1_944_000);
        assert_eq!(
            backend.tuned_params[0].u,
            FrontendTuningUnion::Qpsk {
                symbol_rate: 22_000_000,
                fec_inner: FeCodeRate::FecNone,
            }
        );

        // DiSEqC satno=2 (index=1 -> 0x04), 18V (bit 1 -> 2), tone ON (bit 0 -> 1) => 0xf7
        assert_eq!(backend.diseqc_cmds.len(), 1);
        assert_eq!(backend.diseqc_cmds[0].msg[..4], [0xe0, 0x10, 0x38, 0xf7]);
        assert_eq!(backend.diseqc_bursts, vec![FeSecMiniCmd::SecMiniB]);
        assert_eq!(
            backend.slept_ticks,
            vec![
                vlc_tick_from_ms(15),
                vlc_tick_from_ms(15),
                vlc_tick_from_ms(15),
                vlc_tick_from_ms(50),
            ]
        );
    }

    #[test]
    fn poll_transitions_statistics_and_reinit() {
        let mut access = DvbAccessObject::new();
        access.var_set_integer("dvb-frequency", 538_000_000);
        access.var_set_integer("dvb-bandwidth", 8);
        access.var_set_integer("dvb-transmission", 8);
        access.var_set_integer("dvb-hierarchy", -1);

        let mut backend = InMemoryDvbBackend::default();
        backend.frontend_info.fe_type = FeType::Ofdm;
        let mut sys = DvbSys::default();
        frontend_open(&mut access, &mut sys, &mut backend, "dvb-t").unwrap();
        frontend_set(&mut access, &mut sys, &mut backend).unwrap();

        // No lock yet -> FrontendGetStatistic returns error
        assert!(frontend_get_statistic(&sys, &mut backend).is_err());

        backend.events.push_back(DvbFrontendEvent {
            status: FeStatus(
                FeStatus::FE_HAS_SIGNAL
                    | FeStatus::FE_HAS_CARRIER
                    | FeStatus::FE_HAS_VITERBI
                    | FeStatus::FE_HAS_SYNC
                    | FeStatus::FE_HAS_LOCK,
            ),
            parameters: None,
        });
        frontend_poll(&mut access, &mut sys, &mut backend);

        let st = frontend_get_status(&sys);
        assert!(st.has_signal && st.has_carrier && st.has_lock);
        let stat = frontend_get_statistic(&sys, &mut backend).unwrap();
        assert_eq!(stat.ber, 0);
        assert_eq!(stat.signal_strength, 42_000);
        assert_eq!(stat.snr, 31_500);

        // FE_REINIT should trigger another FrontendSet
        backend.events.push_back(DvbFrontendEvent {
            status: FeStatus(FeStatus::FE_REINIT),
            parameters: None,
        });
        frontend_poll(&mut access, &mut sys, &mut backend);
        assert_eq!(backend.tuned_params.len(), 2);
    }

    #[test]
    fn scan_parameters_demux_and_dvr_lifecycle() {
        let mut access = DvbAccessObject::new();
        access.var_set_string("dvb-satellite", "Astra-19.2E");
        access.var_set_integer("dvb-srate", 6_900_000);

        let mut backend = InMemoryDvbBackend::default();
        backend.frontend_info.fe_type = FeType::Qpsk;
        let mut sys = DvbSys::default();
        frontend_open(&mut access, &mut sys, &mut backend, "dvb-s").unwrap();

        let mut scan = ScanParameter::default();
        frontend_fill_scan_parameter(&mut access, &sys, &mut scan).unwrap();
        assert_eq!(scan.scan_type, ScanType::DvbS);
        assert_eq!(
            scan.scanlist_file.as_deref(),
            Some("/usr/share/vlc/dvb/dvb-s/Astra-19.2E")
        );
        assert_eq!(scan.scanlist_format, ScanListFormat::FormatDvbV3);

        let dmx_fd = dmx_set_filter(&mut access, &mut backend, 0x0100, VIDEO0_TYPE).unwrap();
        assert_eq!(backend.pes_filters.len(), 1);
        assert_eq!(backend.pes_filters[0].1.pid, 0x0100);
        assert_eq!(backend.pes_filters[0].1.pes_type, DmxPesType::DmxPesVideo0);
        dmx_unset_filter(&mut access, &mut backend, dmx_fd).unwrap();
        assert_eq!(backend.stopped_demux_fds, vec![dmx_fd]);

        dvr_open(&mut access, &mut sys, &mut backend).unwrap();
        assert!(sys.dvr_handle >= 0);
        dvr_close(&mut access, &mut sys, &mut backend);
        assert_eq!(sys.dvr_handle, -1);
    }
}
