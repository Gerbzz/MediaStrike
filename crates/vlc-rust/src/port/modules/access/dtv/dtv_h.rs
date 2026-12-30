//! Pure-Rust port of `videolan/vlc` `modules/access/dtv/dtv.h`
//! (Digital TV module common header).
//!
//! Upstream provenance:
//! - File: `modules/access/dtv/dtv.h`
//! - Copyright © 2011 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(dead_code)]

use crate::prelude::*;
use std::fmt;

/// Bitmask constant: no delivery system (`DTV_DELIVERY_NONE`).
pub const DTV_DELIVERY_NONE: u32 = 0x0000_0000;
/// Bitmask constant: ATSC terrestrial (`DTV_DELIVERY_ATSC`).
pub const DTV_DELIVERY_ATSC: u32 = 0x0000_0001;
/// Bitmask constant: ClearQAM cable (`DTV_DELIVERY_CQAM`).
pub const DTV_DELIVERY_CQAM: u32 = 0x0000_0002;

/// Bitmask constant: DVB-C cable (`DTV_DELIVERY_DVB_C`).
pub const DTV_DELIVERY_DVB_C: u32 = 0x0000_0010;
/// Bitmask constant: DVB-C2 cable (`DTV_DELIVERY_DVB_C2`).
pub const DTV_DELIVERY_DVB_C2: u32 = 0x0000_0020;
/// Bitmask constant: DVB-S satellite (`DTV_DELIVERY_DVB_S`).
pub const DTV_DELIVERY_DVB_S: u32 = 0x0000_0040;
/// Bitmask constant: DVB-S2 satellite (`DTV_DELIVERY_DVB_S2`).
pub const DTV_DELIVERY_DVB_S2: u32 = 0x0000_0080;
/// Bitmask constant: DVB-T terrestrial (`DTV_DELIVERY_DVB_T`).
pub const DTV_DELIVERY_DVB_T: u32 = 0x0000_0100;
/// Bitmask constant: DVB-T2 terrestrial (`DTV_DELIVERY_DVB_T2`).
pub const DTV_DELIVERY_DVB_T2: u32 = 0x0000_0200;

/// Bitmask constant: ISDB-C cable (`DTV_DELIVERY_ISDB_C`).
pub const DTV_DELIVERY_ISDB_C: u32 = 0x0000_1000;
/// Bitmask constant: ISDB-S satellite (`DTV_DELIVERY_ISDB_S`).
pub const DTV_DELIVERY_ISDB_S: u32 = 0x0000_2000;
/// Bitmask constant: ISDB-T terrestrial (`DTV_DELIVERY_ISDB_T`).
pub const DTV_DELIVERY_ISDB_T: u32 = 0x0000_4000;

/// Second-generation DVB delivery systems (`DTV_DELGROUP_G2`).
pub const DTV_DELGROUP_G2: u32 =
    DTV_DELIVERY_DVB_C2 | DTV_DELIVERY_DVB_T2 | DTV_DELIVERY_DVB_S2;

/// Satellite delivery systems (`DTV_DELGROUP_SAT`).
pub const DTV_DELGROUP_SAT: u32 =
    DTV_DELIVERY_DVB_S | DTV_DELIVERY_DVB_S2 | DTV_DELIVERY_ISDB_S;

/// Cable delivery systems (`DTV_DELGROUP_CABLE`).
pub const DTV_DELGROUP_CABLE: u32 =
    DTV_DELIVERY_DVB_C | DTV_DELIVERY_DVB_C2 | DTV_DELIVERY_CQAM | DTV_DELIVERY_ISDB_C;

/// Terrestrial delivery systems (`DTV_DELGROUP_TERRES`).
pub const DTV_DELGROUP_TERRES: u32 =
    DTV_DELIVERY_DVB_T | DTV_DELIVERY_DVB_T2 | DTV_DELIVERY_ATSC | DTV_DELIVERY_ISDB_T;

/// Digital TV delivery system (`dtv_delivery_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DtvDelivery {
    #[default]
    None = DTV_DELIVERY_NONE,
    Atsc = DTV_DELIVERY_ATSC,
    Cqam = DTV_DELIVERY_CQAM,
    DvbC = DTV_DELIVERY_DVB_C,
    DvbC2 = DTV_DELIVERY_DVB_C2,
    DvbS = DTV_DELIVERY_DVB_S,
    DvbS2 = DTV_DELIVERY_DVB_S2,
    DvbT = DTV_DELIVERY_DVB_T,
    DvbT2 = DTV_DELIVERY_DVB_T2,
    IsdbC = DTV_DELIVERY_ISDB_C,
    IsdbS = DTV_DELIVERY_ISDB_S,
    IsdbT = DTV_DELIVERY_ISDB_T,
}

