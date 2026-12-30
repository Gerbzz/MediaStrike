//! Pure-Rust port of `videolan/vlc` `modules/access/dvb/scan.c` (and its
//! companion declarations from `modules/access/dvb/scan.h` / `scan_list.h`).
//!
//! Provenance:
//!   Upstream file: `videolan/vlc` `modules/access/dvb/scan.c` (~1927 LOC)
//!   Copyright (C) 2008, 2010 VLC authors and VideoLAN
//!   Authors: Laurent Aimar <fenrir@videolan.org>,
//!            David Kaplan <david@2of1.org>,
//!            Ilkka Ollakka <ileoo@videolan.org>
//!   License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)
//!
//! This module implements DVB-T, DVB-S/S2, and DVB-C frequency/parameter
//! enumeration, MPEG-TS PSI/SI table reassembly and parsing (PAT, SDT, NIT),
//! DVB descriptor decoding (service, terrestrial/satellite/cable delivery
//! systems, service list, EICTA LCN, network name), multiplex/service tracking,
//! scan execution orchestration, and M3U playlist generation.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Upstream constants from scan.c / scan.h / dvb.h
// ---------------------------------------------------------------------------

pub const PSI_PAT_PID: u16 = 0x00;
pub const SI_NIT_PID: u16 = 0x10;
pub const SI_SDT_PID: u16 = 0x11;

pub const NIT_CURRENT_NETWORK_TABLE_ID: u8 = 0x40;
pub const NIT_OTHER_NETWORK_TABLE_ID: u8 = 0x41;
pub const SDT_CURRENT_TS_TABLE_ID: u8 = 0x42;
pub const SDT_OTHER_TS_TABLE_ID: u8 = 0x46;

pub const NETWORK_ID_RESERVED: u16 = 0x0000;

pub const TS_PACKET_SIZE: usize = 188;
pub const SCAN_READ_BUFFER_COUNT: usize = 20;

/// Descriptor tags used by `ParseSDT` and `ParseNIT`.
pub const DR_TAG_NETWORK_NAME: u8 = 0x40;
pub const DR_TAG_SERVICE_LIST: u8 = 0x41;
pub const DR_TAG_SAT_DELIVERY_SYSTEM: u8 = 0x43;
pub const DR_TAG_CABLE_DELIVERY_SYSTEM: u8 = 0x44;
pub const DR_TAG_SERVICE: u8 = 0x48;
pub const DR_TAG_TERR_DELIVERY_SYSTEM: u8 = 0x5A;
pub const DR_TAG_PRIVATE_DATA_SPECIFIER: u8 = 0x5F;
pub const DR_TAG_EICTA_LCN: u8 = 0x83;

/// EICTA private data specifier ID for Logical Channel Number descriptors.
pub const EICTA_PRIVATE_DATA_ID: u32 = 0x0000_0028;

/// Symbol rates from dvb-tools dvb-c files (in kSym/s, multiplied by 1000).
const DVBC_SYMBOLRATES: [u16; 3] = [6900, 6875, 6950];

/// DVB-C frequency table (in 10 kHz units, multiplied by 10000 for Hz).
/// Values taken from dvb-scan utils frequency-files, sorted by frequency of occurrence.
const DVBC_FREQUENCIES: [u32; 150] = [
    41000, 39400, 40200, 38600, 41800, 36200, 44200, 43400, 37000, 35400, 42600, 37800,
    34600, 45800, 45000, 46600, 32200, 51400, 49000, 33800, 31400, 30600, 47400, 71400,
    69000, 68200, 58600, 56200, 54600, 49800, 48200, 33000, 79400, 72200, 69800, 67400,
    66600, 65000, 64200, 61000, 55400, 53000, 52200, 50600, 29800, 16200, 15400, 11300,
    78600, 77000, 76200, 75400, 74600, 73800, 73000, 70600, 57800, 57000, 53800, 12100,
    81000, 77800, 65800, 63400, 61800, 29000, 17000, 85000, 84200, 83400, 81800, 80200,
    59400, 36900, 28300, 26600, 25800, 25000, 24200, 23400, 85800, 74800, 73200, 72800,
    72400, 72000, 66000, 65600, 60200, 42500, 41700, 40900, 40100, 39300, 38500, 37775,
    37700, 37200, 36100, 35600, 35300, 34700, 34500, 33900, 33700, 32900, 32300, 32100,
    31500, 31300, 30500, 29900, 29700, 29100, 28950, 28200, 28000, 27500, 27400, 27200,
    26700, 25900, 25500, 25100, 24300, 24100, 23500, 23200, 22700, 22600, 21900, 21800,
    21100, 20300, 19500, 18700, 17900, 17100, 16300, 15500, 14700, 14600, 14500, 14300,
    13900, 13700, 13100, 12900, 12500, 12300,
];

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct DvbTBand {
    _name: &'static str,
    min: u32,
    max: u32,
}

const DVBT_BANDS: [DvbTBand; 2] = [
    DvbTBand {
        _name: "VHF",
        min: 174,
        max: 230,
    },
    DvbTBand {
        _name: "UHF",
        min: 470,
        max: 862,
    },
];

// ---------------------------------------------------------------------------
// Enums mirroring scan.h and scan.c
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum ScanType {
    #[default]
    None = 0,
    DvbT = 1,
    DvbS = 2,
    DvbC = 3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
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

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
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

impl ScanModulation {
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            0x00 => Self::Auto,
            0x01 => Self::Qam16,
            0x02 => Self::Qam32,
            0x03 => Self::Qam64,
            0x04 => Self::Qam128,
            0x05 => Self::Qam256,
            0x06 => Self::Qam4Nr,
            0x07 => Self::QamAuto,
            0x08 => Self::Psk8,
            0x09 => Self::Qpsk,
            0x0A => Self::Dqpsk,
            0x0B => Self::Apsk16,
            0x0C => Self::Apsk32,
            0x0D => Self::Vsb8,
            0x0E => Self::Vsb16,
            _ => Self::Auto,
        }
    }

    pub const fn as_raw(self) -> u8 {
        self as u8
    }
}

