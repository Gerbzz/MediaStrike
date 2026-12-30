//! Pure-Rust port of `videolan/vlc` `modules/packetizer/h264_nal.c` (and its
//! companion declarations from `h264_nal.h`, `hxxx_nal.h`, `hxxx_ep3b.h`, and
//! `iso_color_tables.h` so this module is 100% self-contained).
//!
//! Upstream provenance:
//! - File: `modules/packetizer/h264_nal.c`
//! - Copyright (C) 2010-2014 VideoLAN (Jean-Baptiste Kempf <jb@videolan.org>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Minimum byte length of a valid AVCDecoderConfigurationRecord (`avcC`).
pub const H264_MIN_AVCC_SIZE: usize = 7;

/// Four-byte Annex B start code (`0x00 0x00 0x00 0x01`).
pub const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// H.264 / AVC profile IDC values.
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
pub const PROFILE_H264_MVC_STEREO_HIGH: u8 = 128;
pub const PROFILE_H264_MVC_MULTIVIEW_HIGH: u8 = 118;

pub const PROFILE_H264_MFC_HIGH: u8 = 134;
pub const PROFILE_H264_MVC_MULTIVIEW_DEPTH_HIGH: u8 = 138;
pub const PROFILE_H264_MVC_ENHANCED_MULTIVIEW_DEPTH_HIGH: u8 = 139;

/// Maximum parameter set identifiers per ISO/IEC 14496-10.
pub const H264_SPS_ID_MAX: u32 = 31;
pub const H264_PPS_ID_MAX: u32 = 255;
pub const H264_SPSEXT_ID_MAX: u32 = H264_SPS_ID_MAX;
pub const H264_MAX_NUM_SPS: usize = (H264_SPS_ID_MAX as usize) + 1;
pub const H264_MAX_NUM_PPS: usize = (H264_PPS_ID_MAX as usize) + 1;
pub const H264_MAX_NUM_SPSEXT: usize = (H264_SPSEXT_ID_MAX as usize) + 1;

/// H.264 constraint set flag mask (`H264_CONSTRAINT_SET_FLAG(N)`).
#[inline]
pub const fn h264_constraint_set_flag(n: u8) -> u8 {
    0x80u8 >> n
}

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
    pub const fn from_u8(val: u8) -> Self {
        match val & 0x1f {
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

/// Extracts the H.264 NAL unit type from the first NAL header byte.
#[inline]
pub fn h264_getNALType(nal: &[u8]) -> H264NalUnitType {
    if nal.is_empty() {
        H264NalUnitType::Unknown
    } else {
        H264NalUnitType::from_u8(nal[0])
    }
}

/// H.264 Level limits from Table A-1 (`h264_level_limits_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct H264LevelLimits {
    pub i_max_dpb_mbs: u32,
}

/// H.264 Level numbers (`enum h264_level_numbers_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u16)]
pub enum H264LevelNumber {
    Level1b = 9,
    Level1 = 10,
    Level1_1 = 11,
    Level1_2 = 12,
    Level1_3 = 13,
    Level2 = 20,
    Level2_1 = 21,
    Level2_2 = 22,
    Level3 = 30,
    Level3_1 = 31,
    Level3_2 = 32,
    Level4 = 40,
    Level4_1 = 41,
    Level4_2 = 42,
    Level5 = 50,
    Level5_1 = 51,
    Level5_2 = 52,
    Level6 = 60,
    Level6_1 = 61,
    Level6_2 = 62,
}

/// Table A-1 level DPB macroblock limits (`h264_levels_limits[]`).
pub const H264_LEVELS_LIMITS: &[(u16, H264LevelLimits)] = &[
    (H264LevelNumber::Level1b as u16, H264LevelLimits { i_max_dpb_mbs: 396 }),
    (H264LevelNumber::Level1 as u16, H264LevelLimits { i_max_dpb_mbs: 396 }),
    (H264LevelNumber::Level1_1 as u16, H264LevelLimits { i_max_dpb_mbs: 900 }),
    (H264LevelNumber::Level1_2 as u16, H264LevelLimits { i_max_dpb_mbs: 2376 }),
    (H264LevelNumber::Level1_3 as u16, H264LevelLimits { i_max_dpb_mbs: 2376 }),
    (H264LevelNumber::Level2 as u16, H264LevelLimits { i_max_dpb_mbs: 2376 }),
    (H264LevelNumber::Level2_1 as u16, H264LevelLimits { i_max_dpb_mbs: 4752 }),
    (H264LevelNumber::Level2_2 as u16, H264LevelLimits { i_max_dpb_mbs: 8100 }),
    (H264LevelNumber::Level3 as u16, H264LevelLimits { i_max_dpb_mbs: 8100 }),
    (H264LevelNumber::Level3_1 as u16, H264LevelLimits { i_max_dpb_mbs: 18000 }),
    (H264LevelNumber::Level3_2 as u16, H264LevelLimits { i_max_dpb_mbs: 20480 }),
    (H264LevelNumber::Level4 as u16, H264LevelLimits { i_max_dpb_mbs: 32768 }),
    (H264LevelNumber::Level4_1 as u16, H264LevelLimits { i_max_dpb_mbs: 32768 }),
    (H264LevelNumber::Level4_2 as u16, H264LevelLimits { i_max_dpb_mbs: 34816 }),
    (H264LevelNumber::Level5 as u16, H264LevelLimits { i_max_dpb_mbs: 110400 }),
    (H264LevelNumber::Level5_1 as u16, H264LevelLimits { i_max_dpb_mbs: 184320 }),
    (H264LevelNumber::Level5_2 as u16, H264LevelLimits { i_max_dpb_mbs: 184320 }),
    (H264LevelNumber::Level6 as u16, H264LevelLimits { i_max_dpb_mbs: 696320 }),
    (H264LevelNumber::Level6_1 as u16, H264LevelLimits { i_max_dpb_mbs: 696320 }),
    (H264LevelNumber::Level6_2 as u16, H264LevelLimits { i_max_dpb_mbs: 696320 }),
];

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

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601_525;
    pub const SMPTE_240: Self = Self::Bt601_525;
    pub const SMPTE_RP145: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

/// Video transfer functions (`video_transfer_func_t`).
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
    pub const SMPTE_170: Self = Self::Bt709;
    pub const SMPTE_274: Self = Self::Bt709;
    pub const SMPTE_293: Self = Self::Bt709;
    pub const SMPTE_296: Self = Self::Bt709;
    pub const ARIB_B67: Self = Self::Hlg;
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601;
    pub const SMPTE_240: Self = Self::Bt601;
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

const ISO_23001_8_CP_UNSPECIFIED: u8 = 2;
const ISO_23001_8_TC_UNSPECIFIED: u8 = 2;
const ISO_23001_8_MC_UNSPECIFIED: u8 = 2;

/// Maps ISO/IEC 23001-8 colour_primaries to VLC `VideoColorPrimaries`.
pub fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::BT470_M,
        5 => VideoColorPrimaries::BT470_BG,
        6 => VideoColorPrimaries::SMPTE_170,
        7 => VideoColorPrimaries::SMPTE_240,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => VideoColorPrimaries::EBU_3213,
        _ => VideoColorPrimaries::Undef,
    }
}

