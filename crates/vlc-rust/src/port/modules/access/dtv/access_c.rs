//! Pure-Rust port of `videolan/vlc` `modules/access/dtv/access.c`
//! (Digital television and radio access module).
//!
//! Upstream provenance:
//! - File: `modules/access/dtv/access.c` (with shared definitions from `modules/access/dtv/dtv.h`)
//! - Copyright © 2011 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Buffer size per `Read` call: 20 MPEG-TS packets (`20 * 188` bytes).
pub const DTV_READ_BUFSIZE: usize = 20 * 188;

/// Maximum valid MPEG-TS PID (13-bit identifier).
pub const DTV_MAX_PID: u16 = 0x1FFF;

/// Minimum frequency in Hz before assuming kHz input and multiplying by 1000.
pub const DTV_MIN_FREQ_HZ: u64 = 30_000_000;

/// Automatic FEC code rate sentinel (`VLC_FEC_AUTO`).
pub const VLC_FEC_AUTO: u32 = 0xFFFF_FFFF;

/// Automatic guard interval sentinel (`VLC_GUARD_AUTO`).
pub const VLC_GUARD_AUTO: u32 = 0xFFFF_FFFF;

/// Encode a fractional FEC code rate `a/b` (`VLC_FEC(a, b)`).
pub const fn vlc_fec(a: u16, b: u16) -> u32 {
    ((a as u32) << 16) | (b as u32)
}

/// Encode a fractional guard interval `a/b` (`VLC_GUARD(a, b)`).
pub const fn vlc_guard(a: u16, b: u16) -> u32 {
    ((a as u32) << 16) | (b as u32)
}

// ---------------------------------------------------------------------------
// Module option descriptions & choice tables
// ---------------------------------------------------------------------------

pub const ADAPTER_TEXT: &str = "DVB adapter";
pub const ADAPTER_LONGTEXT: &str = "If there is more than one digital broadcasting adapter, \
    the adapter number must be selected. Numbering starts from zero.";

pub const DEVICE_TEXT: &str = "DVB device";
pub const DEVICE_LONGTEXT: &str = "If the adapter provides multiple independent tuner devices, \
    the device number must be selected. Numbering starts from zero.";

pub const BUDGET_TEXT: &str = "Do not demultiplex";
pub const BUDGET_LONGTEXT: &str = "Only useful programs are normally demultiplexed from the transponder. \
    This option will disable demultiplexing and receive all programs.";

pub const NAME_TEXT: &str = "Network name";
pub const NAME_LONGTEXT: &str = "Unique network name in the System Tuning Spaces";

pub const CREATE_TEXT: &str = "Network name to create";
pub const CREATE_LONGTEXT: &str = "Create unique name in the System Tuning Spaces";

pub const FREQ_TEXT: &str = "Frequency (Hz)";
pub const FREQ_LONGTEXT: &str = "TV channels are grouped by transponder (a.k.a. multiplex) \
    on a given frequency. This is required to tune the receiver.";

pub const MODULATION_TEXT: &str = "Modulation / Constellation";
pub const MODULATION_A_TEXT: &str = "Layer A modulation";
pub const MODULATION_B_TEXT: &str = "Layer B modulation";
pub const MODULATION_C_TEXT: &str = "Layer C modulation";
pub const MODULATION_LONGTEXT: &str = "The digital signal can be modulated according with different \
    constellations (depending on the delivery system). \
    If the demodulator cannot detect the constellation automatically, \
    it needs to be configured manually.";

pub const MODULATION_VLC: &[&str] = &[
    "", "QAM", "16QAM", "32QAM", "64QAM", "128QAM", "256QAM", "8VSB", "16VSB", "QPSK", "DQPSK",
    "8PSK", "16APSK", "32APSK",
];

pub const MODULATION_USER: &[&str] = &[
    "Undefined",
    "Auto QAM",
    "16-QAM",
    "32-QAM",
    "64-QAM",
    "128-QAM",
    "256-QAM",
    "8-VSB",
    "16-VSB",
    "QPSK",
    "DQPSK",
    "8-PSK",
    "16-APSK",
    "32-APSK",
];

pub const SRATE_TEXT: &str = "Symbol rate (bauds)";
pub const SRATE_LONGTEXT: &str = "The symbol rate must be specified manually for some systems, \
    notably DVB-C, DVB-S and DVB-S2.";

pub const INVERSION_TEXT: &str = "Spectrum inversion";
pub const INVERSION_LONGTEXT: &str = "If the demodulator cannot detect spectral inversion correctly, \
    it needs to be configured manually.";

pub const AUTO_OFF_ON_VLC: &[i32] = &[-1, 0, 1];
pub const AUTO_OFF_ON_USER: &[&str] = &["Automatic", "Off", "On"];

pub const CODE_RATE_TEXT: &str = "FEC code rate";
pub const CODE_RATE_HP_TEXT: &str = "High-priority code rate";
pub const CODE_RATE_LP_TEXT: &str = "Low-priority code rate";
pub const CODE_RATE_A_TEXT: &str = "Layer A code rate";
pub const CODE_RATE_B_TEXT: &str = "Layer B code rate";
pub const CODE_RATE_C_TEXT: &str = "Layer C code rate";
pub const CODE_RATE_LONGTEXT: &str = "The code rate for Forward Error Correction can be specified.";

pub const CODE_RATE_VLC: &[&str] = &[
    "", "0", "1/2", "3/5", "2/3", "3/4", "4/5", "5/6", "6/7", "7/8", "8/9", "9/10",
];
pub const CODE_RATE_USER: &[&str] = &[
    "Automatic",
    "None",
    "1/2",
    "3/5",
    "2/3",
    "3/4",
    "4/5",
    "5/6",
    "6/7",
    "7/8",
    "8/9",
    "9/10",
];

pub const TRANSMISSION_TEXT: &str = "Transmission mode";
pub const TRANSMISSION_VLC: &[i32] = &[-1, 1, 2, 4, 8, 16, 32];
pub const TRANSMISSION_USER: &[&str] = &["Automatic", "1k", "2k", "4k", "8k", "16k", "32k"];

pub const BANDWIDTH_TEXT: &str = "Bandwidth (MHz)";
pub const BANDWIDTH_VLC: &[i32] = &[0, 10, 8, 7, 6, 5, 2];
pub const BANDWIDTH_USER: &[&str] = &[
    "Automatic",
    "10 MHz",
    "8 MHz",
    "7 MHz",
    "6 MHz",
    "5 MHz",
    "1.712 MHz",
];

pub const GUARD_TEXT: &str = "Guard interval";
pub const GUARD_VLC: &[&str] = &[
    "", "1/128", "1/32", "1/16", "19/256", "1/8", "19/128", "1/4",
];
pub const GUARD_USER: &[&str] = &[
    "Automatic",
    "1/128",
    "1/32",
    "1/16",
    "19/256",
    "1/8",
    "19/128",
    "1/4",
];

pub const HIERARCHY_TEXT: &str = "Hierarchy mode";
pub const HIERARCHY_VLC: &[i32] = &[-1, 0, 1, 2, 4];
pub const HIERARCHY_USER: &[&str] = &["Automatic", "None", "1", "2", "4"];

