//! Pure-Rust port of `videolan/vlc` `modules/packetizer/h264_nal.h`.
//!
//! Upstream provenance:
//! - File: `modules/packetizer/h264_nal.h`
//! - Copyright © 2010-2014 VideoLAN (Jean-Baptiste Kempf <jb@videolan.org>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines H.264 profile constants, parameter-set ID limits, NAL unit types,
//! parsed SPS/PPS/SPS-extension/SEI structures, inline NAL header inspection,
//! and the safe Rust trait contract corresponding to the `h264_nal.h` C API.

use std::convert::TryFrom;

use crate::prelude::*;

// H.264 / MPEG-4 AVC profile constants (`PROFILE_H264_*`).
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

// Parameter set ID bounds and table capacities.
pub const H264_SPS_ID_MAX: u8 = 31;
pub const H264_PPS_ID_MAX: u8 = 255;
pub const H264_SPSEXT_ID_MAX: u8 = H264_SPS_ID_MAX;
pub const H264_MAX_NUM_SPS: usize = H264_SPS_ID_MAX as usize + 1;
pub const H264_MAX_NUM_PPS: usize = H264_PPS_ID_MAX as usize + 1;
pub const H264_MAX_NUM_SPSEXT: usize = H264_SPSEXT_ID_MAX as usize + 1;

/// Minimum byte length of an `AVCDecoderConfigurationRecord` (`avcC`).
pub const H264_MIN_AVCC_SIZE: usize = 7;

/// H.264 NAL unit types (`enum h264_nal_unit_type_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum H264NalUnitType {
    #[default]
    Unknown = 0,
    Slice = 1,
    SliceDpa = 2,
    SliceDpb = 3,
    SliceDpc = 4,
    /// IDR picture slice (`nal_ref_idc != 0`).
    SliceIdr = 5,
    /// Supplemental enhancement information (`nal_ref_idc == 0`).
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
    /// Converts a 5-bit NAL unit type code (`0..=23`) to [`H264NalUnitType`].
    /// Returns [`None`] for unspecified/out-of-range codes (`24..=255`).
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::Slice),
            2 => Some(Self::SliceDpa),
            3 => Some(Self::SliceDpb),
            4 => Some(Self::SliceDpc),
            5 => Some(Self::SliceIdr),
            6 => Some(Self::Sei),
            7 => Some(Self::Sps),
            8 => Some(Self::Pps),
            9 => Some(Self::AuDelimiter),
            10 => Some(Self::EndOfSeq),
            11 => Some(Self::EndOfStream),
            12 => Some(Self::FillerData),
            13 => Some(Self::SpsExt),
            14 => Some(Self::Prefix),
            15 => Some(Self::SubsetSps),
            16 => Some(Self::DepthPs),
            17 => Some(Self::Reserved17),
            18 => Some(Self::Reserved18),
            19 => Some(Self::SliceWp),
            20 => Some(Self::SliceExt),
            21 => Some(Self::Slice3dExt),
            22 => Some(Self::Reserved22),
            23 => Some(Self::Reserved23),
            _ => None,
        }
    }

    /// Extracts the NAL unit type from a NAL header byte (`header & 0x1f`).
    /// Unspecified codes (`24..=31`) map to [`H264NalUnitType::Unknown`].
    pub const fn from_nal_header(header_byte: u8) -> Self {
        match Self::from_u8(header_byte & 0x1f) {
            Some(kind) => kind,
            None => Self::Unknown,
        }
    }
}

impl TryFrom<u8> for H264NalUnitType {
    type Error = VlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::from_u8(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown H.264 NAL unit type: {value}")))
    }
}

/// Inline equivalent of `h264_getNALType(const uint8_t *p)`.
#[inline]
pub const fn h264_get_nal_type(nal_header_byte: u8) -> H264NalUnitType {
    H264NalUnitType::from_nal_header(nal_header_byte)
}

/// Frame cropping offsets in an H.264 Sequence Parameter Set.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264FrameCrop {
    pub left_offset: u32,
    pub right_offset: u32,
    pub top_offset: u32,
    pub bottom_offset: u32,
}

/// VUI colour description parameters in an H.264 Sequence Parameter Set.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264VuiColour {
    pub b_full_range: bool,
    pub i_colour_primaries: u8,
    pub i_transfer_characteristics: u8,
    pub i_matrix_coefficients: u8,
}