/// Maps ISO/IEC 23001-8 transfer_characteristics to VLC `VideoTransferFunc`.
pub fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        6 => VideoTransferFunc::Bt709,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => VideoTransferFunc::BT2020,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

/// Maps ISO/IEC 23001-8 matrix_coefficients to VLC `VideoColorSpace`.
pub fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// Frame cropping rectangle inside `H264SequenceParameterSet`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264FrameCrop {
    pub left_offset: u32,
    pub right_offset: u32,
    pub top_offset: u32,
    pub bottom_offset: u32,
}

/// VUI colour description inside `H264Vui`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264VuiColour {
    pub b_full_range: bool,
    pub i_colour_primaries: u8,
    pub i_transfer_characteristics: u8,
    pub i_matrix_coefficients: u8,
}

/// Video Usability Information (VUI) parameters inside `H264SequenceParameterSet`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264Vui {
    pub i_sar_num: i32,
    pub i_sar_den: i32,
    pub colour: H264VuiColour,
    pub b_timing_info_present_flag: bool,
    pub i_num_units_in_tick: u32,
    pub i_time_scale: u32,
    pub b_fixed_frame_rate: bool,
    pub b_pic_struct_present_flag: bool,
    pub b_hrd_parameters_present_flag: bool,
    pub i_cpb_removal_delay_length_minus1: u8,
    pub i_dpb_output_delay_length_minus1: u8,
    pub b_bitstream_restriction_flag: u8,
    pub i_max_num_reorder_frames: u8,
    pub i_max_dec_frame_buffering: u8,
}

/// H.264 Sequence Parameter Set (`h264_sequence_parameter_set_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct H264SequenceParameterSet {
    pub i_id: u8,
    pub i_profile: u8,
    pub i_level: u8,
    pub i_constraint_set_flags: u8,
    pub i_chroma_idc: u8,
    pub i_bit_depth_luma: u8,
    pub i_bit_depth_chroma: u8,
    pub b_separate_colour_planes_flag: u8,
    pub pic_width_in_mbs_minus1: u32,
    pub pic_height_in_map_units_minus1: u32,
    pub frame_crop: H264FrameCrop,
    pub frame_mbs_only_flag: u8,
    pub mb_adaptive_frame_field_flag: u8,
    pub i_log2_max_frame_num: u32,
    pub i_pic_order_cnt_type: u32,
    pub i_delta_pic_order_always_zero_flag: i32,
    pub offset_for_non_ref_pic: i32,
    pub offset_for_top_to_bottom_field: i32,
    pub i_num_ref_frames_in_pic_order_cnt_cycle: u32,
    pub offset_for_ref_frame: [i32; 255],
    pub i_log2_max_pic_order_cnt_lsb: u32,
    pub vui_parameters_present_flag: bool,
    pub vui: H264Vui,
}

impl Default for H264SequenceParameterSet {
    fn default() -> Self {
        Self {
            i_id: 0,
            i_profile: 0,
            i_level: 0,
            i_constraint_set_flags: 0,
            i_chroma_idc: 0,
            i_bit_depth_luma: 0,
            i_bit_depth_chroma: 0,
            b_separate_colour_planes_flag: 0,
            pic_width_in_mbs_minus1: 0,
            pic_height_in_map_units_minus1: 0,
            frame_crop: H264FrameCrop::default(),
            frame_mbs_only_flag: 0,
            mb_adaptive_frame_field_flag: 0,
            i_log2_max_frame_num: 0,
            i_pic_order_cnt_type: 0,
            i_delta_pic_order_always_zero_flag: 0,
            offset_for_non_ref_pic: 0,
            offset_for_top_to_bottom_field: 0,
            i_num_ref_frames_in_pic_order_cnt_cycle: 0,
            offset_for_ref_frame: [0; 255],
            i_log2_max_pic_order_cnt_lsb: 0,
            vui_parameters_present_flag: false,
            vui: H264Vui::default(),
        }
    }
}

/// H.264 Picture Parameter Set (`h264_picture_parameter_set_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264PictureParameterSet {
    pub i_id: u8,
    pub i_sps_id: u8,
    pub i_pic_order_present_flag: u8,
    pub i_redundant_pic_present_flag: u8,
    pub weighted_pred_flag: u8,
    pub weighted_bipred_idc: u8,
    pub num_ref_idx_l01_default_active_minus1: [u32; 2],
}

/// H.264 Sequence Parameter Set Extension (`h264_sequence_parameter_set_extension_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264SequenceParameterSetExtension {
    pub i_sps_id: u8,
}

/// H.264 SEI recovery point (`h264_sei_recovery_point_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264SeiRecoveryPoint {
    pub i_frames: u32,
}

/// Decoded SEI pic_timing values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264SeiPicTiming {
    pub pic_struct: u8,
    pub output_delay: u8,
}

/// Decoded SPS picture dimensions and crop offsets.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264PictureSize {
    pub ox: u32,
    pub oy: u32,
    pub w: u32,
    pub h: u32,
    pub vw: u32,
    pub vh: u32,
}

/// Decoded SPS colorimetry parameters.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264Colorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub colorspace: VideoColorSpace,
    pub full_range: VideoColorRange,
}

/// Decoded profile, level, and optional AVC NAL length size.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264ProfileLevel {
    pub profile: u8,
    pub level: u8,
    pub nal_length_size: Option<u8>,
}

/// Slices extracted from an Annex B buffer (`h264_AnnexB_get_spspps`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264AnnexBSpsPps<'a> {
    pub sps: Option<&'a [u8]>,
    pub pps: Option<&'a [u8]>,
    pub ext: Option<&'a [u8]>,
}

/// Pure-Rust bitstream reader mirroring `vlc_bits.h` (`bs_t`) and optional
/// `hxxx_ep3b` emulation prevention three-byte (`0x00 0x00 0x03`) unescaping.
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    cur_byte: u8,
    bits_left: u8,
    escaped: bool,
    ep3b_prev: u32,
    error: bool,
}

impl<'a> BitReader<'a> {
    /// Creates a new `BitReader`. When `escaped` is `true`, RBSP emulation
    /// prevention bytes (`0x00 0x00 0x03`) are stripped on the fly.
    pub fn new(data: &'a [u8], escaped: bool) -> Self {
        Self {
            data,
            pos: 0,
            cur_byte: 0,
            bits_left: 0,
            escaped,
            ep3b_prev: 0,
            error: false,
        }
    }

    /// Returns `true` if a read or skip attempted to move past EOF or overflowed.
    #[inline]
    pub fn has_error(&self) -> bool {
        self.error
    }