pub const PLP_ID_TEXT: &str = "DVB-T2 Physical Layer Pipe";
pub const SEGMENT_COUNT_A_TEXT: &str = "Layer A segments count";
pub const SEGMENT_COUNT_B_TEXT: &str = "Layer B segments count";
pub const SEGMENT_COUNT_C_TEXT: &str = "Layer C segments count";
pub const TIME_INTERLEAVING_A_TEXT: &str = "Layer A time interleaving";
pub const TIME_INTERLEAVING_B_TEXT: &str = "Layer B time interleaving";
pub const TIME_INTERLEAVING_C_TEXT: &str = "Layer C time interleaving";
pub const STREAM_ID_TEXT: &str = "Stream identifier";
pub const PILOT_TEXT: &str = "Pilot";

pub const ROLLOFF_TEXT: &str = "Roll-off factor";
pub const ROLLOFF_VLC: &[i32] = &[-1, 35, 20, 25];
pub const ROLLOFF_USER: &[&str] = &[
    "Automatic",
    "0.35 (same as DVB-S)",
    "0.20",
    "0.25",
];

pub const TS_ID_TEXT: &str = "Transport stream ID";

pub const POLARIZATION_TEXT: &str = "Polarization (Voltage)";
pub const POLARIZATION_LONGTEXT: &str = "To select the polarization of the transponder, a different voltage \
    is normally applied to the low noise block-downconverter (LNB).";
pub const POLARIZATION_VLC: &[&str] = &["", "V", "H", "R", "L"];
pub const POLARIZATION_USER: &[&str] = &[
    "Unspecified (0V)",
    "Vertical (13V)",
    "Horizontal (18V)",
    "Circular Right Hand (13V)",
    "Circular Left Hand (18V)",
];

pub const HIGH_VOLTAGE_TEXT: &str = "High LNB voltage";
pub const HIGH_VOLTAGE_LONGTEXT: &str = "If the cables between the satellite low noise block-downconverter and \
    the receiver are long, higher voltage may be required.\nNot all receivers support this.";

pub const LNB_LOW_TEXT: &str = "Local oscillator low frequency (kHz)";
pub const LNB_HIGH_TEXT: &str = "Local oscillator high frequency (kHz)";
pub const LNB_LONGTEXT: &str = "The downconverter (LNB) will subtract the local oscillator frequency \
    from the satellite transmission frequency. \
    The intermediate frequency (IF) on the RF cable is the result.";
pub const LNB_SWITCH_TEXT: &str = "Universal LNB switch frequency (kHz)";
pub const LNB_SWITCH_LONGTEXT: &str = "If the satellite transmission frequency exceeds the switch frequency, \
    the oscillator high frequency will be used as reference. \
    Furthermore the automatic continuous 22kHz tone will be sent.";
pub const TONE_TEXT: &str = "Continuous 22kHz tone";
pub const TONE_LONGTEXT: &str = "A continuous tone at 22kHz can be sent on the cable. \
    This normally selects the higher frequency band from a universal LNB.";

pub const SATNO_TEXT: &str = "DiSEqC LNB number";
pub const SATNO_LONGTEXT: &str = "If the satellite receiver is connected to multiple \
    low noise block-downconverters (LNB) through a DiSEqC 1.0 switch, \
    the correct LNB can be selected (1 to 4). \
    If there is no switch, this parameter should be 0.";
pub const SATNO_VLC: &[i32] = &[0, 1, 2, 3, 4];
pub const SATNO_USER: &[&str] = &["Unspecified", "A/1", "B/2", "C/3", "D/4"];

pub const UNCOMMITTED_TEXT: &str = "Uncommitted DiSEqC LNB number";
pub const UNCOMMITTED_LONGTEXT: &str = "If the satellite receiver is connected to multiple \
    low noise block-downconverters (LNB) through a cascade formed from \
    DiSEqC 1.1 uncommitted switch and DiSEqC 1.0 committed switch, \
    the correct uncommitted LNB can be selected (1 to 4). \
    If there is no uncommitted switch, this parameter should be 0.";

pub const NETID_TEXT: &str = "Network identifier";
pub const AZIMUTH_TEXT: &str = "Satellite azimuth";
pub const AZIMUTH_LONGTEXT: &str = "Satellite azimuth in tenths of degree";
pub const ELEVATION_TEXT: &str = "Satellite elevation";
pub const ELEVATION_LONGTEXT: &str = "Satellite elevation in tenths of degree";
pub const LONGITUDE_TEXT: &str = "Satellite longitude";
pub const LONGITUDE_LONGTEXT: &str = "Satellite longitude in tenths of degree. West is negative.";
pub const RANGE_TEXT: &str = "Satellite range code";
pub const RANGE_LONGTEXT: &str = "Satellite range code as defined by manufacturer \
    e.g. DISEqC switch code";

pub const MAJOR_CHANNEL_TEXT: &str = "Major channel";
pub const MINOR_CHANNEL_TEXT: &str = "ATSC minor channel";
pub const PHYSICAL_CHANNEL_TEXT: &str = "Physical channel";

/// Module access shortcuts registered by `modules/access/dtv/access.c`.
pub const MODULE_SHORTCUTS: &[&str] = &[
    "dtv",
    "tv",
    "dvb",
    "cable",
    "dvb-c",
    "cqam",
    "isdb-c",
    "satellite",
    "dvb-s",
    "dvb-s2",
    "isdb-s",
    "terrestrial",
    "dvb-t",
    "dvb-t2",
    "isdb-t",
    "atsc",
    "dvbt",
];

// ---------------------------------------------------------------------------
// Delivery systems (`dtv_delivery_t` & `DTV_DELGROUP_*` from `dtv.h`)
// ---------------------------------------------------------------------------

/// Digital television delivery system bitflag (`dtv_delivery_t`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct DtvDelivery(pub u32);

impl DtvDelivery {
    pub const NONE: Self = Self(0x0000_0000);
    pub const ATSC: Self = Self(0x0000_0001);
    pub const CQAM: Self = Self(0x0000_0002);

    pub const DVB_C: Self = Self(0x0000_0010);
    pub const DVB_C2: Self = Self(0x0000_0020);
    pub const DVB_S: Self = Self(0x0000_0040);
    pub const DVB_S2: Self = Self(0x0000_0080);
    pub const DVB_T: Self = Self(0x0000_0100);
    pub const DVB_T2: Self = Self(0x0000_0200);

    pub const ISDB_C: Self = Self(0x0000_1000);
    pub const ISDB_S: Self = Self(0x0000_2000);
    pub const ISDB_T: Self = Self(0x0000_4000);

