//! Pure-Rust port of `videolan/vlc` `modules/codec/hxxx_helper.c` (and its
//! companion declarations in `modules/codec/hxxx_helper.h`).
//!
//! Upstream source: `modules/codec/hxxx_helper.c`
//! Copyright (C) 2017 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the Free
//! Software Foundation; either version 2.1 of the License, or (at your option)
//! any later version.
//!
//! This module provides Annex B / `avcC` / `hvcC` bitstream helpers for H.264
//! (AVC) and H.265 (HEVC) decoders:
//! - Parsing and caching VPS/SPS/PPS/SPS-Ext and HEVC prefix/suffix SEI NALs
//! - Parsing `avcC` and `hvcC` decoder configuration records as well as Annex B
//!   extradata
//! - Converting between Annex B start-code framing and length-prefixed xVC
//!   framing (`hxxx_annexb_to_xvc`, `h264_avc_to_annexb`)
//! - Rebuilding Annex B or `avcC`/`hvcC` extradata chains and blocks
//! - Tracking active SPS/VPS selection and configuration version changes
//! - Querying picture geometry, SAR, profile/level, chroma/bit-depth, and
//!   ISO/IEC 23001-8 colorimetry from the active SPS.

#![allow(dead_code)]

use crate::prelude::*;

/// FourCC for H.264 / AVC (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// FourCC for H.265 / HEVC (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");

/// 4-byte Annex B start code (`00 00 00 01`).
pub const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// Maximum H.264 SPS ID (`H264_SPS_ID_MAX`).
pub const H264_SPS_ID_MAX: usize = 31;
/// Maximum H.264 PPS ID (`H264_PPS_ID_MAX`).
pub const H264_PPS_ID_MAX: usize = 255;
/// Maximum H.264 SPS extension ID (`H264_SPSEXT_ID_MAX`).
pub const H264_SPSEXT_ID_MAX: usize = H264_SPS_ID_MAX;
/// Number of H.264 SPS slots (`H264_MAX_NUM_SPS`).
pub const H264_MAX_NUM_SPS: usize = H264_SPS_ID_MAX + 1;
/// Number of H.264 PPS slots (`H264_MAX_NUM_PPS`).
pub const H264_MAX_NUM_PPS: usize = H264_PPS_ID_MAX + 1;
/// Number of H.264 SPS extension slots (`H264_MAX_NUM_SPSEXT`).
pub const H264_MAX_NUM_SPSEXT: usize = H264_SPSEXT_ID_MAX + 1;
/// Minimum valid size of an `avcC` decoder configuration record (`H264_MIN_AVCC_SIZE`).
pub const H264_MIN_AVCC_SIZE: usize = 7;

/// Maximum HEVC VPS ID (`HEVC_VPS_ID_MAX`).
pub const HEVC_VPS_ID_MAX: usize = 15;
/// Maximum HEVC SPS ID (`HEVC_SPS_ID_MAX`).
pub const HEVC_SPS_ID_MAX: usize = 15;
/// Maximum HEVC PPS ID (`HEVC_PPS_ID_MAX`).
pub const HEVC_PPS_ID_MAX: usize = 63;
/// Number of HEVC VPS slots (`HEVC_MAX_NUM_VPS`).
pub const HEVC_MAX_NUM_VPS: usize = HEVC_VPS_ID_MAX + 1;
/// Number of HEVC SPS slots (`HEVC_MAX_NUM_SPS`).
pub const HEVC_MAX_NUM_SPS: usize = HEVC_SPS_ID_MAX + 1;
/// Number of HEVC PPS slots (`HEVC_MAX_NUM_PPS`).
pub const HEVC_MAX_NUM_PPS: usize = HEVC_PPS_ID_MAX + 1;
/// Minimum valid size of an `hvcC` decoder configuration record (`HEVC_MIN_HVCC_SIZE`).
pub const HEVC_MIN_HVCC_SIZE: usize = 23;

/// Maximum cached HEVC SEI NAL units (`HXXX_HELPER_SEI_COUNT`).
pub const HXXX_HELPER_SEI_COUNT: usize = 16;

// H.264 profile constants (`PROFILE_H264_*`).
pub const PROFILE_H264_BASELINE: u8 = 66;
pub const PROFILE_H264_MAIN: u8 = 77;
pub const PROFILE_H264_EXTENDED: u8 = 88;
pub const PROFILE_H264_HIGH: u8 = 100;
pub const PROFILE_H264_HIGH_10: u8 = 110;
pub const PROFILE_H264_HIGH_422: u8 = 122;
pub const PROFILE_H264_HIGH_444: u8 = 144;
pub const PROFILE_H264_HIGH_444_PREDICTIVE: u8 = 244;
pub const PROFILE_H264_CAVLC_INTRA: u8 = 44;
pub const PROFILE_H264_SVC_BASELINE: u8 = 83;
pub const PROFILE_H264_SVC_HIGH: u8 = 86;
pub const PROFILE_H264_MVC_MULTIVIEW_HIGH: u8 = 118;
pub const PROFILE_H264_MVC_STEREO_HIGH: u8 = 128;
pub const PROFILE_H264_MFC_HIGH: u8 = 134;
pub const PROFILE_H264_MVC_MULTIVIEW_DEPTH_HIGH: u8 = 138;
pub const PROFILE_H264_MVC_ENHANCED_MULTIVIEW_DEPTH_HIGH: u8 = 139;

const H264_LEVEL_NUMBER_1_B: u16 = 9;
const H264_LEVEL_NUMBER_1_1: u16 = 11;

const HEVC_MAX_SUBLAYERS: usize = 8;
const HEVC_MAX_SHORT_TERM_REF_PIC_SET: usize = 65;
const HEVC_MAX_LONG_TERM_REF_PIC_SET: usize = 33;

/// H.264 NAL unit types (`enum h264_nal_unit_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum H264NalUnitType {
    Unknown = 0,
    Slice = 1,
    SliceDpa = 2,
    SliceDpb = 3,
    SliceDpc = 4,
    SliceIdr = 5,
    Sei = 6,
    Sps = 7,
    Pps = 8,
    AuDelimiter = 9,
    EndOfSeq = 10,
    EndOfStream = 11,
    FillerData = 12,
    SpsExt = 13,
    Prefix = 14,
    SubsetSps = 15,
    DepthPs = 16,
    Reserved17 = 17,
    Reserved18 = 18,
    SliceWp = 19,
    SliceExt = 20,
    Slice3dExt = 21,
    Reserved22 = 22,
    Reserved23 = 23,
}

impl H264NalUnitType {
    /// Parses a 5-bit H.264 NAL unit type from the first NAL header byte.
    pub const fn from_nal_byte(byte: u8) -> Self {
        match byte & 0x1F {
            1 => Self::Slice,
            2 => Self::SliceDpa,
            3 => Self::SliceDpb,
            4 => Self::SliceDpc,
            5 => Self::SliceIdr,
            6 => Self::Sei,
            7 => Self::Sps,
            8 => Self::Pps,
            9 => Self::AuDelimiter,
            10 => Self::EndOfSeq,
            11 => Self::EndOfStream,
            12 => Self::FillerData,
            13 => Self::SpsExt,
            14 => Self::Prefix,
            15 => Self::SubsetSps,
            16 => Self::DepthPs,
            17 => Self::Reserved17,
            18 => Self::Reserved18,
            19 => Self::SliceWp,
            20 => Self::SliceExt,
            21 => Self::Slice3dExt,
            22 => Self::Reserved22,
            23 => Self::Reserved23,
            _ => Self::Unknown,
        }
    }
}

/// HEVC NAL unit type constants (`enum hevc_nal_unit_type_e`).
pub mod hevc_nal_type {
    pub const TRAIL_N: u8 = 0;
    pub const TRAIL_R: u8 = 1;
    pub const BLA_W_LP: u8 = 16;
    pub const BLA_W_RADL: u8 = 17;
    pub const BLA_N_LP: u8 = 18;
    pub const IDR_W_RADL: u8 = 19;
    pub const IDR_N_LP: u8 = 20;
    pub const CRA: u8 = 21;
    pub const IRAP_VCL22: u8 = 22;
    pub const IRAP_VCL23: u8 = 23;
    pub const VPS: u8 = 32;
    pub const SPS: u8 = 33;
    pub const PPS: u8 = 34;
    pub const AUD: u8 = 35;
    pub const EOS: u8 = 36;
    pub const EOB: u8 = 37;
    pub const FD: u8 = 38;
    pub const PREF_SEI: u8 = 39;
    pub const SUFF_SEI: u8 = 40;
}

/// Video color primaries (`video_color_primaries_t`).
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

/// Video transfer function (`video_transfer_func_t`).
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

/// Video color space / YCbCr matrix (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Picture dimension and crop result from `hxxx_helper_get_current_picture_size`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PictureSize {
    pub ox: u32,
    pub oy: u32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

/// Chroma format and bit-depth tuple from `hxxx_helper_get_chroma_chroma`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ChromaLumaInfo {
    pub chroma_format: u8,
    pub depth_luma: u8,
    pub depth_chroma: u8,
}

/// Colorimetry metadata from `hxxx_helper_get_colorimetry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Colorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub colorspace: VideoColorSpace,
    pub full_range: VideoColorRange,
}

fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::Fcc1953,
        5 => VideoColorPrimaries::Bt601_625,
        6 | 7 => VideoColorPrimaries::Bt601_525,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => VideoColorPrimaries::Bt601_625, // EBU 3213
        _ => VideoColorPrimaries::Undef,
    }
}

fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 | 6 | 14 | 15 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// Bitstream reader supporting optional H.26x EP3B (`00 00 03`) removal.
#[derive(Debug, Clone)]
struct BitReader<'a> {
    data: &'a [u8],
    byte_idx: usize,
    cur_byte: u8,
    bits_left: u8,
    escaped: bool,
    ep3b_prev: u32,
    started: bool,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], escaped: bool) -> Self {
        Self {
            data,
            byte_idx: 0,
            cur_byte: 0,
            bits_left: 0,
            escaped,
            ep3b_prev: 0,
            started: false,
            error: false,
        }
    }

    fn next_byte(&mut self) -> Option<u8> {
        if !self.started {
            self.started = true;
            if self.data.is_empty() {
                self.error = true;
                return None;
            }
            self.byte_idx = 0;
            return Some(self.data[0]);
        }

        let mut next = self.byte_idx + 1;
        if next >= self.data.len() {
            self.byte_idx = self.data.len();
            self.error = true;
            return None;
        }

        let mut b = self.data[next];
        if self.escaped {
            self.ep3b_prev = (self.ep3b_prev << 1) | u32::from(b == 0);
            if b == 0x03 && next + 1 < self.data.len() && (self.ep3b_prev & 0x06) == 0x06 {
                next += 1;
                b = self.data[next];
                self.ep3b_prev = u32::from(b == 0);
            }
        }
        self.byte_idx = next;
        Some(b)
    }

    fn is_eof(&self) -> bool {
        self.bits_left == 0 && (if self.started { self.byte_idx + 1 >= self.data.len() } else { self.data.is_empty() })
    }

    fn has_error(&self) -> bool {
        self.error
    }

    fn read_bit(&mut self) -> u32 {
        self.read_bits(1)
    }

    fn read_bits(&mut self, mut count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        if count > 32 {
            self.skip_bits(count - 32);
            count = 32;
        }
        let mut result: u32 = 0;
        while count > 0 {
            if self.bits_left == 0 {
                let Some(b) = self.next_byte() else {
                    return 0;
                };
                self.cur_byte = b;
                self.bits_left = 8;
            }
            let take = count.min(u32::from(self.bits_left));
            let shift = u32::from(self.bits_left) - take;
            let mask = if take == 8 { 0xFF } else { (1u32 << take) - 1 };
            let bits = (u32::from(self.cur_byte) >> shift) & mask;
            result = (result << take) | bits;
            self.bits_left -= take as u8;
            count -= take;
        }
        result
    }

    fn skip_bits(&mut self, mut count: u32) {
        while count > 0 {
            if self.bits_left == 0 {
                let Some(b) = self.next_byte() else {
                    return;
                };
                self.cur_byte = b;
                self.bits_left = 8;
            }
            let take = count.min(u32::from(self.bits_left));
            self.bits_left -= take as u8;
            count -= take;
        }
    }

    fn read_ue(&mut self) -> u32 {
        let mut leading_zeros: u32 = 0;
        while !self.error {
            if self.read_bit() != 0 {
                break;
            }
            leading_zeros += 1;
            if leading_zeros >= 32 {
                self.error = true;
                return 0;
            }
        }
        if self.error || leading_zeros == 0 {
            return 0;
        }
        let suffix = self.read_bits(leading_zeros);
        if self.error {
            return 0;
        }
        let base = (1u64 << leading_zeros) - 1;
        let val = base + u64::from(suffix);
        if val > u64::from(u32::MAX) {
            self.error = true;
            0
        } else {
            val as u32
        }
    }

    fn read_se(&mut self) -> i32 {
        let ue = self.read_ue();
        if ue == 0 {
            0
        } else if (ue & 1) != 0 {
            ((ue + 1) >> 1) as i32
        } else {
            -((ue >> 1) as i32)
        }
    }
}

/// H.264 crop offsets.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264FrameCrop {
    pub left_offset: u32,
    pub right_offset: u32,
    pub top_offset: u32,
    pub bottom_offset: u32,
}

/// H.264 VUI parameters parsed from SPS.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264Vui {
    pub sar_num: i32,
    pub sar_den: i32,
    pub full_range: bool,
    pub colour_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coefficients: u8,
    pub timing_info_present_flag: bool,
    pub num_units_in_tick: u32,
    pub time_scale: u32,
    pub fixed_frame_rate: bool,
    pub pic_struct_present_flag: bool,
    pub hrd_parameters_present_flag: bool,
    pub cpb_removal_delay_length_minus1: u8,
    pub dpb_output_delay_length_minus1: u8,
    pub bitstream_restriction_flag: u8,
    pub max_num_reorder_frames: u8,
    pub max_dec_frame_buffering: u8,
}

/// Decoded H.264 Sequence Parameter Set (`h264_sequence_parameter_set_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct H264Sps {
    pub id: u8,
    pub profile: u8,
    pub level: u8,
    pub constraint_set_flags: u8,
    pub chroma_idc: u8,
    pub bit_depth_luma: u8,
    pub bit_depth_chroma: u8,
    pub separate_colour_planes_flag: u8,
    pub pic_width_in_mbs_minus1: u32,
    pub pic_height_in_map_units_minus1: u32,
    pub frame_crop: H264FrameCrop,
    pub frame_mbs_only_flag: u8,
    pub mb_adaptive_frame_field_flag: u8,
    pub log2_max_frame_num: u32,
    pub pic_order_cnt_type: u32,
    pub delta_pic_order_always_zero_flag: i32,
    pub offset_for_non_ref_pic: i32,
    pub offset_for_top_to_bottom_field: i32,
    pub num_ref_frames_in_pic_order_cnt_cycle: u32,
    pub offset_for_ref_frame: Vec<i32>,
    pub log2_max_pic_order_cnt_lsb: u32,
    pub vui_parameters_present_flag: bool,
    pub vui: H264Vui,
}