    fn next_rbsp_byte(&mut self) -> Option<u8> {
        if self.pos >= self.data.len() {
            self.error = true;
            return None;
        }
        let mut b = self.data[self.pos];
        self.pos += 1;
        if self.escaped {
            // Mirrors `hxxx_ep3b_to_rbsp`:
            // First byte enters without checking previous two bytes (`pos == 1` has `ep3b_prev == 0`).
            self.ep3b_prev = (self.ep3b_prev << 1) | u32::from(b == 0);
            if b == 0x03 && self.pos < self.data.len() && (self.ep3b_prev & 0x06) == 0x06 {
                b = self.data[self.pos];
                self.pos += 1;
                self.ep3b_prev = u32::from(b == 0);
            }
        }
        Some(b)
    }

    /// Reads `count` bits (`0..=32`) MSB-first. Sets error flag and returns `0` on EOF.
    pub fn read(&mut self, mut count: u8) -> u32 {
        if count == 0 {
            return 0;
        }
        if count > 32 {
            self.error = true;
            return 0;
        }
        let mut result: u32 = 0;
        while count > 0 {
            if self.bits_left == 0 {
                let Some(b) = self.next_rbsp_byte() else {
                    return 0;
                };
                self.cur_byte = b;
                self.bits_left = 8;
            }
            let take = count.min(self.bits_left);
            let shift = self.bits_left - take;
            let mask = ((1u16 << take) - 1) as u8;
            let chunk = u32::from((self.cur_byte >> shift) & mask);
            result = if take == 32 { chunk } else { (result << take) | chunk };
            self.bits_left -= take;
            count -= take;
        }
        result
    }

    /// Reads a single bit (`0` or `1`).
    #[inline]
    pub fn read1(&mut self) -> u32 {
        self.read(1)
    }

    /// Skips `count` bits.
    pub fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        let avail = usize::from(self.bits_left);
        if count <= avail {
            self.bits_left -= count as u8;
            return;
        }
        count -= avail;
        self.bits_left = 0;
        while count >= 8 {
            if self.next_rbsp_byte().is_none() {
                return;
            }
            count -= 8;
        }
        if count > 0 {
            let _ = self.read(count as u8);
        }
    }

    /// Reads an unsigned Exp-Golomb coded integer (`ue(v)`).
    pub fn read_ue(&mut self) -> u32 {
        let mut leading_zeros: u8 = 0;
        while leading_zeros < 32 {
            let bit = self.read1();
            if self.error {
                return 0;
            }
            if bit != 0 {
                break;
            }
            leading_zeros += 1;
        }
        if leading_zeros >= 32 {
            self.error = true;
            return 0;
        }
        if leading_zeros == 0 {
            return 0;
        }
        let suffix = self.read(leading_zeros);
        if self.error {
            return 0;
        }
        let val = ((1u64 << leading_zeros) - 1) + u64::from(suffix);
        if val > u64::from(u32::MAX) {
            self.error = true;
            return 0;
        }
        val as u32
    }

    /// Reads a signed Exp-Golomb coded integer (`se(v)`).
    pub fn read_se(&mut self) -> i32 {
        let val = self.read_ue();
        if self.error {
            return 0;
        }
        if (val & 1) != 0 {
            ((u64::from(val) + 1) >> 1) as i32
        } else {
            -((u64::from(val) >> 1) as i64) as i32
        }
    }
}

/// Checks if `buf` looks like an AVCDecoderConfigurationRecord (`avcC`).
pub fn h264_isavcC(buf: &[u8]) -> bool {
    buf.len() >= H264_MIN_AVCC_SIZE && buf[0] != 0x00 && buf[1] != 0x00
}

fn get_avcc_to_annexb_nal_size(buf: &[u8]) -> Option<usize> {
    let mut total: usize = 0;
    if buf.len() < H264_MIN_AVCC_SIZE {
        return None;
    }

    let mut rest = &buf[5..];
    for j in 0..2 {
        if rest.is_empty() {
            return None;
        }
        let mask = if j == 0 { 0x1f } else { 0xff };
        let loop_end = usize::from(rest[0] & mask);
        rest = &rest[1..];

        for _ in 0..loop_end {
            if rest.len() < 2 {
                return None;
            }
            let nal_size = usize::from(u16::from_be_bytes([rest[0], rest[1]]));
            if nal_size > rest.len() - 2 {
                return None;
            }
            total = total.checked_add(nal_size + 4)?;
            rest = &rest[2 + nal_size..];
        }

        if j == 0 && rest.is_empty() {
            return None;
        }
    }

    Some(total)
}

/// Converts an AVCDecoderConfigurationRecord (`avcC`) to Annex B NAL units,
/// returning `(annexb_bytes, nal_length_size)` on success.
pub fn h264_avcC_to_AnnexB_NAL(buf: &[u8]) -> Option<(Vec<u8>, u8)> {
    let result_len = get_avcc_to_annexb_nal_size(buf)?;
    let nal_length_size = (buf[4] & 0x03) + 1;

    let mut out = Vec::with_capacity(result_len);
    if result_len > 0 {
        let mut rest = &buf[5..];
        for j in 0..2 {
            let mask = if j == 0 { 0x1f } else { 0xff };
            let loop_end = usize::from(rest[0] & mask);
            rest = &rest[1..];

            for _ in 0..loop_end {
                let nal_size = usize::from(u16::from_be_bytes([rest[0], rest[1]]));
                rest = &rest[2..];

                out.extend_from_slice(&ANNEXB_STARTCODE4);
                out.extend_from_slice(&rest[..nal_size]);
                rest = &rest[nal_size..];
            }
        }
    }

    Some((out, nal_length_size))
}

/// Converts AVC sample-format NAL units (4-byte big-endian length prefix) to
/// Annex B start codes in place.
///
/// Only `nal_length_size == 4` is supported, matching upstream VLC.
pub fn h264_AVC_to_AnnexB(buf: &mut [u8], nal_length_size: u8) {
    if nal_length_size != 4 {
        return;
    }

    let len = buf.len();
    let mut pos = 0usize;
    let mut nal_len: u32 = 0;
    let mut nal_pos: u8 = 0;

    while pos < len {
        if nal_pos < nal_length_size {
            let mut i = 0usize;
            while nal_pos < nal_length_size && pos + i < len {
                nal_len = (nal_len << 8) | u32::from(buf[pos + i]);
                buf[pos + i] = 0;
                i += 1;
                nal_pos += 1;
            }
            if nal_pos < nal_length_size {
                return;
            }
            buf[pos + i - 1] = 1;
            pos += i;
        }
        if nal_len > i32::MAX as u32 {
            return;
        }
        let nal_len_usize = nal_len as usize;
        if nal_len_usize > len - pos {
            return;
        }
        pos += nal_len_usize;
        nal_len = 0;
        nal_pos = 0;
    }
}

fn startcode_find_annexb(buf: &[u8]) -> Option<usize> {
    if buf.len() < 3 {
        return None;
    }
    (0..=buf.len() - 3).find(|&i| buf[i] == 0x00 && buf[i + 1] == 0x00 && buf[i + 2] == 0x01)
}