    /// Second-generation systems masked out during legacy auto-guessing.
    pub const GROUP_G2: u32 = Self::DVB_C2.0 | Self::DVB_T2.0 | Self::DVB_S2.0;
    /// Satellite delivery systems.
    pub const GROUP_SAT: u32 = Self::DVB_S.0 | Self::DVB_S2.0 | Self::ISDB_S.0;
    /// Cable delivery systems.
    pub const GROUP_CABLE: u32 =
        Self::DVB_C.0 | Self::DVB_C2.0 | Self::CQAM.0 | Self::ISDB_C.0;
    /// Terrestrial delivery systems.
    pub const GROUP_TERRES: u32 =
        Self::DVB_T.0 | Self::DVB_T2.0 | Self::ATSC.0 | Self::ISDB_T.0;

    pub const fn bits(self) -> u32 {
        self.0
    }
}

impl fmt::Debug for DtvDelivery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match *self {
            Self::NONE => "NONE",
            Self::ATSC => "ATSC",
            Self::CQAM => "CQAM",
            Self::DVB_C => "DVB_C",
            Self::DVB_C2 => "DVB_C2",
            Self::DVB_S => "DVB_S",
            Self::DVB_S2 => "DVB_S2",
            Self::DVB_T => "DVB_T",
            Self::DVB_T2 => "DVB_T2",
            Self::ISDB_C => "ISDB_C",
            Self::ISDB_S => "ISDB_S",
            Self::ISDB_T => "ISDB_T",
            _ => return write!(f, "DtvDelivery(0x{:08x})", self.0),
        };
        write!(f, "DtvDelivery::{name}")
    }
}

// ---------------------------------------------------------------------------
// Hardware abstraction (`dvb_device_t`, `isdbt_layer_t`, `en50221_capmt_info_t`)
// ---------------------------------------------------------------------------

/// ISDB-T hierarchical layer parameters (`isdbt_layer_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IsdbtLayer {
    pub modulation: &'static str,
    pub code_rate: u32,
    pub segment_count: u8,
    pub time_interleaving: u8,
}

/// Conditional-access PMT descriptor passed to `STREAM_SET_PRIVATE_ID_CA`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct En50221CapmtInfo {
    pub program_number: u16,
    pub raw_pmt: Vec<u8>,
}

/// Tuner backend interface corresponding to `dvb_device_t` in `dtv.h`.
pub trait DvbDevice {
    fn add_pid(&mut self, pid: u16) -> VlcResult<()>;
    fn remove_pid(&mut self, pid: u16);
    fn get_pid_state(&self, pid: u16) -> bool;

    fn read(&mut self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<usize>;
    fn enum_systems(&mut self) -> u32;
    fn get_signal_strength(&mut self) -> f64;
    fn get_snr(&mut self) -> f64;
    fn set_ca_pmt(&mut self, pmt: &En50221CapmtInfo) -> bool;

    fn set_inversion(&mut self, inversion: i32) -> VlcResult<()>;
    fn tune(&mut self) -> VlcResult<()>;

    fn set_dvbc(
        &mut self,
        freq: u32,
        modulation: &str,
        srate: u32,
        fec: u32,
    ) -> VlcResult<()>;

    fn set_dvbs(&mut self, freq: u64, srate: u32, fec: u32) -> VlcResult<()>;

    #[allow(clippy::too_many_arguments)]
    fn set_dvbs2(
        &mut self,
        freq: u64,
        modulation: &str,
        srate: u32,
        fec: u32,
        pilot: i32,
        rolloff: i32,
        sid: u8,
    ) -> VlcResult<()>;

    fn set_sec(
        &mut self,
        freq: u64,
        polarization: char,
        lowf: u32,
        highf: u32,
        switchf: u32,
    ) -> VlcResult<()>;

    #[allow(clippy::too_many_arguments)]
    fn set_dvbt(
        &mut self,
        freq: u32,
        modulation: &str,
        fec_hp: u32,
        fec_lp: u32,
        bandwidth: u32,
        transmission: i32,
        guard: u32,
        hierarchy: i32,
    ) -> VlcResult<()>;

    #[allow(clippy::too_many_arguments)]
    fn set_dvbt2(
        &mut self,
        freq: u32,
        modulation: &str,
        fec: u32,
        bandwidth: u32,
        transmission: i32,
        guard: u32,
        plp: u8,
    ) -> VlcResult<()>;

    fn set_atsc(&mut self, freq: u32, modulation: &str) -> VlcResult<()>;
    fn set_cqam(&mut self, freq: u32, modulation: &str) -> VlcResult<()>;

    fn set_isdbc(
        &mut self,
        freq: u32,
        modulation: &str,
        srate: u32,
        fec: u32,
    ) -> VlcResult<()>;

    fn set_isdbs(&mut self, freq: u64, ts_id: u16) -> VlcResult<()>;

    fn set_isdbt(
        &mut self,
        freq: u32,
        bandwidth: u32,
        transmission: i32,
        guard: u32,
        layers: &[IsdbtLayer; 3],
    ) -> VlcResult<()>;

    fn close(&mut self) {}
}

// ---------------------------------------------------------------------------
// Variable inheritance & MRL option parsing
// ---------------------------------------------------------------------------

/// Variable store providing `var_InheritInteger`, `var_InheritString`, and
/// `var_LocationParse(..., "dvb-")` semantics for DTV tuning parameters.
#[derive(Debug, Clone, Default)]
pub struct DtvVarStore {
    vars: HashMap<String, VlcValue>,
    pub warnings: Vec<String>,
}

impl DtvVarStore {
    /// Creates a store pre-populated with all default option values declared in
    /// `access.c` (plus `"live-caching"` = 300 ms).
    pub fn with_defaults() -> Self {
        let mut vars = HashMap::new();
        vars.insert("dvb-adapter".into(), VlcValue::Int(0));
        vars.insert("dvb-device".into(), VlcValue::Int(0));
        vars.insert("dvb-budget-mode".into(), VlcValue::Bool(false));
        vars.insert("dvb-network-name".into(), VlcValue::String(String::new()));
        vars.insert("dvb-create-name".into(), VlcValue::String(String::new()));
        vars.insert("dvb-frequency".into(), VlcValue::Int(0));
        vars.insert("dvb-inversion".into(), VlcValue::Int(-1));
        vars.insert("dvb-bandwidth".into(), VlcValue::Int(0));
        vars.insert("dvb-transmission".into(), VlcValue::Int(-1));
        vars.insert("dvb-guard".into(), VlcValue::String(String::new()));
        vars.insert("dvb-code-rate-hp".into(), VlcValue::String(String::new()));
        vars.insert("dvb-code-rate-lp".into(), VlcValue::String(String::new()));
        vars.insert("dvb-hierarchy".into(), VlcValue::Int(-1));
        vars.insert("dvb-plp-id".into(), VlcValue::Int(0));

        for layer in ['a', 'b', 'c'] {
            vars.insert(format!("dvb-{layer}-count"), VlcValue::Int(0));
            vars.insert(format!("dvb-{layer}-interleaving"), VlcValue::Int(0));
        }

        vars.insert("dvb-srate".into(), VlcValue::Int(0));
        vars.insert("dvb-fec".into(), VlcValue::String(String::new()));
        vars.insert("dvb-stream".into(), VlcValue::Int(0));
        vars.insert("dvb-pilot".into(), VlcValue::Int(-1));
        vars.insert("dvb-rolloff".into(), VlcValue::Int(-1));
        vars.insert("dvb-ts-id".into(), VlcValue::Int(0));
        vars.insert("dvb-polarization".into(), VlcValue::String(String::new()));
        vars.insert("dvb-high-voltage".into(), VlcValue::Bool(false));
        vars.insert("dvb-lnb-low".into(), VlcValue::Int(0));
        vars.insert("dvb-lnb-high".into(), VlcValue::Int(0));
        vars.insert("dvb-lnb-switch".into(), VlcValue::Int(11_700_000));
        vars.insert("dvb-satno".into(), VlcValue::Int(0));
        vars.insert("dvb-uncommitted".into(), VlcValue::Int(0));
        vars.insert("dvb-tone".into(), VlcValue::Int(-1));
        vars.insert("dvb-network-id".into(), VlcValue::Int(0));
        vars.insert("dvb-azimuth".into(), VlcValue::Int(0));
        vars.insert("dvb-elevation".into(), VlcValue::Int(0));
        vars.insert("dvb-longitude".into(), VlcValue::Int(0));
        vars.insert("dvb-range".into(), VlcValue::String(String::new()));
        vars.insert("dvb-major-channel".into(), VlcValue::Int(0));
        vars.insert("dvb-minor-channel".into(), VlcValue::Int(0));
        vars.insert("dvb-physical-channel".into(), VlcValue::Int(0));
        vars.insert("live-caching".into(), VlcValue::Int(300));

        Self {
            vars,
            warnings: Vec::new(),
        }
    }

