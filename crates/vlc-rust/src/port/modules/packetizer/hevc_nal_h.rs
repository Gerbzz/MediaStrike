//! Pure-Rust port of `videolan/vlc` `modules/packetizer/hevc_nal.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/packetizer/hevc_nal.h`
//! - Copyright (C) 2010-2014 VideoLAN (Authors: Thomas Guillem)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides HEVC (H.265) NAL unit types, profile/level/indication
//! constants, `HEVCDecoderConfigurationRecord` (`hvcC`) helpers, Picture Order
//! Count (POC) context initialization, SEI structures, and the safe Rust trait
//! contract corresponding to the `hevc_nal.h` decoder/packetizer interface.

#![allow(dead_code)]

use crate::prelude::*;

/// Maximum VPS identifier (`HEVC_VPS_ID_MAX`).
pub const HEVC_VPS_ID_MAX: u8 = 15;
/// Maximum SPS identifier (`HEVC_SPS_ID_MAX`).
pub const HEVC_SPS_ID_MAX: u8 = 15;
/// Maximum PPS identifier (`HEVC_PPS_ID_MAX`).
pub const HEVC_PPS_ID_MAX: u8 = 63;

/// Maximum number of VPS entries (`HEVC_MAX_NUM_VPS`).
pub const HEVC_MAX_NUM_VPS: usize = (HEVC_VPS_ID_MAX as usize) + 1;
/// Maximum number of SPS entries (`HEVC_MAX_NUM_SPS`).
pub const HEVC_MAX_NUM_SPS: usize = (HEVC_SPS_ID_MAX as usize) + 1;
/// Maximum number of PPS entries (`HEVC_MAX_NUM_PPS`).
pub const HEVC_MAX_NUM_PPS: usize = (HEVC_PPS_ID_MAX as usize) + 1;

/// Minimum byte length of an `HEVCDecoderConfigurationRecord` (`HEVC_MIN_HVCC_SIZE`).
pub const HEVC_MIN_HVCC_SIZE: usize = 23;

/// Bit shift used to pack profile indication flags into `VlcHevcProfile` (`HEVC_INDICATION_SHIFT`).
pub const HEVC_INDICATION_SHIFT: u32 = 8;

/// Maximum VPS slots in `HevcDcrParams` (`HEVC_DCR_VPS_COUNT`).
pub const HEVC_DCR_VPS_COUNT: usize = HEVC_MAX_NUM_VPS;
/// Maximum SPS slots in `HevcDcrParams` (`HEVC_DCR_SPS_COUNT`).
pub const HEVC_DCR_SPS_COUNT: usize = HEVC_MAX_NUM_SPS;
/// Maximum PPS slots in `HevcDCRParams` (`HEVC_DCR_PPS_COUNT`).
pub const HEVC_DCR_PPS_COUNT: usize = HEVC_MAX_NUM_PPS;
/// Maximum prefix/suffix SEI slots in `HevcDcrParams` (`HEVC_DCR_SEI_COUNT`).
pub const HEVC_DCR_SEI_COUNT: usize = 16;

/// General profile IDC values (`enum hevc_general_profile_idc_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum HevcGeneralProfileIdc {
    None = 0,
    Main = 1,
    Main10 = 2,
    MainStillPicture = 3,
    /// Range extensions (`HEVC_PROFILE_IDC_REXT`).
    Rext = 4,
    HighThroughput = 5,
    MultiviewMain = 6,
    ScalableMain = 7,
    ThreeDMain = 8,
    ScreenExtended = 9,
    ScalableRext = 10,
}

impl HevcGeneralProfileIdc {
    /// Converts a raw `general_profile_idc` value to `Self` if known.
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::None),
            1 => Some(Self::Main),
            2 => Some(Self::Main10),
            3 => Some(Self::MainStillPicture),
            4 => Some(Self::Rext),
            5 => Some(Self::HighThroughput),
            6 => Some(Self::MultiviewMain),
            7 => Some(Self::ScalableMain),
            8 => Some(Self::ThreeDMain),
            9 => Some(Self::ScreenExtended),
            10 => Some(Self::ScalableRext),
            _ => None,
        }
    }
}

/// HEVC level IDC values, stored as 30 times the level number (`enum hevc_level_idc_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum HevcLevelIdc {
    Level1 = 30,
    Level2 = 60,
    Level2_1 = 63,
    Level3 = 90,
    Level3_1 = 93,
    Level4 = 120,
    Level4_1 = 123,
    Level5 = 150,
    Level5_1 = 153,
    Level5_2 = 156,
    Level6 = 180,
    Level6_1 = 183,
    Level6_2 = 186,
    Level8_5 = 255,
}