fn hxxx_strip_annexb_startcode(mut data: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    while !data.is_empty() && data[0] <= 1 {
        bitflow = (bitflow << 1) | u32::from(data[0] == 0);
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

struct AnnexBIterator<'a> {
    buf: &'a [u8],
    pos: usize,
    done: bool,
}

impl<'a> AnnexBIterator<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            done: false,
        }
    }
}

impl<'a> Iterator for AnnexBIterator<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        while !self.done {
            let head_rel = startcode_find_annexb(&self.buf[self.pos..])?;
            let head = self.pos + head_rel;

            let mut end = if head + 3 <= self.buf.len() {
                startcode_find_annexb(&self.buf[head + 3..])
                    .map(|rel| head + 3 + rel)
                    .unwrap_or(self.buf.len())
            } else {
                self.buf.len()
            };

            while end > head && self.buf[end - 1] == 0 {
                end -= 1;
            }

            self.pos = end;
            if let Some(nal) = hxxx_strip_annexb_startcode(&self.buf[head..end]) {
                return Some(nal);
            }
            self.done = true;
            return None;
        }
        None
    }
}

/// Extracts the first SPS, PPS, and SPS extension NAL slices from an Annex B buffer.
/// Returns `Some(H264AnnexBSpsPps)` if at least one SPS or PPS is found.
pub fn h264_AnnexB_get_spspps(buf: &[u8]) -> Option<H264AnnexBSpsPps<'_>> {
    let mut out = H264AnnexBSpsPps::default();

    for nal in AnnexBIterator::new(buf) {
        if nal.len() < 2 {
            continue;
        }
        let nal_type = H264NalUnitType::from_u8(nal[0] & 0x1f);
        if (nal_type as u8) <= (H264NalUnitType::SliceIdr as u8)
            && nal_type != H264NalUnitType::Unknown
        {
            break;
        }

        if nal_type == H264NalUnitType::Sps && out.sps.is_none() {
            out.sps = Some(nal);
        } else if nal_type == H264NalUnitType::Pps && out.pps.is_none() {
            out.pps = Some(nal);
        } else if nal_type == H264NalUnitType::SpsExt && out.ext.is_none() {
            out.ext = Some(nal);
        }
    }

    if out.sps.is_some() || out.pps.is_some() {
        Some(out)
    } else {
        None
    }
}

/// Releases an `H264SequenceParameterSet` (handled automatically by Rust ownership).
pub fn h264_release_sps(_sps: H264SequenceParameterSet) {}

/// Releases an `H264PictureParameterSet` (handled automatically by Rust ownership).
pub fn h264_release_pps(_pps: H264PictureParameterSet) {}

/// Releases an `H264SequenceParameterSetExtension` (handled automatically by Rust ownership).
pub fn h264_release_sps_extension(_sps_ext: H264SequenceParameterSetExtension) {}

fn is_high_profile(profile_idc: u8) -> bool {
    matches!(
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
    )
}