impl DtvDelivery {
    /// All non-empty delivery systems in canonical bit order.
    pub const ALL: &'static [DtvDelivery] = &[
        Self::Atsc,
        Self::Cqam,
        Self::DvbC,
        Self::DvbC2,
        Self::DvbS,
        Self::DvbS2,
        Self::DvbT,
        Self::DvbT2,
        Self::IsdbC,
        Self::IsdbS,
        Self::IsdbT,
    ];

    /// Returns the raw bitmask value for this delivery system.
    #[inline]
    pub const fn bits(self) -> u32 {
        self as u32
    }

    /// Returns true if this delivery system is in `DTV_DELGROUP_G2`.
    #[inline]
    pub const fn is_g2(self) -> bool {
        (self.bits() & DTV_DELGROUP_G2) != 0
    }

    /// Returns true if this delivery system is in `DTV_DELGROUP_SAT`.
    #[inline]
    pub const fn is_satellite(self) -> bool {
        (self.bits() & DTV_DELGROUP_SAT) != 0
    }

    /// Returns true if this delivery system is in `DTV_DELGROUP_CABLE`.
    #[inline]
    pub const fn is_cable(self) -> bool {
        (self.bits() & DTV_DELGROUP_CABLE) != 0
    }

    /// Returns true if this delivery system is in `DTV_DELGROUP_TERRES`.
    #[inline]
    pub const fn is_terrestrial(self) -> bool {
        (self.bits() & DTV_DELGROUP_TERRES) != 0
    }

    /// Extracts all single delivery systems present in a bitmask (`dvb_enum_systems` output).
    pub fn from_mask(mask: u32) -> Vec<Self> {
        Self::ALL
            .iter()
            .copied()
            .filter(|&sys| (mask & sys.bits()) != 0)
            .collect()
    }
}

impl TryFrom<u32> for DtvDelivery {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            DTV_DELIVERY_NONE => Ok(Self::None),
            DTV_DELIVERY_ATSC => Ok(Self::Atsc),
            DTV_DELIVERY_CQAM => Ok(Self::Cqam),
            DTV_DELIVERY_DVB_C => Ok(Self::DvbC),
            DTV_DELIVERY_DVB_C2 => Ok(Self::DvbC2),
            DTV_DELIVERY_DVB_S => Ok(Self::DvbS),
            DTV_DELIVERY_DVB_S2 => Ok(Self::DvbS2),
            DTV_DELIVERY_DVB_T => Ok(Self::DvbT),
            DTV_DELIVERY_DVB_T2 => Ok(Self::DvbT2),
            DTV_DELIVERY_ISDB_C => Ok(Self::IsdbC),
            DTV_DELIVERY_ISDB_S => Ok(Self::IsdbS),
            DTV_DELIVERY_ISDB_T => Ok(Self::IsdbT),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid DTV delivery system bitmask: 0x{value:08x}"
            ))),
        }
    }
}

impl fmt::Display for DtvDelivery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::None => "none",
            Self::Atsc => "ATSC",
            Self::Cqam => "CQAM",
            Self::DvbC => "DVB-C",
            Self::DvbC2 => "DVB-C2",
            Self::DvbS => "DVB-S",
            Self::DvbS2 => "DVB-S2",
            Self::DvbT => "DVB-T",
            Self::DvbT2 => "DVB-T2",
            Self::IsdbC => "ISDB-C",
            Self::IsdbS => "ISDB-S",
            Self::IsdbT => "ISDB-T",
        };
        f.write_str(label)
    }
}

/// Encodes a forward error correction (FEC) ratio `a/b` (`VLC_FEC(a, b)`).
#[inline]
pub const fn vlc_fec(a: u32, b: u32) -> u32 {
    (a << 16) | b
}

/// Automatic FEC detection sentinel (`VLC_FEC_AUTO`).
pub const VLC_FEC_AUTO: u32 = 0xFFFF_FFFF;