/// Decoded H.264 Picture Parameter Set (`h264_picture_parameter_set_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264Pps {
    pub id: u8,
    pub sps_id: u8,
    pub pic_order_present_flag: u8,
    pub redundant_pic_present_flag: u8,
    pub weighted_pred_flag: u8,
    pub weighted_bipred_idc: u8,
    pub num_ref_idx_l01_default_active_minus1: [u32; 2],
}

/// Decoded H.264 Sequence Parameter Set Extension (`h264_sequence_parameter_set_extension_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264SpsExtension {
    pub sps_id: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct H26xConfWindow {
    left_offset: u32,
    right_offset: u32,
    top_offset: u32,
    bottom_offset: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct H26xAspectRatio {
    aspect_ratio_idc: u8,
    sar_width: u16,
    sar_height: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct H26xColourDescription {
    colour_primaries: u8,
    transfer_characteristics: u8,
    matrix_coeffs: u8,
    full_range_flag: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct HevcInnerProfileTierLevel {
    profile_space: u8,
    tier_flag: u8,
    profile_idc: u8,
    profile_compatibility_flag: u32,
    progressive_source_flag: u8,
    interlaced_source_flag: u8,
    non_packed_constraint_flag: u8,
    frame_only_constraint_flag: u8,
    max_12bit_constraint_flag: u8,
    max_10bit_constraint_flag: u8,
    max_8bit_constraint_flag: u8,
    max_422chroma_constraint_flag: u8,
    max_420chroma_constraint_flag: u8,
    max_monochrome_constraint_flag: u8,
    intra_constraint_flag: u8,
    one_picture_only_constraint_flag: u8,
    lower_bit_rate_constraint_flag: u8,
    max_14bit_constraint_flag: u8,
    inbld_flag: u8,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
struct HevcProfileTierLevel {
    general: HevcInnerProfileTierLevel,
    general_level_idc: u8,
    sublayer_profile_present_flag: u8,
    sublayer_level_present_flag: u8,
    sub_layer: [HevcInnerProfileTierLevel; HEVC_MAX_SUBLAYERS],
    sub_layer_level_idc: [u8; HEVC_MAX_SUBLAYERS],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct HevcVuiParameters {
    aspect_ratio_info_present_flag: u8,
    ar: H26xAspectRatio,
    overscan_info_present_flag: u8,
    overscan_appropriate_flag: u8,
    video_signal_type_present_flag: u8,
    video_format: u8,
    colour_description_present_flag: u8,
    colour: H26xColourDescription,
    chroma_loc_info_present_flag: u8,
    sample_loc_type_top_field: u32,
    sample_loc_type_bottom_field: u32,
    neutral_chroma_indication_flag: u8,
    field_seq_flag: u8,
    frame_field_info_present_flag: u8,
    default_display_window_flag: u8,
    def_disp: H26xConfWindow,
    vui_timing_info_present_flag: u8,
    vui_num_units_in_tick: u32,
    vui_time_scale: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct HevcSubLayerOrdering {
    dec_pic_buffering_minus1: u32,
    num_reorder_pics: u32,
    latency_increase_plus1: u32,
}

/// Decoded HEVC Video Parameter Set (`hevc_video_parameter_set_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HevcVps {
    pub vps_video_parameter_set_id: u8,
    pub vps_base_layer_internal_flag: u8,
    pub vps_base_layer_available_flag: u8,
    pub vps_max_layers_minus1: u8,
    pub vps_max_sub_layers_minus1: u8,
    pub vps_temporal_id_nesting_flag: u8,
    profile_tier_level: HevcProfileTierLevel,
    pub vps_sub_layer_ordering_info_present_flag: u8,
    vps_max: [HevcSubLayerOrdering; 1 + HEVC_MAX_SUBLAYERS],
    pub vps_max_layer_id: u8,
    pub vps_num_layer_set_minus1: u32,
    pub vps_timing_info_present_flag: u8,
    pub vps_num_units_in_tick: u32,
    pub vps_time_scale: u32,
}

/// Decoded HEVC Sequence Parameter Set (`hevc_sequence_parameter_set_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HevcSps {
    pub sps_video_parameter_set_id: u8,
    pub sps_max_sub_layers_minus1: u8,
    pub sps_temporal_id_nesting_flag: u8,
    profile_tier_level: HevcProfileTierLevel,
    pub sps_seq_parameter_set_id: u32,
    pub chroma_format_idc: u32,
    pub separate_colour_plane_flag: u8,
    pub pic_width_in_luma_samples: u32,
    pub pic_height_in_luma_samples: u32,
    pub conformance_window_flag: u8,
    conf_win: H26xConfWindow,
    pub bit_depth_luma_minus8: u32,
    pub bit_depth_chroma_minus8: u32,
    pub log2_max_pic_order_cnt_lsb_minus4: u32,
    pub sps_sub_layer_ordering_info_present_flag: u8,
    sps_max: [HevcSubLayerOrdering; 1 + HEVC_MAX_SUBLAYERS],
    pub log2_min_luma_coding_block_size_minus3: u32,
    pub log2_diff_max_min_luma_coding_block_size: u32,
    pub log2_min_luma_transform_block_size_minus2: u32,
    pub log2_diff_max_min_luma_transform_block_size: u32,
    pub max_transform_hierarchy_depth_inter: u32,
    pub max_transform_hierarchy_depth_intra: u32,
    pub scaling_list_enabled: u8,
    pub sps_scaling_list_data_present_flag: u8,
    pub amp_enabled_flag: u8,
    pub sample_adaptive_offset_enabled_flag: u8,
    pub pcm_enabled_flag: u8,
    pub pcm_sample_bit_depth_luma_minus1: u8,
    pub pcm_sample_bit_depth_chroma_minus1: u8,
    pub log2_min_pcm_luma_coding_block_size_minus3: u32,
    pub log2_diff_max_min_pcm_luma_coding_block_size: u32,
    pub pcm_loop_filter_disabled_flag: u8,
    pub num_short_term_ref_pic_sets: u32,
    pub long_term_ref_pics_present_flag: u8,
    pub num_long_term_ref_pics_sps: u32,
    pub sps_temporal_mvp_enabled_flag: u8,
    pub strong_intra_smoothing_enabled_flag: u8,
    pub vui_parameters_present_flag: u8,
    vui: HevcVuiParameters,
}

/// Decoded HEVC Picture Parameter Set (`hevc_picture_parameter_set_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HevcPps {
    pub pps_pic_parameter_set_id: u32,
    pub pps_seq_parameter_set_id: u32,
    pub dependent_slice_segments_enabled_flag: u8,
    pub output_flag_present_flag: u8,
    pub num_extra_slice_header_bits: u8,
    pub sign_data_hiding_enabled_flag: u8,
    pub cabac_init_present_flag: u8,
    pub num_ref_idx_l0_default_active_minus1: u32,
    pub num_ref_idx_l1_default_active_minus1: u32,
    pub init_qp_minus26: i32,
    pub constrained_intra_pred_flag: u8,
    pub transform_skip_enabled_flag: u8,
    pub cu_qp_delta_enabled_flag: u8,
    pub diff_cu_qp_delta_depth: u32,
    pub pps_cb_qp_offset: i32,
    pub pps_cr_qp_offset: i32,
    pub pic_slice_level_chroma_qp_offsets_present_flag: u8,
    pub weighted_pred_flag: u8,
    pub weighted_bipred_flag: u8,
    pub transquant_bypass_enable_flag: u8,
    pub tiles_enabled_flag: u8,
    pub entropy_coding_sync_enabled_flag: u8,
    pub num_tile_columns_minus1: u32,
    pub num_tile_rows_minus1: u32,
    pub uniform_spacing_flag: u8,
    pub loop_filter_across_tiles_enabled_flag: u8,
    pub pps_loop_filter_across_slices_enabled_flag: u8,
    pub deblocking_filter_control_present_flag: u8,
    pub deblocking_filter_override_enabled_flag: u8,
    pub pps_deblocking_filter_disabled_flag: u8,
    pub pps_beta_offset_div2: i32,
    pub pps_tc_offset_div2: i32,
    pub scaling_list_data_present_flag: u8,
    pub lists_modification_present_flag: u8,
    pub log2_parallel_merge_level_minus2: u32,
    pub slice_header_extension_present_flag: u8,
    pub pps_extension_present_flag: u8,
    pub pps_range_extension_flag: u8,
    pub pps_multilayer_extension_flag: u8,
    pub pps_3d_extension_flag: u8,
    pub pps_extension_5bits: u8,
}

/// Cached NAL buffer plus its optional parsed parameter-set representation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HxxxHelperNal<T> {
    pub data: Option<Vec<u8>>,
    pub parsed: Option<T>,
}

impl<T> Default for HxxxHelperNal<T> {
    fn default() -> Self {
        Self {
            data: None,
            parsed: None,
        }
    }
}

/// H.264 state within [`HxxxHelper`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct H264HelperState {
    pub sps_list: Vec<HxxxHelperNal<H264Sps>>,
    pub pps_list: Vec<HxxxHelperNal<H264Pps>>,
    pub spsext_list: Vec<HxxxHelperNal<H264SpsExtension>>,
    pub current_sps: u8,
    pub sps_count: u8,
    pub pps_count: u8,
    pub spsext_count: u8,
}

impl Default for H264HelperState {
    fn default() -> Self {
        Self {
            sps_list: vec![HxxxHelperNal::default(); H264_MAX_NUM_SPS],
            pps_list: vec![HxxxHelperNal::default(); H264_MAX_NUM_PPS],
            spsext_list: vec![HxxxHelperNal::default(); H264_MAX_NUM_SPSEXT],
            current_sps: 0,
            sps_count: 0,
            pps_count: 0,
            spsext_count: 0,
        }
    }
}

/// HEVC state within [`HxxxHelper`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HevcHelperState {
    pub sps_list: Vec<HxxxHelperNal<HevcSps>>,
    pub pps_list: Vec<HxxxHelperNal<HevcPps>>,
    pub vps_list: Vec<HxxxHelperNal<HevcVps>>,
    pub sei_list: Vec<HxxxHelperNal<()>>,
    pub current_sps: u8,
    pub current_vps: u8,
    pub sps_count: u8,
    pub pps_count: u8,
    pub vps_count: u8,
    pub sei_count: u8,
    pub previous_nal_type: u8,
}

impl Default for HevcHelperState {
    fn default() -> Self {
        Self {
            sps_list: vec![HxxxHelperNal::default(); HEVC_MAX_NUM_SPS],
            pps_list: vec![HxxxHelperNal::default(); HEVC_MAX_NUM_PPS],
            vps_list: vec![HxxxHelperNal::default(); HEVC_MAX_NUM_VPS],
            sei_list: vec![HxxxHelperNal::default(); HXXX_HELPER_SEI_COUNT],
            current_sps: 0,
            current_vps: 0,
            sps_count: 0,
            pps_count: 0,
            vps_count: 0,
            sei_count: 0,
            previous_nal_type: 0,
        }
    }
}

/// Annex B / `avcC` / `hvcC` helper state (`struct hxxx_helper`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HxxxHelper {
    pub codec: VlcFourcc,
    pub input_nal_length_size: u8,
    pub output_nal_length_size: u8,
    pub config_version_prev: u8,
    pub config_version: u8,
    pub h264: H264HelperState,
    pub hevc: HevcHelperState,
}

#[inline]
fn helper_nal_length_valid(nal_length_size: u8) -> bool {
    matches!(nal_length_size, 1 | 2 | 4)
}

#[inline]
fn hxxx_extra_is_annexb(extra: &[u8]) -> bool {
    extra.is_empty() || (extra.len() > 4 && extra[..4] == ANNEXB_STARTCODE4)
}

/// Checks if `buf` looks like an `avcC` configuration record (`h264_isavcC`).
#[inline]
pub fn h264_is_avcc(buf: &[u8]) -> bool {
    buf.len() >= H264_MIN_AVCC_SIZE && buf[0] != 0x00 && buf[1] != 0x00
}

/// Checks if `buf` looks like an `hvcC` configuration record (`hevc_ishvcC`).
#[inline]
pub fn hevc_is_hvcc(buf: &[u8]) -> bool {
    buf.len() >= HEVC_MIN_HVCC_SIZE && buf[0] != 0x00
}

/// Extracts `lengthSizeMinusOne + 1` from an `hvcC` configuration record (`hevc_getNALLengthSize`).
#[inline]
pub fn hevc_get_nal_length_size(hvcc: &[u8]) -> u8 {
    (hvcc[21] & 0x03) + 1
}

/// Extracts the 6-bit HEVC NAL unit type (`hevc_getNALType`).
#[inline]
pub fn hevc_get_nal_type(nal: &[u8]) -> u8 {
    (nal[0] & 0x7E) >> 1
}

/// Extracts the 6-bit HEVC `nuh_layer_id` (`hevc_getNALLayer`).
#[inline]
pub fn hevc_get_nal_layer(nal: &[u8]) -> u8 {
    ((nal[0] & 0x01) << 6) | (nal[1] >> 3)
}

/// Finds the byte offset of the first `00 00 01` Annex B start code in `data`.
fn find_annexb_startcode(data: &[u8]) -> Option<usize> {
    if data.len() < 3 {
        return None;
    }
    data.windows(3).position(|w| w == [0x00, 0x00, 0x01])
}

/// Strips any `[00...] 00 00 01` Annex B start code prefix (`hxxx_strip_AnnexB_startcode`).
pub fn hxxx_strip_annexb_startcode(mut data: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    while !data.is_empty() && data[0] <= 1 {
        let byte = data[0];
        bitflow = (bitflow << 1) | u32::from(byte == 0);
        data = &data[1..];
        if (bitflow & 0x01) == 0 {
            if (bitflow & 0x06) == 0x06 {
                return Some(data);
            }
            return None;
        }
    }
    None
}

/// Iterator over NAL units in either Annex B or length-prefixed xVC format.
struct HxxxIterator<'a> {
    data: &'a [u8],
    offset: usize,
    nal_length_size: u8,
}

impl<'a> HxxxIterator<'a> {
    fn new(data: &'a [u8], nal_length_size: u8) -> Self {
        let effective = if helper_nal_length_valid(nal_length_size) {
            nal_length_size
        } else {
            0
        };
        Self {
            data,
            offset: 0,
            nal_length_size: effective,
        }
    }

