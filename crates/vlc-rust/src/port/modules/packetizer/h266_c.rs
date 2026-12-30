//! H.266 / VVC video packetizer.
//!
//! Pure-Rust port of `videolan/vlc` `modules/packetizer/h266.c` (along with the
//! self-contained `h266_nal`, `hxxx_nal`, `hxxx_sei`, `hxxx_common`, and
//! `packetizer_helper` primitives it depends on).
//!
//! Copyright (C) 2019-2026 VideoLabs, VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::collections::VecDeque;

use crate::prelude::*;

// ============================================================================
// Core VLC Codec, Frame Flags & H.266 Constants
// ============================================================================

/// FourCC identifying H.266 / VVC elementary streams (`VLC_CODEC_VVC`).
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");

pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 0x0040;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;
pub const BLOCK_FLAG_TYPE_MASK: u32 =
    BLOCK_FLAG_TYPE_I | BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B | BLOCK_FLAG_TYPE_PB;
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;
pub const BLOCK_FLAG_DROP: u32 = 1 << BLOCK_FLAG_PRIVATE_SHIFT;

pub const H266_VPS_ID_MAX: usize = 15;
pub const H266_SPS_ID_MAX: usize = 15;
pub const H266_PPS_ID_MAX: usize = 63;
pub const H266_MAX_NUM_VPS: usize = H266_VPS_ID_MAX;
pub const H266_MAX_NUM_SPS: usize = H266_SPS_ID_MAX + 1;
pub const H266_MAX_NUM_PPS: usize = H266_PPS_ID_MAX + 1;

pub const H266_MIN_CONSTRAINT_BITS: usize = 71;
pub const H266_MAX_CONSTRAINT_ADDITIONAL_BITS: usize = 256;
pub const H266_MAX_CONSTRAINT_BYTES: usize =
    (H266_MIN_CONSTRAINT_BITS + H266_MAX_CONSTRAINT_ADDITIONAL_BITS + 7) / 8;

pub const H266_MAX_NUH_LAYER_ID: u8 = 55;
pub const H266_MAX_NUM_PTL_SUBLAYERS: usize = 7;
pub const H266_MAX_NUM_SUBLAYERS: usize = 1 + H266_MAX_NUM_PTL_SUBLAYERS;
pub const H266_MAX_NUM_SUB_PROFILES: usize = 256;
pub const H266_MAX_NUM_SEI: usize = 16;

const H266_MAX_NUM_LAYER_OLSS: usize = 257;
const H266_MAX_NUM_DPB_PARAMS: usize = H266_MAX_NUM_LAYER_OLSS;
const H266_VPS_MAX_NUM_PTLS_MINUS1: usize = H266_MAX_NUM_LAYER_OLSS - 1;
const H266_DCI_MAX_NUM_PTLS_MINUS1: usize = 14;
const H266_MAX_SLICE_PER_AU: u32 = 1000;

/// 4-byte Annex-B start code (`0x00, 0x00, 0x00, 0x01`).
pub const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// 3-byte Annex-B start code (`0x00, 0x00, 0x01`).
pub const ANNEXB_STARTCODE3: [u8; 3] = [0x00, 0x00, 0x01];

// ============================================================================
// Video Format & Colorimetry Metadata Types
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt709,
    Bt470M,
    Bt470Bg,
    Smtpe170,
    Smtpe240,
    Bt2020,
    DciP3,
    Ebu3213,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Bt709,
    Bt470M,
    Bt470Bg,
    Smtpe240,
    Linear,
    Srgb,
    Bt2020,
    SmtpeSt2084,
    Hlg,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt709,
    Bt601,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Limited,
    Full,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D,
    StereoCheckerboard,
    StereoCol,
    StereoRow,
    StereoSbs,
    StereoTb,
    StereoFrame,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoMasteringDisplay {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub multiview_mode: VideoMultiviewMode,
    pub mastering: VideoMasteringDisplay,
    pub lighting: VideoContentLightLevel,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            frame_rate: 0,
            frame_rate_base: 0,
            x_offset: 0,
            y_offset: 0,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 0,
            sar_den: 0,
            primaries: VideoColorPrimaries::Undef,
            transfer: VideoTransferFunc::Undef,
            space: VideoColorSpace::Undef,
            color_range: VideoColorRange::Undef,
            multiview_mode: VideoMultiviewMode::Mode2D,
            mastering: VideoMasteringDisplay::default(),
            lighting: VideoContentLightLevel::default(),
        }
    }
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VLC_CODEC_VVC,
            profile: -1,
            level: -1,
            packetized: false,
            extra: Vec::new(),
            video: VideoFormat::default(),
        }
    }
}

/// Closed-caption stream descriptor (`decoder_cc_desc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DecoderCcDesc {
    pub i_608_channels: u32,
    pub i_708_channels: u64,
    pub i_reorder_depth: i32,
}