impl HevcLevelIdc {
    /// Converts a raw `general_level_idc` value to `Self` if known.
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            30 => Some(Self::Level1),
            60 => Some(Self::Level2),
            63 => Some(Self::Level2_1),
            90 => Some(Self::Level3),
            93 => Some(Self::Level3_1),
            120 => Some(Self::Level4),
            123 => Some(Self::Level4_1),
            150 => Some(Self::Level5),
            153 => Some(Self::Level5_1),
            156 => Some(Self::Level5_2),
            180 => Some(Self::Level6),
            183 => Some(Self::Level6_1),
            186 => Some(Self::Level6_2),
            255 => Some(Self::Level8_5),
            _ => None,
        }
    }
}

/// 9-bit A-2 bitstream conformance indications for Range Extensions (`enum hevc_rext_indication_e`).
#[repr(u16)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HevcRextIndication {
    Monochrome = 0x1F9,
    Monochrome10 = 0x1B9,
    Monochrome12 = 0x139,
    Monochrome16 = 0x039,
    Main12 = 0x131,
    Main422_10 = 0x1A1,
    Main422_12 = 0x121,
    Main444 = 0x1C1,
    Main444_10 = 0x181,
    Main444_12 = 0x101,
    /// From this value onward in the table, the lowest bit is insignificant.
    MainIntra = 0x1F4,
    Main10Intra = 0x1B4,
    Main12Intra = 0x134,
    Main422_10Intra = 0x1A4,
    Main422_12Intra = 0x124,
    Main444Intra = 0x1C4,
    Main444_10Intra = 0x184,
    Main444_12Intra = 0x104,
    Main444_16Intra = 0x004,
    Main444StillPicture = 0x1C6,
    Main444_16StillPicture = 0x006,
}

/// Bitstream conformance indications for High Throughput profiles (`enum hevc_high_throughput_indication_e`).
#[repr(u16)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HevcHighThroughputIndication {
    Ht444 = 0x3C1,
    Ht444_10 = 0x381,
    Ht444_14 = 0x201,
    /// Lowest bit is insignificant.
    Ht444_16Intra = 0x002,
}

/// Bitstream conformance indications for Screen Content Coding Extensions (`enum hevc_screen_extended_indication_e`).
#[repr(u16)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HevcScreenExtendedIndication {
    Main = 0x3F1,
    Main10 = 0x3B1,
    Main444 = 0x3C1,
    Main444_10 = 0x381,
    HighThroughput444_14 = 0x201,
}

/// Packs an indication mask and general profile IDC into a VLC profile value (`MKPROF`).
pub const fn hevc_mkprof(indication: u16, profile_idc: HevcGeneralProfileIdc) -> u32 {
    ((indication as u32) << HEVC_INDICATION_SHIFT) | (profile_idc as u32)
}