    fn next_xvc(&mut self) -> Option<&'a [u8]> {
        let len_size = usize::from(self.nal_length_size);
        if len_size == 0 || self.data.len().saturating_sub(self.offset) < len_size {
            return None;
        }
        let mut nal_size: usize = 0;
        for i in 0..len_size {
            nal_size = (nal_size << 8) | usize::from(self.data[self.offset + i]);
        }
        let start = self.offset + len_size;
        if nal_size > self.data.len() - start {
            return None;
        }
        let nal = &self.data[start..start + nal_size];
        self.offset = start + nal_size;
        Some(nal)
    }

    fn next_annexb(&mut self) -> Option<&'a [u8]> {
        let rel_start = find_annexb_startcode(&self.data[self.offset..])?;
        let head = self.offset + rel_start;
        let search_from = (head + 3).min(self.data.len());
        let mut end = match find_annexb_startcode(&self.data[search_from..]) {
            Some(rel_end) => search_from + rel_end,
            None => self.data.len(),
        };
        while end > head && self.data[end - 1] == 0 {
            end -= 1;
        }
        let raw = &self.data[head..end];
        self.offset = end;
        hxxx_strip_annexb_startcode(raw)
    }

    fn next_nal(&mut self) -> Option<&'a [u8]> {
        if self.nal_length_size != 0 {
            self.next_xvc()
        } else {
            self.next_annexb()
        }
    }
}

/// Converts AVC 4-byte length-prefixed NALs to Annex B start codes in-place (`h264_AVC_to_AnnexB`).
pub fn h264_avc_to_annexb(buf: &mut [u8], nal_length_size: u8) {
    if nal_length_size != 4 {
        return;
    }
    let mut pos = 0usize;
    while buf.len() - pos >= 4 {
        let nal_len = u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]);
        buf[pos] = 0;
        buf[pos + 1] = 0;
        buf[pos + 2] = 0;
        buf[pos + 3] = 1;
        pos += 4;
        if nal_len > i32::MAX as u32 {
            return;
        }
        let nal_len = nal_len as usize;
        if nal_len > buf.len() - pos {
            return;
        }
        pos += nal_len;
    }
}

/// Writes a big-endian NAL length prefix of size 1, 2, or 4 bytes.
fn write_nal_prefix(dst: &mut [u8], nal_length_size: u8, payload_len: usize) -> bool {
    match nal_length_size {
        4 => {
            let Ok(v) = u32::try_from(payload_len) else {
                return false;
            };
            dst[..4].copy_from_slice(&v.to_be_bytes());
            true
        }
        2 => {
            let Ok(v) = u16::try_from(payload_len) else {
                return false;
            };
            dst[..2].copy_from_slice(&v.to_be_bytes());
            true
        }
        1 => {
            let Ok(v) = u8::try_from(payload_len) else {
                return false;
            };
            dst[0] = v;
            true
        }
        _ => false,
    }
}

/// Converts an Annex B framed [`VlcFrame`] into length-prefixed xVC framing (`hxxx_AnnexB_to_xVC`).
pub fn hxxx_annexb_to_xvc(mut frame: VlcFrame, nal_length_size: u8) -> Option<VlcFrame> {
    if !helper_nal_length_valid(nal_length_size) {
        return None;
    }
    if frame.data.is_empty() || frame.data[0] != 0 {
        return None;
    }

    struct NalMove {
        startcode_pos: usize,
        prefix_len: usize,
    }

    let mut nals = Vec::new();
    let mut bitflow: u32 = 0;
    for (idx, &byte) in frame.data.iter().enumerate() {
        bitflow <<= 1;
        if byte == 0 {
            bitflow |= 1;
        } else if byte == 0x01 && (bitflow & 0x06) == 0x06 {
            if (bitflow & 0x08) != 0 && idx >= 3 {
                nals.push(NalMove {
                    startcode_pos: idx - 3,
                    prefix_len: 4,
                });
            } else if idx >= 2 {
                nals.push(NalMove {
                    startcode_pos: idx - 2,
                    prefix_len: 3,
                });
            }
        }
    }

    if nals.is_empty() {
        return None;
    }

    let len_size = usize::from(nal_length_size);
    let can_modify_in_place = nal_length_size == 4 && nals.iter().all(|n| n.prefix_len == 4);

    if can_modify_in_place {
        let mut source_end = frame.data.len();
        for nal in nals.iter().rev() {
            let payload_start = nal.startcode_pos + nal.prefix_len;
            let payload_len = source_end - payload_start;
            if !write_nal_prefix(&mut frame.data[nal.startcode_pos..], nal_length_size, payload_len) {
                return None;
            }
            source_end = nal.startcode_pos;
        }
        return Some(frame);
    }

    let mut total_size = 0usize;
    let mut prev_end = frame.data.len();
    for nal in nals.iter().rev() {
        let payload_start = nal.startcode_pos + nal.prefix_len;
        let payload_len = prev_end - payload_start;
        total_size = total_size.checked_add(len_size + payload_len)?;
        prev_end = nal.startcode_pos;
    }

    // Preserve any leading prefix bytes before the first startcode (always 0 here,
    // matching C `p_list[0].p - p_source`).
    let leading = nals[0].startcode_pos;
    let mut out = Vec::with_capacity(leading + total_size);
    out.extend_from_slice(&frame.data[..leading]);

    for i in 0..nals.len() {
        let payload_start = nals[i].startcode_pos + nals[i].prefix_len;
        let payload_end = if i + 1 < nals.len() {
            nals[i + 1].startcode_pos
        } else {
            frame.data.len()
        };
        let payload = &frame.data[payload_start..payload_end];
        let prefix_offset = out.len();
        out.resize(prefix_offset + len_size, 0);
        if !write_nal_prefix(&mut out[prefix_offset..], nal_length_size, payload.len()) {
            return None;
        }
        out.extend_from_slice(payload);
    }

    frame.data = out;
    Some(frame)
}

/// Extracts the SPS / PPS / SPS-Ext ID from an H.264 NAL unit (`h264_get_xps_id`).
pub fn h264_get_xps_id(nal: &[u8]) -> Option<u8> {
    if nal.len() < 2 {
        return None;
    }
    let (offset, max_id) = match H264NalUnitType::from_nal_byte(nal[0]) {
        H264NalUnitType::Sps => (1 + 3, H264_SPS_ID_MAX as u32),
        H264NalUnitType::Pps => (1, H264_PPS_ID_MAX as u32),
        H264NalUnitType::SpsExt => (1, H264_SPSEXT_ID_MAX as u32),
        _ => return None,
    };
    if nal.len() <= offset {
        return None;
    }
    let mut bs = BitReader::new(&nal[offset..], false);
    let id = bs.read_ue();
    if bs.has_error() || id > max_id {
        None
    } else {
        Some(id as u8)
    }
}

/// Extracts the VPS / SPS / PPS ID from an HEVC NAL unit (`hevc_get_xps_id`).
pub fn hevc_get_xps_id(nal: &[u8]) -> Option<u8> {
    if nal.len() < 3 {
        return None;
    }
    let nal_type = hevc_get_nal_type(nal);
    let mut bs = BitReader::new(&nal[2..], false);
    let id = if nal_type == hevc_nal_type::PPS {
        let v = bs.read_ue();
        if bs.has_error() || v > HEVC_PPS_ID_MAX as u32 {
            return None;
        }
        v as u8
    } else {
        let v = bs.read_bits(4) as u8;
        if bs.has_error() {
            return None;
        }
        if nal_type == hevc_nal_type::SPS {
            if usize::from(v) > HEVC_SPS_ID_MAX {
                return None;
            }
        } else if usize::from(v) > HEVC_VPS_ID_MAX {
            return None;
        }
        v
    };
    Some(id)
}

/// Decodes an H.264 SPS NAL unit (`h264_decode_sps`).
pub fn h264_decode_sps(nal: &[u8], escaped: bool) -> Option<H264Sps> {
    if nal.is_empty() {
        return None;
    }
    let mut bs = BitReader::new(nal, escaped);
    bs.skip_bits(8); // NAL header

    let mut sps = H264Sps::default();
    let profile_idc = bs.read_bits(8) as u8;
    sps.profile = profile_idc;
    sps.constraint_set_flags = bs.read_bits(8) as u8;
    sps.level = bs.read_bits(8) as u8;

    let sps_id = bs.read_ue();
    if sps_id > H264_SPS_ID_MAX as u32 {
        return None;
    }
    sps.id = sps_id as u8;

    if matches!(
        profile_idc,
        PROFILE_H264_HIGH
            | PROFILE_H264_HIGH_10
            | PROFILE_H264_HIGH_422
            | PROFILE_H264_HIGH_444
            | PROFILE_H264_HIGH_444_PREDICTIVE
            | PROFILE_H264_CAVLC_INTRA
            | PROFILE_H264_SVC_BASELINE
            | PROFILE_H264_SVC_HIGH
            | PROFILE_H264_MVC_MULTIVIEW_HIGH
            | PROFILE_H264_MVC_STEREO_HIGH
            | PROFILE_H264_MVC_MULTIVIEW_DEPTH_HIGH
            | PROFILE_H264_MVC_ENHANCED_MULTIVIEW_DEPTH_HIGH
            | PROFILE_H264_MFC_HIGH
    ) {
        let chroma_idc = bs.read_ue();
        if chroma_idc > 3 {
            return None;
        }
        sps.chroma_idc = chroma_idc as u8;
        if sps.chroma_idc == 3 {
            sps.separate_colour_planes_flag = bs.read_bit() as u8;
        } else {
            sps.separate_colour_planes_flag = 0;
        }
        let bit_depth_luma = bs.read_ue().saturating_add(8);
        if bit_depth_luma > 14 {
            return None;
        }
        sps.bit_depth_luma = bit_depth_luma as u8;
        let bit_depth_chroma = bs.read_ue().saturating_add(8);
        if bit_depth_chroma > 14 {
            return None;
        }
        sps.bit_depth_chroma = bit_depth_chroma as u8;
        bs.skip_bits(1); // qpprime_y_zero_transform_bypass_flag
        if bs.read_bit() != 0 {
            let list_count = if sps.chroma_idc != 3 { 8 } else { 12 };
            for i in 0..list_count {
                if bs.read_bit() == 0 {
                    continue;
                }
                let size_of_list = if i < 6 { 16 } else { 64 };
                let mut last_scale = 8i32;
                let mut next_scale = 8i32;
                for _ in 0..size_of_list {
                    if next_scale != 0 {
                        let delta = bs.read_se();
                        if !(-128..=127).contains(&delta) {
                            return None;
                        }
                        next_scale = (last_scale + delta + 256) % 256;
                    }
                    if next_scale != 0 {
                        last_scale = next_scale;
                    }
                }
            }
        }
    } else {
        sps.chroma_idc = 1;
        sps.bit_depth_luma = 8;
        sps.bit_depth_chroma = 8;
    }

    sps.log2_max_frame_num = bs.read_ue().min(12);
    sps.pic_order_cnt_type = bs.read_ue();
    if sps.pic_order_cnt_type > 2 {
        return None;
    }
    if sps.pic_order_cnt_type == 0 {
        sps.log2_max_pic_order_cnt_lsb = bs.read_ue().min(12);
    } else if sps.pic_order_cnt_type == 1 {
        sps.delta_pic_order_always_zero_flag = bs.read_bit() as i32;
        sps.offset_for_non_ref_pic = bs.read_se();
        sps.offset_for_top_to_bottom_field = bs.read_se();
        sps.num_ref_frames_in_pic_order_cnt_cycle = bs.read_ue();
        if sps.num_ref_frames_in_pic_order_cnt_cycle > 255 {
            return None;
        }
        sps.offset_for_ref_frame.clear();
        for _ in 0..sps.num_ref_frames_in_pic_order_cnt_cycle {
            sps.offset_for_ref_frame.push(bs.read_se());
        }
    }

    if bs.read_ue() > 16 {
        return None;
    }
    bs.skip_bits(1); // gaps_in_frame_num_value_allowed_flag

    sps.pic_width_in_mbs_minus1 = bs.read_ue();
    sps.pic_height_in_map_units_minus1 = bs.read_ue();
    sps.frame_mbs_only_flag = bs.read_bit() as u8;
    if sps.frame_mbs_only_flag == 0 {
        sps.mb_adaptive_frame_field_flag = bs.read_bit() as u8;
    }
    bs.skip_bits(1); // direct_8x8_inference_flag

    if bs.read_bit() != 0 {
        sps.frame_crop.left_offset = bs.read_ue();
        sps.frame_crop.right_offset = bs.read_ue();
        sps.frame_crop.top_offset = bs.read_ue();
        sps.frame_crop.bottom_offset = bs.read_ue();
    }

    sps.vui_parameters_present_flag = bs.read_bit() != 0;
    if sps.vui_parameters_present_flag {
        if bs.read_bit() != 0 {
            const SAR: [(i32, i32); 17] = [
                (0, 0),
                (1, 1),
                (12, 11),
                (10, 11),
                (16, 11),
                (40, 33),
                (24, 11),
                (20, 11),
                (32, 11),
                (80, 33),
                (18, 11),
                (15, 11),
                (64, 33),
                (160, 99),
                (4, 3),
                (3, 2),
                (2, 1),
            ];
            let sar_idc = bs.read_bits(8) as usize;
            let (w, h) = if sar_idc < SAR.len() {
                SAR[sar_idc]
            } else if sar_idc == 255 {
                (bs.read_bits(16) as i32, bs.read_bits(16) as i32)
            } else {
                (0, 0)
            };
            if w != 0 && h != 0 {
                sps.vui.sar_num = w;
                sps.vui.sar_den = h;
            } else {
                sps.vui.sar_num = 1;
                sps.vui.sar_den = 1;
            }
        }

        if bs.read_bit() != 0 {
            bs.skip_bits(1);
        }

        if bs.read_bit() != 0 {
            bs.skip_bits(3); // video_format
            sps.vui.full_range = bs.read_bit() != 0;
            if bs.read_bit() != 0 {
                sps.vui.colour_primaries = bs.read_bits(8) as u8;
                sps.vui.transfer_characteristics = bs.read_bits(8) as u8;
                sps.vui.matrix_coefficients = bs.read_bits(8) as u8;
            } else {
                sps.vui.colour_primaries = 2; // ISO_23001_8_CP_UNSPECIFIED
                sps.vui.transfer_characteristics = 2; // ISO_23001_8_TC_UNSPECIFIED
                sps.vui.matrix_coefficients = 2; // ISO_23001_8_MC_UNSPECIFIED
            }
        }

        if bs.read_bit() != 0 {
            bs.read_ue();
            bs.read_ue();
        }

        sps.vui.timing_info_present_flag = bs.read_bit() != 0;
        if sps.vui.timing_info_present_flag {
            sps.vui.num_units_in_tick = bs.read_bits(32);
            sps.vui.time_scale = bs.read_bits(32);
            sps.vui.fixed_frame_rate = bs.read_bit() != 0;
        }

        sps.vui.hrd_parameters_present_flag = false;
        for _ in 0..2 {
            if bs.read_bit() != 0 {
                sps.vui.hrd_parameters_present_flag = true;
                let count = bs.read_ue().saturating_add(1);
                if count > 31 {
                    return None;
                }
                bs.skip_bits(4);
                bs.skip_bits(4);
                for _ in 0..count {
                    bs.read_ue();
                    bs.read_ue();
                    bs.skip_bits(1);
                    if bs.has_error() {
                        return None;
                    }
                }
                bs.skip_bits(5);
                sps.vui.cpb_removal_delay_length_minus1 = bs.read_bits(5) as u8;
                sps.vui.dpb_output_delay_length_minus1 = bs.read_bits(5) as u8;
                bs.skip_bits(5);
            }
        }

        if sps.vui.hrd_parameters_present_flag {
            bs.skip_bits(1);
        }

        sps.vui.pic_struct_present_flag = bs.read_bit() != 0;
        sps.vui.bitstream_restriction_flag = bs.read_bit() as u8;
        if sps.vui.bitstream_restriction_flag != 0 {
            bs.skip_bits(1);
            bs.read_ue();
            bs.read_ue();
            bs.read_ue();
            bs.read_ue();
            sps.vui.max_num_reorder_frames = bs.read_ue() as u8;
            sps.vui.max_dec_frame_buffering = bs.read_ue() as u8;
        }
    }

    if bs.has_error() {
        None
    } else {
        Some(sps)
    }
}

