//! Pure-Rust port of `videolan/vlc` `modules/access/dvb/access.c`.
//!
//! Upstream provenance:
//! - File: `modules/access/dvb/access.c` (with interface definitions from `dvb.h` and `scan.h`)
//! - Copyright (C) 1998-2010 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides the DVB v4l2 scan-mode access state machine, MRL option parser,
//! demux PID filter table management, frontend tuning/statistics/read callbacks,
//! M3U block emission on scan completion, and stream control queries.

use std::collections::HashMap;

use crate::prelude::*;

/// Maximum number of concurrent demux filter handles (`MAX_DEMUX` in `dvb.h`).
pub const MAX_DEMUX: usize = 256;

/// MPEG Transport Stream packet size in bytes (`TS_PACKET_SIZE` in `dvb.h`).
pub const TS_PACKET_SIZE: usize = 188;

/// Demux filter type identifiers from `dvb.h`.
pub const VIDEO0_TYPE: i32 = 1;
pub const AUDIO0_TYPE: i32 = 2;
pub const TELETEXT0_TYPE: i32 = 3;
pub const SUBTITLE0_TYPE: i32 = 4;
pub const PCR0_TYPE: i32 = 5;
pub const TYPE_INTERVAL: i32 = 5;
pub const OTHER_TYPE: i32 = 21;

/// Maximum time to wait for frontend lock during DVB scanning (`DVB_SCAN_MAX_LOCK_TIME`).
pub const DVB_SCAN_MAX_LOCK_TIME: VlcTick = vlc_tick_from_sec(2);

/// Default PTS delay (`DEFAULT_PTS_DELAY` = 300 ms in `vlc_config.h`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Default M3U playlist content type returned by `STREAM_GET_CONTENT_TYPE`.
pub const DVB_M3U_CONTENT_TYPE: &str = "application/vnd.apple.mpegurl";

/// Module metadata strings matching the upstream `vlc_module_begin()` block.
pub const MODULE_SHORTNAME: &str = "DVB";
pub const MODULE_DESCRIPTION: &str = "DVB input with v4l2 support";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: &[&str] = &[
    "dvb",
    "dvb-s",
    "qpsk",
    "satellite",
    "dvb-c",
    "cable",
    "dvb-t",
    "terrestrial",
];

/// Module option descriptions matching `access.c`.
pub const PROBE_TEXT: &str = "Probe DVB card for capabilities";
pub const PROBE_LONGTEXT: &str = "Some DVB cards do not like to be probed for their capabilities, you can disable this feature if you experience some trouble.";
pub const SATELLITE_TEXT: &str = "Satellite scanning config";
pub const SATELLITE_LONGTEXT: &str = "Filename of config file in share/dvb/dvb-s.";
pub const SCANLIST_TEXT: &str = "Scan tuning list";
pub const SCANLIST_LONGTEXT: &str = "Filename containing initial scan tuning data.";
pub const SCAN_NIT_TEXT: &str = "Use NIT for scanning services";

/// Variable descriptor flags mirrored from `VarInit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DvbVarKind {
    Integer,
    Bool,
    String,
}

/// Definition of a DVB access variable created in `VarInit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbVarSpec {
    pub name: &'static str,
    pub kind: DvbVarKind,
    pub inherit: bool,
}

/// Exact list of variables created by `VarInit` in `access.c`.
pub const DVB_VAR_SPECS: &[DvbVarSpec] = &[
    DvbVarSpec { name: "dvb-adapter", kind: DvbVarKind::Integer, inherit: true },
    DvbVarSpec { name: "dvb-device", kind: DvbVarKind::Integer, inherit: true },
    DvbVarSpec { name: "dvb-frequency", kind: DvbVarKind::Integer, inherit: true },
    DvbVarSpec { name: "dvb-inversion", kind: DvbVarKind::Integer, inherit: true },
    DvbVarSpec { name: "dvb-probe", kind: DvbVarKind::Bool, inherit: true },
    DvbVarSpec { name: "dvb-satellite", kind: DvbVarKind::String, inherit: true },
    DvbVarSpec { name: "dvb-satno", kind: DvbVarKind::Integer, inherit: true },
    DvbVarSpec { name: "dvb-voltage", kind: DvbVarKind::Integer, inherit: true },
    DvbVarSpec { name: "dvb-high-voltage", kind: DvbVarKind::Bool, inherit: true },
    DvbVarSpec { name: "dvb-tone", kind: DvbVarKind::Integer, inherit: true },
    DvbVarSpec { name: "dvb-srate", kind: DvbVarKind::Integer, inherit: true },
    DvbVarSpec { name: "dvb-lnb-lof1", kind: DvbVarKind::Integer, inherit: false },
    DvbVarSpec { name: "dvb-lnb-lof2", kind: DvbVarKind::Integer, inherit: false },
    DvbVarSpec { name: "dvb-lnb-slof", kind: DvbVarKind::Integer, inherit: false },
    DvbVarSpec { name: "dvb-bandwidth", kind: DvbVarKind::Integer, inherit: true },
    DvbVarSpec { name: "dvb-transmission", kind: DvbVarKind::Integer, inherit: true },
    DvbVarSpec { name: "dvb-hierarchy", kind: DvbVarKind::Integer, inherit: true },
];

