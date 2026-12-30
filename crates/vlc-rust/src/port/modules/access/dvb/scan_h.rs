//! Pure-Rust port of `videolan/vlc` `modules/access/dvb/scan.h` (~186 LOC).
//!
//! Functions and types to ease DVB (DVB-T/T2, DVB-S/S2, DVB-C, ISDB-T) scanning,
//! tuner configuration, scan parameters, frontend/demux callbacks, and service
//! metadata/M3U playlist export.
//!
//! # Provenance
//! - Upstream: `modules/access/dvb/scan.h` (and corresponding parameter/value/service
//!   contracts from `modules/access/dvb/scan.c`) in `videolan/vlc`.
//! - Copyright (C) 2008, 2010 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, David Kaplan
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::fmt;

use crate::prelude::*;

/// Number of transport stream read buffers used per demux read cycle (`SCAN_READ_BUFFER_COUNT`).
pub const SCAN_READ_BUFFER_COUNT: usize = 20;

/// Standard MPEG-TS packet length in bytes.
const TS_PACKET_SIZE: usize = 188;

/// Standard DVB PSI/SI PIDs used during scanning.
const PSI_PAT_PID: u16 = 0x0000;
const SI_NIT_PID: u16 = 0x0010;
const SI_SDT_PID: u16 = 0x0011;

/// Encodes a rational pair `(a, b)` into a packed 32-bit value matching C `make_tuple(a, b)`.
pub const fn make_tuple(a: i32, b: i32) -> i32 {
    (a << 16) | b
}

/// Decodes a `make_tuple(a, b)` packed value into `(a, b)` when positive.
const fn decode_tuple(packed: i32) -> Option<VlcRational> {
    if packed <= 0 {
        return None;
    }
    let num = ((packed >> 16) & 0xFFFF) as u32;
    let den = (packed & 0xFFFF) as u32;
    if den == 0 {
        None
    } else {
        Some(VlcRational::new(num, den))
    }
}

/// DVB broadcast standard type (`scan_type_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanType {
    #[default]
    None = 0,
    DvbT = 1,
    DvbS = 2,
    DvbC = 3,
}

pub type scan_type_t = ScanType;

pub const SCAN_NONE: ScanType = ScanType::None;
pub const SCAN_DVB_T: ScanType = ScanType::DvbT;
pub const SCAN_DVB_S: ScanType = ScanType::DvbS;
pub const SCAN_DVB_C: ScanType = ScanType::DvbC;

/// DVB delivery system (`scan_delivery_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanDelivery {
    #[default]
    Unknown = 0,
    DvbT = 1,
    DvbT2 = 2,
    DvbS = 3,
    DvbS2 = 4,
    DvbC = 5,
    IsdbT = 6,
}

pub type scan_delivery_t = ScanDelivery;

pub const SCAN_DELIVERY_UNKNOWN: ScanDelivery = ScanDelivery::Unknown;
pub const SCAN_DELIVERY_DVB_T: ScanDelivery = ScanDelivery::DvbT;
pub const SCAN_DELIVERY_DVB_T2: ScanDelivery = ScanDelivery::DvbT2;
pub const SCAN_DELIVERY_DVB_S: ScanDelivery = ScanDelivery::DvbS;
pub const SCAN_DELIVERY_DVB_S2: ScanDelivery = ScanDelivery::DvbS2;
pub const SCAN_DELIVERY_DVB_C: ScanDelivery = ScanDelivery::DvbC;
pub const SCAN_DELIVERY_ISDB_T: ScanDelivery = ScanDelivery::IsdbT;

/// DVB signal modulation (`scan_modulation_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanModulation {
    #[default]
    Auto = 0x00,
    Qam16 = 0x01,
    Qam32 = 0x02,
    Qam64 = 0x03,
    Qam128 = 0x04,
    Qam256 = 0x05,
    Qam4Nr = 0x06,
    QamAuto = 0x07,
    Psk8 = 0x08,
    Qpsk = 0x09,
    Dqpsk = 0x0A,
    Apsk16 = 0x0B,
    Apsk32 = 0x0C,
    Vsb8 = 0x0D,
    Vsb16 = 0x0E,
}

pub type scan_modulation_t = ScanModulation;