/// Encodes an OFDM guard interval ratio `a/b` (`VLC_GUARD(a, b)`).
#[inline]
pub const fn vlc_guard(a: u32, b: u32) -> u32 {
    (a << 16) | b
}

/// Automatic guard interval detection sentinel (`VLC_GUARD_AUTO`).
pub const VLC_GUARD_AUTO: u32 = 0xFFFF_FFFF;

/// Decodes an encoded `VLC_FEC(a, b)` or `VLC_GUARD(a, b)` value into `(a, b)`,
/// returning `None` when set to `VLC_FEC_AUTO` / `VLC_GUARD_AUTO`.
#[inline]
pub const fn vlc_ratio_parts(encoded: u32) -> Option<(u16, u16)> {
    if encoded == VLC_FEC_AUTO {
        None
    } else {
        Some(((encoded >> 16) as u16, (encoded & 0xFFFF) as u16))
    }
}

/// Inclusive range and step capability for frequency or symbol rate (`dvb_device_caps_t` field).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbCapabilityRange {
    pub min: u32,
    pub max: u32,
    pub step: u32,
}

impl DvbCapabilityRange {
    /// Creates a new capability range.
    pub const fn new(min: u32, max: u32, step: u32) -> Self {
        Self { min, max, step }
    }

    /// Returns true if `value` lies within `[min, max]` (when `max >= min`) and
    /// aligns to `step` when `step > 0`.
    pub const fn supports(&self, value: u32) -> bool {
        if value < self.min || value > self.max {
            return false;
        }
        if self.step == 0 {
            true
        } else {
            (value - self.min) % self.step == 0
        }
    }
}

/// Hardware capabilities of a DTV tuner/demodulator (`dvb_device_caps_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbDeviceCaps {
    pub frequency: DvbCapabilityRange,
    pub symbolrate: DvbCapabilityRange,
    pub b_can_cam_auto: bool,
}

/// Opaque forward-declared EN50221 CA PMT descriptor container (`en50221_capmt_info_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct En50221CapmtInfo {
    pub version: u8,
    pub program_number: u16,
    pub raw_descriptors: Vec<u8>,
}

/// ISDB-T hierarchical transmission layer parameters (`isdbt_layer_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IsdbtLayer {
    pub modulation: Option<String>,
    pub code_rate: u32,
    pub segment_count: u8,
    pub time_interleaving: u8,
}

impl IsdbtLayer {
    /// Constructs an ISDB-T layer specification.
    pub fn new(
        modulation: Option<&str>,
        code_rate: u32,
        segment_count: u8,
        time_interleaving: u8,
    ) -> Self {
        Self {
            modulation: modulation.map(str::to_owned),
            code_rate,
            segment_count,
            time_interleaving,
        }
    }
}

/// ISDB-T sound broadcasting parameters (`isdbt_sound_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct IsdbtSound {
    pub subchannel_id: u8,
    pub segment_index: u8,
    pub segment_count: u8,
}

impl IsdbtSound {
    /// Constructs an ISDB-T sound specification.
    pub const fn new(subchannel_id: u8, segment_index: u8, segment_count: u8) -> Self {
        Self {
            subchannel_id,
            segment_index,
            segment_count,
        }
    }
}

/// Tuner setup callback signature (`tuner_setup_t`).
pub type TunerSetupFn = fn(&mut dyn DvbDevice, u64) -> VlcResult<()>;

/// Driver-level factory and delivery setup lookup (`dvb_open` / `dtv_get_delivery_tuner_setup`).
pub trait DvbDriver {
    type Device: DvbDevice;

    /// Opens a DTV device (`dvb_open`).
    fn open(&mut self) -> VlcResult<Self::Device>;

    /// Resolves the tuner setup function for a delivery system (`dtv_get_delivery_tuner_setup`).
    fn get_delivery_tuner_setup(&self, delivery: DtvDelivery) -> Option<TunerSetupFn>;
}