    pub fn set(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    pub fn get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    pub fn inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            Some(VlcValue::String(s)) => c_atoi_i64(s),
            _ => 0,
        }
    }

    pub fn inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            Some(VlcValue::Int(v)) => Some(v.to_string()),
            Some(VlcValue::Bool(b)) => Some(if *b { "true" } else { "false" }.to_string()),
            _ => None,
        }
    }

    /// Parses `:`-delimited MRL options (`var_LocationParse(obj, location, "dvb-")`).
    pub fn parse_location(&mut self, location: &str, prefix: &str) {
        for token in location.split(':') {
            let trimmed = token.trim();
            if trimmed.is_empty() {
                continue;
            }
            let (raw_key, raw_val) = match trimmed.split_once('=') {
                Some((k, v)) => (k.trim(), Some(v.trim())),
                None => (trimmed, None),
            };
            if raw_key.is_empty() {
                continue;
            }
            let full_key = if raw_key.starts_with(prefix) {
                raw_key.to_string()
            } else {
                format!("{prefix}{raw_key}")
            };

            match raw_val {
                None => {
                    if let Some(stripped) = raw_key.strip_prefix("no-") {
                        let k = if stripped.starts_with(prefix) {
                            stripped.to_string()
                        } else {
                            format!("{prefix}{stripped}")
                        };
                        self.vars.insert(k, VlcValue::Bool(false));
                    } else {
                        self.vars.insert(full_key, VlcValue::Bool(true));
                    }
                }
                Some(val) => {
                    let value = match self.vars.get(&full_key) {
                        Some(VlcValue::Int(_)) => {
                            if let Ok(n) = val.parse::<i64>() {
                                VlcValue::Int(n)
                            } else {
                                VlcValue::String(val.to_string())
                            }
                        }
                        Some(VlcValue::Bool(_)) => {
                            VlcValue::Bool(val == "1" || val.eq_ignore_ascii_case("true"))
                        }
                        _ => VlcValue::String(val.to_string()),
                    };
                    self.vars.insert(full_key, value);
                }
            }
        }
    }
}

/// C `atoi`-compatible decimal integer parser used for legacy option fallbacks.
fn c_atoi_i64(s: &str) -> i64 {
    let s = s.trim_start();
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return 0;
    }
    let val = digits.parse::<i64>().unwrap_or(0);
    if neg { -val } else { val }
}

/// Parses `"a/b"` or `"a"` matching `sscanf(s, "%"SCNu16"/%"SCNu16, &a, &b)`.
fn parse_u16_pair(s: &str) -> (usize, u16, u16) {
    let trimmed = s.trim_start();
    let a_len = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    if a_len == 0 {
        return (0, 0, 0);
    }
    let a = match trimmed[..a_len].parse::<u16>() {
        Ok(v) => v,
        Err(_) => return (0, 0, 0),
    };
    let after_a = &trimmed[a_len..];
    if let Some(after_slash) = after_a.strip_prefix('/') {
        let after_ws = after_slash.trim_start();
        let b_len = after_ws.bytes().take_while(|b| b.is_ascii_digit()).count();
        if b_len > 0 {
            if let Ok(b) = after_ws[..b_len].parse::<u16>() {
                return (2, a, b);
            }
        }
    }
    (1, a, 0)
}

/// Inherits `"dvb-frequency"` and converts kHz values `< 30_000_000` to Hz.
pub fn var_inherit_frequency(vars: &mut DtvVarStore) -> u64 {
    let raw = vars.inherit_integer("dvb-frequency");
    let mut freq = if raw < 0 { 0 } else { raw as u64 };
    if freq != 0 && freq < DTV_MIN_FREQ_HZ {
        vars.warnings
            .push(format!("{freq} Hz carrier frequency is too low."));
        freq = freq.saturating_mul(1000);
        vars.warnings
            .push(format!("Assuming {freq} Hz frequency instead."));
    }
    freq
}

/// Inherits a FEC code-rate variable (e.g. `"dvb-fec"`), supporting legacy
/// Linux DVBv3 integer codes `1..=8`.
pub fn var_inherit_code_rate(vars: &mut DtvVarStore, varname: &str) -> u32 {
    let Some(code_rate) = vars.inherit_string(varname) else {
        return VLC_FEC_AUTO;
    };

    let (count, a, b) = parse_u16_pair(&code_rate);
    match count {
        2 => vlc_fec(a, b),
        1 => {
            if a == 0 {
                return 0;
            }
            if a < 9 {
                let short_name = varname.strip_prefix("dvb-").unwrap_or(varname);
                vars.warnings.push(format!(
                    "\"{short_name}={a}\" option is obsolete. Use \"{short_name}={a}/{}\" instead.",
                    a + 1
                ));
                vlc_fec(a, a + 1)
            } else {
                vars.warnings.push("\"fec=9\" option is obsolete.".into());
                VLC_FEC_AUTO
            }
        }
        _ => VLC_FEC_AUTO,
    }
}

/// Inherits a modulation variable (e.g. `"dvb-modulation"`), supporting
/// case-insensitive matching against `MODULATION_VLC` and legacy numeric codes.
pub fn var_inherit_modulation(vars: &mut DtvVarStore, varname: &str) -> &'static str {
    let Some(mod_str) = vars.inherit_string(varname) else {
        return "";
    };

    for &entry in MODULATION_VLC {
        if mod_str.eq_ignore_ascii_case(entry) {
            return entry;
        }
    }

    let legacy = match c_atoi_i64(&mod_str) {
        -1 => "QPSK",
        0 => "QAM",
        8 => "8VSB",
        16 => "16QAM",
        32 => "32QAM",
        64 => "64QAM",
        128 => "128QAM",
        256 => "256QAM",
        _ => return "",
    };

    vars.warnings.push(format!(
        "\"modulation={mod_str}\" option is obsolete. Use \"modulation={legacy}\" instead."
    ));
    legacy
}