pub const SCAN_MODULATION_AUTO: ScanModulation = ScanModulation::Auto;
pub const SCAN_MODULATION_QAM_16: ScanModulation = ScanModulation::Qam16;
pub const SCAN_MODULATION_QAM_32: ScanModulation = ScanModulation::Qam32;
pub const SCAN_MODULATION_QAM_64: ScanModulation = ScanModulation::Qam64;
pub const SCAN_MODULATION_QAM_128: ScanModulation = ScanModulation::Qam128;
pub const SCAN_MODULATION_QAM_256: ScanModulation = ScanModulation::Qam256;
pub const SCAN_MODULATION_QAM_4NR: ScanModulation = ScanModulation::Qam4Nr;
pub const SCAN_MODULATION_QAM_AUTO: ScanModulation = ScanModulation::QamAuto;
pub const SCAN_MODULATION_PSK_8: ScanModulation = ScanModulation::Psk8;
pub const SCAN_MODULATION_QPSK: ScanModulation = ScanModulation::Qpsk;
pub const SCAN_MODULATION_DQPSK: ScanModulation = ScanModulation::Dqpsk;
pub const SCAN_MODULATION_APSK_16: ScanModulation = ScanModulation::Apsk16;
pub const SCAN_MODULATION_APSK_32: ScanModulation = ScanModulation::Apsk32;
pub const SCAN_MODULATION_VSB_8: ScanModulation = ScanModulation::Vsb8;
pub const SCAN_MODULATION_VSB_16: ScanModulation = ScanModulation::Vsb16;

impl ScanModulation {
    /// Returns the VLC MRL string representation for this modulation (`scan_value_modulation`).
    pub const fn as_str(self) -> &'static str {
        scan_value_modulation(self)
    }
}

impl fmt::Display for ScanModulation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// DVB forward error correction code rate (`scan_coderate_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanCoderate {
    #[default]
    Auto = -1,
    None = 0,
    Rate1_2 = make_tuple(1, 2),
    Rate2_3 = make_tuple(2, 3),
    Rate3_4 = make_tuple(3, 4),
    Rate3_5 = make_tuple(3, 5),
    Rate4_5 = make_tuple(4, 5),
    Rate5_6 = make_tuple(5, 6),
    Rate7_8 = make_tuple(7, 8),
    Rate8_9 = make_tuple(8, 9),
    Rate9_10 = make_tuple(9, 10),
}

pub type scan_coderate_t = ScanCoderate;

pub const SCAN_CODERATE_AUTO: ScanCoderate = ScanCoderate::Auto;
pub const SCAN_CODERATE_NONE: ScanCoderate = ScanCoderate::None;
pub const SCAN_CODERATE_1_2: ScanCoderate = ScanCoderate::Rate1_2;
pub const SCAN_CODERATE_2_3: ScanCoderate = ScanCoderate::Rate2_3;
pub const SCAN_CODERATE_3_4: ScanCoderate = ScanCoderate::Rate3_4;
pub const SCAN_CODERATE_3_5: ScanCoderate = ScanCoderate::Rate3_5;
pub const SCAN_CODERATE_4_5: ScanCoderate = ScanCoderate::Rate4_5;
pub const SCAN_CODERATE_5_6: ScanCoderate = ScanCoderate::Rate5_6;
pub const SCAN_CODERATE_7_8: ScanCoderate = ScanCoderate::Rate7_8;
pub const SCAN_CODERATE_8_9: ScanCoderate = ScanCoderate::Rate8_9;
pub const SCAN_CODERATE_9_10: ScanCoderate = ScanCoderate::Rate9_10;

impl ScanCoderate {
    /// Returns the VLC MRL string representation for this code rate (`scan_value_coderate`).
    pub const fn as_str(self) -> &'static str {
        scan_value_coderate(self)
    }

    /// Converts an explicit code rate into a `VlcRational`.
    pub const fn as_rational(self) -> Option<VlcRational> {
        decode_tuple(self as i32)
    }
}