/// VLC-specific composite HEVC profile identifiers (`enum vlc_hevc_profile_e`).
///
/// Used for feature testing and special cases; not intended to be stored in bitstreams.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcHevcProfile {
    None = HevcGeneralProfileIdc::None as u32,
    Main = HevcGeneralProfileIdc::Main as u32,
    Main10 = HevcGeneralProfileIdc::Main10 as u32,
    MainStillPicture = HevcGeneralProfileIdc::MainStillPicture as u32,
    // Range extensions
    Monochrome = hevc_mkprof(
        HevcRextIndication::Monochrome as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Monochrome10 = hevc_mkprof(
        HevcRextIndication::Monochrome10 as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Monochrome12 = hevc_mkprof(
        HevcRextIndication::Monochrome12 as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Monochrome16 = hevc_mkprof(
        HevcRextIndication::Monochrome16 as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main12 = hevc_mkprof(
        HevcRextIndication::Main12 as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main422_10 = hevc_mkprof(
        HevcRextIndication::Main422_10 as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main422_12 = hevc_mkprof(
        HevcRextIndication::Main422_12 as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main444 = hevc_mkprof(
        HevcRextIndication::Main444 as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main444_10 = hevc_mkprof(
        HevcRextIndication::Main444_10 as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main444_12 = hevc_mkprof(
        HevcRextIndication::Main444_12 as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    MainIntra = hevc_mkprof(
        HevcRextIndication::MainIntra as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main10Intra = hevc_mkprof(
        HevcRextIndication::Main10Intra as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main12Intra = hevc_mkprof(
        HevcRextIndication::Main12Intra as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main422_10Intra = hevc_mkprof(
        HevcRextIndication::Main422_10Intra as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main422_12Intra = hevc_mkprof(
        HevcRextIndication::Main422_12Intra as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main444Intra = hevc_mkprof(
        HevcRextIndication::Main444Intra as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main444_10Intra = hevc_mkprof(
        HevcRextIndication::Main444_10Intra as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main444_12Intra = hevc_mkprof(
        HevcRextIndication::Main444_12Intra as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main444_16Intra = hevc_mkprof(
        HevcRextIndication::Main444_16Intra as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main444StillPicture = hevc_mkprof(
        HevcRextIndication::Main444StillPicture as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    Main444_16StillPicture = hevc_mkprof(
        HevcRextIndication::Main444_16StillPicture as u16,
        HevcGeneralProfileIdc::Rext,
    ),
    // High throughput
    HighThroughput444 = hevc_mkprof(
        HevcHighThroughputIndication::Ht444 as u16,
        HevcGeneralProfileIdc::HighThroughput,
    ),
    HighThroughput444_10 = hevc_mkprof(
        HevcHighThroughputIndication::Ht444_10 as u16,
        HevcGeneralProfileIdc::HighThroughput,
    ),
    HighThroughput444_14 = hevc_mkprof(
        HevcHighThroughputIndication::Ht444_14 as u16,
        HevcGeneralProfileIdc::HighThroughput,
    ),
    HighThroughput444_16Intra = hevc_mkprof(
        HevcHighThroughputIndication::Ht444_16Intra as u16,
        HevcGeneralProfileIdc::HighThroughput,
    ),
    MultiviewMain = HevcGeneralProfileIdc::MultiviewMain as u32,
    ScalableMain = HevcGeneralProfileIdc::ScalableMain as u32,
    ThreeDMain = HevcGeneralProfileIdc::ThreeDMain as u32,
    // Screen extended
    ScreenExtendedMain = hevc_mkprof(
        HevcScreenExtendedIndication::Main as u16,
        HevcGeneralProfileIdc::ScreenExtended,
    ),
    ScreenExtendedMain10 = hevc_mkprof(
        HevcScreenExtendedIndication::Main10 as u16,
        HevcGeneralProfileIdc::ScreenExtended,
    ),
    ScreenExtendedMain444 = hevc_mkprof(
        HevcScreenExtendedIndication::Main444 as u16,
        HevcGeneralProfileIdc::ScreenExtended,
    ),
    ScreenExtendedMain444_10 = hevc_mkprof(
        HevcScreenExtendedIndication::Main444_10 as u16,
        HevcGeneralProfileIdc::ScreenExtended,
    ),
    ScreenExtendedHighThroughput444_14 = hevc_mkprof(
        HevcScreenExtendedIndication::HighThroughput444_14 as u16,
        HevcGeneralProfileIdc::ScreenExtended,
    ),
    // Scalable RExt
    ScalableRext = HevcGeneralProfileIdc::ScalableRext as u32,
}

impl VlcHevcProfile {
    /// Returns whether this profile carries the RExt intra constraint flag bit
    /// (`1 << (2 + HEVC_INDICATION_SHIFT)`).
    ///
    /// Note: Upstream `vlc_hevc_profile_is_Intra(p)` had `p && (1 << (2+HEVC_INDICATION_SHIFT))`;
    /// here the intended bitwise mask check is performed.
    pub const fn is_intra(self) -> bool {
        ((self as u32) & (1 << (2 + HEVC_INDICATION_SHIFT))) != 0
    }
}

/// Checks the intra constraint bit on a packed `VlcHevcProfile` value (`vlc_hevc_profile_is_Intra`).
pub const fn vlc_hevc_profile_is_intra(profile: VlcHevcProfile) -> bool {
    profile.is_intra()
}

/// HEVC NAL unit types from ITU-T H.265 (`enum hevc_nal_unit_type_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum HevcNalUnitType {
    /// Trailing picture, non-reference (`HEVC_NAL_TRAIL_N`).
    TrailN = 0,
    /// Trailing picture, reference (`HEVC_NAL_TRAIL_R`).
    TrailR = 1,
    /// Temporal sublayer access, non-reference (`HEVC_NAL_TSA_N`).
    TsaN = 2,
    /// Temporal sublayer access, reference (`HEVC_NAL_TSA_R`).
    TsaR = 3,
    /// Stepwise temporal sublayer access, non-reference (`HEVC_NAL_STSA_N`).
    StsaN = 4,
    /// Stepwise temporal sublayer access, reference (`HEVC_NAL_STSA_R`).
    StsaR = 5,
    /// Random access decodable leading picture, non-reference (`HEVC_NAL_RADL_N`).
    RadlN = 6,
    /// Random access decodable leading picture, reference (`HEVC_NAL_RADL_R`).
    RadlR = 7,
    /// Random access skipped leading picture, non-reference (`HEVC_NAL_RASL_N`).
    RaslN = 8,
    /// Random access skipped leading picture, reference (`HEVC_NAL_RASL_R`).
    RaslR = 9,
    // 10 to 15 reserved VCL
    RsvVclN10 = 10,
    RsvVclN12 = 12,
    RsvVclN14 = 14,
    // Key frames / IRAP
    /// Broken link access with associated RASL (`HEVC_NAL_BLA_W_LP`).
    BlaWLp = 16,
    /// Broken link access with associated RADL (`HEVC_NAL_BLA_W_RADL`).
    BlaWRadl = 17,
    /// Broken link access without leading pictures (`HEVC_NAL_BLA_N_LP`).
    BlaNLp = 18,
    /// Instantaneous decoder refresh with associated RADL (`HEVC_NAL_IDR_W_RADL`).
    IdrWRadl = 19,
    /// Instantaneous decoder refresh without leading pictures (`HEVC_NAL_IDR_N_LP`).
    IdrNLp = 20,
    /// Clean random access (`HEVC_NAL_CRA`).
    Cra = 21,
    // 22 to 31 reserved IRAP/VCL
    IrapVcl22 = 22,
    IrapVcl23 = 23,
    // Non-VCL NAL units
    /// Video parameter set (`HEVC_NAL_VPS`).
    Vps = 32,
    /// Sequence parameter set (`HEVC_NAL_SPS`).
    Sps = 33,
    /// Picture parameter set (`HEVC_NAL_PPS`).
    Pps = 34,
    /// Access unit delimiter (`HEVC_NAL_AUD`).
    Aud = 35,
    /// End of sequence (`HEVC_NAL_EOS`).
    Eos = 36,
    /// End of bitstream (`HEVC_NAL_EOB`).
    Eob = 37,
    /// Filler data (`HEVC_NAL_FD`).
    Fd = 38,
    /// Prefix SEI (`HEVC_NAL_PREF_SEI`).
    PrefSei = 39,
    /// Suffix SEI (`HEVC_NAL_SUFF_SEI`).
    SuffSei = 40,
    // 41 to 47 reserved non-VCL
    RsvNvcl41 = 41,
    RsvNvcl44 = 44,
    RsvNvcl45 = 45,
    RsvNvcl47 = 47,
    // 48 to 63 unspecified (custom)
    Unspec48 = 48,
    Unspec55 = 55,
    Unspec56 = 56,
    Unspec63 = 63,
    /// Unknown / sentinel (`HEVC_NAL_UNKNOWN`).
    Unknown = 64,
}

impl HevcNalUnitType {
    /// Maps a 6-bit NAL unit type code to `HevcNalUnitType`.
    pub const fn from_u8(val: u8) -> Self {
        match val {
            0 => Self::TrailN,
            1 => Self::TrailR,
            2 => Self::TsaN,
            3 => Self::TsaR,
            4 => Self::StsaN,
            5 => Self::StsaR,
            6 => Self::RadlN,
            7 => Self::RadlR,
            8 => Self::RaslN,
            9 => Self::RaslR,
            10 => Self::RsvVclN10,
            12 => Self::RsvVclN12,
            14 => Self::RsvVclN14,
            16 => Self::BlaWLp,
            17 => Self::BlaWRadl,
            18 => Self::BlaNLp,
            19 => Self::IdrWRadl,
            20 => Self::IdrNLp,
            21 => Self::Cra,
            22 => Self::IrapVcl22,
            23 => Self::IrapVcl23,
            32 => Self::Vps,
            33 => Self::Sps,
            34 => Self::Pps,
            35 => Self::Aud,
            36 => Self::Eos,
            37 => Self::Eob,
            38 => Self::Fd,
            39 => Self::PrefSei,
            40 => Self::SuffSei,
            41 => Self::RsvNvcl41,
            44 => Self::RsvNvcl44,
            45 => Self::RsvNvcl45,
            47 => Self::RsvNvcl47,
            48 => Self::Unspec48,
            55 => Self::Unspec55,
            56 => Self::Unspec56,
            63 => Self::Unspec63,
            _ => Self::Unknown,
        }
    }
}

/// HEVC slice coding type (`enum hevc_slice_type_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HevcSliceType {
    B = 0,
    P = 1,
    I = 2,
}

impl HevcSliceType {
    /// Converts a raw `slice_type` value to `Self` if valid (`0..=2`).
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::B),
            1 => Some(Self::P),
            2 => Some(Self::I),
            _ => None,
        }
    }
}

/// Checks if `buf` looks like an `HEVCDecoderConfigurationRecord` (`hevc_ishvcC`).
///
/// Mirrors upstream `hevc_ishvcC`: requires at least `HEVC_MIN_HVCC_SIZE` (23) bytes
/// and a non-zero `configurationVersion` byte (`buf[0] != 0x00`), avoiding strict
/// reserved-bit checks because broken QuickTime streams do not respect them.
#[inline]
pub fn hevc_is_hvcc(buf: &[u8]) -> bool {
    buf.len() >= HEVC_MIN_HVCC_SIZE && buf[0] != 0x00
}

/// Returns the NAL unit length field size in bytes (1..=4) from an `hvcC` record (`hevc_getNALLengthSize`).
///
/// Returns `None` if `hvcc` is shorter than 22 bytes.
#[inline]
pub fn hevc_get_nal_length_size(hvcc: &[u8]) -> Option<u8> {
    hvcc.get(21).map(|&b| (b & 0x03) + 1)
}

/// Extracts the 6-bit NAL unit type from the first byte of an HEVC NAL header (`hevc_getNALType`).
///
/// Returns `None` if `buf` is empty.
#[inline]
pub fn hevc_get_nal_type(buf: &[u8]) -> Option<u8> {
    buf.first().map(|&b| (b & 0x7E) >> 1)
}

/// Extracts the 6-bit `nuh_layer_id` from the 2-byte HEVC NAL header (`hevc_getNALLayer`).
///
/// Returns `None` if `buf` has fewer than 2 bytes.
#[inline]
pub fn hevc_get_nal_layer(buf: &[u8]) -> Option<u8> {
    if buf.len() < 2 {
        None
    } else {
        Some(((buf[0] & 0x01) << 6) | (buf[1] >> 3))
    }
}

/// Returns `true` if `nal_type` is an Intra Random Access Point (IRAP) NAL unit type
/// (`BLA_W_LP`..=`IRAP_VCL23`, i.e., `16..=23`) (`hevc_NAL_IsIRAP`).
#[inline]
pub const fn hevc_nal_is_irap(nal_type: u8) -> bool {
    nal_type >= HevcNalUnitType::BlaWLp as u8 && nal_type <= HevcNalUnitType::IrapVcl23 as u8
}

/// Returns `NoRaslOutputFlag` for an IRAP NAL unit given the POC context (`hevc_get_IRAPNoRaslOutputFlag`).
#[inline]
pub const fn hevc_get_irap_no_rasl_output_flag(nal_type: u8, ctx: &HevcPocCtx) -> bool {
    if nal_type >= HevcNalUnitType::IdrWRadl as u8 && nal_type <= HevcNalUnitType::IdrNLp as u8 {
        true
    } else if nal_type >= HevcNalUnitType::BlaWLp as u8 && nal_type <= HevcNalUnitType::BlaNLp as u8
    {
        true
    } else if nal_type == HevcNalUnitType::Cra as u8 {
        ctx.first_picture || ctx.handle_cra_as_bla_flag
    } else {
        false
    }
}

/// Opaque decoded Video Parameter Set (`hevc_video_parameter_set_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HevcVideoParameterSet {
    pub data: Vec<u8>,
}

/// Opaque decoded Sequence Parameter Set (`hevc_sequence_parameter_set_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HevcSequenceParameterSet {
    pub data: Vec<u8>,
}

/// Opaque decoded Picture Parameter Set (`hevc_picture_parameter_set_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HevcPictureParameterSet {
    pub data: Vec<u8>,
}

/// Opaque decoded Slice Segment Header (`hevc_slice_segment_header_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HevcSliceSegmentHeader {
    pub data: Vec<u8>,
}

/// Opaque decoded Picture Timing SEI (`hevc_sei_pic_timing_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HevcSeiPicTiming {
    pub data: Vec<u8>,
}

/// Matched parameter sets returned by the slice header lookup callback (`pf_get_matchedxps`).
#[derive(Debug, Copy, Clone)]
pub struct HevcMatchedXps<'a> {
    pub pps: Option<&'a HevcPictureParameterSet>,
    pub sps: Option<&'a HevcSequenceParameterSet>,
    pub vps: Option<&'a HevcVideoParameterSet>,
}

/// Picture dimension and conformance crop window output for `get_picture_size`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HevcPictureSize {
    pub ox: u32,
    pub oy: u32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

/// Chroma format and bit depths output for `get_chroma_luma`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HevcChromaLuma {
    pub chroma_format: u8,
    pub depth_luma: u8,
    pub depth_chroma: u8,
}

/// Video color primaries (`video_color_primaries_t` from `<vlc_es.h>`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Bt470M = 6,
    Other(u8),
}

/// Video transfer function (`video_transfer_func_t` from `<vlc_es.h>`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Hlg = 7,
    Other(u8),
}

/// Video color space (`video_color_space_t` from `<vlc_es.h>`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
    Other(u8),
}

/// Video color range (`video_color_range_t` from `<vlc_es.h>`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

/// Colorimetry metadata output for `hevc_get_colorimetry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HevcColorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub full_range: VideoColorRange,
}

/// Decoded picture buffer limits output for `hevc_get_dpb_values`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HevcDpbValues {
    pub num_reorder_pics: u8,
    pub max_latency_pics: u8,
    pub max_dec_pic_buffering: u8,
}

/// Profile, level, and NAL length size extracted from an `es_format_t` (`hevc_get_profile_level`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HevcProfileLevel {
    pub profile: u8,
    pub level: u8,
    pub nal_length_size: u8,
}

/// Minimal elementary stream format descriptor mirroring `<vlc_es.h>` `es_format_t` fields used by `hevc_get_profile_level`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HevcEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub extra: Vec<u8>,
}