/// Demux filter handle slot (`demux_handle_t` in `dvb.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DemuxHandle {
    pub pid: i32,
    pub handle: i32,
    pub filter_type: i32,
}

/// DVB frontend/DVR device state (`dvb_sys_t` in `dvb.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DvbSys {
    pub handle: i32,
    pub frontend_handle: i32,
    pub frontend_open: bool,
}

/// Frontend signal statistics (`frontend_statistic_t` in `dvb.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct FrontendStatistic {
    pub snr: i32,
    pub ber: i32,
    pub signal_strength: i32,
}

/// Frontend lock/carrier/signal status (`frontend_status_t` in `dvb.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct FrontendStatus {
    pub has_signal: bool,
    pub has_carrier: bool,
    pub has_lock: bool,
}

/// Scan type (`scan_type_t` in `scan.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub enum ScanType {
    #[default]
    None,
    DvbT,
    DvbS,
    DvbC,
}

/// Scan delivery system (`scan_delivery_t` in `scan.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub enum ScanDelivery {
    #[default]
    Unknown,
    DvbT,
    DvbT2,
    DvbS,
    DvbS2,
    DvbC,
    IsdbT,
}

/// Scan modulation (`scan_modulation_t` in `scan.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub enum ScanModulation {
    #[default]
    Auto,
    Qam16,
    Qam32,
    Qam64,
    Qam128,
    Qam256,
    Qam4Nr,
    QamAuto,
    Psk8,
    Qpsk,
    Dqpsk,
    Apsk16,
    Apsk32,
    Vsb8,
    Vsb16,
}

/// Scan polarization (`scan_polarization_t` in `scan.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub enum ScanPolarization {
    #[default]
    None,
    Horizontal,
    CircLeft,
    CircRight,
    Vertical,
}

/// Tuner configuration passed to `ScanFrontendTuningHandler` (`scan_tuner_config_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct ScanTunerConfig {
    pub frequency: u32,
    /// Represents `i_bandwidth` for terrestrial/cable or `i_symbolrate` for satellite/cable.
    pub bandwidth_or_symbolrate: u32,
    pub modulation: ScanModulation,
    pub polarization: ScanPolarization,
    pub scan_type: ScanType,
    pub delivery: ScanDelivery,
}

impl ScanTunerConfig {
    pub fn bandwidth(&self) -> u32 {
        self.bandwidth_or_symbolrate
    }

    pub fn symbolrate(&self) -> u32 {
        self.bandwidth_or_symbolrate
    }
}

/// Scanlist format (`scan_parameter_t::scanlist_format` in `scan.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub enum ScanlistFormat {
    #[default]
    DvBv3,
    DvBv5,
}

/// Parameters for initializing a DVB scan (`scan_parameter_t` in `scan.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ScanParameter {
    pub scan_type: ScanType,
    pub exhaustive: bool,
    pub use_nit: bool,
    pub free_only: bool,
    pub modulation_set: bool,
    pub symbolrate: u32,
    pub frequency_min: u32,
    pub frequency_max: u32,
    pub frequency_step: u32,
    pub bandwidth_min: u32,
    pub bandwidth_max: u32,
    pub scanlist_file: Option<String>,
    pub scanlist_format: ScanlistFormat,
}

/// Stream control queries handled by `Control()` in `access.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetContentType,
    GetPtsDelay,
    GetSignal,
}

/// Typed response returned from `DvbAccess::control()`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlResponse {
    Bool(bool),
    ContentType(String),
    PtsDelay(VlcTick),
    Signal { snr: f64, strength: f64 },
}

/// Poll outcome returned by `DvbBackend::poll_descriptors`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PollOutcome {
    Ready {
        dvr_readable: bool,
        frontend_event: bool,
    },
    Timeout,
    Interrupted,
}

/// Variable store mirroring VLC object/inherited variables for DVB access.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DvbVarStore {
    vars: HashMap<String, VlcValue>,
    inherited: HashMap<String, VlcValue>,
}