impl fmt::Display for ScanCoderate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Satellite transponder polarization (`scan_polarization_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanPolarization {
    #[default]
    None = 0,
    Horizontal = b'H' as i32,
    CircLeft = b'L' as i32,
    CircRight = b'R' as i32,
    Vertical = b'V' as i32,
}

pub type scan_polarization_t = ScanPolarization;

pub const SCAN_POLARIZATION_NONE: ScanPolarization = ScanPolarization::None;
pub const SCAN_POLARIZATION_HORIZONTAL: ScanPolarization = ScanPolarization::Horizontal;
pub const SCAN_POLARIZATION_CIRC_LEFT: ScanPolarization = ScanPolarization::CircLeft;
pub const SCAN_POLARIZATION_CIRC_RIGHT: ScanPolarization = ScanPolarization::CircRight;
pub const SCAN_POLARIZATION_VERTICAL: ScanPolarization = ScanPolarization::Vertical;

impl ScanPolarization {
    /// Returns the single-character polarization code (`H`, `L`, `R`, `V`), if set.
    pub const fn as_char(self) -> Option<char> {
        match self {
            Self::None => None,
            Self::Horizontal => Some('H'),
            Self::CircLeft => Some('L'),
            Self::CircRight => Some('R'),
            Self::Vertical => Some('V'),
        }
    }
}

/// OFDM guard interval (`scan_guard_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanGuard {
    #[default]
    Auto = 0,
    Guard1_4 = make_tuple(1, 4),
    Guard1_8 = make_tuple(1, 8),
    Guard1_16 = make_tuple(1, 16),
    Guard1_32 = make_tuple(1, 32),
    Guard1_128 = make_tuple(1, 128),
    Guard19_128 = make_tuple(19, 128),
    Guard19_256 = make_tuple(19, 256),
}

pub type scan_guard_t = ScanGuard;

pub const SCAN_GUARD_INTERVAL_AUTO: ScanGuard = ScanGuard::Auto;
pub const SCAN_GUARD_INTERVAL_1_4: ScanGuard = ScanGuard::Guard1_4;
pub const SCAN_GUARD_INTERVAL_1_8: ScanGuard = ScanGuard::Guard1_8;
pub const SCAN_GUARD_INTERVAL_1_16: ScanGuard = ScanGuard::Guard1_16;
pub const SCAN_GUARD_INTERVAL_1_32: ScanGuard = ScanGuard::Guard1_32;
pub const SCAN_GUARD_INTERVAL_1_128: ScanGuard = ScanGuard::Guard1_128;
pub const SCAN_GUARD_INTERVAL_19_128: ScanGuard = ScanGuard::Guard19_128;
pub const SCAN_GUARD_INTERVAL_19_256: ScanGuard = ScanGuard::Guard19_256;

impl ScanGuard {
    /// Converts an explicit guard interval fraction into a `VlcRational`.
    pub const fn as_rational(self) -> Option<VlcRational> {
        decode_tuple(self as i32)
    }
}

/// Tuner configuration for a single multiplex (`scan_tuner_config_t`).
///
/// Mirrors the C `union { unsigned i_bandwidth; unsigned i_symbolrate; }` via the
/// single shared field `bandwidth_or_symbolrate` and safe typed accessors.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ScanTunerConfig {
    /// Center frequency in Hz (`i_frequency`).
    pub frequency: u32,
    /// Shared storage for `i_bandwidth` (DVB-T/ISDB-T) or `i_symbolrate` (DVB-S/C).
    pub bandwidth_or_symbolrate: u32,
    pub modulation: ScanModulation,
    pub coderate_lp: ScanCoderate,
    pub coderate_hp: ScanCoderate,
    pub inner_fec: ScanCoderate,
    pub polarization: ScanPolarization,
    pub scan_type: ScanType,
    pub delivery: ScanDelivery,
}

pub type scan_tuner_config_t = ScanTunerConfig;

impl Default for ScanTunerConfig {
    fn default() -> Self {
        Self {
            frequency: 0,
            bandwidth_or_symbolrate: 0,
            modulation: ScanModulation::Auto,
            coderate_lp: ScanCoderate::Auto,
            coderate_hp: ScanCoderate::Auto,
            inner_fec: ScanCoderate::Auto,
            polarization: ScanPolarization::None,
            scan_type: ScanType::None,
            delivery: ScanDelivery::Unknown,
        }
    }
}

impl ScanTunerConfig {
    /// Initializes a tuner configuration from scan parameters.
    pub fn from_parameters(params: &ScanParameter) -> Self {
        let delivery = match params.scan_type {
            ScanType::DvbT => ScanDelivery::DvbT,
            ScanType::DvbS => ScanDelivery::DvbS,
            ScanType::DvbC => ScanDelivery::DvbC,
            ScanType::None => ScanDelivery::Unknown,
        };
        Self {
            scan_type: params.scan_type,
            delivery,
            ..Self::default()
        }
    }

    /// Reads the `i_bandwidth` alias of the C union.
    pub const fn bandwidth(&self) -> u32 {
        self.bandwidth_or_symbolrate
    }

    /// Sets the `i_bandwidth` alias of the C union.
    pub fn set_bandwidth(&mut self, bandwidth: u32) {
        self.bandwidth_or_symbolrate = bandwidth;
    }

    /// Reads the `i_symbolrate` alias of the C union.
    pub const fn symbolrate(&self) -> u32 {
        self.bandwidth_or_symbolrate
    }

    /// Sets the `i_symbolrate` alias of the C union.
    pub fn set_symbolrate(&mut self, symbolrate: u32) {
        self.bandwidth_or_symbolrate = symbolrate;
    }

    /// Validates basic standard tuner constraints (non-zero frequency, valid bandwidth for DVB-T).
    pub const fn is_valid_standard(&self) -> bool {
        if self.frequency == 0 || self.frequency == u32::MAX / 10 {
            return false;
        }
        if matches!(self.scan_type, ScanType::DvbT) && self.bandwidth() == 0 {
            return false;
        }
        true
    }
}