pub const fn make_tuple(a: i32, b: i32) -> i32 {
    (a << 16) | b
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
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

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum ScanPolarization {
    #[default]
    None = 0,
    Horizontal = b'H',
    CircLeft = b'L',
    CircRight = b'R',
    Vertical = b'V',
}

impl ScanPolarization {
    pub const fn as_char(self) -> char {
        match self {
            Self::None => '\0',
            Self::Horizontal => 'H',
            Self::CircLeft => 'L',
            Self::CircRight => 'R',
            Self::Vertical => 'V',
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ScanGuard {
    #[default]
    Auto = 0,
    G1_4 = make_tuple(1, 4),
    G1_8 = make_tuple(1, 8),
    G1_16 = make_tuple(1, 16),
    G1_32 = make_tuple(1, 32),
    G1_128 = make_tuple(1, 128),
    G19_128 = make_tuple(19, 128),
    G19_256 = make_tuple(19, 256),
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanServiceType {
    #[default]
    Reserved,
    DigitalTelevision,
    DigitalRadio,
    DigitalRadioAc,
    DigitalMpeg2Hd,
    DigitalTelevisionAcSd,
    DigitalTelevisionAcHd,
    Other(u8),
}

impl ScanServiceType {
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            0x00 => Self::Reserved,
            0x01 => Self::DigitalTelevision,
            0x02 => Self::DigitalRadio,
            0x0A => Self::DigitalRadioAc,
            0x11 => Self::DigitalMpeg2Hd,
            0x16 => Self::DigitalTelevisionAcSd,
            0x19 => Self::DigitalTelevisionAcHd,
            other => Self::Other(other),
        }
    }

    pub const fn as_raw(self) -> u8 {
        match self {
            Self::Reserved => 0x00,
            Self::DigitalTelevision => 0x01,
            Self::DigitalRadio => 0x02,
            Self::DigitalRadioAc => 0x0A,
            Self::DigitalMpeg2Hd => 0x11,
            Self::DigitalTelevisionAcSd => 0x16,
            Self::DigitalTelevisionAcHd => 0x19,
            Self::Other(v) => v,
        }
    }

    pub const fn is_supported(self) -> bool {
        matches!(
            self,
            Self::DigitalTelevision
                | Self::DigitalRadio
                | Self::DigitalMpeg2Hd
                | Self::DigitalTelevisionAcSd
                | Self::DigitalTelevisionAcHd
                | Self::DigitalRadioAc
        )
    }

    pub const fn m3u_description(self) -> &'static str {
        match self {
            Self::DigitalTelevision => "Digital television",
            Self::DigitalTelevisionAcSd => "Digital television advanced codec SD",
            Self::DigitalTelevisionAcHd => "Digital television advanced codec HD",
            Self::DigitalRadio => "Digital radio",
            _ => "Unknown",
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanListFormat {
    #[default]
    DvbV3,
    DvbV5,
}

// ---------------------------------------------------------------------------
// Core configuration & parameter structs
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ScanTunerConfig {
    pub frequency: u32,
    /// Mirrors C union `{ unsigned i_bandwidth; unsigned i_symbolrate; }`.
    pub bandwidth_or_symbolrate: u32,
    pub modulation: ScanModulation,
    pub coderate_lp: ScanCoderate,
    pub coderate_hp: ScanCoderate,
    pub inner_fec: ScanCoderate,
    pub polarization: ScanPolarization,
    pub scan_type: ScanType,
    pub delivery: ScanDelivery,
}

impl ScanTunerConfig {
    pub fn init(params: &ScanParameter) -> Self {
        let delivery = match params.scan_type {
            ScanType::DvbT => ScanDelivery::DvbT,
            ScanType::DvbS => ScanDelivery::DvbS,
            ScanType::DvbC => ScanDelivery::DvbC,
            ScanType::None => ScanDelivery::Unknown,
        };
        Self {
            frequency: 0,
            bandwidth_or_symbolrate: 0,
            modulation: ScanModulation::Auto,
            coderate_lp: ScanCoderate::Auto,
            coderate_hp: ScanCoderate::Auto,
            inner_fec: ScanCoderate::Auto,
            polarization: ScanPolarization::None,
            scan_type: params.scan_type,
            delivery,
        }
    }

    pub const fn bandwidth(&self) -> u32 {
        self.bandwidth_or_symbolrate
    }

    pub fn set_bandwidth(&mut self, bw: u32) {
        self.bandwidth_or_symbolrate = bw;
    }

    pub const fn symbolrate(&self) -> u32 {
        self.bandwidth_or_symbolrate
    }

    pub fn set_symbolrate(&mut self, srate: u32) {
        self.bandwidth_or_symbolrate = srate;
    }

    pub const fn standard_validate(&self) -> bool {
        if self.frequency == 0 || self.frequency == u32::MAX / 10 {
            return false;
        }
        if matches!(self.scan_type, ScanType::DvbT) && self.bandwidth() == 0 {
            return false;
        }
        true
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ScanFrequencyRange {
    pub min: u32,
    pub max: u32,
    pub step: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ScanBandwidthRange {
    pub min: u32,
    pub max: u32,
}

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

impl ScanParameter {
    pub fn init() -> Self {
        Self::default()
    }

    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ScanListEntry {
    pub channel: Option<String>,
    pub freq: u32,
    pub bw: u32,
    pub rate: u32,
    pub modulation: ScanModulation,
    pub coderate_lp: ScanCoderate,
    pub coderate_hp: ScanCoderate,
    pub inner_fec: ScanCoderate,
    pub guard_interval: ScanGuard,
    pub delivery: ScanDelivery,
    pub polarization: ScanPolarization,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ScanEnumeration {
    pub modulation: ScanModulation,
    pub symbolrate_index: usize,
    pub index: usize,
}

// ---------------------------------------------------------------------------
// Service and Multiplex structures
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ScanService {
    pub mplex_id: Option<usize>,
    pub sticky_ref: Option<u64>,
    pub original_network_id: u16,
    pub program: u16,
    pub service_type: ScanServiceType,
    pub name: Option<String>,
    pub provider: Option<String>,
    /// Logical channel number (`(uint16_t)-1` = `u16::MAX` when unset).
    pub channel: u16,
    pub crypted: bool,
    pub original_network_name: Option<String>,
}

impl ScanService {
    pub fn new(program: u16) -> Self {
        Self {
            mplex_id: None,
            sticky_ref: None,
            original_network_id: NETWORK_ID_RESERVED,
            program,
            service_type: ScanServiceType::Reserved,
            name: None,
            provider: None,
            channel: u16::MAX,
            crypted: false,
            original_network_name: None,
        }
    }

    pub fn get_name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn get_provider(&self) -> Option<&str> {
        self.provider.as_deref()
    }

    pub const fn get_program(&self) -> u16 {
        self.program
    }

    pub fn get_uri(&self, mplex: Option<&ScanMultiplex>) -> Option<String> {
        let mplex = mplex?;
        match mplex.cfg.scan_type {
            ScanType::DvbT => Some(format!(
                "dvb://frequency={}:bandwidth={}:modulation={}",
                mplex.cfg.frequency,
                mplex.cfg.bandwidth(),
                scan_value_modulation(mplex.cfg.modulation)
            )),
            ScanType::DvbS => Some(format!(
                "dvb://frequency={}:srate={}:polarization={}:fec={}",
                mplex.cfg.frequency,
                mplex.cfg.symbolrate(),
                mplex.cfg.polarization.as_char(),
                scan_value_coderate(mplex.cfg.inner_fec)
            )),
            ScanType::DvbC => Some(format!(
                "dvb://frequency={}:srate={}:modulation={}:fec={}",
                mplex.cfg.frequency,
                mplex.cfg.symbolrate(),
                scan_value_modulation(mplex.cfg.modulation),
                scan_value_coderate(mplex.cfg.inner_fec)
            )),
            ScanType::None => None,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ScanMultiplex {
    pub cfg: ScanTunerConfig,
    pub network_id: u16,
    pub ts_id: u16,
    pub network_name: Option<String>,
    pub services: Vec<ScanService>,
    pub snr: i32,
    pub scanned: bool,
    pub nit_version: u8,
    pub sdt_version: u8,
}

impl ScanMultiplex {
    pub fn new(cfg: &ScanTunerConfig, ts_id: u16) -> Self {
        Self {
            cfg: *cfg,
            network_id: NETWORK_ID_RESERVED,
            ts_id,
            network_name: None,
            services: Vec::new(),
            snr: -1,
            scanned: false,
            nit_version: u8::MAX,
            sdt_version: u8::MAX,
        }
    }

    pub fn add_service(&mut self, mplex_idx: usize, mut service: ScanService) -> bool {
        if service.mplex_id.is_some() {
            return false;
        }
        service.mplex_id = Some(mplex_idx);
        self.services.push(service);
        true
    }

    pub fn find_service(&self, program: u16) -> Option<usize> {
        self.services.iter().position(|s| s.program == program)
    }
}

// ---------------------------------------------------------------------------
// DVB PSI / SI Descriptor and Table Models (replacing libdvbpsi)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbDescriptor {
    pub tag: u8,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbPatProgram {
    pub number: u16,
    pub pid: u16,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbPat {
    pub ts_id: u16,
    pub version: u8,
    pub current_next: bool,
    pub programs: Vec<DvbPatProgram>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbSdtService {
    pub service_id: u16,
    pub eit_schedule: bool,
    pub eit_present: bool,
    pub running_status: u8,
    pub free_ca: bool,
    pub descriptors: Vec<DvbDescriptor>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbSdt {
    pub table_id: u8,
    pub extension: u16,
    pub version: u8,
    pub current_next: bool,
    pub network_id: u16,
    pub services: Vec<DvbSdtService>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbNitTs {
    pub ts_id: u16,
    pub orig_network_id: u16,
    pub descriptors: Vec<DvbDescriptor>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbNit {
    pub table_id: u8,
    pub network_id: u16,
    pub version: u8,
    pub current_next: bool,
    pub descriptors: Vec<DvbDescriptor>,
    pub transports: Vec<DvbNitTs>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbServiceDr {
    pub service_type: u8,
    pub service_provider_name: Vec<u8>,
    pub service_name: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbTerrDelivSysDr {
    pub centre_frequency: u32,
    pub bandwidth: u8,
    pub priority: bool,
    pub time_slicing_indicator: bool,
    pub mpe_fec_indicator: bool,
    pub constellation: u8,
    pub hierarchy_information: u8,
    pub code_rate_hp_stream: u8,
    pub code_rate_lp_stream: u8,
    pub guard_interval: u8,
    pub transmission_mode: u8,
    pub other_frequency_flag: bool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbSatDelivSysDr {
    pub frequency: u32,
    pub orbital_position: u16,
    pub west_east_flag: bool,
    pub polarization: u8,
    pub roll_off: u8,
    pub modulation_system: u8,
    pub modulation_type: u8,
    pub symbol_rate: u32,
    pub fec_inner: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbCableDelivSysDr {
    pub frequency: u32,
    pub fec_outer: u8,
    pub modulation: u8,
    pub symbol_rate: u32,
    pub fec_inner: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbServiceListEntry {
    pub service_id: u16,
    pub service_type: u8,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbServiceListDr {
    pub services: Vec<DvbServiceListEntry>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbLcnEntry {
    pub service_id: u16,
    pub visible_service_flag: bool,
    pub logical_channel_number: u16,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbLcnDr {
    pub entries: Vec<DvbLcnEntry>,
}

// ---------------------------------------------------------------------------
// Helper decoding functions
// ---------------------------------------------------------------------------

pub fn decode_bcd(input: u32) -> u32 {
    let mut output: u32 = 0;
    let mut shift = 28i32;
    while shift >= 0 {
        output = output.saturating_mul(10);
        output = output.saturating_add((input >> shift) & 0x0F);
        shift -= 4;
    }
    output
}

pub const fn scan_service_type_supported(service_type: ScanServiceType) -> bool {
    service_type.is_supported()
}

pub const fn convert_del_dr_inner_fec(v: u8) -> ScanCoderate {
    match v {
        0x1 => ScanCoderate::Rate1_2,
        0x2 => ScanCoderate::Rate2_3,
        0x3 => ScanCoderate::Rate3_4,
        0x4 => ScanCoderate::Rate5_6,
        0x5 => ScanCoderate::Rate7_8,
        0x6 => ScanCoderate::Rate8_9,
        0x7 => ScanCoderate::Rate3_5,
        0x8 => ScanCoderate::Rate4_5,
        0x9 => ScanCoderate::Rate9_10,
        0xF => ScanCoderate::None,
        _ => ScanCoderate::Auto,
    }
}

pub const fn convert_del_dr_code_rate(v: u8) -> ScanCoderate {
    if v > 0x04 {
        ScanCoderate::Auto
    } else {
        convert_del_dr_inner_fec(v + 1)
    }
}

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

/// Decodes DVB-SI text bytes (EN 300 468 Annex A) into UTF-8.
/// Handles UTF-8 marker (`0x15`), Latin/ISO-8859-1 fallback, and strips
/// DVB control codes (`0x80..=0x9F`).
pub fn decode_dvb_text(raw: &[u8]) -> String {
    if raw.is_empty() {
        return String::new();
    }

    let (is_utf8, slice) = if raw[0] == 0x15 {
        (true, &raw[1..])
    } else if raw[0] == 0x10 && raw.len() >= 3 {
        (false, &raw[3..])
    } else if raw[0] < 0x20 {
        (false, &raw[1..])
    } else {
        (false, raw)
    };

    if is_utf8 {
        return String::from_utf8_lossy(slice).into_owned();
    }

    if let Ok(s) = std::str::from_utf8(slice) {
        if !s.chars().any(|c| ('\u{0080}'..='\u{009F}').contains(&c)) {
            return s.to_string();
        }
    }

    let mut out = String::with_capacity(slice.len());
    for &b in slice {
        if (0x80..=0x9F).contains(&b) {
            if b == 0x8A {
                out.push('\n');
            }
            continue;
        }
        out.push(b as char);
    }
    out
}

fn get_dw_be(b: &[u8]) -> Option<u32> {
    if b.len() < 4 {
        None
    } else {
        Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
}

fn get_w_be(b: &[u8]) -> Option<u16> {
    if b.len() < 2 {
        None
    } else {
        Some(u16::from_be_bytes([b[0], b[1]]))
    }
}

pub fn decode_service_dr(dr: &DvbDescriptor) -> Option<DvbServiceDr> {
    if dr.tag != DR_TAG_SERVICE || dr.data.len() < 3 {
        return None;
    }
    let service_type = dr.data[0];
    let prov_len = dr.data[1] as usize;
    let prov_end = 2 + prov_len;
    if dr.data.len() < prov_end + 1 {
        return None;
    }
    let service_provider_name = dr.data[2..prov_end].to_vec();
    let name_len = dr.data[prov_end] as usize;
    let name_start = prov_end + 1;
    let name_end = name_start + name_len;
    if dr.data.len() < name_end {
        return None;
    }
    let service_name = dr.data[name_start..name_end].to_vec();
    Some(DvbServiceDr {
        service_type,
        service_provider_name,
        service_name,
    })
}

pub fn decode_terr_deliv_sys_dr(dr: &DvbDescriptor) -> Option<DvbTerrDelivSysDr> {
    if dr.tag != DR_TAG_TERR_DELIVERY_SYSTEM || dr.data.len() < 11 {
        return None;
    }
    let centre_frequency = get_dw_be(&dr.data[0..4])?;
    let b4 = dr.data[4];
    let b5 = dr.data[5];
    let b6 = dr.data[6];
    Some(DvbTerrDelivSysDr {
        centre_frequency,
        bandwidth: (b4 >> 5) & 0x07,
        priority: ((b4 >> 4) & 0x01) != 0,
        time_slicing_indicator: ((b4 >> 3) & 0x01) != 0,
        mpe_fec_indicator: ((b4 >> 2) & 0x01) != 0,
        constellation: (b5 >> 6) & 0x03,
        hierarchy_information: (b5 >> 3) & 0x07,
        code_rate_hp_stream: b5 & 0x07,
        code_rate_lp_stream: (b6 >> 5) & 0x07,
        guard_interval: (b6 >> 3) & 0x03,
        transmission_mode: (b6 >> 1) & 0x03,
        other_frequency_flag: (b6 & 0x01) != 0,
    })
}

pub fn decode_sat_deliv_sys_dr(dr: &DvbDescriptor) -> Option<DvbSatDelivSysDr> {
    if dr.tag != DR_TAG_SAT_DELIVERY_SYSTEM || dr.data.len() < 11 {
        return None;
    }
    let frequency = get_dw_be(&dr.data[0..4])?;
    let orbital_position = get_w_be(&dr.data[4..6])?;
    let b6 = dr.data[6];
    let sr_raw = get_dw_be(&dr.data[7..11])?;
    Some(DvbSatDelivSysDr {
        frequency,
        orbital_position,
        west_east_flag: ((b6 >> 7) & 0x01) != 0,
        polarization: (b6 >> 5) & 0x03,
        roll_off: (b6 >> 3) & 0x03,
        modulation_system: (b6 >> 2) & 0x01,
        modulation_type: b6 & 0x03,
        symbol_rate: sr_raw >> 4,
        fec_inner: (sr_raw & 0x0F) as u8,
    })
}

pub fn decode_cable_deliv_sys_dr(dr: &DvbDescriptor) -> Option<DvbCableDelivSysDr> {
    if dr.tag != DR_TAG_CABLE_DELIVERY_SYSTEM || dr.data.len() < 11 {
        return None;
    }
    let frequency = get_dw_be(&dr.data[0..4])?;
    let fec_outer = dr.data[5] & 0x0F;
    let modulation = dr.data[6];
    let sr_raw = get_dw_be(&dr.data[7..11])?;
    Some(DvbCableDelivSysDr {
        frequency,
        fec_outer,
        modulation,
        symbol_rate: sr_raw >> 4,
        fec_inner: (sr_raw & 0x0F) as u8,
    })
}

pub fn decode_service_list_dr(dr: &DvbDescriptor) -> Option<DvbServiceListDr> {
    if dr.tag != DR_TAG_SERVICE_LIST || dr.data.len() % 3 != 0 {
        return None;
    }
    let mut services = Vec::with_capacity(dr.data.len() / 3);
    for chunk in dr.data.chunks_exact(3) {
        let service_id = u16::from_be_bytes([chunk[0], chunk[1]]);
        let service_type = chunk[2];
        services.push(DvbServiceListEntry {
            service_id,
            service_type,
        });
    }
    Some(DvbServiceListDr { services })
}

pub fn decode_lcn_dr(dr: &DvbDescriptor) -> Option<DvbLcnDr> {
    if dr.tag != DR_TAG_EICTA_LCN || dr.data.len() % 4 != 0 {
        return None;
    }
    let mut entries = Vec::with_capacity(dr.data.len() / 4);
    for chunk in dr.data.chunks_exact(4) {
        let service_id = u16::from_be_bytes([chunk[0], chunk[1]]);
        let visible_service_flag = (chunk[2] & 0x80) != 0;
        let logical_channel_number = (((chunk[2] & 0x03) as u16) << 8) | (chunk[3] as u16);
        entries.push(DvbLcnEntry {
            service_id,
            visible_service_flag,
            logical_channel_number,
        });
    }
    Some(DvbLcnDr { entries })
}

fn parse_descriptors(mut data: &[u8]) -> Vec<DvbDescriptor> {
    let mut out = Vec::new();
    while data.len() >= 2 {
        let tag = data[0];
        let len = data[1] as usize;
        data = &data[2..];
        if data.len() < len {
            break;
        }
        out.push(DvbDescriptor {
            tag,
            data: data[..len].to_vec(),
        });
        data = &data[len..];
    }
    out
}

pub fn parse_pat_section(section: &[u8]) -> Option<DvbPat> {
    if section.len() < 12 || section[0] != 0x00 {
        return None;
    }
    let sec_len = (((section[1] & 0x0F) as usize) << 8) | (section[2] as usize);
    let total_len = 3 + sec_len;
    if section.len() < total_len || sec_len < 9 {
        return None;
    }
    let ts_id = u16::from_be_bytes([section[3], section[4]]);
    let version = (section[5] >> 1) & 0x1F;
    let current_next = (section[5] & 0x01) != 0;
    let body_end = total_len - 4; // exclude CRC32
    let mut programs = Vec::new();
    let mut pos = 8usize;
    while pos + 4 <= body_end {
        let number = u16::from_be_bytes([section[pos], section[pos + 1]]);
        let pid = (((section[pos + 2] & 0x1F) as u16) << 8) | (section[pos + 3] as u16);
        programs.push(DvbPatProgram { number, pid });
        pos += 4;
    }
    Some(DvbPat {
        ts_id,
        version,
        current_next,
        programs,
    })
}

pub fn parse_sdt_section(section: &[u8]) -> Option<DvbSdt> {
    if section.len() < 15 {
        return None;
    }
    let table_id = section[0];
    if table_id != SDT_CURRENT_TS_TABLE_ID && table_id != SDT_OTHER_TS_TABLE_ID {
        return None;
    }
    let sec_len = (((section[1] & 0x0F) as usize) << 8) | (section[2] as usize);
    let total_len = 3 + sec_len;
    if section.len() < total_len || sec_len < 12 {
        return None;
    }
    let extension = u16::from_be_bytes([section[3], section[4]]);
    let version = (section[5] >> 1) & 0x1F;
    let current_next = (section[5] & 0x01) != 0;
    let network_id = u16::from_be_bytes([section[8], section[9]]);
    let body_end = total_len - 4;
    let mut services = Vec::new();
    let mut pos = 11usize;
    while pos + 5 <= body_end {
        let service_id = u16::from_be_bytes([section[pos], section[pos + 1]]);
        let eit_schedule = (section[pos + 2] & 0x02) != 0;
        let eit_present = (section[pos + 2] & 0x01) != 0;
        let running_status = (section[pos + 3] >> 5) & 0x07;
        let free_ca = (section[pos + 3] & 0x10) != 0;
        let desc_len = (((section[pos + 3] & 0x0F) as usize) << 8) | (section[pos + 4] as usize);
        pos += 5;
        if pos + desc_len > body_end {
            break;
        }
        let descriptors = parse_descriptors(&section[pos..pos + desc_len]);
        services.push(DvbSdtService {
            service_id,
            eit_schedule,
            eit_present,
            running_status,
            free_ca,
            descriptors,
        });
        pos += desc_len;
    }
    Some(DvbSdt {
        table_id,
        extension,
        version,
        current_next,
        network_id,
        services,
    })
}

pub fn parse_nit_section(section: &[u8]) -> Option<DvbNit> {
    if section.len() < 16 {
        return None;
    }
    let table_id = section[0];
    if table_id != NIT_CURRENT_NETWORK_TABLE_ID && table_id != NIT_OTHER_NETWORK_TABLE_ID {
        return None;
    }
    let sec_len = (((section[1] & 0x0F) as usize) << 8) | (section[2] as usize);
    let total_len = 3 + sec_len;
    if section.len() < total_len || sec_len < 13 {
        return None;
    }
    let network_id = u16::from_be_bytes([section[3], section[4]]);
    let version = (section[5] >> 1) & 0x1F;
    let current_next = (section[5] & 0x01) != 0;
    let net_desc_len = (((section[8] & 0x0F) as usize) << 8) | (section[9] as usize);
    let body_end = total_len - 4;
    let mut pos = 10usize;
    if pos + net_desc_len > body_end {
        return None;
    }
    let descriptors = parse_descriptors(&section[pos..pos + net_desc_len]);
    pos += net_desc_len;
    if pos + 2 > body_end {
        return None;
    }
    let ts_loop_len = (((section[pos] & 0x0F) as usize) << 8) | (section[pos + 1] as usize);
    pos += 2;
    let ts_loop_end = (pos + ts_loop_len).min(body_end);
    let mut transports = Vec::new();
    while pos + 6 <= ts_loop_end {
        let ts_id = u16::from_be_bytes([section[pos], section[pos + 1]]);
        let orig_network_id = u16::from_be_bytes([section[pos + 2], section[pos + 3]]);
        let ts_desc_len = (((section[pos + 4] & 0x0F) as usize) << 8) | (section[pos + 5] as usize);
        pos += 6;
        if pos + ts_desc_len > ts_loop_end {
            break;
        }
        let ts_descs = parse_descriptors(&section[pos..pos + ts_desc_len]);
        transports.push(DvbNitTs {
            ts_id,
            orig_network_id,
            descriptors: ts_descs,
        });
        pos += ts_desc_len;
    }
    Some(DvbNit {
        table_id,
        network_id,
        version,
        current_next,
        descriptors,
        transports,
    })
}

#[derive(Debug, Clone, Default)]
struct PsiSectionAssembler {
    buf: Vec<u8>,
    expected_len: Option<usize>,
}

impl PsiSectionAssembler {
    fn push_ts_packet(&mut self, packet: &[u8]) -> Vec<Vec<u8>> {
        let mut completed = Vec::new();
        if packet.len() < TS_PACKET_SIZE || packet[0] != 0x47 {
            return completed;
        }
        let pusi = (packet[1] & 0x40) != 0;
        let afc = (packet[3] >> 4) & 0x03;
        let mut payload_offset = match afc {
            0x01 => 4,
            0x03 => {
                let af_len = packet[4] as usize;
                let off = 5 + af_len;
                if off >= TS_PACKET_SIZE {
                    return completed;
                }
                off
            }
            _ => return completed,
        };

        if pusi {
            if payload_offset >= TS_PACKET_SIZE {
                return completed;
            }
            let pointer = packet[payload_offset] as usize;
            payload_offset += 1;
            if pointer > 0 && payload_offset + pointer <= TS_PACKET_SIZE && self.expected_len.is_some()
            {
                self.buf.extend_from_slice(&packet[payload_offset..payload_offset + pointer]);
                self.drain_sections(&mut completed);
            }
            payload_offset += pointer;
            self.buf.clear();
            self.expected_len = None;
        }

        if payload_offset < TS_PACKET_SIZE {
            self.buf.extend_from_slice(&packet[payload_offset..TS_PACKET_SIZE]);
            self.drain_sections(&mut completed);
        }

        completed
    }

    fn drain_sections(&mut self, out: &mut Vec<Vec<u8>>) {
        loop {
            if self.buf.is_empty() || self.buf[0] == 0xFF {
                self.buf.clear();
                self.expected_len = None;
                break;
            }
            if self.buf.len() < 3 {
                break;
            }
            let sec_len = (((self.buf[1] & 0x0F) as usize) << 8) | (self.buf[2] as usize);
            let total = 3 + sec_len;
            self.expected_len = Some(total);
            if self.buf.len() < total {
                break;
            }
            let sec: Vec<u8> = self.buf.drain(..total).collect();
            out.push(sec);
            self.expected_len = None;
        }
    }
}

// ---------------------------------------------------------------------------
// Frontend / Demux / Progress Callback Abstraction
// ---------------------------------------------------------------------------

pub trait ScanCallbacks {
    fn frontend_tune(&mut self, cfg: &ScanTunerConfig) -> VlcResult<()>;
    fn frontend_stats(&mut self) -> Option<i32>;
    fn demux_filter(&mut self, pid: u16, start: bool) -> VlcResult<()>;
    fn demux_read(
        &mut self,
        timeout: VlcTick,
        max_packets: usize,
        out_buf: &mut [u8],
    ) -> VlcResult<usize>;
    fn notify_service(
        &mut self,
        _service: &ScanService,
        _sticky_ref: Option<u64>,
        _updated: bool,
    ) -> Option<u64> {
        None
    }
    fn on_progress(&mut self, _position: f64, _frequency_hz: u32, _services: usize, _eta_secs: i64) {}
    fn is_cancelled(&mut self) -> bool {
        false
    }
    fn now_ticks(&self) -> VlcTick {
        default_vlc_tick_now()
    }
}

fn default_vlc_tick_now() -> VlcTick {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs() as i64;
    let micros = dur.subsec_micros() as i64;
    secs.saturating_mul(CLOCK_FREQ).saturating_add(micros)
}

// ---------------------------------------------------------------------------
// ScanSession (mirrors scan_session_t)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ScanSession {
    pub cfg: ScanTunerConfig,
    pub snr: i32,
    pub local_pat: Option<DvbPat>,
    pub local_sdt: Option<DvbSdt>,
    pub local_nit: Option<DvbNit>,
    pub other_sdts: Vec<DvbSdt>,
    pub other_nits: Vec<DvbNit>,
    pub scan_type: ScanType,
    pub use_nit: bool,
    pub nit_pid: u16,
    pat_asm: PsiSectionAssembler,
    sdt_asm: PsiSectionAssembler,
    nit_asm: PsiSectionAssembler,
}

impl ScanSession {
    pub fn new(scan: &ScanState, cfg: &ScanTunerConfig) -> Self {
        Self {
            cfg: *cfg,
            snr: -1,
            local_pat: None,
            local_sdt: None,
            local_nit: None,
            other_sdts: Vec::new(),
            other_nits: Vec::new(),
            scan_type: scan.parameter.scan_type,
            use_nit: scan.parameter.use_nit,
            nit_pid: u16::MAX,
            pat_asm: PsiSectionAssembler::default(),
            sdt_asm: PsiSectionAssembler::default(),
            nit_asm: PsiSectionAssembler::default(),
        }
    }

    fn pat_callback(&mut self, pat: DvbPat) {
        if let Some(existing) = &self.local_pat {
            if existing.current_next {
                self.local_pat = None;
            } else {
                return;
            }
        }
        for prog in &pat.programs {
            if prog.number == 0 {
                self.nit_pid = prog.pid;
            }
        }
        self.local_pat = Some(pat);
    }

    fn sdt_callback(&mut self, sdt: DvbSdt) {
        let slot: &mut Option<DvbSdt> = if sdt.table_id == SDT_OTHER_TS_TABLE_ID {
            if let Some(idx) = self
                .other_sdts
                .iter()
                .position(|s| s.extension == sdt.extension)
            {
                let existing = &self.other_sdts[idx];
                if existing.version == sdt.version || existing.current_next > sdt.current_next {
                    return;
                }
                self.other_sdts[idx] = sdt;
                return;
            } else {
                self.other_sdts.push(sdt);
                return;
            }
        } else {
            &mut self.local_sdt
        };

        if let Some(existing) = slot {
            if existing.version == sdt.version || existing.current_next > sdt.current_next {
                return;
            }
        }
        *slot = Some(sdt);
    }

    fn nit_callback(&mut self, nit: DvbNit) {
        if nit.table_id == NIT_OTHER_NETWORK_TABLE_ID {
            if let Some(idx) = self
                .other_nits
                .iter()
                .position(|n| n.network_id == nit.network_id)
            {
                let existing = &self.other_nits[idx];
                if existing.version == nit.version || existing.current_next > nit.current_next {
                    return;
                }
                self.other_nits[idx] = nit;
            } else {
                self.other_nits.push(nit);
            }
            return;
        }

        if let Some(existing) = &self.local_nit {
            if existing.version == nit.version || existing.current_next > nit.current_next {
                return;
            }
        }
        self.local_nit = Some(nit);
    }

    /// Feeds one 188-byte MPEG-TS packet into the session. Returns `true` when
    /// all required local tables (PAT, SDT, and NIT if `use_nit`) have arrived.
    pub fn push_packet(&mut self, packet: &[u8]) -> bool {
        if packet.len() < TS_PACKET_SIZE || packet[0] != 0x47 {
            return false;
        }

        let pid = (((packet[1] & 0x1F) as u16) << 8) | (packet[2] as u16);
        if pid == PSI_PAT_PID {
            for sec in self.pat_asm.push_ts_packet(packet) {
                if let Some(pat) = parse_pat_section(&sec) {
                    self.pat_callback(pat);
                }
            }
        } else if pid == SI_SDT_PID {
            for sec in self.sdt_asm.push_ts_packet(packet) {
                if let Some(sdt) = parse_sdt_section(&sec) {
                    self.sdt_callback(sdt);
                }
            }
        } else if self.use_nit && pid == SI_NIT_PID {
            for sec in self.nit_asm.push_ts_packet(packet) {
                if let Some(nit) = parse_nit_section(&sec) {
                    self.nit_callback(nit);
                }
            }
        }

        self.local_pat.is_some()
            && self.local_sdt.is_some()
            && (!self.use_nit || self.local_nit.is_some())
    }

    /// Returns the table wait timeout in `VlcTick` microseconds (`i_time * 2 * 1000`).
    pub const fn get_tables_timeout(&self) -> VlcTick {
        let time_ms: i64 = if self.local_pat.is_none() {
            500
        } else if self.local_sdt.is_none() {
            2 * 1000
        } else if self.local_nit.is_none() && self.use_nit {
            if matches!(self.scan_type, ScanType::DvbT) {
                6000
            } else {
                5000
            }
        } else {
            0
        };
        time_ms * 2 * 1000
    }

    /// Applies collected tables to `scan` in the exact upstream order:
    /// local PAT -> local NIT -> local SDT -> other NITs -> other SDTs.
    pub fn destroy_and_apply<C: ScanCallbacks>(
        self,
        scan: &mut ScanState,
        cb: &mut C,
    ) {
        if let Some(pat) = &self.local_pat {
            scan.parse_pat(pat, Some(&self.cfg), self.snr, cb);
        }
        if let Some(nit) = &self.local_nit {
            scan.parse_nit(nit, Some(&self.cfg), cb);
        }
        if let Some(sdt) = &self.local_sdt {
            scan.parse_sdt(sdt, cb);
        }
        for nit in &self.other_nits {
            scan.parse_nit(nit, None, cb);
        }
        for sdt in &self.other_sdts {
            scan.parse_sdt(sdt, cb);
        }
    }
}

// ---------------------------------------------------------------------------
// ScanState (mirrors scan_t)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ScanState {
    pub parameter: ScanParameter,
    pub time_start: VlcTick,
    pub multiplex_toscan: usize,
    pub multiplexes: Vec<ScanMultiplex>,
    pub multiplexes_from_nit: bool,
    pub scanlist: Vec<ScanListEntry>,
    pub current_scanlist_idx: usize,
    pub spectrum: ScanEnumeration,
    pub cancelled: bool,
    pub has_notify_cb: bool,
    pub debug_messages: Vec<String>,
}

impl ScanState {
    pub fn new(parameter: &ScanParameter, now_ticks: VlcTick) -> VlcResult<Self> {
        if parameter.scan_type == ScanType::None {
            return Err(VlcError::InvalidArg("SCAN_NONE is invalid".into()));
        }
        let mut state = Self {
            parameter: parameter.clone(),
            time_start: now_ticks,
            multiplex_toscan: 0,
            multiplexes: Vec::new(),
            multiplexes_from_nit: false,
            scanlist: Vec::new(),
            current_scanlist_idx: 0,
            spectrum: ScanEnumeration::default(),
            cancelled: false,
            has_notify_cb: false,
            debug_messages: Vec::new(),
        };
        state.record_debug_parameters();
        Ok(state)
    }

    pub fn new_with_scanlist(
        parameter: &ScanParameter,
        scanlist: Vec<ScanListEntry>,
        now_ticks: VlcTick,
    ) -> VlcResult<Self> {
        let mut state = Self::new(parameter, now_ticks)?;
        state.scanlist = scanlist;
        Ok(state)
    }

    pub fn set_notify_cb(&mut self, enabled: bool) {
        self.has_notify_cb = enabled;
    }

    pub const fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    fn record_debug_parameters(&mut self) {
        let type_char = match self.parameter.scan_type {
            ScanType::DvbT => 'T',
            ScanType::DvbS => 'S',
            ScanType::DvbC => 'C',
            ScanType::None => return,
        };
        self.debug_messages
            .push(format!("DVB-{type_char} scanning:"));
        if self.parameter.scan_type != ScanType::DvbS {
            self.debug_messages.push(format!(
                " - frequency [{}, {}]",
                self.parameter.frequency.min, self.parameter.frequency.max
            ));
            self.debug_messages.push(format!(
                " - bandwidth [{},{}]",
                self.parameter.bandwidth.min, self.parameter.bandwidth.max
            ));
            self.debug_messages.push(format!(
                " - exhaustive mode {}",
                if self.parameter.exhaustive { "on" } else { "off" }
            ));
        }
        if self.parameter.scan_type == ScanType::DvbC {
            self.debug_messages.push(format!(
                " - scannin modulations {}",
                if self.parameter.modulation_set {
                    "off"
                } else {
                    "on"
                }
            ));
        }
        if self.parameter.scan_type == ScanType::DvbS {
            if let Some(ref f) = self.parameter.scanlist_file {
                self.debug_messages.push(format!(" - satellite [{f}]"));
            }
        }
        self.debug_messages.push(format!(
            " - use NIT {}",
            if self.parameter.use_nit { "on" } else { "off" }
        ));
        self.debug_messages.push(format!(
            " - FTA only {}",
            if self.parameter.free_only { "on" } else { "off" }
        ));
    }

    fn set_multiplex_scan_status(&mut self, mplex_idx: usize, scanned: bool) {
        if let Some(mplex) = self.multiplexes.get_mut(mplex_idx) {
            if mplex.scanned != scanned {
                mplex.scanned = scanned;
                if scanned {
                    self.multiplex_toscan = self.multiplex_toscan.saturating_sub(1);
                } else {
                    self.multiplex_toscan += 1;
                }
            }
        }
    }

    fn add_multiplex(&mut self, mplex: ScanMultiplex) -> usize {
        if !mplex.scanned {
            self.multiplex_toscan += 1;
        }
        self.multiplexes.push(mplex);
        self.multiplexes.len() - 1
    }

    pub fn find_multiplex(&self, ts_id: u16) -> Option<usize> {
        self.multiplexes.iter().position(|m| m.ts_id == ts_id)
    }

    fn find_or_create_multiplex(&mut self, ts_id: u16, cfg: &ScanTunerConfig) -> usize {
        if let Some(idx) = self.find_multiplex(ts_id) {
            idx
        } else {
            self.add_multiplex(ScanMultiplex::new(cfg, ts_id))
        }
    }

    pub fn count_services(&self) -> usize {
        self.multiplexes.iter().map(|m| m.services.len()).sum()
    }

    fn notify_service<C: ScanCallbacks>(
        &mut self,
        mplex_idx: usize,
        srv_idx: usize,
        updated: bool,
        cb: &mut C,
    ) {
        if !self.has_notify_cb {
            return;
        }
        let Some(mplex) = self.multiplexes.get_mut(mplex_idx) else {
            return;
        };
        let Some(srv) = mplex.services.get_mut(srv_idx) else {
            return;
        };
        if !scan_service_type_supported(srv.service_type) {
            return;
        }
        let sticky = srv.sticky_ref;
        srv.sticky_ref = cb.notify_service(srv, sticky, updated);
    }

    fn get_next_spectrum_tuner_config(&mut self, cfg: &mut ScanTunerConfig) -> VlcResult<f64> {
        match self.parameter.scan_type {
            ScanType::DvbT => scan_next_dvbt(&self.parameter, &mut self.spectrum, cfg),
            ScanType::DvbC => scan_next_dvbc(&self.parameter, &mut self.spectrum, cfg),
            _ => Err(VlcError::Generic("unsupported spectrum scan type".into())),
        }
    }

    pub fn get_next_tuner_config(&mut self, cfg: &mut ScanTunerConfig) -> VlcResult<f64> {
        if !self.scanlist.is_empty() && self.current_scanlist_idx < self.scanlist.len() {
            let entry = &self.scanlist[self.current_scanlist_idx];
            cfg.frequency = entry.freq;
            cfg.set_bandwidth(entry.bw / 1_000_000);
            cfg.modulation = entry.modulation;

            match entry.delivery {
                ScanDelivery::Unknown => {}
                ScanDelivery::DvbT => {
                    cfg.coderate_hp = entry.coderate_hp;
                    cfg.coderate_lp = entry.coderate_lp;
                    cfg.scan_type = ScanType::DvbT;
                }
                ScanDelivery::DvbS => {
                    cfg.scan_type = ScanType::DvbS;
                    cfg.polarization = entry.polarization;
                    cfg.set_symbolrate(entry.rate / 1000);
                    cfg.inner_fec = entry.inner_fec;
                }
                ScanDelivery::DvbC => {
                    cfg.scan_type = ScanType::DvbC;
                    cfg.set_symbolrate(entry.rate / 1000);
                    cfg.inner_fec = entry.inner_fec;
                }
                _ => {
                    cfg.scan_type = ScanType::None;
                }
            }

            self.current_scanlist_idx += 1;
            let pos = self.spectrum.index as f64 / self.scanlist.len() as f64;
            self.spectrum.index += 1;
            return Ok(pos);
        }

        if self.scanlist.is_empty()
            && (self.multiplexes.is_empty()
                || (self.parameter.use_nit && !self.multiplexes_from_nit))
        {
            if let Ok(pos) = self.get_next_spectrum_tuner_config(cfg) {
                return Ok(pos);
            }
        }

        if self.multiplex_toscan > 0 {
            if let Some(idx) = self.multiplexes.iter().position(|m| !m.scanned) {
                self.set_multiplex_scan_status(idx, true);
                *cfg = self.multiplexes[idx].cfg;
                let pos = if self.multiplex_toscan > 0 {
                    1.0 - (self.multiplexes.len() / self.multiplex_toscan) as f64
                } else {
                    1.0
                };
                return Ok(pos);
            }
        }

        Err(VlcError::NotFound("no more transponders".into()))
    }

    pub fn next<C: ScanCallbacks>(&mut self, cfg: &mut ScanTunerConfig, cb: &mut C) -> VlcResult<()> {
        if self.is_cancelled() || cb.is_cancelled() {
            self.cancelled = true;
            return Err(VlcError::Generic("scan cancelled".into()));
        }

        *cfg = ScanTunerConfig::init(&self.parameter);
        let position = self.get_next_tuner_config(cfg)?;
        let total_services = self.count_services();
        let eta_ticks: VlcTick = if position > 0.005 {
            let elapsed = cb.now_ticks().saturating_sub(self.time_start);
            ((elapsed as f64) * (1.0 / position - 1.0)) as VlcTick
        } else {
            -1
        };
        let eta_secs = if eta_ticks >= 0 {
            sec_from_vlc_tick(eta_ticks)
        } else {
            -1
        };
        cb.on_progress(position, cfg.frequency, total_services, eta_secs);
        Ok(())
    }

    pub fn run<C: ScanCallbacks>(&mut self, cb: &mut C) -> VlcResult<()> {
        let mut cfg = ScanTunerConfig::default();
        self.next(&mut cfg, cb)?;

        let mut session = ScanSession::new(self, &cfg);
        if let Err(e) = cb.frontend_tune(&cfg) {
            session.destroy_and_apply(self, cb);
            return Err(e);
        }

        cb.demux_filter(PSI_PAT_PID, true)?;
        cb.demux_filter(SI_SDT_PID, true)?;
        if self.parameter.use_nit {
            cb.demux_filter(SI_NIT_PID, true)?;
        }

        let mut packet = vec![0u8; TS_PACKET_SIZE * SCAN_READ_BUFFER_COUNT];
        let scan_start = cb.now_ticks();

        loop {
            let timeout = session.get_tables_timeout();
            let elapsed = cb.now_ticks().saturating_sub(scan_start);
            if elapsed > timeout {
                break;
            }

            let read_res = cb.demux_read(
                timeout.saturating_sub(elapsed),
                SCAN_READ_BUFFER_COUNT,
                &mut packet,
            );
            if let Some(snr) = cb.frontend_stats() {
                session.snr = snr;
            }
            let packet_count = match read_res {
                Ok(n) => n,
                Err(_) => break,
            };

            let mut complete = false;
            for i in 0..packet_count {
                let start = i * TS_PACKET_SIZE;
                let end = start + TS_PACKET_SIZE;
                if end > packet.len() {
                    break;
                }
                if session.push_packet(&packet[start..end]) {
                    complete = true;
                    break;
                }
            }
            if complete {
                break;
            }
        }

        session.destroy_and_apply(self, cb);
        Ok(())
    }

    fn parse_pat<C: ScanCallbacks>(
        &mut self,
        pat: &DvbPat,
        cfg: Option<&ScanTunerConfig>,
        snr: i32,
        cb: &mut C,
    ) {
        let Some(cfg) = cfg else {
            return;
        };
        let mplex_idx = self.find_or_create_multiplex(pat.ts_id, cfg);
        {
            let mplex = &mut self.multiplexes[mplex_idx];
            if mplex.snr > 0 && snr > mplex.snr {
                mplex.cfg = *cfg;
            }
            mplex.snr = snr;
        }

        for program in &pat.programs {
            if program.number == 0 {
                continue;
            }
            let existing = self.multiplexes[mplex_idx].find_service(program.number);
            if existing.is_none() {
                let srv = ScanService::new(program.number);
                if self.multiplexes[mplex_idx].add_service(mplex_idx, srv) {
                    let srv_idx = self.multiplexes[mplex_idx].services.len() - 1;
                    self.notify_service(mplex_idx, srv_idx, false, cb);
                }
            }
        }
    }

    fn parse_sdt<C: ScanCallbacks>(&mut self, sdt: &DvbSdt, cb: &mut C) {
        let Some(mplex_idx) = self.find_multiplex(sdt.extension) else {
            return;
        };
        self.set_multiplex_scan_status(mplex_idx, true);

        if self.multiplexes[mplex_idx].sdt_version == u8::MAX {
            self.multiplexes[mplex_idx].sdt_version = sdt.version;
        }

        for srv_entry in &sdt.services {
            let mut is_new = false;
            let srv_idx = match self.multiplexes[mplex_idx].find_service(srv_entry.service_id) {
                Some(idx) => idx,
                None => {
                    is_new = true;
                    let srv = ScanService::new(srv_entry.service_id);
                    if !self.multiplexes[mplex_idx].add_service(mplex_idx, srv) {
                        continue;
                    }
                    self.multiplexes[mplex_idx].services.len() - 1
                }
            };

            {
                let s = &mut self.multiplexes[mplex_idx].services[srv_idx];
                s.crypted = srv_entry.free_ca;
                for dr in &srv_entry.descriptors {
                    if dr.tag != DR_TAG_SERVICE {
                        continue;
                    }
                    if let Some(decoded) = decode_service_dr(dr) {
                        if s.name.is_none() {
                            s.name = Some(decode_dvb_text(&decoded.service_name));
                        }
                        s.provider = Some(decode_dvb_text(&decoded.service_provider_name));
                        s.service_type = ScanServiceType::from_raw(decoded.service_type);
                    }
                }
            }

            self.notify_service(mplex_idx, srv_idx, !is_new, cb);
        }
    }

    fn parse_nit<C: ScanCallbacks>(
        &mut self,
        nit: &DvbNit,
        cfg: Option<&ScanTunerConfig>,
        cb: &mut C,
    ) {
        for ts in &nit.transports {
            let mut private_data_id: u32 = 0;
            let mut tscfg = match cfg {
                Some(c) => *c,
                None => ScanTunerConfig::init(&self.parameter),
            };
            let mut service_list: Option<DvbServiceListDr> = None;
            let mut lcn: Option<DvbLcnDr> = None;
            let mut network_name_dr: Option<&DvbDescriptor> = None;

            for dsc in &ts.descriptors {
                if dsc.tag == DR_TAG_SERVICE_LIST {
                    service_list = decode_service_list_dr(dsc);
                } else if dsc.tag == DR_TAG_TERR_DELIVERY_SYSTEM {
                    if let Some(t) = decode_terr_deliv_sys_dr(dsc) {
                        tscfg.frequency = t.centre_frequency / 10;
                        tscfg.set_bandwidth(8u32.saturating_sub(t.bandwidth as u32));
                        tscfg.modulation = match t.constellation {
                            0x00 => ScanModulation::Qpsk,
                            0x01 => ScanModulation::Qam16,
                            0x02 => ScanModulation::Qam64,
                            _ => ScanModulation::Auto,
                        };
                        tscfg.coderate_hp = convert_del_dr_code_rate(t.code_rate_hp_stream);
                        tscfg.coderate_lp =
                            if t.hierarchy_information == 0x0 || t.hierarchy_information == 0x4 {
                                ScanCoderate::None
                            } else {
                                convert_del_dr_code_rate(t.code_rate_lp_stream)
                            };
                    }
                } else if dsc.tag == DR_TAG_SAT_DELIVERY_SYSTEM {
                    if let Some(s) = decode_sat_deliv_sys_dr(dsc) {
                        tscfg.frequency = decode_bcd(s.frequency).saturating_mul(1000);
                        tscfg.set_symbolrate(decode_bcd(s.symbol_rate).saturating_mul(100));
                        let pol_idx = if s.polarization > 0x03 {
                            0
                        } else {
                            s.polarization as usize
                        };
                        const POLARIZATIONS: [ScanPolarization; 4] = [
                            ScanPolarization::Horizontal,
                            ScanPolarization::Vertical,
                            ScanPolarization::CircLeft,
                            ScanPolarization::CircRight,
                        ];
                        tscfg.polarization = POLARIZATIONS[pol_idx];
                        tscfg.modulation = match s.modulation_type {
                            0x01 => ScanModulation::Qpsk,
                            0x02 => ScanModulation::Psk8,
                            0x03 => ScanModulation::Qam16,
                            _ => ScanModulation::Auto,
                        };
                        tscfg.delivery = if s.modulation_system == 0x01 {
                            ScanDelivery::DvbS2
                        } else {
                            ScanDelivery::DvbS
                        };
                        tscfg.inner_fec = convert_del_dr_inner_fec(s.fec_inner);
                    }
                } else if dsc.tag == DR_TAG_CABLE_DELIVERY_SYSTEM {
                    if let Some(c) = decode_cable_deliv_sys_dr(dsc) {
                        tscfg.frequency = decode_bcd(c.frequency).saturating_mul(100);
                        tscfg.set_symbolrate(decode_bcd(c.symbol_rate).saturating_mul(100));
                        tscfg.modulation = if c.modulation <= 0x05 {
                            ScanModulation::from_raw(c.modulation)
                        } else {
                            ScanModulation::Auto
                        };
                        tscfg.inner_fec = convert_del_dr_inner_fec(c.fec_inner);
                    }
                } else if dsc.tag == DR_TAG_PRIVATE_DATA_SPECIFIER && dsc.data.len() > 3 {
                    if let Some(id) = get_dw_be(&dsc.data[0..4]) {
                        private_data_id = id;
                    }
                } else if private_data_id == EICTA_PRIVATE_DATA_ID && dsc.tag == DR_TAG_EICTA_LCN {
                    lcn = decode_lcn_dr(dsc);
                } else if dsc.tag == DR_TAG_NETWORK_NAME && !dsc.data.is_empty() {
                    network_name_dr = Some(dsc);
                }
            }

            let valid = tscfg.standard_validate();
            if valid && nit.table_id == NIT_CURRENT_NETWORK_TABLE_ID {
                self.multiplexes_from_nit = true;
            }

            let mplex_idx = match self.find_multiplex(ts.ts_id) {
                Some(idx) => idx,
                None if valid => self.add_multiplex(ScanMultiplex::new(&tscfg, ts.ts_id)),
                None => continue,
            };

            if self.multiplexes[mplex_idx].network_id == NETWORK_ID_RESERVED {
                self.multiplexes[mplex_idx].network_id = nit.network_id;
                self.multiplexes[mplex_idx].nit_version = nit.version;
            }

            if let Some(ref sl) = service_list {
                for entry in &sl.services {
                    let has_freq = cfg.map(|c| c.frequency != 0).unwrap_or(false);
                    if !has_freq {
                        continue;
                    }
                    let mut is_new = false;
                    let srv_idx = match self.multiplexes[mplex_idx].find_service(entry.service_id) {
                        Some(idx) => idx,
                        None => {
                            is_new = true;
                            let mut s = ScanService::new(entry.service_id);
                            s.service_type = ScanServiceType::from_raw(entry.service_type);
                            s.original_network_id = ts.orig_network_id;
                            if !self.multiplexes[mplex_idx].add_service(mplex_idx, s) {
                                continue;
                            }
                            self.multiplexes[mplex_idx].services.len() - 1
                        }
                    };
                    if self.multiplexes[mplex_idx].services[srv_idx]
                        .original_network_name
                        .is_none()
                    {
                        if let Some(nn) = network_name_dr {
                            self.multiplexes[mplex_idx].services[srv_idx].original_network_name =
                                Some(String::from_utf8_lossy(&nn.data).into_owned());
                        }
                    }
                    self.notify_service(mplex_idx, srv_idx, !is_new, cb);
                }
            }

            if let Some(ref lc) = lcn {
                for entry in &lc.entries {
                    if let Some(srv_idx) = self.multiplexes[mplex_idx].find_service(entry.service_id)
                    {
                        self.multiplexes[mplex_idx].services[srv_idx].channel =
                            entry.logical_channel_number;
                    }
                }
            }
        }
    }

    pub fn get_m3u(&self) -> VlcResult<VlcFrame> {
        let mut playlist = String::from("#EXTM3U\n\n");
        let mut filtered: Vec<(&ScanMultiplex, &ScanService)> = Vec::new();

        for mplex in &self.multiplexes {
            for srv in &mplex.services {
                if scan_service_type_supported(srv.service_type) {
                    filtered.push((mplex, srv));
                }
            }
        }

        filtered.sort_by(|(_, a), (_, b)| scan_service_cmp(a, b));

        for (mplex, srv) in filtered {
            let Some(mrl) = srv.get_uri(Some(mplex)) else {
                continue;
            };
            let name = srv
                .name
                .as_deref()
                .filter(|n| !n.is_empty())
                .unwrap_or("Unknown");
            playlist.push_str(&format!(
                "#EXTINF:,,{}\n#EXTVLCOPT:program={}\n{}\n\n",
                name, srv.program, mrl
            ));
        }

        Ok(VlcFrame::new(playlist.into_bytes()))
    }
}

// ---------------------------------------------------------------------------
// Spectrum Enumeration Helpers (mirrors Scan_Next_DVB_*)
// ---------------------------------------------------------------------------

pub fn scan_next_dvb_spectrum_exhaustive(
    params: &ScanParameter,
    spectrum: &mut ScanEnumeration,
    cfg: &mut ScanTunerConfig,
) -> VlcResult<f64> {
    let bw_count = params
        .bandwidth
        .max
        .saturating_sub(params.bandwidth.min)
        .saturating_add(1) as usize;
    let freq_step = if params.frequency.step != 0 {
        params.frequency.step
    } else {
        166_667
    };
    let freq_count = (params.frequency.max.saturating_sub(params.frequency.min) / freq_step) as usize;

    if spectrum.index > freq_count.saturating_mul(bw_count) {
        return Err(VlcError::Generic("end of exhaustive spectrum".into()));
    }

    let bi = spectrum.index % bw_count;
    let fi = spectrum.index / bw_count;

    cfg.frequency = params.frequency.min.saturating_add((fi as u32).saturating_mul(freq_step));
    cfg.set_bandwidth(params.bandwidth.min.saturating_add(bi as u32));

    let pos = if freq_count > 0 {
        spectrum.index as f64 / freq_count as f64
    } else {
        1.0
    };
    spectrum.index += 1;
    Ok(pos)
}

pub fn scan_next_dvbc(
    params: &ScanParameter,
    spectrum: &mut ScanEnumeration,
    cfg: &mut ScanTunerConfig,
) -> VlcResult<f64> {
    let mut rotate = true;
    if !params.modulation_set {
        let shifted = spectrum.modulation.as_raw() >> 1;
        spectrum.modulation = ScanModulation::from_raw(shifted);
        if (spectrum.modulation.as_raw()) < ScanModulation::Qam64.as_raw() {
            spectrum.modulation = ScanModulation::Qam256;
        } else {
            rotate = false;
        }
    }
    cfg.modulation = spectrum.modulation;

    if params.symbolrate == 0 {
        if rotate {
            spectrum.symbolrate_index = (spectrum.symbolrate_index + 1) % DVBC_SYMBOLRATES.len();
        }
        cfg.set_symbolrate(1000 * (DVBC_SYMBOLRATES[spectrum.symbolrate_index] as u32));
        if spectrum.symbolrate_index != 0 {
            rotate = false;
        }
    } else {
        cfg.set_symbolrate(params.symbolrate);
    }

    if params.exhaustive {
        return scan_next_dvb_spectrum_exhaustive(params, spectrum, cfg);
    }

    let num_frequencies = DVBC_FREQUENCIES.len();
    if spectrum.index >= num_frequencies {
        return Err(VlcError::Generic("end of DVB-C frequencies".into()));
    }

    cfg.frequency = 10_000 * DVBC_FREQUENCIES[spectrum.index];
    let pos = ((spectrum.index * 1000)
        + (spectrum.symbolrate_index * 100)
        + (256usize.saturating_sub((spectrum.modulation.as_raw() >> 4) as usize))) as f64
        / (num_frequencies * 1000 + 900 + 16) as f64;

    if rotate {
        spectrum.index += 1;
    }

    Ok(pos)
}

pub fn scan_next_dvbt(
    params: &ScanParameter,
    spectrum: &mut ScanEnumeration,
    cfg: &mut ScanTunerConfig,
) -> VlcResult<f64> {
    if params.exhaustive {
        return scan_next_dvb_spectrum_exhaustive(params, spectrum, cfg);
    }

    let frequency_step = if params.frequency.step != 0 {
        params.frequency.step
    } else {
        166_667
    };
    let bandwidth_min = if params.bandwidth.min != 0 {
        params.bandwidth.min
    } else {
        6
    };
    let bandwidth_max = if params.bandwidth.max != 0 {
        params.bandwidth.max
    } else {
        8
    };
    let bandwidth_count = bandwidth_max
        .saturating_sub(bandwidth_min)
        .saturating_add(1) as usize;
    let offset_count: usize = 5;
    let mhz: u32 = 1_000_000;

    loop {
        let bi = spectrum.index % bandwidth_count;
        let oi = (spectrum.index / bandwidth_count) % offset_count;
        let fi = ((spectrum.index / bandwidth_count) / offset_count) as u32;

        let bandwidth = bandwidth_min + bi as u32;
        let mut matched_band: Option<usize> = None;
        for (i, band) in DVBT_BANDS.iter().enumerate() {
            if fi >= band.min && fi <= band.max {
                matched_band = Some(i);
                break;
            }
        }

        let Some(band_idx) = matched_band else {
            if fi > DVBT_BANDS[DVBT_BANDS.len() - 1].max {
                spectrum.index += 1;
                return Err(VlcError::Generic("end of DVB-T spectrum".into()));
            }
            spectrum.index += 1;
            continue;
        };

        let mhz64 = mhz as u64;
        let bw64 = bandwidth as u64;
        let frequency_min = (DVBT_BANDS[band_idx].min as u64) * mhz64 + bw64 * mhz64 / 2;
        let frequency_base = (fi as u64) * mhz64;

        if frequency_base >= frequency_min
            && (frequency_base - frequency_min) % (bw64 * mhz64) == 0
        {
            let offset_delta = (oi as i64 - (offset_count as i64 / 2)) * (frequency_step as i64);
            let frequency = ((frequency_base as i64) + offset_delta) as u32;

            cfg.frequency = frequency;
            cfg.set_bandwidth(bandwidth);

            let mut current: u32 = 0;
            let mut total: u32 = 0;
            for band in &DVBT_BANDS {
                let frag = band.max - band.min;
                if fi >= band.min {
                    current += (fi - band.min).min(frag);
                }
                total += frag;
            }

            let pos = (current as f64 + (oi as f64 / offset_count as f64)) / total as f64;
            spectrum.index += 1;
            return Ok(pos);
        }

        spectrum.index += 1;
    }
}

pub fn scan_service_cmp(a: &ScanService, b: &ScanService) -> Ordering {
    match a.channel.cmp(&b.channel) {
        Ordering::Equal => match (&a.name, &b.name) {
            (Some(na), Some(nb)) => na.cmp(nb),
            _ => Ordering::Equal,
        },
        ord => ord,
    }
}

/// Helper to build a synthetic 188-byte MPEG-TS packet carrying a PSI/SI section
/// (useful for tests and internal simulation without external dependencies).
pub fn build_psi_ts_packet(pid: u16, section: &[u8]) -> [u8; TS_PACKET_SIZE] {
    let mut pkt = [0xFFu8; TS_PACKET_SIZE];
    pkt[0] = 0x47;
    pkt[1] = 0x40 | (((pid >> 8) as u8) & 0x1F);
    pkt[2] = (pid & 0xFF) as u8;
    pkt[3] = 0x10; // payload only, cc = 0
    pkt[4] = 0x00; // pointer_field = 0
    let copy_len = section.len().min(TS_PACKET_SIZE - 5);
    pkt[5..5 + copy_len].copy_from_slice(&section[..copy_len]);
    pkt
}

/// Helper map for sticky references when callers prefer an index-free handle.
pub type StickyRefMap = HashMap<u16, u64>;

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyCallbacks {
        packets: Vec<[u8; TS_PACKET_SIZE]>,
        tuned: Vec<ScanTunerConfig>,
        tick: VlcTick,
        notifications: usize,
    }

    impl DummyCallbacks {
        fn new(packets: Vec<[u8; TS_PACKET_SIZE]>) -> Self {
            Self {
                packets,
                tuned: Vec::new(),
                tick: VLC_TICK_0,
                notifications: 0,
            }
        }
    }

    impl ScanCallbacks for DummyCallbacks {
        fn frontend_tune(&mut self, cfg: &ScanTunerConfig) -> VlcResult<()> {
            self.tuned.push(*cfg);
            Ok(())
        }

        fn frontend_stats(&mut self) -> Option<i32> {
            Some(250)
        }

        fn demux_filter(&mut self, _pid: u16, _start: bool) -> VlcResult<()> {
            Ok(())
        }

        fn demux_read(
            &mut self,
            _timeout: VlcTick,
            max_packets: usize,
            out_buf: &mut [u8],
        ) -> VlcResult<usize> {
            self.tick += vlc_tick_from_ms(10);
            let n = self.packets.len().min(max_packets);
            if n == 0 {
                return Err(VlcError::Eof);
            }
            for i in 0..n {
                let off = i * TS_PACKET_SIZE;
                out_buf[off..off + TS_PACKET_SIZE].copy_from_slice(&self.packets[i]);
            }
            self.packets.drain(..n);
            Ok(n)
        }

        fn notify_service(
            &mut self,
            _service: &ScanService,
            _sticky_ref: Option<u64>,
            _updated: bool,
        ) -> Option<u64> {
            self.notifications += 1;
            Some(self.notifications as u64)
        }

        fn now_ticks(&self) -> VlcTick {
            self.tick
        }
    }

    #[test]
    fn test_bcd_and_value_lookups() {
        assert_eq!(decode_bcd(0x1234_5678), 12_345_678);
        assert_eq!(decode_bcd(0x0474_0000), 4_740_000);
        assert_eq!(scan_value_modulation(ScanModulation::Qam64), "64QAM");
        assert_eq!(scan_value_modulation(ScanModulation::Psk8), "8PSK");
        assert_eq!(scan_value_coderate(ScanCoderate::Rate3_4), "3/4");
        assert_eq!(convert_del_dr_inner_fec(0x3), ScanCoderate::Rate3_4);
        assert_eq!(convert_del_dr_code_rate(0x2), ScanCoderate::Rate3_4);
        assert_eq!(convert_del_dr_code_rate(0x5), ScanCoderate::Auto);
        assert!(scan_service_type_supported(ScanServiceType::DigitalTelevision));
        assert!(!scan_service_type_supported(ScanServiceType::Reserved));
    }

    #[test]
    fn test_dvbt_and_dvbc_enumeration() {
        let mut params = ScanParameter::init();
        params.scan_type = ScanType::DvbT;
        let mut enum_t = ScanEnumeration::default();
        let mut cfg_t = ScanTunerConfig::init(&params);

        let pos_t = scan_next_dvbt(&params, &mut enum_t, &mut cfg_t).unwrap();
        assert!(pos_t >= 0.0 && pos_t <= 1.0);
        assert_eq!(cfg_t.bandwidth(), 6);
        assert!(cfg_t.standard_validate());

        params.scan_type = ScanType::DvbC;
        let mut enum_c = ScanEnumeration::default();
        let mut cfg_c = ScanTunerConfig::init(&params);
        let pos_c = scan_next_dvbc(&params, &mut enum_c, &mut cfg_c).unwrap();
        assert!(pos_c >= 0.0 && pos_c <= 1.0);
        assert_eq!(cfg_c.frequency, 410_000_000);
        assert_eq!(cfg_c.symbolrate(), 6_875_000);
        assert_eq!(cfg_c.modulation, ScanModulation::Qam256);
    }

    #[test]
    fn test_pat_sdt_scan_run_and_m3u() {
        // Build PAT section for ts_id=0x0001, program 101 -> PMT PID 0x0100
        let pat_section: Vec<u8> = vec![
            0x00, 0xB0, 0x0D, // table_id=0, len=13
            0x00, 0x01, // ts_id=1
            0xC1, 0x00, 0x00, // version=0, current=1, sec=0, last_sec=0
            0x00, 0x65, 0xE1, 0x00, // program=101, pid=0x0100
            0x00, 0x00, 0x00, 0x00, // CRC placeholder
        ];

        // Build SDT section for ts_id=1, service_id=101, service descriptor:
        // service_type=1, provider="BBC" (3 bytes), service_name="BBC One" (7 bytes)
        // dr_len = 1 + 1 + 3 + 1 + 7 = 13 (0x0D); desc_len = 2 + 13 = 15 (0x0F)
        // total_len = 35 -> sec_len = 32 (0x20)
        let sdt_section: Vec<u8> = vec![
            0x42, 0xF0, 0x20, // table_id=0x42, sec_len=32
            0x00, 0x01, // ts_id=1
            0xC1, 0x00, 0x00, // version=0, current=1
            0x23, 0x3A, 0xFF, // orig_network_id=0x233A, reserved
            0x00, 0x65, 0xFC, 0x80, 0x0F, // service_id=101, free_ca=0, desc_len=15
            0x48, 0x0D, 0x01, 0x03, b'B', b'B', b'C', 0x07, b'B', b'B', b'C', b' ', b'O', b'n',
            b'e', // service descriptor
            0x00, 0x00, 0x00, 0x00, // CRC placeholder
        ];

        let packets = vec![
            build_psi_ts_packet(PSI_PAT_PID, &pat_section),
            build_psi_ts_packet(SI_SDT_PID, &sdt_section),
        ];

        let mut params = ScanParameter::init();
        params.scan_type = ScanType::DvbT;
        params.use_nit = false;

        let mut scan = ScanState::new(&params, VLC_TICK_0).unwrap();
        scan.set_notify_cb(true);
        let mut cb = DummyCallbacks::new(packets);

        scan.run(&mut cb).unwrap();

        assert_eq!(scan.multiplexes.len(), 1);
        assert_eq!(scan.count_services(), 1);
        let srv = &scan.multiplexes[0].services[0];
        assert_eq!(srv.get_program(), 101);
        assert_eq!(srv.get_name(), Some("BBC One"));
        assert_eq!(srv.get_provider(), Some("BBC"));
        assert_eq!(srv.service_type, ScanServiceType::DigitalTelevision);
        // PAT adds the service with Reserved/Unknown type (skipped by scan_NotifyService),
        // then SDT sets DigitalTelevision and triggers 1 notification.
        assert_eq!(cb.notifications, 1);

        let m3u_frame = scan.get_m3u().unwrap();
        let m3u = std::str::from_utf8(&m3u_frame.data).unwrap();
        assert!(m3u.starts_with("#EXTM3U\n\n"));
        assert!(m3u.contains("#EXTINF:,,BBC One\n#EXTVLCOPT:program=101\n"));
        assert!(m3u.contains("dvb://frequency="));
    }

    #[test]
    fn test_nit_terrestrial_and_lcn_decoding() {
        // Terrestrial delivery system descriptor (0x5A) + Service list (0x41) + PDS (0x5F) + LCN (0x83)
        // centre_frequency = 47_400_000 (0x02D34440) -> tscfg.frequency = 47_400_000 / 10 = 4_740_000
        // bandwidth = 0 (8 MHz), constellation = 2 (64QAM), hp = 1 (2/3), hierarchy = 0
        let terr_dr = DvbDescriptor {
            tag: DR_TAG_TERR_DELIVERY_SYSTEM,
            data: vec![
                0x02, 0xD3, 0x44, 0x40, // 47_400_000
                0x00, // bw=0 -> 8 MHz
                (0x02 << 6) | 0x01, // 64QAM, hierarchy=0, hp=2/3
                0x00, 0xFF, 0xFF, 0xFF, 0xFF,
            ],
        };
        let sl_dr = DvbDescriptor {
            tag: DR_TAG_SERVICE_LIST,
            data: vec![0x00, 0x65, 0x01], // service_id=101, type=1
        };
        let pds_dr = DvbDescriptor {
            tag: DR_TAG_PRIVATE_DATA_SPECIFIER,
            data: vec![0x00, 0x00, 0x00, 0x28],
        };
        let lcn_dr = DvbDescriptor {
            tag: DR_TAG_EICTA_LCN,
            data: vec![0x00, 0x65, 0x80, 0x05], // service_id=101, LCN=5
        };

        let nit = DvbNit {
            table_id: NIT_CURRENT_NETWORK_TABLE_ID,
            network_id: 0x3001,
            version: 1,
            current_next: true,
            descriptors: Vec::new(),
            transports: vec![DvbNitTs {
                ts_id: 0x0001,
                orig_network_id: 0x233A,
                descriptors: vec![terr_dr, sl_dr, pds_dr, lcn_dr],
            }],
        };

        let mut params = ScanParameter::init();
        params.scan_type = ScanType::DvbT;
        params.use_nit = true;
        let mut scan = ScanState::new(&params, VLC_TICK_0).unwrap();
        let mut cb = DummyCallbacks::new(Vec::new());
        let mut cfg = ScanTunerConfig::init(&params);
        cfg.frequency = 474_000_000;
        cfg.set_bandwidth(8);

        scan.parse_nit(&nit, Some(&cfg), &mut cb);

        assert!(scan.multiplexes_from_nit);
        assert_eq!(scan.multiplexes.len(), 1);
        let mplex = &scan.multiplexes[0];
        assert_eq!(mplex.cfg.frequency, 4_740_000);
        assert_eq!(mplex.cfg.bandwidth(), 8);
        assert_eq!(mplex.cfg.modulation, ScanModulation::Qam64);
        assert_eq!(mplex.cfg.coderate_hp, ScanCoderate::Rate2_3);
        assert_eq!(mplex.cfg.coderate_lp, ScanCoderate::None);
        assert_eq!(mplex.services.len(), 1);
        assert_eq!(mplex.services[0].channel, 5);
    }
}