/// Inherits `"dvb-guard"` interval, supporting legacy integer denominators.
pub fn var_inherit_guard_interval(vars: &mut DtvVarStore) -> u32 {
    let Some(guard) = vars.inherit_string("dvb-guard") else {
        return VLC_GUARD_AUTO;
    };

    let (count, mut a, mut b) = parse_u16_pair(&guard);
    match count {
        1 => {
            if a == 0 {
                return VLC_GUARD_AUTO;
            }
            vars.warnings.push(format!(
                "\"guard={a}\" option is obsolete. Use \"guard=1/{a} instead."
            ));
            b = a;
            a = 1;
            vlc_guard(a, b)
        }
        2 => vlc_guard(a, b),
        _ => VLC_GUARD_AUTO,
    }
}

/// Inherits `"dvb-polarization"` as an uppercase ASCII character (`'\0'` if unset).
pub fn var_inherit_polarization(vars: &DtvVarStore) -> char {
    let Some(polstr) = vars.inherit_string("dvb-polarization") else {
        return '\0';
    };
    let Some(first) = polstr.chars().next() else {
        return '\0';
    };
    first.to_ascii_uppercase()
}

// ---------------------------------------------------------------------------
// Delivery-system tuner setup & guessing
// ---------------------------------------------------------------------------

/// Function pointer type matching `tuner_setup_t` in `dtv.h`.
pub type TunerSetupFn = fn(&mut DtvVarStore, &mut dyn DvbDevice, u64) -> VlcResult<()>;

fn atsc_setup(vars: &mut DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) -> VlcResult<()> {
    let modulation = var_inherit_modulation(vars, "dvb-modulation");
    dev.set_atsc(freq as u32, modulation)
}

fn cqam_setup(vars: &mut DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) -> VlcResult<()> {
    let modulation = var_inherit_modulation(vars, "dvb-modulation");
    dev.set_cqam(freq as u32, modulation)
}

fn dvbc_setup(vars: &mut DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) -> VlcResult<()> {
    let modulation = var_inherit_modulation(vars, "dvb-modulation");
    let fec = var_inherit_code_rate(vars, "dvb-fec");
    let srate = vars.inherit_integer("dvb-srate") as u32;
    dev.set_dvbc(freq as u32, modulation, srate, fec)
}

fn sec_setup(vars: &DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) {
    let pol = var_inherit_polarization(vars);
    let lowf = vars.inherit_integer("dvb-lnb-low") as u32;
    let highf = vars.inherit_integer("dvb-lnb-high") as u32;
    let switchf = vars.inherit_integer("dvb-lnb-switch") as u32;
    let _ = dev.set_sec(freq, pol, lowf, highf, switchf);
}

fn dvbs_setup(vars: &mut DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) -> VlcResult<()> {
    let fec = var_inherit_code_rate(vars, "dvb-fec");
    let srate = vars.inherit_integer("dvb-srate") as u32;
    dev.set_dvbs(freq, srate, fec)?;
    sec_setup(vars, dev, freq);
    Ok(())
}

fn dvbs2_setup(vars: &mut DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) -> VlcResult<()> {
    let modulation = var_inherit_modulation(vars, "dvb-modulation");
    let fec = var_inherit_code_rate(vars, "dvb-fec");
    let srate = vars.inherit_integer("dvb-srate") as u32;
    let pilot = vars.inherit_integer("dvb-pilot") as i32;
    let rolloff = vars.inherit_integer("dvb-rolloff") as i32;
    let sid = vars.inherit_integer("dvb-stream") as u8;
    dev.set_dvbs2(freq, modulation, srate, fec, pilot, rolloff, sid)?;
    sec_setup(vars, dev, freq);
    Ok(())
}

fn dvbt_setup(vars: &mut DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) -> VlcResult<()> {
    let modulation = var_inherit_modulation(vars, "dvb-modulation");
    let fec_hp = var_inherit_code_rate(vars, "dvb-code-rate-hp");
    let fec_lp = var_inherit_code_rate(vars, "dvb-code-rate-lp");
    let guard = var_inherit_guard_interval(vars);
    let bw = vars.inherit_integer("dvb-bandwidth") as u32;
    let tx = vars.inherit_integer("dvb-transmission") as i32;
    let hierarchy = vars.inherit_integer("dvb-hierarchy") as i32;
    dev.set_dvbt(
        freq as u32,
        modulation,
        fec_hp,
        fec_lp,
        bw,
        tx,
        guard,
        hierarchy,
    )
}

fn dvbt2_setup(vars: &mut DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) -> VlcResult<()> {
    let modulation = var_inherit_modulation(vars, "dvb-modulation");
    let fec = var_inherit_code_rate(vars, "dvb-fec");
    let guard = var_inherit_guard_interval(vars);
    let bw = vars.inherit_integer("dvb-bandwidth") as u32;
    let plp = vars.inherit_integer("dvb-plp-id") as u8;
    let tx = vars.inherit_integer("dvb-transmission") as i32;
    dev.set_dvbt2(freq as u32, modulation, fec, bw, tx, guard, plp)
}

fn isdbc_setup(vars: &mut DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) -> VlcResult<()> {
    let modulation = var_inherit_modulation(vars, "dvb-modulation");
    let fec = var_inherit_code_rate(vars, "dvb-fec");
    let srate = vars.inherit_integer("dvb-srate") as u32;
    dev.set_isdbc(freq as u32, modulation, srate, fec)
}

fn isdbs_setup(vars: &mut DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) -> VlcResult<()> {
    let ts_id = vars.inherit_integer("dvb-ts-id") as u16;
    dev.set_isdbs(freq, ts_id)?;
    sec_setup(vars, dev, freq);
    Ok(())
}

fn isdbt_setup(vars: &mut DtvVarStore, dev: &mut dyn DvbDevice, freq: u64) -> VlcResult<()> {
    let guard = var_inherit_guard_interval(vars);
    let bw = vars.inherit_integer("dvb-bandwidth") as u32;
    let tx = vars.inherit_integer("dvb-transmission") as i32;

    let layer_prefixes = ["dvb-a-", "dvb-b-", "dvb-c-"];
    let mut layers: [IsdbtLayer; 3] = Default::default();
    for (i, prefix) in layer_prefixes.iter().enumerate() {
        let mod_name = format!("{prefix}modulation");
        let fec_name = format!("{prefix}fec");
        let count_name = format!("{prefix}count");
        let inter_name = format!("{prefix}interleaving");

        layers[i] = IsdbtLayer {
            modulation: var_inherit_modulation(vars, &mod_name),
            code_rate: var_inherit_code_rate(vars, &fec_name),
            segment_count: vars.inherit_integer(&count_name) as u8,
            time_interleaving: vars.inherit_integer(&inter_name) as u8,
        };
    }

    dev.set_isdbt(freq as u32, bw, tx, guard, &layers)
}