/// Frequency scan range (`scan_parameter_t::frequency`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ScanFrequencyRange {
    pub min: u32,
    pub max: u32,
    pub step: u32,
}

/// Channel bandwidth scan range in MHz (`scan_parameter_t::bandwidth`, should be 6, 7, or 8).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ScanBandwidthRange {
    pub min: u32,
    pub max: u32,
}

/// Format of external transponder scanlist files (`scan_parameter_t::scanlist_format`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanListFormat {
    #[default]
    DvbV3 = 0,
    DvbV5 = 1,
}

pub const FORMAT_DVBv3: ScanListFormat = ScanListFormat::DvbV3;
pub const FORMAT_DVBv5: ScanListFormat = ScanListFormat::DvbV5;

/// Parameters controlling a DVB scan session (`scan_parameter_t`).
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

pub type scan_parameter_t = ScanParameter;

impl ScanParameter {
    /// Initializes a `ScanParameter` to zero/default state (`scan_parameter_Init`).
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Releases owned resources in `ScanParameter` (`scan_parameter_Clean`).
    pub fn clean(&mut self) {
        self.scanlist_file = None;
    }
}

/// Initializes a `ScanParameter` to default values (`scan_parameter_Init`).
pub fn scan_parameter_Init(dst: &mut ScanParameter) {
    dst.init();
}

/// Cleans owned fields of a `ScanParameter` (`scan_parameter_Clean`).
pub fn scan_parameter_Clean(dst: &mut ScanParameter) {
    dst.clean();
}

/// Discovered DVB service descriptor (`scan_service_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ScanService {
    pub program: u16,
    pub original_network_id: u16,
    pub name: Option<String>,
    pub provider: Option<String>,
    pub network_name: Option<String>,
    pub channel: Option<u16>,
    pub crypted: bool,
    pub tuner_config: Option<ScanTunerConfig>,
    pub sticky_ref: Option<u64>,
}

pub type scan_service_t = ScanService;

impl ScanService {
    /// Creates a new service entry for a given MPEG program / service ID.
    pub fn new(program: u16) -> Self {
        Self {
            program,
            ..Self::default()
        }
    }

    /// Returns the UTF-8 service name (`scan_service_GetName`).
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the service provider name (`scan_service_GetProvider`).
    pub fn provider(&self) -> Option<&str> {
        self.provider.as_deref()
    }

    /// Returns the service program / SID number (`scan_service_GetProgram`).
    pub const fn program(&self) -> u16 {
        self.program
    }

    /// Returns the originating multiplex network name (`scan_service_GetNetworkName`).
    pub fn network_name(&self) -> Option<&str> {
        self.network_name.as_deref()
    }

    /// Formats the `dvb://...` tuning MRL for this service (`scan_service_GetUri`).
    pub fn uri(&self) -> Option<String> {
        let cfg = self.tuner_config.as_ref()?;
        match cfg.scan_type {
            ScanType::DvbT => Some(format!(
                "dvb://frequency={}:bandwidth={}:modulation={}",
                cfg.frequency,
                cfg.bandwidth(),
                scan_value_modulation(cfg.modulation),
            )),
            ScanType::DvbS => {
                let pol = cfg.polarization.as_char().unwrap_or('\0');
                Some(format!(
                    "dvb://frequency={}:srate={}:polarization={}:fec={}",
                    cfg.frequency,
                    cfg.symbolrate(),
                    pol,
                    scan_value_coderate(cfg.inner_fec),
                ))
            }
            ScanType::DvbC => Some(format!(
                "dvb://frequency={}:srate={}:modulation={}:fec={}",
                cfg.frequency,
                cfg.symbolrate(),
                scan_value_modulation(cfg.modulation),
                scan_value_coderate(cfg.inner_fec),
            )),
            ScanType::None => None,
        }
    }
}

/// Returns the service name (`scan_service_GetName`).
pub fn scan_service_GetName(service: &ScanService) -> Option<&str> {
    service.name()
}

/// Returns the service provider name (`scan_service_GetProvider`).
pub fn scan_service_GetProvider(service: &ScanService) -> Option<&str> {
    service.provider()
}

/// Formats and returns the DVB MRL URI for the service (`scan_service_GetUri`).
pub fn scan_service_GetUri(service: &ScanService) -> Option<String> {
    service.uri()
}

/// Returns the service MPEG program number (`scan_service_GetProgram`).
pub const fn scan_service_GetProgram(service: &ScanService) -> u16 {
    service.program()
}

/// Returns the network name of the multiplex carrying the service (`scan_service_GetNetworkName`).
pub fn scan_service_GetNetworkName(service: &ScanService) -> Option<&str> {
    service.network_name()
}