fn h264_parse_sequence_parameter_set_rbsp(
    bs: &mut BitReader<'_>,
    sps: &mut H264SequenceParameterSet,
) -> bool {
    let profile_idc = bs.read(8) as u8;
    sps.i_profile = profile_idc;
    sps.i_constraint_set_flags = bs.read(8) as u8;
    sps.i_level = bs.read(8) as u8;

    let sps_id = bs.read_ue();
    if sps_id > H264_SPS_ID_MAX {
        return false;
    }
    sps.i_id = sps_id as u8;

    if is_high_profile(profile_idc) {
        let chroma_idc = bs.read_ue();
        if chroma_idc > 3 {
            return false;
        }
        sps.i_chroma_idc = chroma_idc as u8;
        if sps.i_chroma_idc == 3 {
            sps.b_separate_colour_planes_flag = bs.read1() as u8;
        } else {
            sps.b_separate_colour_planes_flag = 0;
        }

        let bit_depth_luma_minus8 = bs.read_ue();
        if bit_depth_luma_minus8 > 6 {
            return false;
        }
        sps.i_bit_depth_luma = (bit_depth_luma_minus8 + 8) as u8;

        let bit_depth_chroma_minus8 = bs.read_ue();
        if bit_depth_chroma_minus8 > 6 {
            return false;
        }
        sps.i_bit_depth_chroma = (bit_depth_chroma_minus8 + 8) as u8;

        // qpprime_y_zero_transform_bypass_flag
        bs.skip(1);

        // seq_scaling_matrix_present_flag
        if bs.read(1) != 0 {
            let num_lists = if sps.i_chroma_idc != 3 { 8 } else { 12 };
            for i in 0..num_lists {
                if bs.read(1) == 0 {
                    continue;
                }
                let size_of_scaling_list = if i < 6 { 16 } else { 64 };
                let mut last_scale: i32 = 8;
                let mut next_scale: i32 = 8;
                for _ in 0..size_of_scaling_list {
                    if next_scale != 0 {
                        let delta_scale = bs.read_se();
                        if !(-128..=127).contains(&delta_scale) {
                            return false;
                        }
                        next_scale = (last_scale + delta_scale + 256) % 256;
                    }
                    if next_scale != 0 {
                        last_scale = next_scale;
                    }
                }
            }
        }
    } else {
        sps.i_chroma_idc = 1;
        sps.i_bit_depth_luma = 8;
        sps.i_bit_depth_chroma = 8;
    }

    sps.i_log2_max_frame_num = bs.read_ue().min(12);

    sps.i_pic_order_cnt_type = bs.read_ue();
    if sps.i_pic_order_cnt_type > 2 {
        return false;
    }
    if sps.i_pic_order_cnt_type == 0 {
        sps.i_log2_max_pic_order_cnt_lsb = bs.read_ue().min(12);
    } else if sps.i_pic_order_cnt_type == 1 {
        sps.i_delta_pic_order_always_zero_flag = bs.read(1) as i32;
        sps.offset_for_non_ref_pic = bs.read_se();
        sps.offset_for_top_to_bottom_field = bs.read_se();
        sps.i_num_ref_frames_in_pic_order_cnt_cycle = bs.read_ue();
        if sps.i_num_ref_frames_in_pic_order_cnt_cycle > 255 {
            return false;
        }
        for i in 0..sps.i_num_ref_frames_in_pic_order_cnt_cycle as usize {
            sps.offset_for_ref_frame[i] = bs.read_se();
        }
    }

    // max_num_ref_frames
    if bs.read_ue() > 16 {
        return false;
    }
    // gaps_in_frame_num_value_allowed_flag
    bs.skip(1);

    sps.pic_width_in_mbs_minus1 = bs.read_ue();
    sps.pic_height_in_map_units_minus1 = bs.read_ue();

    sps.frame_mbs_only_flag = bs.read(1) as u8;
    if sps.frame_mbs_only_flag == 0 {
        sps.mb_adaptive_frame_field_flag = bs.read(1) as u8;
    }

    // direct_8x8_inference_flag
    bs.skip(1);

    if bs.read1() != 0 {
        sps.frame_crop.left_offset = bs.read_ue();
        sps.frame_crop.right_offset = bs.read_ue();
        sps.frame_crop.top_offset = bs.read_ue();
        sps.frame_crop.bottom_offset = bs.read_ue();
    } else {
        sps.frame_crop = H264FrameCrop::default();
    }

    sps.vui_parameters_present_flag = bs.read(1) != 0;
    if sps.vui_parameters_present_flag {
        // aspect_ratio_info_present_flag
        if bs.read(1) != 0 {
            const SAR_TABLE: [(i32, i32); 17] = [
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
            let i_sar = bs.read(8) as usize;
            let (w, h) = if i_sar < SAR_TABLE.len() {
                SAR_TABLE[i_sar]
            } else if i_sar == 255 {
                (bs.read(16) as i32, bs.read(16) as i32)
            } else {
                (0, 0)
            };

            if w != 0 && h != 0 {
                sps.vui.i_sar_num = w;
                sps.vui.i_sar_den = h;
            } else {
                sps.vui.i_sar_num = 1;
                sps.vui.i_sar_den = 1;
            }
        }

        // overscan_info_present_flag
        if bs.read(1) != 0 {
            bs.skip(1);
        }

        // video_signal_type_present_flag
        if bs.read(1) != 0 {
            bs.skip(3);
            sps.vui.colour.b_full_range = bs.read(1) != 0;
            if bs.read(1) != 0 {
                sps.vui.colour.i_colour_primaries = bs.read(8) as u8;
                sps.vui.colour.i_transfer_characteristics = bs.read(8) as u8;
                sps.vui.colour.i_matrix_coefficients = bs.read(8) as u8;
            } else {
                sps.vui.colour.i_colour_primaries = ISO_23001_8_CP_UNSPECIFIED;
                sps.vui.colour.i_transfer_characteristics = ISO_23001_8_TC_UNSPECIFIED;
                sps.vui.colour.i_matrix_coefficients = ISO_23001_8_MC_UNSPECIFIED;
            }
        }

        // chroma_loc_info_present_flag
        if bs.read(1) != 0 {
            let _ = bs.read_ue();
            let _ = bs.read_ue();
        }

        // timing_info_present_flag
        sps.vui.b_timing_info_present_flag = bs.read(1) != 0;
        if sps.vui.b_timing_info_present_flag {
            sps.vui.i_num_units_in_tick = bs.read(32);
            sps.vui.i_time_scale = bs.read(32);
            sps.vui.b_fixed_frame_rate = bs.read(1) != 0;
        }

        // NAL HRD & VCL HRD parameters
        sps.vui.b_hrd_parameters_present_flag = false;
        for _ in 0..2 {
            if bs.read(1) != 0 {
                sps.vui.b_hrd_parameters_present_flag = true;
                let count_minus1 = bs.read_ue();
                if count_minus1 >= 31 {
                    return false;
                }
                let count = count_minus1 + 1;
                bs.skip(4);
                bs.skip(4);
                for _ in 0..count {
                    let _ = bs.read_ue();
                    let _ = bs.read_ue();
                    bs.skip(1);
                    if bs.has_error() {
                        return false;
                    }
                }
                bs.skip(5);
                sps.vui.i_cpb_removal_delay_length_minus1 = bs.read(5) as u8;
                sps.vui.i_dpb_output_delay_length_minus1 = bs.read(5) as u8;
                bs.skip(5);
            }
        }

        if sps.vui.b_hrd_parameters_present_flag {
            bs.skip(1);
        }

        sps.vui.b_pic_struct_present_flag = bs.read(1) != 0;

        sps.vui.b_bitstream_restriction_flag = bs.read(1) as u8;
        if sps.vui.b_bitstream_restriction_flag != 0 {
            bs.skip(1);
            let _ = bs.read_ue();
            let _ = bs.read_ue();
            let _ = bs.read_ue();
            let _ = bs.read_ue();
            sps.vui.i_max_num_reorder_frames = bs.read_ue() as u8;
            sps.vui.i_max_dec_frame_buffering = bs.read_ue() as u8;
        }
    }

    !bs.has_error()
}

fn h264_parse_picture_parameter_set_rbsp(
    bs: &mut BitReader<'_>,
    pps: &mut H264PictureParameterSet,
) -> bool {
    let pps_id = bs.read_ue();
    let sps_id = bs.read_ue();
    if pps_id > H264_PPS_ID_MAX || sps_id > H264_SPS_ID_MAX {
        return false;
    }
    pps.i_id = pps_id as u8;
    pps.i_sps_id = sps_id as u8;

    // entropy_coding_mode_flag
    bs.skip(1);
    pps.i_pic_order_present_flag = bs.read(1) as u8;

    let num_slice_groups_minus1 = bs.read_ue();
    if num_slice_groups_minus1 > 7 {
        return false;
    }
    if num_slice_groups_minus1 > 0 {
        let slice_group_map_type = bs.read_ue();
        if slice_group_map_type == 0 {
            for _ in 0..=num_slice_groups_minus1 {
                let _ = bs.read_ue();
            }
        } else if slice_group_map_type == 2 {
            for _ in 0..num_slice_groups_minus1 {
                let _ = bs.read_ue();
                let _ = bs.read_ue();
            }
        } else if slice_group_map_type > 2 && slice_group_map_type < 6 {
            let _ = bs.read1();
            let _ = bs.read_ue();
        } else if slice_group_map_type == 6 {
            let pic_size_in_maps_units = bs.read_ue().saturating_add(1) as usize;
            const CEIL_LOG2_TABLE: [usize; 8] = [0, 1, 2, 2, 3, 3, 3, 3];
            let slice_group_size = CEIL_LOG2_TABLE[num_slice_groups_minus1 as usize];
            if let Some(bits) = slice_group_size.checked_mul(pic_size_in_maps_units) {
                bs.skip(bits);
            } else {
                return false;
            }
        }
    }

    pps.num_ref_idx_l01_default_active_minus1[0] = bs.read_ue();
    pps.num_ref_idx_l01_default_active_minus1[1] = bs.read_ue();
    if pps.num_ref_idx_l01_default_active_minus1[0] > 31
        || pps.num_ref_idx_l01_default_active_minus1[1] > 31
    {
        return false;
    }
    pps.weighted_pred_flag = bs.read(1) as u8;
    pps.weighted_bipred_idc = bs.read(2) as u8;
    let _ = bs.read_se();
    let _ = bs.read_se();
    let _ = bs.read_se();
    bs.skip(1);
    bs.skip(1);
    pps.i_redundant_pic_present_flag = bs.read(1) as u8;

    true
}

fn h264_parse_sequence_parameter_set_extension_rbsp(
    bs: &mut BitReader<'_>,
    sps_ext: &mut H264SequenceParameterSetExtension,
) -> bool {
    let sps_id = bs.read_ue();
    if sps_id > H264_SPSEXT_ID_MAX {
        return false;
    }
    sps_ext.i_sps_id = sps_id as u8;
    true
}

/// Decodes an H.264 SPS NAL unit (starting at the NAL header byte).
pub fn h264_decode_sps(buf: &[u8], escaped: bool) -> Option<H264SequenceParameterSet> {
    let mut sps = H264SequenceParameterSet::default();
    let mut bs = BitReader::new(buf, escaped);
    bs.skip(8);
    if h264_parse_sequence_parameter_set_rbsp(&mut bs, &mut sps) {
        Some(sps)
    } else {
        None
    }
}

/// Decodes an H.264 PPS NAL unit (starting at the NAL header byte).
pub fn h264_decode_pps(buf: &[u8], escaped: bool) -> Option<H264PictureParameterSet> {
    let mut pps = H264PictureParameterSet::default();
    let mut bs = BitReader::new(buf, escaped);
    bs.skip(8);
    if h264_parse_picture_parameter_set_rbsp(&mut bs, &mut pps) {
        Some(pps)
    } else {
        None
    }
}

/// Decodes an H.264 SPS Extension NAL unit (starting at the NAL header byte).
pub fn h264_decode_sps_extension(
    buf: &[u8],
    escaped: bool,
) -> Option<H264SequenceParameterSetExtension> {
    let mut sps_ext = H264SequenceParameterSetExtension::default();
    let mut bs = BitReader::new(buf, escaped);
    bs.skip(8);
    if h264_parse_sequence_parameter_set_extension_rbsp(&mut bs, &mut sps_ext) {
        Some(sps_ext)
    } else {
        None
    }
}

/// Creates an AVCDecoderConfigurationRecord (`avcC`) `VlcFrame` from non-prefixed SPS/PPS/SPS-ext NALs.
pub fn h264_NAL_to_avcC(
    nal_length_size: u8,
    sps_list: &[&[u8]],
    pps_list: &[&[u8]],
    sps_ext_list: &[&[u8]],
) -> Option<VlcFrame> {
    if !matches!(nal_length_size, 1 | 2 | 4) {
        return None;
    }
    if sps_list.is_empty()
        || sps_list.len() > H264_SPS_ID_MAX as usize
        || pps_list.is_empty()
        || pps_list.len() > usize::from(u8::MAX)
    {
        return None;
    }

    let mut spspps_size: usize = 0;
    for sps in sps_list {
        if sps.len() < 4 || sps.len() > usize::from(u16::MAX) {
            return None;
        }
        spspps_size = spspps_size.checked_add(sps.len() + 2)?;
    }
    for pps in pps_list {
        if pps.len() > usize::from(u16::MAX) {
            return None;
        }
        spspps_size = spspps_size.checked_add(pps.len() + 2)?;
    }

    let mut out = Vec::with_capacity(7 + spspps_size);
    out.push(1);
    out.extend_from_slice(&sps_list[0][1..4]);
    out.push(0xfc | (nal_length_size - 1));

    out.push(0xe0 | (sps_list.len() as u8));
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
        PROFILE_H264_HIGH
            | PROFILE_H264_HIGH_10
            | PROFILE_H264_HIGH_422
            | PROFILE_H264_HIGH_444
    ) {
        let sps = h264_decode_sps(sps_list[0], true);
        let (chroma_idc, luma_minus8, chroma_minus8) = match sps {
            Some(ref s) => (
                s.i_chroma_idc & 0x03,
                s.i_bit_depth_luma.saturating_sub(8) & 0x07,
                s.i_bit_depth_chroma.saturating_sub(8) & 0x07,
            ),
            None => (0, 0, 0),
        };
        out.push(0xfc | chroma_idc);
        out.push(0xf8 | luma_minus8);
        out.push(0xf8 | chroma_minus8);
        let ext_count = sps_ext_list.len().min(usize::from(u8::MAX));
        out.push(ext_count as u8);
        for ext in &sps_ext_list[..ext_count] {
            if ext.len() > usize::from(u16::MAX) {
                return None;
            }
            out.extend_from_slice(&(ext.len() as u16).to_be_bytes());
            out.extend_from_slice(ext);
        }
    }

    Some(VlcFrame::new(out))
}

