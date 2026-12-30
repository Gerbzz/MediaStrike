//! Pure-Rust port of `videolan/vlc` `modules/packetizer/h266_nal.c`
//! (with associated public interface types from `modules/packetizer/h266_nal.h`
//! and shared helpers from `h26x_nal_common.h`, `hxxx_ep3b.h`, and `iso_color_tables.h`).
//!
//! Upstream provenance:
//!   Copyright © 2019 VideoLabs, VideoLAN and VLC Authors
//!   Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later).

#![allow(dead_code)]
#![allow(unused_imports)]

use crate::prelude::*;

// ============================================================================
// Constants (from h266_nal.h and h266_nal.c)
// ============================================================================

pub const H266_VPS_ID_MAX: u8 = 15;
pub const H266_SPS_ID_MAX: u8 = 15;
pub const H266_PPS_ID_MAX: u8 = 63;
pub const H266_MAX_NUM_VPS: usize = H266_VPS_ID_MAX as usize; // optional vps meant with id 0
pub const H266_MAX_NUM_SPS: usize = H266_SPS_ID_MAX as usize + 1;
pub const H266_MAX_NUM_PPS: usize = H266_PPS_ID_MAX as usize + 1;
pub const H266_MAX_NUM_SEI: usize = 16;

pub const H266_MIN_CONSTRAINT_BITS: usize = 71;
pub const H266_MAX_CONSTRAINT_ADDITIONAL_BITS: usize = 256;

pub const fn h266_constraint_bytes(bits: usize) -> usize {
    (bits + 7) / 8
}

pub const H266_MAX_CONSTRAINT_BYTES: usize =
    h266_constraint_bytes(H266_MIN_CONSTRAINT_BITS + H266_MAX_CONSTRAINT_ADDITIONAL_BITS);

pub const H266_MAX_NUH_LAYER_ID: u8 = 55; // values 56-63 are reserved
pub const H266_MAX_NUM_PTL_SUBLAYERS: usize = 7;
pub const H266_MAX_NUM_SUBLAYERS: usize = 1 + H266_MAX_NUM_PTL_SUBLAYERS;
pub const H266_MAX_NUM_SUB_PROFILES: usize = 256;

pub const H266_MAX_NUM_LAYER_OLSS: usize = 257;
pub const H266_MAX_NUM_DPB_PARAMS: usize = H266_MAX_NUM_LAYER_OLSS;
pub const H266_VPS_MAX_NUM_PTLS_MINUS1: usize = H266_MAX_NUM_LAYER_OLSS - 1;
pub const H266_DCI_MAX_NUM_PTLS_MINUS1: u8 = 14;
pub const H266_MAX_SLICE_PER_AU: u32 = 1000; // Level 6.3

// ISO/IEC 23001-8 constants needed by VUI defaults
pub const ISO_23001_8_CP_UNSPECIFIED: u8 = 2;
pub const ISO_23001_8_CP_EBU_3213: u8 = 22;
pub const ISO_23001_8_TC_UNSPECIFIED: u8 = 2;
pub const ISO_23001_8_MC_UNSPECIFIED: u8 = 2;

// ============================================================================
// Enums (from h266_nal.h and vlc_es.h)
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum H266GeneralProfileIdc {
    Main10 = 1,
    MultilayerMain10 = 17,
    Main10_444 = 33,
    MultilayerMain10_444 = 49,
    MainStillPicture = 64,
    MainStillPicture444 = 97,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum H266NalUnitType {
    #[default]
    Trail = 0,
    Stsa = 1,
    Radl = 2,
    Rasl = 3,
    RsvVcl4 = 4,
    RsvVcl5 = 5,
    RsvVcl6 = 6,
    IdrWRadl = 7,
    IdrNLp = 8,
    Cra = 9,
    Gdr = 10,
    RsvIrap11 = 11,
    Opi = 12,
    Dci = 13,
    Vps = 14,
    Sps = 15,
    Pps = 16,
    PrefixAps = 17,
    SuffixAps = 18,
    Ph = 19,
    Aud = 20,
    Eos = 21,
    Eob = 22,
    PrefixSei = 23,
    SuffixSei = 24,
    Fd = 25,
    RsvNvcl26 = 26,
    RsvNvcl27 = 27,
    Unspec28 = 28,
    Unspec29 = 29,
    Unspec30 = 30,
    Unspec31 = 31,
}

impl H266NalUnitType {
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::Trail),
            1 => Some(Self::Stsa),
            2 => Some(Self::Radl),
            3 => Some(Self::Rasl),
            4 => Some(Self::RsvVcl4),
            5 => Some(Self::RsvVcl5),
            6 => Some(Self::RsvVcl6),
            7 => Some(Self::IdrWRadl),
            8 => Some(Self::IdrNLp),
            9 => Some(Self::Cra),
            10 => Some(Self::Gdr),
            11 => Some(Self::RsvIrap11),
            12 => Some(Self::Opi),
            13 => Some(Self::Dci),
            14 => Some(Self::Vps),
            15 => Some(Self::Sps),
            16 => Some(Self::Pps),
            17 => Some(Self::PrefixAps),
            18 => Some(Self::SuffixAps),
            19 => Some(Self::Ph),
            20 => Some(Self::Aud),
            21 => Some(Self::Eos),
            22 => Some(Self::Eob),
            23 => Some(Self::PrefixSei),
            24 => Some(Self::SuffixSei),
            25 => Some(Self::Fd),
            26 => Some(Self::RsvNvcl26),
            27 => Some(Self::RsvNvcl27),
            28 => Some(Self::Unspec28),
            29 => Some(Self::Unspec29),
            30 => Some(Self::Unspec30),
            31 => Some(Self::Unspec31),
            _ => None,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum H266SliceType {
    #[default]
    Unk = -1,
    B = 0,
    P = 1,
    I = 2,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601_525;
    pub const SMPTE_240: Self = Self::Bt601_525;
    pub const SMPTE_RP145: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

// ============================================================================
// Inline / Shared Helper Functions (h266_nal.h, h26x_nal_common.h, iso_color_tables.h)
// ============================================================================

#[inline]
pub fn h266_get_nal_type(buf: &[u8]) -> Option<H266NalUnitType> {
    if buf.len() < 2 {
        return None;
    }
    H266NalUnitType::from_u8(buf[1] >> 3)
}

#[inline]
pub fn h266_get_nal_layer(buf: &[u8]) -> Option<u8> {
    buf.first().map(|&b| b & 0x3f)
}

#[inline]
pub fn h266_is_vvcc(buf: &[u8]) -> bool {
    !buf.is_empty() && (buf[0] & 0xF8) == 0xF8
}

#[inline]
pub fn vlc_log2(mut v: u32) -> u32 {
    const VLC_LOG2_TABLE: [u32; 16] = [0, 0, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3];
    let mut n = 0u32;
    if (v & 0xffff_0000) != 0 {
        v >>= 16;
        n += 16;
    }
    if (v & 0xff00) != 0 {
        v >>= 8;
        n += 8;
    }
    if (v & 0xf0) != 0 {
        v >>= 4;
        n += 4;
    }
    n + VLC_LOG2_TABLE[v as usize]
}

pub fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    const TABLE: [VideoColorPrimaries; 13] = [
        VideoColorPrimaries::Undef,     // 0
        VideoColorPrimaries::Bt709,     // 1 BT.709
        VideoColorPrimaries::Undef,     // 2 Unspecified
        VideoColorPrimaries::Undef,     // 3 Reserved
        VideoColorPrimaries::Fcc1953,   // 4 BT.470 M
        VideoColorPrimaries::Bt601_625, // 5 BT.470 BG
        VideoColorPrimaries::Bt601_525, // 6 BT.601
        VideoColorPrimaries::Bt601_525, // 7 SMPTE 240
        VideoColorPrimaries::Undef,     // 8 Generic film
        VideoColorPrimaries::Bt2020,    // 9 BT.2020
        VideoColorPrimaries::Undef,     // 10 XYZ
        VideoColorPrimaries::Undef,     // 11 SMPTE 431
        VideoColorPrimaries::DciP3,     // 12 SMPTE 432
    ];
    if v == ISO_23001_8_CP_EBU_3213 {
        return VideoColorPrimaries::EBU_3213;
    }
    TABLE.get(v as usize).copied().unwrap_or(VideoColorPrimaries::Undef)
}

pub fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    const TABLE: [VideoTransferFunc; 19] = [
        VideoTransferFunc::Undef,       // 0 Reserved
        VideoTransferFunc::Bt709,       // 1 BT.709
        VideoTransferFunc::Undef,       // 2 Unspecified
        VideoTransferFunc::Undef,       // 3 Reserved
        VideoTransferFunc::Bt470M,      // 4 BT.470 M
        VideoTransferFunc::Bt470Bg,     // 5 BT.470 BG
        VideoTransferFunc::Bt709,       // 6 BT.601
        VideoTransferFunc::Smpte240,    // 7 SMPTE 240
        VideoTransferFunc::Linear,      // 8 Linear
        VideoTransferFunc::Undef,       // 9 Log 100
        VideoTransferFunc::Undef,       // 10 Log 100 Sqrt10
        VideoTransferFunc::Undef,       // 11 IEC 61966
        VideoTransferFunc::Undef,       // 12 BT.1361
        VideoTransferFunc::Srgb,        // 13 sRGB
        VideoTransferFunc::Bt709,       // 14 BT.2020 10-bit
        VideoTransferFunc::Bt709,       // 15 BT.2020 12-bit
        VideoTransferFunc::SmpteSt2084, // 16 SMPTE 2084
        VideoTransferFunc::Undef,       // 17 SMPTE 428
        VideoTransferFunc::Hlg,         // 18 HLG
    ];
    TABLE.get(v as usize).copied().unwrap_or(VideoTransferFunc::Undef)
}

pub fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    const TABLE: [VideoColorSpace; 15] = [
        VideoColorSpace::Undef,  // 0 Identity
        VideoColorSpace::Bt709,  // 1 BT.709
        VideoColorSpace::Undef,  // 2 Unspecified
        VideoColorSpace::Undef,  // 3 Reserved
        VideoColorSpace::Undef,  // 4 FCC
        VideoColorSpace::Bt601,  // 5 BT.470 BG
        VideoColorSpace::Bt601,  // 6 BT.601
        VideoColorSpace::Undef,  // 7 SMPTE 240
        VideoColorSpace::Undef,  // 8 SMPTE YCgCo
        VideoColorSpace::Bt2020, // 9 BT.2020 NCL
        VideoColorSpace::Bt2020, // 10 BT.2020 CL
        VideoColorSpace::Undef,  // 11 SMPTE 2085
        VideoColorSpace::Undef,  // 12 Chromat NCL
        VideoColorSpace::Undef,  // 13 Chromat CL
        VideoColorSpace::Undef,  // 14 ICtCp
    ];
    TABLE.get(v as usize).copied().unwrap_or(VideoColorSpace::Undef)
}