/// Safe trait abstraction over the four C frontend/demux callbacks in `scan.h`:
/// - `scan_frontend_tune_cb`
/// - `scan_frontend_stats_cb`
/// - `scan_demux_filter_cb`
/// - `scan_demux_read_cb`
pub trait ScanFrontend {
    /// Tunes the frontend to `cfg` (`scan_frontend_tune_cb`).
    fn tune(&mut self, cfg: &ScanTunerConfig) -> VlcResult<()>;

    /// Reads current frontend signal-to-noise / status metric (`scan_frontend_stats_cb`).
    fn stats(&mut self) -> VlcResult<i32>;

    /// Enables or disables a hardware demux PID filter (`scan_demux_filter_cb`).
    fn demux_filter(&mut self, pid: u16, enable: bool) -> VlcResult<()>;

    /// Reads TS packets into `buf`, returning bytes read (`scan_demux_read_cb`).
    fn demux_read(&mut self, timeout_ms: u32, buf: &mut [u8]) -> VlcResult<usize>;

    /// Optional cancellation hook polled during `scan_Run`.
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// Callback type alias for `scan_frontend_tune_cb`.
pub type ScanFrontendTuneCb<T> = fn(&mut T, &ScanTunerConfig) -> VlcResult<()>;
/// Callback type alias for `scan_frontend_stats_cb`.
pub type ScanFrontendStatsCb<T> = fn(&mut T) -> VlcResult<i32>;
/// Callback type alias for `scan_demux_filter_cb`.
pub type ScanDemuxFilterCb<T> = fn(&mut T, u16, bool) -> VlcResult<()>;
/// Callback type alias for `scan_demux_read_cb`.
pub type ScanDemuxReadCb<T> = fn(&mut T, u32, &mut [u8]) -> VlcResult<usize>;
/// Callback type alias for `scan_service_notify_cb`.
pub type ScanServiceNotifyCb = Box<dyn FnMut(&ScanService, Option<u64>, bool) -> Option<u64>>;

/// Function-pointer-backed `ScanFrontend` adapter mirroring the C `scan_New` callback bundle.
pub struct CallbackScanFrontend<T> {
    pub userdata: T,
    pub tune_cb: ScanFrontendTuneCb<T>,
    pub stats_cb: ScanFrontendStatsCb<T>,
    pub filter_cb: ScanDemuxFilterCb<T>,
    pub read_cb: ScanDemuxReadCb<T>,
}

impl<T> ScanFrontend for CallbackScanFrontend<T> {
    fn tune(&mut self, cfg: &ScanTunerConfig) -> VlcResult<()> {
        (self.tune_cb)(&mut self.userdata, cfg)
    }

    fn stats(&mut self) -> VlcResult<i32> {
        (self.stats_cb)(&mut self.userdata)
    }

    fn demux_filter(&mut self, pid: u16, enable: bool) -> VlcResult<()> {
        (self.filter_cb)(&mut self.userdata, pid, enable)
    }

    fn demux_read(&mut self, timeout_ms: u32, buf: &mut [u8]) -> VlcResult<usize> {
        (self.read_cb)(&mut self.userdata, timeout_ms, buf)
    }
}

/// Active DVB scanner state (`scan_t`).
pub struct ScanContext {
    pub parameter: ScanParameter,
    frontend: Box<dyn ScanFrontend>,
    notify_cb: Option<ScanServiceNotifyCb>,
    pub services: Vec<ScanService>,
    cancelled: bool,
}

pub type scan_t = ScanContext;

impl ScanContext {
    /// Creates a new scanner instance (`scan_New`).
    pub fn new(parameter: ScanParameter, frontend: Box<dyn ScanFrontend>) -> VlcResult<Self> {
        if parameter.scan_type == ScanType::None {
            return Err(VlcError::InvalidArg("scan_type cannot be ScanType::None".into()));
        }
        Ok(Self {
            parameter,
            frontend,
            notify_cb: None,
            services: Vec::new(),
            cancelled: false,
        })
    }

    /// Registers or clears the service discovery notification callback (`scan_set_NotifyCB`).
    pub fn set_notify_cb(&mut self, cb: Option<ScanServiceNotifyCb>) {
        self.notify_cb = cb;
    }

    /// Marks the scan as cancelled.
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// Returns whether the scan has been cancelled (`scan_IsCancelled`).
    pub fn is_cancelled(&self) -> bool {
        self.cancelled || self.frontend.is_cancelled()
    }

    /// Records or updates a service and dispatches the optional notify callback.
    pub fn notify_service(&mut self, mut service: ScanService, updated: bool) {
        if let Some(cb) = self.notify_cb.as_mut() {
            service.sticky_ref = cb(&service, service.sticky_ref, updated);
        }
        if let Some(existing) = self
            .services
            .iter_mut()
            .find(|s| s.program == service.program && s.tuner_config == service.tuner_config)
        {
            *existing = service;
        } else {
            self.services.push(service);
        }
    }