/// Video Usability Information (VUI) block in an H.264 Sequence Parameter Set.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264VuiParameters {
    pub i_sar_num: i32,
    pub i_sar_den: i32,
    pub colour: H264VuiColour,
    pub b_timing_info_present_flag: bool,
    pub i_num_units_in_tick: u32,
    pub i_time_scale: u32,
    pub b_fixed_frame_rate: bool,
    pub b_pic_struct_present_flag: bool,
    /// `CpbDpbDelaysPresentFlag`.
    pub b_hrd_parameters_present_flag: bool,
    pub i_cpb_removal_delay_length_minus1: u8,
    pub i_dpb_output_delay_length_minus1: u8,
    // Bitstream restrictions
    pub b_bitstream_restriction_flag: u8,
    pub i_max_num_reorder_frames: u8,
    pub i_max_dec_frame_buffering: u8,
}

/// Parsed H.264 Sequence Parameter Set (`h264_sequence_parameter_set_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct H264SequenceParameterSet {
    pub i_id: u8,
    pub i_profile: u8,
    pub i_level: u8,
    pub i_constraint_set_flags: u8,
    // According to avcC, 3 bits max for those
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
    pub vui: H264VuiParameters,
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
            vui: H264VuiParameters::default(),
        }
    }
}

impl H264SequenceParameterSet {
    /// Returns the SPS identifier (`h264_get_sps_id`).
    #[inline]
    pub const fn sps_id(&self) -> u8 {
        self.i_id
    }

    /// Returns whether only progressive frame macroblocks are coded (`h264_is_frames_only`).
    #[inline]
    pub const fn is_frames_only(&self) -> bool {
        self.frame_mbs_only_flag != 0
    }

    /// Returns whether macroblock-level adaptive frame-field coding is enabled
    /// (`h264_using_adaptive_frames`).
    #[inline]
    pub const fn using_adaptive_frames(&self) -> bool {
        self.mb_adaptive_frame_field_flag != 0
    }

    /// Returns `1 << i_log2_max_frame_num`, or [`None`] if the shift overflows `u32`
    /// (`h264_get_max_frame_num`).
    #[inline]
    pub const fn max_frame_num(&self) -> Option<u32> {
        1u32.checked_shl(self.i_log2_max_frame_num)
    }

    /// Returns `(i_profile, i_level)` (`h264_get_sps_profile_tier_level`).
    #[inline]
    pub const fn profile_tier_level(&self) -> (u8, u8) {
        (self.i_profile, self.i_level)
    }

    /// Returns `(i_chroma_idc, i_bit_depth_luma, i_bit_depth_chroma)`
    /// (`h264_get_chroma_luma`).
    #[inline]
    pub const fn chroma_luma(&self) -> (u8, u8, u8) {
        (self.i_chroma_idc, self.i_bit_depth_luma, self.i_bit_depth_chroma)
    }
}

/// Parsed H.264 Picture Parameter Set (`h264_picture_parameter_set_t`).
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

impl H264PictureParameterSet {
    /// Returns the PPS identifier (`i_id`).
    #[inline]
    pub const fn pps_id(&self) -> u8 {
        self.i_id
    }

    /// Returns the referenced SPS identifier (`h264_get_pps_sps_id`).
    #[inline]
    pub const fn sps_id(&self) -> u8 {
        self.i_sps_id
    }
}

/// Parsed H.264 Sequence Parameter Set Extension (`h264_sequence_parameter_set_extension_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264SequenceParameterSetExtension {
    pub i_sps_id: u8,
}

/// Parsed H.264 SEI recovery point (`h264_sei_recovery_point_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264SeiRecoveryPoint {
    pub i_frames: u32,
}

/// Slices to the first SPS, PPS, and SPS-extension NAL units extracted from an Annex B buffer.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264AnnexBSpsPps<'a> {
    pub sps: Option<&'a [u8]>,
    pub pps: Option<&'a [u8]>,
    pub ext: Option<&'a [u8]>,
}

/// Result of converting an `avcC` configuration record into Annex B NAL units.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct H264AvcCAnnexBResult {
    pub annex_b: Vec<u8>,
    pub nal_length_size: u8,
}

/// Decoded picture buffer sizing values extracted from an SPS.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264DpbValues {
    pub max_num_reorder: u8,
    pub max_dec_buffering: u8,
}

/// Picture crop origin, coded dimensions, and visible dimensions derived from an SPS.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264PictureSize {
    pub ox: u32,
    pub oy: u32,
    pub w: u32,
    pub h: u32,
    pub vw: u32,
    pub vh: u32,
}