/// Safe bit reader slice mirroring `<vlc_bits.h>` `bs_t` for SEI decoding signatures.
#[derive(Debug, Clone)]
pub struct BitStream<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_pos: u8,
}

impl<'a> BitStream<'a> {
    /// Creates a new `BitStream` positioned at bit 0 of `data`.
    pub const fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    /// Returns the number of remaining unread bits.
    pub const fn remaining_bits(&self) -> usize {
        if self.byte_pos >= self.data.len() {
            0
        } else {
            (self.data.len() - self.byte_pos) * 8 - (self.bit_pos as usize)
        }
    }

    /// Reads up to 32 bits big-endian from the stream, returning `None` on EOF.
    pub fn read_bits(&mut self, mut count: u8) -> Option<u32> {
        if count == 0 {
            return Some(0);
        }
        if count > 32 || (count as usize) > self.remaining_bits() {
            return None;
        }
        let mut acc: u32 = 0;
        while count > 0 {
            let avail = 8 - self.bit_pos;
            let take = count.min(avail);
            let shift = avail - take;
            let mask = ((1u16 << take) - 1) as u8;
            let bits = (self.data[self.byte_pos] >> shift) & mask;
            acc = (acc << take) | (bits as u32);
            self.bit_pos += take;
            if self.bit_pos == 8 {
                self.bit_pos = 0;
                self.byte_pos += 1;
            }
            count -= take;
        }
        Some(acc)
    }