    /// Executes the scan loop across the configured frequency/bandwidth ranges (`scan_Run`).
    pub fn run(&mut self) -> VlcResult<()> {
        if self.is_cancelled() {
            return Err(VlcError::Generic("scan cancelled".into()));
        }

        let step = self.parameter.frequency.step;
        let min_freq = self.parameter.frequency.min;
        let max_freq = self.parameter.frequency.max;
        if min_freq > max_freq || (min_freq < max_freq && step == 0) {
            return Err(VlcError::InvalidArg("invalid scan frequency range".into()));
        }

        let mut bandwidths: Vec<u32> = Vec::new();
        if self.parameter.scan_type == ScanType::DvbT {
            let bw_min = self.parameter.bandwidth.min.max(1);
            let bw_max = self.parameter.bandwidth.max.max(bw_min);
            for bw in bw_min..=bw_max {
                bandwidths.push(bw);
            }
        } else {
            bandwidths.push(self.parameter.symbolrate);
        }

        let mut read_buf = [0u8; TS_PACKET_SIZE * SCAN_READ_BUFFER_COUNT];
        let mut freq = min_freq;

        loop {
            if self.is_cancelled() {
                self.cancelled = true;
                return Err(VlcError::Generic("scan cancelled".into()));
            }

            for &rate_or_bw in &bandwidths {
                if self.is_cancelled() {
                    self.cancelled = true;
                    return Err(VlcError::Generic("scan cancelled".into()));
                }

                let mut cfg = ScanTunerConfig::from_parameters(&self.parameter);
                cfg.frequency = freq;
                cfg.bandwidth_or_symbolrate = rate_or_bw;

                if !cfg.is_valid_standard() {
                    continue;
                }

                if self.frontend.tune(&cfg).is_err() {
                    continue;
                }

                let _snr = self.frontend.stats().unwrap_or(-1);

                let _ = self.frontend.demux_filter(PSI_PAT_PID, true);
                let _ = self.frontend.demux_filter(SI_SDT_PID, true);
                if self.parameter.use_nit {
                    let _ = self.frontend.demux_filter(SI_NIT_PID, true);
                }

                let _ = self.frontend.demux_read(500, &mut read_buf);

                if self.parameter.use_nit {
                    let _ = self.frontend.demux_filter(SI_NIT_PID, false);
                }
                let _ = self.frontend.demux_filter(SI_SDT_PID, false);
                let _ = self.frontend.demux_filter(PSI_PAT_PID, false);
            }

            if step == 0 || freq >= max_freq {
                break;
            }
            freq = match freq.checked_add(step) {
                Some(next) if next <= max_freq => next,
                _ => break,
            };
        }

        Ok(())
    }

    /// Exports discovered services as an `#EXTM3U` playlist buffer (`scan_GetM3U`).
    pub fn get_m3u(&self) -> Option<VlcFrame> {
        let mut sorted: Vec<&ScanService> = self.services.iter().collect();
        sorted.sort_by(|a, b| {
            let ca = a.channel.unwrap_or(u16::MAX);
            let cb = b.channel.unwrap_or(u16::MAX);
            ca.cmp(&cb).then_with(|| a.name.cmp(&b.name))
        });

        let mut playlist = String::from("#EXTM3U\n\n");
        for svc in sorted {
            let Some(mrl) = svc.uri() else {
                continue;
            };
            let display_name = match svc.name.as_deref() {
                Some(n) if !n.is_empty() => n,
                _ => "Unknown",
            };
            playlist.push_str(&format!(
                "#EXTINF:,,{}\n#EXTVLCOPT:program={}\n{}\n\n",
                display_name, svc.program, mrl
            ));
        }

        Some(VlcFrame::new(playlist.into_bytes()))
    }
}

/// Allocates and initializes a new scanner context (`scan_New`).
pub fn scan_New(parameter: ScanParameter, frontend: Box<dyn ScanFrontend>) -> VlcResult<ScanContext> {
    ScanContext::new(parameter, frontend)
}

/// Destroys a scanner context (`scan_Destroy`).
pub fn scan_Destroy(scan: ScanContext) {
    drop(scan);
}

/// Sets the service notification callback (`scan_set_NotifyCB`).
pub fn scan_set_NotifyCB(scan: &mut ScanContext, cb: Option<ScanServiceNotifyCb>) {
    scan.set_notify_cb(cb);
}

/// Executes the DVB scan (`scan_Run`).
pub fn scan_Run(scan: &mut ScanContext) -> VlcResult<()> {
    scan.run()
}

/// Generates an M3U playlist `VlcFrame` from scanned services (`scan_GetM3U`).
pub fn scan_GetM3U(scan: &ScanContext) -> Option<VlcFrame> {
    scan.get_m3u()
}

/// Returns whether the scan has been cancelled (`scan_IsCancelled`).
pub fn scan_IsCancelled(scan: &ScanContext) -> bool {
    scan.is_cancelled()
}

/// Maps `ScanModulation` to its VLC MRL string (`scan_value_modulation`).
pub const fn scan_value_modulation(m: ScanModulation) -> &'static str {
    match m {
        ScanModulation::Qam16 => "16QAM",
        ScanModulation::Qam32 => "32QAM",
        ScanModulation::Qam64 => "64QAM",
        ScanModulation::Qam128 => "128QAM",
        ScanModulation::Qam256 => "256QAM",
        ScanModulation::QamAuto => "QAM",
        ScanModulation::Psk8 => "8PSK",
        ScanModulation::Qpsk => "QPSK",
        ScanModulation::Dqpsk => "DQPSK",
        ScanModulation::Apsk16 => "16APSK",
        ScanModulation::Apsk32 => "32APSK",
        ScanModulation::Vsb8 => "8VSB",
        ScanModulation::Vsb16 => "16VSB",
        ScanModulation::Qam4Nr | ScanModulation::Auto => "",
    }
}