/// Extracts the parameter set ID from a raw SPS, PPS, or SPS-ext NAL unit.
pub fn h264_get_xps_id(buf: &[u8]) -> Option<u8> {
    if buf.len() < 2 {
        return None;
    }

    let (offset, max) = match h264_getNALType(buf) {
        H264NalUnitType::Sps => (1 + 3, H264_SPS_ID_MAX),
        H264NalUnitType::Pps => (1, H264_PPS_ID_MAX),
        H264NalUnitType::SpsExt => (1, H264_SPSEXT_ID_MAX),
        _ => return None,
    };

    if buf.len() <= offset {
        return None;
    }

    let mut bs = BitReader::new(&buf[offset..], false);
    let id = bs.read_ue();
    if !bs.has_error() && id <= max {
        Some(id as u8)
    } else {
        None
    }
}

/// Returns the SPS ID (`p_sps->i_id`).
#[inline]
pub fn h264_get_sps_id(sps: &H264SequenceParameterSet) -> u8 {
    sps.i_id
}

/// Returns the SPS ID referenced by a PPS (`p_pps->i_sps_id`).
#[inline]
pub fn h264_get_pps_sps_id(pps: &H264PictureParameterSet) -> u8 {
    pps.i_sps_id
}

fn h264_get_level_limits(sps: &H264SequenceParameterSet) -> Option<&'static H264LevelLimits> {
    let mut level_number = u16::from(sps.i_level);
    if level_number == H264LevelNumber::Level1_1 as u16
        && (sps.i_constraint_set_flags & h264_constraint_set_flag(3)) != 0
    {
        level_number = H264LevelNumber::Level1b as u16;
    }

    H264_LEVELS_LIMITS
        .iter()
        .find(|&&(lvl, _)| lvl == level_number)
        .map(|(_, limits)| limits)
}

fn h264_get_max_dpb_frames(sps: &H264SequenceParameterSet) -> u8 {
    if let Some(limits) = h264_get_level_limits(sps) {
        let frame_height_in_mbs = u64::from(sps.pic_height_in_map_units_minus1)
            .saturating_add(1)
            .saturating_mul(u64::from(2u8.saturating_sub(sps.frame_mbs_only_flag)));
        let den = u64::from(sps.pic_width_in_mbs_minus1)
            .saturating_add(1)
            .saturating_mul(frame_height_in_mbs);
        if den > 0 {
            let max_dpb = u64::from(limits.i_max_dpb_mbs) / den;
            if max_dpb < 16 {
                return max_dpb as u8;
            }
        }
    }
    16
}