/// Decodes an H.264 PPS NAL unit (`h264_decode_pps`).
pub fn h264_decode_pps(nal: &[u8], escaped: bool) -> Option<H264Pps> {
    if nal.is_empty() {
        return None;
    }
    let mut bs = BitReader::new(nal, escaped);
    bs.skip_bits(8); // NAL header

    let pps_id = bs.read_ue();
    let sps_id = bs.read_ue();
    if pps_id > H264_PPS_ID_MAX as u32 || sps_id > H264_SPS_ID_MAX as u32 {
        return None;
    }

    let mut pps = H264Pps {
        id: pps_id as u8,
        sps_id: sps_id as u8,
        ..H264Pps::default()
    };

    bs.skip_bits(1); // entropy_coding_mode_flag
    pps.pic_order_present_flag = bs.read_bit() as u8;

    let num_slice_groups_minus1 = bs.read_ue();
    if num_slice_groups_minus1 > 7 {
        return None;
    }
    if num_slice_groups_minus1 > 0 {
        let slice_group_map_type = bs.read_ue();
        if slice_group_map_type == 0 {
            for _ in 0..=num_slice_groups_minus1 {
                bs.read_ue();
            }
        } else if slice_group_map_type == 2 {
            for _ in 0..num_slice_groups_minus1 {
                bs.read_ue();
                bs.read_ue();
            }
        } else if (3..=5).contains(&slice_group_map_type) {
            bs.skip_bits(1);
            bs.read_ue();
        } else if slice_group_map_type == 6 {
            let pic_size = bs.read_ue().saturating_add(1);
            const CEIL_LOG2: [u32; 8] = [0, 1, 2, 2, 3, 3, 3, 3];
            let slice_group_size = CEIL_LOG2[num_slice_groups_minus1 as usize];
            bs.skip_bits(slice_group_size.saturating_mul(pic_size));
        }
    }

    pps.num_ref_idx_l01_default_active_minus1[0] = bs.read_ue();
    pps.num_ref_idx_l01_default_active_minus1[1] = bs.read_ue();
    if pps.num_ref_idx_l01_default_active_minus1[0] > 31
        || pps.num_ref_idx_l01_default_active_minus1[1] > 31
    {
        return None;
    }
    pps.weighted_pred_flag = bs.read_bit() as u8;
    pps.weighted_bipred_idc = bs.read_bits(2) as u8;
    bs.read_se();
    bs.read_se();
    bs.read_se();
    bs.skip_bits(1);
    bs.skip_bits(1);
    pps.redundant_pic_present_flag = bs.read_bit() as u8;

    Some(pps)
}

/// Decodes an H.264 SPS extension NAL unit (`h264_decode_sps_extension`).
pub fn h264_decode_sps_extension(nal: &[u8], escaped: bool) -> Option<H264SpsExtension> {
    if nal.is_empty() {
        return None;
    }
    let mut bs = BitReader::new(nal, escaped);
    bs.skip_bits(8);
    let sps_id = bs.read_ue();
    if sps_id > H264_SPSEXT_ID_MAX as u32 {
        return None;
    }
    Some(H264SpsExtension {
        sps_id: sps_id as u8,
    })
}

fn hevc_parse_inner_ptl(bs: &mut BitReader<'_>, inner: &mut HevcInnerProfileTierLevel) -> bool {
    inner.profile_space = bs.read_bits(2) as u8;
    inner.tier_flag = bs.read_bit() as u8;
    inner.profile_idc = bs.read_bits(5) as u8;
    inner.profile_compatibility_flag = bs.read_bits(32);
    inner.progressive_source_flag = bs.read_bit() as u8;
    inner.interlaced_source_flag = bs.read_bit() as u8;
    inner.non_packed_constraint_flag = bs.read_bit() as u8;
    inner.frame_only_constraint_flag = bs.read_bit() as u8;

    if (4..=10).contains(&inner.profile_idc) || (inner.profile_compatibility_flag & 0x0F70_0000) != 0 {
        inner.max_12bit_constraint_flag = bs.read_bit() as u8;
        inner.max_10bit_constraint_flag = bs.read_bit() as u8;
        inner.max_8bit_constraint_flag = bs.read_bit() as u8;
        inner.max_422chroma_constraint_flag = bs.read_bit() as u8;
        inner.max_420chroma_constraint_flag = bs.read_bit() as u8;
        inner.max_monochrome_constraint_flag = bs.read_bit() as u8;
        inner.intra_constraint_flag = bs.read_bit() as u8;
        inner.one_picture_only_constraint_flag = bs.read_bit() as u8;
        inner.lower_bit_rate_constraint_flag = bs.read_bit() as u8;
        if matches!(inner.profile_idc, 5 | 9 | 10)
            || (inner.profile_compatibility_flag & 0x0860_0000) != 0
        {
            inner.max_14bit_constraint_flag = bs.read_bit() as u8;
            bs.skip_bits(33);
        } else {
            bs.skip_bits(34);
        }
    } else if inner.profile_idc == 2 || (inner.profile_compatibility_flag & 0x2000_0000) != 0 {
        bs.skip_bits(7);
        inner.one_picture_only_constraint_flag = bs.read_bit() as u8;
        bs.skip_bits(35);
    } else {
        bs.skip_bits(43);
    }

    if (1..=5).contains(&inner.profile_idc)
        || inner.profile_idc == 9
        || (inner.profile_compatibility_flag & 0x7C40_0000) != 0
    {
        inner.inbld_flag = bs.read_bit() as u8;
    } else {
        bs.skip_bits(1);
    }

    !bs.has_error()
}

fn hevc_parse_ptl(
    bs: &mut BitReader<'_>,
    profile_present: bool,
    max_num_sub_layers_minus1: u8,
    ptl: &mut HevcProfileTierLevel,
) -> bool {
    if profile_present && !hevc_parse_inner_ptl(bs, &mut ptl.general) {
        return false;
    }
    if bs.has_error() {
        return false;
    }
    ptl.general_level_idc = bs.read_bits(8) as u8;
    if max_num_sub_layers_minus1 > 0 {
        if bs.is_eof() {
            return false;
        }
        for i in 0..8u8 {
            if i < max_num_sub_layers_minus1 {
                if bs.read_bit() != 0 {
                    ptl.sublayer_profile_present_flag |= 0x80 >> i;
                }
                if bs.read_bit() != 0 {
                    ptl.sublayer_level_present_flag |= 0x80 >> i;
                }
            } else {
                bs.skip_bits(2);
            }
        }
        for i in 0..usize::from(max_num_sub_layers_minus1) {
            if i >= HEVC_MAX_SUBLAYERS {
                return false;
            }
            if (ptl.sublayer_profile_present_flag & (0x80 >> i)) != 0
                && !hevc_parse_inner_ptl(bs, &mut ptl.sub_layer[i])
            {
                return false;
            }
            if (ptl.sublayer_level_present_flag & (0x80 >> i)) != 0 {
                if bs.is_eof() {
                    return false;
                }
                ptl.sub_layer_level_idc[i] = bs.read_bits(8) as u8;
            }
        }
    }
    !bs.has_error()
}

fn hevc_parse_scaling_list(bs: &mut BitReader<'_>) -> bool {
    for i in 0..4 {
        let step = if i == 3 { 3 } else { 1 };
        let mut j = 0;
        while j < 6 {
            if bs.read_bit() == 0 {
                bs.read_ue();
            } else {
                let mut next_coef = 8i32;
                let coef_num = 64usize.min(1usize << (4 + (i << 1)));
                if i > 1 {
                    next_coef = bs.read_se() + 8;
                }
                for _ in 0..coef_num {
                    next_coef = (next_coef + bs.read_se() + 256) % 256;
                }
            }
            j += step;
        }
    }
    !bs.has_error()
}

fn hevc_parse_st_ref_pic_set(
    bs: &mut BitReader<'_>,
    st_rps_idx: usize,
    num_short_term_ref_pic_sets: usize,
    sets: &mut [u32; HEVC_MAX_SHORT_TERM_REF_PIC_SET],
) -> bool {
    if st_rps_idx > 0 && bs.read_bit() != 0 {
        let mut delta_idx_minus_1 = 0usize;
        if st_rps_idx == num_short_term_ref_pic_sets {
            delta_idx_minus_1 = bs.read_ue() as usize;
            if delta_idx_minus_1 >= st_rps_idx {
                return false;
            }
        }
        if delta_idx_minus_1 == st_rps_idx {
            return false;
        }
        let _delta_rps_sign = bs.read_bit();
        let _abs_delta_rps_minus1 = bs.read_ue();
        let ref_rps_idx = st_rps_idx - delta_idx_minus_1 - 1;
        let num_delta_pocs = sets[ref_rps_idx];
        sets[st_rps_idx] = 0;
        for _ in 0..=num_delta_pocs {
            if bs.read_bit() == 0 {
                if bs.read_bit() != 0 {
                    sets[st_rps_idx] += 1;
                }
            } else {
                sets[st_rps_idx] += 1;
            }
        }
    } else {
        let num_negative_pics = bs.read_ue();
        let num_positive_pics = bs.read_ue();
        if bs.has_error()
            || num_negative_pics >= 16
            || num_positive_pics >= 16
            || num_negative_pics + num_positive_pics >= 16
        {
            return false;
        }
        for _ in 0..num_negative_pics {
            bs.read_ue();
            bs.skip_bits(1);
        }
        for _ in 0..num_positive_pics {
            bs.read_ue();
            bs.skip_bits(1);
        }
        sets[st_rps_idx] = num_positive_pics + num_negative_pics;
    }
    !bs.has_error()
}

fn hevc_parse_vui(bs: &mut BitReader<'_>, vui: &mut HevcVuiParameters, broken: bool) -> bool {
    vui.aspect_ratio_info_present_flag = bs.read_bit() as u8;
    if vui.aspect_ratio_info_present_flag != 0 {
        vui.ar.aspect_ratio_idc = bs.read_bits(8) as u8;
        if vui.ar.aspect_ratio_idc == 0xFF {
            vui.ar.sar_width = bs.read_bits(16) as u16;
            vui.ar.sar_height = bs.read_bits(16) as u16;
        }
    }
    vui.overscan_info_present_flag = bs.read_bit() as u8;
    if vui.overscan_info_present_flag != 0 {
        vui.overscan_appropriate_flag = bs.read_bit() as u8;
    }
    vui.video_signal_type_present_flag = bs.read_bit() as u8;
    if vui.video_signal_type_present_flag != 0 {
        vui.video_format = bs.read_bits(3) as u8;
        vui.colour.full_range_flag = bs.read_bit() as u8;
        vui.colour_description_present_flag = bs.read_bit() as u8;
        if vui.colour_description_present_flag != 0 {
            vui.colour.colour_primaries = bs.read_bits(8) as u8;
            vui.colour.transfer_characteristics = bs.read_bits(8) as u8;
            vui.colour.matrix_coeffs = bs.read_bits(8) as u8;
        } else {
            vui.colour.colour_primaries = 2;
            vui.colour.transfer_characteristics = 2;
            vui.colour.matrix_coeffs = 2;
        }
    }
    vui.chroma_loc_info_present_flag = bs.read_bit() as u8;
    if vui.chroma_loc_info_present_flag != 0 {
        vui.sample_loc_type_top_field = bs.read_ue();
        vui.sample_loc_type_bottom_field = bs.read_ue();
        if vui.sample_loc_type_top_field > 5 || vui.sample_loc_type_bottom_field > 5 {
            return false;
        }
    }
    vui.neutral_chroma_indication_flag = bs.read_bit() as u8;
    vui.field_seq_flag = bs.read_bit() as u8;
    vui.frame_field_info_present_flag = bs.read_bit() as u8;

    vui.default_display_window_flag = if !broken && bs.read_bit() != 0 { 1 } else { 0 };
    if vui.default_display_window_flag != 0 {
        vui.def_disp.left_offset = bs.read_ue();
        vui.def_disp.right_offset = bs.read_ue();
        vui.def_disp.top_offset = bs.read_ue();
        vui.def_disp.bottom_offset = bs.read_ue();
    }

    vui.vui_timing_info_present_flag = bs.read_bit() as u8;
    if vui.vui_timing_info_present_flag != 0 {
        vui.vui_num_units_in_tick = bs.read_bits(32);
        vui.vui_time_scale = bs.read_bits(32);
    }

    !bs.has_error()
}

/// Decodes an HEVC VPS NAL unit (`hevc_decode_vps`).
pub fn hevc_decode_vps(nal: &[u8], escaped: bool) -> Option<HevcVps> {
    if nal.len() < 2 {
        return None;
    }
    let mut bs = BitReader::new(nal, escaped);
    bs.skip_bits(7);
    let nuh_layer_id = bs.read_bits(6);
    bs.skip_bits(3);
    if nuh_layer_id > 62 || bs.is_eof() {
        return None;
    }

    let mut vps = HevcVps {
        vps_video_parameter_set_id: bs.read_bits(4) as u8,
        vps_base_layer_internal_flag: bs.read_bit() as u8,
        vps_base_layer_available_flag: bs.read_bit() as u8,
        vps_max_layers_minus1: bs.read_bits(6) as u8,
        vps_max_sub_layers_minus1: bs.read_bits(3) as u8,
        vps_temporal_id_nesting_flag: bs.read_bit() as u8,
        ..HevcVps::default()
    };
    bs.skip_bits(16);

    if !hevc_parse_ptl(
        &mut bs,
        true,
        vps.vps_max_sub_layers_minus1,
        &mut vps.profile_tier_level,
    ) {
        return None;
    }

    vps.vps_sub_layer_ordering_info_present_flag = bs.read_bit() as u8;
    let start_i = if vps.vps_sub_layer_ordering_info_present_flag != 0 {
        0
    } else {
        usize::from(vps.vps_max_sub_layers_minus1)
    };
    for i in start_i..=usize::from(vps.vps_max_sub_layers_minus1) {
        if i >= vps.vps_max.len() {
            return None;
        }
        vps.vps_max[i].dec_pic_buffering_minus1 = bs.read_ue();
        vps.vps_max[i].num_reorder_pics = bs.read_ue();
        vps.vps_max[i].latency_increase_plus1 = bs.read_ue();
    }
    if bs.has_error() {
        return None;
    }

    vps.vps_max_layer_id = bs.read_bits(6) as u8;
    vps.vps_num_layer_set_minus1 = bs.read_ue();
    if vps.vps_num_layer_set_minus1 > 1023 {
        return None;
    }
    bs.skip_bits(vps.vps_num_layer_set_minus1 * u32::from(vps.vps_max_layer_id + 1));

    vps.vps_timing_info_present_flag = bs.read_bit() as u8;
    if vps.vps_timing_info_present_flag != 0 {
        vps.vps_num_units_in_tick = bs.read_bits(32);
        vps.vps_time_scale = bs.read_bits(32);
    }

    if bs.has_error() {
        None
    } else {
        Some(vps)
    }
}