/// Maps `ScanCoderate` to its VLC MRL string (`scan_value_coderate`).
pub const fn scan_value_coderate(c: ScanCoderate) -> &'static str {
    match c {
        ScanCoderate::None => "0",
        ScanCoderate::Rate1_2 => "1/2",
        ScanCoderate::Rate2_3 => "2/3",
        ScanCoderate::Rate3_4 => "3/4",
        ScanCoderate::Rate3_5 => "3/5",
        ScanCoderate::Rate4_5 => "4/5",
        ScanCoderate::Rate5_6 => "5/6",
        ScanCoderate::Rate7_8 => "7/8",
        ScanCoderate::Rate8_9 => "8/9",
        ScanCoderate::Rate9_10 => "9/10",
        ScanCoderate::Auto => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockFrontend {
        tuned_freqs: Vec<u32>,
        filter_ops: Vec<(u16, bool)>,
        cancel_after: Option<usize>,
    }

    impl MockFrontend {
        fn new() -> Self {
            Self {
                tuned_freqs: Vec::new(),
                filter_ops: Vec::new(),
                cancel_after: None,
            }
        }
    }

    impl ScanFrontend for MockFrontend {
        fn tune(&mut self, cfg: &ScanTunerConfig) -> VlcResult<()> {
            self.tuned_freqs.push(cfg.frequency);
            Ok(())
        }

        fn stats(&mut self) -> VlcResult<i32> {
            Ok(250)
        }

        fn demux_filter(&mut self, pid: u16, enable: bool) -> VlcResult<()> {
            self.filter_ops.push((pid, enable));
            Ok(())
        }

        fn demux_read(&mut self, _timeout_ms: u32, buf: &mut [u8]) -> VlcResult<usize> {
            assert_eq!(buf.len(), TS_PACKET_SIZE * SCAN_READ_BUFFER_COUNT);
            Ok(0)
        }

        fn is_cancelled(&self) -> bool {
            self.cancel_after
                .is_some_and(|limit| self.tuned_freqs.len() >= limit)
        }
    }

    #[test]
    fn modulation_coderate_and_guard_constants() {
        assert_eq!(SCAN_READ_BUFFER_COUNT, 20);
        assert_eq!(scan_value_modulation(ScanModulation::Qam64), "64QAM");
        assert_eq!(scan_value_modulation(ScanModulation::Vsb8), "8VSB");
        assert_eq!(scan_value_modulation(ScanModulation::Qam4Nr), "");
        assert_eq!(scan_value_modulation(ScanModulation::Auto), "");

        assert_eq!(scan_value_coderate(ScanCoderate::None), "0");
        assert_eq!(scan_value_coderate(ScanCoderate::Rate3_4), "3/4");
        assert_eq!(scan_value_coderate(ScanCoderate::Auto), "");
        assert_eq!(
            ScanCoderate::Rate5_6.as_rational(),
            Some(VlcRational::new(5, 6))
        );
        assert_eq!(ScanCoderate::Auto.as_rational(), None);

        assert_eq!(
            ScanGuard::Guard19_256.as_rational(),
            Some(VlcRational::new(19, 256))
        );
        assert_eq!(ScanPolarization::Horizontal.as_char(), Some('H'));
        assert_eq!(ScanPolarization::None.as_char(), None);
    }

    #[test]
    fn tuner_config_union_and_service_uri_formatting() {
        let mut param = ScanParameter::default();
        param.scan_type = ScanType::DvbT;
        param.scanlist_file = Some("/tmp/channels.conf".to_string());

        let mut cfg = ScanTunerConfig::from_parameters(&param);
        cfg.frequency = 474_000_000;
        cfg.set_bandwidth(8);
        cfg.modulation = ScanModulation::Qam64;
        assert_eq!(cfg.delivery, ScanDelivery::DvbT);
        assert!(cfg.is_valid_standard());

        let mut svc_t = ScanService::new(101);
        svc_t.name = Some("News HD".to_string());
        svc_t.provider = Some("Public".to_string());
        svc_t.network_name = Some("NatNet".to_string());
        svc_t.tuner_config = Some(cfg);

        assert_eq!(scan_service_GetProgram(&svc_t), 101);
        assert_eq!(scan_service_GetName(&svc_t), Some("News HD"));
        assert_eq!(scan_service_GetProvider(&svc_t), Some("Public"));
        assert_eq!(scan_service_GetNetworkName(&svc_t), Some("NatNet"));
        assert_eq!(
            scan_service_GetUri(&svc_t).as_deref(),
            Some("dvb://frequency=474000000:bandwidth=8:modulation=64QAM")
        );

        let mut cfg_s = ScanTunerConfig {
            frequency: 11_720_000,
            scan_type: ScanType::DvbS,
            delivery: ScanDelivery::DvbS2,
            polarization: ScanPolarization::Vertical,
            inner_fec: ScanCoderate::Rate2_3,
            ..ScanTunerConfig::default()
        };
        cfg_s.set_symbolrate(27_500_000);
        let mut svc_s = ScanService::new(202);
        svc_s.tuner_config = Some(cfg_s);
        assert_eq!(
            svc_s.uri().as_deref(),
            Some("dvb://frequency=11720000:srate=27500000:polarization=V:fec=2/3")
        );

        scan_parameter_Clean(&mut param);
        assert_eq!(param.scanlist_file, None);
        scan_parameter_Init(&mut param);
        assert_eq!(param.scan_type, ScanType::None);
    }

    #[test]
    fn scan_run_and_m3u_generation() {
        let mut param = ScanParameter::default();
        param.scan_type = ScanType::DvbT;
        param.use_nit = true;
        param.frequency = ScanFrequencyRange {
            min: 474_000_000,
            max: 490_000_000,
            step: 8_000_000,
        };
        param.bandwidth = ScanBandwidthRange { min: 8, max: 8 };

        let mut scan = scan_New(param, Box::new(MockFrontend::new())).expect("scan_New");
        scan_set_NotifyCB(
            &mut scan,
            Some(Box::new(|_svc, prev, _updated| Some(prev.unwrap_or(0) + 1))),
        );

        assert!(!scan_IsCancelled(&scan));
        scan_Run(&mut scan).expect("scan_Run succeeds");

        let mut cfg = ScanTunerConfig {
            frequency: 474_000_000,
            scan_type: ScanType::DvbT,
            modulation: ScanModulation::Qam64,
            ..ScanTunerConfig::default()
        };
        cfg.set_bandwidth(8);

        let mut svc = ScanService::new(1);
        svc.name = Some("Channel 1".to_string());
        svc.channel = Some(1);
        svc.tuner_config = Some(cfg);
        scan.notify_service(svc, false);

        assert_eq!(scan.services.len(), 1);
        assert_eq!(scan.services[0].sticky_ref, Some(1));

        let m3u = scan_GetM3U(&scan).expect("m3u frame");
        let text = String::from_utf8(m3u.data).expect("utf8 playlist");
        assert!(text.starts_with("#EXTM3U\n\n"));
        assert!(text.contains("#EXTINF:,,Channel 1\n"));
        assert!(text.contains("#EXTVLCOPT:program=1\n"));
        assert!(text.contains("dvb://frequency=474000000:bandwidth=8:modulation=64QAM"));

        scan_Destroy(scan);
    }

    #[test]
    fn scan_rejects_none_type_and_handles_cancellation() {
        let none_param = ScanParameter::default();
        assert!(scan_New(none_param, Box::new(MockFrontend::new())).is_err());

        let mut param = ScanParameter::default();
        param.scan_type = ScanType::DvbC;
        param.symbolrate = 6_900_000;
        param.frequency = ScanFrequencyRange {
            min: 300_000_000,
            max: 316_000_000,
            step: 8_000_000,
        };
        let mut fe = MockFrontend::new();
        fe.cancel_after = Some(1);
        let mut scan = scan_New(param, Box::new(fe)).expect("scan_New");
        assert!(scan_Run(&mut scan).is_err());
        assert!(scan_IsCancelled(&scan));
    }
}
