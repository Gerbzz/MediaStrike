//! Pure-Rust port of `videolan/vlc` `modules/packetizer/hevc.c` (HEVC/H.265 video packetizer).
//!
//! Upstream source: `modules/packetizer/hevc.c` (~1135 LOC).
//! Copyright (C) 2014 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream `videolan/vlc` provenance.

use std::collections::VecDeque;

use crate::prelude::*;

/// FourCC for HEVC/H.265 elementary streams (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");

/// 4-byte Annex B start code (`0x00, 0x00, 0x00, 0x01`).
pub const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];
/// 3-byte Annex B start code (`0x00, 0x00, 0x01`).
pub const ANNEXB_STARTCODE3: [u8; 3] = [0x00, 0x00, 0x01];

/// Maximum parameter set IDs and table sizes from `hevc_nal.h`.
pub const HEVC_VPS_ID_MAX: usize = 15;
pub const HEVC_SPS_ID_MAX: usize = 15;
pub const HEVC_PPS_ID_MAX: usize = 63;
pub const HEVC_MAX_NUM_VPS: usize = HEVC_VPS_ID_MAX + 1;
pub const HEVC_MAX_NUM_SPS: usize = HEVC_SPS_ID_MAX + 1;
pub const HEVC_MAX_NUM_PPS: usize = HEVC_PPS_ID_MAX + 1;

pub const HEVC_MIN_HVCC_SIZE: usize = 23;
pub const HEVC_MAX_SUBLAYERS: usize = 8;
pub const HEVC_MAX_SHORT_TERM_REF_PIC_SET: usize = 65;
pub const HEVC_MAX_LONG_TERM_REF_PIC_SET: usize = 33;

/// Frame/block flags matching `vlc_frame.h` / `vlc_block.h`.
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

/// HEVC NAL unit types (`enum hevc_nal_unit_type_e`).
pub mod nal_type {
    pub const TRAIL_N: u8 = 0;
    pub const TRAIL_R: u8 = 1;
    pub const TSA_N: u8 = 2;
    pub const TSA_R: u8 = 3;
    pub const STSA_N: u8 = 4;
    pub const STSA_R: u8 = 5;
    pub const RADL_N: u8 = 6;
    pub const RADL_R: u8 = 7;
    pub const RASL_N: u8 = 8;
    pub const RASL_R: u8 = 9;
    pub const RSV_VCL_N10: u8 = 10;
    pub const RSV_VCL_N12: u8 = 12;
    pub const RSV_VCL_N14: u8 = 14;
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
    pub const RSV_NVCL41: u8 = 41;
    pub const RSV_NVCL44: u8 = 44;
    pub const RSV_NVCL45: u8 = 45;
    pub const RSV_NVCL47: u8 = 47;
    pub const UNSPEC48: u8 = 48;
    pub const UNSPEC55: u8 = 55;
    pub const UNSPEC56: u8 = 56;
    pub const UNSPEC63: u8 = 63;
}

/// HEVC slice type (`enum hevc_slice_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HevcSliceType {
    B = 0,
    P = 1,
    I = 2,
}

/// Parameter set readiness state in `decoder_sys_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum HevcSetsState {
    #[default]
    Missing = 0,
    Complete = 1,
    Sent = 2,
}

/// Color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

/// Color transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

/// Color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Stereoscopic multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D = 0,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

/// Mastering display colour volume (`SMPTE ST 2086`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VideoMasteringDisplay {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// Content light level (`CTA-861.3`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VideoContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub multiview_mode: VideoMultiviewMode,
    pub mastering: VideoMasteringDisplay,
    pub lighting: VideoContentLightLevel,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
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
            cat: EsCategory::Video,
            codec: VLC_CODEC_HEVC,
            profile: -1,
            level: -1,
            packetized: false,
            extra: Vec::new(),
            video: VideoFormat::default(),
        }
    }
}

/// Closed-caption stream descriptor (`decoder_cc_desc_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DecoderCcDesc {
    pub i_608_channels: u32,
    pub i_708_channels: u64,
    pub reorder_depth: i32,
}

/// Error-free fractional timestamp accumulator (`date_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DateState {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for DateState {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 1,
            divider_den: 1,
            remainder: 0,
        }
    }
}

impl DateState {
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = num.max(1);
        self.divider_den = den;
        self.remainder = 0;
    }

    pub fn change(&mut self, num: u32, den: u32) {
        let num = num.max(1);
        if self.divider_num != 0 {
            self.remainder =
                ((self.remainder as u64 * num as u64) / self.divider_num as u64) as u32;
        }
        self.divider_num = num;
        self.divider_den = den;
    }

    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    pub fn get(&self) -> VlcTick {
        self.date
    }

    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i128)
            .saturating_mul(CLOCK_FREQ as i128)
            .saturating_mul(self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = (dividend / div) as i64;
        let rem = (dividend % div) as u32;

        self.date = self.date.saturating_add(quot);
        self.remainder = self.remainder.saturating_add(rem);
        if self.remainder >= self.divider_num {
            self.date = self.date.saturating_add(1);
            self.remainder -= self.divider_num;
        }
        self.date
    }
}

/// Bitstream reader with optional Annex B emulation prevention (`0x00 0x00 0x03`) removal.
#[derive(Debug, Clone)]
pub struct Bitstream<'a> {
    data: &'a [u8],
    pos_byte: usize,
    zero_run: u8,
    escaped: bool,
    cur_byte: u8,
    bits_left: u8,
    bit_pos: usize,
    error: bool,
}

impl<'a> Bitstream<'a> {
    pub fn new(data: &'a [u8], escaped: bool) -> Self {
        Self {
            data,
            pos_byte: 0,
            zero_run: 0,
            escaped,
            cur_byte: 0,
            bits_left: 0,
            bit_pos: 0,
            error: false,
        }
    }

    pub fn bit_pos(&self) -> usize {
        self.bit_pos
    }

    pub fn aligned(&self) -> bool {
        self.bits_left == 0 || self.bits_left == 8
    }

    pub fn error(&self) -> bool {
        self.error
    }

    pub fn eof(&self) -> bool {
        self.bits_left == 0 && self.pos_byte >= self.data.len()
    }