impl DvbVarStore {
    pub fn new() -> Self {
        let mut store = Self::default();
        store.inherited.insert("dvb-probe".to_string(), VlcValue::Bool(true));
        store.inherited.insert("dvb-scan-nit".to_string(), VlcValue::Bool(true));
        store
    }

    pub fn set_inherited(&mut self, name: &str, value: VlcValue) {
        self.inherited.insert(name.to_string(), value);
    }

    /// Mirrors `VarInit` in `access.c`.
    pub fn var_init(&mut self) {
        for spec in DVB_VAR_SPECS {
            let val = if spec.inherit {
                self.inherited
                    .get(spec.name)
                    .cloned()
                    .unwrap_or_else(|| Self::default_for_kind(spec.kind))
            } else {
                Self::default_for_kind(spec.kind)
            };
            self.vars.entry(spec.name.to_string()).or_insert(val);
        }
    }

    fn default_for_kind(kind: DvbVarKind) -> VlcValue {
        match kind {
            DvbVarKind::Integer => VlcValue::Int(0),
            DvbVarKind::Bool => VlcValue::Bool(false),
            DvbVarKind::String => VlcValue::String(String::new()),
        }
    }

    pub fn set(&mut self, name: &str, value: VlcValue) {
        self.vars.insert(name.to_string(), value);
    }

    pub fn get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    pub fn get_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    pub fn inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name).or_else(|| self.inherited.get(name)) {
            Some(VlcValue::Bool(v)) => *v,
            _ => false,
        }
    }
}

/// Abstract hardware/OS/scanner backend required by `access.c` without `unsafe` or FFI.
pub trait DvbBackend {
    fn frontend_open(&mut self, dvb: &mut DvbSys, name: &str) -> VlcResult<()>;
    fn frontend_close(&mut self, dvb: &mut DvbSys);
    fn frontend_set(&mut self, dvb: &mut DvbSys, vars: &DvbVarStore) -> VlcResult<()>;
    fn frontend_poll(&mut self, dvb: &mut DvbSys);
    fn frontend_get_statistic(&self, dvb: &DvbSys) -> VlcResult<FrontendStatistic>;
    fn frontend_get_status(&self, dvb: &DvbSys) -> FrontendStatus;
    fn frontend_fill_scan_parameter(
        &self,
        dvb: &DvbSys,
        param: &mut ScanParameter,
    ) -> VlcResult<()>;

    fn dvr_open(&mut self, dvb: &mut DvbSys) -> VlcResult<()>;
    fn dvr_close(&mut self, dvb: &mut DvbSys);

    fn dmx_set_filter(&mut self, pid: i32, filter_type: i32) -> VlcResult<i32>;
    fn dmx_unset_filter(&mut self, handle: i32) -> VlcResult<()>;

    fn scan_init(&mut self, param: &ScanParameter) -> VlcResult<()>;
    fn scan_destroy(&mut self);
    fn scan_run(&mut self) -> VlcResult<()>;
    fn scan_get_m3u(&mut self) -> Option<VlcFrame>;
    fn scan_is_cancelled(&self) -> bool;

    fn is_killed(&self) -> bool;
    fn now_ticks(&self) -> VlcTick;
    fn poll_descriptors(
        &mut self,
        dvr_fd: i32,
        frontend_fd: i32,
        timeout_ms: i64,
    ) -> VlcResult<PollOutcome>;
    fn read_ts_packets(&mut self, dvr_fd: i32, buf: &mut [u8]) -> VlcResult<usize>;
}

/// Pure-Rust representation of `access_sys_t` + `stream_t` fields used by `access.c`.
#[derive(Debug, Clone)]
pub struct DvbAccess {
    pub name: String,
    pub location: String,
    pub preparsing: bool,
    pub vars: DvbVarStore,
    pub demux_handles: [DemuxHandle; MAX_DEMUX],
    pub dvb: DvbSys,
    pub scan_active: bool,
    pub done: bool,
    pub opened: bool,
}

impl DvbAccess {
    /// Creates an unopened DVB access instance for `name` and MRL `location`.
    pub fn new(name: impl Into<String>, location: impl Into<String>, preparsing: bool) -> Self {
        Self {
            name: name.into(),
            location: location.into(),
            preparsing,
            vars: DvbVarStore::new(),
            demux_handles: [DemuxHandle::default(); MAX_DEMUX],
            dvb: DvbSys::default(),
            scan_active: false,
            done: false,
            opened: false,
        }
    }

    /// Ports `VarInit()` from `access.c`.
    pub fn var_init(&mut self) {
        self.vars.var_init();
    }