/// Decodes an HEVC SPS NAL unit (`hevc_decode_sps`).
pub fn hevc_decode_sps(nal: &[u8], escaped: bool) -> Option<HevcSps> {
    if nal.len() < 2 {
        return None;
    }
    let mut bs = BitReader::new(nal, escaped);
    bs.skip_bits(7);
    let nuh_layer_id = bs.read_bits(6);
    bs.skip_bits(3);
    if nuh_layer_id > 62 {
        return None;
    }

    let mut sps = HevcSps {
        sps_video_parameter_set_id: bs.read_bits(4) as u8,
        sps_max_sub_layers_minus1: bs.read_bits(3) as u8,
        sps_temporal_id_nesting_flag: bs.read_bit() as u8,
        ..HevcSps::default()
    };

    if !hevc_parse_ptl(
        &mut bs,
        true,
        sps.sps_max_sub_layers_minus1,
        &mut sps.profile_tier_level,
    ) || bs.has_error()
    {
        return None;
    }

    sps.sps_seq_parameter_set_id = bs.read_ue();
    if sps.sps_seq_parameter_set_id > HEVC_SPS_ID_MAX as u32 {
        return None;
    }

    sps.chroma_format_idc = bs.read_ue();
    if sps.chroma_format_idc == 3 {
        sps.separate_colour_plane_flag = bs.read_bit() as u8;
    } else if sps.chroma_format_idc > 3 {
        return None;
    }

    sps.pic_width_in_luma_samples = bs.read_ue();
    sps.pic_height_in_luma_samples = bs.read_ue();
    if sps.pic_width_in_luma_samples == 0 || sps.pic_height_in_luma_samples == 0 {
        return None;
    }

    sps.conformance_window_flag = bs.read_bit() as u8;
    if sps.conformance_window_flag != 0 {
        sps.conf_win.left_offset = bs.read_ue();
        sps.conf_win.right_offset = bs.read_ue();
        sps.conf_win.top_offset = bs.read_ue();
        sps.conf_win.bottom_offset = bs.read_ue();
    }

    sps.bit_depth_luma_minus8 = bs.read_ue();
    sps.bit_depth_chroma_minus8 = bs.read_ue();
    sps.log2_max_pic_order_cnt_lsb_minus4 = bs.read_ue();

    sps.sps_sub_layer_ordering_info_present_flag = bs.read_bit() as u8;
    let start_i = if sps.sps_sub_layer_ordering_info_present_flag != 0 {
        0
    } else {
        usize::from(sps.sps_max_sub_layers_minus1)
    };
    for i in start_i..=usize::from(sps.sps_max_sub_layers_minus1) {
        if i >= sps.sps_max.len() {
            return None;
        }
        sps.sps_max[i].dec_pic_buffering_minus1 = bs.read_ue();
        sps.sps_max[i].num_reorder_pics = bs.read_ue();
        sps.sps_max[i].latency_increase_plus1 = bs.read_ue();
    }

    if bs.is_eof() {
        return None;
    }

    sps.log2_min_luma_coding_block_size_minus3 = bs.read_ue();
    sps.log2_diff_max_min_luma_coding_block_size = bs.read_ue();
    sps.log2_min_luma_transform_block_size_minus2 = bs.read_ue();
    sps.log2_diff_max_min_luma_transform_block_size = bs.read_ue();
    sps.max_transform_hierarchy_depth_inter = bs.read_ue();
    sps.max_transform_hierarchy_depth_intra = bs.read_ue();
    sps.scaling_list_enabled = bs.read_bit() as u8;
    if sps.scaling_list_enabled != 0 {
        sps.sps_scaling_list_data_present_flag = bs.read_bit() as u8;
        if sps.sps_scaling_list_data_present_flag != 0 && !hevc_parse_scaling_list(&mut bs) {
            return None;
        }
    }
    if bs.has_error() {
        return None;
    }

    sps.amp_enabled_flag = bs.read_bit() as u8;
    sps.sample_adaptive_offset_enabled_flag = bs.read_bit() as u8;
    sps.pcm_enabled_flag = bs.read_bit() as u8;
    if sps.pcm_enabled_flag != 0 {
        sps.pcm_sample_bit_depth_luma_minus1 = bs.read_bits(4) as u8;
        sps.pcm_sample_bit_depth_chroma_minus1 = bs.read_bits(4) as u8;
        sps.log2_min_pcm_luma_coding_block_size_minus3 = bs.read_ue();
        sps.log2_diff_max_min_pcm_luma_coding_block_size = bs.read_ue();
        sps.pcm_loop_filter_disabled_flag = bs.read_bit() as u8;
    }

    sps.num_short_term_ref_pic_sets = bs.read_ue();
    if sps.num_short_term_ref_pic_sets > HEVC_MAX_SHORT_TERM_REF_PIC_SET as u32 {
        return None;
    }
    let mut sets = [0u32; HEVC_MAX_SHORT_TERM_REF_PIC_SET];
    for i in 0..sps.num_short_term_ref_pic_sets as usize {
        if !hevc_parse_st_ref_pic_set(
            &mut bs,
            i,
            sps.num_short_term_ref_pic_sets as usize,
            &mut sets,
        ) {
            return None;
        }
    }

    sps.long_term_ref_pics_present_flag = bs.read_bit() as u8;
    if sps.long_term_ref_pics_present_flag != 0 {
        sps.num_long_term_ref_pics_sps = bs.read_ue();
        if sps.num_long_term_ref_pics_sps > HEVC_MAX_LONG_TERM_REF_PIC_SET as u32 {
            return None;
        }
        let poc_bits = sps.log2_max_pic_order_cnt_lsb_minus4.saturating_add(4);
        for _ in 0..sps.num_long_term_ref_pics_sps {
            bs.skip_bits(poc_bits);
            bs.skip_bits(1);
        }
    }

    sps.sps_temporal_mvp_enabled_flag = bs.read_bit() as u8;
    sps.strong_intra_smoothing_enabled_flag = bs.read_bit() as u8;
    if bs.has_error() {
        return None;
    }

    sps.vui_parameters_present_flag = bs.read_bit() as u8;
    if sps.vui_parameters_present_flag != 0 {
        let rollback = bs.clone();
        if !hevc_parse_vui(&mut bs, &mut sps.vui, false)
            && sps.vui.default_display_window_flag != 0
            && !bs.has_error()
        {
            bs = rollback;
            sps.vui = HevcVuiParameters::default();
            if !hevc_parse_vui(&mut bs, &mut sps.vui, true) {
                return None;
            }
        }
    }

    if bs.has_error() {
        None
    } else {
        Some(sps)
    }
}

/// Decodes an HEVC PPS NAL unit (`hevc_decode_pps`).
pub fn hevc_decode_pps(nal: &[u8], escaped: bool) -> Option<HevcPps> {
    if nal.len() < 2 {
        return None;
    }
    let mut bs = BitReader::new(nal, escaped);
    bs.skip_bits(7);
    let nuh_layer_id = bs.read_bits(6);
    bs.skip_bits(3);
    if nuh_layer_id > 62 || bs.is_eof() {
        return None;
    }

    let pps_id = bs.read_ue();
    if pps_id > HEVC_PPS_ID_MAX as u32 {
        return None;
    }
    let sps_id = bs.read_ue();
    if sps_id > HEVC_SPS_ID_MAX as u32 {
        return None;
    }

    let mut pps = HevcPps {
        pps_pic_parameter_set_id: pps_id,
        pps_seq_parameter_set_id: sps_id,
        dependent_slice_segments_enabled_flag: bs.read_bit() as u8,
        output_flag_present_flag: bs.read_bit() as u8,
        num_extra_slice_header_bits: bs.read_bits(3) as u8,
        sign_data_hiding_enabled_flag: bs.read_bit() as u8,
        cabac_init_present_flag: bs.read_bit() as u8,
        num_ref_idx_l0_default_active_minus1: bs.read_ue(),
        num_ref_idx_l1_default_active_minus1: bs.read_ue(),
        ..HevcPps::default()
    };
    if pps.num_ref_idx_l0_default_active_minus1 > 14
        || pps.num_ref_idx_l1_default_active_minus1 > 14
    {
        return None;
    }

    pps.init_qp_minus26 = bs.read_se();
    pps.constrained_intra_pred_flag = bs.read_bit() as u8;
    pps.transform_skip_enabled_flag = bs.read_bit() as u8;
    pps.cu_qp_delta_enabled_flag = bs.read_bit() as u8;
    if pps.cu_qp_delta_enabled_flag != 0 {
        pps.diff_cu_qp_delta_depth = bs.read_ue();
    }
    if bs.has_error() {
        return None;
    }

    pps.pps_cb_qp_offset = bs.read_se();
    pps.pps_cr_qp_offset = bs.read_se();
    if !(-12..=12).contains(&pps.pps_cb_qp_offset) || !(-12..=12).contains(&pps.pps_cr_qp_offset)
    {
        return None;
    }
    pps.pic_slice_level_chroma_qp_offsets_present_flag = bs.read_bit() as u8;
    pps.weighted_pred_flag = bs.read_bit() as u8;
    pps.weighted_bipred_flag = bs.read_bit() as u8;
    pps.transquant_bypass_enable_flag = bs.read_bit() as u8;
    pps.tiles_enabled_flag = bs.read_bit() as u8;
    pps.entropy_coding_sync_enabled_flag = bs.read_bit() as u8;

    if pps.tiles_enabled_flag != 0 {
        pps.num_tile_columns_minus1 = bs.read_ue();
        pps.num_tile_rows_minus1 = bs.read_ue();
        pps.uniform_spacing_flag = bs.read_bit() as u8;
        if pps.uniform_spacing_flag == 0 {
            for _ in 0..pps.num_tile_columns_minus1 {
                bs.read_ue();
                if bs.has_error() {
                    return None;
                }
            }
            for _ in 0..pps.num_tile_rows_minus1 {
                bs.read_ue();
                if bs.has_error() {
                    return None;
                }
            }
        }
        pps.loop_filter_across_tiles_enabled_flag = bs.read_bit() as u8;
        if bs.has_error() {
            return None;
        }
    }

    pps.pps_loop_filter_across_slices_enabled_flag = bs.read_bit() as u8;
    pps.deblocking_filter_control_present_flag = bs.read_bit() as u8;
    if pps.deblocking_filter_control_present_flag != 0 {
        pps.deblocking_filter_override_enabled_flag = bs.read_bit() as u8;
        pps.pps_deblocking_filter_disabled_flag = bs.read_bit() as u8;
        if pps.pps_deblocking_filter_disabled_flag == 0 {
            pps.pps_beta_offset_div2 = bs.read_se();
            pps.pps_tc_offset_div2 = bs.read_se();
            if !(-6..=6).contains(&pps.pps_beta_offset_div2)
                || !(-6..=6).contains(&pps.pps_tc_offset_div2)
            {
                return None;
            }
        }
    }

    pps.scaling_list_data_present_flag = bs.read_bit() as u8;
    if pps.scaling_list_data_present_flag != 0 && !hevc_parse_scaling_list(&mut bs) {
        return None;
    }

    pps.lists_modification_present_flag = bs.read_bit() as u8;
    pps.log2_parallel_merge_level_minus2 = bs.read_ue();
    pps.slice_header_extension_present_flag = bs.read_bit() as u8;

    pps.pps_extension_present_flag = bs.read_bit() as u8;
    if pps.pps_extension_present_flag != 0 {
        pps.pps_range_extension_flag = bs.read_bit() as u8;
        pps.pps_multilayer_extension_flag = bs.read_bit() as u8;
        pps.pps_3d_extension_flag = bs.read_bit() as u8;
        pps.pps_extension_5bits = bs.read_bits(5) as u8;
    }

    if bs.has_error() {
        None
    } else {
        Some(pps)
    }
}

fn h264_get_picture_size(sps: &H264Sps) -> Option<PictureSize> {
    let mut crop_unit_x = 1u32;
    let mut crop_unit_y = 2u32.checked_sub(u32::from(sps.frame_mbs_only_flag))?;
    if sps.separate_colour_planes_flag != 1 && sps.chroma_idc > 0 {
        let mut sub_width_c = 2u32;
        let mut sub_height_c = 2u32;
        if sps.chroma_idc > 1 {
            sub_height_c = 1;
            if sps.chroma_idc > 2 {
                sub_width_c = 1;
            }
        }
        crop_unit_x *= sub_width_c;
        crop_unit_y *= sub_height_c;
    }

    let width = 16u32.checked_mul(sps.pic_width_in_mbs_minus1.checked_add(1)?)?;
    let height = 16u32
        .checked_mul(sps.pic_height_in_map_units_minus1.checked_add(1)?)?
        .checked_mul(2 - u32::from(sps.frame_mbs_only_flag))?;

    let offset_w = sps
        .frame_crop
        .left_offset
        .checked_add(sps.frame_crop.right_offset)?
        .checked_mul(crop_unit_x)?;
    let ox = crop_unit_x.checked_mul(sps.frame_crop.left_offset)?;

    let offset_h = sps
        .frame_crop
        .bottom_offset
        .checked_add(sps.frame_crop.top_offset)?
        .checked_mul(crop_unit_y)?;
    let oy = crop_unit_y.checked_mul(sps.frame_crop.top_offset)?;

    let visible_width = width.checked_sub(offset_w)?;
    let visible_height = height.checked_sub(offset_h)?;

    Some(PictureSize {
        ox,
        oy,
        width,
        height,
        visible_width,
        visible_height,
    })
}