struct DeliveryMapping {
    delivery: DtvDelivery,
    setup: TunerSetupFn,
    scheme: &'static str,
}

const DELSYS_MAPPINGS: &[DeliveryMapping] = &[
    DeliveryMapping {
        delivery: DtvDelivery::ATSC,
        setup: atsc_setup,
        scheme: "atsc",
    },
    DeliveryMapping {
        delivery: DtvDelivery::CQAM,
        setup: cqam_setup,
        scheme: "cqam",
    },
    DeliveryMapping {
        delivery: DtvDelivery::DVB_C,
        setup: dvbc_setup,
        scheme: "dvb-c",
    },
    DeliveryMapping {
        delivery: DtvDelivery::DVB_C2,
        setup: dvbc_setup,
        scheme: "dvb-c2",
    },
    DeliveryMapping {
        delivery: DtvDelivery::DVB_S,
        setup: dvbs_setup,
        scheme: "dvb-s",
    },
    DeliveryMapping {
        delivery: DtvDelivery::DVB_S2,
        setup: dvbs2_setup,
        scheme: "dvb-s2",
    },
    DeliveryMapping {
        delivery: DtvDelivery::DVB_T,
        setup: dvbt_setup,
        scheme: "dvb-t",
    },
    DeliveryMapping {
        delivery: DtvDelivery::DVB_T2,
        setup: dvbt2_setup,
        scheme: "dvb-t2",
    },
    DeliveryMapping {
        delivery: DtvDelivery::ISDB_C,
        setup: isdbc_setup,
        scheme: "isdb-c",
    },
    DeliveryMapping {
        delivery: DtvDelivery::ISDB_S,
        setup: isdbs_setup,
        scheme: "isdb-s",
    },
    DeliveryMapping {
        delivery: DtvDelivery::ISDB_T,
        setup: isdbt_setup,
        scheme: "isdb-t",
    },
];

/// Looks up the tuner setup callback for a specific `DtvDelivery` system.
pub fn dtv_get_delivery_tuner_setup(delivery: DtvDelivery) -> Option<TunerSetupFn> {
    DELSYS_MAPPINGS
        .iter()
        .find(|m| m.delivery == delivery)
        .map(|m| m.setup)
}

/// Resolves an MRL scheme (e.g. `"dvb-t2"`, `"ATSC"`) to a `DtvDelivery`.
pub fn get_delivery_by_scheme(scheme: &str) -> DtvDelivery {
    DELSYS_MAPPINGS
        .iter()
        .find(|m| m.scheme.eq_ignore_ascii_case(scheme))
        .map_or(DtvDelivery::NONE, |m| m.delivery)
}

/// Extracts the lowest-bit delivery system from a bitmask.
pub const fn get_single_delivery(systems: u32) -> DtvDelivery {
    if systems == 0 {
        DtvDelivery::NONE
    } else {
        DtvDelivery(1u32 << systems.trailing_zeros())
    }
}

/// Determines which delivery system to use based on the URL scheme and tuner
/// hardware capabilities (`GuessSystem`).
pub fn guess_system(scheme: &str, dev: &mut dyn DvbDevice) -> DtvDelivery {
    let exact = get_delivery_by_scheme(scheme);
    if exact != DtvDelivery::NONE {
        return exact;
    }

    // Mask out 2G systems when guessing from generic carrier/family schemes.
    let systems = dev.enum_systems() & !DtvDelivery::GROUP_G2;
    if systems != 0 {
        if scheme.eq_ignore_ascii_case("cable") {
            return get_single_delivery(systems & DtvDelivery::GROUP_CABLE);
        } else if scheme.eq_ignore_ascii_case("satellite") {
            return get_single_delivery(systems & DtvDelivery::GROUP_SAT);
        } else if scheme.eq_ignore_ascii_case("terrestrial") {
            return get_single_delivery(systems & DtvDelivery::GROUP_TERRES);
        } else {
            return get_single_delivery(systems);
        }
    }

    DtvDelivery::NONE
}

/// Configures parameters, spectrum inversion, and tunes the tuner (`Tune`).
pub fn tune(
    vars: &mut DtvVarStore,
    dev: &mut dyn DvbDevice,
    setup: TunerSetupFn,
    freq: u64,
) -> VlcResult<()> {
    setup(vars, dev, freq)?;
    let inversion = vars.inherit_integer("dvb-inversion") as i32;
    dev.set_inversion(inversion)?;
    dev.tune()
}

// ---------------------------------------------------------------------------
// Stream control queries & DTV access instance (`Open`, `Close`, `Read`, `Control`)
// ---------------------------------------------------------------------------

/// Stream control requests handled by `DtvAccess::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    GetContentType,
    GetSignal,
    SetPrivateIdState { pid: u32, add: bool },
    SetPrivateIdCa(En50221CapmtInfo),
    GetPrivateIdState { pid: u32 },
}

/// Responses produced by `DtvAccess::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlResult {
    Bool(bool),
    PtsDelay(VlcTick),
    ContentType(String),
    Signal { snr: f64, strength: f64 },
    Ack,
}

/// Active DTV access instance (`access_sys_t` + `stream_t` callbacks).
pub struct DtvAccess<D: DvbDevice> {
    dev: D,
    signal_poll: u8,
    pf_setup: Option<TunerSetupFn>,
    vars: DtvVarStore,
}

impl<D: DvbDevice> DtvAccess<D> {
    /// Opens and optionally tunes a DTV access stream (`Open`).
    pub fn open(
        scheme: &str,
        location: &str,
        mut vars: DtvVarStore,
        mut dev: D,
    ) -> VlcResult<Self> {
        vars.parse_location(location, "dvb-");

        let mut pf_setup = None;
        let freq = var_inherit_frequency(&mut vars);
        if freq != 0 {
            let delivery = guess_system(scheme, &mut dev);
            if delivery != DtvDelivery::NONE {
                pf_setup = dtv_get_delivery_tuner_setup(delivery);
            }

            let tune_ok = match pf_setup {
                Some(setup) => tune(&mut vars, &mut dev, setup, freq).is_ok(),
                None => false,
            };

            if !tune_ok {
                dev.close();
                return Err(VlcError::Generic(format!(
                    "tuning to {freq} Hz failed: tuner does not support specified parameters"
                )));
            }
        }

        let _ = dev.add_pid(0);

        Ok(Self {
            dev,
            signal_poll: 0,
            pf_setup,
            vars,
        })
    }

    pub fn device(&self) -> &D {
        &self.dev
    }

    pub fn device_mut(&mut self) -> &mut D {
        &mut self.dev
    }

    pub fn vars(&self) -> &DtvVarStore {
        &self.vars
    }

    pub fn tuner_setup(&self) -> Option<TunerSetupFn> {
        self.pf_setup
    }