    /// Ports `ParseMRL()` from `access.c`.
    pub fn parse_mrl(&mut self) -> VlcResult<()> {
        let input = self.location.as_bytes();
        let mut pos = 0;

        while pos < input.len() {
            let rest = &self.location[pos..];

            if let Some((consumed, val)) = try_parse_int_option(rest, "adapter=") {
                self.vars.set("dvb-adapter", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "device=") {
                self.vars.set("dvb-device", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "frequency=") {
                self.vars.set("dvb-frequency", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "inversion=") {
                self.vars.set("dvb-inversion", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_bool_option(rest, "probe=") {
                self.vars.set("dvb-probe", VlcValue::Bool(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_bool_option(rest, "budget-mode=") {
                self.vars.set("dvb-budget-mode", VlcValue::Bool(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_string_option(rest, "satellite=") {
                self.vars.set("dvb-satellite", VlcValue::String(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "voltage=") {
                self.vars.set("dvb-voltage", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_bool_option(rest, "high-voltage=") {
                self.vars.set("dvb-high-voltage", VlcValue::Bool(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "tone=") {
                self.vars.set("dvb-tone", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "satno=") {
                self.vars.set("dvb-satno", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "srate=") {
                self.vars.set("dvb-srate", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "lnb-lof1=") {
                self.vars.set("dvb-lnb-lof1", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "lnb-lof2=") {
                self.vars.set("dvb-lnb-lof2", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "lnb-slof=") {
                self.vars.set("dvb-lnb-slof", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "bandwidth=") {
                self.vars.set("dvb-bandwidth", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "transmission=") {
                self.vars.set("dvb-transmission", VlcValue::Int(val));
                pos += consumed;
            } else if let Some((consumed, val)) = try_parse_int_option(rest, "hierarchy=") {
                self.vars.set("dvb-hierarchy", VlcValue::Int(val));
                pos += consumed;
            } else if let Some(after_prefix) = rest.strip_prefix("polarization=") {
                let first = after_prefix
                    .chars()
                    .next()
                    .ok_or_else(|| VlcError::Generic("illegal polarization".to_string()))?;
                let voltage = match first {
                    'V' | 'v' => 13,
                    'H' | 'h' => 18,
                    other => {
                        return Err(VlcError::Generic(format!(
                            "illegal polarization {other}"
                        )));
                    }
                };
                self.vars.set("dvb-voltage", VlcValue::Int(voltage));
                pos += "polarization=".len();
            } else {
                return Err(VlcError::Generic(format!("unknown option ({rest})")));
            }

            if pos < input.len() {
                let ch_len = self.location[pos..]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
                pos += ch_len;
            }
        }

        Ok(())
    }

    /// Ports `Open()` from `access.c`.
    ///
    /// Returns an error during preparsing or when a non-zero `dvb-frequency` is
    /// specified (yielding to the DTV plugin, matching `return VLC_EGENERIC;`).
    pub fn open<B: DvbBackend>(&mut self, backend: &mut B) -> VlcResult<()> {
        if self.preparsing {
            return Err(VlcError::Generic("preparsing not supported".to_string()));
        }

        self.var_init();
        self.parse_mrl()?;

        let scan_mode = self.vars.get_integer("dvb-frequency") == 0;
        if !scan_mode {
            return Err(VlcError::Generic(
                "non-zero frequency handled by DTV plugin".to_string(),
            ));
        }

        let name = self.name.clone();
        backend.frontend_open(&mut self.dvb, &name)?;

        if let Err(err) = backend.dvr_open(&mut self.dvb) {
            backend.frontend_close(&mut self.dvb);
            return Err(err);
        }

        let mut parameter = ScanParameter {
            use_nit: self.vars.inherit_bool("dvb-scan-nit"),
            ..ScanParameter::default()
        };

        if let Err(err) = backend.frontend_fill_scan_parameter(&self.dvb, &mut parameter) {
            self.close(backend);
            return Err(err);
        }

        if let Err(err) = backend.scan_init(&parameter) {
            self.close(backend);
            return Err(err);
        }

        self.scan_active = true;
        self.done = false;
        self.opened = true;
        Ok(())
    }

    /// Ports `Close()` from `access.c`.
    pub fn close<B: DvbBackend>(&mut self, backend: &mut B) {
        self.filter_unset(backend, MAX_DEMUX);
        backend.dvr_close(&mut self.dvb);
        backend.frontend_close(&mut self.dvb);
        backend.scan_destroy();
        self.scan_active = false;
        self.opened = false;
    }

    /// Ports `ScanFrontendTuningHandler()` from `access.c`.
    pub fn scan_frontend_tuning<B: DvbBackend>(
        &mut self,
        backend: &mut B,
        cfg: &ScanTunerConfig,
    ) -> VlcResult<()> {
        self.vars
            .set("dvb-frequency", VlcValue::Int(cfg.frequency as i64));
        self.vars.set(
            "dvb-bandwidth",
            VlcValue::Int(cfg.bandwidth_or_symbolrate as i64),
        );

        if cfg.polarization != ScanPolarization::None {
            let voltage = if cfg.polarization == ScanPolarization::Horizontal {
                18
            } else {
                13
            };
            self.vars.set("dvb-voltage", VlcValue::Int(voltage));
        }

        if cfg.symbolrate() != 0 {
            self.vars
                .set("dvb-srate", VlcValue::Int(cfg.symbolrate() as i64));
        }

        backend.frontend_set(&mut self.dvb, &self.vars)
    }

    /// Ports `ScanStatsCallback()` from `access.c`.
    pub fn scan_stats<B: DvbBackend>(&self, backend: &B) -> VlcResult<i32> {
        let stat = backend.frontend_get_statistic(&self.dvb)?;
        Ok(stat.snr)
    }

    /// Ports `ScanFilterHandler()` from `access.c`.
    pub fn scan_filter<B: DvbBackend>(
        &mut self,
        backend: &mut B,
        pid: u16,
        set: bool,
    ) -> VlcResult<()> {
        if set {
            self.filter_set(backend, pid as i32, OTHER_TYPE);
        }
        Ok(())
    }

    /// Ports `ScanReadCallback()` from `access.c`.
    ///
    /// Reads up to `packets_max` TS packets into `packet_buf`, returning the
    /// number of complete `TS_PACKET_SIZE`-byte packets read.
    pub fn scan_read<B: DvbBackend>(
        &mut self,
        backend: &mut B,
        probe_timeout: u32,
        packets_max: usize,
        packet_buf: &mut [u8],
    ) -> VlcResult<usize> {
        let needed_len = packets_max.saturating_mul(TS_PACKET_SIZE);
        if packet_buf.len() < needed_len {
            return Err(VlcError::InvalidArg(
                "packet buffer smaller than packets_max * TS_PACKET_SIZE".to_string(),
            ));
        }

        let status = backend.frontend_get_status(&self.dvb);
        let mut has_lock = status.has_lock;
        let mut scan_start = backend.now_ticks();
        let mut count = 0usize;

        while count == 0 {
            let timeout_ticks: VlcTick = if has_lock {
                probe_timeout as VlcTick
            } else {
                DVB_SCAN_MAX_LOCK_TIME
            };

            let poll_outcome = loop {
                if backend.is_killed() || backend.scan_is_cancelled() {
                    break PollOutcome::Timeout;
                }

                let poll_timeout = scan_start - backend.now_ticks() + timeout_ticks;
                if poll_timeout < 0 {
                    break PollOutcome::Timeout;
                }

                match backend.poll_descriptors(
                    self.dvb.handle,
                    self.dvb.frontend_handle,
                    poll_timeout / 1000,
                )? {
                    PollOutcome::Interrupted => continue,
                    other => break other,
                }
            };

            let (dvr_readable, frontend_event) = match poll_outcome {
                PollOutcome::Timeout => {
                    return Err(VlcError::NotFound("DVB scan read timed out".to_string()));
                }
                PollOutcome::Ready {
                    dvr_readable,
                    frontend_event,
                } => (dvr_readable, frontend_event),
                PollOutcome::Interrupted => {
                    return Err(VlcError::Generic("poll interrupted".to_string()));
                }
            };

            if frontend_event {
                backend.frontend_poll(&mut self.dvb);
                let updated = backend.frontend_get_status(&self.dvb);
                if updated.has_lock && !has_lock {
                    scan_start = backend.now_ticks();
                    has_lock = true;
                }
            }

            if dvr_readable {
                let slice = &mut packet_buf[..needed_len];
                match backend.read_ts_packets(self.dvb.handle, slice) {
                    Ok(bytes_read) => {
                        count = bytes_read / TS_PACKET_SIZE;
                    }
                    Err(_) => break,
                }
            }
        }

        Ok(count)
    }

    /// Ports `BlockScan()` from `access.c`.
    ///
    /// Returns `(Some(m3u_frame), eof)` when scanning finishes for the first time,
    /// and `(None, true)` on subsequent EOF calls.
    pub fn block_scan<B: DvbBackend>(&mut self, backend: &mut B) -> (Option<VlcFrame>, bool) {
        if !self.scan_active {
            return (None, true);
        }

        if backend.scan_run().is_err() {
            let block = if !self.done {
                self.done = true;
                backend.scan_get_m3u()
            } else {
                None
            };
            (block, true)
        } else {
            (None, false)
        }
    }

    /// Ports `Control()` from `access.c`.
    pub fn control<B: DvbBackend>(
        &self,
        backend: &B,
        query: StreamControlQuery,
    ) -> VlcResult<StreamControlResponse> {
        match query {
            StreamControlQuery::CanSeek
            | StreamControlQuery::CanFastSeek
            | StreamControlQuery::CanPause
            | StreamControlQuery::CanControlPace => Ok(StreamControlResponse::Bool(false)),
            StreamControlQuery::GetContentType => Ok(StreamControlResponse::ContentType(
                DVB_M3U_CONTENT_TYPE.to_string(),
            )),
            StreamControlQuery::GetPtsDelay => Ok(StreamControlResponse::PtsDelay(DEFAULT_PTS_DELAY)),
            StreamControlQuery::GetSignal => {
                let (snr, strength) = match backend.frontend_get_statistic(&self.dvb) {
                    Ok(stat) => (
                        stat.snr as f64 / 65535.0,
                        stat.signal_strength as f64 / 65535.0,
                    ),
                    Err(_) => (0.0, 0.0),
                };
                Ok(StreamControlResponse::Signal { snr, strength })
            }
        }
    }

    /// Ports `FilterSet()` from `access.c`.
    pub fn filter_set<B: DvbBackend>(&mut self, backend: &mut B, pid: i32, filter_type: i32) {
        let mut free_slot = None;

        for (idx, slot) in self.demux_handles.iter().enumerate() {
            if slot.filter_type == 0 {
                free_slot = Some(idx);
                break;
            }
            if slot.pid == pid {
                return;
            }
        }

        let Some(idx) = free_slot else {
            return;
        };

        if let Ok(handle) = backend.dmx_set_filter(pid, filter_type) {
            self.demux_handles[idx].handle = handle;
            self.demux_handles[idx].filter_type = filter_type;
            self.demux_handles[idx].pid = pid;
        }
    }

    /// Ports `FilterUnset()` from `access.c`.
    pub fn filter_unset<B: DvbBackend>(&mut self, backend: &mut B, max: usize) {
        let limit = max.min(self.demux_handles.len());
        for slot in &mut self.demux_handles[..limit] {
            if slot.filter_type != 0 {
                let _ = backend.dmx_unset_filter(slot.handle);
                slot.filter_type = 0;
            }
        }
    }
}

/// Parses a C `strtol(..., 0)`-style integer prefix (decimal, `0x` hex, or `0` octal).
fn parse_c_int_prefix(s: &str) -> Option<(usize, i64)> {
    let bytes = s.as_bytes();
    let mut idx = 0;

    while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
        idx += 1;
    }

    let sign = if idx < bytes.len() && bytes[idx] == b'-' {
        idx += 1;
        -1i64
    } else if idx < bytes.len() && bytes[idx] == b'+' {
        idx += 1;
        1i64
    } else {
        1i64
    };

    let radix = if s[idx..].starts_with("0x") || s[idx..].starts_with("0X") {
        idx += 2;
        16
    } else if idx < bytes.len() && bytes[idx] == b'0' {
        8
    } else {
        10
    };

    let digits_start = idx;
    while idx < bytes.len() && (bytes[idx] as char).is_digit(radix) {
        idx += 1;
    }

    if idx == digits_start {
        if radix == 8 && bytes.get(digits_start.saturating_sub(1)) == Some(&b'0') {
            return Some((digits_start, 0));
        }
        return Some((0, 0));
    }

    let digits = &s[digits_start..idx];
    let parsed = i64::from_str_radix(digits, radix).ok()?;
    Some((idx, sign.saturating_mul(parsed)))
}

fn try_parse_int_option(rest: &str, prefix: &str) -> Option<(usize, i64)> {
    let after = rest.strip_prefix(prefix)?;
    let (consumed, val) = parse_c_int_prefix(after)?;
    Some((prefix.len() + consumed, val))
}

fn try_parse_bool_option(rest: &str, prefix: &str) -> Option<(usize, bool)> {
    let (consumed, val) = try_parse_int_option(rest, prefix)?;
    Some((consumed, val != 0))
}

fn try_parse_string_option(rest: &str, prefix: &str) -> Option<(usize, String)> {
    let after = rest.strip_prefix(prefix)?;
    let token = match after.find(':') {
        Some(colon_idx) => &after[..colon_idx],
        None => after,
    };
    Some((prefix.len() + token.len(), token.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDvbBackend {
        opened_frontend: bool,
        opened_dvr: bool,
        scan_initialized: bool,
        scan_finished: bool,
        next_handle: i32,
        unset_handles: Vec<i32>,
        stats: FrontendStatistic,
        status_sequence: Vec<FrontendStatus>,
        poll_sequence: Vec<PollOutcome>,
        ts_payload: Vec<u8>,
        ticks: VlcTick,
        last_set_frequency: i64,
    }

    impl Default for MockDvbBackend {
        fn default() -> Self {
            Self {
                opened_frontend: false,
                opened_dvr: false,
                scan_initialized: false,
                scan_finished: false,
                next_handle: 10,
                unset_handles: Vec::new(),
                stats: FrontendStatistic {
                    snr: 32768,
                    ber: 0,
                    signal_strength: 65535,
                },
                status_sequence: Vec::new(),
                poll_sequence: Vec::new(),
                ts_payload: Vec::new(),
                ticks: VLC_TICK_0,
                last_set_frequency: 0,
            }
        }
    }

    impl DvbBackend for MockDvbBackend {
        fn frontend_open(&mut self, dvb: &mut DvbSys, _name: &str) -> VlcResult<()> {
            self.opened_frontend = true;
            dvb.frontend_handle = 3;
            dvb.frontend_open = true;
            Ok(())
        }

        fn frontend_close(&mut self, dvb: &mut DvbSys) {
            self.opened_frontend = false;
            dvb.frontend_open = false;
            dvb.frontend_handle = -1;
        }

        fn frontend_set(&mut self, _dvb: &mut DvbSys, vars: &DvbVarStore) -> VlcResult<()> {
            self.last_set_frequency = vars.get_integer("dvb-frequency");
            Ok(())
        }

        fn frontend_poll(&mut self, _dvb: &mut DvbSys) {
            if self.status_sequence.len() > 1 {
                self.status_sequence.remove(0);
            }
        }

        fn frontend_get_statistic(&self, _dvb: &DvbSys) -> VlcResult<FrontendStatistic> {
            Ok(self.stats)
        }

        fn frontend_get_status(&self, _dvb: &DvbSys) -> FrontendStatus {
            self.status_sequence
                .first()
                .copied()
                .unwrap_or(FrontendStatus {
                    has_signal: true,
                    has_carrier: true,
                    has_lock: true,
                })
        }

        fn frontend_fill_scan_parameter(
            &self,
            _dvb: &DvbSys,
            param: &mut ScanParameter,
        ) -> VlcResult<()> {
            param.scan_type = ScanType::DvbT;
            Ok(())
        }

        fn dvr_open(&mut self, dvb: &mut DvbSys) -> VlcResult<()> {
            self.opened_dvr = true;
            dvb.handle = 4;
            Ok(())
        }

        fn dvr_close(&mut self, dvb: &mut DvbSys) {
            self.opened_dvr = false;
            dvb.handle = -1;
        }

        fn dmx_set_filter(&mut self, _pid: i32, _filter_type: i32) -> VlcResult<i32> {
            let h = self.next_handle;
            self.next_handle += 1;
            Ok(h)
        }

        fn dmx_unset_filter(&mut self, handle: i32) -> VlcResult<()> {
            self.unset_handles.push(handle);
            Ok(())
        }

        fn scan_init(&mut self, _param: &ScanParameter) -> VlcResult<()> {
            self.scan_initialized = true;
            Ok(())
        }

        fn scan_destroy(&mut self) {
            self.scan_initialized = false;
        }

        fn scan_run(&mut self) -> VlcResult<()> {
            if self.scan_finished {
                Err(VlcError::Eof)
            } else {
                self.scan_finished = true;
                Ok(())
            }
        }

        fn scan_get_m3u(&mut self) -> Option<VlcFrame> {
            Some(VlcFrame::new(b"#EXTM3U\n".to_vec()))
        }

        fn scan_is_cancelled(&self) -> bool {
            false
        }

        fn is_killed(&self) -> bool {
            false
        }

        fn now_ticks(&self) -> VlcTick {
            self.ticks
        }

        fn poll_descriptors(
            &mut self,
            _dvr_fd: i32,
            _frontend_fd: i32,
            _timeout_ms: i64,
        ) -> VlcResult<PollOutcome> {
            if self.poll_sequence.is_empty() {
                Ok(PollOutcome::Timeout)
            } else {
                Ok(self.poll_sequence.remove(0))
            }
        }

        fn read_ts_packets(&mut self, _dvr_fd: i32, buf: &mut [u8]) -> VlcResult<usize> {
            let n = buf.len().min(self.ts_payload.len());
            buf[..n].copy_from_slice(&self.ts_payload[..n]);
            Ok(n)
        }
    }

    #[test]
    fn parse_mrl_parses_numeric_bool_string_and_polarization() {
        let mut access = DvbAccess::new(
            "dvb",
            "adapter=1:frequency=0x1e8480:probe=0:satellite=Astra-19.2E:srate=27500:polarization=H",
            false,
        );
        access.var_init();
        access.parse_mrl().expect("valid MRL should parse");

        assert_eq!(access.vars.get_integer("dvb-adapter"), 1);
        assert_eq!(access.vars.get_integer("dvb-frequency"), 0x1e8480);
        assert_eq!(access.vars.get("dvb-probe"), Some(&VlcValue::Bool(false)));
        assert_eq!(
            access.vars.get("dvb-satellite"),
            Some(&VlcValue::String("Astra-19.2E".to_string()))
        );
        assert_eq!(access.vars.get_integer("dvb-voltage"), 18);
        assert_eq!(access.vars.get_integer("dvb-srate"), 27500);
    }

    #[test]
    fn parse_mrl_rejects_invalid_polarization_and_unknown_options() {
        let mut bad_pol = DvbAccess::new("dvb", "polarization=X", false);
        assert!(bad_pol.parse_mrl().is_err());

        let mut unknown = DvbAccess::new("dvb", "bogus=123", false);
        assert!(unknown.parse_mrl().is_err());
    }

    #[test]
    fn open_block_scan_control_and_close_lifecycle() {
        let mut backend = MockDvbBackend::default();
        let mut access = DvbAccess::new("dvb", "adapter=0:frequency=0", false);

        access.open(&mut backend).expect("scan mode open succeeds");
        assert!(backend.opened_frontend);
        assert!(backend.opened_dvr);
        assert!(backend.scan_initialized);

        // First BlockScan advances scan, second finishes and yields M3U once.
        let (b1, eof1) = access.block_scan(&mut backend);
        assert!(b1.is_none() && !eof1);

        let (b2, eof2) = access.block_scan(&mut backend);
        assert!(eof2);
        assert_eq!(b2.expect("M3U emitted once").data, b"#EXTM3U\n");

        let (b3, eof3) = access.block_scan(&mut backend);
        assert!(b3.is_none() && eof3);

        assert_eq!(
            access.control(&backend, StreamControlQuery::GetContentType),
            Ok(StreamControlResponse::ContentType(
                DVB_M3U_CONTENT_TYPE.to_string()
            ))
        );
        assert_eq!(
            access.control(&backend, StreamControlQuery::GetPtsDelay),
            Ok(StreamControlResponse::PtsDelay(DEFAULT_PTS_DELAY))
        );
        match access
            .control(&backend, StreamControlQuery::GetSignal)
            .expect("signal query succeeds")
        {
            StreamControlResponse::Signal { snr, strength } => {
                assert!((snr - (32768.0 / 65535.0)).abs() < 1e-6);
                assert!((strength - 1.0).abs() < 1e-6);
            }
            other => panic!("unexpected response: {other:?}"),
        }

        access.filter_set(&mut backend, 0x10, OTHER_TYPE);
        access.filter_set(&mut backend, 0x10, OTHER_TYPE); // duplicate PID ignored
        assert_eq!(access.demux_handles[0].pid, 0x10);
        assert_eq!(access.demux_handles[1].filter_type, 0);

        access.close(&mut backend);
        assert!(!backend.opened_frontend);
        assert!(!backend.opened_dvr);
        assert!(!backend.scan_initialized);
        assert_eq!(backend.unset_handles, vec![10]);
    }

    #[test]
    fn scan_read_handles_lock_acquisition_and_ts_packets() {
        let mut backend = MockDvbBackend {
            status_sequence: vec![
                FrontendStatus {
                    has_signal: true,
                    has_carrier: false,
                    has_lock: false,
                },
                FrontendStatus {
                    has_signal: true,
                    has_carrier: true,
                    has_lock: true,
                },
            ],
            poll_sequence: vec![
                PollOutcome::Ready {
                    dvr_readable: false,
                    frontend_event: true,
                },
                PollOutcome::Interrupted,
                PollOutcome::Ready {
                    dvr_readable: true,
                    frontend_event: false,
                },
            ],
            ts_payload: vec![0x47u8; TS_PACKET_SIZE * 2],
            ..MockDvbBackend::default()
        };

        let mut access = DvbAccess::new("dvb", "", false);
        access.open(&mut backend).expect("open succeeds");

        let mut buf = vec![0u8; TS_PACKET_SIZE * 4];
        let count = access
            .scan_read(&mut backend, 500_000, 4, &mut buf)
            .expect("scan_read returns packets");
        assert_eq!(count, 2);
        assert_eq!(&buf[..TS_PACKET_SIZE], &[0x47u8; TS_PACKET_SIZE]);
    }
}