// ============================================================================
// H.266 NAL Unit Types & Parameter Set Types
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum H266NalUnitType {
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
pub enum H266SliceType {
    #[default]
    Unknown,
    B,
    P,
    I,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum XpsSetState {
    #[default]
    Missing = 0,
    Complete = 1,
    Sent = 2,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct H266ProfileTierLevel {
    pub general_profile_idc: u8,
    pub general_tier_flag: u8,
    pub general_level_idc: u8,
    pub ptl_frame_only_constraint_flag: u8,
    pub ptl_multilayer_enabled_flag: u8,
    pub ptl_sublayer_level_present_flag: [u8; H266_MAX_NUM_PTL_SUBLAYERS],
    pub ptl_sublayer_level_idc: [u8; H266_MAX_NUM_PTL_SUBLAYERS],
    pub ptl_num_sub_profiles: u8,
    pub ptl_general_sub_profile_idc: Vec<u32>,
    pub gci_present: u8,
    pub gci_num_additional_bits: u8,
    pub constraint_bytes: [u8; H266_MAX_CONSTRAINT_BYTES],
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
            ptl_general_sub_profile_idc: Vec::new(),
            gci_present: 0,
            gci_num_additional_bits: 0,
            constraint_bytes: [0; H266_MAX_CONSTRAINT_BYTES],
        }
    }
}

impl H266ProfileTierLevel {
    pub fn gci_num_constraint_bytes(&self) -> u8 {
        if self.gci_present == 0 {
            0
        } else {
            ((H266_MIN_CONSTRAINT_BITS + self.gci_num_additional_bits as usize + 7) / 8) as u8
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H26xConfWindow {
    pub left_offset: u32,
    pub right_offset: u32,
    pub top_offset: u32,
    pub bottom_offset: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H26xAspectRatio {
    pub aspect_ratio_idc: u8,
    pub sar_width: u16,
    pub sar_height: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H26xColourDescription {
    pub colour_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coeffs: u8,
    pub full_range_flag: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct H266GeneralHrdParameters {
    num_units_in_tick: u32,
    time_scale: u32,
    general_nal_hrd_params_present_flag: u8,
    general_vcl_hrd_params_present_flag: u8,
    general_du_hrd_params_present_flag: u8,
    hrd_cpb_cnt_minus1: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct H266DpbParameters {
    dpb_max_dec_pic_buffering_minus1: u32,
    dpb_max_num_reorder_pics: u32,
    dpb_max_latency_increase_plus1: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct H266VuiParameters {
    progressive_source_flag: u8,
    interlaced_source_flag: u8,
    aspect_ratio_info_present_flag: u8,
    aspect_ratio_constant_flag: u8,
    ar: H26xAspectRatio,
    overscan_info_present_flag: u8,
    overscan_appropriate_flag: u8,
    colour_description_present_flag: u8,
    colour: H26xColourDescription,
    chroma_loc_info_present_flag: u8,
    sample_loc_type_frame: u32,
    sample_loc_type_top_field: u32,
    sample_loc_type_bottom_field: u32,
}

impl Default for H266VuiParameters {
    fn default() -> Self {
        Self {
            progressive_source_flag: 0,
            interlaced_source_flag: 0,
            aspect_ratio_info_present_flag: 0,
            aspect_ratio_constant_flag: 0,
            ar: H26xAspectRatio::default(),
            overscan_info_present_flag: 0,
            overscan_appropriate_flag: 0,
            colour_description_present_flag: 0,
            colour: H26xColourDescription {
                colour_primaries: 2,
                transfer_characteristics: 2,
                matrix_coeffs: 2,
                full_range_flag: 0,
            },
            chroma_loc_info_present_flag: 0,
            sample_loc_type_frame: 0,
            sample_loc_type_top_field: 0,
            sample_loc_type_bottom_field: 0,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct H266VideoParameterSet {
    pub vps_video_parameter_set_id: u8,
    pub vps_max_layers_minus1: u8,
    pub vps_max_sub_layers_minus1: u8,
    pub vps_default_ptl_dpb_hrd_max_tid_flag: u8,
    pub vps_all_independent_layers_flag: u8,
    pub vps_num_output_layer_sets_minus2: u8,
    pub vps_each_layer_is_an_ols_flag: u8,
    pub vps_num_ptls_minus1: u8,
    pub profile_tier_level: Vec<H266ProfileTierLevel>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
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
    dpb_parameters: [H266DpbParameters; H266_MAX_NUM_PTL_SUBLAYERS],
    general_hrd_parameters: H266GeneralHrdParameters,
    pub sps_weighted_pred_flag: u8,
    pub sps_weighted_bipred_flag: u8,
    pub sps_long_term_ref_pics_flag: u8,
    pub sps_inter_layer_prediction_enabled_flag: u8,
    pub vui_parameters_present_flag: u8,
    vui: H266VuiParameters,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct H266PictureParameterSet {
    pub pps_pic_parameter_set_id: u8,
    pub pps_seq_parameter_set_id: u8,
    pub pps_pic_width_in_luma_samples: u32,
    pub pps_pic_heigth_in_luma_samples: u32,
    pub pps_conformance_window_flag: u8,
    pub conf_win: H26xConfWindow,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct H266DecodingCapabilityInformation {
    pub dci_num_ptls_minus1: u8,
    pub profile_tier_level: Vec<H266ProfileTierLevel>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct H266PictureHeader {
    pub nal_type: H266NalUnitType,
    pub nuh_temporal_id_plus1: u8,
    pub ph_gdr_or_irap_pic_flag: u8,
    pub ph_gdr_pic_flag: u8,
    pub ph_inter_slice_allowed_flag: u8,
    pub ph_intra_slice_allowed_flag: u8,
    pub ph_non_ref_pic_flag: u8,
    pub ph_pic_parameter_set_id: u8,
    pub ph_pic_order_cnt_lsb: u32,
    pub ph_recovery_poc_cnt: u32,
    pub ph_poc_msb_cycle_present_flag: u8,
    pub ph_poc_msb_cycle_val: u32,
}

impl Default for H266PictureHeader {
    fn default() -> Self {
        Self {
            nal_type: H266NalUnitType::Trail,
            nuh_temporal_id_plus1: 0,
            ph_gdr_or_irap_pic_flag: 0,
            ph_gdr_pic_flag: 0,
            ph_inter_slice_allowed_flag: 0,
            ph_intra_slice_allowed_flag: 0,
            ph_non_ref_pic_flag: 0,
            ph_pic_parameter_set_id: 0,
            ph_pic_order_cnt_lsb: 0,
            ph_recovery_poc_cnt: 0,
            ph_poc_msb_cycle_present_flag: 0,
            ph_poc_msb_cycle_val: 0,
        }
    }
}

/// POC computation state per layer (`h266_poc_ctx_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct H266PocCtx {
    pub prev_tid0_lsb: i32,
    pub prev_tid0_msb: i32,
    pub handle_cra_as_clvs_start_flag: bool,
    pub first_picture: bool,
}

impl Default for H266PocCtx {
    fn default() -> Self {
        Self {
            prev_tid0_lsb: 0,
            prev_tid0_msb: 0,
            handle_cra_as_clvs_start_flag: false,
            first_picture: true,
        }
    }
}

impl H266PocCtx {
    pub fn init(&mut self) {
        *self = Self::default();
    }
}

/// VVCDecoderConfigurationRecord header values (`struct h266_dcr_values`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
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

/// Parsed VVCDecoderConfigurationRecord parameters (`struct h266_dcr_params`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct H266DcrParams {
    pub vps: Vec<Vec<u8>>,
    pub sps: Vec<Vec<u8>>,
    pub pps: Vec<Vec<u8>>,
    pub seipref: Vec<Vec<u8>>,
    pub seisuff: Vec<Vec<u8>>,
    pub dci: Option<Vec<u8>>,
    pub opi: Option<Vec<u8>>,
    pub values: H266DcrValues,
}

// ============================================================================
// Bitstream Reader (with EP3B unescaping) & BitWriter
// ============================================================================

struct BitReader<'a> {
    data: &'a [u8],
    byte_idx: usize,
    cur_byte: u8,
    bits_left: u8,
    escaped: bool,
    zero_run: u8,
    bits_consumed: usize,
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
            zero_run: 0,
            bits_consumed: 0,
            error: false,
        }
    }

    fn pull_byte(&mut self) -> Option<u8> {
        while self.byte_idx < self.data.len() {
            let b = self.data[self.byte_idx];
            self.byte_idx += 1;
            if self.escaped && self.zero_run >= 2 && b == 0x03 {
                self.zero_run = 0;
                continue;
            }
            if b == 0x00 {
                self.zero_run = self.zero_run.saturating_add(1);
            } else {
                self.zero_run = 0;
            }
            return Some(b);
        }
        None
    }

    fn ensure_byte(&mut self) -> bool {
        if self.bits_left == 0 {
            match self.pull_byte() {
                Some(b) => {
                    self.cur_byte = b;
                    self.bits_left = 8;
                    true
                }
                None => false,
            }
        } else {
            true
        }
    }

    fn read_bits(&mut self, mut count: u8) -> u32 {
        if count == 0 {
            return 0;
        }
        let mut out = 0u32;
        while count > 0 {
            if !self.ensure_byte() {
                self.error = true;
                return 0;
            }
            let take = count.min(self.bits_left);
            let shift = self.bits_left - take;
            let mask = ((1u16 << take) - 1) as u8;
            let chunk = (self.cur_byte >> shift) & mask;
            out = (out << take) | chunk as u32;
            self.bits_left -= take;
            self.bits_consumed += take as usize;
            count -= take;
        }
        out
    }

    fn read1(&mut self) -> u8 {
        self.read_bits(1) as u8
    }

    fn skip_bits(&mut self, mut count: usize) {
        while count > 0 {
            if !self.ensure_byte() {
                self.error = true;
                return;
            }
            let take = count.min(self.bits_left as usize);
            self.bits_left -= take as u8;
            self.bits_consumed += take;
            count -= take;
        }
    }

    fn align(&mut self) {
        if self.bits_left > 0 && self.bits_left < 8 {
            self.bits_consumed += self.bits_left as usize;
            self.bits_left = 0;
        }
    }

    fn is_aligned(&self) -> bool {
        self.bits_left == 0 || self.bits_left == 8
    }

    fn pos(&self) -> usize {
        self.bits_consumed
    }

    fn eof(&mut self) -> bool {
        !self.ensure_byte()
    }

    fn read_ue(&mut self) -> u32 {
        let mut lz = 0u32;
        while self.read1() == 0 {
            if self.error {
                return 0;
            }
            lz += 1;
            if lz >= 32 {
                self.error = true;
                return 0;
            }
        }
        if lz == 0 {
            0
        } else {
            let suffix = self.read_bits(lz as u8) as u64;
            (((1u64 << lz) - 1) + suffix) as u32
        }
    }

    fn read_se(&mut self) -> i32 {
        let ue = self.read_ue() as i64;
        if (ue & 1) != 0 {
            ((ue + 1) >> 1) as i32
        } else {
            -(ue >> 1) as i32
        }
    }
}

// ============================================================================
// Low-Level Annex-B & H.266 NAL Helpers
// ============================================================================

/// Strips a leading Annex-B start code (`00 00 01` or `00+ 00 00 01`) and returns
/// the remaining NAL slice, matching `hxxx_strip_AnnexB_startcode`.
pub fn hxxx_strip_annexb_startcode(data: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    let mut idx = 0;
    while idx < data.len() && data[idx] <= 1 {
        let is_zero = data[idx] == 0;
        bitflow = (bitflow << 1) | u32::from(is_zero);
        idx += 1;
        if (bitflow & 0x01) == 0 {
            if (bitflow & 0x06) == 0x06 {
                return Some(&data[idx..]);
            }
            return None;
        }
    }
    None
}

/// Finds the byte offset of the first `0x00 0x00 0x01` Annex-B start code.
pub fn startcode_find_annexb(data: &[u8]) -> Option<usize> {
    data.windows(3).position(|w| w == ANNEXB_STARTCODE3)
}

/// Extracts the H.266 NAL unit type from the 2-byte NAL header (`p_buf[1] >> 3`).
pub fn h266_get_nal_type(nal: &[u8]) -> Option<H266NalUnitType> {
    if nal.len() < 2 {
        None
    } else {
        H266NalUnitType::from_u8(nal[1] >> 3)
    }
}

/// Extracts the `nuh_layer_id` from the 2-byte NAL header (`p_buf[0] & 0x3f`).
pub fn h266_get_nal_layer(nal: &[u8]) -> Option<u8> {
    nal.first().map(|b| b & 0x3f)
}

/// Checks if extradata begins with a `vvcC` / `VVCDecoderConfigurationRecord` header.
pub fn h266_is_vvcc(buf: &[u8]) -> bool {
    !buf.is_empty() && (buf[0] & 0xF8) == 0xF8
}

/// Shortcut to extract VPS/SPS/PPS ID from an unescaped NAL header + payload.
pub fn h266_get_xps_id(buf: &[u8]) -> Option<u8> {
    if buf.len() < 3 {
        return None;
    }
    let nal_type = h266_get_nal_type(buf)?;
    let mut bs = BitReader::new(&buf[2..], false);
    match nal_type {
        H266NalUnitType::Pps => {
            let id = bs.read_bits(6) as u8;
            if (id as usize) <= H266_PPS_ID_MAX && !bs.error {
                Some(id)
            } else {
                None
            }
        }
        H266NalUnitType::Sps => {
            let id = bs.read_bits(4) as u8;
            if (id as usize) <= H266_SPS_ID_MAX && !bs.error {
                Some(id)
            } else {
                None
            }
        }
        H266NalUnitType::Vps => {
            let id = bs.read_bits(4) as u8;
            if id != 0 && (id as usize) <= H266_VPS_ID_MAX && !bs.error {
                Some(id)
            } else {
                None
            }
        }
        _ => None,
    }
}

// ============================================================================
// H.266 RBSP Parsers (VPS, SPS, PPS, DCI, PH, SH, DCR, POC)
// ============================================================================

fn parse_general_constraint_info(bs: &mut BitReader<'_>, ptl: &mut H266ProfileTierLevel) -> bool {
    ptl.gci_present = bs.read1();
    if ptl.gci_present != 0 {
        for i in 0..8 {
            ptl.constraint_bytes[i] = bs.read_bits(8) as u8;
        }
        ptl.constraint_bytes[8] = bs.read_bits(7) as u8;
        let mut additional = bs.read_bits(8) as usize;
        if additional > 5 {
            bs.skip_bits(6);
            additional -= 6;
        }
        bs.skip_bits(additional);
    }
    bs.align();
    !bs.error
}

fn parse_profile_tier_level(
    bs: &mut BitReader<'_>,
    profile_tier_present: bool,
    max_num_sublayers_minus1: u8,
    ptl: &mut H266ProfileTierLevel,
) -> bool {
    if (max_num_sublayers_minus1 as usize) >= H266_MAX_NUM_PTL_SUBLAYERS {
        return false;
    }
    if profile_tier_present {
        ptl.general_profile_idc = bs.read_bits(7) as u8;
        ptl.general_tier_flag = bs.read1();
    }
    ptl.general_level_idc = bs.read_bits(8) as u8;
    ptl.ptl_frame_only_constraint_flag = bs.read1();
    ptl.ptl_multilayer_enabled_flag = bs.read1();

    if profile_tier_present && !parse_general_constraint_info(bs, ptl) {
        return false;
    }

    for i in 0..(max_num_sublayers_minus1 as usize) {
        ptl.ptl_sublayer_level_present_flag[i] = bs.read1();
    }
    bs.align();

    for i in 0..(max_num_sublayers_minus1 as usize) {
        if ptl.ptl_sublayer_level_present_flag[i] != 0 {
            ptl.ptl_sublayer_level_idc[i] = bs.read_bits(8) as u8;
        }
    }

    if profile_tier_present {
        ptl.ptl_num_sub_profiles = bs.read_bits(8) as u8;
        ptl.ptl_general_sub_profile_idc.clear();
        for _ in 0..(ptl.ptl_num_sub_profiles as usize) {
            let sub_prof = bs.read_bits(32);
            ptl.ptl_general_sub_profile_idc.push(sub_prof);
        }
    }

    !bs.error
}

fn parse_general_hrd_parameters(bs: &mut BitReader<'_>, hrd: &mut H266GeneralHrdParameters) -> bool {
    hrd.num_units_in_tick = bs.read_bits(32);
    hrd.time_scale = bs.read_bits(32);
    hrd.general_nal_hrd_params_present_flag = bs.read1();
    hrd.general_vcl_hrd_params_present_flag = bs.read1();
    if hrd.general_nal_hrd_params_present_flag != 0 || hrd.general_vcl_hrd_params_present_flag != 0 {
        bs.skip_bits(1);
        hrd.general_du_hrd_params_present_flag = bs.read1();
        if hrd.general_du_hrd_params_present_flag != 0 {
            bs.skip_bits(8);
        }
        bs.skip_bits(4);
        bs.skip_bits(4);
        if hrd.general_nal_hrd_params_present_flag != 0 {
            bs.skip_bits(4);
        }
        hrd.hrd_cpb_cnt_minus1 = bs.read_ue();
        if hrd.hrd_cpb_cnt_minus1 > 31 {
            return false;
        }
    }
    !bs.error
}

fn parse_sublayer_hrd_parameters(bs: &mut BitReader<'_>, hrd: &H266GeneralHrdParameters) -> bool {
    for _ in 0..=hrd.hrd_cpb_cnt_minus1 {
        bs.read_ue();
        bs.read_ue();
        if hrd.general_du_hrd_params_present_flag != 0 {
            bs.read_ue();
            bs.read_ue();
        }
        bs.skip_bits(1);
    }
    !bs.error
}

fn parse_ols_timing_hrd_parameters(
    bs: &mut BitReader<'_>,
    first_sublayer: u32,
    max_sublayers_val: u32,
    hrd: &H266GeneralHrdParameters,
) -> bool {
    for _ in first_sublayer..=max_sublayers_val {
        let mut fixed_pic_rate_within_cvs_flag = 0;
        if bs.read1() == 0 {
            fixed_pic_rate_within_cvs_flag = bs.read1();
        }
        if fixed_pic_rate_within_cvs_flag != 0 {
            bs.read_ue();
        } else if (hrd.general_nal_hrd_params_present_flag != 0
            || hrd.general_vcl_hrd_params_present_flag != 0)
            && hrd.hrd_cpb_cnt_minus1 == 0
        {
            bs.skip_bits(1);
        }
        if hrd.general_nal_hrd_params_present_flag != 0 {
            parse_sublayer_hrd_parameters(bs, hrd);
        }
        if hrd.general_vcl_hrd_params_present_flag != 0 {
            parse_sublayer_hrd_parameters(bs, hrd);
        }
    }
    !bs.error
}

fn parse_dpb_parameters(
    bs: &mut BitReader<'_>,
    sps_max_sublayers_minus1: u8,
    sublayer_info_flag: u8,
    dpb: &mut [H266DpbParameters; H266_MAX_NUM_PTL_SUBLAYERS],
) -> bool {
    let start = if sublayer_info_flag != 0 {
        0
    } else {
        sps_max_sublayers_minus1 as usize
    };
    for slot in &mut dpb[start..=(sps_max_sublayers_minus1 as usize)] {
        slot.dpb_max_dec_pic_buffering_minus1 = bs.read_ue();
        slot.dpb_max_num_reorder_pics = bs.read_ue();
        slot.dpb_max_latency_increase_plus1 = bs.read_ue();
    }
    !bs.error
}

fn parse_vui_parameters(bs: &mut BitReader<'_>, vui: &mut H266VuiParameters) -> bool {
    vui.progressive_source_flag = bs.read1();
    vui.interlaced_source_flag = bs.read1();
    bs.skip_bits(2);
    vui.aspect_ratio_info_present_flag = bs.read1();
    if vui.aspect_ratio_info_present_flag != 0 {
        vui.aspect_ratio_constant_flag = bs.read1();
        vui.ar.aspect_ratio_idc = bs.read_bits(8) as u8;
        if vui.ar.aspect_ratio_idc == 255 {
            vui.ar.sar_width = bs.read_bits(16) as u16;
            vui.ar.sar_height = bs.read_bits(16) as u16;
        }
    }
    vui.overscan_info_present_flag = bs.read1();
    if vui.overscan_info_present_flag != 0 {
        vui.overscan_appropriate_flag = bs.read1();
    }
    vui.colour_description_present_flag = bs.read1();
    if vui.colour_description_present_flag != 0 {
        vui.colour.colour_primaries = bs.read_bits(8) as u8;
        vui.colour.transfer_characteristics = bs.read_bits(8) as u8;
        vui.colour.matrix_coeffs = bs.read_bits(8) as u8;
        vui.colour.full_range_flag = bs.read1();
    } else {
        vui.colour.colour_primaries = 2;
        vui.colour.transfer_characteristics = 2;
        vui.colour.matrix_coeffs = 2;
    }
    vui.chroma_loc_info_present_flag = bs.read1();
    if vui.chroma_loc_info_present_flag != 0 {
        if vui.progressive_source_flag != 0 && vui.interlaced_source_flag == 0 {
            vui.sample_loc_type_frame = bs.read_ue();
        } else {
            vui.sample_loc_type_top_field = bs.read_ue();
            vui.sample_loc_type_bottom_field = bs.read_ue();
        }
    }
    !bs.error
}

fn parse_nal_unit_header_common(bs: &mut BitReader<'_>) -> bool {
    let zeroes = bs.read_bits(2);
    let nuh_layer_id = bs.read_bits(6);
    bs.skip_bits(8);
    zeroes == 0 && nuh_layer_id <= H266_MAX_NUH_LAYER_ID as u32 && !bs.error
}

pub fn h266_decode_vps(buf: &[u8], escaped: bool) -> Option<H266VideoParameterSet> {
    let mut bs = BitReader::new(buf, escaped);
    if !parse_nal_unit_header_common(&mut bs) {
        return None;
    }
    let mut vps = H266VideoParameterSet::default();
    vps.vps_video_parameter_set_id = bs.read_bits(4) as u8;
    if vps.vps_video_parameter_set_id == 0 {
        return None;
    }
    vps.vps_max_layers_minus1 = bs.read_bits(6) as u8;
    vps.vps_max_sub_layers_minus1 = bs.read_bits(3) as u8;
    if (vps.vps_max_sub_layers_minus1 as usize) >= H266_MAX_NUM_PTL_SUBLAYERS {
        return None;
    }
    if vps.vps_max_layers_minus1 != 0 {
        if vps.vps_max_sub_layers_minus1 != 0 {
            vps.vps_default_ptl_dpb_hrd_max_tid_flag = bs.read1();
        }
        vps.vps_all_independent_layers_flag = bs.read1();
    }
    for i in 0..=vps.vps_max_layers_minus1 {
        bs.skip_bits(6);
        if i > 0 && vps.vps_all_independent_layers_flag == 0 && bs.read1() == 0 {
            let max_tid_ref_present = bs.read1();
            for _ in 0..i {
                if bs.read1() != 0 && max_tid_ref_present != 0 {
                    bs.skip_bits(3);
                }
            }
        }
    }

    let mut vps_ols_mode_idc = 0u8;
    if vps.vps_max_layers_minus1 != 0 {
        if vps.vps_all_independent_layers_flag != 0 {
            vps.vps_each_layer_is_an_ols_flag = bs.read1();
        }
        if vps.vps_each_layer_is_an_ols_flag == 0 && vps.vps_all_independent_layers_flag == 0 {
            vps_ols_mode_idc = bs.read_bits(2) as u8;
            if vps_ols_mode_idc == 2 {
                vps.vps_num_output_layer_sets_minus2 = bs.read_bits(8) as u8;
                for _ in 1..=(vps.vps_num_output_layer_sets_minus2 as u32 + 1) {
                    bs.skip_bits(1 + vps.vps_max_layers_minus1 as usize);
                }
            }
        }
        vps.vps_num_ptls_minus1 = bs.read_bits(8) as u8;
    }

    let num_ptls = vps.vps_num_ptls_minus1 as usize + 1;
    if vps.vps_num_ptls_minus1 as usize > H266_VPS_MAX_NUM_PTLS_MINUS1 {
        return None;
    }
    let mut pt_present = vec![0u8; num_ptls];
    let mut pt_max_tid = vec![0u8; num_ptls];
    for i in 0..num_ptls {
        pt_present[i] = if i > 0 { bs.read1() } else { 1 };
        if vps.vps_default_ptl_dpb_hrd_max_tid_flag == 0 {
            pt_max_tid[i] = bs.read_bits(3) as u8;
        }
    }
    bs.align();

    vps.profile_tier_level = vec![H266ProfileTierLevel::default(); num_ptls];
    for i in 0..num_ptls {
        if !parse_profile_tier_level(
            &mut bs,
            pt_present[i] != 0,
            pt_max_tid[i],
            &mut vps.profile_tier_level[i],
        ) {
            return None;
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
    for _ in 0..total_num_olss {
        if vps.vps_num_ptls_minus1 != 0 && vps.vps_num_ptls_minus1 as u32 + 1 != total_num_olss {
            bs.skip_bits(8);
        }
    }

    if vps.vps_each_layer_is_an_ols_flag == 0 {
        let num_dpb_params_minus1 = bs.read_ue() as usize;
        if num_dpb_params_minus1 + 1 >= H266_MAX_NUM_DPB_PARAMS {
            return None;
        }
        let sublayer_dpb_present = if num_dpb_params_minus1 != 0 {
            bs.read1()
        } else {
            0
        };
        let mut dummy_dpb = [H266DpbParameters::default(); H266_MAX_NUM_PTL_SUBLAYERS];
        for _ in 0..=num_dpb_params_minus1 {
            let max_tid = if vps.vps_default_ptl_dpb_hrd_max_tid_flag == 0 {
                bs.read_bits(3) as u8
            } else {
                vps.vps_max_sub_layers_minus1
            };
            if max_tid > vps.vps_max_sub_layers_minus1 {
                return None;
            }
            if !parse_dpb_parameters(&mut bs, max_tid, sublayer_dpb_present, &mut dummy_dpb) {
                return None;
            }
        }
    }

    if bs.error { None } else { Some(vps) }
}

fn parse_pic_reflist(
    bs: &mut BitReader<'_>,
    sps_num_ref_pic_lists: u32,
    rpls_idx: u32,
    sps: &H266SequenceParameterSet,
) -> bool {
    let num_entries = bs.read_ue();
    if num_entries > 16 + 13 {
        return false;
    }
    let ltrp_in_header_flag =
        if sps.sps_long_term_ref_pics_flag != 0 && rpls_idx < sps_num_ref_pic_lists && num_entries != 0 {
            bs.read1()
        } else {
            0
        };
    for i in 0..num_entries {
        let inter_layer = if sps.sps_inter_layer_prediction_enabled_flag != 0 {
            bs.read1()
        } else {
            0
        };
        if inter_layer == 0 {
            let st_ref = if sps.sps_long_term_ref_pics_flag != 0 {
                bs.read1()
            } else {
                1
            };
            if st_ref != 0 {
                let abs_delta_poc_st = bs.read_ue();
                if abs_delta_poc_st > (1 << 15) - 1 {
                    return false;
                }
                let mut abs_delta = abs_delta_poc_st;
                if i == 0 || (sps.sps_weighted_pred_flag == 0 && sps.sps_weighted_bipred_flag == 0) {
                    abs_delta += 1;
                }
                if abs_delta > 0 {
                    bs.skip_bits(1);
                }
            } else if ltrp_in_header_flag == 0 {
                bs.skip_bits(sps.sps_log2_max_pic_order_cnt_lsb_minus4 as usize + 4);
            }
        } else {
            bs.read_ue();
        }
    }
    !bs.error
}

pub fn h266_decode_sps(buf: &[u8], escaped: bool) -> Option<H266SequenceParameterSet> {
    let mut bs = BitReader::new(buf, escaped);
    if !parse_nal_unit_header_common(&mut bs) {
        return None;
    }

    let mut sps = H266SequenceParameterSet::default();
    sps.sps_decoding_parameter_set_id = bs.read_bits(4) as u8;
    sps.sps_video_parameter_set_id = bs.read_bits(4) as u8;
    sps.sps_max_sublayers_minus1 = bs.read_bits(3) as u8;
    if (sps.sps_max_sublayers_minus1 as usize) >= H266_MAX_NUM_PTL_SUBLAYERS {
        return None;
    }
    sps.chroma_format_idc = bs.read_bits(2) as u8;
    let sps_log2_ctu_size_minus5 = bs.read_bits(2) as u8;
    sps.sps_ptl_dpb_hrd_params_present_flag = bs.read1();
    if sps.sps_ptl_dpb_hrd_params_present_flag != 0
        && !parse_profile_tier_level(
            &mut bs,
            true,
            sps.sps_max_sublayers_minus1,
            &mut sps.profile_tier_level[0],
        )
    {
        return None;
    }

    let ctb_log2_size_y = sps_log2_ctu_size_minus5 + 5;
    let ctb_size_y = 1u32 << ctb_log2_size_y;

    bs.skip_bits(1);
    if bs.read1() != 0 {
        bs.skip_bits(1);
    }

    sps.pic_width_max_in_luma_samples = bs.read_ue();
    sps.pic_height_max_in_luma_samples = bs.read_ue();
    sps.sps_conformance_window_flag = bs.read1();
    if sps.sps_conformance_window_flag != 0 {
        sps.conf_win.left_offset = bs.read_ue();
        sps.conf_win.right_offset = bs.read_ue();
        sps.conf_win.top_offset = bs.read_ue();
        sps.conf_win.bottom_offset = bs.read_ue();
    }

    if bs.read1() != 0 {
        let sps_num_subpics_minus1 = bs.read_ue();
        if sps_num_subpics_minus1 >= H266_MAX_SLICE_PER_AU {
            return None;
        }
        let mut sps_subpic_same_size_flag = 0;
        let mut sps_independent_subpics_flag = 0;
        if sps_num_subpics_minus1 != 0 {
            sps_independent_subpics_flag = bs.read1();
            sps_subpic_same_size_flag = bs.read1();
        }
        if sps_num_subpics_minus1 > 0 {
            for i in 0..=sps_num_subpics_minus1 {
                if sps_subpic_same_size_flag == 0 || i == 0 {
                    let tmp_w = sps.pic_width_max_in_luma_samples.div_ceil(ctb_size_y);
                    let tmp_h = sps.pic_height_max_in_luma_samples.div_ceil(ctb_size_y);
                    let read_w = if tmp_w == 0 { 0 } else { tmp_w.ilog2() as usize };
                    let read_h = if tmp_h == 0 { 0 } else { tmp_h.ilog2() as usize };
                    if i > 0 && sps.pic_width_max_in_luma_samples > ctb_size_y {
                        bs.skip_bits(read_w);
                    }
                    if i > 0 && sps.pic_height_max_in_luma_samples > ctb_size_y {
                        bs.skip_bits(read_h);
                    }
                    if i < sps_num_subpics_minus1 && sps.pic_width_max_in_luma_samples > ctb_size_y {
                        bs.skip_bits(read_w);
                    }
                    if i < sps_num_subpics_minus1 && sps.pic_height_max_in_luma_samples > ctb_size_y {
                        bs.skip_bits(read_h);
                    }
                }
                if sps_independent_subpics_flag == 0 {
                    bs.skip_bits(2);
                }
            }
        }
        let subpic_id_len_minus1 = bs.read_ue();
        if subpic_id_len_minus1 > 15 {
            return None;
        }
        if bs.read1() != 0 && bs.read1() != 0 {
            for _ in 0..=sps_num_subpics_minus1 {
                bs.skip_bits(subpic_id_len_minus1 as usize + 1);
            }
        }
    }

    sps.sps_bitdepth_minus8 = bs.read_ue();
    if sps.sps_bitdepth_minus8 > 8 {
        return None;
    }

    bs.skip_bits(2);
    sps.sps_log2_max_pic_order_cnt_lsb_minus4 = bs.read_bits(4) as u8;
    if sps.sps_log2_max_pic_order_cnt_lsb_minus4 > 12 {
        return None;
    }

    sps.sps_poc_msb_cycle_flag = bs.read1();
    if sps.sps_poc_msb_cycle_flag != 0 {
        sps.sps_poc_msb_cycle_len_minus1 = bs.read_ue();
        if sps.sps_poc_msb_cycle_len_minus1 > (32 - 5) - sps.sps_log2_max_pic_order_cnt_lsb_minus4 as u32 {
            return None;
        }
    }

    let extra_ph_bits_count = bs.read_bits(2) * 8;
    for _ in 0..extra_ph_bits_count {
        sps.sps_num_extra_ph_bits += bs.read1();
    }
    let extra_sh_bits_count = bs.read_bits(2) as usize * 8;
    bs.skip_bits(extra_sh_bits_count);

    if sps.sps_ptl_dpb_hrd_params_present_flag != 0 {
        let sublayer_dpb_flag = if sps.sps_max_sublayers_minus1 != 0 {
            bs.read1()
        } else {
            0
        };
        if !parse_dpb_parameters(
            &mut bs,
            sps.sps_max_sublayers_minus1,
            sublayer_dpb_flag,
            &mut sps.dpb_parameters,
        ) {
            return None;
        }
    }

    bs.read_ue();
    bs.skip_bits(1);
    bs.read_ue();
    if bs.read_ue() != 0 {
        bs.read_ue();
        bs.read_ue();
    }

    let dual_tree = if sps.chroma_format_idc != 0 {
        bs.read1()
    } else {
        0
    };
    if dual_tree != 0 {
        bs.read_ue();
        if bs.read_ue() != 0 {
            bs.read_ue();
            bs.read_ue();
        }
    }

    bs.read_ue();
    if bs.read_ue() != 0 {
        bs.read_ue();
        bs.read_ue();
    }

    let sps_max_luma_transform_size_64_flag = if ctb_size_y > 32 { bs.read1() } else { 0 };
    let sps_transform_skip_enabled_flag = bs.read1();
    if sps_transform_skip_enabled_flag != 0 {
        bs.read_ue();
        bs.skip_bits(1);
    }
    if bs.read1() != 0 {
        bs.skip_bits(2);
    }
    let sps_lfnst_enabled_flag = bs.read1();

    if sps.chroma_format_idc != 0 {
        let joint_cbcr = bs.read1();
        let same_qp = bs.read1();
        let num_qp_tables = if same_qp != 0 {
            1
        } else if joint_cbcr != 0 {
            3
        } else {
            2
        };
        let qp_bd_offset = 6 * sps.sps_bitdepth_minus8 as i32;
        for _ in 0..num_qp_tables {
            let start_minus26 = bs.read_se();
            if start_minus26 < -26 - qp_bd_offset || start_minus26 > 36 {
                return None;
            }
            let num_points_minus1 = bs.read_ue();
            if num_points_minus1 > (36 - start_minus26) as u32 {
                return None;
            }
            for _ in 0..=num_points_minus1 {
                bs.read_ue();
                bs.read_ue();
            }
        }
    }

    bs.skip_bits(1);
    if bs.read1() != 0 && sps.chroma_format_idc != 0 {
        bs.skip_bits(1);
    }
    bs.skip_bits(1);
    sps.sps_weighted_pred_flag = bs.read1();
    sps.sps_weighted_bipred_flag = bs.read1();
    sps.sps_long_term_ref_pics_flag = bs.read1();
    if sps.sps_video_parameter_set_id != 0 {
        sps.sps_inter_layer_prediction_enabled_flag = bs.read1();
    }

    bs.skip_bits(1);
    let rpl1_same_as_rpl0 = bs.read1();
    for _ in 0..(2 - rpl1_same_as_rpl0) {
        let num_rpls = bs.read_ue();
        if num_rpls > 64 {
            return None;
        }
        for j in 0..num_rpls {
            if !parse_pic_reflist(&mut bs, num_rpls, j, &sps) {
                return None;
            }
        }
    }

    bs.skip_bits(1);
    if bs.read1() != 0 {
        bs.skip_bits(1);
    }
    let amvr = bs.read1();
    if bs.read1() != 0 {
        bs.skip_bits(1);
    }
    bs.skip_bits(1);
    if bs.read1() != 0 {
        bs.skip_bits(1);
    }
    if bs.read1() != 0 {
        bs.skip_bits(1);
    }

    let six_minus_max_merge = bs.read_ue();
    if six_minus_max_merge > 6 {
        return None;
    }
    bs.skip_bits(1);
    if bs.read1() != 0 {
        bs.read_ue();
        bs.skip_bits(1);
        if amvr != 0 {
            bs.skip_bits(1);
        }
        if bs.read1() != 0 {
            bs.skip_bits(1);
        }
    }
    bs.skip_bits(2);
    let max_num_merge_cand = 6 - six_minus_max_merge;
    if max_num_merge_cand >= 2 && bs.read1() != 0 && max_num_merge_cand >= 3 {
        bs.read_ue();
    }

    let mut sps_act_enabled_flag = 0;
    bs.read_ue();
    bs.skip_bits(3);
    if sps.chroma_format_idc != 0 {
        bs.skip_bits(1);
    }
    if sps.chroma_format_idc == 1 {
        bs.skip_bits(2);
    }
    let sps_palette_enabled_flag = bs.read1();
    if sps.chroma_format_idc == 3 && sps_max_luma_transform_size_64_flag != 0 {
        sps_act_enabled_flag = bs.read1();
    }
    if sps_transform_skip_enabled_flag != 0 || sps_palette_enabled_flag != 0 {
        bs.read_ue();
    }
    if bs.read1() != 0 {
        bs.read_ue();
    }
    if bs.read1() != 0 {
        let num_ladf_minus2 = bs.read_bits(2);
        bs.read_se();
        for _ in 0..(num_ladf_minus2 + 1) {
            bs.read_se();
            bs.read_ue();
        }
    }
    if bs.read1() != 0 {
        if sps_lfnst_enabled_flag != 0 {
            bs.skip_bits(1);
        }
        if sps_act_enabled_flag != 0 && bs.read1() != 0 {
            bs.skip_bits(1);
        }
    }
    bs.skip_bits(2);
    if bs.read1() != 0 && bs.read1() != 0 {
        let num_ver = bs.read_ue();
        if num_ver > 3 {
            return None;
        }
        for _ in 0..num_ver {
            bs.read_ue();
        }
        let num_hor = bs.read_ue();
        if num_hor > 3 {
            return None;
        }
        for _ in 0..num_hor {
            bs.read_ue();
        }
    }

    if sps.sps_ptl_dpb_hrd_params_present_flag != 0 && bs.read1() != 0 {
        if !parse_general_hrd_parameters(&mut bs, &mut sps.general_hrd_parameters) {
            return None;
        }
        let first_sublayer = if sps.sps_max_sublayers_minus1 != 0 && bs.read1() != 0 {
            0
        } else {
            sps.sps_max_sublayers_minus1 as u32
        };
        if !parse_ols_timing_hrd_parameters(
            &mut bs,
            first_sublayer,
            sps.sps_max_sublayers_minus1 as u32,
            &sps.general_hrd_parameters,
        ) {
            return None;
        }
    }

    bs.skip_bits(1);
    sps.vui_parameters_present_flag = bs.read1();
    if sps.vui_parameters_present_flag != 0 {
        let _vui_payload_size_minus1 = bs.read_ue();
        bs.align();
        parse_vui_parameters(&mut bs, &mut sps.vui);
    }

    if bs.error { None } else { Some(sps) }
}

pub fn h266_decode_pps(buf: &[u8], escaped: bool) -> Option<H266PictureParameterSet> {
    let mut bs = BitReader::new(buf, escaped);
    if !parse_nal_unit_header_common(&mut bs) {
        return None;
    }
    let mut pps = H266PictureParameterSet::default();
    pps.pps_pic_parameter_set_id = bs.read_bits(6) as u8;
    pps.pps_seq_parameter_set_id = bs.read_bits(4) as u8;
    bs.skip_bits(1);
    pps.pps_pic_width_in_luma_samples = bs.read_ue();
    pps.pps_pic_heigth_in_luma_samples = bs.read_ue();
    pps.pps_conformance_window_flag = bs.read1();
    if pps.pps_conformance_window_flag != 0 {
        pps.conf_win.left_offset = bs.read_ue();
        pps.conf_win.right_offset = bs.read_ue();
        pps.conf_win.top_offset = bs.read_ue();
        pps.conf_win.bottom_offset = bs.read_ue();
    }
    if bs.error { None } else { Some(pps) }
}

pub fn h266_decode_dci(buf: &[u8], escaped: bool) -> Option<H266DecodingCapabilityInformation> {
    let mut bs = BitReader::new(buf, escaped);
    if !parse_nal_unit_header_common(&mut bs) {
        return None;
    }
    if bs.read_bits(4) != 0 {
        return None;
    }
    let num_ptls_minus1 = bs.read_bits(4) as u8;
    if (num_ptls_minus1 as usize) > H266_DCI_MAX_NUM_PTLS_MINUS1 {
        return None;
    }
    let mut dci = H266DecodingCapabilityInformation {
        dci_num_ptls_minus1: num_ptls_minus1,
        profile_tier_level: vec![H266ProfileTierLevel::default(); num_ptls_minus1 as usize + 1],
    };
    for ptl in &mut dci.profile_tier_level {
        if !parse_profile_tier_level(&mut bs, true, 0, ptl) {
            return None;
        }
    }
    if bs.error { None } else { Some(dci) }
}

fn parse_picture_header_rbsp<'a, F>(
    bs: &mut BitReader<'_>,
    get_matched_xps: &mut F,
    ph: &mut H266PictureHeader,
) -> bool
where
    F: FnMut(u8) -> (Option<&'a H266PictureParameterSet>, Option<&'a H266SequenceParameterSet>, Option<&'a H266VideoParameterSet>),
{
    ph.ph_gdr_or_irap_pic_flag = bs.read1();
    ph.ph_non_ref_pic_flag = bs.read1();
    if ph.ph_gdr_or_irap_pic_flag != 0 {
        ph.ph_gdr_pic_flag = bs.read1();
    }
    ph.ph_inter_slice_allowed_flag = bs.read1();
    ph.ph_intra_slice_allowed_flag = if ph.ph_inter_slice_allowed_flag != 0 {
        bs.read1()
    } else {
        1
    };
    let pps_id = bs.read_ue();
    if pps_id > H266_PPS_ID_MAX as u32 {
        return false;
    }
    ph.ph_pic_parameter_set_id = pps_id as u8;
    let (_, sps_opt, _) = get_matched_xps(ph.ph_pic_parameter_set_id);
    let Some(sps) = sps_opt else {
        return false;
    };
    ph.ph_pic_order_cnt_lsb = bs.read_bits(sps.sps_log2_max_pic_order_cnt_lsb_minus4 + 4);
    if ph.ph_gdr_pic_flag != 0 {
        ph.ph_recovery_poc_cnt = bs.read_ue();
    }
    bs.skip_bits(sps.sps_num_extra_ph_bits as usize);
    if sps.sps_poc_msb_cycle_flag != 0 {
        ph.ph_poc_msb_cycle_present_flag = bs.read1();
        if ph.ph_poc_msb_cycle_present_flag != 0 {
            ph.ph_poc_msb_cycle_val = bs.read_bits(sps.sps_poc_msb_cycle_len_minus1 as u8 + 1);
        }
    }
    !bs.error
}

fn decode_picture_or_slice_header<'a, F>(
    buf: &[u8],
    escaped: bool,
    is_slice_header: bool,
    get_matched_xps: &mut F,
) -> Option<H266PictureHeader>
where
    F: FnMut(u8) -> (Option<&'a H266PictureParameterSet>, Option<&'a H266SequenceParameterSet>, Option<&'a H266VideoParameterSet>),
{
    let mut bs = BitReader::new(buf, escaped);
    bs.skip_bits(8);
    let nal_type_raw = bs.read_bits(5) as u8;
    let nal_type = H266NalUnitType::from_u8(nal_type_raw)?;
    let nuh_temporal_id_plus1 = bs.read_bits(3) as u8;
    let mut ph = H266PictureHeader {
        nal_type,
        nuh_temporal_id_plus1,
        ..H266PictureHeader::default()
    };
    if is_slice_header && bs.read1() == 0 {
        return None;
    }
    if parse_picture_header_rbsp(&mut bs, get_matched_xps, &mut ph) {
        Some(ph)
    } else {
        None
    }
}

pub fn h266_decode_picture_header<'a, F>(
    buf: &[u8],
    escaped: bool,
    get_matched_xps: &mut F,
) -> Option<H266PictureHeader>
where
    F: FnMut(u8) -> (Option<&'a H266PictureParameterSet>, Option<&'a H266SequenceParameterSet>, Option<&'a H266VideoParameterSet>),
{
    decode_picture_or_slice_header(buf, escaped, false, get_matched_xps)
}

pub fn h266_decode_slice_header<'a, F>(
    buf: &[u8],
    escaped: bool,
    get_matched_xps: &mut F,
) -> Option<H266PictureHeader>
where
    F: FnMut(u8) -> (Option<&'a H266PictureParameterSet>, Option<&'a H266SequenceParameterSet>, Option<&'a H266VideoParameterSet>),
{
    decode_picture_or_slice_header(buf, escaped, true, get_matched_xps)
}

pub fn h266_get_profile_tier_level(
    dci: Option<&H266DecodingCapabilityInformation>,
    sps: Option<&H266SequenceParameterSet>,
) -> Option<(u8, u8)> {
    let ptl = if let Some(d) = dci {
        d.profile_tier_level.first()?
    } else if let Some(s) = sps {
        if s.sps_ptl_dpb_hrd_params_present_flag != 0 {
            &s.profile_tier_level[0]
        } else {
            return None;
        }
    } else {
        return None;
    };
    Some((ptl.general_profile_idc, ptl.general_level_idc))
}

pub fn h266_get_picture_size(sps: &H266SequenceParameterSet) -> Option<(u32, u32, u32, u32, u32, u32)> {
    if sps.chroma_format_idc > 3 {
        return None;
    }
    const SUB_WH: [[u32; 2]; 4] = [[1, 1], [2, 2], [2, 1], [1, 1]];
    let sub_w = SUB_WH[sps.chroma_format_idc as usize][0];
    let sub_h = SUB_WH[sps.chroma_format_idc as usize][1];

    let w = sps.pic_width_max_in_luma_samples;
    let h = sps.pic_height_max_in_luma_samples;
    let ox = sps.conf_win.left_offset.saturating_mul(sub_w);
    let oy = sps.conf_win.top_offset.saturating_mul(sub_h);
    let crop_w = sps.conf_win.left_offset.saturating_add(sps.conf_win.right_offset).saturating_mul(sub_w);
    let crop_h = sps.conf_win.top_offset.saturating_add(sps.conf_win.bottom_offset).saturating_mul(sub_h);
    if crop_w > w || crop_h > h {
        return None;
    }
    let vw = w - crop_w;
    let vh = h - crop_h;
    Some((ox, oy, w, h, vw, vh))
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

pub fn h266_get_aspect_ratio(sps: &H266SequenceParameterSet) -> Option<(u32, u32)> {
    if sps.vui.aspect_ratio_info_present_flag == 0 {
        return None;
    }
    let ar = &sps.vui.ar;
    if ar.aspect_ratio_idc != 255 {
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
        if ar.aspect_ratio_idc == 0 || ar.aspect_ratio_idc >= 17 {
            None
        } else {
            Some(AR_TABLE[ar.aspect_ratio_idc as usize - 1])
        }
    } else {
        Some((ar.sar_width as u32, ar.sar_height as u32))
    }
}

pub fn h266_get_colorimetry(
    sps: &H266SequenceParameterSet,
) -> Option<(VideoColorPrimaries, VideoTransferFunc, VideoColorSpace, VideoColorRange)> {
    if sps.vui_parameters_present_flag == 0 {
        return None;
    }
    let c = &sps.vui.colour;
    let primaries = match c.colour_primaries {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::Bt470M,
        5 => VideoColorPrimaries::Bt470Bg,
        6 => VideoColorPrimaries::Smtpe170,
        7 => VideoColorPrimaries::Smtpe240,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => VideoColorPrimaries::Ebu3213,
        _ => VideoColorPrimaries::Undef,
    };
    let transfer = match c.transfer_characteristics {
        1 | 6 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        7 => VideoTransferFunc::Smtpe240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => VideoTransferFunc::Bt2020,
        16 => VideoTransferFunc::SmtpeSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    };
    let space = match c.matrix_coeffs {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    };
    let range = if c.full_range_flag != 0 {
        VideoColorRange::Full
    } else {
        VideoColorRange::Limited
    };
    Some((primaries, transfer, space, range))
}

pub fn h266_get_slice_type(ph: &H266PictureHeader) -> H266SliceType {
    if ph.ph_inter_slice_allowed_flag == 0 {
        H266SliceType::I
    } else {
        H266SliceType::Unknown
    }
}

/// Computes the H.266 Picture Order Count (Spec 8.3.1), matching
/// `h266_compute_picture_order_count`.
pub fn h266_compute_picture_order_count(
    sps: &H266SequenceParameterSet,
    ph: &H266PictureHeader,
    ctx: &mut H266PocCtx,
) -> i32 {
    let no_output_before_recovery = ctx.first_picture
        || ph.nal_type == H266NalUnitType::IdrWRadl
        || ph.nal_type == H266NalUnitType::IdrNLp
        || ctx.handle_cra_as_clvs_start_flag;

    let nal_val = ph.nal_type as u8;
    let is_clvss = nal_val >= H266NalUnitType::IdrWRadl as u8
        && nal_val <= H266NalUnitType::RsvIrap11 as u8
        && no_output_before_recovery;

    let max_poc_lsb = 1i64 << (sps.sps_log2_max_pic_order_cnt_lsb_minus4 + 4);

    let (prev_lsb, prev_msb) = if ph.ph_poc_msb_cycle_present_flag == 0 && !is_clvss {
        (ctx.prev_tid0_lsb, ctx.prev_tid0_msb)
    } else {
        (0, 0)
    };

    let poc_msb: i64 = if ph.ph_poc_msb_cycle_present_flag != 0 {
        ph.ph_poc_msb_cycle_val as i64 * max_poc_lsb
    } else if is_clvss {
        0
    } else {
        let mut msb = prev_msb as i64;
        let order_diff = ph.ph_pic_order_cnt_lsb as i64 - prev_lsb as i64;
        if order_diff < 0 && -order_diff >= max_poc_lsb / 2 {
            msb += max_poc_lsb;
        } else if order_diff > max_poc_lsb / 2 {
            msb -= max_poc_lsb;
        }
        msb
    };

    if ph.nuh_temporal_id_plus1 == 1
        && ph.ph_non_ref_pic_flag == 0
        && ph.nal_type != H266NalUnitType::Radl
        && ph.nal_type != H266NalUnitType::Rasl
    {
        ctx.prev_tid0_msb = poc_msb as i32;
        ctx.prev_tid0_lsb = ph.ph_pic_order_cnt_lsb as i32;
    }

    ctx.first_picture = false;
    (poc_msb + ph.ph_pic_order_cnt_lsb as i64) as i32
}

fn add_nal_to_params(nal: &[u8], params: &mut H266DcrParams) {
    if nal.len() < 2 || nal.len() > u16::MAX as usize {
        return;
    }
    let Some(nal_type) = h266_get_nal_type(nal) else {
        return;
    };
    match nal_type {
        H266NalUnitType::Opi => params.opi = Some(nal.to_vec()),
        H266NalUnitType::Dci => params.dci = Some(nal.to_vec()),
        H266NalUnitType::Vps if params.vps.len() < H266_MAX_NUM_VPS => {
            params.vps.push(nal.to_vec());
        }
        H266NalUnitType::Sps if params.sps.len() < H266_MAX_NUM_SPS => {
            params.sps.push(nal.to_vec());
        }
        H266NalUnitType::Pps if params.pps.len() < H266_MAX_NUM_PPS => {
            params.pps.push(nal.to_vec());
        }
        H266NalUnitType::PrefixSei if params.seipref.len() < H266_MAX_NUM_SEI => {
            params.seipref.push(nal.to_vec());
        }
        H266NalUnitType::SuffixSei if params.seisuff.len() < H266_MAX_NUM_SEI => {
            params.seisuff.push(nal.to_vec());
        }
        _ => {}
    }
}

/// Parses a `VVCDecoderConfigurationRecord` (`vvcC`) extradata buffer.
pub fn h266_parse_decoder_configuration_record(buf: &[u8]) -> Option<H266DcrParams> {
    let mut params = H266DcrParams::default();
    let offset = {
        let mut bs = BitReader::new(buf, false);
        bs.skip_bits(5);
        let nal_len_size = bs.read_bits(2) as u8 + 1;
        if nal_len_size == 3 {
            return None;
        }
        params.values.nal_length_size = nal_len_size;
        params.values.ptl_present_flag = bs.read1();
        if params.values.ptl_present_flag != 0 {
            let ptl = &mut params.values.ptl;
            params.values.ols_idx = bs.read_bits(9) as u16;
            params.values.num_sublayers = bs.read_bits(3) as u8;
            params.values.constant_frame_rate = bs.read_bits(2) as u8;
            params.values.chroma_format_idc = bs.read_bits(2) as u8;
            params.values.bit_depth_minus8 = bs.read_bits(3) as u8;
            bs.skip_bits(5);
            bs.skip_bits(2);

            let num_bytes_constraint_info = bs.read_bits(6) as usize;
            if num_bytes_constraint_info > H266_MAX_CONSTRAINT_BYTES {
                return None;
            }
            ptl.gci_present = u8::from(num_bytes_constraint_info > 1);
            ptl.gci_num_additional_bits = if num_bytes_constraint_info * 8 > H266_MIN_CONSTRAINT_BITS {
                (num_bytes_constraint_info * 8 - H266_MIN_CONSTRAINT_BITS) as u8
            } else {
                0
            };

            ptl.general_profile_idc = bs.read_bits(7) as u8;
            ptl.general_tier_flag = bs.read1();
            ptl.general_level_idc = bs.read_bits(8) as u8;
            ptl.ptl_frame_only_constraint_flag = bs.read1();
            ptl.ptl_multilayer_enabled_flag = bs.read1();
            if num_bytes_constraint_info > 0 {
                for i in 0..(num_bytes_constraint_info - 1) {
                    ptl.constraint_bytes[i] = bs.read_bits(8) as u8;
                }
                ptl.constraint_bytes[num_bytes_constraint_info - 1] = bs.read_bits(6) as u8;
            } else {
                bs.skip_bits(6);
            }
            if !bs.is_aligned() {
                return None;
            }
            if params.values.num_sublayers > 1 {
                let sub_minus1 = (params.values.num_sublayers - 1) as usize;
                if sub_minus1 > H266_MAX_NUM_PTL_SUBLAYERS {
                    return None;
                }
                bs.skip_bits(8 - sub_minus1);
                for i in 0..sub_minus1 {
                    ptl.ptl_sublayer_level_present_flag[i] = bs.read1();
                }
                for i in 0..sub_minus1 {
                    if ptl.ptl_sublayer_level_present_flag[i] != 0 {
                        ptl.ptl_sublayer_level_idc[i] = bs.read_bits(8) as u8;
                    }
                }
                if !bs.is_aligned() {
                    return None;
                }
            }
            ptl.ptl_num_sub_profiles = bs.read_bits(8) as u8;
            ptl.ptl_general_sub_profile_idc.clear();
            for _ in 0..(ptl.ptl_num_sub_profiles as usize) {
                let v = bs.read_bits(32);
                ptl.ptl_general_sub_profile_idc.push(v);
            }
            params.values.max_picture_width = bs.read_bits(16) as u16;
            params.values.max_picture_height = bs.read_bits(16) as u16;
            params.values.avg_frame_rate = bs.read_bits(16) as u16;
        }
        if !bs.is_aligned() || bs.eof() || bs.error {
            return None;
        }
        bs.pos() / 8
    };

    let mut rem = &buf[offset..];
    if rem.is_empty() {
        return None;
    }
    let num_arrays = rem[0];
    rem = &rem[1..];

    for _ in 0..num_arrays {
        if rem.len() < 3 {
            return None;
        }
        let nalu_type = H266NalUnitType::from_u8(rem[0] & 0x1f)?;
        rem = &rem[1..];
        let num_nal = if nalu_type != H266NalUnitType::Opi && nalu_type != H266NalUnitType::Dci {
            if rem.len() < 3 {
                return None;
            }
            let count = u16::from_be_bytes([rem[0], rem[1]]);
            rem = &rem[2..];
            count
        } else {
            1
        };

        for _ in 0..num_nal {
            if rem.len() < 2 {
                return None;
            }
            let nalu_len = u16::from_be_bytes([rem[0], rem[1]]) as usize;
            rem = &rem[2..];
            if rem.len() < nalu_len {
                return None;
            }
            add_nal_to_params(&rem[..nalu_len], &mut params);
            rem = &rem[nalu_len..];
        }
    }

    Some(params)
}

/// Converts parsed DCR parameter NALs into Annex-B extradata (`00 00 00 01` prefixed).
pub fn h266_create_annexb_extradata_from_params(params: &H266DcrParams) -> Vec<u8> {
    let mut out = Vec::new();
    let append_slice = |out: &mut Vec<u8>, nal: &[u8]| {
        out.extend_from_slice(&ANNEXB_STARTCODE4);
        out.extend_from_slice(nal);
    };
    if let Some(opi) = &params.opi {
        append_slice(&mut out, opi);
    }
    if let Some(dci) = &params.dci {
        append_slice(&mut out, dci);
    }
    for vps in &params.vps {
        append_slice(&mut out, vps);
    }
    for sps in &params.sps {
        append_slice(&mut out, sps);
    }
    for pps in &params.pps {
        append_slice(&mut out, pps);
    }
    for sei in &params.seipref {
        append_slice(&mut out, sei);
    }
    for sei in &params.seisuff {
        append_slice(&mut out, sei);
    }
    out
}

// ============================================================================
// SEI Parsing & Closed Caption Storage
// ============================================================================

#[derive(Debug, Clone, Eq, PartialEq)]
enum HxxxSeiPayload {
    ItuT35Cc(Vec<u8>),
    FramePacking(VideoMultiviewMode),
    MasteringDisplay(VideoMasteringDisplay),
    ContentLightLevel(VideoContentLightLevel),
}

fn hxxx_parse_sei<F>(buf: &[u8], header_len: usize, mut callback: F)
where
    F: FnMut(&HxxxSeiPayload) -> bool,
{
    if buf.len() <= header_len {
        return;
    }
    let mut s = BitReader::new(&buf[header_len..], true);
    let mut cont = true;

    while !s.eof() && s.is_aligned() && cont {
        let mut sei_type = 0u32;
        while !s.eof() {
            let b = s.read_bits(8) as u8;
            sei_type = sei_type.saturating_add(b as u32);
            if b != 0xff {
                break;
            }
        }
        if s.error {
            return;
        }

        let mut sei_size = 0usize;
        while !s.eof() {
            let b = s.read_bits(8) as u8;
            sei_size = sei_size.saturating_add(b as usize);
            if b != 0xff {
                break;
            }
        }
        if s.error || s.eof() {
            return;
        }

        let start_bit_pos = s.pos();
        match sei_type {
            // HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35
            4 => {
                let mut t35 = Vec::with_capacity(sei_size.min(4096));
                for _ in 0..sei_size {
                    if s.eof() {
                        break;
                    }
                    t35.push(s.read_bits(8) as u8);
                }
                if !s.error && t35.len() > 4 && t35[0] == 0xb5 {
                    if t35[1] == 0x00 && t35[2] == 0x31 && t35.len() > 7 {
                        if &t35[3..7] == b"GA94" && t35[7] == 0x03 {
                            cont = callback(&HxxxSeiPayload::ItuT35Cc(t35[8..].to_vec()));
                        }
                    } else if t35[1] == 0x00
                        && t35[2] == 0x2f
                        && t35[3] == 0x03
                        && t35.len() > 5
                    {
                        cont = callback(&HxxxSeiPayload::ItuT35Cc(t35[5..].to_vec()));
                    }
                }
            }
            // HXXX_SEI_FRAME_PACKING_ARRANGEMENT
            45 => {
                s.read_ue();
                if s.read1() == 0 {
                    let packing_type = s.read_bits(7);
                    s.skip_bits(1);
                    let _interp = s.read_bits(6);
                    s.skip_bits(3);
                    let mode = match packing_type {
                        0 => VideoMultiviewMode::StereoCheckerboard,
                        1 => VideoMultiviewMode::StereoCol,
                        2 => VideoMultiviewMode::StereoRow,
                        3 => VideoMultiviewMode::StereoSbs,
                        4 => VideoMultiviewMode::StereoTb,
                        5 => VideoMultiviewMode::StereoFrame,
                        _ => VideoMultiviewMode::Mode2D,
                    };
                    cont = callback(&HxxxSeiPayload::FramePacking(mode));
                }
            }
            // HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME
            137 => {
                let mut md = VideoMasteringDisplay::default();
                for p in &mut md.primaries {
                    *p = s.read_bits(16) as u16;
                }
                for w in &mut md.white_point {
                    *w = s.read_bits(16) as u16;
                }
                md.max_luminance = s.read_bits(32);
                md.min_luminance = s.read_bits(32);
                if !s.error {
                    cont = callback(&HxxxSeiPayload::MasteringDisplay(md));
                }
            }
            // HXXX_SEI_CONTENT_LIGHT_LEVEL
            144 => {
                let cll = VideoContentLightLevel {
                    max_cll: s.read_bits(16) as u16,
                    max_fall: s.read_bits(16) as u16,
                };
                if !s.error {
                    cont = callback(&HxxxSeiPayload::ContentLightLevel(cll));
                }
            }
            _ => {}
        }

        let end_bit_pos = s.pos();
        let consumed = end_bit_pos.saturating_sub(start_bit_pos);
        let total_bits = sei_size.saturating_mul(8);
        if consumed > total_bits {
            break;
        }
        s.skip_bits(total_bits - consumed);
    }
}

/// Closed-caption storage (`cc_storage_t`).
#[derive(Debug, Clone, Default)]
pub struct CcStorage {
    pub flags: u32,
    pub dts: VlcTick,
    pub pts: VlcTick,
    current_data: Vec<u8>,
    current_608: u32,
    current_708: u64,
    current_reorder: bool,
    next_data: Vec<u8>,
    next_608: u32,
    next_708: u64,
    next_reorder: bool,
}

impl CcStorage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.next_data.clear();
        self.next_608 = 0;
        self.next_708 = 0;
        self.next_reorder = false;
    }

    pub fn append(&mut self, _top_field_first: bool, payload: &[u8]) {
        if payload.is_empty() {
            return;
        }
        // GA94 cc_count in lower 5 bits; extract raw ATSC cc triplets into CC buffer.
        let cc_count = (payload[0] & 0x1f) as usize;
        let needed = 2 + cc_count * 3;
        if payload.len() >= needed {
            for chunk in payload[2..needed].chunks_exact(3) {
                let cc_valid = (chunk[0] & 0x04) != 0;
                let cc_type = chunk[0] & 0x03;
                if cc_valid {
                    if cc_type <= 1 {
                        self.next_608 |= 1 << cc_type;
                    } else {
                        self.next_708 |= 1;
                    }
                    self.next_data.extend_from_slice(chunk);
                }
            }
            self.next_reorder = true;
        }
    }

    pub fn commit(&mut self, pic: &VlcFrame) {
        self.pts = pic.pts;
        self.dts = pic.dts;
        self.flags = pic.flags;
        self.current_data = std::mem::take(&mut self.next_data);
        self.current_608 = self.next_608;
        self.current_708 = self.next_708;
        self.current_reorder = self.next_reorder;
        self.reset();
    }

    pub fn get_current(&mut self) -> Option<(VlcFrame, DecoderCcDesc)> {
        if !self.current_reorder && self.current_data.is_empty() {
            return None;
        }
        let mut frame = VlcFrame::new(std::mem::take(&mut self.current_data));
        let ts = if self.current_reorder { self.pts } else { self.dts };
        frame.dts = ts;
        frame.pts = ts;
        frame.flags = self.flags & BLOCK_FLAG_TYPE_MASK;
        let desc = DecoderCcDesc {
            i_608_channels: self.current_608,
            i_708_channels: self.current_708,
            i_reorder_depth: if self.current_reorder { 4 } else { -1 },
        };
        self.current_608 = 0;
        self.current_708 = 0;
        self.current_reorder = false;
        Some((frame, desc))
    }
}

// ============================================================================
// Date & Bytestream Helpers (`date_t`, `block_bytestream_t`)
// ============================================================================

/// Fractional tick accumulator (`date_t` from `vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Date {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for Date {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 1,
            divider_den: 1,
            remainder: 0,
        }
    }
}

impl Date {
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = num;
        self.divider_den = den;
        self.remainder = 0;
    }

    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    pub fn get(&self) -> VlcTick {
        self.date
    }

    pub fn change(&mut self, num: u32, den: u32) {
        if self.divider_num != 0 && num != 0 {
            self.remainder = ((self.remainder as u64 * num as u64) / self.divider_num as u64) as u32;
        } else {
            self.remainder = 0;
        }
        self.divider_num = num;
        self.divider_den = den;
    }

    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (count as u128) * (CLOCK_FREQ as u128) * (self.divider_den as u128)
            + (self.remainder as u128);
        let num = self.divider_num as u128;
        self.date = self.date.saturating_add((dividend / num) as VlcTick);
        self.remainder = (dividend % num) as u32;
        self.date
    }
}

#[derive(Debug, Clone, Default)]
struct Bytestream {
    chunks: VecDeque<VlcFrame>,
    offset: usize,
    total: usize,
}

impl Bytestream {
    fn push(&mut self, frame: VlcFrame) {
        if frame.data.is_empty() {
            return;
        }
        self.total += frame.data.len();
        self.chunks.push_back(frame);
    }

    fn is_empty(&self) -> bool {
        self.total == 0
    }

    fn remaining(&self) -> usize {
        self.total
    }

    fn empty(&mut self) {
        self.chunks.clear();
        self.offset = 0;
        self.total = 0;
    }

    fn flush(&mut self) {
        while let Some(front) = self.chunks.front_mut() {
            if self.offset < front.data.len() {
                if self.offset > 0 {
                    front.data.drain(..self.offset);
                    self.offset = 0;
                }
                break;
            }
            self.offset -= front.data.len();
            self.chunks.pop_front();
        }
    }

    fn pop(&mut self) -> Option<VlcFrame> {
        self.flush();
        if self.chunks.is_empty() {
            return None;
        }
        if self.chunks.len() == 1 {
            let mut frame = self.chunks.pop_front()?;
            if self.offset > 0 {
                frame.data.drain(..self.offset);
                self.offset = 0;
            }
            self.total = 0;
            return Some(frame);
        }
        let back = self.chunks.pop_back()?;
        self.total = self.total.saturating_sub(back.data.len());
        Some(back)
    }

    fn skip_bytes(&mut self, mut n: usize) {
        n = n.min(self.total);
        self.total -= n;
        self.offset += n;
        self.flush();
    }

    fn get_bytes(&mut self, n: usize) -> Vec<u8> {
        let take = n.min(self.total);
        let mut out = Vec::with_capacity(take);
        let mut rem = take;
        while rem > 0 {
            let Some(front) = self.chunks.front() else {
                break;
            };
            let avail = front.data.len().saturating_sub(self.offset);
            let copy_len = avail.min(rem);
            out.extend_from_slice(&front.data[self.offset..self.offset + copy_len]);
            self.offset += copy_len;
            self.total -= copy_len;
            rem -= copy_len;
            if self.offset >= front.data.len() {
                self.chunks.pop_front();
                self.offset = 0;
            }
        }
        out
    }

    fn find_startcode_from_offset(&self, start_offset: usize) -> Option<usize> {
        if self.total < start_offset + 3 {
            return None;
        }
        // Build byte access across chunks starting at self.offset + start_offset.
        let mut pos = 0usize;
        let mut state = 0u8; // 0: initial, 1: saw 00, 2: saw 00 00
        let mut skip = self.offset + start_offset;
        for chunk in &self.chunks {
            if skip >= chunk.data.len() {
                skip -= chunk.data.len();
                continue;
            }
            let slice = &chunk.data[skip..];
            skip = 0;
            if state == 0 && slice.len() >= 3 {
                if let Some(found) = startcode_find_annexb(slice) {
                    return Some(start_offset + pos + found);
                }
                let n = slice.len();
                if slice[n - 2] == 0x00 && slice[n - 1] == 0x00 {
                    state = 2;
                } else if slice[n - 1] == 0x00 {
                    state = 1;
                }
                pos += n;
                continue;
            }
            for &b in slice {
                match state {
                    2 if b == 0x01 => return Some(start_offset + pos - 2),
                    2 if b == 0x00 => state = 2,
                    1 if b == 0x00 => state = 2,
                    _ => state = u8::from(b == 0x00),
                }
                pos += 1;
            }
        }
        None
    }
}

// ============================================================================
// H.266 Packetizer State Machine (`decoder_sys_t`)
// ============================================================================

#[derive(Debug, Clone, Default)]
struct H266Tuple<T> {
    nal: Option<VlcFrame>,
    decoded: Option<T>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum H266StreamMode {
    AnnexB,
    Vvc1,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
struct PreviousAuState {
    valid: bool,
    nuh_layer_id: u8,
    poc: i32,
}

#[derive(Debug, Clone, Default)]
struct CurrentPuQueues {
    pre: VecDeque<VlcFrame>,
    vcl: VecDeque<VlcFrame>,
    post: VecDeque<VlcFrame>,
}

/// Complete H.266 / VVC video packetizer mirroring `decoder_sys_t` in `modules/packetizer/h266.c`.
#[derive(Debug, Clone)]
pub struct H266Packetizer {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub mode: H266StreamMode,

    bytestream: Bytestream,
    synched: bool,

    pre: VecDeque<VlcFrame>,
    pus: VecDeque<VlcFrame>,
    current: CurrentPuQueues,
    post: VecDeque<VlcFrame>,

    rg_vps: Vec<H266Tuple<H266VideoParameterSet>>,
    rg_sps: Vec<H266Tuple<H266SequenceParameterSet>>,
    rg_pps: Vec<H266Tuple<H266PictureParameterSet>>,

    active_vps: Option<usize>,
    active_sps: Option<usize>,
    active_pps: Option<usize>,

    sets: XpsSetState,
    b_recovery_point: bool,
    previous: PreviousAuState,
    pocctx: Vec<H266PocCtx>,
    nal_length_size: u8,

    dts: Date,
    pts: VlcTick,
    b_need_ts: bool,
    ccs: CcStorage,
}

impl H266Packetizer {
    /// Opens and initializes a new H.266/VVC packetizer (`Open` in `h266.c`).
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_VVC {
            return Err(VlcError::Generic("input codec is not VVC (h266)".into()));
        }

        let mut fmt_out = fmt_in.clone();
        fmt_out.packetized = true;

        let mut dts = Date::default();
        if fmt_in.video.frame_rate_base != 0
            && fmt_in.video.frame_rate != 0
            && fmt_in.video.frame_rate <= u32::MAX / 2
        {
            dts.init(fmt_in.video.frame_rate * 2, fmt_in.video.frame_rate_base);
        } else {
            dts.init(2 * 30000, 1001);
        }

        let mut nal_length_size = 0;
        let mode;
        if h266_is_vvcc(&fmt_in.extra) {
            let params = h266_parse_decoder_configuration_record(&fmt_in.extra)
                .ok_or_else(|| VlcError::Generic("Invalid DCR extradata".into()))?;
            fmt_out.extra = h266_create_annexb_extradata_from_params(&params);
            nal_length_size = params.values.nal_length_size;
            mode = H266StreamMode::Vvc1;
        } else {
            mode = H266StreamMode::AnnexB;
        }

        let mut pkt = Self {
            fmt_in,
            fmt_out,
            mode,
            bytestream: Bytestream::default(),
            synched: false,
            pre: VecDeque::new(),
            pus: VecDeque::new(),
            current: CurrentPuQueues::default(),
            post: VecDeque::new(),
            rg_vps: vec![H266Tuple::default(); H266_MAX_NUM_VPS],
            rg_sps: vec![H266Tuple::default(); H266_MAX_NUM_SPS],
            rg_pps: vec![H266Tuple::default(); H266_MAX_NUM_PPS],
            active_vps: None,
            active_sps: None,
            active_pps: None,
            sets: XpsSetState::Missing,
            b_recovery_point: false,
            previous: PreviousAuState::default(),
            pocctx: vec![H266PocCtx::default(); H266_MAX_NUH_LAYER_ID as usize + 1],
            nal_length_size,
            dts,
            pts: VLC_TICK_INVALID,
            b_need_ts: true,
            ccs: CcStorage::new(),
        };

        if !pkt.fmt_out.extra.is_empty() {
            let extra = pkt.fmt_out.extra.clone();
            pkt.packetizer_header(&extra);
        }

        Ok(pkt)
    }

    /// Feeds Annex-B header/extradata to prime parameter sets (`packetizer_Header`).
    fn packetizer_header(&mut self, header: &[u8]) {
        let mut init_opt = Some(VlcFrame::new(header.to_vec()));
        while let Some(_discard) = self.packetize_annexb_step(Some(&mut init_opt)) {}
        while let Some(_discard) = self.packetize_annexb_step(None) {}
        self.synched = false;
        self.bytestream.empty();
    }

    /// Flushes internal buffers and resets state (`PacketizeFlush`).
    pub fn flush(&mut self) {
        self.synched = false;
        self.bytestream.empty();
        self.packetize_reset(true);
    }

    /// Extracts pending closed captions (`GetCc`).
    pub fn get_cc(&mut self) -> Option<(VlcFrame, DecoderCcDesc)> {
        self.ccs.get_current()
    }

    /// Packetizes a single input block step (`pf_packetize`).
    /// Pass `Some(&mut Some(frame))` to feed and iterate until `None`, or `None` to drain.
    pub fn packetize(&mut self, block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        match self.mode {
            H266StreamMode::AnnexB => self.packetize_annexb_step(block),
            H266StreamMode::Vvc1 => self.packetize_vvc1_step(block),
        }
    }

    /// Convenience helper: feeds `Some(frame)` (or drains with `None`) and returns all output AUs.
    pub fn packetize_frames(&mut self, mut input: Option<VlcFrame>) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        if input.is_some() {
            while let Some(frame) = self.packetize(Some(&mut input)) {
                out.push(frame);
            }
        } else {
            while let Some(frame) = self.packetize(None) {
                out.push(frame);
            }
        }
        out
    }

    fn packetize_reset(&mut self, b_flush: bool) {
        let _ = self.output_queues(false);
        let _ = self.current_queue_to_pu(true);

        if b_flush {
            self.sets = XpsSetState::Missing;
            self.b_recovery_point = false;
        }
        self.previous.valid = false;
        for ctx in &mut self.pocctx {
            ctx.init();
        }
        self.b_need_ts = true;
        self.dts.set(VLC_TICK_INVALID);
    }

    fn current_queue_to_pu(&mut self, b_all: bool) -> VecDeque<VlcFrame> {
        let mut output = VecDeque::new();
        if !self.current.vcl.is_empty() {
            output.append(&mut self.current.pre);
            output.append(&mut self.current.vcl);
            output.append(&mut self.current.post);
        } else {
            if b_all {
                self.current.pre.clear();
            }
            self.current.post.clear();
        }
        output
    }

    fn get_xps_copy(&self) -> VecDeque<VlcFrame> {
        let mut chain = VecDeque::new();
        for t in &self.rg_vps {
            if let Some(nal) = &t.nal {
                chain.push_back(nal.clone());
            }
        }
        for t in &self.rg_sps {
            if let Some(nal) = &t.nal {
                chain.push_back(nal.clone());
            }
        }
        for t in &self.rg_pps {
            if let Some(nal) = &t.nal {
                chain.push_back(nal.clone());
            }
        }
        chain
    }

    fn output_queues(&mut self, b_valid: bool) -> VecDeque<VlcFrame> {
        let mut output = VecDeque::new();

        let mut pu = self.current_queue_to_pu(false);
        if !pu.is_empty() {
            self.pus.append(&mut pu);
        }

        let mut xps = if self.b_recovery_point && self.sets != XpsSetState::Sent {
            self.get_xps_copy()
        } else {
            VecDeque::new()
        };

        if !self.pre.is_empty() {
            while let Some(front) = self.pre.front() {
                let Some(stripped) = hxxx_strip_annexb_startcode(&front.data) else {
                    break;
                };
                if stripped.len() < 2 {
                    break;
                }
                let Some(nal_type) = h266_get_nal_type(stripped) else {
                    break;
                };
                if nal_type != H266NalUnitType::Aud && nal_type != H266NalUnitType::Opi {
                    break;
                }
                if let Some(head) = self.pre.pop_front() {
                    output.push_back(head);
                }
            }
            output.append(&mut xps);
            output.append(&mut self.pre);
        } else if !xps.is_empty() {
            output.append(&mut xps);
        }

        if !self.pus.is_empty() {
            output.append(&mut self.pus);
            if let Some(first) = output.front_mut() {
                first.dts = self.dts.get();
                first.pts = self.pts;
            }
        }

        output.append(&mut self.post);

        if !output.is_empty() {
            let mut merged_flags = output.iter().fold(0u32, |acc, f| acc | f.flags);
            if !b_valid {
                merged_flags |= BLOCK_FLAG_DROP;
            }
            if let Some(first) = output.front_mut() {
                first.flags = merged_flags;
            }
        }

        output
    }

    fn insert_xps(&mut self, nal_type: H266NalUnitType, id: u8, nalb: &VlcFrame) -> bool {
        enum Kind {
            Vps(usize),
            Sps(usize),
            Pps(usize),
        }

        let kind = match nal_type {
            H266NalUnitType::Vps => {
                if id == 0 || (id as usize) > H266_VPS_ID_MAX {
                    return false;
                }
                Kind::Vps(id as usize - 1)
            }
            H266NalUnitType::Sps => {
                if (id as usize) > H266_SPS_ID_MAX {
                    return false;
                }
                Kind::Sps(id as usize)
            }
            H266NalUnitType::Pps => {
                if (id as usize) > H266_PPS_ID_MAX {
                    return false;
                }
                Kind::Pps(id as usize)
            }
            _ => return false,
        };

        let existing_nal = match kind {
            Kind::Vps(idx) => self.rg_vps[idx].nal.as_ref(),
            Kind::Sps(idx) => self.rg_sps[idx].nal.as_ref(),
            Kind::Pps(idx) => self.rg_pps[idx].nal.as_ref(),
        };

        if let Some(stored) = existing_nal {
            if let (Some(s_bytes), Some(n_bytes)) = (
                hxxx_strip_annexb_startcode(&stored.data),
                hxxx_strip_annexb_startcode(&nalb.data),
            ) {
                if s_bytes == n_bytes {
                    return true;
                }
            }
        }

        let Some(buf) = hxxx_strip_annexb_startcode(&nalb.data) else {
            return false;
        };

        match kind {
            Kind::Vps(idx) => {
                let was_active = self.active_vps == Some(idx) && self.rg_vps[idx].decoded.is_some();
                if was_active {
                    self.active_vps = None;
                }
                self.rg_vps[idx].decoded = None;
                self.rg_vps[idx].nal = None;
                let decoded = h266_decode_vps(buf, true);
                if decoded.is_none() {
                    return false;
                }
                self.rg_vps[idx].decoded = decoded;
                if was_active {
                    self.active_vps = Some(idx);
                }
                self.rg_vps[idx].nal = Some(nalb.clone());
                true
            }
            Kind::Sps(idx) => {
                let was_active = self.active_sps == Some(idx) && self.rg_sps[idx].decoded.is_some();
                if was_active {
                    self.active_sps = None;
                }
                self.rg_sps[idx].decoded = None;
                self.rg_sps[idx].nal = None;
                let decoded = h266_decode_sps(buf, true);
                if decoded.is_none() {
                    return false;
                }
                self.rg_sps[idx].decoded = decoded;
                if was_active {
                    self.active_sps = Some(idx);
                }
                self.rg_sps[idx].nal = Some(nalb.clone());
                true
            }
            Kind::Pps(idx) => {
                let was_active = self.active_pps == Some(idx) && self.rg_pps[idx].decoded.is_some();
                if was_active {
                    self.active_pps = None;
                }
                self.rg_pps[idx].decoded = None;
                self.rg_pps[idx].nal = None;
                let decoded = h266_decode_pps(buf, true);
                if decoded.is_none() {
                    return false;
                }
                self.rg_pps[idx].decoded = decoded;
                if was_active {
                    self.active_pps = Some(idx);
                }
                self.rg_pps[idx].nal = Some(nalb.clone());
                true
            }
        }
    }

    fn xps_ready(&self) -> bool {
        for pps_tuple in &self.rg_pps {
            if let Some(pps) = &pps_tuple.decoded {
                let sps_id = pps.pps_seq_parameter_set_id as usize;
                if let Some(sps) = self.rg_sps.get(sps_id).and_then(|t| t.decoded.as_ref()) {
                    let vps_id = sps.sps_video_parameter_set_id as usize;
                    if vps_id == 0
                        || self
                            .rg_vps
                            .get(vps_id - 1)
                            .and_then(|t| t.decoded.as_ref())
                            .is_some()
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn sets_to_annexb(
        &self,
        pps_idx: Option<usize>,
        sps_idx: Option<usize>,
        vps_idx: Option<usize>,
    ) -> Vec<u8> {
        let mut data = Vec::new();
        let append_ordered = |data: &mut Vec<u8>, active: Option<usize>, list: &[Option<&VlcFrame>]| {
            if let Some(a) = active {
                if let Some(Some(nal)) = list.get(a) {
                    data.extend_from_slice(&nal.data);
                }
            }
            for (i, nal_opt) in list.iter().enumerate() {
                if Some(i) != active {
                    if let Some(nal) = nal_opt {
                        data.extend_from_slice(&nal.data);
                    }
                }
            }
        };

        let vps_nals: Vec<_> = self.rg_vps.iter().map(|t| t.nal.as_ref()).collect();
        let sps_nals: Vec<_> = self.rg_sps.iter().map(|t| t.nal.as_ref()).collect();
        let pps_nals: Vec<_> = self.rg_pps.iter().map(|t| t.nal.as_ref()).collect();

        append_ordered(&mut data, vps_idx, &vps_nals);
        append_ordered(&mut data, sps_idx, &sps_nals);
        append_ordered(&mut data, pps_idx, &pps_nals);
        data
    }

    fn activate_sets(
        &mut self,
        pps_idx: Option<usize>,
        sps_idx: Option<usize>,
        vps_idx: Option<usize>,
    ) {
        self.active_pps = pps_idx;
        self.active_sps = sps_idx;
        self.active_vps = vps_idx;

        let Some(s_idx) = sps_idx else {
            return;
        };
        let Some(sps) = self.rg_sps.get(s_idx).and_then(|t| t.decoded.clone()) else {
            return;
        };
        let vps = vps_idx.and_then(|i| self.rg_vps.get(i).and_then(|t| t.decoded.as_ref()));

        if self.fmt_out.video.frame_rate == 0 || self.fmt_out.video.frame_rate_base == 0 {
            if let Some((num, den)) = h266_get_frame_rate(&sps, vps) {
                self.fmt_out.video.frame_rate = num;
                self.fmt_out.video.frame_rate_base = den;
                if num <= u32::MAX / 2
                    && (self.dts.divider_den != den || self.dts.divider_num != 2 * num)
                {
                    self.dts.change(2 * num, den);
                }
            }
            self.fmt_out.video.frame_rate = self.dts.divider_num >> 1;
            self.fmt_out.video.frame_rate_base = self.dts.divider_den;
        }

        if self.fmt_in.video.primaries == VideoColorPrimaries::Undef {
            if let Some((p, t, s, r)) = h266_get_colorimetry(&sps) {
                self.fmt_out.video.primaries = p;
                self.fmt_out.video.transfer = t;
                self.fmt_out.video.space = s;
                self.fmt_out.video.color_range = r;
            }
        }

        if let Some((ox, oy, w, h, vw, vh)) = h266_get_picture_size(&sps) {
            self.fmt_out.video.x_offset = ox;
            self.fmt_out.video.y_offset = oy;
            self.fmt_out.video.width = w;
            self.fmt_out.video.height = h;
            if self.fmt_in.video.visible_width == 0 {
                self.fmt_out.video.visible_width = vw;
                self.fmt_out.video.visible_height = vh;
            }
        }

        if self.fmt_in.video.sar_num == 0 || self.fmt_in.video.sar_den == 0 {
            if let Some((num, den)) = h266_get_aspect_ratio(&sps) {
                self.fmt_out.video.sar_num = num;
                self.fmt_out.video.sar_den = den;
            }
        }

        if self.fmt_out.extra.is_empty() && pps_idx.is_some() {
            self.fmt_out.extra = self.sets_to_annexb(pps_idx, sps_idx, vps_idx);
        }
    }

    fn parse_sei_callback(&mut self, sei: &HxxxSeiPayload) -> bool {
        match sei {
            HxxxSeiPayload::ItuT35Cc(cc_data) => {
                self.ccs.append(true, cc_data);
            }
            HxxxSeiPayload::FramePacking(mode) => {
                if self.fmt_in.video.multiview_mode == VideoMultiviewMode::Mode2D {
                    self.fmt_out.video.multiview_mode = *mode;
                }
            }
            HxxxSeiPayload::MasteringDisplay(md) => {
                self.fmt_out.video.mastering = *md;
            }
            HxxxSeiPayload::ContentLightLevel(cll) => {
                self.fmt_out.video.lighting = *cll;
            }
        }
        true
    }

    fn parse_stored_sei(&mut self) {
        let mut payloads = Vec::new();
        for frame in &self.current.pre {
            let Some(buf) = hxxx_strip_annexb_startcode(&frame.data) else {
                continue;
            };
            if buf.len() < 3 {
                continue;
            }
            if h266_get_nal_type(buf) == Some(H266NalUnitType::PrefixSei) {
                hxxx_parse_sei(buf, 2, |p| {
                    payloads.push(p.clone());
                    true
                });
            }
        }
        for payload in payloads {
            self.parse_sei_callback(&payload);
        }
    }

    fn get_xps_indices(&self, pps_id: u8) -> (Option<usize>, Option<usize>, Option<usize>) {
        let pps_idx = pps_id as usize;
        let Some(pps) = self.rg_pps.get(pps_idx).and_then(|t| t.decoded.as_ref()) else {
            return (None, None, None);
        };
        let sps_idx = pps.pps_seq_parameter_set_id as usize;
        let Some(sps) = self.rg_sps.get(sps_idx).and_then(|t| t.decoded.as_ref()) else {
            return (Some(pps_idx), None, None);
        };
        let vps_id = sps.sps_video_parameter_set_id as usize;
        if vps_id == 0 {
            return (Some(pps_idx), Some(sps_idx), None);
        }
        let vps_idx = vps_id - 1;
        let vps_valid = self
            .rg_vps
            .get(vps_idx)
            .and_then(|t| t.decoded.as_ref())
            .is_some();
        (
            Some(pps_idx),
            Some(sps_idx),
            if vps_valid { Some(vps_idx) } else { None },
        )
    }

    fn parse_frame_header(
        &mut self,
        nal_type: H266NalUnitType,
        buf: &[u8],
        frag: &mut VlcFrame,
        b_header: bool,
        is_slice_header: bool,
    ) -> Option<VecDeque<VlcFrame>> {
        let mut output_chain: Option<VecDeque<VlcFrame>> = None;

        if buf.len() < 3 {
            return None;
        }
        let mut b_new_au = !self.previous.valid;
        let layer = h266_get_nal_layer(buf)?;
        if layer >= H266_MAX_NUH_LAYER_ID {
            return None;
        }

        if b_header {
            let ph = {
                let rg_pps = &self.rg_pps;
                let rg_sps = &self.rg_sps;
                let rg_vps = &self.rg_vps;
                let mut lookup = |pps_id: u8| {
                    let pps = rg_pps.get(pps_id as usize).and_then(|t| t.decoded.as_ref());
                    let sps = pps.and_then(|p| {
                        rg_sps
                            .get(p.pps_seq_parameter_set_id as usize)
                            .and_then(|t| t.decoded.as_ref())
                    });
                    let vps = sps.and_then(|s| {
                        if s.sps_video_parameter_set_id == 0 {
                            None
                        } else {
                            rg_vps
                                .get(s.sps_video_parameter_set_id as usize - 1)
                                .and_then(|t| t.decoded.as_ref())
                        }
                    });
                    (pps, sps, vps)
                };
                if is_slice_header {
                    h266_decode_slice_header(buf, true, &mut lookup)
                } else {
                    h266_decode_picture_header(buf, true, &mut lookup)
                }
            };

            if self.previous.valid {
                b_new_au |= layer <= self.previous.nuh_layer_id;
            }
            self.previous.nuh_layer_id = layer;

            let mut matched_indices = (None, None, None);
            if let Some(ref ph_val) = ph {
                matched_indices = self.get_xps_indices(ph_val.ph_pic_parameter_set_id);
                if let Some(sps_idx) = matched_indices.1 {
                    if let Some(sps) = self.rg_sps[sps_idx].decoded.as_ref() {
                        let poc = h266_compute_picture_order_count(
                            sps,
                            ph_val,
                            &mut self.pocctx[layer as usize],
                        );
                        b_new_au |= poc != self.previous.poc;
                        self.previous.poc = poc;
                    }
                }
            }
            self.previous.valid = true;

            if b_new_au && !self.pus.is_empty() {
                let valid = self.sets != XpsSetState::Missing && self.b_recovery_point;
                output_chain = Some(self.output_queues(valid));
            }

            if ph.is_some() && b_new_au {
                self.activate_sets(matched_indices.0, matched_indices.1, matched_indices.2);
            }

            self.parse_stored_sei();

            match nal_type {
                H266NalUnitType::IdrWRadl
                | H266NalUnitType::IdrNLp
                | H266NalUnitType::Cra
                | H266NalUnitType::Gdr => {
                    frag.flags |= BLOCK_FLAG_TYPE_I;
                }
                _ => {
                    if let Some(ref ph_val) = ph {
                        match h266_get_slice_type(ph_val) {
                            H266SliceType::B => frag.flags |= BLOCK_FLAG_TYPE_B,
                            H266SliceType::P => frag.flags |= BLOCK_FLAG_TYPE_P,
                            H266SliceType::I => frag.flags |= BLOCK_FLAG_TYPE_I,
                            H266SliceType::Unknown => {}
                        }
                    }
                }
            }
        }

        if self.sets == XpsSetState::Missing && b_new_au && self.xps_ready() {
            self.sets = XpsSetState::Complete;
        }

        if self.sets != XpsSetState::Missing && (frag.flags & BLOCK_FLAG_TYPE_I) != 0 {
            self.b_recovery_point = true;
        }

        if !self.b_recovery_point {
            self.ccs.reset();
        }

        output_chain
    }

    fn parse_vcl(&mut self, nal_type: H266NalUnitType, mut frag: VlcFrame) -> Option<VecDeque<VlcFrame>> {
        let stripped = hxxx_strip_annexb_startcode(&frag.data).map(|s| s.to_vec());
        let Some(buf) = stripped else {
            self.current.vcl.push_back(frag);
            return None;
        };
        if buf.len() < 3 {
            self.current.vcl.push_back(frag);
            return None;
        }

        let sh_ph_in_sh = (buf[2] & 0x80) != 0;
        if sh_ph_in_sh {
            let mut pu = self.current_queue_to_pu(false);
            if !pu.is_empty() {
                self.pus.append(&mut pu);
            }
        }

        let valid_header = buf.len() >= 3 && h266_get_nal_layer(&buf).is_some_and(|l| l < H266_MAX_NUH_LAYER_ID);
        if !valid_header {
            return None;
        }

        let out = self.parse_frame_header(nal_type, &buf, &mut frag, sh_ph_in_sh, true);
        self.current.vcl.push_back(frag);
        out
    }

    fn parse_ph(&mut self, nal_type: H266NalUnitType, mut frag: VlcFrame) -> Option<VecDeque<VlcFrame>> {
        let stripped = hxxx_strip_annexb_startcode(&frag.data).map(|s| s.to_vec());
        let Some(buf) = stripped else {
            self.pre.push_back(frag);
            return None;
        };
        if buf.len() < 3 {
            self.pre.push_back(frag);
            return None;
        }

        let mut pu = self.current_queue_to_pu(false);
        if !pu.is_empty() {
            self.pus.append(&mut pu);
        }

        if h266_get_nal_layer(&buf).is_none_or(|l| l >= H266_MAX_NUH_LAYER_ID) {
            return None;
        }

        let out = self.parse_frame_header(nal_type, &buf, &mut frag, true, false);
        self.current.pre.push_back(frag);
        out
    }

    fn parse_vcl_asso(&mut self, nal_type: H266NalUnitType, nalb: VlcFrame) -> Option<VecDeque<VlcFrame>> {
        match nal_type {
            H266NalUnitType::PrefixAps | H266NalUnitType::PrefixSei => {
                if !self.current.vcl.is_empty() || !self.current.post.is_empty() {
                    let mut pu = self.current_queue_to_pu(true);
                    if !pu.is_empty() {
                        self.pus.append(&mut pu);
                    }
                }
                self.current.pre.push_back(nalb);
                None
            }
            H266NalUnitType::SuffixAps
            | H266NalUnitType::SuffixSei
            | H266NalUnitType::Fd
            | H266NalUnitType::RsvNvcl27
            | H266NalUnitType::Unspec30
            | H266NalUnitType::Unspec31 => {
                if self.current.vcl.is_empty() {
                    let valid = self.sets != XpsSetState::Missing && self.b_recovery_point;
                    return Some(self.output_queues(valid));
                }
                self.current.post.push_back(nalb);
                None
            }
            _ => None,
        }
    }

    fn parse_au_head(&mut self, nal_type: H266NalUnitType, nalb: VlcFrame) -> Option<VecDeque<VlcFrame>> {
        let mut ret = if !self.post.is_empty() {
            let valid = self.sets != XpsSetState::Missing && self.b_recovery_point;
            Some(self.output_queues(valid))
        } else {
            None
        };

        match nal_type {
            H266NalUnitType::Aud | H266NalUnitType::Opi => {
                if ret.is_none() && (!self.pus.is_empty() || !self.current.vcl.is_empty()) {
                    let valid = self.sets != XpsSetState::Missing && self.b_recovery_point;
                    ret = Some(self.output_queues(valid));
                }
                self.previous.valid = false;
                self.pre.push_back(nalb);
                return ret;
            }
            H266NalUnitType::Dci => {
                if self.fmt_out.profile == -1 {
                    if let Some(buf) = hxxx_strip_annexb_startcode(&nalb.data) {
                        if let Some(dci) = h266_decode_dci(buf, true) {
                            if let Some((profile, level)) = h266_get_profile_tier_level(Some(&dci), None) {
                                self.fmt_out.profile = profile as i32;
                                self.fmt_out.level = level as i32;
                            }
                        }
                    }
                }
            }
            H266NalUnitType::Vps | H266NalUnitType::Pps | H266NalUnitType::Sps => {
                if let Some(xps_buf) = hxxx_strip_annexb_startcode(&nalb.data) {
                    if let Some(id) = h266_get_xps_id(xps_buf) {
                        self.insert_xps(nal_type, id, &nalb);
                    }
                }
                if self.sets != XpsSetState::Sent {
                    return ret;
                }
            }
            _ => {}
        }

        self.current.pre.push_back(nalb);
        ret
    }

    fn parse_au_tail(&mut self, nal_type: H266NalUnitType, mut nalb: VlcFrame) -> Option<VecDeque<VlcFrame>> {
        if nal_type == H266NalUnitType::Eos {
            nalb.flags |= BLOCK_FLAG_END_OF_SEQUENCE;
            self.current.post.push_back(nalb);
            for ctx in &mut self.pocctx {
                ctx.init();
            }
            self.previous.valid = false;
            return None;
        }

        self.post.push_back(nalb);
        let valid = self.sets != XpsSetState::Missing && self.b_recovery_point;
        let mut ret = self.output_queues(valid);
        if let Some(first) = ret.front_mut() {
            first.flags |= BLOCK_FLAG_END_OF_SEQUENCE;
        }
        if ret.is_empty() && self.pus.is_empty() {
            ret = self.output_queues(false);
        }
        if ret.is_empty() { None } else { Some(ret) }
    }

    fn parse_non_vcl(&mut self, nal_type: H266NalUnitType, nalb: VlcFrame) -> Option<VecDeque<VlcFrame>> {
        match nal_type {
            H266NalUnitType::Opi
            | H266NalUnitType::Dci
            | H266NalUnitType::Vps
            | H266NalUnitType::Sps
            | H266NalUnitType::Pps
            | H266NalUnitType::Aud
            | H266NalUnitType::RsvNvcl26
            | H266NalUnitType::Unspec28
            | H266NalUnitType::Unspec29 => self.parse_au_head(nal_type, nalb),
            H266NalUnitType::Ph => self.parse_ph(nal_type, nalb),
            H266NalUnitType::Fd
            | H266NalUnitType::PrefixAps
            | H266NalUnitType::SuffixAps
            | H266NalUnitType::PrefixSei
            | H266NalUnitType::SuffixSei
            | H266NalUnitType::RsvNvcl27
            | H266NalUnitType::Unspec30
            | H266NalUnitType::Unspec31 => self.parse_vcl_asso(nal_type, nalb),
            _ => self.parse_au_tail(nal_type, nalb),
        }
    }

    fn gather_and_validate_chain(chain: Option<VecDeque<VlcFrame>>) -> Option<VlcFrame> {
        let chain = chain?;
        let first = chain.front()?;
        if (first.flags & BLOCK_FLAG_DROP) != 0 {
            return None;
        }
        let total_len: usize = chain.iter().map(|f| f.data.len()).sum();
        let mut data = Vec::with_capacity(total_len);
        for f in &chain {
            data.extend_from_slice(&f.data);
        }
        Some(VlcFrame {
            data,
            pts: first.pts,
            dts: first.dts,
            length: first.length,
            flags: first.flags,
            nb_samples: first.nb_samples,
        })
    }

    fn set_output_block_properties(&mut self, output: &mut VlcFrame) {
        let start = self.dts.get();
        if start != VLC_TICK_INVALID {
            self.dts.increment(2);
            output.length = self.dts.get() - start;
        }
        self.pts = VLC_TICK_INVALID;
        output.flags &= !BLOCK_FLAG_AU_END;
    }

    /// Parses an Annex-B 4-byte startcode-prefixed NAL fragment (`ParseNALBlock`).
    fn parse_nal_block(&mut self, pb_ts_used: &mut bool, mut frag: VlcFrame) -> Option<VlcFrame> {
        *pb_ts_used = false;
        let b_au_end = (frag.flags & BLOCK_FLAG_AU_END) != 0;

        if self.b_need_ts {
            if frag.dts != VLC_TICK_INVALID {
                self.dts.set(frag.dts);
            }
            self.pts = frag.pts;
            if self.dts.get() != VLC_TICK_INVALID {
                self.b_need_ts = false;
            }
            *pb_ts_used = true;
        }

        if frag.data.len() < 5 {
            return None;
        }

        let dts = frag.dts;
        let pts = frag.pts;
        let nal_type = h266_get_nal_type(&frag.data[4..])?;

        let mut output_chain = match nal_type {
            H266NalUnitType::IdrWRadl
            | H266NalUnitType::IdrNLp
            | H266NalUnitType::Cra
            | H266NalUnitType::Gdr
            | H266NalUnitType::RsvIrap11 => {
                frag.flags |= BLOCK_FLAG_TYPE_I;
                self.parse_vcl(nal_type, frag)
            }
            H266NalUnitType::Trail
            | H266NalUnitType::Stsa
            | H266NalUnitType::Radl
            | H266NalUnitType::Rasl
            | H266NalUnitType::RsvVcl4
            | H266NalUnitType::RsvVcl5
            | H266NalUnitType::RsvVcl6 => self.parse_vcl(nal_type, frag),
            _ => self.parse_non_vcl(nal_type, frag),
        };

        if b_au_end {
            if output_chain.is_none() {
                let valid = self.sets != XpsSetState::Missing && self.b_recovery_point;
                let q = self.output_queues(valid);
                if !q.is_empty() {
                    output_chain = Some(q);
                }
            }
            self.previous.valid = false;
        }

        let mut output = Self::gather_and_validate_chain(output_chain)?;
        if self.sets != XpsSetState::Sent {
            debug_assert_eq!(self.sets, XpsSetState::Complete);
            self.sets = XpsSetState::Sent;
        }
        self.set_output_block_properties(&mut output);
        if dts != VLC_TICK_INVALID && dts > self.dts.get() {
            self.dts.set(dts);
        }
        self.pts = pts;
        *pb_ts_used = true;
        Some(output)
    }

    fn packetize_parse(&mut self, pb_ts_used: &mut bool, mut block: VlcFrame) -> Option<VlcFrame> {
        while block.data.len() > 5 && block.data.last() == Some(&0x00) {
            block.data.pop();
        }
        self.parse_nal_block(pb_ts_used, block)
    }

    fn packetize_drain(&mut self) -> Option<VlcFrame> {
        let mut pu = self.current_queue_to_pu(true);
        if !pu.is_empty() {
            self.pus.append(&mut pu);
        }
        if !self.pus.is_empty() {
            let valid = self.sets != XpsSetState::Missing && self.b_recovery_point;
            let chain = self.output_queues(valid);
            let mut out = Self::gather_and_validate_chain(Some(chain))?;
            self.set_output_block_properties(&mut out);
            return Some(out);
        }
        None
    }

    fn packetize_annexb_block(&mut self, mut pp_block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        const AU_MIN_SIZE: usize = 5;
        const STARTCODE_LEN: usize = 3;

        let has_input = pp_block.as_ref().is_some_and(|b| b.is_some());
        if !has_input && self.bytestream.is_empty() {
            return None;
        }

        let input_discontinuity = pp_block
            .as_ref()
            .and_then(|b| b.as_ref())
            .is_some_and(|f| (f.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0);

        if input_discontinuity {
            if let Some(drained) = self.packetize_annexb_block(None) {
                return Some(drained);
            }
            self.synched = false;
            self.bytestream.empty();
            self.packetize_reset(false);
        }

        if let Some(slot) = pp_block.as_deref_mut() {
            if let Some(block) = slot.take() {
                self.bytestream.push(block);
            }
        }

        loop {
            if !self.synched {
                let startcode_offset = self.bytestream.find_startcode_from_offset(0)?;
                self.synched = true;
                if startcode_offset > 0 {
                    self.bytestream.skip_bytes(startcode_offset);
                }
            }

            let block_size = if let Some(next_off) = self.bytestream.find_startcode_from_offset(STARTCODE_LEN) {
                next_off
            } else {
                if pp_block.is_some() || self.bytestream.is_empty() {
                    return None;
                }
                let rem = self.bytestream.remaining();
                if rem == 0 {
                    return None;
                }
                let au_end = self
                    .bytestream
                    .chunks
                    .front()
                    .is_some_and(|f| (f.flags & BLOCK_FLAG_AU_END) != 0);
                if rem <= STARTCODE_LEN && !au_end {
                    self.bytestream.skip_bytes(rem);
                    return None;
                }
                rem
            };

            self.bytestream.flush();
            self.synched = false;

            if block_size + 1 < AU_MIN_SIZE {
                self.bytestream.skip_bytes(block_size);
                return None;
            }

            let (front_pts, front_dts, front_flags, front_len) = match self.bytestream.chunks.front() {
                Some(f) => (f.pts, f.dts, f.flags, f.data.len()),
                None => return None,
            };

            let mut nal_data = Vec::with_capacity(block_size + 1);
            nal_data.push(ANNEXB_STARTCODE3[0]);
            nal_data.extend_from_slice(&self.bytestream.get_bytes(block_size));

            let mut pic = VlcFrame::new(nal_data);
            pic.pts = front_pts;
            pic.dts = front_dts;
            if (front_flags & BLOCK_FLAG_AU_END) != 0 && front_len == block_size {
                pic.flags |= BLOCK_FLAG_AU_END;
            }

            let mut used_ts = false;
            let parsed = self.packetize_parse(&mut used_ts, pic);
            if used_ts {
                if let Some(front) = self.bytestream.chunks.front_mut() {
                    front.dts = VLC_TICK_INVALID;
                    front.pts = VLC_TICK_INVALID;
                }
            }

            if let Some(out) = parsed {
                if let Some(slot) = pp_block {
                    *slot = self.bytestream.pop();
                }
                return Some(out);
            }
        }
    }

    fn packetize_annexb_step(&mut self, pp_block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let is_draining = pp_block.is_none();
        if let Some(out) = self.packetize_annexb_block(pp_block) {
            return Some(out);
        }
        if is_draining {
            return self.packetize_drain();
        }
        None
    }

    fn packetize_vvc1_step(&mut self, pp_block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let Some(slot) = pp_block else {
            return self.packetize_drain();
        };
        let Some(block) = slot.take() else {
            return None;
        };
        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return None;
        }

        let len_size = self.nal_length_size as usize;
        if len_size == 0 || len_size > 4 {
            return None;
        }

        let mut offset = 0usize;
        let mut out_chain: Option<VlcFrame> = None;

        while offset + len_size <= block.data.len() {
            let mut nalu_size = 0usize;
            for i in 0..len_size {
                nalu_size = (nalu_size << 8) | (block.data[offset + i] as usize);
            }
            offset += len_size;

            if nalu_size == 0 || offset + nalu_size > block.data.len() {
                break;
            }

            let mut nal_buf = Vec::with_capacity(4 + nalu_size);
            nal_buf.extend_from_slice(&ANNEXB_STARTCODE4);
            nal_buf.extend_from_slice(&block.data[offset..offset + nalu_size]);
            offset += nalu_size;

            let mut nal = VlcFrame::new(nal_buf);
            nal.dts = block.dts;
            nal.pts = block.pts;

            let mut dummy_ts = false;
            if let Some(pic) = self.parse_nal_block(&mut dummy_ts, nal) {
                match &mut out_chain {
                    None => out_chain = Some(pic),
                    Some(existing) => existing.data.extend_from_slice(&pic.data),
                }
            }
        }

        out_chain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct BitWriter {
        bytes: Vec<u8>,
        cur: u8,
        bits: u8,
    }

    impl BitWriter {
        fn new() -> Self {
            Self {
                bytes: Vec::new(),
                cur: 0,
                bits: 0,
            }
        }

        fn write_bit(&mut self, bit: u8) {
            self.cur = (self.cur << 1) | (bit & 1);
            self.bits += 1;
            if self.bits == 8 {
                self.bytes.push(self.cur);
                self.cur = 0;
                self.bits = 0;
            }
        }

        fn write_bits(&mut self, val: u32, count: u8) {
            for shift in (0..count).rev() {
                self.write_bit(((val >> shift) & 1) as u8);
            }
        }

        fn write_ue(&mut self, val: u32) {
            let code = val + 1;
            let len = 32 - code.leading_zeros() as u8;
            for _ in 0..(len - 1) {
                self.write_bit(0);
            }
            self.write_bits(code, len);
        }

        fn write_se(&mut self, val: i32) {
            let mapped = if val <= 0 {
                (-val * 2) as u32
            } else {
                (val * 2 - 1) as u32
            };
            self.write_ue(mapped);
        }

        fn finish(mut self) -> Vec<u8> {
            self.write_bit(1); // rbsp_stop_one_bit so trailing byte is never 0x00
            if self.bits > 0 {
                self.cur <<= 8 - self.bits;
                self.bytes.push(self.cur);
            }
            self.bytes
        }
    }

    fn build_test_sps(width: u32, height: u32) -> Vec<u8> {
        let mut bw = BitWriter::new();
        // NAL unit header: layer=0, type=15 (SPS), temporal_id_plus1=1
        bw.write_bits(0, 2);
        bw.write_bits(0, 6);
        bw.write_bits(H266NalUnitType::Sps as u32, 5);
        bw.write_bits(1, 3);

        bw.write_bits(0, 4); // sps_decoding_parameter_set_id
        bw.write_bits(0, 4); // sps_video_parameter_set_id
        bw.write_bits(0, 3); // sps_max_sublayers_minus1
        bw.write_bits(1, 2); // chroma_format_idc = 1 (4:2:0)
        bw.write_bits(2, 2); // sps_log2_ctu_size_minus5 = 2 (128)
        bw.write_bit(0); // sps_ptl_dpb_hrd_params_present_flag
        bw.write_bit(0); // sps_gdr_enabled_flag
        bw.write_bit(0); // sps_ref_pic_resampling_enabled_flag
        bw.write_ue(width);
        bw.write_ue(height);
        bw.write_bit(0); // sps_conformance_window_flag
        bw.write_bit(0); // sps_subpic_info_present_flag
        bw.write_ue(2); // sps_bitdepth_minus8 = 2 (10-bit)
        bw.write_bits(0, 2);
        bw.write_bits(4, 4); // log2_max_pic_order_cnt_lsb_minus4 = 4 => MaxPocLsb = 256
        bw.write_bit(0); // sps_poc_msb_cycle_flag
        bw.write_bits(0, 2); // sps_num_extra_ph_bytes
        bw.write_bits(0, 2); // sps_num_extra_sh_bytes

        bw.write_ue(0);
        bw.write_bit(0);
        bw.write_ue(0);
        bw.write_ue(0);
        bw.write_bit(0); // dual_tree_intra
        bw.write_ue(0);
        bw.write_ue(0);
        bw.write_bit(0); // max_luma_transform_size_64 (CtbSizeY=128 > 32)
        bw.write_bit(0); // transform_skip
        bw.write_bit(0); // mts
        bw.write_bit(0); // lfnst
        bw.write_bit(0); // joint_cbcr
        bw.write_bit(1); // same_qp_table_for_chroma
        bw.write_se(0); // qp_table_start_minus26
        bw.write_ue(0); // num_points_in_qp_table_minus1
        bw.write_ue(0);
        bw.write_ue(0);
        bw.write_bit(0); // sao
        bw.write_bit(0); // alf
        bw.write_bit(0); // lmcs
        bw.write_bit(0); // weighted_pred
        bw.write_bit(0); // weighted_bipred
        bw.write_bit(0); // long_term_ref_pics
        bw.write_bit(0);
        bw.write_bit(1); // rpl1_same_as_rpl0
        bw.write_ue(0); // num_ref_pic_lists
        bw.write_bit(0);
        bw.write_bit(0); // temporal_mvp
        bw.write_bit(0); // amvr
        bw.write_bit(0); // bdof
        bw.write_bit(0);
        bw.write_bit(0); // dmvr
        bw.write_bit(0); // mmvd
        bw.write_ue(5); // six_minus_max_num_merge_cand => MaxNumMergeCand = 1
        bw.write_bit(0);
        bw.write_bit(0); // affine
        bw.write_bits(0, 2);
        bw.write_ue(0);
        bw.write_bits(3, 3);
        bw.write_bit(0); // chroma_format_idc == 1
        bw.write_bits(0, 2); // chroma_format_idc == 1
        bw.write_bit(0); // palette
        bw.write_bit(0); // ibc
        bw.write_bit(0); // ladf
        bw.write_bit(0); // explicit_scaling_list
        bw.write_bits(0, 2);
        bw.write_bit(0); // virtual_boundaries
        bw.write_bit(0);
        bw.write_bit(0); // vui_parameters_present_flag
        bw.finish()
    }

    fn build_test_pps(pps_id: u8, sps_id: u8, width: u32, height: u32) -> Vec<u8> {
        let mut bw = BitWriter::new();
        bw.write_bits(0, 2);
        bw.write_bits(0, 6);
        bw.write_bits(H266NalUnitType::Pps as u32, 5);
        bw.write_bits(1, 3);
        bw.write_bits(pps_id as u32, 6);
        bw.write_bits(sps_id as u32, 4);
        bw.write_bit(0);
        bw.write_ue(width);
        bw.write_ue(height);
        bw.write_bit(0);
        bw.finish()
    }

    fn build_test_slice_with_ph(
        nal_type: H266NalUnitType,
        pps_id: u8,
        poc_lsb: u32,
        inter_allowed: bool,
    ) -> Vec<u8> {
        let mut bw = BitWriter::new();
        bw.write_bits(0, 2);
        bw.write_bits(0, 6);
        bw.write_bits(nal_type as u32, 5);
        bw.write_bits(1, 3);

        bw.write_bit(1); // sh_picture_header_in_slice_header_flag
        bw.write_bit(u8::from(
            nal_type == H266NalUnitType::IdrWRadl
                || nal_type == H266NalUnitType::IdrNLp
                || nal_type == H266NalUnitType::Cra,
        ));
        bw.write_bit(0); // ph_non_ref_pic_flag
        if nal_type == H266NalUnitType::IdrWRadl
            || nal_type == H266NalUnitType::IdrNLp
            || nal_type == H266NalUnitType::Cra
        {
            bw.write_bit(0); // ph_gdr_pic_flag
        }
        bw.write_bit(u8::from(inter_allowed));
        if inter_allowed {
            bw.write_bit(1); // ph_intra_slice_allowed_flag
        }
        bw.write_ue(pps_id as u32);
        bw.write_bits(poc_lsb, 8); // sps_log2_max_pic_order_cnt_lsb_minus4(4) + 4 = 8
        bw.write_bits(0xAA, 8); // dummy slice payload
        bw.finish()
    }

    #[test]
    fn test_constants_and_nal_helpers() {
        assert_eq!(VLC_CODEC_VVC, VlcFourcc::from_bytes(*b"h266"));
        assert!(h266_is_vvcc(&[0xF8]));
        assert!(!h266_is_vvcc(&[0x01]));
        assert!(!h266_is_vvcc(&[]));

        let annexb = [0x00, 0x00, 0x00, 0x01, 0x02, (15 << 3) | 1];
        assert_eq!(startcode_find_annexb(&annexb), Some(1));
        let stripped = hxxx_strip_annexb_startcode(&annexb).expect("valid startcode");
        assert_eq!(h266_get_nal_layer(stripped), Some(2));
        assert_eq!(h266_get_nal_type(stripped), Some(H266NalUnitType::Sps));

        let mut dts = Date::default();
        dts.init(2 * 30000, 1001);
        dts.set(VLC_TICK_0);
        let next = dts.increment(2);
        // 1001 / 30000 * 1_000_000 = 33_366 us
        assert_eq!(next - VLC_TICK_0, 33_366);
    }

    #[test]
    fn test_sps_pps_decode_and_poc_wrap() {
        let sps_bytes = build_test_sps(1920, 1080);
        let sps = h266_decode_sps(&sps_bytes, true).expect("SPS should decode");
        assert_eq!(h266_get_picture_size(&sps), Some((0, 0, 1920, 1080, 1920, 1080)));
        assert_eq!(h266_get_xps_id(&sps_bytes), Some(0));

        let pps_bytes = build_test_pps(3, 0, 1920, 1080);
        let pps = h266_decode_pps(&pps_bytes, true).expect("PPS should decode");
        assert_eq!(pps.pps_pic_parameter_set_id, 3);
        assert_eq!(pps.pps_seq_parameter_set_id, 0);
        assert_eq!(h266_get_xps_id(&pps_bytes), Some(3));

        let mut poc_ctx = H266PocCtx::default();
        let idr_ph = H266PictureHeader {
            nal_type: H266NalUnitType::IdrNLp,
            nuh_temporal_id_plus1: 1,
            ph_pic_order_cnt_lsb: 250,
            ..H266PictureHeader::default()
        };
        assert_eq!(h266_compute_picture_order_count(&sps, &idr_ph, &mut poc_ctx), 250);

        // Wrap around 256 -> POC should advance to 256 + 4 = 260
        let trail_ph = H266PictureHeader {
            nal_type: H266NalUnitType::Trail,
            nuh_temporal_id_plus1: 1,
            ph_pic_order_cnt_lsb: 4,
            ..H266PictureHeader::default()
        };
        assert_eq!(h266_compute_picture_order_count(&sps, &trail_ph, &mut poc_ctx), 260);
    }

    #[test]
    fn test_annexb_packetizer_xps_recovery_and_drain() {
        let mut pkt = H266Packetizer::open(EsFormat::default()).expect("open packetizer");

        let sps = build_test_sps(1280, 720);
        let pps = build_test_pps(0, 0, 1280, 720);
        let idr = build_test_slice_with_ph(H266NalUnitType::IdrNLp, 0, 0, false);
        let trail = build_test_slice_with_ph(H266NalUnitType::Trail, 0, 1, true);

        let mut stream = Vec::new();
        for nal in [&sps, &pps, &idr, &trail] {
            stream.extend_from_slice(&ANNEXB_STARTCODE4);
            stream.extend_from_slice(nal);
        }

        let mut frame = VlcFrame::new(stream);
        frame.pts = 10_000;
        frame.dts = 10_000;

        let mut out = pkt.packetize_frames(Some(frame));
        out.extend(pkt.packetize_frames(None));

        // First AU: SPS + PPS + IDR (marked I-frame), Second AU: TRAIL
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].flags & BLOCK_FLAG_TYPE_I, BLOCK_FLAG_TYPE_I);
        assert_eq!(out[0].dts, 10_000);
        assert!(out[0].length > 0);
        assert_eq!(pkt.fmt_out.video.width, 1280);
        assert_eq!(pkt.fmt_out.video.height, 720);
        assert_eq!(pkt.sets, XpsSetState::Sent);
    }

    #[test]
    fn test_vvcc_dcr_open_and_packetize() {
        let sps = build_test_sps(640, 360);
        let pps = build_test_pps(1, 0, 640, 360);

        // Minimal vvcC DCR: nal_length_size = 4 ((3 << 1) | 0xF8 = 0xFE), ptl_present = 0
        let mut dcr = vec![0xFE, 2];
        // Array 0: SPS
        dcr.push(0x80 | H266NalUnitType::Sps as u8);
        dcr.extend_from_slice(&1u16.to_be_bytes());
        dcr.extend_from_slice(&(sps.len() as u16).to_be_bytes());
        dcr.extend_from_slice(&sps);
        // Array 1: PPS
        dcr.push(0x80 | H266NalUnitType::Pps as u8);
        dcr.extend_from_slice(&1u16.to_be_bytes());
        dcr.extend_from_slice(&(pps.len() as u16).to_be_bytes());
        dcr.extend_from_slice(&pps);

        let fmt_in = EsFormat {
            extra: dcr,
            ..EsFormat::default()
        };
        let mut pkt = H266Packetizer::open(fmt_in).expect("open vvcC packetizer");
        assert_eq!(pkt.mode, H266StreamMode::Vvc1);
        assert!(!pkt.fmt_out.extra.is_empty());

        let idr = build_test_slice_with_ph(H266NalUnitType::IdrWRadl, 1, 0, false);
        let mut vvc1_au = Vec::new();
        vvc1_au.extend_from_slice(&(idr.len() as u32).to_be_bytes());
        vvc1_au.extend_from_slice(&idr);

        let mut in_frame = VlcFrame::new(vvc1_au);
        in_frame.dts = 5_000;
        in_frame.pts = 5_000;

        let mut out = pkt.packetize_frames(Some(in_frame));
        out.extend(pkt.packetize_frames(None));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].flags & BLOCK_FLAG_TYPE_I, BLOCK_FLAG_TYPE_I);
        assert_eq!(pkt.fmt_out.video.width, 640);
        assert_eq!(pkt.fmt_out.video.height, 360);
    }
}