/// Computes `(max_num_reorder_frames, max_dec_frame_buffering)` from SPS VUI or Table A-1 defaults.
pub fn h264_get_dpb_values(sps: &H264SequenceParameterSet) -> (u8, u8) {
    let mut max_num_reorder_frames = sps.vui.i_max_num_reorder_frames;
    let mut max_dec_frame_buffering = sps.vui.i_max_dec_frame_buffering;

    if sps.vui.b_bitstream_restriction_flag == 0 {
        match sps.i_profile {
            PROFILE_H264_BASELINE => {
                max_num_reorder_frames = 0;
            }
            PROFILE_H264_CAVLC_INTRA
            | PROFILE_H264_SVC_HIGH
            | PROFILE_H264_HIGH
            | PROFILE_H264_HIGH_10
            | PROFILE_H264_HIGH_422
            | PROFILE_H264_HIGH_444_PREDICTIVE
                if (sps.i_constraint_set_flags & h264_constraint_set_flag(3)) != 0 =>
            {
                max_num_reorder_frames = 0;
                max_dec_frame_buffering = 0;
            }
            _ => {
                let dpb = h264_get_max_dpb_frames(sps);
                max_num_reorder_frames = dpb;
                max_dec_frame_buffering = dpb;
            }
        }
    }

    if max_num_reorder_frames > max_dec_frame_buffering {
        max_num_reorder_frames = max_dec_frame_buffering;
    }

    (max_num_reorder_frames, max_dec_frame_buffering)
}

/// Returns `MaxFrameNum = 1 << (log2_max_frame_num_minus4 + 4)`.
#[inline]
pub fn h264_get_max_frame_num(sps: &H264SequenceParameterSet) -> u32 {
    1u32.checked_shl(sps.i_log2_max_frame_num + 4).unwrap_or(0)
}

/// Returns `true` if `frame_mbs_only_flag` is set.
#[inline]
pub fn h264_is_frames_only(sps: &H264SequenceParameterSet) -> bool {
    sps.frame_mbs_only_flag != 0
}

/// Returns `true` if `mb_adaptive_frame_field_flag` is set.
#[inline]
pub fn h264_using_adaptive_frames(sps: &H264SequenceParameterSet) -> bool {
    sps.mb_adaptive_frame_field_flag != 0
}

/// Returns `(profile, level)` from an SPS.
#[inline]
pub fn h264_get_sps_profile_tier_level(sps: &H264SequenceParameterSet) -> (u8, u8) {
    (sps.i_profile, sps.i_level)
}

/// Computes coded and visible picture dimensions and crop offsets from an SPS.
pub fn h264_get_picture_size(sps: &H264SequenceParameterSet) -> Option<H264PictureSize> {
    let mut crop_unit_x: u32 = 1;
    let mut crop_unit_y: u32 = 2u32.checked_sub(u32::from(sps.frame_mbs_only_flag))?;

    if sps.b_separate_colour_planes_flag != 1 && sps.i_chroma_idc > 0 {
        let mut sub_width_c: u32 = 2;
        let mut sub_height_c: u32 = 2;
        if sps.i_chroma_idc > 1 {
            sub_height_c = 1;
            if sps.i_chroma_idc > 2 {
                sub_width_c = 1;
            }
        }
        crop_unit_x = crop_unit_x.checked_mul(sub_width_c)?;
        crop_unit_y = crop_unit_y.checked_mul(sub_height_c)?;
    }

    let w = 16u32.checked_mul(sps.pic_width_in_mbs_minus1.checked_add(1)?)?;
    let h_map = 16u32.checked_mul(sps.pic_height_in_map_units_minus1.checked_add(1)?)?;
    let h = h_map.checked_mul(2u32.checked_sub(u32::from(sps.frame_mbs_only_flag))?)?;

    let sum_x = sps
        .frame_crop
        .left_offset
        .checked_add(sps.frame_crop.right_offset)?;
    let offset_w = crop_unit_x.checked_mul(sum_x)?;
    let ox = crop_unit_x.checked_mul(sps.frame_crop.left_offset)?;

    let sum_y = sps
        .frame_crop
        .bottom_offset
        .checked_add(sps.frame_crop.top_offset)?;
    let offset_h = crop_unit_y.checked_mul(sum_y)?;
    let oy = crop_unit_y.checked_mul(sps.frame_crop.top_offset)?;

    if w < offset_w || h < offset_h {
        return None;
    }

    Some(H264PictureSize {
        ox,
        oy,
        w,
        h,
        vw: w - offset_w,
        vh: h - offset_h,
    })
}

/// Returns VUI frame timing `(time_scale, num_units_in_tick)` if present and valid.
pub fn h264_get_frame_rate(sps: &H264SequenceParameterSet) -> Option<(u32, u32)> {
    if !sps.vui_parameters_present_flag
        || sps.vui.i_num_units_in_tick == 0
        || sps.vui.i_time_scale <= 1
    {
        return None;
    }
    Some((sps.vui.i_time_scale, sps.vui.i_num_units_in_tick))
}

/// Returns sample aspect ratio `(sar_num, sar_den)` if present and non-zero.
pub fn h264_get_aspect_ratio(sps: &H264SequenceParameterSet) -> Option<(u32, u32)> {
    if sps.vui.i_sar_num <= 0 || sps.vui.i_sar_den <= 0 {
        return None;
    }
    Some((sps.vui.i_sar_num as u32, sps.vui.i_sar_den as u32))
}

/// Returns `(chroma_format_idc, bit_depth_luma, bit_depth_chroma)` from an SPS.
#[inline]
pub fn h264_get_chroma_luma(sps: &H264SequenceParameterSet) -> (u8, u8, u8) {
    (
        sps.i_chroma_idc,
        sps.i_bit_depth_luma,
        sps.i_bit_depth_chroma,
    )
}

/// Maps VUI colorimetry fields from an SPS to VLC color enums.
pub fn h264_get_colorimetry(sps: &H264SequenceParameterSet) -> Option<H264Colorimetry> {
    if !sps.vui_parameters_present_flag {
        return None;
    }
    Some(H264Colorimetry {
        primaries: iso_23001_8_cp_to_vlc_primaries(sps.vui.colour.i_colour_primaries),
        transfer: iso_23001_8_tc_to_vlc_xfer(sps.vui.colour.i_transfer_characteristics),
        colorspace: iso_23001_8_mc_to_vlc_coeffs(sps.vui.colour.i_matrix_coefficients),
        full_range: if sps.vui.colour.b_full_range {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        },
    })
}

/// Extracts profile, level, and optional NAL length size from `es_format_t::p_extra`
/// (either `avcC` or Annex B extradata).
pub fn h264_get_profile_level(extra: &[u8]) -> Option<H264ProfileLevel> {
    if extra.len() < 8 {
        return None;
    }

    let mut nal_length_size = None;
    let sps_nal = if extra[0] == 1 && extra.len() >= 12 {
        nal_length_size = Some(1 + (extra[4] & 0x03));
        &extra[8..]
    } else if extra[0] == 0 && extra[1] == 0 {
        if extra[2] == 0 && extra[3] == 1 {
            &extra[4..]
        } else if extra[2] == 1 {
            &extra[3..]
        } else {
            return None;
        }
    } else {
        return None;
    };

    if sps_nal.len() < 4 || (sps_nal[0] & 0x1f) != H264NalUnitType::Sps as u8 {
        return None;
    }

    Some(H264ProfileLevel {
        profile: sps_nal[1],
        level: sps_nal[3],
        nal_length_size,
    })
}