    /// Reads up to `DTV_READ_BUFSIZE` bytes (`Read`).
    /// Returns `Ok((None, true))` on clean EOF, `Ok((None, false))` on transient empty read.
    pub fn read(&mut self) -> VlcResult<(Option<VlcFrame>, bool)> {
        let mut buf = vec![0u8; DTV_READ_BUFSIZE];
        match self.dev.read(&mut buf, -1) {
            Ok(0) => Ok((None, true)),
            Ok(n) => {
                buf.truncate(n);
                Ok((Some(VlcFrame::new(buf)), false))
            }
            Err(e) => Err(e),
        }
    }

    /// Handles `stream_t` control queries (`Control`).
    pub fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlResult> {
        match query {
            StreamControlQuery::CanSeek
            | StreamControlQuery::CanFastSeek
            | StreamControlQuery::CanPause
            | StreamControlQuery::CanControlPace => Ok(StreamControlResult::Bool(false)),

            StreamControlQuery::GetPtsDelay => {
                let ms = self.vars.inherit_integer("live-caching");
                Ok(StreamControlResult::PtsDelay(vlc_tick_from_ms(ms)))
            }

            StreamControlQuery::GetContentType => {
                Ok(StreamControlResult::ContentType("video/MP2T".to_string()))
            }

            StreamControlQuery::GetSignal => {
                let prev = self.signal_poll;
                self.signal_poll = self.signal_poll.wrapping_add(1);
                if prev != 0 {
                    return Err(VlcError::Generic("signal poll throttled".into()));
                }
                let snr = self.dev.get_snr();
                let strength = self.dev.get_signal_strength();
                Ok(StreamControlResult::Signal { snr, strength })
            }

            StreamControlQuery::SetPrivateIdState { pid, add } => {
                if pid > DTV_MAX_PID as u32 {
                    return Err(VlcError::Generic(format!("invalid PID {pid}")));
                }
                let pid16 = pid as u16;
                if add {
                    self.dev.add_pid(pid16)?;
                } else {
                    self.dev.remove_pid(pid16);
                }
                Ok(StreamControlResult::Ack)
            }

            StreamControlQuery::SetPrivateIdCa(pmt) => {
                if !self.dev.set_ca_pmt(&pmt) {
                    return Err(VlcError::Generic("failed to set CA PMT".into()));
                }
                Ok(StreamControlResult::Ack)
            }

            StreamControlQuery::GetPrivateIdState { pid } => {
                let state = if pid <= DTV_MAX_PID as u32 {
                    self.dev.get_pid_state(pid as u16)
                } else {
                    false
                };
                Ok(StreamControlResult::Bool(state))
            }
        }
    }