/// Colorimetry metadata mapped from H.264 VUI fields.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264Colorimetry {
    pub primaries: u8,
    pub transfer: u8,
    pub colorspace: u8,
    pub full_range: bool,
}

/// Profile, level, and AVC NAL length size extracted from an `avcC` extradata buffer.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264ProfileLevel {
    pub profile: u8,
    pub level: u8,
    pub nal_length_size: u8,
}

/// API contract declared in `modules/packetizer/h264_nal.h`.
///
/// Mirrors every C function prototype exported by the header using safe Rust
/// slices, structs, and `crate::prelude::*` types (`VlcFrame`, `VlcRational`).
pub trait H264NalDecoder {
    /// Extracts the SPS/PPS/SPS-extension ID from a raw NAL buffer (`h264_get_xps_id`).
    fn get_xps_id(&self, nal_buf: &[u8]) -> Option<u8>;

    /// Decodes a Sequence Parameter Set NAL unit (`h264_decode_sps`).
    fn decode_sps(&self, nal_buf: &[u8], annex_b: bool) -> Option<H264SequenceParameterSet>;

    /// Decodes a Picture Parameter Set NAL unit (`h264_decode_pps`).
    fn decode_pps(&self, nal_buf: &[u8], annex_b: bool) -> Option<H264PictureParameterSet>;

    /// Decodes an SPS extension NAL unit (`h264_decode_sps_extension`).
    fn decode_sps_extension(
        &self,
        nal_buf: &[u8],
        annex_b: bool,
    ) -> Option<H264SequenceParameterSetExtension>;

    /// Checks whether a buffer looks like a valid `AVCDecoderConfigurationRecord` (`h264_isavcC`).
    fn is_avcc(&self, buf: &[u8]) -> bool;

    /// Converts AVC sample-format NAL units in-place to Annex B (`h264_AVC_to_AnnexB`).
    fn avc_to_annex_b(&self, buf: &mut [u8], nal_length_size: u8);