fn hevc_get_picture_size(sps: &HevcSps) -> Option<PictureSize> {
    if sps.chroma_format_idc > 3 {
        return None;
    }
    const SUB_WIDTH_HEIGHT: [[u32; 2]; 4] = [[1, 1], [2, 2], [2, 1], [1, 1]];
    let [sw, sh] = SUB_WIDTH_HEIGHT[sps.chroma_format_idc as usize];

    let width = sps.pic_width_in_luma_samples;
    let height = sps.pic_height_in_luma_samples;
    let ox = sps.conf_win.left_offset.checked_mul(sw)?;
    let oy = sps.conf_win.top_offset.checked_mul(sh)?;
    let crop_w = sps
        .conf_win
        .left_offset
        .checked_add(sps.conf_win.right_offset)?
        .checked_mul(sw)?;
    let crop_h = sps
        .conf_win
        .bottom_offset
        .checked_add(sps.conf_win.top_offset)?
        .checked_mul(sh)?;
    let visible_width = width.checked_sub(crop_w)?;
    let visible_height = height.checked_sub(crop_h)?;

    Some(PictureSize {
        ox,
        oy,
        width,
        height,
        visible_width,
        visible_height,
    })
}

fn h26x_get_aspect_ratio(ar: &H26xAspectRatio) -> Option<(u32, u32)> {
    const AR_TABLE: [(u32, u32); 16] = [
        (1, 1),
        (12, 11),
        (10, 11),
        (16, 11),
        (40, 33),
        (24, 11),
        (20, 11),
        (32, 11),
        (80, 33),
        (18, 11),
        (15, 11),
        (64, 33),
        (160, 99),
        (4, 3),
        (3, 2),
        (2, 1),
    ];
    if ar.aspect_ratio_idc != 255 {
        if ar.aspect_ratio_idc == 0 || ar.aspect_ratio_idc >= 17 {
            return None;
        }
        Some(AR_TABLE[usize::from(ar.aspect_ratio_idc - 1)])
    } else {
        Some((u32::from(ar.sar_width), u32::from(ar.sar_height)))
    }
}

fn h264_nal_to_avcc(
    nal_length_size: u8,
    sps_list: &[&[u8]],
    pps_list: &[&[u8]],
    spsext_list: &[&[u8]],
) -> Option<Vec<u8>> {
    if !helper_nal_length_valid(nal_length_size) {
        return None;
    }
    if sps_list.is_empty()
        || sps_list.len() > H264_SPS_ID_MAX
        || pps_list.is_empty()
        || pps_list.len() > usize::from(u8::MAX)
        || spsext_list.len() > usize::from(u8::MAX)
    {
        return None;
    }
    for sps in sps_list {
        if sps.len() < 4 || sps.len() > usize::from(u16::MAX) {
            return None;
        }
    }
    for pps in pps_list {
        if pps.len() > usize::from(u16::MAX) {
            return None;
        }
    }

    let mut out = Vec::with_capacity(64);
    out.push(1); // configurationVersion
    out.extend_from_slice(&sps_list[0][1..4]); // profile / compatibility / level
    out.push(0xFC | (nal_length_size - 1));
    out.push(0xE0 | (sps_list.len() as u8));
    for sps in sps_list {
        out.extend_from_slice(&(sps.len() as u16).to_be_bytes());
        out.extend_from_slice(sps);
    }
    out.push(pps_list.len() as u8);
    for pps in pps_list {
        out.extend_from_slice(&(pps.len() as u16).to_be_bytes());
        out.extend_from_slice(pps);
    }

    let profile = sps_list[0][1];
    if matches!(
        profile,
        PROFILE_H264_HIGH | PROFILE_H264_HIGH_10 | PROFILE_H264_HIGH_422 | PROFILE_H264_HIGH_444
    ) {
        let sps = h264_decode_sps(sps_list[0], true);
        out.push(0xFC | sps.as_ref().map_or(0, |s| s.chroma_idc));
        out.push(0xF8 | sps.as_ref().map_or(0, |s| s.bit_depth_luma.saturating_sub(8)));
        out.push(0xF8 | sps.as_ref().map_or(0, |s| s.bit_depth_chroma.saturating_sub(8)));
        out.push(spsext_list.len() as u8);
        for ext in spsext_list {
            if ext.len() > usize::from(u16::MAX) {
                return None;
            }
            out.extend_from_slice(&(ext.len() as u16).to_be_bytes());
            out.extend_from_slice(ext);
        }
    }

    Some(out)
}

fn hevc_dcr_params_from_vps(vps: &[u8]) -> (u8, bool, [u8; 12]) {
    let mut general_configuration = [0u8; 12];
    if vps.len() < 19 {
        return (0, false, general_configuration);
    }
    let mut bs = BitReader::new(vps, true);
    bs.skip_bits(16 + 4 + 2 + 6);
    let num_temporal_layer = (bs.read_bits(3) as u8) + 1;
    let temporal_id_nested = bs.read_bit() != 0;
    bs.skip_bits(16);
    for slot in &mut general_configuration {
        *slot = bs.read_bits(8) as u8;
    }
    (num_temporal_layer, temporal_id_nested, general_configuration)
}

fn hevc_create_dcr(
    vps_list: &[&[u8]],
    sps_list: &[&[u8]],
    pps_list: &[&[u8]],
    seipref_list: &[&[u8]],
    seisuff_list: &[&[u8]],
    nal_length_size: u8,
    completeness: bool,
) -> Option<Vec<u8>> {
    if !helper_nal_length_valid(nal_length_size) {
        return None;
    }
    if vps_list.is_empty() || sps_list.is_empty() {
        return None;
    }

    let (num_temporal_layer, temporal_id_nested, general_configuration) =
        hevc_dcr_params_from_vps(vps_list[0]);

    let mut chroma_idc = 1u8;
    let mut bit_depth_luma_minus8 = 0u8;
    let mut bit_depth_chroma_minus8 = 0u8;
    if let Some(sps) = hevc_decode_sps(sps_list[0], true) {
        chroma_idc = sps.chroma_format_idc as u8;
        bit_depth_luma_minus8 = sps.bit_depth_luma_minus8 as u8;
        bit_depth_chroma_minus8 = sps.bit_depth_chroma_minus8 as u8;
    }

    let mut total_size = 1 + 12 + 2 + 4 + 2 + 2;
    let arrays: [(u8, &[&[u8]]); 5] = [
        (hevc_nal_type::VPS, vps_list),
        (hevc_nal_type::SPS, sps_list),
        (hevc_nal_type::PPS, pps_list),
        (hevc_nal_type::PREF_SEI, seipref_list),
        (hevc_nal_type::SUFF_SEI, seisuff_list),
    ];

    let mut num_arrays = 0u8;
    for &(_, list) in &arrays {
        if !list.is_empty() {
            num_arrays += 1;
            total_size += 3;
            for nal in list {
                if nal.len() > usize::from(u16::MAX) {
                    return None;
                }
                total_size += 2 + nal.len();
            }
        }
    }

    let mut out = Vec::with_capacity(total_size);
    out.push(0x01); // configurationVersion
    out.extend_from_slice(&general_configuration);
    out.extend_from_slice(&0xF000u16.to_be_bytes()); // min_spatial_segmentation_idc
    out.push(0xFC); // parallelismType
    out.push(0xFC | (chroma_idc & 0x03));
    out.push(0xF8 | (bit_depth_luma_minus8 & 0x07));
    out.push(0xF8 | (bit_depth_chroma_minus8 & 0x07));
    out.extend_from_slice(&0x0000u16.to_be_bytes()); // avgFrameRate
    out.push(
        ((num_temporal_layer & 0x07) << 3)
            | (u8::from(temporal_id_nested) << 2)
            | (nal_length_size - 1),
    );
    out.push(num_arrays);

    let completeness_bit = if completeness { 0x80 } else { 0x00 };
    for &(nal_type, list) in &arrays {
        if !list.is_empty() {
            out.push(nal_type | completeness_bit);
            out.extend_from_slice(&(list.len() as u16).to_be_bytes());
            for nal in list {
                out.extend_from_slice(&(nal.len() as u16).to_be_bytes());
                out.extend_from_slice(nal);
            }
        }
    }

    Some(out)
}

fn helper_search_nal<T>(list: &[HxxxHelperNal<T>], count: u8, nal: &[u8]) -> bool {
    let mut found = 0u8;
    for entry in list {
        if found >= count {
            break;
        }
        if let Some(existing) = &entry.data {
            found += 1;
            if existing.as_slice() == nal {
                return true;
            }
        }
    }
    false
}

fn load_xps<T, F>(
    list: &mut [HxxxHelperNal<T>],
    count: &mut u8,
    config_version: &mut u8,
    id: usize,
    nal: &[u8],
    decode: F,
) -> VlcResult<()>
where
    F: FnOnce(&[u8], bool) -> Option<T>,
{
    if helper_search_nal(list, *count, nal) {
        return Ok(());
    }
    let parsed = decode(nal, true)
        .ok_or_else(|| VlcError::Generic("failed to decode parameter set NAL".to_string()))?;
    let slot = list
        .get_mut(id)
        .ok_or_else(|| VlcError::Generic("parameter set ID out of bounds".to_string()))?;
    if slot.parsed.is_none() {
        *count = count.saturating_add(1);
    }
    slot.data = Some(nal.to_vec());
    slot.parsed = Some(parsed);
    *config_version = config_version.wrapping_add(1);
    Ok(())
}

impl HxxxHelper {
    /// Initializes an [`HxxxHelper`] for `VLC_CODEC_H264` or `VLC_CODEC_HEVC`
    /// (`hxxx_helper_init`).
    pub fn new(codec: VlcFourcc, input_length_size: u8, mut output_length_size: u8) -> Self {
        assert!(
            codec == VLC_CODEC_H264 || codec == VLC_CODEC_HEVC,
            "hxxx_helper supports only H264 and HEVC"
        );
        // Prefix length conversion between two non-zero lengths is not supported.
        if input_length_size != 0 && output_length_size != 0 {
            output_length_size = input_length_size;
        }
        Self {
            codec,
            input_nal_length_size: input_length_size,
            output_nal_length_size: output_length_size,
            config_version_prev: 0,
            config_version: 0,
            h264: H264HelperState::default(),
            hevc: HevcHelperState::default(),
        }
    }

    /// Resets and clears all cached NAL state (`hxxx_helper_clean`).
    pub fn clean(&mut self) {
        match self.codec {
            c if c == VLC_CODEC_H264 => {
                self.h264 = H264HelperState::default();
            }
            c if c == VLC_CODEC_HEVC => {
                self.hevc = HevcHelperState::default();
            }
            _ => unreachable!("unsupported codec in HxxxHelper"),
        }
    }

    fn clear_sei(&mut self) {
        if self.codec != VLC_CODEC_HEVC {
            return;
        }
        for i in 0..usize::from(self.hevc.sei_count) {
            self.hevc.sei_list[i].data = None;
        }
        self.hevc.sei_count = 0;
    }

    fn load_sei(&mut self, nal: &[u8]) {
        if self.codec != VLC_CODEC_HEVC {
            return;
        }
        let idx = usize::from(self.hevc.sei_count);
        if idx >= HXXX_HELPER_SEI_COUNT {
            return;
        }
        self.hevc.sei_list[idx].data = Some(nal.to_vec());
        self.hevc.sei_count += 1;
    }

    fn check_sei_au(&mut self, nal_type: u8) {
        if (nal_type <= hevc_nal_type::IRAP_VCL23
            && self.hevc.previous_nal_type != hevc_nal_type::PREF_SEI)
            || (nal_type == hevc_nal_type::PREF_SEI
                && self.hevc.previous_nal_type != hevc_nal_type::PREF_SEI)
        {
            self.clear_sei();
        }
        self.hevc.previous_nal_type = nal_type;
    }

    fn h264_parse_nal(&mut self, nal: &[u8]) -> VlcResult<()> {
        if nal.len() < 2 {
            return Err(VlcError::Generic("H.264 NAL too short".to_string()));
        }
        let nal_type = H264NalUnitType::from_nal_byte(nal[0]);

        match nal_type {
            H264NalUnitType::Sps => {
                let id = h264_get_xps_id(nal)
                    .ok_or_else(|| VlcError::Generic("invalid H.264 SPS ID".to_string()))?;
                load_xps(
                    &mut self.h264.sps_list,
                    &mut self.h264.sps_count,
                    &mut self.config_version,
                    usize::from(id),
                    nal,
                    h264_decode_sps,
                )?;
                self.h264.current_sps = id;
            }
            H264NalUnitType::Pps => {
                let id = h264_get_xps_id(nal)
                    .ok_or_else(|| VlcError::Generic("invalid H.264 PPS ID".to_string()))?;
                load_xps(
                    &mut self.h264.pps_list,
                    &mut self.h264.pps_count,
                    &mut self.config_version,
                    usize::from(id),
                    nal,
                    h264_decode_pps,
                )?;
            }
            H264NalUnitType::SpsExt => {
                let id = h264_get_xps_id(nal)
                    .ok_or_else(|| VlcError::Generic("invalid H.264 SPS-Ext ID".to_string()))?;
                load_xps(
                    &mut self.h264.spsext_list,
                    &mut self.h264.spsext_count,
                    &mut self.config_version,
                    usize::from(id),
                    nal,
                    h264_decode_sps_extension,
                )?;
            }
            H264NalUnitType::Slice
            | H264NalUnitType::SliceDpa
            | H264NalUnitType::SliceDpb
            | H264NalUnitType::SliceDpc
            | H264NalUnitType::SliceIdr => {
                if self.h264.sps_count > 1 {
                    let mut bs = BitReader::new(nal, false);
                    bs.skip_bits(8);
                    bs.read_ue(); // first_mb_in_slice
                    bs.read_ue(); // slice_type
                    let pps_id = bs.read_ue();
                    if bs.has_error() || pps_id > H264_PPS_ID_MAX as u32 {
                        return Err(VlcError::Generic("invalid H.264 slice PPS ID".to_string()));
                    }
                    let hpps = &self.h264.pps_list[pps_id as usize];
                    let (Some(_), Some(pps)) = (&hpps.data, &hpps.parsed) else {
                        return Err(VlcError::Generic("missing referenced H.264 PPS".to_string()));
                    };
                    let sps_id = pps.sps_id;
                    let hsps = &self.h264.sps_list[usize::from(sps_id)];
                    let (Some(_), Some(sps)) = (&hsps.data, &hsps.parsed) else {
                        return Err(VlcError::Generic("missing referenced H.264 SPS".to_string()));
                    };
                    debug_assert_eq!(pps.sps_id, sps.id);
                    if sps.id != self.h264.current_sps {
                        self.h264.current_sps = sps.id;
                        self.config_version = self.config_version.wrapping_add(1);
                    }
                }
            }
            _ => {}
        }

        Ok(())
    }