    /// Closes the underlying DTV device (`Close`).
    pub fn close(mut self) {
        self.dev.close();
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[derive(Default)]
    struct MockDvbDevice {
        systems: u32,
        pids: BTreeSet<u16>,
        tuned: bool,
        closed: bool,
        inversion: Option<i32>,
        snr: f64,
        strength: f64,
        read_chunks: Vec<Vec<u8>>,
        last_dvbs2: Option<(u64, String, u32, u32, i32, i32, u8)>,
        last_sec: Option<(u64, char, u32, u32, u32)>,
        last_isdbt: Option<(u32, u32, i32, u32, [IsdbtLayer; 3])>,
    }

    impl DvbDevice for MockDvbDevice {
        fn add_pid(&mut self, pid: u16) -> VlcResult<()> {
            self.pids.insert(pid);
            Ok(())
        }
        fn remove_pid(&mut self, pid: u16) {
            self.pids.remove(&pid);
        }
        fn get_pid_state(&self, pid: u16) -> bool {
            self.pids.contains(&pid)
        }
        fn read(&mut self, buf: &mut [u8], _timeout_ms: i32) -> VlcResult<usize> {
            if self.read_chunks.is_empty() {
                return Ok(0);
            }
            let chunk = self.read_chunks.remove(0);
            let n = chunk.len().min(buf.len());
            buf[..n].copy_from_slice(&chunk[..n]);
            Ok(n)
        }
        fn enum_systems(&mut self) -> u32 {
            self.systems
        }
        fn get_signal_strength(&mut self) -> f64 {
            self.strength
        }
        fn get_snr(&mut self) -> f64 {
            self.snr
        }
        fn set_ca_pmt(&mut self, _pmt: &En50221CapmtInfo) -> bool {
            true
        }
        fn set_inversion(&mut self, inversion: i32) -> VlcResult<()> {
            self.inversion = Some(inversion);
            Ok(())
        }
        fn tune(&mut self) -> VlcResult<()> {
            self.tuned = true;
            Ok(())
        }
        fn set_dvbc(&mut self, _f: u32, _m: &str, _s: u32, _fec: u32) -> VlcResult<()> {
            Ok(())
        }
        fn set_dvbs(&mut self, _f: u64, _s: u32, _fec: u32) -> VlcResult<()> {
            Ok(())
        }
        fn set_dvbs2(
            &mut self,
            freq: u64,
            modulation: &str,
            srate: u32,
            fec: u32,
            pilot: i32,
            rolloff: i32,
            sid: u8,
        ) -> VlcResult<()> {
            self.last_dvbs2 = Some((freq, modulation.to_string(), srate, fec, pilot, rolloff, sid));
            Ok(())
        }
        fn set_sec(
            &mut self,
            freq: u64,
            polarization: char,
            lowf: u32,
            highf: u32,
            switchf: u32,
        ) -> VlcResult<()> {
            self.last_sec = Some((freq, polarization, lowf, highf, switchf));
            Ok(())
        }
        fn set_dvbt(
            &mut self,
            _f: u32,
            _m: &str,
            _fhp: u32,
            _flp: u32,
            _bw: u32,
            _tx: i32,
            _g: u32,
            _h: i32,
        ) -> VlcResult<()> {
            Ok(())
        }
        fn set_dvbt2(
            &mut self,
            _f: u32,
            _m: &str,
            _fec: u32,
            _bw: u32,
            _tx: i32,
            _g: u32,
            _plp: u8,
        ) -> VlcResult<()> {
            Ok(())
        }
        fn set_atsc(&mut self, _f: u32, _m: &str) -> VlcResult<()> {
            Ok(())
        }
        fn set_cqam(&mut self, _f: u32, _m: &str) -> VlcResult<()> {
            Ok(())
        }
        fn set_isdbc(&mut self, _f: u32, _m: &str, _s: u32, _fec: u32) -> VlcResult<()> {
            Ok(())
        }
        fn set_isdbs(&mut self, _f: u64, _ts_id: u16) -> VlcResult<()> {
            Ok(())
        }
        fn set_isdbt(
            &mut self,
            freq: u32,
            bandwidth: u32,
            transmission: i32,
            guard: u32,
            layers: &[IsdbtLayer; 3],
        ) -> VlcResult<()> {
            self.last_isdbt = Some((freq, bandwidth, transmission, guard, layers.clone()));
            Ok(())
        }
        fn close(&mut self) {
            self.closed = true;
        }
    }

    #[test]
    fn test_inherit_frequency_and_parsing_helpers() {
        let mut vars = DtvVarStore::with_defaults();
        vars.set("dvb-frequency", VlcValue::Int(578_000));
        assert_eq!(var_inherit_frequency(&mut vars), 578_000_000);
        assert_eq!(vars.warnings.len(), 2);

        vars.set("dvb-fec", VlcValue::String("3/4".into()));
        assert_eq!(var_inherit_code_rate(&mut vars, "dvb-fec"), vlc_fec(3, 4));
        vars.set("dvb-fec", VlcValue::String("0".into()));
        assert_eq!(var_inherit_code_rate(&mut vars, "dvb-fec"), 0);
        vars.set("dvb-fec", VlcValue::String("2".into()));
        assert_eq!(var_inherit_code_rate(&mut vars, "dvb-fec"), vlc_fec(2, 3));
        vars.set("dvb-fec", VlcValue::String("9".into()));
        assert_eq!(var_inherit_code_rate(&mut vars, "dvb-fec"), VLC_FEC_AUTO);

        vars.set("dvb-modulation", VlcValue::String("64qam".into()));
        assert_eq!(var_inherit_modulation(&mut vars, "dvb-modulation"), "64QAM");
        vars.set("dvb-modulation", VlcValue::String("-1".into()));
        assert_eq!(var_inherit_modulation(&mut vars, "dvb-modulation"), "QPSK");
        vars.set("dvb-modulation", VlcValue::String("256".into()));
        assert_eq!(var_inherit_modulation(&mut vars, "dvb-modulation"), "256QAM");

        vars.set("dvb-guard", VlcValue::String("19/256".into()));
        assert_eq!(var_inherit_guard_interval(&mut vars), vlc_guard(19, 256));
        vars.set("dvb-guard", VlcValue::String("16".into()));
        assert_eq!(var_inherit_guard_interval(&mut vars), vlc_guard(1, 16));

        vars.set("dvb-polarization", VlcValue::String("v".into()));
        assert_eq!(var_inherit_polarization(&vars), 'V');
    }

    #[test]
    fn test_guess_system_masks_g2_and_selects_carrier_group() {
        let mut dev = MockDvbDevice {
            systems: DtvDelivery::DVB_T2.0 | DtvDelivery::DVB_C.0 | DtvDelivery::DVB_S.0,
            ..Default::default()
        };

        assert_eq!(guess_system("dvb-t2", &mut dev), DtvDelivery::DVB_T2);
        // DVB-T2 is G2 and masked out for generic terrestrial query.
        assert_eq!(guess_system("terrestrial", &mut dev), DtvDelivery::NONE);
        assert_eq!(guess_system("cable", &mut dev), DtvDelivery::DVB_C);
        assert_eq!(guess_system("satellite", &mut dev), DtvDelivery::DVB_S);
        assert_eq!(guess_system("dvb", &mut dev), DtvDelivery::DVB_C);
    }

    #[test]
    fn test_open_dvbs2_tune_read_and_control() {
        let mut dev = MockDvbDevice {
            systems: DtvDelivery::DVB_S2.0,
            snr: 14.5,
            strength: 0.82,
            read_chunks: vec![vec![0x47; 188 * 2]],
            ..Default::default()
        };
        dev.read_chunks.shrink_to_fit();

        let vars = DtvVarStore::with_defaults();
        let location = "frequency=11919000:srate=27500000:modulation=8psk:fec=3/4:polarization=h:stream=5";
        let mut access = DtvAccess::open("dvb-s2", location, vars, dev).expect("open succeeds");

        assert!(access.device().tuned);
        assert!(access.device().get_pid_state(0));
        assert_eq!(
            access.device().last_dvbs2,
            Some((
                11_919_000_000,
                "8PSK".to_string(),
                27_500_000,
                vlc_fec(3, 4),
                -1,
                -1,
                5
            ))
        );
        assert_eq!(
            access.device().last_sec,
            Some((11_919_000_000, 'H', 0, 0, 11_700_000))
        );

        let (frame, eof) = access.read().expect("read succeeds");
        assert!(!eof);
        assert_eq!(frame.unwrap().data.len(), 376);
        let (frame2, eof2) = access.read().expect("eof read succeeds");
        assert!(eof2);
        assert!(frame2.is_none());

        assert_eq!(
            access.control(StreamControlQuery::CanSeek).unwrap(),
            StreamControlResult::Bool(false)
        );
        assert_eq!(
            access.control(StreamControlQuery::GetContentType).unwrap(),
            StreamControlResult::ContentType("video/MP2T".into())
        );
        assert_eq!(
            access.control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlResult::PtsDelay(vlc_tick_from_ms(300))
        );

        // First GetSignal succeeds, second is throttled until signal_poll wraps at 256.
        assert_eq!(
            access.control(StreamControlQuery::GetSignal).unwrap(),
            StreamControlResult::Signal {
                snr: 14.5,
                strength: 0.82
            }
        );
        assert!(access.control(StreamControlQuery::GetSignal).is_err());

        // PID bounds & toggling
        assert!(
            access
                .control(StreamControlQuery::SetPrivateIdState {
                    pid: 0x2000,
                    add: true
                })
                .is_err()
        );
        access
            .control(StreamControlQuery::SetPrivateIdState {
                pid: 0x100,
                add: true,
            })
            .unwrap();
        assert_eq!(
            access
                .control(StreamControlQuery::GetPrivateIdState { pid: 0x100 })
                .unwrap(),
            StreamControlResult::Bool(true)
        );
        access
            .control(StreamControlQuery::SetPrivateIdState {
                pid: 0x100,
                add: false,
            })
            .unwrap();
        assert_eq!(
            access
                .control(StreamControlQuery::GetPrivateIdState { pid: 0x100 })
                .unwrap(),
            StreamControlResult::Bool(false)
        );
    }

    #[test]
    fn test_isdbt_three_layer_setup() {
        let dev = MockDvbDevice {
            systems: DtvDelivery::ISDB_T.0,
            ..Default::default()
        };
        let vars = DtvVarStore::with_defaults();
        let location = "frequency=527143000:bandwidth=6:a-modulation=QPSK:a-fec=2/3:a-count=1:a-interleaving=2:b-modulation=64QAM:b-fec=3/4:b-count=12:b-interleaving=1";
        let access = DtvAccess::open("isdb-t", location, vars, dev).expect("isdb-t opens");

        let (freq, bw, _tx, _guard, layers) = access.device().last_isdbt.as_ref().unwrap();
        assert_eq!(*freq, 527_143_000);
        assert_eq!(*bw, 6);
        assert_eq!(layers[0].modulation, "QPSK");
        assert_eq!(layers[0].code_rate, vlc_fec(2, 3));
        assert_eq!(layers[0].segment_count, 1);
        assert_eq!(layers[0].time_interleaving, 2);
        assert_eq!(layers[1].modulation, "64QAM");
        assert_eq!(layers[1].code_rate, vlc_fec(3, 4));
        assert_eq!(layers[1].segment_count, 12);
        assert_eq!(layers[1].time_interleaving, 1);
        assert_eq!(layers[2].modulation, "");
        assert_eq!(layers[2].code_rate, VLC_FEC_AUTO);
    }
}