// ============================================================================
// Data Structures
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H26xConfWindow {
    pub left_offset: u32,
    pub right_offset: u32,
    pub top_offset: u32,
    pub bottom_offset: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H26xAspectRatio {
    pub aspect_ratio_idc: u8,
    pub sar_width: u16,
    pub sar_height: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H26xColourDescription {
    pub colour_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coeffs: u8,
    pub full_range_flag: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct H266ConstraintsInfo {
    pub gci_present: u8,
    pub gci_num_additional_bits: u8,
    pub constraint_bytes: [u8; H266_MAX_CONSTRAINT_BYTES],
}

impl Default for H266ConstraintsInfo {
    fn default() -> Self {
        Self {
            gci_present: 0,
            gci_num_additional_bits: 0,
            constraint_bytes: [0; H266_MAX_CONSTRAINT_BYTES],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct H266ProfileTierLevel {
    pub general_profile_idc: u8,
    pub general_tier_flag: u8,
    pub general_level_idc: u8,
    pub ptl_frame_only_constraint_flag: u8,
    pub ptl_multilayer_enabled_flag: u8,
    pub ptl_sublayer_level_present_flag: [u8; H266_MAX_NUM_PTL_SUBLAYERS],
    pub ptl_sublayer_level_idc: [u8; H266_MAX_NUM_PTL_SUBLAYERS],
    pub ptl_num_sub_profiles: u8,
    pub ptl_general_sub_profile_idc: [u32; H266_MAX_NUM_SUB_PROFILES],
    pub constraints_info: H266ConstraintsInfo,
}

impl Default for H266ProfileTierLevel {
    fn default() -> Self {
        Self {
            general_profile_idc: 0,
            general_tier_flag: 0,
            general_level_idc: 0,
            ptl_frame_only_constraint_flag: 0,
            ptl_multilayer_enabled_flag: 0,
            ptl_sublayer_level_present_flag: [0; H266_MAX_NUM_PTL_SUBLAYERS],
            ptl_sublayer_level_idc: [0; H266_MAX_NUM_PTL_SUBLAYERS],
            ptl_num_sub_profiles: 0,
            ptl_general_sub_profile_idc: [0; H266_MAX_NUM_SUB_PROFILES],
            constraints_info: H266ConstraintsInfo::default(),
        }
    }
}

#[inline]
pub fn h266_gci_num_constraint_bytes(ptl: &H266ProfileTierLevel) -> u8 {
    if ptl.constraints_info.gci_present == 0 {
        return 0;
    }
    h266_constraint_bytes(
        H266_MIN_CONSTRAINT_BITS + ptl.constraints_info.gci_num_additional_bits as usize,
    ) as u8
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H266GeneralHrdParameters {
    pub num_units_in_tick: u32,
    pub time_scale: u32,
    pub general_nal_hrd_params_present_flag: u8,
    pub general_vcl_hrd_params_present_flag: u8,
    pub general_du_hrd_params_present_flag: u8,
    pub hrd_cpb_cnt_minus1: u32,
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct H266DpbParameters {
    pub dpb_max_dec_pic_buffering_minus1: u32,
    pub dpb_max_num_reorder_pics: u32,
    pub dpb_max_latency_increase_plus1: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H266ChromaLocInfo {
    pub sample_loc_type_frame: u32,
    pub sample_loc_type_top_field: u32,
    pub sample_loc_type_bottom_field: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H266VuiParameters {
    pub progressive_source_flag: u8,
    pub interlaced_source_flag: u8,

    pub aspect_ratio_info_present_flag: u8,
    pub aspect_ratio_constant_flag: u8,
    pub ar: H26xAspectRatio,
    pub overscan_info_present_flag: u8,
    pub overscan_appropriate_flag: u8,

    pub colour_description_present_flag: u8,
    pub colour: H26xColourDescription,

    pub chroma_loc_info_present_flag: u8,
    pub chroma: H266ChromaLocInfo,
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct H266VpsPtEntry {
    pub present_flag: u8,
    pub max_temporal_id: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct H266VideoParameterSet {
    pub vps_video_parameter_set_id: u8,
    pub vps_max_layers_minus1: u8,
    pub vps_max_sub_layers_minus1: u8,
    pub vps_default_ptl_dpb_hrd_max_tid_flag: u8,
    pub vps_all_independent_layers_flag: u8,
    pub vps_num_output_layer_sets_minus2: u8,
    pub vps_each_layer_is_an_ols_flag: u8,

    pub vps_num_ptls_minus1: u8,
    pub vps_pt: Vec<H266VpsPtEntry>,

    pub vps_num_dpb_params_minus1: u32,
    pub dpb_parameters: Vec<[H266DpbParameters; H266_MAX_NUM_PTL_SUBLAYERS]>,

    pub profile_tier_level: Vec<H266ProfileTierLevel>,
    pub general_hrd_parameters: H266GeneralHrdParameters,
}

impl Default for H266VideoParameterSet {
    fn default() -> Self {
        Self {
            vps_video_parameter_set_id: 0,
            vps_max_layers_minus1: 0,
            vps_max_sub_layers_minus1: 0,
            vps_default_ptl_dpb_hrd_max_tid_flag: 0,
            vps_all_independent_layers_flag: 0,
            vps_num_output_layer_sets_minus2: 0,
            vps_each_layer_is_an_ols_flag: 0,
            vps_num_ptls_minus1: 0,
            vps_pt: vec![H266VpsPtEntry::default(); H266_VPS_MAX_NUM_PTLS_MINUS1 + 1],
            vps_num_dpb_params_minus1: 0,
            dpb_parameters: vec![
                [H266DpbParameters::default(); H266_MAX_NUM_PTL_SUBLAYERS];
                H266_MAX_NUM_DPB_PARAMS
            ],
            profile_tier_level: vec![
                H266ProfileTierLevel::default();
                H266_VPS_MAX_NUM_PTLS_MINUS1 + 1
            ],
            general_hrd_parameters: H266GeneralHrdParameters::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H266SequenceParameterSet {
    pub sps_decoding_parameter_set_id: u8,
    pub sps_video_parameter_set_id: u8,
    pub sps_max_sublayers_minus1: u8,
    pub profile_tier_level: [H266ProfileTierLevel; H266_MAX_NUM_PTL_SUBLAYERS],

    pub sps_num_extra_ph_bits: u8,

    pub chroma_format_idc: u8,
    pub sps_ptl_dpb_hrd_params_present_flag: u8,
    pub pic_width_max_in_luma_samples: u32,
    pub pic_height_max_in_luma_samples: u32,

    pub sps_conformance_window_flag: u8,
    pub conf_win: H26xConfWindow,

    pub sps_bitdepth_minus8: u32,
    pub sps_log2_max_pic_order_cnt_lsb_minus4: u8,
    pub sps_poc_msb_cycle_flag: u8,
    pub sps_poc_msb_cycle_len_minus1: u32,

    pub dpb_parameters: [H266DpbParameters; H266_MAX_NUM_PTL_SUBLAYERS],

    pub general_hrd_parameters: H266GeneralHrdParameters,
    pub hrd_parameters_present_flag: u8,

    pub sps_weighted_pred_flag: u8,
    pub sps_weighted_bipred_flag: u8,

    pub sps_long_term_ref_pics_flag: u8,
    pub sps_inter_layer_prediction_enabled_flag: u8,

    pub vui_parameters_present_flag: u8,
    pub vui: H266VuiParameters,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H266PictureParameterSet {
    pub pps_pic_parameter_set_id: u8,
    pub pps_seq_parameter_set_id: u8,
    pub pps_pic_width_in_luma_samples: u32,
    pub pps_pic_heigth_in_luma_samples: u32,
    pub pps_conformance_window_flag: u8,
    pub conf_win: H26xConfWindow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct H266DecodingCapabilityInformation {
    pub dci_num_ptls_minus1: u8,
    pub profile_tier_level: [H266ProfileTierLevel; H266_DCI_MAX_NUM_PTLS_MINUS1 as usize + 1],
}

impl Default for H266DecodingCapabilityInformation {
    fn default() -> Self {
        Self {
            dci_num_ptls_minus1: 0,
            profile_tier_level: std::array::from_fn(|_| H266ProfileTierLevel::default()),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H266PictureHeader {
    pub nal_type: H266NalUnitType,
    pub nuh_temporal_id_plus1: u8,
    pub ph_gdr_or_irap_pic_flag: u8,
    pub ph_gdr_pic_flag: u8,
    pub ph_inter_slice_allowed_flag: u8,
    pub ph_intra_slice_allowed_flag: u8,
    pub ph_non_ref_pic_flag: u8,
    pub ph_pic_parameter_set_id: u32,
    pub ph_pic_order_cnt_lsb: u32,
    pub ph_recovery_poc_cnt: u32,
    pub ph_poc_msb_cycle_present_flag: u8,
    pub ph_poc_msb_cycle_val: u32,
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct H266PocPair {
    pub lsb: i32,
    pub msb: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct H266PocCtx {
    pub prev_tid0_pic_order_cnt: H266PocPair,
    pub handle_cra_as_clvs_start_flag: bool,
    pub first_picture: bool, // Must be set on start or on NAL_EOS
}

impl Default for H266PocCtx {
    fn default() -> Self {
        Self {
            prev_tid0_pic_order_cnt: H266PocPair::default(),
            handle_cra_as_clvs_start_flag: false,
            first_picture: true,
        }
    }
}

impl H266PocCtx {
    pub fn init(&mut self) {
        self.prev_tid0_pic_order_cnt = H266PocPair::default();
        self.first_picture = true;
        self.handle_cra_as_clvs_start_flag = false;
    }
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct H266PictureSize {
    pub ox: u32,
    pub oy: u32,
    pub w: u32,
    pub h: u32,
    pub vw: u32,
    pub vh: u32,
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct H266Colorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub colorspace: VideoColorSpace,
    pub full_range: VideoColorRange,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H266DcrValues {
    pub nal_length_size: u8,
    pub ptl_present_flag: u8,
    pub ols_idx: u16,
    pub num_sublayers: u8,
    pub constant_frame_rate: u8,
    pub chroma_format_idc: u8,
    pub bit_depth_minus8: u8,
    pub ptl: H266ProfileTierLevel,
    pub max_picture_width: u16,
    pub max_picture_height: u16,
    pub avg_frame_rate: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H266DcrParams {
    pub vps: Vec<Vec<u8>>,
    pub sps: Vec<Vec<u8>>,
    pub pps: Vec<Vec<u8>>,
    pub seipref: Vec<Vec<u8>>,
    pub seisuff: Vec<Vec<u8>>,
    pub dci: Option<Vec<u8>>,
    pub opi: Option<Vec<u8>>,
    pub values: Option<H266DcrValues>,
}

pub struct H266MatchedXps<'a> {
    pub pps: Option<&'a H266PictureParameterSet>,
    pub sps: Option<&'a H266SequenceParameterSet>,
    pub vps: Option<&'a H266VideoParameterSet>,
}

// ============================================================================
// Safe Pure-Rust Bitstream Reader & Writer (vlc_bits.h + hxxx_ep3b.h)
// ============================================================================

struct BitReader<'a> {
    buf: &'a [u8],
    started: bool,
    pos: usize,
    left: u8,
    error: bool,
    ep3b: bool,
    prev_zeros: u32,
    byte_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(buf: &'a [u8], ep3b: bool) -> Self {
        Self {
            buf,
            started: false,
            pos: 0,
            left: 0,
            error: false,
            ep3b,
            prev_zeros: 0,
            byte_pos: 0,
        }
    }

    fn byte_forward(&mut self, count: usize) -> usize {
        if !self.started {
            self.started = true;
            self.pos = 0;
            if self.ep3b {
                self.byte_pos = 1;
            }
            return 1;
        }
        if self.pos >= self.buf.len() {
            return 0;
        }
        if !self.ep3b {
            let avail = self.buf.len() - self.pos;
            let step = count.min(avail);
            self.pos += step;
            return step;
        }
        // hxxx_ep3b_to_rbsp
        for _ in 0..count {
            self.pos += 1;
            if self.pos >= self.buf.len() {
                self.pos = self.buf.len();
                self.byte_pos += count;
                return count;
            }
            let b = self.buf[self.pos];
            self.prev_zeros = (self.prev_zeros << 1) | u32::from(b == 0);
            if b == 0x03 && (self.pos + 1) != self.buf.len() && (self.prev_zeros & 0x06) == 0x06 {
                self.pos += 1;
                let nb = self.buf[self.pos];
                self.prev_zeros = u32::from(nb == 0);
            }
        }
        self.byte_pos += count;
        count
    }

    fn refill(&mut self) -> i32 {
        if self.left == 0 {
            if self.byte_forward(1) != 1 {
                return -1;
            }
            if self.pos < self.buf.len() {
                self.left = 8;
            }
        }
        if self.left > 0 { 0 } else { 1 }
    }

    fn error(&self) -> bool {
        self.error
    }

    fn eof(&mut self) -> bool {
        self.refill() != 0
    }

    fn aligned(&self) -> bool {
        self.left % 8 == 0
    }

    fn align(&mut self) {
        if self.left % 8 != 0 {
            self.left = 0;
        }
    }

    fn pos_bits(&self) -> usize {
        let bp = if self.ep3b {
            self.byte_pos
        } else if self.started {
            if self.pos < self.buf.len() {
                self.pos + 1
            } else {
                self.pos
            }
        } else {
            0
        };
        (8 * bp).saturating_sub(self.left as usize)
    }

    fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        if self.refill() != 0 {
            self.error = true;
            return;
        }
        if count > self.left as usize {
            count -= self.left as usize;
            self.left = 0;
            let bytes = count / 8;
            if bytes != 0 && self.byte_forward(bytes) != bytes {
                self.error = true;
                return;
            }
            let rem = count % 8;
            if rem > 0 {
                if self.refill() == 0 {
                    self.left = 8 - rem as u8;
                } else {
                    self.error = true;
                }
            }
        } else {
            self.left -= count as u8;
        }
    }

    fn read(&mut self, count: u8) -> u32 {
        let mut i_count = count;
        let mut i_drop = 0u8;
        let mut result = 0u32;

        if i_count > 32 {
            i_drop = i_count - 32;
            i_count = 32;
        }

        while i_count > 0 {
            if self.refill() != 0 {
                self.error = true;
                break;
            }
            let cur = self.buf[self.pos] as u32;
            if self.left > i_count {
                let mask = (1u32 << i_count) - 1;
                let shr = self.left - i_count;
                result |= (cur >> shr) & mask;
                self.left -= i_count;
                break;
            } else {
                let mask = ((1u64 << self.left) - 1) as u32;
                let shr = i_count - self.left;
                if shr >= 32 {
                    result = 0;
                } else {
                    result |= (cur & mask) << shr;
                }
                i_count -= self.left;
                self.left = 0;
            }
        }

        if i_drop > 0 {
            self.skip(i_drop as usize);
        }
        result
    }

    fn read1(&mut self) -> u32 {
        if self.refill() != 0 {
            self.error = true;
            return 0;
        }
        self.left -= 1;
        ((self.buf[self.pos] >> self.left) & 0x01) as u32
    }

    fn read_ue(&mut self) -> u32 {
        let mut i = 0u8;
        while !self.error && self.read1() == 0 && self.pos < self.buf.len() && i < 31 {
            i += 1;
        }
        let suffix = self.read(i);
        ((1u32 << i) - 1).wrapping_add(suffix)
    }

    fn read_se(&mut self) -> i32 {
        let val = self.read_ue();
        if (val & 0x01) != 0 {
            ((val >> 1) + 1) as i32
        } else {
            ((val >> 1) as i32).wrapping_neg()
        }
    }
}

struct BitWriter<'a> {
    buf: &'a mut [u8],
    started: bool,
    pos: usize,
    left: u8,
    error: bool,
}

impl<'a> BitWriter<'a> {
    fn new(buf: &'a mut [u8]) -> Self {
        Self {
            buf,
            started: false,
            pos: 0,
            left: 0,
            error: false,
        }
    }

    fn aligned(&self) -> bool {
        self.left % 8 == 0
    }

    fn write(&mut self, mut count: u8, bits: u32) {
        while count > 0 {
            if self.left == 0 {
                if !self.started {
                    self.started = true;
                    self.pos = 0;
                } else if self.pos < self.buf.len() {
                    self.pos += 1;
                }
                if self.pos < self.buf.len() {
                    self.left = 8;
                } else {
                    self.error = true;
                    break;
                }
            }
            count -= 1;
            let shift = self.left - 1;
            if ((bits >> count) & 0x01) != 0 {
                self.buf[self.pos] |= 1 << shift;
            } else {
                self.buf[self.pos] &= !(1 << shift);
            }
            self.left -= 1;
        }
    }
}

// ============================================================================
// Internal RBSP Parsing Functions
// ============================================================================

fn h266_parse_general_constraint_info(
    bs: &mut BitReader<'_>,
    ptl: &mut H266ProfileTierLevel,
) -> bool {
    ptl.constraints_info.gci_present = bs.read1() as u8;
    if ptl.constraints_info.gci_present != 0 {
        for i in 0..8 {
            ptl.constraints_info.constraint_bytes[i] = bs.read(8) as u8;
        }
        ptl.constraints_info.constraint_bytes[8] = bs.read(7) as u8;
        let mut gci_num_additional_bits = bs.read(8) as u8;
        if gci_num_additional_bits > 5 {
            bs.skip(6);
            gci_num_additional_bits -= 6;
        }
        bs.skip(gci_num_additional_bits as usize);
    }

    bs.align();
    !bs.error()
}

fn h266_parse_profile_tier_level(
    bs: &mut BitReader<'_>,
    profile_tier_present_flag: u8,
    max_num_sub_layers_minus1: u8,
    p: &mut H266ProfileTierLevel,
) -> bool {
    if max_num_sub_layers_minus1 as usize >= H266_MAX_NUM_PTL_SUBLAYERS {
        return false;
    }

    if profile_tier_present_flag != 0 {
        p.general_profile_idc = bs.read(7) as u8;
        p.general_tier_flag = bs.read1() as u8;
    }
    p.general_level_idc = bs.read(8) as u8;
    p.ptl_frame_only_constraint_flag = bs.read(1) as u8;
    p.ptl_multilayer_enabled_flag = bs.read(1) as u8;

    if profile_tier_present_flag != 0 && !h266_parse_general_constraint_info(bs, p) {
        return false;
    }

    for i in 0..max_num_sub_layers_minus1 as usize {
        p.ptl_sublayer_level_present_flag[i] = bs.read1() as u8;
    }

    bs.align();

    for i in 0..max_num_sub_layers_minus1 as usize {
        if p.ptl_sublayer_level_present_flag[i] != 0 {
            p.ptl_sublayer_level_idc[i] = bs.read(8) as u8;
        }
    }

    if profile_tier_present_flag != 0 {
        p.ptl_num_sub_profiles = bs.read(8) as u8;
        for i in 0..p.ptl_num_sub_profiles as usize {
            p.ptl_general_sub_profile_idc[i] = bs.read(32);
        }
    }

    !bs.error()
}

fn h266_parse_general_hrd_parameters(
    bs: &mut BitReader<'_>,
    hrd: &mut H266GeneralHrdParameters,
) -> bool {
    hrd.num_units_in_tick = bs.read(32);
    hrd.time_scale = bs.read(32);
    hrd.general_nal_hrd_params_present_flag = bs.read1() as u8;
    hrd.general_vcl_hrd_params_present_flag = bs.read1() as u8;
    if hrd.general_nal_hrd_params_present_flag != 0 || hrd.general_vcl_hrd_params_present_flag != 0
    {
        bs.skip(1);
        hrd.general_du_hrd_params_present_flag = bs.read1() as u8;
        if hrd.general_du_hrd_params_present_flag != 0 {
            bs.skip(8);
        }
        bs.skip(4);
        bs.skip(4);
        if hrd.general_nal_hrd_params_present_flag != 0 {
            bs.skip(4);
        }
        hrd.hrd_cpb_cnt_minus1 = bs.read_ue();
        if hrd.hrd_cpb_cnt_minus1 > 31 {
            return false;
        }
    }
    !bs.error()
}

fn h266_parse_sublayer_hrd_parameters(
    bs: &mut BitReader<'_>,
    hrd: &H266GeneralHrdParameters,
) -> bool {
    for _j in 0..=hrd.hrd_cpb_cnt_minus1 {
        bs.read_ue();
        bs.read_ue();
        if hrd.general_du_hrd_params_present_flag != 0 {
            bs.read_ue();
            bs.read_ue();
        }
        bs.skip(1);
    }
    !bs.error()
}

fn h266_parse_ols_timing_hrd_parameters(
    bs: &mut BitReader<'_>,
    first_sub_layer: u32,
    max_sub_layers_val: u32,
    hrd: &H266GeneralHrdParameters,
) -> bool {
    for _i in first_sub_layer..=max_sub_layers_val {
        let mut fixed_pic_rate_within_cvs_flag = 0u32;
        if bs.read1() == 0 {
            // fixed_pic_rate_general_flag
            fixed_pic_rate_within_cvs_flag = bs.read1();
        }
        if fixed_pic_rate_within_cvs_flag != 0 {
            bs.read_ue();
        } else if (hrd.general_nal_hrd_params_present_flag != 0
            || hrd.general_vcl_hrd_params_present_flag != 0)
            && hrd.hrd_cpb_cnt_minus1 == 0
        {
            bs.skip(1);
        }
        if hrd.general_nal_hrd_params_present_flag != 0 {
            h266_parse_sublayer_hrd_parameters(bs, hrd);
        }
        if hrd.general_vcl_hrd_params_present_flag != 0 {
            h266_parse_sublayer_hrd_parameters(bs, hrd);
        }
    }
    !bs.error()
}

fn h266_parse_dpb_parameters(
    bs: &mut BitReader<'_>,
    sps_max_sublayers_minus1: u8,
    sublayer_info_flag: u8,
    p: &mut [H266DpbParameters; H266_MAX_NUM_PTL_SUBLAYERS],
) -> bool {
    let start = if sublayer_info_flag != 0 {
        0
    } else {
        sps_max_sublayers_minus1 as usize
    };
    for slot in &mut p[start..=sps_max_sublayers_minus1 as usize] {
        slot.dpb_max_dec_pic_buffering_minus1 = bs.read_ue();
        slot.dpb_max_num_reorder_pics = bs.read_ue();
        slot.dpb_max_latency_increase_plus1 = bs.read_ue();
    }
    !bs.error()
}

fn h266_parse_vui_parameters(
    bs: &mut BitReader<'_>,
    _payload_size: u32,
    vui: &mut H266VuiParameters,
) -> bool {
    vui.progressive_source_flag = bs.read1() as u8;
    vui.interlaced_source_flag = bs.read1() as u8;
    bs.skip(2);
    vui.aspect_ratio_info_present_flag = bs.read1() as u8;
    if vui.aspect_ratio_info_present_flag != 0 {
        vui.aspect_ratio_constant_flag = bs.read1() as u8;
        vui.ar.aspect_ratio_idc = bs.read(8) as u8;
        if vui.ar.aspect_ratio_idc == 255 {
            vui.ar.sar_width = bs.read(16) as u16;
            vui.ar.sar_height = bs.read(16) as u16;
        }
    }
    vui.overscan_info_present_flag = bs.read1() as u8;
    if vui.overscan_info_present_flag != 0 {
        vui.overscan_appropriate_flag = bs.read1() as u8;
    }
    vui.colour_description_present_flag = bs.read1() as u8;
    if vui.colour_description_present_flag != 0 {
        vui.colour.colour_primaries = bs.read(8) as u8;
        vui.colour.transfer_characteristics = bs.read(8) as u8;
        vui.colour.matrix_coeffs = bs.read(8) as u8;
        vui.colour.full_range_flag = bs.read1() as u8;
    } else {
        vui.colour.colour_primaries = ISO_23001_8_CP_UNSPECIFIED;
        vui.colour.transfer_characteristics = ISO_23001_8_TC_UNSPECIFIED;
        vui.colour.matrix_coeffs = ISO_23001_8_MC_UNSPECIFIED;
    }
    vui.chroma_loc_info_present_flag = bs.read1() as u8;
    if vui.chroma_loc_info_present_flag != 0 {
        if vui.progressive_source_flag != 0 && vui.interlaced_source_flag == 0 {
            vui.chroma.sample_loc_type_frame = bs.read_ue();
        } else {
            vui.chroma.sample_loc_type_top_field = bs.read_ue();
            vui.chroma.sample_loc_type_bottom_field = bs.read_ue();
        }
    }
    !bs.error()
}

fn h266_parse_video_parameter_set_rbsp(
    bs: &mut BitReader<'_>,
    vps: &mut H266VideoParameterSet,
) -> bool {
    vps.vps_video_parameter_set_id = bs.read(4) as u8;
    if vps.vps_video_parameter_set_id == 0 {
        return false;
    }
    vps.vps_max_layers_minus1 = bs.read(6) as u8;
    vps.vps_max_sub_layers_minus1 = bs.read(3) as u8;
    if vps.vps_max_sub_layers_minus1 as usize >= H266_MAX_NUM_PTL_SUBLAYERS {
        return false;
    }
    if vps.vps_max_layers_minus1 != 0 {
        if vps.vps_max_sub_layers_minus1 != 0 {
            vps.vps_default_ptl_dpb_hrd_max_tid_flag = bs.read1() as u8;
        }
        vps.vps_all_independent_layers_flag = bs.read1() as u8;
    }
    for i in 0..=vps.vps_max_layers_minus1 {
        bs.skip(6);
        if i > 0 && vps.vps_all_independent_layers_flag == 0 && bs.read1() == 0 {
            let vps_max_tid_ref_present_flag = bs.read1();
            for _j in 0..i {
                if bs.read1() != 0 && vps_max_tid_ref_present_flag != 0 {
                    bs.skip(3);
                }
            }
        }
    }

    let mut vps_ols_mode_idc = 0u8;
    if vps.vps_max_layers_minus1 != 0 {
        if vps.vps_all_independent_layers_flag != 0 {
            vps.vps_each_layer_is_an_ols_flag = bs.read1() as u8;
        }
        if vps.vps_each_layer_is_an_ols_flag == 0 && vps.vps_all_independent_layers_flag == 0 {
            vps_ols_mode_idc = bs.read(2) as u8;
            if vps_ols_mode_idc == 2 {
                vps.vps_num_output_layer_sets_minus2 = bs.read(8) as u8;
                for _i in 1..=(vps.vps_num_output_layer_sets_minus2 as usize + 1) {
                    bs.skip(1 + vps.vps_max_layers_minus1 as usize);
                }
            }
        }
        vps.vps_num_ptls_minus1 = bs.read(8) as u8;
    }

    for i in 0..=vps.vps_num_ptls_minus1 as usize {
        vps.vps_pt[i].present_flag = if i > 0 { bs.read1() as u8 } else { 1 };
        if vps.vps_default_ptl_dpb_hrd_max_tid_flag == 0 {
            vps.vps_pt[i].max_temporal_id = bs.read(3) as u8;
        }
    }

    bs.align();

    for i in 0..=vps.vps_num_ptls_minus1 as usize {
        if !h266_parse_profile_tier_level(
            bs,
            vps.vps_pt[i].present_flag,
            vps.vps_pt[i].max_temporal_id,
            &mut vps.profile_tier_level[i],
        ) {
            return false;
        }
    }

    let ols_mode_idc = if vps.vps_each_layer_is_an_ols_flag != 0 {
        4
    } else {
        vps_ols_mode_idc
    };
    let total_num_olss: u32 = if ols_mode_idc == 2 {
        vps.vps_num_output_layer_sets_minus2 as u32 + 2
    } else {
        vps.vps_max_layers_minus1 as u32 + 1
    };

    for _i in 0..total_num_olss {
        if vps.vps_num_ptls_minus1 != 0 && (vps.vps_num_ptls_minus1 as u32 + 1) != total_num_olss {
            bs.skip(8); // vps_ols_ptl_idx
        }
    }

    if vps.vps_each_layer_is_an_ols_flag == 0 {
        vps.vps_num_dpb_params_minus1 = bs.read_ue();
        if vps.vps_num_dpb_params_minus1 >= (H266_MAX_NUM_DPB_PARAMS - 1) as u32 {
            return false;
        }
        let mut vps_sublayer_dpb_params_present_flag = 0u8;
        if vps.vps_num_dpb_params_minus1 != 0 {
            vps_sublayer_dpb_params_present_flag = bs.read1() as u8;
        }
        let vps_num_dpb_params = if vps.vps_each_layer_is_an_ols_flag != 0 {
            0
        } else {
            vps.vps_num_dpb_params_minus1 as usize + 1
        };
        for i in 0..vps_num_dpb_params {
            let mut vps_dpb_max_tid = vps.vps_max_sub_layers_minus1;
            if vps.vps_default_ptl_dpb_hrd_max_tid_flag == 0 {
                vps_dpb_max_tid = bs.read(3) as u8;
            }
            if vps_dpb_max_tid > vps.vps_max_sub_layers_minus1 {
                return false;
            }
            if !h266_parse_dpb_parameters(
                bs,
                vps_dpb_max_tid,
                vps_sublayer_dpb_params_present_flag,
                &mut vps.dpb_parameters[i],
            ) {
                return false;
            }
        }
    }

    !bs.error()
}

fn h266_parse_pic_reflist(
    bs: &mut BitReader<'_>,
    sps_num_ref_pic_lists: u32,
    _list_idx: u8,
    rpls_idx: u32,
    sps: &H266SequenceParameterSet,
) -> bool {
    let numentries = bs.read_ue();
    if numentries > 16 + 13 {
        // A.4.2 worst case MaxDpbSize = 2 * maxDpbPicBuf(8)
        return false;
    }
    let mut ltrp_in_header_flag = 0u8;
    if sps.sps_long_term_ref_pics_flag != 0 && rpls_idx < sps_num_ref_pic_lists && numentries != 0 {
        ltrp_in_header_flag = bs.read1() as u8;
    }

    for i in 0..numentries {
        let mut inter_layer_ref_pic_flag = 0u8;
        if sps.sps_inter_layer_prediction_enabled_flag != 0 {
            inter_layer_ref_pic_flag = bs.read1() as u8;
        }
        if inter_layer_ref_pic_flag == 0 {
            let mut st_ref_pic_flag = 1u8;
            if sps.sps_long_term_ref_pics_flag != 0 {
                st_ref_pic_flag = bs.read1() as u8;
            }
            if st_ref_pic_flag != 0 {
                let abs_delta_poc_st = bs.read_ue();
                if abs_delta_poc_st > (1 << 15) - 1 {
                    return false;
                }
                let mut abs_delta_poc_st_val = abs_delta_poc_st;
                if i == 0 || (sps.sps_weighted_pred_flag == 0 && sps.sps_weighted_bipred_flag == 0) {
                    abs_delta_poc_st_val += 1;
                }
                if abs_delta_poc_st_val > 0 {
                    bs.skip(1);
                }
            } else if ltrp_in_header_flag == 0 {
                bs.skip(sps.sps_log2_max_pic_order_cnt_lsb_minus4 as usize + 4);
            }
        } else {
            bs.read_ue(); // ilrp_idx
        }
    }

    !bs.error()
}

fn h266_parse_sequence_parameter_set_rbsp(
    bs: &mut BitReader<'_>,
    sps: &mut H266SequenceParameterSet,
) -> bool {
    sps.sps_decoding_parameter_set_id = bs.read(4) as u8;
    sps.sps_video_parameter_set_id = bs.read(4) as u8;
    sps.sps_max_sublayers_minus1 = bs.read(3) as u8;
    if sps.sps_max_sublayers_minus1 as usize >= H266_MAX_NUM_PTL_SUBLAYERS {
        return false;
    }
    sps.chroma_format_idc = bs.read(2) as u8;
    let sps_log2_ctu_size_minus5 = bs.read(2) as u8;
    sps.sps_ptl_dpb_hrd_params_present_flag = bs.read(1) as u8;
    if sps.sps_ptl_dpb_hrd_params_present_flag != 0
        && !h266_parse_profile_tier_level(
            bs,
            1,
            sps.sps_max_sublayers_minus1,
            &mut sps.profile_tier_level[0],
        )
    {
        return false;
    }

    let ctb_log2_size_y = sps_log2_ctu_size_minus5 + 5;
    let ctb_size_y: u32 = 1u32 << ctb_log2_size_y;

    bs.skip(1); // sps_gdr_enabled_flag
    if bs.read1() != 0 {
        // sps_ref_pic_resampling_enabled_flag
        bs.skip(1); // sps_res_change_in_clvs_allowed_flag
    }

    sps.pic_width_max_in_luma_samples = bs.read_ue();
    sps.pic_height_max_in_luma_samples = bs.read_ue();
    sps.sps_conformance_window_flag = bs.read1() as u8;
    if sps.sps_conformance_window_flag != 0 {
        sps.conf_win.left_offset = bs.read_ue();
        sps.conf_win.right_offset = bs.read_ue();
        sps.conf_win.top_offset = bs.read_ue();
        sps.conf_win.bottom_offset = bs.read_ue();
    }

    if bs.read1() != 0 {
        // sps_subpic_info_present_flag
        let sps_num_subpics_minus1 = bs.read_ue();
        if sps_num_subpics_minus1 >= H266_MAX_SLICE_PER_AU {
            return false;
        }
        let mut sps_subpic_same_size_flag = 0u8;
        let mut sps_independent_subpics_flag = 0u8;
        if sps_num_subpics_minus1 != 0 {
            sps_independent_subpics_flag = bs.read1() as u8;
            sps_subpic_same_size_flag = bs.read1() as u8;
        }

        if sps_num_subpics_minus1 > 0 {
            for i in 0..=sps_num_subpics_minus1 {
                if sps_subpic_same_size_flag == 0 || i == 0 {
                    let tmp_width_val = sps
                        .pic_width_max_in_luma_samples
                        .saturating_add(ctb_size_y - 1)
                        / ctb_size_y;
                    let tmp_height_val = sps
                        .pic_height_max_in_luma_samples
                        .saturating_add(ctb_size_y - 1)
                        / ctb_size_y;
                    let readsize_w = vlc_log2(tmp_width_val) as usize;
                    let readsize_h = vlc_log2(tmp_height_val) as usize;
                    if i > 0 && sps.pic_width_max_in_luma_samples > ctb_size_y {
                        bs.skip(readsize_w);
                    }
                    if i > 0 && sps.pic_height_max_in_luma_samples > ctb_size_y {
                        bs.skip(readsize_h);
                    }
                    if i < sps_num_subpics_minus1 && sps.pic_width_max_in_luma_samples > ctb_size_y
                    {
                        bs.skip(readsize_w);
                    }
                    if i < sps_num_subpics_minus1
                        && sps.pic_height_max_in_luma_samples > ctb_size_y
                    {
                        bs.skip(readsize_h);
                    }
                }
                if sps_independent_subpics_flag == 0 {
                    bs.skip(1); // sps_subpic_treated_as_pic_flag
                    bs.skip(1); // sps_loop_filter_across_subpic_enabled_flag
                }
            }
        }

        let sps_subpic_id_len_minus1 = bs.read_ue();
        if sps_subpic_id_len_minus1 > 15 {
            return false;
        }
        if bs.read(1) != 0 && bs.read(1) != 0 {
            // sps_subpic_id_mapping_present_flag
            for _i in 0..=sps_num_subpics_minus1 {
                bs.skip(sps_subpic_id_len_minus1 as usize + 1);
            }
        }
    }

    sps.sps_bitdepth_minus8 = bs.read_ue();
    if sps.sps_bitdepth_minus8 > 8 {
        return false;
    }

    bs.skip(2);
    sps.sps_log2_max_pic_order_cnt_lsb_minus4 = bs.read(4) as u8;
    if sps.sps_log2_max_pic_order_cnt_lsb_minus4 > 12 {
        return false;
    }

    sps.sps_poc_msb_cycle_flag = bs.read(1) as u8;
    if sps.sps_poc_msb_cycle_flag != 0 {
        sps.sps_poc_msb_cycle_len_minus1 = bs.read_ue();
        if sps.sps_poc_msb_cycle_len_minus1
            > (32 - 5) - sps.sps_log2_max_pic_order_cnt_lsb_minus4 as u32
        {
            return false;
        }
    }

    let sps_num_extra_ph_bytes = bs.read(2) * 8;
    for _ in 0..sps_num_extra_ph_bytes {
        sps.sps_num_extra_ph_bits += bs.read(1) as u8; // sps_extra_ph_bit_present_flag
    }
    let sps_num_extra_sh_bytes = bs.read(2) as usize * 8;
    bs.skip(sps_num_extra_sh_bytes);

    if sps.sps_ptl_dpb_hrd_params_present_flag != 0 {
        let mut sps_sublayer_dpb_params_flag = 0u8;
        if sps.sps_max_sublayers_minus1 != 0 {
            sps_sublayer_dpb_params_flag = bs.read(1) as u8;
        }
        if !h266_parse_dpb_parameters(
            bs,
            sps.sps_max_sublayers_minus1,
            sps_sublayer_dpb_params_flag,
            &mut sps.dpb_parameters,
        ) {
            return false;
        }
    }

    bs.read_ue();
    bs.skip(1);
    bs.read_ue();
    if bs.read_ue() != 0 {
        // sps_max_mtt_hierarchy_depth_intra_slice_luma
        bs.read_ue();
        bs.read_ue();
    }

    let mut sps_qtbtt_dual_tree_intra_flag = 0u8;
    if sps.chroma_format_idc != 0 {
        sps_qtbtt_dual_tree_intra_flag = bs.read1() as u8;
    }
    if sps_qtbtt_dual_tree_intra_flag != 0 {
        bs.read_ue();
        if bs.read_ue() != 0 {
            // sps_max_mtt_hierarchy_depth_intra_slice_chroma
            bs.read_ue();
            bs.read_ue();
        }
    }

    bs.read_ue();
    if bs.read_ue() != 0 {
        // sps_max_mtt_hierarchy_depth_inter_slice
        bs.read_ue();
        bs.read_ue();
    }

    let mut sps_max_luma_transform_size_64_flag = 0u8;
    if ctb_size_y > 32 {
        sps_max_luma_transform_size_64_flag = bs.read(1) as u8;
    }

    let sps_transform_skip_enabled_flag = bs.read1() as u8;
    if sps_transform_skip_enabled_flag != 0 {
        bs.read_ue();
        bs.skip(1);
    }

    if bs.read1() != 0 {
        // sps_mts_enabled_flag
        bs.skip(1);
        bs.skip(1);
    }

    let sps_lfnst_enabled_flag = bs.read(1) as u8;

    if sps.chroma_format_idc != 0 {
        let sps_joint_cbcr_enabled_flag = bs.read1() as u8;
        let sps_same_qp_table_for_chroma_flag = bs.read1() as u8;
        let num_qp_tables: u8 = if sps_same_qp_table_for_chroma_flag != 0 {
            1
        } else if sps_joint_cbcr_enabled_flag != 0 {
            3
        } else {
            2
        };
        let qp_bd_offset = 6 * sps.sps_bitdepth_minus8 as i32;
        for _i in 0..num_qp_tables {
            let sps_qp_table_start_minus26 = bs.read_se();
            if sps_qp_table_start_minus26 < (-26 - qp_bd_offset) || sps_qp_table_start_minus26 > 36
            {
                return false;
            }
            let sps_num_points_in_qp_table_minus1 = bs.read_ue();
            if sps_num_points_in_qp_table_minus1 > (36 - sps_qp_table_start_minus26) as u32 {
                return false;
            }
            for _j in 0..=sps_num_points_in_qp_table_minus1 {
                bs.read_ue();
                bs.read_ue();
            }
        }
    }

    bs.skip(1); // sps_sao_enabled_flag
    if bs.read1() != 0 && sps.chroma_format_idc != 0 {
        // sps_alf_enabled_flag
        bs.skip(1);
    }

    bs.skip(1); // sps_lmcs_enabled_flag
    sps.sps_weighted_pred_flag = bs.read1() as u8;
    sps.sps_weighted_bipred_flag = bs.read1() as u8;

    sps.sps_long_term_ref_pics_flag = bs.read1() as u8;

    if sps.sps_video_parameter_set_id != 0 {
        sps.sps_inter_layer_prediction_enabled_flag = bs.read1() as u8;
    }

    bs.skip(1);
    let sps_rpl1_same_as_rpl0_flag = bs.read1() as u8;
    for i in 0..(2 - sps_rpl1_same_as_rpl0_flag) {
        let sps_num_ref_pic_lists = bs.read_ue();
        if sps_num_ref_pic_lists > 64 {
            return false;
        }
        for j in 0..sps_num_ref_pic_lists {
            if !h266_parse_pic_reflist(bs, sps_num_ref_pic_lists, i, j, sps) {
                return false;
            }
        }
    }

    bs.skip(1);
    if bs.read1() != 0 {
        // sps_temporal_mvp_enabled_flag
        bs.skip(1);
    }

    let sps_amvr_enabled_flag = bs.read(1) as u8;
    if bs.read1() != 0 {
        // sps_bdof_enabled_flag
        bs.skip(1);
    }

    bs.skip(1);
    if bs.read1() != 0 {
        // sps_dmvr_enabled_flag
        bs.skip(1);
    }

    if bs.read1() != 0 {
        // sps_mmvd_enabled_flag
        bs.skip(1);
    }

    let sps_six_minus_max_num_merge_cand = bs.read_ue();
    if sps_six_minus_max_num_merge_cand > 6 {
        return false;
    }
    bs.skip(1);
    if bs.read1() != 0 {
        // sps_affine_enabled_flag
        bs.read_ue();
        bs.skip(1);
        if sps_amvr_enabled_flag != 0 {
            bs.skip(1);
        }
        if bs.read1() != 0 {
            // sps_affine_prof_enabled_flag
            bs.skip(1);
        }
    }

    bs.skip(2);
    let max_num_merge_cand = 6 - sps_six_minus_max_num_merge_cand;
    if max_num_merge_cand >= 2 && bs.read(1) != 0 && max_num_merge_cand >= 3 {
        // sps_gpm_enabled_flag
        bs.read_ue();
    }

    let mut sps_act_enabled_flag = 0u8;
    bs.read_ue();
    bs.skip(3);
    if sps.chroma_format_idc != 0 {
        bs.skip(1);
    }
    if sps.chroma_format_idc == 1 {
        bs.skip(2);
    }
    let sps_palette_enabled_flag = bs.read(1) as u8;
    if sps.chroma_format_idc == 3 && sps_max_luma_transform_size_64_flag != 0 {
        sps_act_enabled_flag = bs.read(1) as u8;
    }
    if sps_transform_skip_enabled_flag != 0 || sps_palette_enabled_flag != 0 {
        bs.read_ue();
    }
    if bs.read1() != 0 {
        // sps_ibc_enabled_flag
        bs.read_ue();
    }
    if bs.read1() != 0 {
        // sps_ladf_enabled_flag
        let sps_num_ladf_intervals_minus2 = bs.read(2) as u8;
        bs.read_se();
        for _i in 0..(sps_num_ladf_intervals_minus2 + 1) {
            bs.read_se();
            bs.read_ue();
        }
    }

    if bs.read1() != 0 {
        // sps_explicit_scaling_list_enabled_flag
        if sps_lfnst_enabled_flag != 0 {
            bs.skip(1);
        }
        if sps_act_enabled_flag != 0 && bs.read1() != 0 {
            // sps_scaling_matrix_for_alternative_colour_space_disabled_flag
            bs.skip(1);
        }
    }

    bs.skip(2);
    if bs.read1() != 0 && bs.read1() != 0 {
        // sps_virtual_boundaries_enabled_flag && sps_virtual_boundaries_present_flag
        let sps_num_ver_virtual_boundaries = bs.read_ue();
        if sps_num_ver_virtual_boundaries > 3 {
            return false;
        }
        for _i in 0..sps_num_ver_virtual_boundaries {
            bs.read_ue();
        }
        let sps_num_hor_virtual_boundaries = bs.read_ue();
        if sps_num_hor_virtual_boundaries > 3 {
            return false;
        }
        for _i in 0..sps_num_hor_virtual_boundaries {
            bs.read_ue();
        }
    }

    // TIMINGS
    if sps.sps_ptl_dpb_hrd_params_present_flag != 0 && bs.read1() != 0 {
        // sps_timing_hrd_params_present_flag
        if !h266_parse_general_hrd_parameters(bs, &mut sps.general_hrd_parameters) {
            return false;
        }
        let mut first_sub_layer = sps.sps_max_sublayers_minus1 as u32;
        if sps.sps_max_sublayers_minus1 != 0 && bs.read1() != 0 {
            // sps_sublayer_cpb_params_present_flag
            first_sub_layer = 0;
        }
        if !h266_parse_ols_timing_hrd_parameters(
            bs,
            first_sub_layer,
            sps.sps_max_sublayers_minus1 as u32,
            &sps.general_hrd_parameters,
        ) {
            return false;
        }
    }

    bs.skip(1);

    // VUI
    sps.vui_parameters_present_flag = bs.read1() as u8;
    if sps.vui_parameters_present_flag != 0 {
        let sps_vui_payload_size_minus1 = bs.read_ue();
        bs.align();
        h266_parse_vui_parameters(
            bs,
            sps_vui_payload_size_minus1.wrapping_add(1),
            &mut sps.vui,
        );
    }

    !bs.error()
}

fn h266_parse_picture_parameter_set_rbsp(
    bs: &mut BitReader<'_>,
    pps: &mut H266PictureParameterSet,
) -> bool {
    pps.pps_pic_parameter_set_id = bs.read(6) as u8;
    pps.pps_seq_parameter_set_id = bs.read(4) as u8;
    bs.skip(1);
    pps.pps_pic_width_in_luma_samples = bs.read_ue();
    pps.pps_pic_heigth_in_luma_samples = bs.read_ue();
    pps.pps_conformance_window_flag = bs.read1() as u8;
    if pps.pps_conformance_window_flag != 0 {
        pps.conf_win.left_offset = bs.read_ue();
        pps.conf_win.right_offset = bs.read_ue();
        pps.conf_win.top_offset = bs.read_ue();
        pps.conf_win.bottom_offset = bs.read_ue();
    }
    !bs.error()
}

fn h266_parse_decoding_capability_information_rbsp(
    bs: &mut BitReader<'_>,
    dci: &mut H266DecodingCapabilityInformation,
) -> bool {
    if bs.read(4) != 0 {
        return false;
    }
    dci.dci_num_ptls_minus1 = bs.read(4) as u8;
    if dci.dci_num_ptls_minus1 > H266_DCI_MAX_NUM_PTLS_MINUS1 {
        return false;
    }
    for i in 0..=dci.dci_num_ptls_minus1 as usize {
        if !h266_parse_profile_tier_level(bs, 1, 0, &mut dci.profile_tier_level[i]) {
            return false;
        }
    }
    !bs.error()
}

fn h266_generic_decode<T: Default>(
    buf: &[u8],
    escaped: bool,
    parse: impl FnOnce(&mut BitReader<'_>, &mut T) -> bool,
) -> Option<T> {
    let mut out = T::default();
    let mut bs = BitReader::new(buf, escaped);
    let zeroes = bs.read(2); // nal_unit_header
    let nuh_layer_id = bs.read(6);
    bs.skip(8); // !nal_unit_header
    if zeroes != 0 || nuh_layer_id > H266_MAX_NUH_LAYER_ID as u32 || !parse(&mut bs, &mut out) {
        return None;
    }
    Some(out)
}

// ============================================================================
// Public Decoder API
// ============================================================================

pub fn h266_decode_vps(buf: &[u8], escaped: bool) -> Option<H266VideoParameterSet> {
    h266_generic_decode(buf, escaped, h266_parse_video_parameter_set_rbsp)
}

pub fn h266_decode_sps(buf: &[u8], escaped: bool) -> Option<H266SequenceParameterSet> {
    h266_generic_decode(buf, escaped, h266_parse_sequence_parameter_set_rbsp)
}

pub fn h266_decode_pps(buf: &[u8], escaped: bool) -> Option<H266PictureParameterSet> {
    h266_generic_decode(buf, escaped, h266_parse_picture_parameter_set_rbsp)
}

pub fn h266_decode_dci(
    buf: &[u8],
    escaped: bool,
) -> Option<H266DecodingCapabilityInformation> {
    h266_generic_decode(buf, escaped, h266_parse_decoding_capability_information_rbsp)
}

fn h266_parse_picture_header_rbsp<'a, F>(
    bs: &mut BitReader<'_>,
    mut get_matched_xps: F,
    ph: &mut H266PictureHeader,
) -> bool
where
    F: FnMut(u8) -> H266MatchedXps<'a>,
{
    ph.ph_gdr_or_irap_pic_flag = bs.read1() as u8;
    ph.ph_non_ref_pic_flag = bs.read1() as u8;
    if ph.ph_gdr_or_irap_pic_flag != 0 {
        ph.ph_gdr_pic_flag = bs.read1() as u8;
    }
    ph.ph_inter_slice_allowed_flag = bs.read1() as u8;
    if ph.ph_inter_slice_allowed_flag != 0 {
        ph.ph_intra_slice_allowed_flag = bs.read1() as u8;
    } else {
        ph.ph_intra_slice_allowed_flag = 1;
    }
    ph.ph_pic_parameter_set_id = bs.read_ue();
    if ph.ph_pic_parameter_set_id > H266_PPS_ID_MAX as u32 {
        return false;
    }
    let matched = get_matched_xps(ph.ph_pic_parameter_set_id as u8);
    let Some(sps) = matched.sps else {
        return false;
    };
    ph.ph_pic_order_cnt_lsb = bs.read(sps.sps_log2_max_pic_order_cnt_lsb_minus4 + 4);
    if ph.ph_gdr_pic_flag != 0 {
        ph.ph_recovery_poc_cnt = bs.read_ue();
    }
    bs.skip(sps.sps_num_extra_ph_bits as usize);
    if sps.sps_poc_msb_cycle_flag != 0 {
        ph.ph_poc_msb_cycle_present_flag = bs.read(1) as u8;
        if ph.ph_poc_msb_cycle_present_flag != 0 {
            ph.ph_poc_msb_cycle_val = bs.read(sps.sps_poc_msb_cycle_len_minus1 as u8 + 1);
        }
    }
    !bs.error()
}

fn h266_decode_picture_or_slice_header<'a, F>(
    buf: &[u8],
    escaped: bool,
    get_matched_xps: F,
    parse_rbsp: impl FnOnce(&mut BitReader<'_>, F, &mut H266PictureHeader) -> bool,
) -> Option<H266PictureHeader>
where
    F: FnMut(u8) -> H266MatchedXps<'a>,
{
    let mut ph = H266PictureHeader::default();
    let mut bs = BitReader::new(buf, escaped);
    bs.skip(8);
    ph.nal_type = H266NalUnitType::from_u8(bs.read(5) as u8)?;
    ph.nuh_temporal_id_plus1 = bs.read(3) as u8;
    if !parse_rbsp(&mut bs, get_matched_xps, &mut ph) {
        return None;
    }
    Some(ph)
}

pub fn h266_decode_picture_header<'a, F>(
    buf: &[u8],
    escaped: bool,
    get_matched_xps: F,
) -> Option<H266PictureHeader>
where
    F: FnMut(u8) -> H266MatchedXps<'a>,
{
    h266_decode_picture_or_slice_header(
        buf,
        escaped,
        get_matched_xps,
        h266_parse_picture_header_rbsp,
    )
}

fn h266_parse_slice_header_rbsp<'a, F>(
    bs: &mut BitReader<'_>,
    get_matched_xps: F,
    ph: &mut H266PictureHeader,
) -> bool
where
    F: FnMut(u8) -> H266MatchedXps<'a>,
{
    if bs.read1() == 0 {
        // sh_picture_header_in_slice_header_flag
        return false;
    }
    h266_parse_picture_header_rbsp(bs, get_matched_xps, ph)
}

pub fn h266_decode_slice_header<'a, F>(
    buf: &[u8],
    escaped: bool,
    get_matched_xps: F,
) -> Option<H266PictureHeader>
where
    F: FnMut(u8) -> H266MatchedXps<'a>,
{
    h266_decode_picture_or_slice_header(
        buf,
        escaped,
        get_matched_xps,
        h266_parse_slice_header_rbsp,
    )
}

// ============================================================================
// Metadata Accessors & POC Computation
// ============================================================================

pub fn h266_get_sps_vps_id(sps: &H266SequenceParameterSet) -> u8 {
    sps.sps_video_parameter_set_id
}

pub fn h266_get_pps_sps_id(pps: &H266PictureParameterSet) -> u8 {
    pps.pps_seq_parameter_set_id
}

pub fn h266_get_picture_header_pps_id(ph: &H266PictureHeader) -> u8 {
    ph.ph_pic_parameter_set_id as u8
}

pub fn h266_get_picture_header_poc_lsb(ph: &H266PictureHeader) -> u32 {
    ph.ph_pic_order_cnt_lsb
}

/// Shortcut for retrieving vps/sps/pps id.
pub fn h266_get_xps_id(buf: &[u8]) -> Option<u8> {
    if buf.len() < 3 {
        return None;
    }
    // No need to convert from emulation prevention for that data
    let nal_type = h266_get_nal_type(buf)?;
    let mut bs = BitReader::new(&buf[2..], false);
    let id = if nal_type == H266NalUnitType::Pps {
        let id = bs.read(6) as u8;
        if id > H266_PPS_ID_MAX {
            return None;
        }
        id
    } else {
        let id = bs.read(4) as u8;
        if nal_type == H266NalUnitType::Sps {
            if id > H266_SPS_ID_MAX {
                return None;
            }
        } else if id > H266_VPS_ID_MAX || id == 0 {
            return None;
        }
        id
    };
    Some(id)
}

pub fn h266_get_profile_tier_level(
    dci: Option<&H266DecodingCapabilityInformation>,
    sps: Option<&H266SequenceParameterSet>,
) -> Option<(u8, u8)> {
    let ptl = if let Some(dci) = dci {
        &dci.profile_tier_level[0]
    } else if let Some(sps) = sps.filter(|s| s.sps_ptl_dpb_hrd_params_present_flag != 0) {
        &sps.profile_tier_level[0]
    } else {
        return None;
    };
    Some((ptl.general_profile_idc, ptl.general_level_idc))
}

pub fn h26x_get_picture_size(
    chroma_format_idc: u8,
    pic_width_in_luma_samples: u32,
    pic_height_in_luma_samples: u32,
    conf_win: &H26xConfWindow,
) -> Option<H266PictureSize> {
    if chroma_format_idc > 3 {
        return None;
    }
    const SUB_WIDTH_HEIGHT: [[u32; 2]; 4] = [[1, 1], [2, 2], [2, 1], [1, 1]];
    let sub_w = SUB_WIDTH_HEIGHT[chroma_format_idc as usize][0];
    let sub_h = SUB_WIDTH_HEIGHT[chroma_format_idc as usize][1];

    let w = pic_width_in_luma_samples;
    let h = pic_height_in_luma_samples;
    let ox = conf_win.left_offset.saturating_mul(sub_w);
    let oy = conf_win.top_offset.saturating_mul(sub_h);

    let crop_w = conf_win
        .left_offset
        .saturating_add(conf_win.right_offset)
        .saturating_mul(sub_w);
    let crop_h = conf_win
        .bottom_offset
        .saturating_add(conf_win.top_offset)
        .saturating_mul(sub_h);

    let vw = w.checked_sub(crop_w)?;
    let vh = h.checked_sub(crop_h)?;

    Some(H266PictureSize {
        ox,
        oy,
        w,
        h,
        vw,
        vh,
    })
}

pub fn h266_get_picture_size(sps: &H266SequenceParameterSet) -> Option<H266PictureSize> {
    h26x_get_picture_size(
        sps.chroma_format_idc,
        sps.pic_width_max_in_luma_samples,
        sps.pic_height_max_in_luma_samples,
        &sps.conf_win,
    )
}

pub fn h266_get_frame_rate(
    sps: &H266SequenceParameterSet,
    _vps: Option<&H266VideoParameterSet>,
) -> Option<(u32, u32)> {
    let num = sps.general_hrd_parameters.time_scale;
    let den = sps.general_hrd_parameters.num_units_in_tick;
    if num != 0 && den != 0 {
        Some((num, den))
    } else {
        None
    }
}

pub fn h26x_get_aspect_ratio(ar: &H26xAspectRatio) -> Option<(u32, u32)> {
    if ar.aspect_ratio_idc != 255 {
        const AR_TABLE: [[u8; 2]; 16] = [
            [1, 1],
            [12, 11],
            [10, 11],
            [16, 11],
            [40, 33],
            [24, 11],
            [20, 11],
            [32, 11],
            [80, 33],
            [18, 11],
            [15, 11],
            [64, 33],
            [160, 99],
            [4, 3],
            [3, 2],
            [2, 1],
        ];
        if ar.aspect_ratio_idc == 0 || ar.aspect_ratio_idc >= 17 {
            return None;
        }
        let pair = AR_TABLE[ar.aspect_ratio_idc as usize - 1];
        Some((pair[0] as u32, pair[1] as u32))
    } else {
        Some((ar.sar_width as u32, ar.sar_height as u32))
    }
}

pub fn h266_get_aspect_ratio(sps: &H266SequenceParameterSet) -> Option<(u32, u32)> {
    if sps.vui.aspect_ratio_info_present_flag == 0 {
        return None;
    }
    h26x_get_aspect_ratio(&sps.vui.ar)
}

pub fn h266_get_chroma_luma(sps: &H266SequenceParameterSet) -> (u8, u8, u8) {
    let depth = (sps.sps_bitdepth_minus8 + 8) as u8;
    (sps.chroma_format_idc, depth, depth)
}

pub fn h26x_get_colorimetry(colour: &H26xColourDescription) -> H266Colorimetry {
    H266Colorimetry {
        primaries: iso_23001_8_cp_to_vlc_primaries(colour.colour_primaries),
        transfer: iso_23001_8_tc_to_vlc_xfer(colour.transfer_characteristics),
        colorspace: iso_23001_8_mc_to_vlc_coeffs(colour.matrix_coeffs),
        full_range: if colour.full_range_flag != 0 {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        },
    }
}

pub fn h266_get_colorimetry(sps: &H266SequenceParameterSet) -> Option<H266Colorimetry> {
    if sps.vui_parameters_present_flag == 0 {
        return None;
    }
    Some(h26x_get_colorimetry(&sps.vui.colour))
}

pub fn h266_get_slice_type(ph: &H266PictureHeader) -> H266SliceType {
    if ph.ph_inter_slice_allowed_flag == 0 {
        H266SliceType::I
    } else {
        H266SliceType::Unk
    }
}

/// 8.3.1 Decoding process for POC
pub fn h266_compute_picture_order_count(
    sps: &H266SequenceParameterSet,
    ph: &H266PictureHeader,
    ctx: &mut H266PocCtx,
) -> i32 {
    let no_output_before_recovery_flag = ctx.first_picture
        || ph.nal_type == H266NalUnitType::IdrWRadl
        || ph.nal_type == H266NalUnitType::IdrNLp
        || ctx.handle_cra_as_clvs_start_flag;

    // coded layer video sequence start
    let is_clvss = (ph.nal_type as u8) >= (H266NalUnitType::IdrWRadl as u8)
        && (ph.nal_type as u8) <= (H266NalUnitType::RsvIrap11 as u8)
        && no_output_before_recovery_flag;

    let max_pic_order_cnt_lsb = 1i64 << (sps.sps_log2_max_pic_order_cnt_lsb_minus4 + 4);

    let mut prev_pic_order_cnt = H266PocPair::default();
    if ph.ph_poc_msb_cycle_present_flag == 0 && !is_clvss {
        prev_pic_order_cnt = ctx.prev_tid0_pic_order_cnt;
    }

    let pic_order_cnt_msb: i32 = if ph.ph_poc_msb_cycle_present_flag != 0 {
        (ph.ph_poc_msb_cycle_val as i64 * max_pic_order_cnt_lsb) as i32
    } else if is_clvss {
        0
    } else {
        let mut msb = prev_pic_order_cnt.msb as i64;
        let order_diff = ph.ph_pic_order_cnt_lsb as i64 - prev_pic_order_cnt.lsb as i64;
        if order_diff < 0 && -order_diff >= max_pic_order_cnt_lsb / 2 {
            msb += max_pic_order_cnt_lsb;
        } else if order_diff > max_pic_order_cnt_lsb / 2 {
            msb -= max_pic_order_cnt_lsb;
        }
        msb as i32
    };

    if ph.nuh_temporal_id_plus1 == 1
        && ph.ph_non_ref_pic_flag == 0
        && ph.nal_type != H266NalUnitType::Radl
        && ph.nal_type != H266NalUnitType::Rasl
    {
        ctx.prev_tid0_pic_order_cnt.msb = pic_order_cnt_msb;
        ctx.prev_tid0_pic_order_cnt.lsb = ph.ph_pic_order_cnt_lsb as i32;
    }

    ctx.first_picture = false;

    pic_order_cnt_msb.wrapping_add(ph.ph_pic_order_cnt_lsb as i32)
}

// ============================================================================
// VVCDecoderConfigurationRecord & Annex-B Extradata
// ============================================================================

fn dcr_nals_total_size(nals: &[Vec<u8>]) -> usize {
    if nals.is_empty() {
        0
    } else {
        3 + nals.iter().map(|n| 2 + n.len()).sum::<usize>()
    }
}

fn dcr_write_nals(
    out: &mut Vec<u8>,
    nal_type: H266NalUnitType,
    completeness: bool,
    nals: &[Vec<u8>],
) {
    if nals.is_empty() {
        return;
    }
    out.push((nal_type as u8) | if completeness { 0x80 } else { 0 });
    out.extend_from_slice(&(nals.len() as u16).to_be_bytes());
    for nal in nals {
        out.extend_from_slice(&(nal.len() as u16).to_be_bytes());
        out.extend_from_slice(nal);
    }
}

pub fn h266_create_decoder_configuration_record(
    params: &H266DcrParams,
    completeness: bool,
) -> Option<Vec<u8>> {
    let values = if let Some(v) = &params.values {
        v.clone()
    } else {
        let first_sps = params.sps.first()?;
        let sps = h266_decode_sps(first_sps, true)?;
        let sz = h266_get_picture_size(&sps).unwrap_or_default();
        H266DcrValues {
            nal_length_size: 4,
            ptl_present_flag: sps.sps_ptl_dpb_hrd_params_present_flag,
            ols_idx: 0,
            num_sublayers: sps.sps_max_sublayers_minus1 + 1,
            constant_frame_rate: 1,
            chroma_format_idc: sps.chroma_format_idc,
            bit_depth_minus8: sps.sps_bitdepth_minus8 as u8,
            ptl: sps.profile_tier_level[0].clone(),
            max_picture_width: sz.vw as u16,
            max_picture_height: sz.vh as u16,
            avg_frame_rate: 0,
        }
    };

    if values.nal_length_size != 1 && values.nal_length_size != 2 && values.nal_length_size != 4 {
        return None;
    }
    if values.num_sublayers as usize > H266_MAX_NUM_SUBLAYERS {
        return None;
    }

    let num_bytes_constraint_info = h266_gci_num_constraint_bytes(&values.ptl);
    if num_bytes_constraint_info as usize > H266_MAX_CONSTRAINT_BYTES {
        return None;
    }

    let ptl_size = if values.ptl_present_flag != 0 {
        let mut sz = 6 + (num_bytes_constraint_info.max(1) as usize);
        if values.num_sublayers > 1 {
            sz += 1;
            for i in 0..(values.num_sublayers as usize - 1) {
                if values.ptl.ptl_sublayer_level_present_flag[i] != 0 {
                    sz += 1;
                }
            }
        }
        sz += 1 + (values.ptl.ptl_num_sub_profiles as usize) * 4;
        sz += 6;
        sz
    } else {
        0
    };

    let mut total_size = 1 + ptl_size + 1;
    if let Some(dci) = &params.dci {
        total_size += 1 + 2 + dci.len();
    }
    if let Some(opi) = &params.opi {
        total_size += 1 + 2 + opi.len();
    }
    total_size += dcr_nals_total_size(&params.vps);
    total_size += dcr_nals_total_size(&params.sps);
    total_size += dcr_nals_total_size(&params.pps);
    total_size += dcr_nals_total_size(&params.seipref);
    total_size += dcr_nals_total_size(&params.seisuff);

    let mut data = Vec::with_capacity(total_size);
    data.push(0xF8 | ((values.nal_length_size - 1) << 1) | (values.ptl_present_flag & 1));

    if values.ptl_present_flag != 0 {
        data.resize(1 + ptl_size, 0);
        let mut bw = BitWriter::new(&mut data[1..1 + ptl_size]);
        bw.write(9, values.ols_idx as u32);
        bw.write(3, values.num_sublayers as u32);
        bw.write(2, values.constant_frame_rate as u32);
        bw.write(2, values.chroma_format_idc as u32);
        bw.write(3, values.bit_depth_minus8 as u32);
        bw.write(5, 0xff); // reserved
        // PTL
        bw.write(2, 0x00); // reserved
        bw.write(6, num_bytes_constraint_info.max(1) as u32);
        bw.write(7, values.ptl.general_profile_idc as u32);
        bw.write(1, values.ptl.general_tier_flag as u32);
        bw.write(8, values.ptl.general_level_idc as u32);

        bw.write(1, values.ptl.ptl_frame_only_constraint_flag as u32);
        bw.write(1, values.ptl.ptl_multilayer_enabled_flag as u32);
        if num_bytes_constraint_info != 0 {
            for i in 0..num_bytes_constraint_info as usize {
                let bits = if i + 1 < num_bytes_constraint_info as usize {
                    8
                } else {
                    6
                };
                bw.write(bits, values.ptl.constraints_info.constraint_bytes[i] as u32);
            }
        } else {
            bw.write(6, 0);
        }
        debug_assert!(bw.aligned());

        if values.num_sublayers > 1 {
            bw.write(8 - (values.num_sublayers - 1), 0x00);
            for i in 0..(values.num_sublayers as usize - 1) {
                bw.write(1, values.ptl.ptl_sublayer_level_present_flag[i] as u32);
            }
        }

        for i in 0..(values.num_sublayers.saturating_sub(1) as usize) {
            if values.ptl.ptl_sublayer_level_present_flag[i] != 0 {
                bw.write(8, values.ptl.ptl_sublayer_level_idc[i] as u32);
            }
        }
        debug_assert!(bw.aligned());

        bw.write(8, values.ptl.ptl_num_sub_profiles as u32);
        for i in 0..values.ptl.ptl_num_sub_profiles as usize {
            bw.write(32, values.ptl.ptl_general_sub_profile_idc[i]);
        }

        bw.write(16, values.max_picture_width as u32);
        bw.write(16, values.max_picture_height as u32);
        bw.write(16, values.avg_frame_rate as u32);
        if bw.error {
            return None;
        }
    }

    let num_arrays = u8::from(params.opi.is_some())
        + u8::from(params.dci.is_some())
        + u8::from(!params.vps.is_empty())
        + u8::from(!params.sps.is_empty())
        + u8::from(!params.pps.is_empty())
        + u8::from(!params.seipref.is_empty())
        + u8::from(!params.seisuff.is_empty());
    data.push(num_arrays);

    let comp_flag = if completeness { 0x80 } else { 0 };
    if let Some(opi) = &params.opi {
        data.push(H266NalUnitType::Opi as u8 | comp_flag);
        data.extend_from_slice(&(opi.len() as u16).to_be_bytes());
        data.extend_from_slice(opi);
    }
    if let Some(dci) = &params.dci {
        data.push(H266NalUnitType::Dci as u8 | comp_flag);
        data.extend_from_slice(&(dci.len() as u16).to_be_bytes());
        data.extend_from_slice(dci);
    }
    dcr_write_nals(&mut data, H266NalUnitType::Vps, completeness, &params.vps);
    dcr_write_nals(&mut data, H266NalUnitType::Sps, completeness, &params.sps);
    dcr_write_nals(&mut data, H266NalUnitType::Pps, completeness, &params.pps);
    dcr_write_nals(
        &mut data,
        H266NalUnitType::PrefixSei,
        completeness,
        &params.seipref,
    );
    dcr_write_nals(
        &mut data,
        H266NalUnitType::SuffixSei,
        completeness,
        &params.seisuff,
    );

    Some(data)
}

pub fn h266_add_nal_to_params(nal: &[u8], params: &mut H266DcrParams) {
    if nal.len() < 2 || nal.len() > u16::MAX as usize {
        return;
    }

    match h266_get_nal_type(nal) {
        Some(H266NalUnitType::Opi) => {
            params.opi = Some(nal.to_vec());
        }
        Some(H266NalUnitType::Dci) => {
            params.dci = Some(nal.to_vec());
        }
        Some(H266NalUnitType::Vps) => {
            if params.vps.len() < H266_MAX_NUM_VPS {
                params.vps.push(nal.to_vec());
            }
        }
        Some(H266NalUnitType::Sps) => {
            if params.sps.len() < H266_MAX_NUM_SPS {
                params.sps.push(nal.to_vec());
            }
        }
        Some(H266NalUnitType::Pps) => {
            if params.pps.len() < H266_MAX_NUM_PPS {
                params.pps.push(nal.to_vec());
            }
        }
        Some(H266NalUnitType::PrefixSei) => {
            if params.seipref.len() < H266_MAX_NUM_SEI {
                params.seipref.push(nal.to_vec());
            }
        }
        Some(H266NalUnitType::SuffixSei) => {
            if params.seisuff.len() < H266_MAX_NUM_SEI {
                params.seisuff.push(nal.to_vec());
            }
        }
        _ => {}
    }
}

pub fn h266_parse_decoder_configuration_record(buf: &[u8], params: &mut H266DcrParams) -> bool {
    let header_bytes_consumed = {
        let Some(values) = params.values.as_mut() else {
            return false;
        };
        let mut bs = BitReader::new(buf, false);
        bs.skip(5);
        values.nal_length_size = bs.read(2) as u8 + 1;
        if values.nal_length_size == 3 {
            return false;
        }

        values.ptl_present_flag = bs.read(1) as u8;
        if values.ptl_present_flag != 0 {
            let ptl = &mut values.ptl;
            values.ols_idx = bs.read(9) as u16;
            values.num_sublayers = bs.read(3) as u8;
            values.constant_frame_rate = bs.read(2) as u8;
            values.chroma_format_idc = bs.read(2) as u8;
            values.bit_depth_minus8 = bs.read(3) as u8;
            bs.skip(5); // reserved

            bs.skip(2); // reserved
            let num_bytes_constraint_info = bs.read(6) as u8;
            if num_bytes_constraint_info as usize > H266_MAX_CONSTRAINT_BYTES {
                return false;
            }
            ptl.constraints_info.gci_present = u8::from(num_bytes_constraint_info > 1);
            ptl.constraints_info.gci_num_additional_bits =
                if (num_bytes_constraint_info as usize) * 8 > H266_MIN_CONSTRAINT_BITS {
                    ((num_bytes_constraint_info as usize) * 8 - H266_MIN_CONSTRAINT_BITS) as u8
                } else {
                    0
                };

            ptl.general_profile_idc = bs.read(7) as u8;
            ptl.general_tier_flag = bs.read(1) as u8;
            ptl.general_level_idc = bs.read(8) as u8;

            ptl.ptl_frame_only_constraint_flag = bs.read(1) as u8;
            ptl.ptl_multilayer_enabled_flag = bs.read(1) as u8;
            if num_bytes_constraint_info != 0 {
                for i in 0..(num_bytes_constraint_info as usize - 1) {
                    ptl.constraints_info.constraint_bytes[i] = bs.read(8) as u8;
                }
                ptl.constraints_info.constraint_bytes[num_bytes_constraint_info as usize - 1] =
                    bs.read(6) as u8;
            } else {
                bs.skip(6);
            }

            if !bs.aligned() {
                return false;
            }
            if values.num_sublayers > 1 {
                bs.skip(8 - (values.num_sublayers as usize - 1));
                for i in 0..(values.num_sublayers as usize - 1) {
                    ptl.ptl_sublayer_level_present_flag[i] = bs.read(1) as u8;
                }
                for i in 0..(values.num_sublayers as usize - 1) {
                    if ptl.ptl_sublayer_level_present_flag[i] != 0 {
                        ptl.ptl_sublayer_level_idc[i] = bs.read(8) as u8;
                    }
                }
                if !bs.aligned() {
                    return false;
                }
            }
            ptl.ptl_num_sub_profiles = bs.read(8) as u8;
            for i in 0..ptl.ptl_num_sub_profiles as usize {
                ptl.ptl_general_sub_profile_idc[i] = bs.read(32);
            }
            values.max_picture_width = bs.read(16) as u16;
            values.max_picture_height = bs.read(16) as u16;
            values.avg_frame_rate = bs.read(16) as u16;
        }
        if bs.error() || !bs.aligned() || bs.eof() {
            return false;
        }
        bs.pos_bits() / 8
    };

    let mut rest = &buf[header_bytes_consumed..];
    if rest.is_empty() {
        return false;
    }
    let num_array = rest[0];
    rest = &rest[1..];

    for _i in 0..num_array {
        if rest.len() < 3 {
            return false;
        }

        let nal_type = rest[0] & 0x1f;
        let mut num_nal: u16 = 1;
        rest = &rest[1..];
        if nal_type != H266NalUnitType::Opi as u8 && nal_type != H266NalUnitType::Dci as u8 {
            if rest.len() < 3 {
                return false;
            }
            num_nal = u16::from_be_bytes([rest[0], rest[1]]);
            rest = &rest[2..];
        }

        for _j in 0..num_nal {
            if rest.len() < 2 {
                return false;
            }
            let nalu_length = u16::from_be_bytes([rest[0], rest[1]]) as usize;
            if rest.len() < nalu_length + 2 {
                return false;
            }
            h266_add_nal_to_params(&rest[2..2 + nalu_length], params);
            rest = &rest[2 + nalu_length..];
        }
    }

    true
}

pub fn h266_create_annexb_extradata_from_params(params: &H266DcrParams) -> Vec<u8> {
    let mut out = Vec::new();
    let append_slice = |out: &mut Vec<u8>, nals: &[Vec<u8>]| {
        for nal in nals {
            out.extend_from_slice(&1u32.to_be_bytes());
            out.extend_from_slice(nal);
        }
    };

    if let Some(opi) = &params.opi {
        out.extend_from_slice(&1u32.to_be_bytes());
        out.extend_from_slice(opi);
    }
    if let Some(dci) = &params.dci {
        out.extend_from_slice(&1u32.to_be_bytes());
        out.extend_from_slice(dci);
    }
    append_slice(&mut out, &params.vps);
    append_slice(&mut out, &params.sps);
    append_slice(&mut out, &params.pps);
    append_slice(&mut out, &params.seipref);
    append_slice(&mut out, &params.seisuff);
    out
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    struct TestBitWriter {
        bytes: Vec<u8>,
        cur: u8,
        bits: u8,
    }

    impl TestBitWriter {
        fn new() -> Self {
            Self {
                bytes: Vec::new(),
                cur: 0,
                bits: 0,
            }
        }

        fn push_bits(&mut self, mut count: u8, val: u32) {
            while count > 0 {
                count -= 1;
                let bit = ((val >> count) & 1) as u8;
                self.cur = (self.cur << 1) | bit;
                self.bits += 1;
                if self.bits == 8 {
                    self.bytes.push(self.cur);
                    self.cur = 0;
                    self.bits = 0;
                }
            }
        }

        fn push_ue(&mut self, val: u32) {
            let v = val + 1;
            let lz = 31 - v.leading_zeros() as u8;
            self.push_bits(lz, 0);
            self.push_bits(lz + 1, v);
        }

        fn align(&mut self) {
            if self.bits != 0 {
                let rem = 8 - self.bits;
                self.push_bits(rem, 0);
            }
        }

        fn finish(mut self) -> Vec<u8> {
            self.align();
            let raw = self.bytes;
            let mut ebsp = Vec::with_capacity(raw.len() + 4);
            let mut zeros = 0u8;
            for (idx, &b) in raw.iter().enumerate() {
                if idx >= 2 && zeros >= 2 && b <= 0x03 {
                    ebsp.push(0x03);
                    zeros = 0;
                }
                ebsp.push(b);
                if b == 0 {
                    zeros = zeros.saturating_add(1);
                } else {
                    zeros = 0;
                }
            }
            ebsp
        }
    }

    fn build_minimal_sps_nal() -> Vec<u8> {
        let mut bw = TestBitWriter::new();
        // NAL unit header: zeroes=0, layer=0, type=SPS(15), tid_plus1=1
        bw.push_bits(2, 0);
        bw.push_bits(6, 0);
        bw.push_bits(5, H266NalUnitType::Sps as u32);
        bw.push_bits(3, 1);

        bw.push_bits(4, 2); // sps_decoding_parameter_set_id
        bw.push_bits(4, 1); // sps_video_parameter_set_id
        bw.push_bits(3, 0); // sps_max_sublayers_minus1 = 0
        bw.push_bits(2, 1); // chroma_format_idc = 1 (4:2:0)
        bw.push_bits(2, 2); // sps_log2_ctu_size_minus5 = 2 (CtbSizeY=128)
        bw.push_bits(1, 1); // sps_ptl_dpb_hrd_params_present_flag = 1

        // ProfileTierLevel
        bw.push_bits(7, H266GeneralProfileIdc::Main10 as u32);
        bw.push_bits(1, 0); // tier
        bw.push_bits(8, 67); // level 4.1
        bw.push_bits(1, 1); // frame_only
        bw.push_bits(1, 0); // multilayer
        bw.push_bits(1, 0); // gci_present = 0
        bw.align();
        bw.push_bits(8, 0); // ptl_num_sub_profiles = 0

        bw.push_bits(1, 0); // gdr_enabled
        bw.push_bits(1, 0); // ref_pic_resampling
        bw.push_ue(1920); // pic_width_max_in_luma_samples
        bw.push_ue(1088); // pic_height_max_in_luma_samples
        bw.push_bits(1, 1); // sps_conformance_window_flag = 1
        bw.push_ue(0); // left
        bw.push_ue(0); // right
        bw.push_ue(0); // top
        bw.push_ue(4); // bottom -> cropped by 4*2 = 8 -> 1080
        bw.push_bits(1, 0); // subpic_info_present_flag
        bw.push_ue(2); // sps_bitdepth_minus8 = 2 (10-bit)
        bw.push_bits(2, 0);
        bw.push_bits(4, 4); // sps_log2_max_pic_order_cnt_lsb_minus4 = 4 (max=256)
        bw.push_bits(1, 0); // sps_poc_msb_cycle_flag
        bw.push_bits(2, 0); // sps_num_extra_ph_bytes
        bw.push_bits(2, 0); // sps_num_extra_sh_bytes

        // dpb_parameters (1 sublayer)
        bw.push_ue(3);
        bw.push_ue(2);
        bw.push_ue(0);

        bw.push_ue(0);
        bw.push_bits(1, 0);
        bw.push_ue(0);
        bw.push_ue(0); // mtt intra luma
        bw.push_bits(1, 1); // dual_tree_intra
        bw.push_ue(0);
        bw.push_ue(0); // mtt intra chroma
        bw.push_ue(0);
        bw.push_ue(0); // mtt inter
        bw.push_bits(1, 0); // max_luma_transform_size_64_flag
        bw.push_bits(1, 0); // transform_skip
        bw.push_bits(1, 0); // mts
        bw.push_bits(1, 0); // lfnst

        // chroma qp tables: joint_cbcr=0, same_qp_table=1 -> 1 table
        bw.push_bits(1, 0);
        bw.push_bits(1, 1);
        bw.push_ue(0); // start_minus26 = 0 (se)
        bw.push_ue(0); // num_points_minus1 = 0
        bw.push_ue(0);
        bw.push_ue(0);

        bw.push_bits(1, 0); // sao
        bw.push_bits(1, 0); // alf
        bw.push_bits(1, 0); // lmcs
        bw.push_bits(1, 0); // weighted_pred
        bw.push_bits(1, 0); // weighted_bipred
        bw.push_bits(1, 0); // long_term_ref_pics
        bw.push_bits(1, 0); // inter_layer_pred
        bw.push_bits(1, 0);
        bw.push_bits(1, 1); // rpl1_same_as_rpl0
        bw.push_ue(0); // num_ref_pic_lists = 0
        bw.push_bits(1, 0);
        bw.push_bits(1, 0); // temporal_mvp
        bw.push_bits(1, 0); // amvr
        bw.push_bits(1, 0); // bdof
        bw.push_bits(1, 0);
        bw.push_bits(1, 0); // dmvr
        bw.push_bits(1, 0); // mmvd
        bw.push_ue(1); // six_minus_max_num_merge_cand -> MaxNumMergeCand = 5
        bw.push_bits(1, 0);
        bw.push_bits(1, 0); // affine
        bw.push_bits(2, 0);
        bw.push_bits(1, 0); // gpm
        bw.push_ue(0);
        bw.push_bits(3, 0);
        bw.push_bits(1, 0); // chroma != 0
        bw.push_bits(2, 0); // chroma == 1
        bw.push_bits(1, 0); // palette
        bw.push_bits(1, 0); // ibc
        bw.push_bits(1, 0); // ladf
        bw.push_bits(1, 0); // scaling_list
        bw.push_bits(2, 0);
        bw.push_bits(1, 0); // virtual_boundaries

        // timing_hrd_params_present_flag = 1
        bw.push_bits(1, 1);
        bw.push_bits(32, 1001); // num_units_in_tick
        bw.push_bits(32, 60000); // time_scale
        bw.push_bits(1, 0); // nal_hrd
        bw.push_bits(1, 0); // vcl_hrd
        // ols_timing_hrd_parameters (1 sublayer)
        bw.push_bits(1, 1); // fixed_pic_rate_general_flag

        bw.push_bits(1, 0);
        // VUI present = 1
        bw.push_bits(1, 1);
        bw.push_ue(10);
        bw.align();
        bw.push_bits(1, 1); // progressive
        bw.push_bits(1, 0); // interlaced
        bw.push_bits(2, 0);
        bw.push_bits(1, 1); // aspect_ratio_info_present
        bw.push_bits(1, 1);
        bw.push_bits(8, 1); // 1:1
        bw.push_bits(1, 0); // overscan
        bw.push_bits(1, 1); // colour_description_present
        bw.push_bits(8, 1); // BT.709
        bw.push_bits(8, 1); // BT.709
        bw.push_bits(8, 1); // BT.709
        bw.push_bits(1, 0); // limited range
        bw.push_bits(1, 0); // chroma_loc

        bw.finish()
    }

    fn build_minimal_pps_nal() -> Vec<u8> {
        let mut bw = TestBitWriter::new();
        bw.push_bits(2, 0);
        bw.push_bits(6, 0);
        bw.push_bits(5, H266NalUnitType::Pps as u32);
        bw.push_bits(3, 1);
        bw.push_bits(6, 3); // pps_id = 3
        bw.push_bits(4, 0); // sps_id = 0
        bw.push_bits(1, 0);
        bw.push_ue(1920);
        bw.push_ue(1088);
        bw.push_bits(1, 0);
        bw.finish()
    }

    #[test]
    fn test_nal_header_and_xps_id() {
        let sps_nal = build_minimal_sps_nal();
        let pps_nal = build_minimal_pps_nal();
        assert_eq!(h266_get_nal_type(&sps_nal), Some(H266NalUnitType::Sps));
        assert_eq!(h266_get_nal_layer(&sps_nal), Some(0));
        assert_eq!(h266_get_xps_id(&pps_nal), Some(3));
        assert_eq!(h266_get_xps_id(&sps_nal), Some(2));
        // VPS with ID 0 is invalid per spec
        let vps_id_zero = [0x00, (H266NalUnitType::Vps as u8) << 3 | 1, 0x00];
        assert_eq!(h266_get_xps_id(&vps_id_zero), None);
        assert!(h266_is_vvcc(&[0xFE, 0x00]));
        assert!(!h266_is_vvcc(&[0x01, 0x00]));
    }

    #[test]
    fn test_decode_sps_pps_and_getters() {
        let sps_nal = build_minimal_sps_nal();
        let pps_nal = build_minimal_pps_nal();
        let sps = h266_decode_sps(&sps_nal, true).expect("SPS should decode");
        let pps = h266_decode_pps(&pps_nal, true).expect("PPS should decode");

        assert_eq!(h266_get_sps_vps_id(&sps), 1);
        assert_eq!(h266_get_pps_sps_id(&pps), 0);
        assert_eq!(pps.pps_pic_parameter_set_id, 3);
        assert_eq!(
            h266_get_profile_tier_level(None, Some(&sps)),
            Some((H266GeneralProfileIdc::Main10 as u8, 67))
        );
        assert_eq!(
            h266_get_picture_size(&sps),
            Some(H266PictureSize {
                ox: 0,
                oy: 0,
                w: 1920,
                h: 1088,
                vw: 1920,
                vh: 1080,
            })
        );
        assert_eq!(h266_get_frame_rate(&sps, None), Some((60000, 1001)));
        assert_eq!(h266_get_aspect_ratio(&sps), Some((1, 1)));
        assert_eq!(h266_get_chroma_luma(&sps), (1, 10, 10));
        assert_eq!(
            h266_get_colorimetry(&sps),
            Some(H266Colorimetry {
                primaries: VideoColorPrimaries::Bt709,
                transfer: VideoTransferFunc::Bt709,
                colorspace: VideoColorSpace::Bt709,
                full_range: VideoColorRange::Limited,
            })
        );
    }

    #[test]
    fn test_picture_header_and_poc_wraparound() {
        let sps_nal = build_minimal_sps_nal();
        let pps_nal = build_minimal_pps_nal();
        let sps = h266_decode_sps(&sps_nal, true).unwrap();
        let pps = h266_decode_pps(&pps_nal, true).unwrap();

        let make_ph = |nal_type: H266NalUnitType, inter_allowed: bool, poc_lsb: u32| -> Vec<u8> {
            let mut bw = TestBitWriter::new();
            bw.push_bits(8, 0);
            bw.push_bits(5, nal_type as u32);
            bw.push_bits(3, 1); // tid_plus1 = 1
            bw.push_bits(1, u32::from(nal_type == H266NalUnitType::IdrWRadl));
            bw.push_bits(1, 0); // ph_non_ref_pic_flag
            if nal_type == H266NalUnitType::IdrWRadl {
                bw.push_bits(1, 0); // ph_gdr_pic_flag
            }
            bw.push_bits(1, u32::from(inter_allowed));
            if inter_allowed {
                bw.push_bits(1, 1); // ph_intra_slice_allowed_flag
            }
            bw.push_ue(3); // pps_id = 3
            bw.push_bits(8, poc_lsb); // log2_max_poc_lsb = 4 + 4 = 8
            bw.finish()
        };

        let lookup = |pps_id: u8| -> H266MatchedXps<'_> {
            assert_eq!(pps_id, 3);
            H266MatchedXps {
                pps: Some(&pps),
                sps: Some(&sps),
                vps: None,
            }
        };

        let mut ctx = H266PocCtx::default();
        let idr_bytes = make_ph(H266NalUnitType::IdrWRadl, false, 0);
        let idr_ph = h266_decode_picture_header(&idr_bytes, true, lookup).unwrap();
        assert_eq!(h266_get_slice_type(&idr_ph), H266SliceType::I);
        assert_eq!(h266_compute_picture_order_count(&sps, &idr_ph, &mut ctx), 0);

        let p100_bytes = make_ph(H266NalUnitType::Trail, true, 100);
        let p100_ph = h266_decode_picture_header(&p100_bytes, true, lookup).unwrap();
        assert_eq!(h266_get_slice_type(&p100_ph), H266SliceType::Unk);
        assert_eq!(
            h266_compute_picture_order_count(&sps, &p100_ph, &mut ctx),
            100
        );

        let p200_bytes = make_ph(H266NalUnitType::Trail, true, 200);
        let p200_ph = h266_decode_picture_header(&p200_bytes, true, lookup).unwrap();
        assert_eq!(
            h266_compute_picture_order_count(&sps, &p200_ph, &mut ctx),
            200
        );

        // Wrap around MaxPicOrderCntLsb = 256: lsb=10 after prev=200 => orderDiff=-190 <= -128 => msb += 256 => 266
        let p10_bytes = make_ph(H266NalUnitType::Trail, true, 10);
        let p10_ph = h266_decode_picture_header(&p10_bytes, true, lookup).unwrap();
        assert_eq!(
            h266_compute_picture_order_count(&sps, &p10_ph, &mut ctx),
            266
        );
    }

    #[test]
    fn test_dcr_roundtrip_and_annexb() {
        let sps_nal = build_minimal_sps_nal();
        let pps_nal = build_minimal_pps_nal();

        let mut params = H266DcrParams::default();
        h266_add_nal_to_params(&sps_nal, &mut params);
        h266_add_nal_to_params(&pps_nal, &mut params);

        let dcr = h266_create_decoder_configuration_record(&params, true)
            .expect("DCR creation should succeed");
        assert!(h266_is_vvcc(&dcr));

        let mut parsed = H266DcrParams {
            values: Some(H266DcrValues::default()),
            ..Default::default()
        };
        assert!(h266_parse_decoder_configuration_record(&dcr, &mut parsed));
        let vals = parsed.values.as_ref().unwrap();
        assert_eq!(vals.nal_length_size, 4);
        assert_eq!(vals.max_picture_width, 1920);
        assert_eq!(vals.max_picture_height, 1080);
        assert_eq!(vals.ptl.general_profile_idc, H266GeneralProfileIdc::Main10 as u8);
        assert_eq!(parsed.sps, vec![sps_nal.clone()]);
        assert_eq!(parsed.pps, vec![pps_nal.clone()]);

        let annexb = h266_create_annexb_extradata_from_params(&parsed);
        assert_eq!(
            annexb.len(),
            4 + sps_nal.len() + 4 + pps_nal.len()
        );
        assert_eq!(&annexb[0..4], &[0, 0, 0, 1]);
        assert_eq!(&annexb[4..4 + sps_nal.len()], sps_nal.as_slice());
        assert_eq!(
            &annexb[4 + sps_nal.len()..8 + sps_nal.len()],
            &[0, 0, 0, 1]
        );
    }
}