    fn hevc_parse_nal(&mut self, nal: &[u8]) -> VlcResult<()> {
        if nal.len() < 2 {
            return Err(VlcError::Generic("HEVC NAL too short".to_string()));
        }
        if hevc_get_nal_layer(nal) > 0 {
            return Ok(());
        }
        let nal_type = hevc_get_nal_type(nal);
        self.check_sei_au(nal_type);

        if nal_type == hevc_nal_type::VPS {
            let id = hevc_get_xps_id(nal)
                .ok_or_else(|| VlcError::Generic("invalid HEVC VPS ID".to_string()))?;
            load_xps(
                &mut self.hevc.vps_list,
                &mut self.hevc.vps_count,
                &mut self.config_version,
                usize::from(id),
                nal,
                hevc_decode_vps,
            )?;
        } else if nal_type == hevc_nal_type::SPS {
            let id = hevc_get_xps_id(nal)
                .ok_or_else(|| VlcError::Generic("invalid HEVC SPS ID".to_string()))?;
            load_xps(
                &mut self.hevc.sps_list,
                &mut self.hevc.sps_count,
                &mut self.config_version,
                usize::from(id),
                nal,
                hevc_decode_sps,
            )?;
            self.hevc.current_sps = id;
        } else if nal_type == hevc_nal_type::PPS {
            let id = hevc_get_xps_id(nal)
                .ok_or_else(|| VlcError::Generic("invalid HEVC PPS ID".to_string()))?;
            load_xps(
                &mut self.hevc.pps_list,
                &mut self.hevc.pps_count,
                &mut self.config_version,
                usize::from(id),
                nal,
                hevc_decode_pps,
            )?;
        } else if nal_type <= hevc_nal_type::IRAP_VCL23 {
            if self.hevc.sps_count > 1 || self.hevc.vps_count > 1 {
                let mut bs = BitReader::new(nal, false);
                bs.skip_bits(16); // NAL unit header
                let _first_slice_segment_in_pic_flag = bs.read_bit();
                if (hevc_nal_type::BLA_W_LP..=hevc_nal_type::IRAP_VCL23).contains(&nal_type) {
                    let _no_output_of_prior_pics_flag = bs.read_bit();
                }
                let pps_id = bs.read_ue();
                if bs.has_error() || pps_id > HEVC_PPS_ID_MAX as u32 {
                    return Err(VlcError::Generic("invalid HEVC slice PPS ID".to_string()));
                }
                let hpps = &self.hevc.pps_list[pps_id as usize];
                let (Some(_), Some(pps)) = (&hpps.data, &hpps.parsed) else {
                    return Err(VlcError::Generic("missing referenced HEVC PPS".to_string()));
                };
                let sps_id = pps.pps_seq_parameter_set_id as u8;
                let hsps = &self.hevc.sps_list[usize::from(sps_id)];
                let (Some(_), Some(sps)) = (&hsps.data, &hsps.parsed) else {
                    return Err(VlcError::Generic("missing referenced HEVC SPS".to_string()));
                };
                let vps_id = sps.sps_video_parameter_set_id;
                if sps_id != self.hevc.current_sps || vps_id != self.hevc.current_vps {
                    self.hevc.current_sps = sps_id;
                    self.hevc.current_vps = vps_id;
                    self.config_version = self.config_version.wrapping_add(1);
                }
            }
        } else if nal_type == hevc_nal_type::PREF_SEI || nal_type == hevc_nal_type::SUFF_SEI {
            self.load_sei(nal);
        }

        Ok(())
    }

    /// Processes a single unprefixed NAL unit (`hxxx_helper_process_nal`).
    pub fn process_nal(&mut self, nal: &[u8]) -> VlcResult<()> {
        if self.codec == VLC_CODEC_H264 {
            self.h264_parse_nal(nal)
        } else {
            self.hevc_parse_nal(nal)
        }
    }

    /// Processes a raw Annex B or length-prefixed buffer (`hxxx_helper_process_buffer`).
    pub fn process_buffer(&mut self, buffer: &[u8]) -> VlcResult<()> {
        if self.config_version_prev != self.config_version {
            self.config_version_prev = self.config_version;
        }
        let mut it = HxxxIterator::new(buffer, self.input_nal_length_size);
        while let Some(nal) = it.next_nal() {
            self.process_nal(nal)?;
        }
        Ok(())
    }

    /// Processes a frame and converts Annex B <-> xVC framing if input and output
    /// NAL length sizes differ (`hxxx_helper_process_block`).
    pub fn process_block(&mut self, mut frame: VlcFrame) -> Option<VlcFrame> {
        if self.process_buffer(&frame.data).is_err() {
            return None;
        }
        if self.input_nal_length_size != self.output_nal_length_size {
            if self.input_nal_length_size != 0 && self.output_nal_length_size != 0 {
                debug_assert!(
                    self.input_nal_length_size == 0 || self.output_nal_length_size == 0
                );
                return Some(frame);
            } else if self.output_nal_length_size != 0 {
                debug_assert!(helper_nal_length_valid(self.output_nal_length_size));
                return hxxx_annexb_to_xvc(frame, self.output_nal_length_size);
            } else {
                h264_avc_to_annexb(&mut frame.data, self.input_nal_length_size);
            }
        }
        Some(frame)
    }

    fn process_avcc_h264(&mut self, buf: &[u8]) -> VlcResult<()> {
        if buf.len() < H264_MIN_AVCC_SIZE {
            return Err(VlcError::Generic("avcC buffer too small".to_string()));
        }
        let mut pos = 5usize;
        for j in 0..2 {
            if pos >= buf.len() {
                break;
            }
            let num_nal = usize::from(buf[pos] & if j == 0 { 0x1F } else { 0xFF });
            pos += 1;
            for _ in 0..num_nal {
                if buf.len() - pos < 2 {
                    break;
                }
                let nal_size = usize::from(u16::from_be_bytes([buf[pos], buf[pos + 1]]));
                if nal_size > buf.len() - pos - 2 {
                    return Err(VlcError::Generic("avcC NAL length out of bounds".to_string()));
                }
                self.h264_parse_nal(&buf[pos + 2..pos + 2 + nal_size])?;
                pos += 2 + nal_size;
            }
        }
        Ok(())
    }

    fn process_hvcc_hevc(&mut self, buf: &[u8]) -> VlcResult<()> {
        if buf.len() < HEVC_MIN_HVCC_SIZE {
            return Err(VlcError::Generic("hvcC buffer too small".to_string()));
        }
        let num_array = buf[22];
        let mut pos = 23usize;
        for _ in 0..num_array {
            if buf.len() - pos < 3 {
                return Err(VlcError::Generic("truncated hvcC array header".to_string()));
            }
            let num_nalu = u16::from_be_bytes([buf[pos + 1], buf[pos + 2]]);
            pos += 3;
            for _ in 0..num_nalu {
                if buf.len() - pos < 2 {
                    return Err(VlcError::Generic("truncated hvcC NALU length".to_string()));
                }
                let nalu_len = usize::from(u16::from_be_bytes([buf[pos], buf[pos + 1]]));
                if buf.len() - pos < nalu_len + 2 {
                    return Err(VlcError::Generic("hvcC NALU length out of bounds".to_string()));
                }
                let _ = self.hevc_parse_nal(&buf[pos + 2..pos + 2 + nalu_len]);
                pos += 2 + nalu_len;
            }
        }
        Ok(())
    }

    /// Configures input framing and parses extradata (`avcC`, `hvcC`, or Annex B)
    /// (`hxxx_helper_set_extra`).
    pub fn set_extra(&mut self, extra: &[u8]) -> VlcResult<()> {
        match self.codec {
            c if c == VLC_CODEC_H264 => {
                if h264_is_avcc(extra) {
                    let nal_length_size = (extra[4] & 0x03) + 1;
                    if !helper_nal_length_valid(nal_length_size) {
                        return Err(VlcError::Generic("invalid avcC NAL length size".to_string()));
                    }
                    self.input_nal_length_size = nal_length_size;
                    if self.output_nal_length_size == 0 && self.input_nal_length_size != 4 {
                        return Err(VlcError::Generic(
                            "nal_length_size is too small for in-place Annex B conversion"
                                .to_string(),
                        ));
                    }
                    self.process_avcc_h264(extra)
                } else if hxxx_extra_is_annexb(extra) {
                    self.input_nal_length_size = 0;
                    if extra.is_empty() {
                        Ok(())
                    } else {
                        self.process_buffer(extra)
                    }
                } else {
                    Err(VlcError::Generic("unrecognized H.264 extradata".to_string()))
                }
            }
            c if c == VLC_CODEC_HEVC => {
                if hevc_is_hvcc(extra) {
                    let nal_length_size = hevc_get_nal_length_size(extra);
                    if !helper_nal_length_valid(nal_length_size) {
                        return Err(VlcError::Generic("invalid hvcC NAL length size".to_string()));
                    }
                    self.input_nal_length_size = nal_length_size;
                    self.process_hvcc_hevc(extra)
                } else if hxxx_extra_is_annexb(extra) {
                    self.input_nal_length_size = 0;
                    if extra.is_empty() {
                        Ok(())
                    } else {
                        self.process_buffer(extra)
                    }
                } else {
                    Err(VlcError::Generic("unrecognized HEVC extradata".to_string()))
                }
            }
            _ => unreachable!("unsupported codec in HxxxHelper"),
        }
    }

    /// Returns `true` if configuration changed during the last processed buffer/block
    /// (`hxxx_helper_has_new_config`).
    pub fn has_new_config(&self) -> bool {
        self.config_version != self.config_version_prev
    }

    /// Returns `true` if a complete minimal parameter-set configuration is cached
    /// (`hxxx_helper_has_config`).
    pub fn has_config(&self) -> bool {
        if self.codec == VLC_CODEC_H264 {
            self.h264.sps_count > 0 && self.h264.pps_count > 0
        } else {
            self.hevc.vps_count > 0 && self.hevc.sps_count > 0 && self.hevc.pps_count > 0
        }
    }

    fn collect_annexb_chain<'a, I>(lists: I) -> Vec<VlcFrame>
    where
        I: IntoIterator<Item = Vec<&'a [u8]>>,
    {
        let mut chain = Vec::new();
        for list in lists {
            let total_size: usize = list
                .iter()
                .map(|nal| nal.len() + ANNEXB_STARTCODE4.len())
                .sum();
            let mut buf = Vec::with_capacity(total_size);
            for nal in list {
                buf.extend_from_slice(&ANNEXB_STARTCODE4);
                buf.extend_from_slice(nal);
            }
            chain.push(VlcFrame::new(buf));
        }
        chain
    }

    fn collect_nal_slices<T>(list: &[HxxxHelperNal<T>], count: u8) -> Vec<&[u8]> {
        let mut out = Vec::with_capacity(usize::from(count));
        let mut found = 0u8;
        for item in list {
            if found >= count {
                break;
            }
            if let Some(data) = &item.data {
                out.push(data.as_slice());
                found += 1;
            }
        }
        out
    }

    /// Builds an extradata frame chain in either xVC (`avcC`/`hvcC`) or Annex B format
    /// (`hxxx_helper_get_extradata_chain`).
    pub fn get_extradata_chain(&self) -> Option<Vec<VlcFrame>> {
        if self.codec == VLC_CODEC_H264 {
            if self.h264.sps_count == 0 || self.h264.pps_count == 0 {
                return None;
            }
            let sps = Self::collect_nal_slices(&self.h264.sps_list, self.h264.sps_count);
            let pps = Self::collect_nal_slices(&self.h264.pps_list, self.h264.pps_count);
            let spsext =
                Self::collect_nal_slices(&self.h264.spsext_list, self.h264.spsext_count);
            if self.output_nal_length_size != 0 {
                let avcc = h264_nal_to_avcc(4, &sps, &pps, &spsext)?;
                Some(vec![VlcFrame::new(avcc)])
            } else {
                Some(Self::collect_annexb_chain([sps, pps, spsext]))
            }
        } else {
            if self.hevc.vps_count == 0 || self.hevc.sps_count == 0 || self.hevc.pps_count == 0 {
                return None;
            }
            let vps = Self::collect_nal_slices(&self.hevc.vps_list, self.hevc.vps_count);
            let sps = Self::collect_nal_slices(&self.hevc.sps_list, self.hevc.sps_count);
            let pps = Self::collect_nal_slices(&self.hevc.pps_list, self.hevc.pps_count);
            if self.output_nal_length_size != 0 {
                let seis = Self::collect_nal_slices(&self.hevc.sei_list, self.hevc.sei_count);
                let mut seipref = Vec::new();
                let mut seisuff = Vec::new();
                for sei in seis {
                    if !sei.is_empty() && hevc_get_nal_type(sei) == hevc_nal_type::PREF_SEI {
                        seipref.push(sei);
                    } else {
                        seisuff.push(sei);
                    }
                }
                let dcr = hevc_create_dcr(&vps, &sps, &pps, &seipref, &seisuff, 4, true)?;
                Some(vec![VlcFrame::new(dcr)])
            } else {
                Some(Self::collect_annexb_chain([vps, sps, pps]))
            }
        }
    }

    /// Builds a single gathered extradata [`VlcFrame`] (`hxxx_helper_get_extradata_block`).
    pub fn get_extradata_block(&self) -> Option<VlcFrame> {
        let chain = self.get_extradata_chain()?;
        let total: usize = chain.iter().map(|f| f.data.len()).sum();
        let mut gathered = Vec::with_capacity(total);
        for frame in chain {
            gathered.extend_from_slice(&frame.data);
        }
        Some(VlcFrame::new(gathered))
    }

    fn current_h264_sps(&self) -> Option<&H264Sps> {
        if self.h264.sps_count == 0 {
            return None;
        }
        let hsps = &self.h264.sps_list[usize::from(self.h264.current_sps)];
        hsps.parsed.as_ref()
    }

    fn current_hevc_sps(&self) -> Option<&HevcSps> {
        if self.hevc.sps_count == 0 {
            return None;
        }
        let hsps = &self.hevc.sps_list[usize::from(self.hevc.current_sps)];
        hsps.parsed.as_ref()
    }

    /// Returns the coded and visible picture dimensions (`hxxx_helper_get_current_picture_size`).
    pub fn get_current_picture_size(&self) -> VlcResult<PictureSize> {
        if self.codec == VLC_CODEC_H264 {
            if let Some(sps) = self.current_h264_sps() {
                if let Some(size) = h264_get_picture_size(sps) {
                    return Ok(size);
                }
            }
        } else if self.codec == VLC_CODEC_HEVC {
            if let Some(sps) = self.current_hevc_sps() {
                if let Some(size) = hevc_get_picture_size(sps) {
                    return Ok(size);
                }
            }
        }
        Err(VlcError::Generic("picture size unavailable".to_string()))
    }

    /// Returns the sample aspect ratio `(num, den)` (`hxxx_helper_get_current_sar`).
    pub fn get_current_sar(&self) -> VlcResult<(i32, i32)> {
        if self.codec == VLC_CODEC_H264 {
            if let Some(sps) = self.current_h264_sps() {
                if sps.vui.sar_num != 0 && sps.vui.sar_den != 0 {
                    return Ok((sps.vui.sar_num, sps.vui.sar_den));
                }
            }
        } else if self.codec == VLC_CODEC_HEVC {
            if let Some(sps) = self.current_hevc_sps() {
                if sps.vui_parameters_present_flag != 0 {
                    if let Some((num, den)) = h26x_get_aspect_ratio(&sps.vui.ar) {
                        return Ok((num as i32, den as i32));
                    }
                }
            }
        }
        Err(VlcError::Generic("SAR unavailable".to_string()))
    }