    /// Finds the first SPS/PPS/extension NAL units in an Annex B buffer (`h264_AnnexB_get_spspps`).
    fn annex_b_get_spspps<'a>(&self, buf: &'a [u8]) -> Option<H264AnnexBSpsPps<'a>>;

    /// Builds an `AVCDecoderConfigurationRecord` packet from unprefixed NALs (`h264_NAL_to_avcC`).
    fn nal_to_avcc(
        &self,
        nal_length_size: u8,
        sps_list: &[&[u8]],
        pps_list: &[&[u8]],
        sps_ext_list: &[&[u8]],
    ) -> Option<VlcFrame>;

    /// Converts an `AVCDecoderConfigurationRecord` into Annex B parameter-set NALs
    /// (`h264_avcC_to_AnnexB_NAL`).
    fn avcc_to_annex_b_nal(&self, buf: &[u8]) -> Option<H264AvcCAnnexBResult>;

    /// Computes DPB reorder and buffering limits from an SPS (`h264_get_dpb_values`).
    fn get_dpb_values(&self, sps: &H264SequenceParameterSet) -> Option<H264DpbValues>;

    /// Computes `MaxFrameNum` from an SPS (`h264_get_max_frame_num`).
    fn get_max_frame_num(&self, sps: &H264SequenceParameterSet) -> u32;

    /// Returns whether the SPS indicates frame-only coding (`h264_is_frames_only`).
    fn is_frames_only(&self, sps: &H264SequenceParameterSet) -> bool;

    /// Returns whether MBAFF is active in the SPS (`h264_using_adaptive_frames`).
    fn using_adaptive_frames(&self, sps: &H264SequenceParameterSet) -> bool;

    /// Reads `(profile, level)` from an SPS (`h264_get_sps_profile_tier_level`).
    fn get_sps_profile_tier_level(&self, sps: &H264SequenceParameterSet) -> Option<(u8, u8)>;

    /// Computes crop offsets and coded/visible dimensions (`h264_get_picture_size`).
    fn get_picture_size(&self, sps: &H264SequenceParameterSet) -> Option<H264PictureSize>;

    /// Extracts frame rate from VUI timing info (`h264_get_frame_rate`).
    fn get_frame_rate(&self, sps: &H264SequenceParameterSet) -> Option<VlcRational>;

    /// Extracts sample aspect ratio from VUI (`h264_get_aspect_ratio`).
    fn get_aspect_ratio(&self, sps: &H264SequenceParameterSet) -> Option<VlcRational>;

    /// Extracts chroma format IDC and luma/chroma bit depths (`h264_get_chroma_luma`).
    fn get_chroma_luma(&self, sps: &H264SequenceParameterSet) -> Option<(u8, u8, u8)>;

    /// Extracts mapped colorimetry fields from VUI (`h264_get_colorimetry`).
    fn get_colorimetry(&self, sps: &H264SequenceParameterSet) -> Option<H264Colorimetry>;

    /// Reads profile, level, and NAL length size from decoder configuration extradata
    /// (`h264_get_profile_level`).
    fn get_profile_level(&self, extradata: &[u8]) -> Option<H264ProfileLevel>;

    /// Decodes a recovery point SEI payload from bitstream bytes (`h264_decode_sei_recovery_point`).
    fn decode_sei_recovery_point(&self, bit_data: &[u8]) -> Option<H264SeiRecoveryPoint>;

    /// Decodes picture timing SEI (`pic_struct`, `ct_type`) using the active SPS
    /// (`h264_decode_sei_pic_timing`).
    fn decode_sei_pic_timing(
        &self,
        bit_data: &[u8],
        sps: &H264SequenceParameterSet,
    ) -> Option<(u8, u8)>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_and_limit_constants() {
        assert_eq!(PROFILE_H264_BASELINE, 66);
        assert_eq!(PROFILE_H264_MAIN, 77);
        assert_eq!(PROFILE_H264_HIGH, 100);
        assert_eq!(PROFILE_H264_HIGH_444_PREDICTIVE, 244);
        assert_eq!(H264_SPS_ID_MAX, 31);
        assert_eq!(H264_PPS_ID_MAX, 255);
        assert_eq!(H264_SPSEXT_ID_MAX, 31);
        assert_eq!(H264_MAX_NUM_SPS, 32);
        assert_eq!(H264_MAX_NUM_PPS, 256);
        assert_eq!(H264_MAX_NUM_SPSEXT, 32);
        assert_eq!(H264_MIN_AVCC_SIZE, 7);
    }

    #[test]
    fn test_nal_type_extraction() {
        assert_eq!(h264_get_nal_type(0x67), H264NalUnitType::Sps);
        assert_eq!(h264_get_nal_type(0x68), H264NalUnitType::Pps);
        assert_eq!(h264_get_nal_type(0x65), H264NalUnitType::SliceIdr);
        assert_eq!(h264_get_nal_type(0x06), H264NalUnitType::Sei);
        assert_eq!(h264_get_nal_type(0x09), H264NalUnitType::AuDelimiter);
        // Unspecified 5-bit values (24..=31) fall back to Unknown in header helper,
        // while TryFrom<u8> rejects them cleanly.
        assert_eq!(h264_get_nal_type(0x1f), H264NalUnitType::Unknown);
        assert!(H264NalUnitType::try_from(31).is_err());
        assert_eq!(H264NalUnitType::try_from(15), Ok(H264NalUnitType::SubsetSps));
    }

    #[test]
    fn test_sps_and_pps_helpers() {
        let sps = H264SequenceParameterSet {
            i_id: 3,
            i_profile: PROFILE_H264_HIGH,
            i_level: 41,
            i_chroma_idc: 1,
            i_bit_depth_luma: 8,
            i_bit_depth_chroma: 8,
            frame_mbs_only_flag: 1,
            mb_adaptive_frame_field_flag: 0,
            i_log2_max_frame_num: 4,
            ..Default::default()
        };
        assert_eq!(sps.sps_id(), 3);
        assert!(sps.is_frames_only());
        assert!(!sps.using_adaptive_frames());
        assert_eq!(sps.max_frame_num(), Some(16));
        assert_eq!(sps.profile_tier_level(), (PROFILE_H264_HIGH, 41));
        assert_eq!(sps.chroma_luma(), (1, 8, 8));

        let pps = H264PictureParameterSet {
            i_id: 1,
            i_sps_id: 3,
            ..Default::default()
        };
        assert_eq!(pps.pps_id(), 1);
        assert_eq!(pps.sps_id(), 3);
    }

    #[test]
    fn test_sps_max_frame_num_overflow_guard() {
        let sps = H264SequenceParameterSet {
            i_log2_max_frame_num: 32,
            ..Default::default()
        };
        assert_eq!(sps.max_frame_num(), None);
        assert_eq!(sps.offset_for_ref_frame.len(), 255);
    }
}