/// Pure-Rust contract mirroring the `dvb_device_t` operations declared in `dtv.h`.
pub trait DvbDevice {
    /// Reads MPEG-TS bytes from the demux (`dvb_read`), waiting up to `timeout_ms` milliseconds.
    fn read(&mut self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<usize>;

    /// Adds a PID filter to the demux (`dvb_add_pid`).
    fn add_pid(&mut self, pid: u16) -> VlcResult<()>;

    /// Removes a PID filter from the demux (`dvb_remove_pid`).
    fn remove_pid(&mut self, pid: u16);

    /// Queries whether a PID filter is currently active (`dvb_get_pid_state`).
    fn get_pid_state(&self, pid: u16) -> bool;

    /// Returns a bitmask of supported `DTV_DELIVERY_*` systems (`dvb_enum_systems`).
    fn enum_systems(&mut self) -> u32;

    /// Returns normalized signal strength in `[0.0, 1.0]` or negative on error (`dvb_get_signal_strength`).
    fn get_signal_strength(&mut self) -> f32;

    /// Returns signal-to-noise ratio (`dvb_get_snr`).
    fn get_snr(&mut self) -> f32;

    /// Sends a CA PMT to the Conditional Access Module (`dvb_set_ca_pmt`).
    fn set_ca_pmt(&mut self, info: &En50221CapmtInfo) -> bool;

    /// Sets spectral inversion (`dvb_set_inversion`).
    fn set_inversion(&mut self, inversion: i32) -> VlcResult<()>;

    /// Commits queued frontend properties and tunes (`dvb_tune`).
    fn tune(&mut self) -> VlcResult<()>;

    /// Queries hardware frequency/symbolrate/CAM capabilities (`dvb_fill_device_caps`).
    fn fill_device_caps(&mut self) -> VlcResult<DvbDeviceCaps>;

    /// Configures DVB-C tuning parameters (`dvb_set_dvbc`).
    fn set_dvbc(
        &mut self,
        freq: u32,
        modulation: Option<&str>,
        srate: u32,
        fec: u32,
    ) -> VlcResult<()>;

    /// Configures DVB-S tuning parameters (`dvb_set_dvbs`).
    fn set_dvbs(&mut self, freq: u64, srate: u32, fec: u32) -> VlcResult<()>;

    /// Configures DVB-S2 tuning parameters (`dvb_set_dvbs2`).
    #[allow(clippy::too_many_arguments)]
    fn set_dvbs2(
        &mut self,
        freq: u64,
        modulation: Option<&str>,
        srate: u32,
        fec: u32,
        pilot: i32,
        rolloff: i32,
        sid: u8,
    ) -> VlcResult<()>;

    /// Configures DiSEqC/LNB satellite equipment control (`dvb_set_sec`).
    fn set_sec(
        &mut self,
        freq: u64,
        pol: char,
        lowf: u32,
        highf: u32,
        switchf: u32,
    ) -> VlcResult<()>;

    /// Configures DVB-T tuning parameters (`dvb_set_dvbt`).
    #[allow(clippy::too_many_arguments)]
    fn set_dvbt(
        &mut self,
        freq: u32,
        modulation: Option<&str>,
        fec_hp: u32,
        fec_lp: u32,
        bandwidth: u32,
        transmission: i32,
        guard: u32,
        hierarchy: i32,
    ) -> VlcResult<()>;

    /// Configures DVB-T2 tuning parameters (`dvb_set_dvbt2`).
    #[allow(clippy::too_many_arguments)]
    fn set_dvbt2(
        &mut self,
        freq: u32,
        modulation: Option<&str>,
        fec: u32,
        bandwidth: u32,
        transmission: i32,
        guard: u32,
        plp: u8,
    ) -> VlcResult<()>;

    /// Configures ATSC terrestrial tuning parameters (`dvb_set_atsc`).
    fn set_atsc(&mut self, freq: u32, modulation: Option<&str>) -> VlcResult<()>;

    /// Configures ClearQAM cable tuning parameters (`dvb_set_cqam`).
    fn set_cqam(&mut self, freq: u32, modulation: Option<&str>) -> VlcResult<()>;

    /// Configures ISDB-C cable tuning parameters (`dvb_set_isdbc`).
    fn set_isdbc(
        &mut self,
        freq: u32,
        modulation: Option<&str>,
        srate: u32,
        fec: u32,
    ) -> VlcResult<()>;

    /// Configures ISDB-S satellite tuning parameters (`dvb_set_isdbs`).
    fn set_isdbs(&mut self, freq: u64, ts_id: u16) -> VlcResult<()>;

    /// Configures ISDB-T terrestrial tuning parameters with 3 hierarchical layers (`dvb_set_isdbt`).
    fn set_isdbt(
        &mut self,
        freq: u32,
        bandwidth: u32,
        transmission: i32,
        guard: u32,
        layers: &[IsdbtLayer; 3],
    ) -> VlcResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivery_groups_partition_and_classify_systems() {
        assert_eq!(DTV_DELGROUP_G2, 0x0000_02A0);
        assert_eq!(DTV_DELGROUP_SAT, 0x0000_20C0);
        assert_eq!(DTV_DELGROUP_CABLE, 0x0000_1032);
        assert_eq!(DTV_DELGROUP_TERRES, 0x0000_4301);

        // Groups are pairwise disjoint across SAT / CABLE / TERRES.
        assert_eq!(DTV_DELGROUP_SAT & DTV_DELGROUP_CABLE, 0);
        assert_eq!(DTV_DELGROUP_SAT & DTV_DELGROUP_TERRES, 0);
        assert_eq!(DTV_DELGROUP_CABLE & DTV_DELGROUP_TERRES, 0);

        // Every delivery system in ALL belongs to exactly one category.
        for &sys in DtvDelivery::ALL {
            let count = u8::from(sys.is_satellite())
                + u8::from(sys.is_cable())
                + u8::from(sys.is_terrestrial());
            assert_eq!(count, 1, "system {sys} must belong to exactly one group");
        }

        assert!(DtvDelivery::DvbS2.is_g2());
        assert!(DtvDelivery::DvbT2.is_g2());
        assert!(DtvDelivery::DvbC2.is_g2());
        assert!(!DtvDelivery::DvbS.is_g2());
        assert!(!DtvDelivery::None.is_g2());
    }

    #[test]
    fn delivery_try_from_and_mask_extraction() {
        assert_eq!(DtvDelivery::try_from(0).unwrap(), DtvDelivery::None);
        assert_eq!(
            DtvDelivery::try_from(DTV_DELIVERY_ISDB_T).unwrap(),
            DtvDelivery::IsdbT
        );
        assert!(DtvDelivery::try_from(DTV_DELGROUP_G2).is_err());
        assert!(DtvDelivery::try_from(0x8000_0000).is_err());

        let extracted = DtvDelivery::from_mask(DTV_DELGROUP_G2);
        assert_eq!(
            extracted,
            vec![DtvDelivery::DvbC2, DtvDelivery::DvbS2, DtvDelivery::DvbT2]
        );
    }

    #[test]
    fn fec_and_guard_encoding_and_decoding() {
        let fec_3_4 = vlc_fec(3, 4);
        assert_eq!(fec_3_4, 0x0003_0004);
        assert_eq!(vlc_ratio_parts(fec_3_4), Some((3, 4)));

        let guard_1_32 = vlc_guard(1, 32);
        assert_eq!(guard_1_32, 0x0001_0020);
        assert_eq!(vlc_ratio_parts(guard_1_32), Some((1, 32)));

        assert_eq!(VLC_FEC_AUTO, 0xFFFF_FFFF);
        assert_eq!(VLC_GUARD_AUTO, 0xFFFF_FFFF);
        assert_eq!(vlc_ratio_parts(VLC_FEC_AUTO), None);
        assert_eq!(vlc_ratio_parts(VLC_GUARD_AUTO), None);
    }

    #[test]
    fn device_caps_and_isdbt_structures() {
        let caps = DvbDeviceCaps {
            frequency: DvbCapabilityRange::new(470_000_000, 862_000_000, 125_000),
            symbolrate: DvbCapabilityRange::new(1_000_000, 7_200_000, 0),
            b_can_cam_auto: true,
        };
        assert!(caps.frequency.supports(470_000_000));
        assert!(caps.frequency.supports(470_125_000));
        assert!(!caps.frequency.supports(470_050_000));
        assert!(!caps.frequency.supports(900_000_000));
        assert!(caps.symbolrate.supports(6_875_000));

        let layer = IsdbtLayer::new(Some("64QAM"), vlc_fec(3, 4), 13, 2);
        assert_eq!(layer.modulation.as_deref(), Some("64QAM"));
        assert_eq!(layer.code_rate, 0x0003_0004);
        assert_eq!(layer.segment_count, 13);
        assert_eq!(layer.time_interleaving, 2);

        let sound = IsdbtSound::new(1, 0, 1);
        assert_eq!(sound.subchannel_id, 1);
        assert_eq!(sound.segment_index, 0);
        assert_eq!(sound.segment_count, 1);
    }
}