    /// Returns `(profile, level)` from the active SPS (`hxxx_helper_get_current_profile_level`).
    pub fn get_current_profile_level(&self) -> VlcResult<(u8, u8)> {
        if self.codec == VLC_CODEC_H264 {
            if let Some(sps) = self.current_h264_sps() {
                return Ok((sps.profile, sps.level));
            }
        } else if self.codec == VLC_CODEC_HEVC {
            if let Some(sps) = self.current_hevc_sps() {
                if sps.profile_tier_level.general.profile_idc != 0 {
                    return Ok((
                        sps.profile_tier_level.general.profile_idc,
                        sps.profile_tier_level.general_level_idc,
                    ));
                }
            }
        }
        Err(VlcError::Generic("profile/level unavailable".to_string()))
    }

    /// Returns chroma format and luma/chroma bit depths (`hxxx_helper_get_chroma_chroma`).
    pub fn get_chroma_chroma(&self) -> VlcResult<ChromaLumaInfo> {
        match self.codec {
            c if c == VLC_CODEC_H264 => {
                let sps = self
                    .current_h264_sps()
                    .ok_or_else(|| VlcError::Generic("no active H.264 SPS".to_string()))?;
                Ok(ChromaLumaInfo {
                    chroma_format: sps.chroma_idc,
                    depth_luma: sps.bit_depth_luma,
                    depth_chroma: sps.bit_depth_chroma,
                })
            }
            c if c == VLC_CODEC_HEVC => {
                let sps = self
                    .current_hevc_sps()
                    .ok_or_else(|| VlcError::Generic("no active HEVC SPS".to_string()))?;
                Ok(ChromaLumaInfo {
                    chroma_format: sps.chroma_format_idc as u8,
                    depth_luma: (sps.bit_depth_luma_minus8 + 8) as u8,
                    depth_chroma: (sps.bit_depth_chroma_minus8 + 8) as u8,
                })
            }
            _ => unreachable!("unsupported codec in HxxxHelper"),
        }
    }

    /// Returns colorimetry metadata from the active SPS VUI (`hxxx_helper_get_colorimetry`).
    pub fn get_colorimetry(&self) -> VlcResult<Colorimetry> {
        match self.codec {
            c if c == VLC_CODEC_H264 => {
                let sps = self
                    .current_h264_sps()
                    .ok_or_else(|| VlcError::Generic("no active H.264 SPS".to_string()))?;
                if !sps.vui_parameters_present_flag {
                    return Err(VlcError::Generic("H.264 VUI not present".to_string()));
                }
                Ok(Colorimetry {
                    primaries: iso_23001_8_cp_to_vlc_primaries(sps.vui.colour_primaries),
                    transfer: iso_23001_8_tc_to_vlc_xfer(sps.vui.transfer_characteristics),
                    colorspace: iso_23001_8_mc_to_vlc_coeffs(sps.vui.matrix_coefficients),
                    full_range: if sps.vui.full_range {
                        VideoColorRange::Full
                    } else {
                        VideoColorRange::Limited
                    },
                })
            }
            c if c == VLC_CODEC_HEVC => {
                let sps = self
                    .current_hevc_sps()
                    .ok_or_else(|| VlcError::Generic("no active HEVC SPS".to_string()))?;
                if sps.vui_parameters_present_flag == 0 {
                    return Err(VlcError::Generic("HEVC VUI not present".to_string()));
                }
                Ok(Colorimetry {
                    primaries: iso_23001_8_cp_to_vlc_primaries(sps.vui.colour.colour_primaries),
                    transfer: iso_23001_8_tc_to_vlc_xfer(
                        sps.vui.colour.transfer_characteristics,
                    ),
                    colorspace: iso_23001_8_mc_to_vlc_coeffs(sps.vui.colour.matrix_coeffs),
                    full_range: if sps.vui.colour.full_range_flag != 0 {
                        VideoColorRange::Full
                    } else {
                        VideoColorRange::Limited
                    },
                })
            }
            _ => unreachable!("unsupported codec in HxxxHelper"),
        }
    }
}

// Free-function C-API equivalents matching `hxxx_helper.h`.

pub fn hxxx_helper_init(
    codec: VlcFourcc,
    input_length_size: u8,
    output_length_size: u8,
) -> HxxxHelper {
    HxxxHelper::new(codec, input_length_size, output_length_size)
}

pub fn hxxx_helper_clean(hh: &mut HxxxHelper) {
    hh.clean();
}

pub fn hxxx_helper_process_nal(hh: &mut HxxxHelper, nal: &[u8]) -> VlcResult<()> {
    hh.process_nal(nal)
}

pub fn hxxx_helper_process_buffer(hh: &mut HxxxHelper, buffer: &[u8]) -> VlcResult<()> {
    hh.process_buffer(buffer)
}

pub fn hxxx_helper_process_block(hh: &mut HxxxHelper, frame: VlcFrame) -> Option<VlcFrame> {
    hh.process_block(frame)
}

pub fn hxxx_helper_set_extra(hh: &mut HxxxHelper, extra: &[u8]) -> VlcResult<()> {
    hh.set_extra(extra)
}

pub fn hxxx_helper_has_new_config(hh: &HxxxHelper) -> bool {
    hh.has_new_config()
}

pub fn hxxx_helper_has_config(hh: &HxxxHelper) -> bool {
    hh.has_config()
}

pub fn hxxx_helper_get_extradata_chain(hh: &HxxxHelper) -> Option<Vec<VlcFrame>> {
    hh.get_extradata_chain()
}

pub fn hxxx_helper_get_extradata_block(hh: &HxxxHelper) -> Option<VlcFrame> {
    hh.get_extradata_block()
}

pub fn hxxx_helper_get_current_picture_size(hh: &HxxxHelper) -> VlcResult<PictureSize> {
    hh.get_current_picture_size()
}

pub fn hxxx_helper_get_current_sar(hh: &HxxxHelper) -> VlcResult<(i32, i32)> {
    hh.get_current_sar()
}

pub fn hxxx_helper_get_current_profile_level(hh: &HxxxHelper) -> VlcResult<(u8, u8)> {
    hh.get_current_profile_level()
}

pub fn hxxx_helper_get_chroma_chroma(hh: &HxxxHelper) -> VlcResult<ChromaLumaInfo> {
    hh.get_chroma_chroma()
}

pub fn hxxx_helper_get_colorimetry(hh: &HxxxHelper) -> VlcResult<Colorimetry> {
    hh.get_colorimetry()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Minimal valid H.264 Baseline SPS (1920x1080 cropped from 1920x1088, 4:2:0, 8-bit)
    // and PPS (pps_id = 0, sps_id = 0).
    const SAMPLE_H264_SPS: &[u8] = &[
        0x67, 0x42, 0xC0, 0x28, 0xD9, 0x00, 0x78, 0x02, 0x27, 0xE5, 0x84, 0x00, 0x00, 0x03,
        0x00, 0x04, 0x00, 0x00, 0x03, 0x00, 0xF0, 0x3C, 0x60, 0xC9, 0x20,
    ];
    const SAMPLE_H264_PPS: &[u8] = &[0x68, 0xCE, 0x38, 0x80];

    fn build_sample_avcc(nal_len_size: u8) -> Vec<u8> {
        let mut avcc = Vec::new();
        avcc.push(1); // version
        avcc.extend_from_slice(&SAMPLE_H264_SPS[1..4]);
        avcc.push(0xFC | (nal_len_size - 1));
        avcc.push(0xE1); // 1 SPS
        avcc.extend_from_slice(&(SAMPLE_H264_SPS.len() as u16).to_be_bytes());
        avcc.extend_from_slice(SAMPLE_H264_SPS);
        avcc.push(1); // 1 PPS
        avcc.extend_from_slice(&(SAMPLE_H264_PPS.len() as u16).to_be_bytes());
        avcc.extend_from_slice(SAMPLE_H264_PPS);
        avcc
    }

    #[test]
    fn h264_avcc_parse_and_queries() {
        let mut hh = hxxx_helper_init(VLC_CODEC_H264, 0, 0);
        let avcc = build_sample_avcc(4);
        assert!(hxxx_helper_set_extra(&mut hh, &avcc).is_ok());
        assert_eq!(hh.input_nal_length_size, 4);
        assert!(hxxx_helper_has_config(&hh));
        assert!(hxxx_helper_has_new_config(&hh));

        let size = hxxx_helper_get_current_picture_size(&hh).unwrap();
        assert_eq!(size.width, 1920);
        assert_eq!(size.height, 1088);
        assert_eq!(size.visible_width, 1920);
        assert_eq!(size.visible_height, 1080);

        let (profile, level) = hxxx_helper_get_current_profile_level(&hh).unwrap();
        assert_eq!(profile, PROFILE_H264_BASELINE);
        assert_eq!(level, 40);

        let chroma = hxxx_helper_get_chroma_chroma(&hh).unwrap();
        assert_eq!(chroma.chroma_format, 1);
        assert_eq!(chroma.depth_luma, 8);
        assert_eq!(chroma.depth_chroma, 8);

        let extra_block = hxxx_helper_get_extradata_block(&hh).unwrap();
        assert!(extra_block.data.starts_with(&ANNEXB_STARTCODE4));

        // Duplicate NAL should not bump config_version.
        let ver_before = hh.config_version;
        assert!(hxxx_helper_process_nal(&mut hh, SAMPLE_H264_SPS).is_ok());
        assert_eq!(hh.config_version, ver_before);
    }

    #[test]
    fn annexb_and_xvc_round_trip() {
        // Build an Annex B access unit with 3-byte and 4-byte startcodes
        let mut annexb = Vec::new();
        annexb.extend_from_slice(&ANNEXB_STARTCODE4);
        annexb.extend_from_slice(SAMPLE_H264_SPS);
        annexb.extend_from_slice(&[0x00, 0x00, 0x01]);
        annexb.extend_from_slice(SAMPLE_H264_PPS);

        let mut hh = hxxx_helper_init(VLC_CODEC_H264, 0, 4);
        let frame = VlcFrame::new(annexb);
        let converted = hxxx_helper_process_block(&mut hh, frame).expect("AnnexB->xVC");

        // Verify 4-byte big-endian length prefixes
        let len1 = u32::from_be_bytes(converted.data[0..4].try_into().unwrap()) as usize;
        assert_eq!(len1, SAMPLE_H264_SPS.len());
        assert_eq!(&converted.data[4..4 + len1], SAMPLE_H264_SPS);
        let off2 = 4 + len1;
        let len2 = u32::from_be_bytes(converted.data[off2..off2 + 4].try_into().unwrap()) as usize;
        assert_eq!(len2, SAMPLE_H264_PPS.len());
        assert_eq!(&converted.data[off2 + 4..off2 + 4 + len2], SAMPLE_H264_PPS);

        // Now convert back to Annex B in-place via input=4, output=0
        let mut hh_back = hxxx_helper_init(VLC_CODEC_H264, 4, 0);
        let back = hxxx_helper_process_block(&mut hh_back, converted).expect("xVC->AnnexB");
        assert_eq!(&back.data[0..4], &ANNEXB_STARTCODE4);
        assert_eq!(&back.data[4 + len1..4 + len1 + 4], &ANNEXB_STARTCODE4);
    }

    #[test]
    fn hevc_hvcc_creation_and_sei_au_clearing() {
        // Minimal HEVC NAL headers: VPS (32), SPS (33), PPS (34), PREF_SEI (39), TRAIL_R (1)
        let vps = [
            0x40, 0x01, 0x0C, 0x01, 0xFF, 0xFF, 0x01, 0x60, 0x00, 0x00, 0x03, 0x00, 0x90, 0x00,
            0x00, 0x03, 0x00, 0x00, 0x03, 0x00, 0x5D, 0x95, 0x98, 0x09,
        ];
        let sps = [
            0x42, 0x01, 0x01, 0x01, 0x60, 0x00, 0x00, 0x03, 0x00, 0x90, 0x00, 0x00, 0x03, 0x00,
            0x00, 0x03, 0x00, 0x5D, 0xA0, 0x02, 0x80, 0x80, 0x2D, 0x16, 0x59, 0x59, 0xA4, 0x93,
            0x2B, 0x80, 0x40, 0x00, 0x00, 0x03, 0x00, 0x40, 0x00, 0x00, 0x07, 0x82,
        ];
        let pps = [0x44, 0x01, 0xC1, 0x72, 0xB4, 0x62, 0x40];
        let pref_sei = [0x4E, 0x01, 0x05, 0x01, 0xAA];
        let trail_r = [0x02, 0x01, 0xD0, 0x10];

        let mut hh = hxxx_helper_init(VLC_CODEC_HEVC, 0, 4);
        assert!(hxxx_helper_process_nal(&mut hh, &vps).is_ok());
        assert!(hxxx_helper_process_nal(&mut hh, &sps).is_ok());
        assert!(hxxx_helper_process_nal(&mut hh, &pps).is_ok());
        assert!(hxxx_helper_process_nal(&mut hh, &pref_sei).is_ok());
        assert!(hxxx_helper_has_config(&hh));
        assert_eq!(hh.hevc.sei_count, 1);

        let hvcc = hxxx_helper_get_extradata_block(&hh).unwrap();
        assert!(hevc_is_hvcc(&hvcc.data));
        assert_eq!(hevc_get_nal_length_size(&hvcc.data), 4);
        // 4 arrays: VPS, SPS, PPS, PREF_SEI
        assert_eq!(hvcc.data[22], 4);

        // Next AU non-SEI VCL clears previous SEI after current AU
        assert!(hxxx_helper_process_nal(&mut hh, &trail_r).is_ok());
        assert_eq!(hh.hevc.sei_count, 1);
        assert!(hxxx_helper_process_nal(&mut hh, &trail_r).is_ok());
        assert_eq!(hh.hevc.sei_count, 0);

        let (prof, _lvl) = hxxx_helper_get_current_profile_level(&hh).unwrap();
        assert_eq!(prof, 1);
    }

    #[test]
    fn reject_short_and_invalid_inputs() {
        let mut hh = hxxx_helper_init(VLC_CODEC_H264, 4, 4);
        // Input/output both non-zero get normalized to input length size.
        assert_eq!(hh.output_nal_length_size, 4);
        assert!(hxxx_helper_process_nal(&mut hh, &[0x67]).is_err());

        // Small avcC nal_length_size (e.g. 2) with Annex B output (0) must be rejected.
        let mut hh_small = hxxx_helper_init(VLC_CODEC_H264, 0, 0);
        let avcc_len2 = build_sample_avcc(2);
        assert!(hxxx_helper_set_extra(&mut hh_small, &avcc_len2).is_err());

        // Empty extradata in Annex B mode succeeds without error.
        assert!(hxxx_helper_set_extra(&mut hh_small, &[]).is_ok());
        assert!(!hxxx_helper_has_config(&hh_small));
    }
}