/// Decodes an H.264 SEI recovery point payload.
pub fn h264_decode_sei_recovery_point(bs: &mut BitReader<'_>) -> Option<H264SeiRecoveryPoint> {
    let i_frames = bs.read_ue();
    Some(H264SeiRecoveryPoint { i_frames })
}

/// Decodes an H.264 SEI pic_timing payload using the active SPS VUI parameters.
pub fn h264_decode_sei_pic_timing(
    bs: &mut BitReader<'_>,
    sps: &H264SequenceParameterSet,
) -> Option<H264SeiPicTiming> {
    if !sps.vui_parameters_present_flag {
        return None;
    }

    let mut timing = H264SeiPicTiming::default();
    if sps.vui.b_hrd_parameters_present_flag {
        bs.skip(usize::from(sps.vui.i_cpb_removal_delay_length_minus1) + 1);
        timing.output_delay = bs.read(sps.vui.i_dpb_output_delay_length_minus1 + 1) as u8;
    }

    if sps.vui.b_pic_struct_present_flag {
        timing.pic_struct = bs.read(4) as u8;
    }

    Some(timing)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Minimal High-profile 1920x1080 (cropped from 1920x1088) SPS with VUI SAR 1:1 and 30000/1001 timing:
    // NAL header 0x67, profile=100 (0x64), constraint=0x00, level=41 (0x29), sps_id=0, chroma_idc=1, ...
    const SAMPLE_SPS_1080P: &[u8] = &[
        0x67, 0x64, 0x00, 0x29, 0xac, 0xd9, 0x40, 0x78,
        0x02, 0x27, 0xe5, 0xc0, 0x44, 0x00, 0x00, 0x03,
        0x00, 0x04, 0x00, 0x00, 0x03, 0x00, 0xf0, 0x3c,
        0x60, 0xc6, 0x58,
    ];
    const SAMPLE_PPS: &[u8] = &[0x68, 0xeb, 0xe3, 0xcb, 0x22, 0xc0];

    #[test]
    fn avcc_round_trip_and_annexb_extraction() {
        let frame = h264_NAL_to_avcC(4, &[SAMPLE_SPS_1080P], &[SAMPLE_PPS], &[])
            .expect("NAL_to_avcC should succeed");
        assert!(h264_isavcC(&frame.data));
        assert!(!h264_isavcC(&[0x00, 0x00, 0x00, 0x01, 0x67, 0x64, 0x00]));

        let prof = h264_get_profile_level(&frame.data).expect("profile/level from avcC");
        assert_eq!(prof.profile, PROFILE_H264_HIGH);
        assert_eq!(prof.level, 41);
        assert_eq!(prof.nal_length_size, Some(4));

        let (annexb, nal_len_size) =
            h264_avcC_to_AnnexB_NAL(&frame.data).expect("avcC_to_AnnexB_NAL");
        assert_eq!(nal_len_size, 4);

        let extracted = h264_AnnexB_get_spspps(&annexb).expect("AnnexB_get_spspps");
        assert_eq!(extracted.sps, Some(SAMPLE_SPS_1080P));
        assert_eq!(extracted.pps, Some(SAMPLE_PPS));
        assert_eq!(extracted.ext, None);
    }

    #[test]
    fn avc_to_annexb_in_place_conversion() {
        let mut pkt = vec![
            0x00, 0x00, 0x00, 0x03, 0x65, 0x88, 0x84,
            0x00, 0x00, 0x00, 0x02, 0x01, 0x9e,
        ];
        h264_AVC_to_AnnexB(&mut pkt, 4);
        assert_eq!(
            pkt,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84,
                0x00, 0x00, 0x00, 0x01, 0x01, 0x9e,
            ]
        );
    }

    #[test]
    fn decode_sps_pps_and_query_helpers() {
        assert_eq!(h264_get_xps_id(SAMPLE_SPS_1080P), Some(0));
        assert_eq!(h264_get_xps_id(SAMPLE_PPS), Some(0));

        let sps = h264_decode_sps(SAMPLE_SPS_1080P, true).expect("decode SPS");
        assert_eq!(h264_get_sps_id(&sps), 0);
        assert_eq!(h264_get_sps_profile_tier_level(&sps), (PROFILE_H264_HIGH, 41));
        assert_eq!(h264_get_chroma_luma(&sps), (1, 8, 8));
        assert!(h264_is_frames_only(&sps));
        assert!(!h264_using_adaptive_frames(&sps));
        assert_eq!(h264_get_max_frame_num(&sps), 16);

        let size = h264_get_picture_size(&sps).expect("picture size");
        assert_eq!(size.w, 1920);
        assert_eq!(size.h, 1088);
        assert_eq!(size.vw, 1920);
        assert_eq!(size.vh, 1080);

        let dpb = h264_get_dpb_values(&sps);
        assert_eq!(dpb, (2, 4));
        assert_eq!(h264_get_frame_rate(&sps), Some((60, 1)));
        assert_eq!(h264_get_aspect_ratio(&sps), Some((1, 1)));

        let mut sps_no_restrict = sps.clone();
        sps_no_restrict.vui.b_bitstream_restriction_flag = 0;
        assert_eq!(h264_get_dpb_values(&sps_no_restrict), (4, 4));

        let pps = h264_decode_pps(SAMPLE_PPS, true).expect("decode PPS");
        assert_eq!(h264_get_pps_sps_id(&pps), 0);
        assert_eq!(pps.num_ref_idx_l01_default_active_minus1, [2, 0]);
        assert_eq!(pps.weighted_pred_flag, 1);
        assert_eq!(pps.weighted_bipred_idc, 2);
    }

    #[test]
    fn sei_and_colorimetry_helpers() {
        // SEI recovery point ue=5 (0b00110) => 5 frames
        let mut bs = BitReader::new(&[0x30], false);
        let reco = h264_decode_sei_recovery_point(&mut bs).unwrap();
        assert_eq!(reco.i_frames, 5);

        let mut sps = H264SequenceParameterSet::default();
        sps.vui_parameters_present_flag = true;
        sps.vui.colour.i_colour_primaries = 1; // BT.709
        sps.vui.colour.i_transfer_characteristics = 16; // ST.2084
        sps.vui.colour.i_matrix_coefficients = 9; // BT.2020 NCL
        sps.vui.colour.b_full_range = true;

        let col = h264_get_colorimetry(&sps).unwrap();
        assert_eq!(col.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(col.transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(col.colorspace, VideoColorSpace::Bt2020);
        assert_eq!(col.full_range, VideoColorRange::Full);
    }
}