    /// Reads a single bit as a `bool`.
    pub fn read_flag(&mut self) -> Option<bool> {
        self.read_bits(1).map(|v| v != 0)
    }
}

/// Configuration record header fields (`struct hevc_dcr_values`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HevcDcrValues {
    pub general_configuration: [u8; 12],
    pub num_temporal_layer: u8,
    pub chroma_idc: u8,
    pub bit_depth_luma_minus8: u8,
    pub bit_depth_chroma_minus8: u8,
    pub temporal_id_nested: bool,
}

/// Parameter sets and SEI buffers used to synthesize an `hvcC` record (`struct hevc_dcr_params`).
#[derive(Debug, Clone)]
pub struct HevcDcrParams<'a> {
    pub vps: [Option<&'a [u8]>; HEVC_DCR_VPS_COUNT],
    pub sps: [Option<&'a [u8]>; HEVC_DCR_SPS_COUNT],
    pub pps: [Option<&'a [u8]>; HEVC_DCR_PPS_COUNT],
    pub seipref: [Option<&'a [u8]>; HEVC_DCR_SEI_COUNT],
    pub seisuff: [Option<&'a [u8]>; HEVC_DCR_SEI_COUNT],
    pub vps_count: u8,
    pub sps_count: u8,
    pub pps_count: u8,
    pub seipref_count: u8,
    pub seisuff_count: u8,
    pub values: Option<&'a HevcDcrValues>,
}

impl<'a> Default for HevcDcrParams<'a> {
    fn default() -> Self {
        Self {
            vps: [None; HEVC_DCR_VPS_COUNT],
            sps: [None; HEVC_DCR_SPS_COUNT],
            pps: [None; HEVC_DCR_PPS_COUNT],
            seipref: [None; HEVC_DCR_SEI_COUNT],
            seisuff: [None; HEVC_DCR_SEI_COUNT],
            vps_count: 0,
            sps_count: 0,
            pps_count: 0,
            seipref_count: 0,
            seisuff_count: 0,
            values: None,
        }
    }
}

/// Previous Tid0 picture order count state (`prevTid0PicOrderCnt` in `hevc_poc_ctx_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HevcPocPrevTid0 {
    pub lsb: i32,
    pub msb: i32,
}

/// Picture Order Count (POC) computation state (`hevc_poc_ctx_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct HevcPocCtx {
    pub prev_tid0_pic_order_cnt: HevcPocPrevTid0,
    pub handle_cra_as_bla_flag: bool,
    /// Must be set on start or on `HEVC_NAL_EOS`.
    pub first_picture: bool,
}

impl Default for HevcPocCtx {
    fn default() -> Self {
        Self {
            prev_tid0_pic_order_cnt: HevcPocPrevTid0::default(),
            handle_cra_as_bla_flag: false,
            first_picture: true,
        }
    }
}

impl HevcPocCtx {
    /// Initializes/resets POC state (`hevc_poc_cxt_init`).
    #[inline]
    pub fn init(&mut self) {
        self.prev_tid0_pic_order_cnt.lsb = 0;
        self.prev_tid0_pic_order_cnt.msb = 0;
        self.first_picture = true;
        self.handle_cra_as_bla_flag = false;
    }
}

/// Initializes a `HevcPocCtx` (`hevc_poc_cxt_init`).
#[inline]
pub fn hevc_poc_ctx_init(ctx: &mut HevcPocCtx) {
    ctx.init();
}

/// Recovery point SEI payload (`hevc_sei_recovery_point_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HevcSeiRecoveryPoint {
    pub frames: i32,
}

/// Trait representing the complete decoder/query/conversion contract declared in `hevc_nal.h`.
pub trait HevcNalDecoder {
    fn decode_vps(&self, nal: &[u8], rbsp: bool) -> VlcResult<HevcVideoParameterSet>;
    fn decode_sps(&self, nal: &[u8], rbsp: bool) -> VlcResult<HevcSequenceParameterSet>;
    fn decode_pps(&self, nal: &[u8], rbsp: bool) -> VlcResult<HevcPictureParameterSet>;

    fn decode_slice_header<'a, F>(
        &self,
        nal: &[u8],
        rbsp: bool,
        get_matched_xps: F,
    ) -> VlcResult<HevcSliceSegmentHeader>
    where
        F: FnMut(u8) -> HevcMatchedXps<'a>;

    fn get_sps_vps_id(&self, sps: &HevcSequenceParameterSet) -> u8;
    fn get_pps_sps_id(&self, pps: &HevcPictureParameterSet) -> u8;
    fn get_slice_pps_id(&self, slice: &HevcSliceSegmentHeader) -> u8;
    fn get_slice_no_output_of_prior_pics_flag(&self, slice: &HevcSliceSegmentHeader) -> bool;

    fn get_xps_id(&self, nal: &[u8]) -> Option<u8>;
    fn get_sps_profile_tier_level(&self, sps: &HevcSequenceParameterSet) -> Option<(u8, u8)>;
    fn get_vlc_profile(&self, sps: &HevcSequenceParameterSet) -> VlcHevcProfile;
    fn get_picture_size(&self, sps: &HevcSequenceParameterSet) -> Option<HevcPictureSize>;
    fn get_frame_rate(
        &self,
        sps: &HevcSequenceParameterSet,
        vps: Option<&HevcVideoParameterSet>,
    ) -> Option<VlcRational>;
    fn get_aspect_ratio(&self, sps: &HevcSequenceParameterSet) -> Option<VlcRational>;
    fn get_chroma_luma(&self, sps: &HevcSequenceParameterSet) -> Option<HevcChromaLuma>;
    fn get_colorimetry(&self, sps: &HevcSequenceParameterSet) -> Option<HevcColorimetry>;
    fn get_dpb_values(&self, sps: &HevcSequenceParameterSet) -> HevcDpbValues;
    fn get_slice_type(&self, slice: &HevcSliceSegmentHeader) -> Option<HevcSliceType>;
    fn get_slice_pic_output(&self, slice: &HevcSliceSegmentHeader) -> bool;

    fn get_profile_level(&self, fmt: &HevcEsFormat) -> Option<HevcProfileLevel>;

    fn create_dcr(
        &self,
        params: &HevcDcrParams<'_>,
        nal_length_size: u8,
        completeness: bool,
    ) -> VlcResult<Vec<u8>>;

    fn hvcc_to_annexb_nal(&self, buf: &[u8]) -> Option<(Vec<u8>, u8)>;

    fn compute_picture_order_count(
        &self,
        sps: &HevcSequenceParameterSet,
        slice: &HevcSliceSegmentHeader,
        ctx: &mut HevcPocCtx,
    ) -> i32;

    fn decode_sei_pic_timing(
        &self,
        bs: &mut BitStream<'_>,
        sps: &HevcSequenceParameterSet,
    ) -> VlcResult<HevcSeiPicTiming>;

    fn decode_sei_recovery_point(&self, bs: &mut BitStream<'_>) -> Option<HevcSeiRecoveryPoint>;

    fn get_num_clock_ts(
        &self,
        sps: &HevcSequenceParameterSet,
        timing: Option<&HevcSeiPicTiming>,
    ) -> u8;

    fn frame_is_progressive(
        &self,
        sps: &HevcSequenceParameterSet,
        timing: Option<&HevcSeiPicTiming>,
    ) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hvcc_and_nal_header_helpers() {
        let mut hvcc = [0u8; HEVC_MIN_HVCC_SIZE];
        assert!(!hevc_is_hvcc(&hvcc)); // version == 0x00
        assert!(!hevc_is_hvcc(&hvcc[..HEVC_MIN_HVCC_SIZE - 1]));

        hvcc[0] = 0x01;
        hvcc[21] = 0xFF; // lengthSizeMinusOne == 3 => 4 bytes
        assert!(hevc_is_hvcc(&hvcc));
        assert_eq!(hevc_get_nal_length_size(&hvcc), Some(4));

        hvcc[21] = 0xFC; // lengthSizeMinusOne == 0 => 1 byte
        assert_eq!(hevc_get_nal_length_size(&hvcc), Some(1));
        assert_eq!(hevc_get_nal_length_size(&hvcc[..21]), None);

        // IDR_W_RADL (19 << 1 = 0x26), layer_id = 0x05 ((0x01 << 6) | (0x28 >> 3) => 0x00..0x28)
        let nal_hdr = [(19u8 << 1) | 0x01, 0b0010_1001];
        assert_eq!(hevc_get_nal_type(&nal_hdr), Some(HevcNalUnitType::IdrWRadl as u8));
        assert_eq!(hevc_get_nal_layer(&nal_hdr), Some(0x45));
        assert_eq!(hevc_get_nal_type(&[]), None);
        assert_eq!(hevc_get_nal_layer(&[0x26]), None);
    }

    #[test]
    fn test_profiles_and_intra_flag() {
        assert_eq!(
            VlcHevcProfile::Main10 as u32,
            HevcGeneralProfileIdc::Main10 as u32
        );
        assert_eq!(
            VlcHevcProfile::Main444_10 as u32,
            ((0x181u32) << 8) | (HevcGeneralProfileIdc::Rext as u32)
        );
        assert!(VlcHevcProfile::MainIntra.is_intra());
        assert!(vlc_hevc_profile_is_intra(VlcHevcProfile::Main444_12Intra));
        assert!(!VlcHevcProfile::Main444.is_intra());
        assert!(!VlcHevcProfile::Main.is_intra());
    }

    #[test]
    fn test_poc_ctx_and_irap_flags() {
        let mut ctx = HevcPocCtx {
            prev_tid0_pic_order_cnt: HevcPocPrevTid0 { lsb: 12, msb: 64 },
            handle_cra_as_bla_flag: true,
            first_picture: false,
        };
        hevc_poc_ctx_init(&mut ctx);
        assert_eq!(ctx.prev_tid0_pic_order_cnt, HevcPocPrevTid0 { lsb: 0, msb: 0 });
        assert!(ctx.first_picture);
        assert!(!ctx.handle_cra_as_bla_flag);

        assert!(hevc_nal_is_irap(HevcNalUnitType::BlaWLp as u8));
        assert!(hevc_nal_is_irap(HevcNalUnitType::Cra as u8));
        assert!(hevc_nal_is_irap(HevcNalUnitType::IrapVcl23 as u8));
        assert!(!hevc_nal_is_irap(HevcNalUnitType::TrailR as u8));
        assert!(!hevc_nal_is_irap(HevcNalUnitType::Vps as u8));

        assert!(hevc_get_irap_no_rasl_output_flag(HevcNalUnitType::IdrNLp as u8, &ctx));
        assert!(hevc_get_irap_no_rasl_output_flag(HevcNalUnitType::Cra as u8, &ctx));
        ctx.first_picture = false;
        assert!(!hevc_get_irap_no_rasl_output_flag(HevcNalUnitType::Cra as u8, &ctx));
        ctx.handle_cra_as_bla_flag = true;
        assert!(hevc_get_irap_no_rasl_output_flag(HevcNalUnitType::Cra as u8, &ctx));
    }

    #[test]
    fn test_bitstream_and_dcr_defaults() {
        let mut bs = BitStream::new(&[0b1011_0100, 0b0110_0001]);
        assert_eq!(bs.remaining_bits(), 16);
        assert_eq!(bs.read_bits(4), Some(0b1011));
        assert_eq!(bs.read_flag(), Some(false));
        assert_eq!(bs.read_bits(7), Some(0b100_0110));
        assert_eq!(bs.remaining_bits(), 4);
        assert_eq!(bs.read_bits(5), None);

        let params = HevcDcrParams::default();
        assert_eq!(params.vps.len(), HEVC_DCR_VPS_COUNT);
        assert_eq!(params.sps.len(), HEVC_DCR_SPS_COUNT);
        assert_eq!(params.pps.len(), HEVC_DCR_PPS_COUNT);
        assert_eq!(params.seipref.len(), HEVC_DCR_SEI_COUNT);
        assert_eq!(params.seisuff.len(), HEVC_DCR_SEI_COUNT);
    }
}