    fn next_rbsp_byte(&mut self) -> Option<u8> {
        while self.pos_byte < self.data.len() {
            let b = self.data[self.pos_byte];
            self.pos_byte += 1;
            if self.escaped
                && self.zero_run >= 2
                && b == 0x03
                && self.pos_byte < self.data.len()
            {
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

    pub fn read_bits(&mut self, mut count: u8) -> u32 {
        let mut val: u32 = 0;
        while count > 0 {
            if self.bits_left == 0 {
                match self.next_rbsp_byte() {
                    Some(b) => {
                        self.cur_byte = b;
                        self.bits_left = 8;
                    }
                    None => {
                        self.error = true;
                        return 0;
                    }
                }
            }
            let take = count.min(self.bits_left);
            let shift = self.bits_left - take;
            let mask = if take == 8 { 0xff } else { (1u8 << take) - 1 };
            let chunk = ((self.cur_byte >> shift) & mask) as u32;
            val = (val << take) | chunk;
            self.bits_left -= take;
            self.bit_pos += take as usize;
            count -= take;
        }
        val
    }

    pub fn read1(&mut self) -> bool {
        self.read_bits(1) != 0
    }

    pub fn skip(&mut self, mut count: usize) {
        while count > 0 {
            let step = count.min(32) as u8;
            let _ = self.read_bits(step);
            if self.error {
                return;
            }
            count -= step as usize;
        }
    }

    pub fn read_ue(&mut self) -> u32 {
        let mut leading_zeros: u8 = 0;
        while !self.read1() {
            if self.error {
                return 0;
            }
            leading_zeros += 1;
            if leading_zeros >= 31 {
                self.error = true;
                return 0;
            }
        }
        if leading_zeros == 0 {
            0
        } else {
            let suffix = self.read_bits(leading_zeros);
            ((1u32 << leading_zeros) - 1).saturating_add(suffix)
        }
    }

    pub fn read_se(&mut self) -> i32 {
        let code_num = self.read_ue();
        if self.error {
            return 0;
        }
        if (code_num & 1) != 0 {
            ((code_num + 1) >> 1) as i32
        } else {
            -((code_num >> 1) as i32)
        }
    }
}

/// Extract the 6-bit HEVC NAL unit type from the first NAL header byte.
pub const fn hevc_get_nal_type(nal_header: &[u8]) -> u8 {
    if nal_header.is_empty() {
        0
    } else {
        (nal_header[0] & 0x7e) >> 1
    }
}

/// Extract the 6-bit HEVC `nuh_layer_id` from the 2-byte NAL unit header.
pub const fn hevc_get_nal_layer(nal_header: &[u8]) -> u8 {
    if nal_header.len() < 2 {
        0
    } else {
        ((nal_header[0] & 0x01) << 6) | (nal_header[1] >> 3)
    }
}

/// Check whether `buf` looks like an ISO/IEC 14496-15 `HEVCDecoderConfigurationRecord` (`hvcC`).
pub const fn hevc_is_hvcc(buf: &[u8]) -> bool {
    buf.len() >= HEVC_MIN_HVCC_SIZE && buf[0] != 0x00
}

/// Extract `lengthSizeMinusOne + 1` from an `hvcC` record.
pub const fn hevc_get_nal_length_size(hvcc: &[u8]) -> u8 {
    if hvcc.len() <= 21 {
        0
    } else {
        (hvcc[21] & 0x03) + 1
    }
}

/// Strip an Annex B start code (`[0] 0 0 1`) from `data`, returning the remaining slice on success.
pub fn hxxx_strip_annexb_startcode(data: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    let mut idx = 0;
    while idx < data.len() && data[idx] <= 1 {
        let b = data[idx];
        bitflow = (bitflow << 1) | u32::from(b == 0);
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

/// Locate the first 3-byte Annex B start code `0x00 0x00 0x01` in `data`.
pub fn startcode_find_annexb(data: &[u8]) -> Option<usize> {
    if data.len() < 3 {
        return None;
    }
    data.windows(3).position(|w| w == ANNEXB_STARTCODE3)
}

/// Convert an `HEVCDecoderConfigurationRecord` (`hvcC`) to Annex B NAL byte stream + NAL length size.
pub fn hevc_hvcc_to_annexb_nal(buf: &[u8]) -> Option<(Vec<u8>, u8)> {
    if buf.len() < HEVC_MIN_HVCC_SIZE {
        return None;
    }
    let nal_length_size = hevc_get_nal_length_size(buf);
    if nal_length_size == 3 {
        return None;
    }

    let num_arrays = buf[22];
    let mut cursor = 23usize;
    let mut total_size = 0usize;

    for _ in 0..num_arrays {
        if buf.len().saturating_sub(cursor) < 3 {
            return None;
        }
        let num_nalu = u16::from_be_bytes([buf[cursor + 1], buf[cursor + 2]]) as usize;
        cursor += 3;
        for _ in 0..num_nalu {
            if buf.len().saturating_sub(cursor) < 2 {
                return None;
            }
            let nalu_len = u16::from_be_bytes([buf[cursor], buf[cursor + 1]]) as usize;
            cursor += 2;
            if buf.len().saturating_sub(cursor) < nalu_len {
                return None;
            }
            total_size = total_size.checked_add(4 + nalu_len)?;
            cursor += nalu_len;
        }
    }

    let mut out = Vec::with_capacity(total_size);
    cursor = 23;
    for _ in 0..num_arrays {
        let num_nalu = u16::from_be_bytes([buf[cursor + 1], buf[cursor + 2]]) as usize;
        cursor += 3;
        for _ in 0..num_nalu {
            let nalu_len = u16::from_be_bytes([buf[cursor], buf[cursor + 1]]) as usize;
            cursor += 2;
            out.extend_from_slice(&ANNEXB_STARTCODE4);
            out.extend_from_slice(&buf[cursor..cursor + nalu_len]);
            cursor += nalu_len;
        }
    }

    Some((out, nal_length_size))
}

/// Shortcut for retrieving VPS/SPS/PPS ID from an unescaped NAL buffer starting at the 2-byte NAL header.
pub fn hevc_get_xps_id(nal_buf: &[u8]) -> Option<u8> {
    if nal_buf.len() < 3 {
        return None;
    }
    let nal_type = hevc_get_nal_type(nal_buf);
    let mut bs = Bitstream::new(&nal_buf[2..], false);
    if nal_type == nal_type::PPS {
        let id = bs.read_ue();
        if bs.error() || id as usize > HEVC_PPS_ID_MAX {
            None
        } else {
            Some(id as u8)
        }
    } else {
        let id = bs.read_bits(4);
        if bs.error() {
            return None;
        }
        let max_id = if nal_type == nal_type::SPS {
            HEVC_SPS_ID_MAX
        } else {
            HEVC_VPS_ID_MAX
        };
        if (id as usize) > max_id {
            None
        } else {
            Some(id as u8)
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct HevcInnerProfileTierLevel {
    pub profile_space: u8,
    pub tier_flag: bool,
    pub profile_idc: u8,
    pub profile_compatibility_flag: u32,
    pub progressive_source_flag: bool,
    pub interlaced_source_flag: bool,
    pub non_packed_constraint_flag: bool,
    pub frame_only_constraint_flag: bool,
    pub max_12bit_constraint_flag: bool,
    pub max_10bit_constraint_flag: bool,
    pub max_8bit_constraint_flag: bool,
    pub max_422chroma_constraint_flag: bool,
    pub max_420chroma_constraint_flag: bool,
    pub max_monochrome_constraint_flag: bool,
    pub intra_constraint_flag: bool,
    pub one_picture_only_constraint_flag: bool,
    pub lower_bit_rate_constraint_flag: bool,
    pub max_14bit_constraint_flag: bool,
    pub inbld_flag: bool,
}

#[derive(Debug, Clone, Default)]
pub struct HevcProfileTierLevel {
    pub general: HevcInnerProfileTierLevel,
    pub general_level_idc: u8,
    pub sublayer_profile_present_flag: u8,
    pub sublayer_level_present_flag: u8,
    pub sub_layer: [HevcInnerProfileTierLevel; HEVC_MAX_SUBLAYERS],
    pub sub_layer_level_idc: [u8; HEVC_MAX_SUBLAYERS],
}

#[derive(Debug, Clone, Default)]
pub struct HevcVuiParameters {
    pub aspect_ratio_info_present_flag: bool,
    pub aspect_ratio_idc: u8,
    pub sar_width: u16,
    pub sar_height: u16,
    pub overscan_info_present_flag: bool,
    pub overscan_appropriate_flag: bool,
    pub video_signal_type_present_flag: bool,
    pub video_format: u8,
    pub full_range_flag: bool,
    pub colour_description_present_flag: bool,
    pub colour_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coeffs: u8,
    pub chroma_loc_info_present_flag: bool,
    pub sample_loc_type_top_field: u32,
    pub sample_loc_type_bottom_field: u32,
    pub neutral_chroma_indication_flag: bool,
    pub field_seq_flag: bool,
    pub frame_field_info_present_flag: bool,
    pub default_display_window_flag: bool,
    pub def_disp_left_offset: u32,
    pub def_disp_right_offset: u32,
    pub def_disp_top_offset: u32,
    pub def_disp_bottom_offset: u32,
    pub vui_timing_info_present_flag: bool,
    pub vui_num_units_in_tick: u32,
    pub vui_time_scale: u32,
}

#[derive(Debug, Clone, Default)]
pub struct HevcVideoParameterSet {
    pub vps_video_parameter_set_id: u8,
    pub vps_base_layer_internal_flag: bool,
    pub vps_base_layer_available_flag: bool,
    pub vps_max_layers_minus1: u8,
    pub vps_max_sub_layers_minus1: u8,
    pub vps_temporal_id_nesting_flag: bool,
    pub profile_tier_level: HevcProfileTierLevel,
    pub vps_sub_layer_ordering_info_present_flag: bool,
    pub vps_max_layer_id: u8,
    pub vps_num_layer_set_minus1: u32,
    pub vps_timing_info_present_flag: bool,
    pub vps_num_units_in_tick: u32,
    pub vps_time_scale: u32,
}

#[derive(Debug, Clone, Default)]
pub struct HevcSequenceParameterSet {
    pub sps_video_parameter_set_id: u8,
    pub sps_max_sub_layers_minus1: u8,
    pub sps_temporal_id_nesting_flag: bool,
    pub profile_tier_level: HevcProfileTierLevel,
    pub sps_seq_parameter_set_id: u32,
    pub chroma_format_idc: u32,
    pub separate_colour_plane_flag: bool,
    pub pic_width_in_luma_samples: u32,
    pub pic_height_in_luma_samples: u32,
    pub conformance_window_flag: bool,
    pub conf_win_left_offset: u32,
    pub conf_win_right_offset: u32,
    pub conf_win_top_offset: u32,
    pub conf_win_bottom_offset: u32,
    pub bit_depth_luma_minus8: u32,
    pub bit_depth_chroma_minus8: u32,
    pub log2_max_pic_order_cnt_lsb_minus4: u32,
    pub sps_sub_layer_ordering_info_present_flag: bool,
    pub log2_min_luma_coding_block_size_minus3: u32,
    pub log2_diff_max_min_luma_coding_block_size: u32,
    pub log2_min_luma_transform_block_size_minus2: u32,
    pub log2_diff_max_min_luma_transform_block_size: u32,
    pub vui_parameters_present_flag: bool,
    pub vui: HevcVuiParameters,
}

#[derive(Debug, Clone, Default)]
pub struct HevcPictureParameterSet {
    pub pps_pic_parameter_set_id: u32,
    pub pps_seq_parameter_set_id: u32,
    pub dependent_slice_segments_enabled_flag: bool,
    pub output_flag_present_flag: bool,
    pub num_extra_slice_header_bits: u8,
    pub sign_data_hiding_enabled_flag: bool,
    pub cabac_init_present_flag: bool,
}

#[derive(Debug, Clone, Default)]
pub struct HevcSliceSegmentHeader {
    pub nal_type: u8,
    pub nuh_layer_id: u8,
    pub temporal_id_plus1: u8,
    pub first_slice_segment_in_pic_flag: bool,
    pub no_output_of_prior_pics_flag: bool,
    pub slice_pic_parameter_set_id: u32,
    pub dependent_slice_segment_flag: bool,
    pub slice_type: u32,
    pub pic_output_flag: bool,
    pub pic_order_cnt_lsb: u32,
}

#[derive(Debug, Copy, Clone, Default)]
pub struct HevcSeiPicTiming {
    pub pic_struct: u8,
    pub source_scan_type: u8,
}

#[derive(Debug, Copy, Clone, Default)]
pub struct HevcSeiRecoveryPoint {
    pub i_frames: i32,
}

fn parse_inner_profile_tier_level(bs: &mut Bitstream<'_>) -> Option<HevcInnerProfileTierLevel> {
    let mut p = HevcInnerProfileTierLevel {
        profile_space: bs.read_bits(2) as u8,
        tier_flag: bs.read1(),
        profile_idc: bs.read_bits(5) as u8,
        profile_compatibility_flag: bs.read_bits(32),
        progressive_source_flag: bs.read1(),
        interlaced_source_flag: bs.read1(),
        non_packed_constraint_flag: bs.read1(),
        frame_only_constraint_flag: bs.read1(),
        ..Default::default()
    };

    if (4..=10).contains(&p.profile_idc) || (p.profile_compatibility_flag & 0x0f70_0000) != 0 {
        p.max_12bit_constraint_flag = bs.read1();
        p.max_10bit_constraint_flag = bs.read1();
        p.max_8bit_constraint_flag = bs.read1();
        p.max_422chroma_constraint_flag = bs.read1();
        p.max_420chroma_constraint_flag = bs.read1();
        p.max_monochrome_constraint_flag = bs.read1();
        p.intra_constraint_flag = bs.read1();
        p.one_picture_only_constraint_flag = bs.read1();
        p.lower_bit_rate_constraint_flag = bs.read1();
        if p.profile_idc == 5
            || p.profile_idc == 9
            || p.profile_idc == 10
            || (p.profile_compatibility_flag & 0x0860_0000) != 0
        {
            p.max_14bit_constraint_flag = bs.read1();
            bs.skip(33);
        } else {
            bs.skip(34);
        }
    } else if p.profile_idc == 2 || (p.profile_compatibility_flag & 0x2000_0000) != 0 {
        bs.skip(7);
        p.one_picture_only_constraint_flag = bs.read1();
        bs.skip(35);
    } else {
        bs.skip(43);
    }

    if (1..=5).contains(&p.profile_idc)
        || p.profile_idc == 9
        || (p.profile_compatibility_flag & 0x7c40_0000) != 0
    {
        p.inbld_flag = bs.read1();
    } else {
        bs.skip(1);
    }

    if bs.error() {
        None
    } else {
        Some(p)
    }
}

fn parse_profile_tier_level(
    bs: &mut Bitstream<'_>,
    profile_present: bool,
    max_num_sub_layers_minus1: u8,
) -> Option<HevcProfileTierLevel> {
    let mut ptl = HevcProfileTierLevel::default();
    if profile_present {
        ptl.general = parse_inner_profile_tier_level(bs)?;
    }
    if bs.error() {
        return None;
    }
    ptl.general_level_idc = bs.read_bits(8) as u8;

    if max_num_sub_layers_minus1 > 0 {
        if bs.eof() {
            return None;
        }
        for i in 0..8u8 {
            if i < max_num_sub_layers_minus1 {
                if bs.read1() {
                    ptl.sublayer_profile_present_flag |= 0x80 >> i;
                }
                if bs.read1() {
                    ptl.sublayer_level_present_flag |= 0x80 >> i;
                }
            } else {
                bs.skip(2);
            }
        }
        for i in 0..max_num_sub_layers_minus1.min(HEVC_MAX_SUBLAYERS as u8) {
            let idx = i as usize;
            if (ptl.sublayer_profile_present_flag & (0x80 >> i)) != 0 {
                ptl.sub_layer[idx] = parse_inner_profile_tier_level(bs)?;
            }
            if (ptl.sublayer_profile_present_flag & (0x80 >> i)) != 0 {
                if bs.eof() {
                    return None;
                }
                ptl.sub_layer_level_idc[idx] = bs.read_bits(8) as u8;
            }
        }
    }

    if bs.error() {
        None
    } else {
        Some(ptl)
    }
}

fn parse_scaling_list_rbsp(bs: &mut Bitstream<'_>) -> bool {
    for i in 0..4u32 {
        let step = if i == 3 { 3 } else { 1 };
        let mut j = 0;
        while j < 6 {
            if !bs.read1() {
                let _ = bs.read_ue();
            } else {
                let coef_num = 64u32.min(1u32 << (4 + (i << 1)));
                if i > 1 {
                    let _ = bs.read_se();
                }
                for _ in 0..coef_num {
                    let _ = bs.read_se();
                }
            }
            j += step;
        }
    }
    !bs.error()
}

fn parse_st_ref_pic_set(
    bs: &mut Bitstream<'_>,
    st_rps_idx: usize,
    num_short_term_ref_pic_sets: usize,
    sets: &mut [u32; HEVC_MAX_SHORT_TERM_REF_PIC_SET],
) -> bool {
    if st_rps_idx > 0 && bs.read1() {
        let mut delta_idx_minus_1 = 0usize;
        if st_rps_idx == num_short_term_ref_pic_sets {
            delta_idx_minus_1 = bs.read_ue() as usize;
            if delta_idx_minus_1 >= st_rps_idx {
                return false;
            }
        }
        if delta_idx_minus_1 >= st_rps_idx {
            return false;
        }
        let _delta_rps_sign = bs.read1();
        let _abs_delta_rps_minus1 = bs.read_ue();
        let ref_rps_idx = st_rps_idx - delta_idx_minus_1 - 1;
        let num_delta_pocs = sets[ref_rps_idx];
        sets[st_rps_idx] = 0;
        for _ in 0..=num_delta_pocs {
            if !bs.read1() {
                if bs.read1() {
                    sets[st_rps_idx] += 1;
                }
            } else {
                sets[st_rps_idx] += 1;
            }
        }
    } else {
        let num_negative_pics = bs.read_ue();
        let num_positive_pics = bs.read_ue();
        if bs.error()
            || num_negative_pics >= 16
            || num_positive_pics >= 16
            || num_negative_pics + num_positive_pics >= 16
        {
            return false;
        }
        for _ in 0..num_negative_pics {
            let _ = bs.read_ue();
            let _ = bs.read1();
        }
        for _ in 0..num_positive_pics {
            let _ = bs.read_ue();
            let _ = bs.read1();
        }
        sets[st_rps_idx] = num_positive_pics + num_negative_pics;
    }
    !bs.error()
}

fn parse_vui_parameters(
    bs: &mut Bitstream<'_>,
    broken: bool,
) -> Result<HevcVuiParameters, bool> {
    let mut vui = HevcVuiParameters::default();
    vui.aspect_ratio_info_present_flag = bs.read1();
    if vui.aspect_ratio_info_present_flag {
        vui.aspect_ratio_idc = bs.read_bits(8) as u8;
        if vui.aspect_ratio_idc == 0xff {
            vui.sar_width = bs.read_bits(16) as u16;
            vui.sar_height = bs.read_bits(16) as u16;
        }
    }
    vui.overscan_info_present_flag = bs.read1();
    if vui.overscan_info_present_flag {
        vui.overscan_appropriate_flag = bs.read1();
    }
    vui.video_signal_type_present_flag = bs.read1();
    if vui.video_signal_type_present_flag {
        vui.video_format = bs.read_bits(3) as u8;
        vui.full_range_flag = bs.read1();
        vui.colour_description_present_flag = bs.read1();
        if vui.colour_description_present_flag {
            vui.colour_primaries = bs.read_bits(8) as u8;
            vui.transfer_characteristics = bs.read_bits(8) as u8;
            vui.matrix_coeffs = bs.read_bits(8) as u8;
        } else {
            vui.colour_primaries = 2;
            vui.transfer_characteristics = 2;
            vui.matrix_coeffs = 2;
        }
    }
    vui.chroma_loc_info_present_flag = bs.read1();
    if vui.chroma_loc_info_present_flag {
        vui.sample_loc_type_top_field = bs.read_ue();
        vui.sample_loc_type_bottom_field = bs.read_ue();
        if vui.sample_loc_type_top_field > 5 || vui.sample_loc_type_bottom_field > 5 {
            return Err(false);
        }
    }
    vui.neutral_chroma_indication_flag = bs.read1();
    vui.field_seq_flag = bs.read1();
    vui.frame_field_info_present_flag = bs.read1();

    vui.default_display_window_flag = !broken && bs.read1();
    if vui.default_display_window_flag {
        vui.def_disp_left_offset = bs.read_ue();
        vui.def_disp_right_offset = bs.read_ue();
        vui.def_disp_top_offset = bs.read_ue();
        vui.def_disp_bottom_offset = bs.read_ue();
    }

    vui.vui_timing_info_present_flag = bs.read1();
    if vui.vui_timing_info_present_flag {
        vui.vui_num_units_in_tick = bs.read_bits(32);
        vui.vui_time_scale = bs.read_bits(32);
    }

    if bs.error() {
        Err(vui.default_display_window_flag)
    } else {
        Ok(vui)
    }
}

pub fn hevc_decode_vps(buf: &[u8], escaped: bool) -> Option<HevcVideoParameterSet> {
    let mut bs = Bitstream::new(buf, escaped);
    bs.skip(7);
    let nuh_layer_id = bs.read_bits(6);
    bs.skip(3);
    if bs.error() || nuh_layer_id > 62 || bs.eof() {
        return None;
    }

    let mut vps = HevcVideoParameterSet {
        vps_video_parameter_set_id: bs.read_bits(4) as u8,
        vps_base_layer_internal_flag: bs.read1(),
        vps_base_layer_available_flag: bs.read1(),
        vps_max_layers_minus1: bs.read_bits(6) as u8,
        vps_max_sub_layers_minus1: bs.read_bits(3) as u8,
        vps_temporal_id_nesting_flag: bs.read1(),
        ..Default::default()
    };
    bs.skip(16);
    vps.profile_tier_level =
        parse_profile_tier_level(&mut bs, true, vps.vps_max_sub_layers_minus1)?;
    vps.vps_sub_layer_ordering_info_present_flag = bs.read1();
    let start = if vps.vps_sub_layer_ordering_info_present_flag {
        0
    } else {
        vps.vps_max_sub_layers_minus1
    };
    for _ in start..=vps.vps_max_sub_layers_minus1 {
        let _ = bs.read_ue();
        let _ = bs.read_ue();
        let _ = bs.read_ue();
    }
    if bs.error() {
        return None;
    }
    vps.vps_max_layer_id = bs.read_bits(6) as u8;
    vps.vps_num_layer_set_minus1 = bs.read_ue();
    if vps.vps_num_layer_set_minus1 > 1023 {
        return None;
    }
    bs.skip((vps.vps_num_layer_set_minus1 as usize) * (vps.vps_max_layer_id as usize + 1));
    vps.vps_timing_info_present_flag = bs.read1();
    if vps.vps_timing_info_present_flag {
        vps.vps_num_units_in_tick = bs.read_bits(32);
        vps.vps_time_scale = bs.read_bits(32);
    }
    if bs.error() {
        None
    } else {
        Some(vps)
    }
}

pub fn hevc_decode_sps(buf: &[u8], escaped: bool) -> Option<HevcSequenceParameterSet> {
    let mut bs = Bitstream::new(buf, escaped);
    bs.skip(7);
    let nuh_layer_id = bs.read_bits(6);
    bs.skip(3);
    if bs.error() || nuh_layer_id > 62 {
        return None;
    }

    let mut sps = HevcSequenceParameterSet {
        sps_video_parameter_set_id: bs.read_bits(4) as u8,
        sps_max_sub_layers_minus1: bs.read_bits(3) as u8,
        sps_temporal_id_nesting_flag: bs.read1(),
        ..Default::default()
    };
    sps.profile_tier_level =
        parse_profile_tier_level(&mut bs, true, sps.sps_max_sub_layers_minus1)?;
    if bs.error() {
        return None;
    }
    sps.sps_seq_parameter_set_id = bs.read_ue();
    if (sps.sps_seq_parameter_set_id as usize) > HEVC_SPS_ID_MAX {
        return None;
    }
    sps.chroma_format_idc = bs.read_ue();
    if sps.chroma_format_idc == 3 {
        sps.separate_colour_plane_flag = bs.read1();
    } else if sps.chroma_format_idc > 3 {
        return None;
    }
    sps.pic_width_in_luma_samples = bs.read_ue();
    sps.pic_height_in_luma_samples = bs.read_ue();
    if sps.pic_width_in_luma_samples == 0 || sps.pic_height_in_luma_samples == 0 {
        return None;
    }
    sps.conformance_window_flag = bs.read1();
    if sps.conformance_window_flag {
        sps.conf_win_left_offset = bs.read_ue();
        sps.conf_win_right_offset = bs.read_ue();
        sps.conf_win_top_offset = bs.read_ue();
        sps.conf_win_bottom_offset = bs.read_ue();
    }
    sps.bit_depth_luma_minus8 = bs.read_ue();
    sps.bit_depth_chroma_minus8 = bs.read_ue();
    sps.log2_max_pic_order_cnt_lsb_minus4 = bs.read_ue();
    sps.sps_sub_layer_ordering_info_present_flag = bs.read1();
    let start = if sps.sps_sub_layer_ordering_info_present_flag {
        0
    } else {
        sps.sps_max_sub_layers_minus1
    };
    for _ in start..=sps.sps_max_sub_layers_minus1 {
        let _ = bs.read_ue();
        let _ = bs.read_ue();
        let _ = bs.read_ue();
    }
    if bs.eof() {
        return None;
    }
    sps.log2_min_luma_coding_block_size_minus3 = bs.read_ue();
    sps.log2_diff_max_min_luma_coding_block_size = bs.read_ue();
    sps.log2_min_luma_transform_block_size_minus2 = bs.read_ue();
    sps.log2_diff_max_min_luma_transform_block_size = bs.read_ue();
    let _max_transform_hierarchy_depth_inter = bs.read_ue();
    let _max_transform_hierarchy_depth_intra = bs.read_ue();
    let scaling_list_enabled = bs.read1();
    if scaling_list_enabled && bs.read1() && !parse_scaling_list_rbsp(&mut bs) {
        return None;
    }
    if bs.error() {
        return None;
    }
    let _amp_enabled_flag = bs.read1();
    let _sample_adaptive_offset_enabled_flag = bs.read1();
    let pcm_enabled_flag = bs.read1();
    if pcm_enabled_flag {
        let _ = bs.read_bits(4);
        let _ = bs.read_bits(4);
        let _ = bs.read_ue();
        let _ = bs.read_ue();
        let _ = bs.read1();
    }
    let num_st_rps = bs.read_ue() as usize;
    if num_st_rps > HEVC_MAX_SHORT_TERM_REF_PIC_SET {
        return None;
    }
    let mut sets = [0u32; HEVC_MAX_SHORT_TERM_REF_PIC_SET];
    for i in 0..num_st_rps {
        if !parse_st_ref_pic_set(&mut bs, i, num_st_rps, &mut sets) {
            return None;
        }
    }
    let long_term_ref_pics_present_flag = bs.read1();
    if long_term_ref_pics_present_flag {
        let num_lt = bs.read_ue() as usize;
        if num_lt > HEVC_MAX_LONG_TERM_REF_PIC_SET {
            return None;
        }
        let poc_bits = (sps.log2_max_pic_order_cnt_lsb_minus4 as usize).saturating_add(4);
        for _ in 0..num_lt {
            bs.skip(poc_bits + 1);
        }
    }
    let _sps_temporal_mvp_enabled_flag = bs.read1();
    let _strong_intra_smoothing_enabled_flag = bs.read1();
    if bs.error() {
        return None;
    }

    sps.vui_parameters_present_flag = bs.read1();
    if sps.vui_parameters_present_flag {
        let rollback = bs.clone();
        match parse_vui_parameters(&mut bs, false) {
            Ok(vui) => sps.vui = vui,
            Err(had_default_disp) if had_default_disp && !rollback.error() => {
                bs = rollback;
                sps.vui = parse_vui_parameters(&mut bs, true).ok()?;
            }
            Err(_) => return None,
        }
    }
    if bs.error() {
        None
    } else {
        Some(sps)
    }
}

pub fn hevc_decode_pps(buf: &[u8], escaped: bool) -> Option<HevcPictureParameterSet> {
    let mut bs = Bitstream::new(buf, escaped);
    bs.skip(7);
    let nuh_layer_id = bs.read_bits(6);
    bs.skip(3);
    if bs.error() || nuh_layer_id > 62 || bs.eof() {
        return None;
    }

    let pps_id = bs.read_ue();
    if (pps_id as usize) > HEVC_PPS_ID_MAX {
        return None;
    }
    let sps_id = bs.read_ue();
    if (sps_id as usize) > HEVC_SPS_ID_MAX {
        return None;
    }
    let dependent_slice_segments_enabled_flag = bs.read1();
    let output_flag_present_flag = bs.read1();
    let num_extra_slice_header_bits = bs.read_bits(3) as u8;
    let sign_data_hiding_enabled_flag = bs.read1();
    let cabac_init_present_flag = bs.read1();
    let l0 = bs.read_ue();
    let l1 = bs.read_ue();
    if l0 > 14 || l1 > 14 || bs.error() {
        return None;
    }

    Some(HevcPictureParameterSet {
        pps_pic_parameter_set_id: pps_id,
        pps_seq_parameter_set_id: sps_id,
        dependent_slice_segments_enabled_flag,
        output_flag_present_flag,
        num_extra_slice_header_bits,
        sign_data_hiding_enabled_flag,
        cabac_init_present_flag,
    })
}

fn hevc_get_picture_ctbs_y_size(sps: &HevcSequenceParameterSet) -> Option<(u32, u32)> {
    let min_cb_log2 = sps.log2_min_luma_coding_block_size_minus3.checked_add(3)?;
    let ctb_log2 = min_cb_log2.checked_add(sps.log2_diff_max_min_luma_coding_block_size)?;
    if ctb_log2 > 31 {
        return None;
    }
    let ctb_size = 1u32 << ctb_log2;
    let w = (sps.pic_width_in_luma_samples - 1) / ctb_size + 1;
    let h = (sps.pic_height_in_luma_samples - 1) / ctb_size + 1;
    Some((w, h))
}

fn bit_width_u32(val: u32) -> u8 {
    (32 - val.leading_zeros()) as u8
}

fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::Fcc1953,
        5 | 22 => VideoColorPrimaries::Bt601_625,
        6 | 7 => VideoColorPrimaries::Bt601_525,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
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

pub fn hevc_get_frame_rate(
    sps: &HevcSequenceParameterSet,
    vps: Option<&HevcVideoParameterSet>,
) -> Option<(u32, u32)> {
    if sps.vui_parameters_present_flag && sps.vui.vui_timing_info_present_flag {
        let num = sps.vui.vui_time_scale;
        let den = sps.vui.vui_num_units_in_tick;
        if num != 0 && den != 0 {
            return Some((num, den));
        }
    } else if let Some(vps) = vps {
        if vps.vps_timing_info_present_flag {
            let num = vps.vps_time_scale;
            let den = vps.vps_num_units_in_tick;
            if num != 0 && den != 0 {
                return Some((num, den));
            }
        }
    }
    None
}

pub fn hevc_get_colorimetry(
    sps: &HevcSequenceParameterSet,
) -> Option<(
    VideoColorPrimaries,
    VideoTransferFunc,
    VideoColorSpace,
    VideoColorRange,
)> {
    if !sps.vui_parameters_present_flag {
        return None;
    }
    Some((
        iso_23001_8_cp_to_vlc_primaries(sps.vui.colour_primaries),
        iso_23001_8_tc_to_vlc_xfer(sps.vui.transfer_characteristics),
        iso_23001_8_mc_to_vlc_coeffs(sps.vui.matrix_coeffs),
        if sps.vui.full_range_flag {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        },
    ))
}

pub fn hevc_get_picture_size(
    sps: &HevcSequenceParameterSet,
) -> Option<(u32, u32, u32, u32, u32, u32)> {
    if sps.chroma_format_idc > 3 {
        return None;
    }
    const SUB_WH: [[u32; 2]; 4] = [[1, 1], [2, 2], [2, 1], [1, 1]];
    let sub_w = SUB_WH[sps.chroma_format_idc as usize][0];
    let sub_h = SUB_WH[sps.chroma_format_idc as usize][1];

    let w = sps.pic_width_in_luma_samples;
    let h = sps.pic_height_in_luma_samples;
    let ox = sps.conf_win_left_offset.saturating_mul(sub_w);
    let oy = sps.conf_win_top_offset.saturating_mul(sub_h);
    let crop_w = sps
        .conf_win_left_offset
        .saturating_add(sps.conf_win_right_offset)
        .saturating_mul(sub_w);
    let crop_h = sps
        .conf_win_bottom_offset
        .saturating_add(sps.conf_win_top_offset)
        .saturating_mul(sub_h);

    let vw = w.checked_sub(crop_w)?;
    let vh = h.checked_sub(crop_h)?;
    Some((ox, oy, w, h, vw, vh))
}

pub fn hevc_get_aspect_ratio(sps: &HevcSequenceParameterSet) -> Option<(u32, u32)> {
    if !sps.vui_parameters_present_flag {
        return None;
    }
    if sps.vui.aspect_ratio_idc != 255 {
        const AR_TABLE: [[u32; 2]; 16] = [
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
        let idc = sps.vui.aspect_ratio_idc;
        if idc == 0 || idc >= 17 {
            return None;
        }
        let pair = AR_TABLE[(idc - 1) as usize];
        Some((pair[0], pair[1]))
    } else {
        Some((sps.vui.sar_width as u32, sps.vui.sar_height as u32))
    }
}

pub fn hevc_get_sps_profile_tier_level(sps: &HevcSequenceParameterSet) -> Option<(u8, u8)> {
    if sps.profile_tier_level.general.profile_idc != 0 {
        Some((
            sps.profile_tier_level.general.profile_idc,
            sps.profile_tier_level.general_level_idc,
        ))
    } else {
        None
    }
}

pub fn hevc_get_num_clock_ts(
    sps: &HevcSequenceParameterSet,
    timing: Option<&HevcSeiPicTiming>,
) -> u8 {
    if sps.vui.frame_field_info_present_flag {
        if let Some(t) = timing {
            if t.pic_struct < 13 {
                const NUM_CLOCK: [u8; 13] = [2, 1, 1, 2, 2, 3, 3, 4, 6, 1, 1, 1, 1];
                return NUM_CLOCK[t.pic_struct as usize];
            }
        }
    }
    if sps.vui_parameters_present_flag {
        if sps.vui.field_seq_flag {
            return 1;
        }
    } else if sps.profile_tier_level.general.interlaced_source_flag
        && !sps.profile_tier_level.general.progressive_source_flag
    {
        return 1;
    }
    2
}

/// SEI message payload types (`enum hxxx_sei_type_e`).
pub mod sei_type {
    pub const PIC_TIMING: u32 = 1;
    pub const USER_DATA_REGISTERED_ITU_T_T35: u32 = 4;
    pub const RECOVERY_POINT: u32 = 6;
    pub const FRAME_PACKING_ARRANGEMENT: u32 = 45;
    pub const MASTERING_DISPLAY_COLOUR_VOLUME: u32 = 137;
    pub const CONTENT_LIGHT_LEVEL: u32 = 144;
}

/// Frame packing arrangement types from H.265 SEI.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FramePackingType {
    Cancel,
    InterleavedCheckerboard,
    InterleavedColumn,
    InterleavedRow,
    SideBySide,
    TopBottom,
    Temporal,
    None2D,
    Tiled,
    Other(u8),
}

/// Closed-caption storage (`cc_storage_t`).
#[derive(Debug, Clone, Default)]
pub struct CcStorage {
    pub flags: u32,
    pub dts: VlcTick,
    pub pts: VlcTick,
    pub current: Vec<u8>,
    pub next: Vec<u8>,
    pub current_desc: DecoderCcDesc,
    pub next_desc: DecoderCcDesc,
}

impl CcStorage {
    pub fn new() -> Self {
        Self {
            flags: 0,
            dts: VLC_TICK_INVALID,
            pts: VLC_TICK_INVALID,
            current: Vec::new(),
            next: Vec::new(),
            current_desc: DecoderCcDesc {
                i_608_channels: 0,
                i_708_channels: 0,
                reorder_depth: 4,
            },
            next_desc: DecoderCcDesc {
                i_608_channels: 0,
                i_708_channels: 0,
                reorder_depth: 4,
            },
        }
    }

    pub fn reset(&mut self) {
        self.next.clear();
        self.next_desc = DecoderCcDesc {
            i_608_channels: 0,
            i_708_channels: 0,
            reorder_depth: 4,
        };
    }

    pub fn append(&mut self, _top_field_first: bool, payload: &[u8]) {
        // Store GA94/DirecTV caption payload bytes for downstream CC decoder consumption.
        self.next.extend_from_slice(payload);
    }

    pub fn commit(&mut self, pic: &VlcFrame) {
        self.pts = pic.pts;
        self.dts = pic.dts;
        self.flags = pic.flags;
        self.current = std::mem::take(&mut self.next);
        self.current_desc = self.next_desc;
        self.reset();
    }

    pub fn get_current(&mut self) -> Option<(VlcFrame, DecoderCcDesc)> {
        if self.current.is_empty() {
            return None;
        }
        let data = std::mem::take(&mut self.current);
        let mut frame = VlcFrame::new(data);
        let ts = if self.current_desc.reorder_depth >= 0 {
            self.pts
        } else {
            self.dts
        };
        frame.pts = ts;
        frame.dts = ts;
        frame.flags = self.flags & BLOCK_FLAG_TYPE_MASK;
        let desc = self.current_desc;
        self.current_desc = DecoderCcDesc {
            i_608_channels: 0,
            i_708_channels: 0,
            reorder_depth: 4,
        };
        Some((frame, desc))
    }
}

/// Stored parameter set entry (`struct hevc_tuple_s`).
#[derive(Debug, Clone)]
pub struct HevcTuple<T> {
    pub nal: Option<VlcFrame>,
    pub decoded: Option<T>,
}

impl<T> Default for HevcTuple<T> {
    fn default() -> Self {
        Self {
            nal: None,
            decoded: None,
        }
    }
}

/// Operating mode of the HEVC packetizer (`PacketizeAnnexB` vs `PacketizeHVC1`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HevcPacketizeMode {
    AnnexB,
    Hvc1,
}

#[derive(Debug, Clone)]
struct BytestreamChunk {
    data: Vec<u8>,
    offset: usize,
    pts: VlcTick,
    dts: VlcTick,
    flags: u32,
}

impl BytestreamChunk {
    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.offset)
    }

    fn as_slice(&self) -> &[u8] {
        &self.data[self.offset..]
    }
}

/// Pure-Rust equivalent of `block_bytestream_t` + `packetizer_t` state.
#[derive(Debug, Default)]
struct AnnexBBytestream {
    chunks: VecDeque<BytestreamChunk>,
    total_len: usize,
    synched: bool,
}

impl AnnexBBytestream {
    fn empty(&mut self) {
        self.chunks.clear();
        self.total_len = 0;
    }

    fn push(&mut self, frame: VlcFrame) {
        if frame.data.is_empty() {
            return;
        }
        self.total_len += frame.data.len();
        self.chunks.push_back(BytestreamChunk {
            data: frame.data,
            offset: 0,
            pts: frame.pts,
            dts: frame.dts,
            flags: frame.flags,
        });
    }

    fn flush_consumed(&mut self) {
        while let Some(front) = self.chunks.front() {
            if front.remaining() == 0 {
                self.chunks.pop_front();
            } else {
                break;
            }
        }
    }

    fn skip_bytes(&mut self, mut count: usize) {
        self.total_len = self.total_len.saturating_sub(count);
        while count > 0 {
            let Some(front) = self.chunks.front_mut() else {
                break;
            };
            let rem = front.remaining();
            if rem <= count {
                count -= rem;
                self.chunks.pop_front();
            } else {
                front.offset += count;
                count = 0;
            }
        }
    }

    fn read_bytes(&mut self, dst: &mut [u8]) {
        let mut written = 0;
        let len = dst.len();
        self.total_len = self.total_len.saturating_sub(len);
        while written < len {
            let Some(front) = self.chunks.front_mut() else {
                break;
            };
            let rem = front.remaining();
            let take = rem.min(len - written);
            dst[written..written + take].copy_from_slice(&front.as_slice()[..take]);
            written += take;
            front.offset += take;
            if front.remaining() == 0 {
                self.chunks.pop_front();
            }
        }
    }

    fn find_startcode_from_offset(&self, start_offset: usize) -> Option<usize> {
        if self.total_len < start_offset + 3 {
            return None;
        }
        // Fast path when a single chunk covers everything from offset 0.
        if self.chunks.len() == 1 {
            if let Some(c) = self.chunks.front() {
                let slice = c.as_slice();
                return startcode_find_annexb(&slice[start_offset..]).map(|p| start_offset + p);
            }
        }

        // General multi-chunk scan maintaining a 3-byte sliding window.
        let mut skipped = 0usize;
        let mut w0 = 0xffu8;
        let mut w1 = 0xffu8;
        let mut seen = 0usize;

        for chunk in &self.chunks {
            let slice = chunk.as_slice();
            if skipped + slice.len() <= start_offset {
                skipped += slice.len();
                continue;
            }
            let local_start = start_offset.saturating_sub(skipped);
            for &b in &slice[local_start..] {
                if seen >= 2 && w0 == 0x00 && w1 == 0x00 && b == 0x01 {
                    return Some(start_offset + seen - 2);
                }
                w0 = w1;
                w1 = b;
                seen += 1;
            }
            skipped += slice.len();
        }
        None
    }
}

/// HEVC/H.265 video packetizer (`decoder_sys_t` + `packetizer_t`).
pub struct HevcPacketizer {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub mode: HevcPacketizeMode,

    bytestream: AnnexBBytestream,
    frame_queue: Vec<VlcFrame>,
    pre_queue: Vec<VlcFrame>,
    post_queue: Vec<VlcFrame>,

    pub nal_length_size: u8,

    vps: Vec<HevcTuple<HevcVideoParameterSet>>,
    sps: Vec<HevcTuple<HevcSequenceParameterSet>>,
    pps: Vec<HevcTuple<HevcPictureParameterSet>>,

    active_vps_id: Option<usize>,
    active_sps_id: Option<usize>,
    active_pps_id: Option<usize>,

    pub sets: HevcSetsState,
    pub b_recovery_point: bool,
    pub p_timing: Option<HevcSeiPicTiming>,

    pub dts: DateState,
    pub pts: VlcTick,
    pub b_need_ts: bool,

    pub ccs: CcStorage,
}

impl HevcPacketizer {
    /// Open and initialize an HEVC packetizer (`Open` in `hevc.c`).
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_HEVC {
            return Err(VlcError::Generic("input codec is not HEVC".to_string()));
        }

        let mut fmt_out = fmt_in.clone();
        fmt_out.packetized = true;

        let mut dts = DateState::default();
        if fmt_in.video.frame_rate_base != 0
            && fmt_in.video.frame_rate != 0
            && fmt_in.video.frame_rate <= u32::MAX / 2
        {
            dts.init(fmt_in.video.frame_rate * 2, fmt_in.video.frame_rate_base);
        } else {
            dts.init(2 * 30000, 1001);
        }

        let mut nal_length_size = 0u8;
        let mode = if hevc_is_hvcc(&fmt_in.extra) {
            let Some((new_extra, len_size)) = hevc_hvcc_to_annexb_nal(&fmt_in.extra) else {
                return Err(VlcError::Generic("Invalid HVCC extradata".to_string()));
            };
            fmt_out.extra = new_extra;
            nal_length_size = len_size;
            HevcPacketizeMode::Hvc1
        } else {
            HevcPacketizeMode::AnnexB
        };

        let mut pkt = Self {
            fmt_in,
            fmt_out,
            mode,
            bytestream: AnnexBBytestream::default(),
            frame_queue: Vec::new(),
            pre_queue: Vec::new(),
            post_queue: Vec::new(),
            nal_length_size,
            vps: vec![HevcTuple::default(); HEVC_MAX_NUM_VPS],
            sps: vec![HevcTuple::default(); HEVC_MAX_NUM_SPS],
            pps: vec![HevcTuple::default(); HEVC_MAX_NUM_PPS],
            active_vps_id: None,
            active_sps_id: None,
            active_pps_id: None,
            sets: HevcSetsState::Missing,
            b_recovery_point: false,
            p_timing: None,
            dts,
            pts: VLC_TICK_INVALID,
            b_need_ts: true,
            ccs: CcStorage::new(),
        };

        if !pkt.fmt_out.extra.is_empty() {
            let header = pkt.fmt_out.extra.clone();
            pkt.feed_header(&header);
        }

        Ok(pkt)
    }

    fn feed_header(&mut self, header: &[u8]) {
        let mut init_frame = Some(VlcFrame::new(header.to_vec()));
        while !self.packetize_annexb_step(&mut init_frame, false).is_empty() {}
        let mut drain_arg = None;
        while !self.packetize_annexb_step(&mut drain_arg, true).is_empty() {}
        self.bytestream.synched = false;
        self.bytestream.empty();
    }

    /// Flush buffered state (`PacketizeFlush`).
    pub fn flush(&mut self) {
        self.bytestream.synched = false;
        self.bytestream.empty();
        self.reset(true);
    }

    /// Reset queued state (`PacketizeReset`).
    pub fn reset(&mut self, flush: bool) {
        let _ = self.output_queues(false);
        if flush {
            self.sets = HevcSetsState::Missing;
            self.b_recovery_point = false;
        }
        self.b_need_ts = true;
        self.dts.set(VLC_TICK_INVALID);
    }

    /// Retrieve pending closed-caption data (`GetCc`).
    pub fn get_cc(&mut self) -> Option<(VlcFrame, DecoderCcDesc)> {
        self.ccs.get_current()
    }

    /// Packetize one input frame (or pass `None` to drain buffered frames).
    pub fn packetize(&mut self, mut block: Option<VlcFrame>) -> Vec<VlcFrame> {
        match self.mode {
            HevcPacketizeMode::Hvc1 => self.packetize_hvc1(block),
            HevcPacketizeMode::AnnexB => {
                let draining = block.is_none();
                let mut out = Vec::new();
                loop {
                    let produced = self.packetize_annexb_step(&mut block, draining);
                    if produced.is_empty() {
                        break;
                    }
                    out.extend(produced);
                }
                out
            }
        }
    }

    /// Drain any remaining complete frame (`PacketizeDrain`).
    pub fn packetize_drain(&mut self) -> Option<VlcFrame> {
        if !self.frame_queue.is_empty()
            && self.sets != HevcSetsState::Missing
            && self.b_recovery_point
        {
            let chain = self.output_queues(true);
            let out = Self::gather_and_validate_chain(chain)?;
            let mut out = out;
            self.set_output_block_properties(&mut out);
            return Some(out);
        }
        None
    }

    fn packetize_hvc1(&mut self, block: Option<VlcFrame>) -> Vec<VlcFrame> {
        let Some(blk) = block else {
            return self.packetize_drain().into_iter().collect();
        };
        if (blk.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Vec::new();
        }
        let len_size = self.nal_length_size as usize;
        if !(1..=4).contains(&len_size) {
            return Vec::new();
        }

        let mut out = Vec::new();
        let data = &blk.data;
        let mut pos = 0usize;
        while pos < data.len() {
            if data.len() - pos < len_size {
                break;
            }
            let mut nal_size = 0usize;
            for b in &data[pos..pos + len_size] {
                nal_size = (nal_size << 8) | (*b as usize);
            }
            pos += len_size;
            if nal_size == 0 || nal_size > data.len() - pos {
                break;
            }

            let mut nal_bytes = Vec::with_capacity(4 + nal_size);
            nal_bytes.extend_from_slice(&ANNEXB_STARTCODE4);
            nal_bytes.extend_from_slice(&data[pos..pos + nal_size]);
            pos += nal_size;

            let mut nal_frame = VlcFrame::new(nal_bytes);
            nal_frame.dts = blk.dts;
            nal_frame.pts = blk.pts;
            if pos == data.len() {
                nal_frame.flags = blk.flags;
            }

            let mut ts_used = false;
            if let Some(pic) = self.parse_nal_block(&mut ts_used, nal_frame) {
                out.push(pic);
            }
        }
        out
    }

    fn packetize_annexb_step(
        &mut self,
        block: &mut Option<VlcFrame>,
        draining: bool,
    ) -> Vec<VlcFrame> {
        if let Some(b) = block.as_ref() {
            if (b.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                let mut none = None;
                let drained = self.packetize_annexb_step(&mut none, true);
                if !drained.is_empty() {
                    return drained;
                }
                self.bytestream.synched = false;
                self.bytestream.empty();
                self.reset(false);
            }
        }

        if let Some(b) = block.take() {
            self.bytestream.push(b);
        }

        loop {
            if self.bytestream.total_len == 0 {
                if draining {
                    if let Some(d) = self.packetize_drain() {
                        return vec![d];
                    }
                }
                return Vec::new();
            }

            if !self.bytestream.synched {
                let Some(startcode_offset) = self.bytestream.find_startcode_from_offset(0) else {
                    return Vec::new();
                };
                self.bytestream.synched = true;
                if startcode_offset > 0 {
                    self.bytestream.skip_bytes(startcode_offset);
                    self.bytestream.flush_consumed();
                }
            }

            let block_size = match self.bytestream.find_startcode_from_offset(3) {
                Some(next_off) => next_off,
                None => {
                    if !draining || self.bytestream.chunks.is_empty() {
                        return Vec::new();
                    }
                    let rem = self.bytestream.total_len;
                    if rem == 0 {
                        return Vec::new();
                    }
                    let head_au_end = self
                        .bytestream
                        .chunks
                        .front()
                        .is_some_and(|c| (c.flags & BLOCK_FLAG_AU_END) != 0);
                    if rem <= 3 && !head_au_end {
                        self.bytestream.skip_bytes(rem);
                        return Vec::new();
                    }
                    rem
                }
            };

            self.bytestream.flush_consumed();
            self.bytestream.synched = false;

            const AU_PREPEND: usize = 1;
            const AU_MIN_SIZE: usize = 5;
            if block_size + AU_PREPEND < AU_MIN_SIZE {
                self.bytestream.skip_bytes(block_size);
                continue;
            }

            let (head_pts, head_dts, head_au_end) = match self.bytestream.chunks.front() {
                Some(c) => (
                    c.pts,
                    c.dts,
                    (c.flags & BLOCK_FLAG_AU_END) != 0 && c.remaining() == block_size,
                ),
                None => return Vec::new(),
            };

            let mut buf = vec![0u8; block_size + AU_PREPEND];
            buf[0] = ANNEXB_STARTCODE3[0];
            self.bytestream.read_bytes(&mut buf[AU_PREPEND..]);

            let mut frag = VlcFrame::new(buf);
            frag.pts = head_pts;
            frag.dts = head_dts;
            if head_au_end {
                frag.flags |= BLOCK_FLAG_AU_END;
            }

            let mut used_ts = false;
            let parsed = self.packetize_parse(&mut used_ts, frag);
            if used_ts {
                if let Some(c) = self.bytestream.chunks.front_mut() {
                    c.dts = VLC_TICK_INVALID;
                    c.pts = VLC_TICK_INVALID;
                }
            }

            if let Some(pic) = parsed {
                return vec![pic];
            }
        }
    }

    fn packetize_parse(&mut self, ts_used: &mut bool, mut frag: VlcFrame) -> Option<VlcFrame> {
        while frag.data.len() > 5 && frag.data[frag.data.len() - 1] == 0x00 {
            frag.data.pop();
        }
        let out = self.parse_nal_block(ts_used, frag);
        if let Some(ref frame) = out {
            self.ccs.commit(frame);
        }
        out
    }

    fn get_xps_copy(&self) -> Vec<VlcFrame> {
        let mut chain = Vec::new();
        for t in &self.vps {
            if let Some(ref nal) = t.nal {
                chain.push(nal.clone());
            }
        }
        for t in &self.sps {
            if let Some(ref nal) = t.nal {
                chain.push(nal.clone());
            }
        }
        for t in &self.pps {
            if let Some(ref nal) = t.nal {
                chain.push(nal.clone());
            }
        }
        chain
    }

    fn output_queues(&mut self, valid: bool) -> Vec<VlcFrame> {
        let mut output: Vec<VlcFrame> = Vec::new();
        let mut xps = if self.b_recovery_point && self.sets != HevcSetsState::Sent {
            self.get_xps_copy()
        } else {
            Vec::new()
        };
        let mut flags = 0u32;

        if !self.pre_queue.is_empty() {
            flags |= self.pre_queue[0].flags;
            let has_aud = self.pre_queue[0].data.len() >= 5
                && hevc_get_nal_type(&self.pre_queue[0].data[4..]) == nal_type::AUD;
            let mut pre = std::mem::take(&mut self.pre_queue);
            if has_aud {
                let aud = pre.remove(0);
                output.push(aud);
            }
            if !xps.is_empty() {
                output.append(&mut xps);
            }
            output.append(&mut pre);
        } else if !xps.is_empty() {
            output.append(&mut xps);
        }

        if !self.frame_queue.is_empty() {
            flags |= self.frame_queue[0].flags;
            let mut frames = std::mem::take(&mut self.frame_queue);
            output.append(&mut frames);
            if let Some(first) = output.first_mut() {
                first.dts = self.dts.get();
                first.pts = self.pts;
            }
        }

        if !self.post_queue.is_empty() {
            flags |= self.post_queue[0].flags;
            let mut post = std::mem::take(&mut self.post_queue);
            output.append(&mut post);
        }

        if let Some(first) = output.first_mut() {
            first.flags |= flags;
            if !valid {
                first.flags |= BLOCK_FLAG_DROP;
            }
        }

        output
    }

    fn gather_and_validate_chain(mut chain: Vec<VlcFrame>) -> Option<VlcFrame> {
        let first = chain.first()?;
        if (first.flags & BLOCK_FLAG_DROP) != 0 {
            return None;
        }
        if chain.len() == 1 {
            return chain.pop();
        }
        let total_len: usize = chain.iter().map(|f| f.data.len()).sum();
        let mut combined = VlcFrame::new(Vec::with_capacity(total_len));
        combined.pts = first.pts;
        combined.dts = first.dts;
        combined.length = first.length;
        combined.flags = first.flags;
        combined.nb_samples = first.nb_samples;
        for f in chain {
            combined.data.extend_from_slice(&f.data);
        }
        Some(combined)
    }

    fn insert_xps(&mut self, nal_type: u8, id: usize, nalb: &VlcFrame) -> bool {
        let new_stripped = match hxxx_strip_annexb_startcode(&nalb.data) {
            Some(s) => s,
            None => return false,
        };

        match nal_type {
            nal_type::VPS => {
                if id > HEVC_VPS_ID_MAX {
                    return false;
                }
                if let Some(ref existing) = self.vps[id].nal {
                    if hxxx_strip_annexb_startcode(&existing.data) == Some(new_stripped) {
                        return true;
                    }
                }
                if self.active_vps_id == Some(id) {
                    self.active_vps_id = None;
                }
                let decoded = match hevc_decode_vps(new_stripped, true) {
                    Some(v) => v,
                    None => {
                        self.vps[id] = HevcTuple::default();
                        return false;
                    }
                };
                self.vps[id] = HevcTuple {
                    nal: Some(nalb.clone()),
                    decoded: Some(decoded),
                };
                true
            }
            nal_type::SPS => {
                if id > HEVC_SPS_ID_MAX {
                    return false;
                }
                if let Some(ref existing) = self.sps[id].nal {
                    if hxxx_strip_annexb_startcode(&existing.data) == Some(new_stripped) {
                        return true;
                    }
                }
                if self.active_sps_id == Some(id) {
                    self.active_sps_id = None;
                }
                let decoded = match hevc_decode_sps(new_stripped, true) {
                    Some(s) => s,
                    None => {
                        self.sps[id] = HevcTuple::default();
                        return false;
                    }
                };
                self.sps[id] = HevcTuple {
                    nal: Some(nalb.clone()),
                    decoded: Some(decoded),
                };
                true
            }
            nal_type::PPS => {
                if id > HEVC_PPS_ID_MAX {
                    return false;
                }
                if let Some(ref existing) = self.pps[id].nal {
                    if hxxx_strip_annexb_startcode(&existing.data) == Some(new_stripped) {
                        return true;
                    }
                }
                if self.active_pps_id == Some(id) {
                    self.active_pps_id = None;
                }
                let decoded = match hevc_decode_pps(new_stripped, true) {
                    Some(p) => p,
                    None => {
                        self.pps[id] = HevcTuple::default();
                        return false;
                    }
                };
                self.pps[id] = HevcTuple {
                    nal: Some(nalb.clone()),
                    decoded: Some(decoded),
                };
                true
            }
            _ => false,
        }
    }

    fn xps_ready(&self) -> bool {
        for pps_entry in &self.pps {
            if let Some(ref pps) = pps_entry.decoded {
                let sps_id = pps.pps_seq_parameter_set_id as usize;
                if let Some(sps) = self.sps.get(sps_id).and_then(|e| e.decoded.as_ref()) {
                    let vps_id = sps.sps_video_parameter_set_id as usize;
                    if self.vps.get(vps_id).and_then(|e| e.decoded.as_ref()).is_some() {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn sets_to_annexb(&self, pps_id: usize, sps_id: usize, vps_id: usize) -> Option<Vec<u8>> {
        let mut data = Vec::new();
        // Match APPENDIF ordering: active first, then remaining entries in each table.
        if let Some(ref nal) = self.vps.get(vps_id).and_then(|t| t.nal.as_ref()) {
            data.extend_from_slice(&nal.data);
        }
        for (i, t) in self.vps.iter().enumerate() {
            if i != vps_id {
                if let Some(ref nal) = t.nal {
                    data.extend_from_slice(&nal.data);
                }
            }
        }
        if let Some(ref nal) = self.sps.get(sps_id).and_then(|t| t.nal.as_ref()) {
            data.extend_from_slice(&nal.data);
        }
        for (i, t) in self.sps.iter().enumerate() {
            if i != sps_id {
                if let Some(ref nal) = t.nal {
                    data.extend_from_slice(&nal.data);
                }
            }
        }
        if let Some(ref nal) = self.pps.get(pps_id).and_then(|t| t.nal.as_ref()) {
            data.extend_from_slice(&nal.data);
        }
        for (i, t) in self.pps.iter().enumerate() {
            if i != pps_id {
                if let Some(ref nal) = t.nal {
                    data.extend_from_slice(&nal.data);
                }
            }
        }

        if data.len() <= i32::MAX as usize {
            Some(data)
        } else {
            None
        }
    }

    fn resolve_xps_ids(&self, pps_id: u8) -> (Option<usize>, Option<usize>, Option<usize>) {
        let p_id = pps_id as usize;
        let Some(pps) = self.pps.get(p_id).and_then(|e| e.decoded.as_ref()) else {
            return (None, None, None);
        };
        let s_id = pps.pps_seq_parameter_set_id as usize;
        let Some(sps) = self.sps.get(s_id).and_then(|e| e.decoded.as_ref()) else {
            return (Some(p_id), None, None);
        };
        let v_id = sps.sps_video_parameter_set_id as usize;
        let has_vps = self.vps.get(v_id).and_then(|e| e.decoded.as_ref()).is_some();
        (Some(p_id), Some(s_id), if has_vps { Some(v_id) } else { None })
    }

    fn activate_sets(
        &mut self,
        pps_id: Option<usize>,
        sps_id: Option<usize>,
        vps_id: Option<usize>,
    ) {
        self.active_pps_id = pps_id;
        self.active_sps_id = sps_id;
        self.active_vps_id = vps_id;

        let Some(s_id) = sps_id else {
            return;
        };
        let Some(sps) = self.sps[s_id].decoded.as_ref() else {
            return;
        };
        let vps = vps_id.and_then(|v_id| self.vps[v_id].decoded.as_ref());

        if self.fmt_out.video.frame_rate == 0 || self.fmt_out.video.frame_rate_base == 0 {
            if let Some((num, den)) = hevc_get_frame_rate(sps, vps) {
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
            if let Some((primaries, transfer, space, range)) = hevc_get_colorimetry(sps) {
                self.fmt_out.video.primaries = primaries;
                self.fmt_out.video.transfer = transfer;
                self.fmt_out.video.space = space;
                self.fmt_out.video.color_range = range;
            }
        }

        if let Some((ox, oy, w, h, vw, vh)) = hevc_get_picture_size(sps) {
            self.fmt_out.video.width = w;
            self.fmt_out.video.height = h;
            if self.fmt_in.video.visible_width == 0 {
                self.fmt_out.video.x_offset = ox;
                self.fmt_out.video.y_offset = oy;
                self.fmt_out.video.visible_width = vw;
                self.fmt_out.video.visible_height = vh;
            }
        }

        if self.fmt_in.video.sar_num == 0 || self.fmt_in.video.sar_den == 0 {
            if let Some((num, den)) = hevc_get_aspect_ratio(sps) {
                self.fmt_out.video.sar_num = num;
                self.fmt_out.video.sar_den = den;
            }
        }

        if self.fmt_in.profile == -1 {
            if let Some((profile, level)) = hevc_get_sps_profile_tier_level(sps) {
                self.fmt_out.profile = profile as i32;
                self.fmt_out.level = level as i32;
            }
        }

        if self.fmt_out.extra.is_empty() {
            if let (Some(p_id), Some(v_id)) = (pps_id, vps_id) {
                if let Some(annexb) = self.sets_to_annexb(p_id, s_id, v_id) {
                    self.fmt_out.extra = annexb;
                }
            }
        }
    }

    fn decode_slice_header(&self, nal_rbsp_escaped: &[u8]) -> Option<HevcSliceSegmentHeader> {
        let mut bs = Bitstream::new(nal_rbsp_escaped, true);
        bs.skip(1);
        let nal_type = bs.read_bits(6) as u8;
        let nuh_layer_id = bs.read_bits(6) as u8;
        let temporal_id_plus1 = bs.read_bits(3) as u8;
        if bs.error() || nuh_layer_id > 62 || temporal_id_plus1 == 0 || bs.eof() {
            return None;
        }

        let first_slice_segment_in_pic_flag = bs.read1();
        let no_output_of_prior_pics_flag =
            if (nal_type::BLA_W_LP..=nal_type::IRAP_VCL23).contains(&nal_type) {
                bs.read1()
            } else {
                false
            };
        let slice_pic_parameter_set_id = bs.read_ue();
        if bs.error() || (slice_pic_parameter_set_id as usize) > HEVC_PPS_ID_MAX {
            return None;
        }

        let (pps_id_opt, sps_id_opt, _) = self.resolve_xps_ids(slice_pic_parameter_set_id as u8);
        let pps = pps_id_opt.and_then(|id| self.pps[id].decoded.as_ref())?;
        let sps = sps_id_opt.and_then(|id| self.sps[id].decoded.as_ref())?;

        let mut dependent_slice_segment_flag = false;
        if !first_slice_segment_in_pic_flag {
            if pps.dependent_slice_segments_enabled_flag {
                dependent_slice_segment_flag = bs.read1();
            }
            let (w, h) = hevc_get_picture_ctbs_y_size(sps)?;
            let addr_bits = bit_width_u32(w.saturating_mul(h).saturating_sub(1));
            let _ = bs.read_bits(addr_bits);
        }

        let mut slice_type = 0u32;
        let mut pic_output_flag = true;
        if !dependent_slice_segment_flag {
            let mut i = 0u8;
            if pps.num_extra_slice_header_bits > i {
                i += 1;
                bs.skip(1);
            }
            if pps.num_extra_slice_header_bits > i {
                i += 1;
                bs.skip(1);
            }
            if i < pps.num_extra_slice_header_bits {
                bs.skip((pps.num_extra_slice_header_bits - i) as usize);
            }
            slice_type = bs.read_ue();
            if slice_type > HevcSliceType::I as u32 {
                return None;
            }
            if pps.output_flag_present_flag {
                pic_output_flag = bs.read1();
            }
        }

        if sps.separate_colour_plane_flag {
            bs.skip(2);
        }
        let pic_order_cnt_lsb = if nal_type != nal_type::IDR_W_RADL && nal_type != nal_type::IDR_N_LP
        {
            bs.read_bits((sps.log2_max_pic_order_cnt_lsb_minus4 as u8).saturating_add(4))
        } else {
            0
        };

        if bs.error() {
            return None;
        }

        Some(HevcSliceSegmentHeader {
            nal_type,
            nuh_layer_id,
            temporal_id_plus1,
            first_slice_segment_in_pic_flag,
            no_output_of_prior_pics_flag,
            slice_pic_parameter_set_id,
            dependent_slice_segment_flag,
            slice_type,
            pic_output_flag,
            pic_order_cnt_lsb,
        })
    }

    fn parse_sei_payload(&mut self, sei_type: u32, bs: &mut Bitstream<'_>, size: usize) -> bool {
        match sei_type {
            sei_type::PIC_TIMING => {
                if let Some(s_id) = self.active_sps_id {
                    if let Some(sps) = self.sps[s_id].decoded.as_ref() {
                        let timing = if sps.vui.frame_field_info_present_flag {
                            HevcSeiPicTiming {
                                pic_struct: bs.read_bits(4) as u8,
                                source_scan_type: bs.read_bits(2) as u8,
                            }
                        } else {
                            HevcSeiPicTiming {
                                pic_struct: 0,
                                source_scan_type: 1,
                            }
                        };
                        self.p_timing = Some(timing);
                    }
                }
            }
            sei_type::USER_DATA_REGISTERED_ITU_T_T35 => {
                let mut t35 = Vec::with_capacity(size);
                for _ in 0..size {
                    if bs.eof() {
                        break;
                    }
                    t35.push(bs.read_bits(8) as u8);
                }
                if !bs.error() && t35.len() > 4 && t35[0] == 0xb5 {
                    if t35[1] == 0x00 && t35[2] == 0x31 && t35.len() > 7 {
                        if &t35[3..7] == b"GA94" && t35[7] == 0x03 {
                            self.ccs.append(true, &t35[8..]);
                        }
                    } else if t35[1] == 0x00
                        && t35[2] == 0x2f
                        && t35[3] == 0x03
                        && t35.len() > 5
                    {
                        self.ccs.append(true, &t35[5..]);
                    }
                }
            }
            sei_type::RECOVERY_POINT => {
                if !self.b_recovery_point {
                    let _frames = bs.read_se();
                    if !bs.error() {
                        self.b_recovery_point = true;
                    }
                }
            }
            sei_type::FRAME_PACKING_ARRANGEMENT => {
                let _ = bs.read_ue();
                let cancel = bs.read1();
                let fp_type = if !cancel {
                    let t = bs.read_bits(7) as u8;
                    bs.skip(1);
                    let _left_first = bs.read_bits(6) != 2;
                    let _flipped = bs.read1();
                    let _fields = bs.read1();
                    let _frame0 = bs.read1();
                    match t {
                        0 => FramePackingType::InterleavedCheckerboard,
                        1 => FramePackingType::InterleavedColumn,
                        2 => FramePackingType::InterleavedRow,
                        3 => FramePackingType::SideBySide,
                        4 => FramePackingType::TopBottom,
                        5 => FramePackingType::Temporal,
                        6 => FramePackingType::None2D,
                        7 => FramePackingType::Tiled,
                        other => FramePackingType::Other(other),
                    }
                } else {
                    FramePackingType::Cancel
                };
                if !bs.error() && self.fmt_in.video.multiview_mode == VideoMultiviewMode::Mode2D {
                    self.fmt_out.video.multiview_mode = match fp_type {
                        FramePackingType::InterleavedCheckerboard => {
                            VideoMultiviewMode::StereoCheckerboard
                        }
                        FramePackingType::InterleavedColumn => VideoMultiviewMode::StereoCol,
                        FramePackingType::InterleavedRow => VideoMultiviewMode::StereoRow,
                        FramePackingType::SideBySide => VideoMultiviewMode::StereoSbs,
                        FramePackingType::TopBottom => VideoMultiviewMode::StereoTb,
                        FramePackingType::Temporal => VideoMultiviewMode::StereoFrame,
                        _ => VideoMultiviewMode::Mode2D,
                    };
                }
            }
            sei_type::MASTERING_DISPLAY_COLOUR_VOLUME => {
                let mut primaries = [0u16; 6];
                for p in &mut primaries {
                    *p = bs.read_bits(16) as u16;
                }
                let mut white_point = [0u16; 2];
                for wp in &mut white_point {
                    *wp = bs.read_bits(16) as u16;
                }
                let max_luminance = bs.read_bits(32);
                let min_luminance = bs.read_bits(32);
                if !bs.error() {
                    self.fmt_out.video.mastering = VideoMasteringDisplay {
                        primaries,
                        white_point,
                        max_luminance,
                        min_luminance,
                    };
                }
            }
            sei_type::CONTENT_LIGHT_LEVEL => {
                let max_cll = bs.read_bits(16) as u16;
                let max_fall = bs.read_bits(16) as u16;
                if !bs.error() {
                    self.fmt_out.video.lighting = VideoContentLightLevel { max_cll, max_fall };
                }
            }
            _ => {}
        }
        true
    }

    fn parse_annexb_sei(&mut self, buf: &[u8], header_len: usize) {
        let Some(stripped) = hxxx_strip_annexb_startcode(buf) else {
            return;
        };
        if stripped.len() <= header_len {
            return;
        }
        let mut bs = Bitstream::new(&stripped[header_len..], true);
        let mut cont = true;
        while !bs.eof() && bs.aligned() && cont {
            let mut sei_type = 0u32;
            while !bs.eof() {
                let byte = bs.read_bits(8);
                sei_type = sei_type.saturating_add(byte);
                if byte != 0xff {
                    break;
                }
            }
            if bs.error() {
                return;
            }
            let mut size = 0u32;
            while !bs.eof() {
                let byte = bs.read_bits(8);
                size = size.saturating_add(byte);
                if byte != 0xff {
                    break;
                }
            }
            if bs.error() || bs.eof() {
                return;
            }
            let start_bit_pos = bs.bit_pos();
            cont = self.parse_sei_payload(sei_type, &mut bs, size as usize);
            let end_bit_pos = bs.bit_pos();
            let consumed = end_bit_pos.saturating_sub(start_bit_pos);
            let target = (size as usize).saturating_mul(8);
            if consumed > target {
                break;
            }
            bs.skip(target - consumed);
        }
    }

    fn parse_stored_sei(&mut self) {
        let sei_buffers: Vec<Vec<u8>> = self
            .pre_queue
            .iter()
            .filter(|nal| {
                nal.data.len() >= 5 && hevc_get_nal_type(&nal.data[4..]) == nal_type::PREF_SEI
            })
            .map(|nal| nal.data.clone())
            .collect();
        for buf in sei_buffers {
            self.parse_annexb_sei(&buf, 2);
        }
    }

    fn parse_vcl(&mut self, nal_type: u8, mut frag: VlcFrame) -> Vec<VlcFrame> {
        let mut output_chain = Vec::new();
        let stripped = match hxxx_strip_annexb_startcode(&frag.data) {
            Some(s) if s.len() >= 3 => s,
            _ => {
                self.frame_queue.push(frag);
                return output_chain;
            }
        };

        let layer = hevc_get_nal_layer(stripped);
        let first_slice_in_pic = (stripped[2] & 0x80) != 0;

        if first_slice_in_pic {
            if !self.frame_queue.is_empty() {
                output_chain =
                    self.output_queues(self.sets != HevcSetsState::Missing && self.b_recovery_point);
            }

            let slice = self.decode_slice_header(stripped);
            if let Some(ref sli) = slice {
                if layer == 0 {
                    let (p_id, s_id, v_id) =
                        self.resolve_xps_ids(sli.slice_pic_parameter_set_id as u8);
                    self.activate_sets(p_id, s_id, v_id);
                }
            }

            self.parse_stored_sei();

            match nal_type {
                nal_type::BLA_W_LP
                | nal_type::BLA_W_RADL
                | nal_type::BLA_N_LP
                | nal_type::IDR_W_RADL
                | nal_type::IDR_N_LP
                | nal_type::CRA => {
                    frag.flags |= BLOCK_FLAG_TYPE_I;
                }
                _ => {
                    if let Some(ref sli) = slice {
                        if !sli.dependent_slice_segment_flag {
                            match sli.slice_type {
                                0 => frag.flags |= BLOCK_FLAG_TYPE_B,
                                1 => frag.flags |= BLOCK_FLAG_TYPE_P,
                                2 => frag.flags |= BLOCK_FLAG_TYPE_I,
                                _ => {}
                            }
                        }
                    } else {
                        frag.flags |= BLOCK_FLAG_TYPE_B;
                    }
                }
            }
        }

        if self.sets == HevcSetsState::Missing && layer == 0 && self.xps_ready() {
            self.sets = HevcSetsState::Complete;
        }
        if self.sets != HevcSetsState::Missing && (frag.flags & BLOCK_FLAG_TYPE_I) != 0 {
            self.b_recovery_point = true;
        }
        if !self.b_recovery_point {
            self.ccs.reset();
        }

        self.frame_queue.push(frag);
        output_chain
    }

    fn parse_au_head(&mut self, nal_type: u8, nalb: VlcFrame) -> Vec<VlcFrame> {
        let mut ret = Vec::new();
        if !self.post_queue.is_empty() || !self.frame_queue.is_empty() {
            ret = self.output_queues(self.sets != HevcSetsState::Missing && self.b_recovery_point);
        }

        match nal_type {
            nal_type::AUD => {
                if ret.is_empty() && !self.pre_queue.is_empty() {
                    ret = self
                        .output_queues(self.sets != HevcSetsState::Missing && self.b_recovery_point);
                }
            }
            nal_type::VPS | nal_type::SPS | nal_type::PPS => {
                if let Some(xps) = hxxx_strip_annexb_startcode(&nalb.data) {
                    if let Some(id) = hevc_get_xps_id(xps) {
                        self.insert_xps(nal_type, id as usize, &nalb);
                    }
                }
                if self.sets != HevcSetsState::Sent {
                    return ret;
                }
            }
            // HEVC_NAL_PREF_SEI is stored in pre_queue and parsed later when SPS & frame arrive.
            _ => {}
        }

        self.pre_queue.push(nalb);
        ret
    }

    fn parse_au_tail(&mut self, nal_type: u8, nalb: VlcFrame) -> Vec<VlcFrame> {
        let sei_copy = if nal_type == nal_type::SUFF_SEI {
            Some(nalb.data.clone())
        } else {
            None
        };
        self.post_queue.push(nalb);

        let mut ret = Vec::new();
        match nal_type {
            nal_type::EOS | nal_type::EOB => {
                ret = self
                    .output_queues(self.sets != HevcSetsState::Missing && self.b_recovery_point);
                if let Some(first) = ret.first_mut() {
                    first.flags |= BLOCK_FLAG_END_OF_SEQUENCE;
                }
            }
            nal_type::SUFF_SEI => {
                if let Some(buf) = sei_copy {
                    self.parse_annexb_sei(&buf, 2);
                }
            }
            _ => {}
        }

        if ret.is_empty() && self.frame_queue.is_empty() {
            ret = self.output_queues(false);
        }
        ret
    }

    fn parse_non_vcl(&mut self, nal_type: u8, nalb: VlcFrame) -> Vec<VlcFrame> {
        if (nal_type::VPS..=nal_type::AUD).contains(&nal_type)
            || nal_type == nal_type::PREF_SEI
            || (nal_type::RSV_NVCL41..=nal_type::RSV_NVCL44).contains(&nal_type)
            || (nal_type::UNSPEC48..=nal_type::UNSPEC55).contains(&nal_type)
        {
            self.parse_au_head(nal_type, nalb)
        } else {
            self.parse_au_tail(nal_type, nalb)
        }
    }

    fn set_output_block_properties(&mut self, output: &mut VlcFrame) {
        if let Some(s_id) = self.active_sps_id {
            if let Some(sps) = self.sps[s_id].decoded.as_ref() {
                let num_clock_ts = hevc_get_num_clock_ts(sps, self.p_timing.as_ref());
                let start = self.dts.get();
                if start != VLC_TICK_INVALID {
                    let end = self.dts.increment(num_clock_ts as u32);
                    output.length = end - start;
                }
                self.pts = VLC_TICK_INVALID;
            }
        }
        output.flags &= !BLOCK_FLAG_AU_END;
        self.p_timing = None;
    }

    /// Parse a single Annex B NAL unit starting with a 4-byte `00 00 00 01` start code (`ParseNALBlock`).
    pub fn parse_nal_block(&mut self, ts_used: &mut bool, frag: VlcFrame) -> Option<VlcFrame> {
        *ts_used = false;
        let au_end = (frag.flags & BLOCK_FLAG_AU_END) != 0;

        if self.b_need_ts {
            if frag.dts != VLC_TICK_INVALID {
                self.dts.set(frag.dts);
            }
            self.pts = frag.pts;
            if self.dts.get() != VLC_TICK_INVALID {
                self.b_need_ts = false;
            }
            *ts_used = true;
        }

        if frag.data.len() < 5 {
            return None;
        }

        if (frag.data[4] & 0x80) != 0 {
            let dropped = self.output_queues(false);
            let _ = Self::gather_and_validate_chain(dropped);
            return None;
        }

        let dts = frag.dts;
        let pts = frag.pts;
        let nal_type = hevc_get_nal_type(&frag.data[4..]);

        let mut output_chain = if nal_type < nal_type::VPS {
            self.parse_vcl(nal_type, frag)
        } else {
            self.parse_non_vcl(nal_type, frag)
        };

        if output_chain.is_empty() && au_end {
            output_chain =
                self.output_queues(self.sets != HevcSetsState::Missing && self.b_recovery_point);
        }

        let mut output = Self::gather_and_validate_chain(output_chain)?;
        if self.sets != HevcSetsState::Sent {
            debug_assert_eq!(self.sets, HevcSetsState::Complete);
            self.sets = HevcSetsState::Sent;
        }

        self.set_output_block_properties(&mut output);
        if dts != VLC_TICK_INVALID {
            self.dts.set(dts);
        }
        self.pts = pts;
        *ts_used = true;

        Some(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct BitWriter {
        bytes: Vec<u8>,
        cur: u8,
        bits_used: u8,
    }

    impl BitWriter {
        fn new() -> Self {
            Self {
                bytes: Vec::new(),
                cur: 0,
                bits_used: 0,
            }
        }

        fn write_bit(&mut self, bit: bool) {
            self.cur = (self.cur << 1) | u8::from(bit);
            self.bits_used += 1;
            if self.bits_used == 8 {
                self.bytes.push(self.cur);
                self.cur = 0;
                self.bits_used = 0;
            }
        }

        fn write_bits(&mut self, val: u32, count: u8) {
            for i in (0..count).rev() {
                self.write_bit(((val >> i) & 1) != 0);
            }
        }

        fn write_ue(&mut self, val: u32) {
            if val == 0 {
                self.write_bit(true);
                return;
            }
            let code_num = val + 1;
            let len = 32 - code_num.leading_zeros() as u8;
            for _ in 0..(len - 1) {
                self.write_bit(false);
            }
            self.write_bits(code_num, len);
        }

        fn write_se(&mut self, val: i32) {
            let code_num = if val <= 0 {
                ((-val) as u32) * 2
            } else {
                (val as u32) * 2 - 1
            };
            self.write_ue(code_num);
        }

        fn finish_rbsp(mut self) -> Vec<u8> {
            self.write_bit(true); // rbsp_stop_one_bit
            if self.bits_used > 0 {
                self.cur <<= 8 - self.bits_used;
                self.bytes.push(self.cur);
            }
            self.bytes
        }
    }

    fn write_nal_header(bw: &mut BitWriter, nal_type: u8) {
        bw.write_bit(false); // forbidden_zero_bit
        bw.write_bits(nal_type as u32, 6);
        bw.write_bits(0, 6); // nuh_layer_id
        bw.write_bits(1, 3); // nuh_temporal_id_plus1
    }

    fn write_ptl_main(bw: &mut BitWriter, profile_idc: u8, level_idc: u8) {
        bw.write_bits(0, 2); // general_profile_space
        bw.write_bit(false); // general_tier_flag
        bw.write_bits(profile_idc as u32, 5);
        bw.write_bits(1u32 << (31 - profile_idc), 32); // profile_compatibility_flag
        bw.write_bit(true); // general_progressive_source_flag
        bw.write_bit(false); // general_interlaced_source_flag
        bw.write_bit(false); // non_packed_constraint_flag
        bw.write_bit(true); // frame_only_constraint_flag
        bw.write_bits(0, 12); // reserved_zero_44bits (12 + 32)
        bw.write_bits(0, 32);
        bw.write_bits(level_idc as u32, 8);
    }

    fn make_test_vps() -> Vec<u8> {
        let mut bw = BitWriter::new();
        write_nal_header(&mut bw, nal_type::VPS);
        bw.write_bits(0, 4); // vps_id
        bw.write_bit(true);
        bw.write_bit(true);
        bw.write_bits(0, 6); // max_layers_minus1
        bw.write_bits(0, 3); // max_sub_layers_minus1
        bw.write_bit(true); // temporal_id_nesting_flag
        bw.write_bits(0xffff, 16);
        write_ptl_main(&mut bw, 1, 120);
        bw.write_bit(false); // vps_sub_layer_ordering_info_present_flag
        bw.write_ue(1);
        bw.write_ue(0);
        bw.write_ue(0);
        bw.write_bits(0, 6); // max_layer_id
        bw.write_ue(0); // num_layer_sets_minus1
        bw.write_bit(false); // vps_timing_info_present_flag
        bw.finish_rbsp()
    }

    fn make_test_sps(width: u32, height: u32) -> Vec<u8> {
        let mut bw = BitWriter::new();
        write_nal_header(&mut bw, nal_type::SPS);
        bw.write_bits(0, 4); // vps_id
        bw.write_bits(0, 3); // max_sub_layers_minus1
        bw.write_bit(true); // temporal_id_nesting_flag
        write_ptl_main(&mut bw, 1, 120);
        bw.write_ue(0); // sps_id
        bw.write_ue(1); // chroma_format_idc = 4:2:0
        bw.write_ue(width);
        bw.write_ue(height);
        bw.write_bit(false); // conformance_window_flag
        bw.write_ue(0); // bit_depth_luma_minus8
        bw.write_ue(0); // bit_depth_chroma_minus8
        bw.write_ue(4); // log2_max_pic_order_cnt_lsb_minus4
        bw.write_bit(false); // sub_layer_ordering_info_present_flag
        bw.write_ue(1);
        bw.write_ue(0);
        bw.write_ue(0);
        bw.write_ue(0); // log2_min_luma_coding_block_size_minus3
        bw.write_ue(3); // log2_diff_max_min_luma_coding_block_size
        bw.write_ue(0); // log2_min_luma_transform_block_size_minus2
        bw.write_ue(3); // log2_diff_max_min_luma_transform_block_size
        bw.write_ue(0);
        bw.write_ue(0);
        bw.write_bit(false); // scaling_list_enabled
        bw.write_bit(false); // amp_enabled
        bw.write_bit(false); // sao_enabled
        bw.write_bit(false); // pcm_enabled
        bw.write_ue(0); // num_short_term_ref_pic_sets
        bw.write_bit(false); // long_term_ref_pics_present_flag
        bw.write_bit(false); // sps_temporal_mvp_enabled_flag
        bw.write_bit(false); // strong_intra_smoothing_enabled_flag
        bw.write_bit(true); // vui_parameters_present_flag
        bw.write_bit(true); // aspect_ratio_info_present_flag
        bw.write_bits(1, 8); // 1:1
        bw.write_bit(false); // overscan
        bw.write_bit(true); // video_signal_type_present_flag
        bw.write_bits(5, 3);
        bw.write_bit(false); // limited range
        bw.write_bit(true); // colour_description_present_flag
        bw.write_bits(1, 8); // BT.709
        bw.write_bits(1, 8);
        bw.write_bits(1, 8);
        bw.write_bit(false); // chroma_loc_info
        bw.write_bit(false); // neutral_chroma_indication
        bw.write_bit(false); // field_seq_flag
        bw.write_bit(false); // frame_field_info_present_flag
        bw.write_bit(false); // default_display_window_flag
        bw.write_bit(true); // vui_timing_info_present_flag
        bw.write_bits(1001, 32);
        bw.write_bits(30000, 32);
        bw.finish_rbsp()
    }

    fn make_test_pps() -> Vec<u8> {
        let mut bw = BitWriter::new();
        write_nal_header(&mut bw, nal_type::PPS);
        bw.write_ue(0); // pps_id
        bw.write_ue(0); // sps_id
        bw.write_bit(false);
        bw.write_bit(false);
        bw.write_bits(0, 3);
        bw.write_bit(false);
        bw.write_bit(false);
        bw.write_ue(0);
        bw.write_ue(0);
        bw.finish_rbsp()
    }

    fn make_test_slice(nal_t: u8, slice_type: u32, poc_lsb: u32) -> Vec<u8> {
        let mut bw = BitWriter::new();
        write_nal_header(&mut bw, nal_t);
        bw.write_bit(true); // first_slice_segment_in_pic_flag
        if (nal_type::BLA_W_LP..=nal_type::IRAP_VCL23).contains(&nal_t) {
            bw.write_bit(false); // no_output_of_prior_pics_flag
        }
        bw.write_ue(0); // pps_id
        bw.write_ue(slice_type);
        if nal_t != nal_type::IDR_W_RADL && nal_t != nal_type::IDR_N_LP {
            bw.write_bits(poc_lsb, 8);
        }
        bw.finish_rbsp()
    }

    fn wrap_annexb(nal: &[u8]) -> Vec<u8> {
        let mut out = ANNEXB_STARTCODE4.to_vec();
        out.extend_from_slice(nal);
        out
    }

    #[test]
    fn test_nal_type_layer_and_startcode_stripping() {
        let idr = [0x00, 0x00, 0x00, 0x01, 0x26, 0x01];
        let stripped = hxxx_strip_annexb_startcode(&idr).expect("valid 4-byte startcode");
        assert_eq!(stripped, &[0x26, 0x01]);
        assert_eq!(hevc_get_nal_type(stripped), nal_type::IDR_W_RADL);
        assert_eq!(hevc_get_nal_layer(stripped), 0);

        let sc3 = [0x00, 0x00, 0x01, 0x40, 0x01];
        let stripped3 = hxxx_strip_annexb_startcode(&sc3).expect("valid 3-byte startcode");
        assert_eq!(hevc_get_nal_type(stripped3), nal_type::VPS);

        assert!(hxxx_strip_annexb_startcode(&[0x00, 0x01, 0x02]).is_none());
        assert_eq!(startcode_find_annexb(&[0xff, 0x00, 0x00, 0x01, 0x40]), Some(1));
    }

    #[test]
    fn test_hvcc_to_annexb_and_open_hvc1() {
        let vps = make_test_vps();
        let sps = make_test_sps(1920, 1080);
        let pps = make_test_pps();

        let mut hvcc = vec![0u8; 23];
        hvcc[0] = 1;
        hvcc[21] = 0x03; // 4-byte NAL length
        hvcc[22] = 3; // 3 arrays
        for (nt, nalu) in [(nal_type::VPS, &vps), (nal_type::SPS, &sps), (nal_type::PPS, &pps)] {
            hvcc.push(0x80 | nt);
            hvcc.extend_from_slice(&1u16.to_be_bytes());
            hvcc.extend_from_slice(&(nalu.len() as u16).to_be_bytes());
            hvcc.extend_from_slice(nalu);
        }

        assert!(hevc_is_hvcc(&hvcc));
        let (annexb, len_size) = hevc_hvcc_to_annexb_nal(&hvcc).expect("valid hvcC");
        assert_eq!(len_size, 4);
        assert!(annexb.starts_with(&ANNEXB_STARTCODE4));

        let fmt_in = EsFormat {
            codec: VLC_CODEC_HEVC,
            extra: hvcc,
            ..Default::default()
        };
        let pkt = HevcPacketizer::open(fmt_in).expect("open HVC1 packetizer");
        assert_eq!(pkt.mode, HevcPacketizeMode::Hvc1);
        assert!(pkt.fmt_out.packetized);
        assert_eq!(pkt.nal_length_size, 4);
        assert!(pkt.xps_ready());
    }

    #[test]
    fn test_annexb_packetization_and_drain() {
        let mut pkt = HevcPacketizer::open(EsFormat::default()).expect("open AnnexB packetizer");

        let mut stream = Vec::new();
        stream.extend_from_slice(&wrap_annexb(&make_test_vps()));
        stream.extend_from_slice(&wrap_annexb(&make_test_sps(1920, 1080)));
        stream.extend_from_slice(&wrap_annexb(&make_test_pps()));
        stream.extend_from_slice(&wrap_annexb(&make_test_slice(nal_type::IDR_W_RADL, 2, 0)));
        stream.extend_from_slice(&wrap_annexb(&make_test_slice(nal_type::TRAIL_R, 1, 1)));

        let mut input = VlcFrame::new(stream);
        input.pts = VLC_TICK_0 + 1000;
        input.dts = VLC_TICK_0 + 1000;

        let mut frames = pkt.packetize(Some(input));
        frames.extend(pkt.packetize(None));

        assert_eq!(frames.len(), 2);
        assert_ne!(frames[0].flags & BLOCK_FLAG_TYPE_I, 0);
        assert_ne!(frames[1].flags & BLOCK_FLAG_TYPE_P, 0);
        assert_eq!(pkt.sets, HevcSetsState::Sent);
        assert_eq!(pkt.fmt_out.video.width, 1920);
        assert_eq!(pkt.fmt_out.video.height, 1080);
        assert_eq!(pkt.fmt_out.video.frame_rate, 30000);
        assert_eq!(pkt.fmt_out.video.frame_rate_base, 1001);
        assert_eq!(pkt.fmt_out.video.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(pkt.fmt_out.profile, 1);
        assert_eq!(pkt.fmt_out.level, 120);
        assert!(frames[0].length > 0);
    }

    #[test]
    fn test_sei_recovery_mastering_and_cll() {
        let mut pkt = HevcPacketizer::open(EsFormat::default()).expect("open");

        let mut extra = Vec::new();
        extra.extend_from_slice(&wrap_annexb(&make_test_vps()));
        extra.extend_from_slice(&wrap_annexb(&make_test_sps(1280, 720)));
        extra.extend_from_slice(&wrap_annexb(&make_test_pps()));
        pkt.feed_header(&extra);

        // Build a prefix SEI containing recovery point (type 6), mastering display (137), and CLL (144).
        let mut sei_bw = BitWriter::new();
        write_nal_header(&mut sei_bw, nal_type::PREF_SEI);
        // Recovery point: 1 byte payload (se(0) -> bit 1 padded to 0x80)
        sei_bw.write_bits(sei_type::RECOVERY_POINT, 8);
        sei_bw.write_bits(1, 8);
        sei_bw.write_se(0);
        sei_bw.write_bits(0, 7);
        // Mastering display: 24 bytes
        sei_bw.write_bits(sei_type::MASTERING_DISPLAY_COLOUR_VOLUME, 8);
        sei_bw.write_bits(24, 8);
        for v in [13250u32, 34500, 7500, 3000, 34000, 16000, 15635, 16450] {
            sei_bw.write_bits(v, 16);
        }
        sei_bw.write_bits(10_000_000, 32);
        sei_bw.write_bits(50, 32);
        // Content light level: 4 bytes
        sei_bw.write_bits(sei_type::CONTENT_LIGHT_LEVEL, 8);
        sei_bw.write_bits(4, 8);
        sei_bw.write_bits(1000, 16);
        sei_bw.write_bits(400, 16);
        let sei_nal = wrap_annexb(&sei_bw.finish_rbsp());

        let mut stream = Vec::new();
        stream.extend_from_slice(&sei_nal);
        stream.extend_from_slice(&wrap_annexb(&make_test_slice(nal_type::TRAIL_R, 1, 2)));

        let mut input = VlcFrame::new(stream);
        input.pts = VLC_TICK_0;
        input.dts = VLC_TICK_0;
        let mut out = pkt.packetize(Some(input));
        out.extend(pkt.packetize(None));

        assert_eq!(out.len(), 1);
        assert!(pkt.b_recovery_point);
        assert_eq!(pkt.fmt_out.video.mastering.max_luminance, 10_000_000);
        assert_eq!(pkt.fmt_out.video.mastering.min_luminance, 50);
        assert_eq!(pkt.fmt_out.video.lighting.max_cll, 1000);
        assert_eq!(pkt.fmt_out.video.lighting.max_fall, 400);

        pkt.flush();
        assert_eq!(pkt.sets, HevcSetsState::Missing);
        assert!(!pkt.b_recovery_point);
    }
}
