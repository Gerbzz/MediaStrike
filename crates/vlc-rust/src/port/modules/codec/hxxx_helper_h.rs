//! Pure-Rust port of `videolan/vlc` `modules/codec/hxxx_helper.h`.
//!
//! AnnexB / avcC / hvcC helper for H.264 and HEVC decoders: manages parsed
//! parameter sets (VPS/SPS/PPS/SPSEXT), SEI accumulation, AnnexB <-> xvcC
//! framing conversion, extradata generation, and active picture geometry, SAR,
//! profile/level, chroma/bit-depth, and colorimetry queries.
//!
//! Upstream provenance:
//! - Original file: `modules/codec/hxxx_helper.h` (Copyright (C) 2017 VLC authors and VideoLAN)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) /
//!   GNU General Public License v2.0 or later (`GPL-2.0-or-later`).

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Maximum number of SEI NAL units retained per HEVC access unit (`HXXX_HELPER_SEI_COUNT`).
pub const HXXX_HELPER_SEI_COUNT: usize = 16;

/// H.264 codec FourCC (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// HEVC/H.265 codec FourCC (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");

/// Maximum H.264 SPS identifier (`H264_SPS_ID_MAX`).
pub const H264_SPS_ID_MAX: usize = 31;
/// Maximum H.264 PPS identifier (`H264_PPS_ID_MAX`).
pub const H264_PPS_ID_MAX: usize = 255;
/// Maximum H.264 SPS extension identifier (`H264_SPSEXT_ID_MAX`).
pub const H264_SPSEXT_ID_MAX: usize = H264_SPS_ID_MAX;
/// Number of H.264 SPS slots (`H264_MAX_NUM_SPS`).
pub const H264_MAX_NUM_SPS: usize = H264_SPS_ID_MAX + 1;
/// Number of H.264 PPS slots (`H264_MAX_NUM_PPS`).
pub const H264_MAX_NUM_PPS: usize = H264_PPS_ID_MAX + 1;
/// Number of H.264 SPS extension slots (`H264_MAX_NUM_SPSEXT`).
pub const H264_MAX_NUM_SPSEXT: usize = H264_SPSEXT_ID_MAX + 1;
/// Minimum valid `avcC` configuration record size (`H264_MIN_AVCC_SIZE`).
pub const H264_MIN_AVCC_SIZE: usize = 7;

/// Maximum HEVC VPS identifier (`HEVC_VPS_ID_MAX`).
pub const HEVC_VPS_ID_MAX: usize = 15;
/// Maximum HEVC SPS identifier (`HEVC_SPS_ID_MAX`).
pub const HEVC_SPS_ID_MAX: usize = 15;
/// Maximum HEVC PPS identifier (`HEVC_PPS_ID_MAX`).
pub const HEVC_PPS_ID_MAX: usize = 63;
/// Number of HEVC VPS slots (`HEVC_MAX_NUM_VPS`).
pub const HEVC_MAX_NUM_VPS: usize = HEVC_VPS_ID_MAX + 1;
/// Number of HEVC SPS slots (`HEVC_MAX_NUM_SPS`).
pub const HEVC_MAX_NUM_SPS: usize = HEVC_SPS_ID_MAX + 1;
/// Number of HEVC PPS slots (`HEVC_MAX_NUM_PPS`).
pub const HEVC_MAX_NUM_PPS: usize = HEVC_PPS_ID_MAX + 1;
/// Minimum valid `hvcC` configuration record size (`HEVC_MIN_HVCC_SIZE`).
pub const HEVC_MIN_HVCC_SIZE: usize = 23;

/// Standard 4-byte Annex B start code (`\x00\x00\x00\x01`).
pub const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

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

#[allow(non_camel_case_types)]
pub type video_color_primaries_t = VideoColorPrimaries;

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

#[allow(non_camel_case_types)]
pub type video_transfer_func_t = VideoTransferFunc;

/// Video YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

#[allow(non_camel_case_types)]
pub type video_color_space_t = VideoColorSpace;

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

#[allow(non_camel_case_types)]
pub type video_color_range_t = VideoColorRange;

/// Decoded picture dimensions and visible crop rectangle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxxxPictureSize {
    pub ox: u32,
    pub oy: u32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

/// Decoded VUI colorimetry attributes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxxxColorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub colorspace: VideoColorSpace,
    pub full_range: VideoColorRange,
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
    SliceWp = 19,
    SliceExt = 20,
    Slice3dExt = 21,
}

impl H264NalUnitType {
    /// Parses the 5-bit H.264 NAL unit type from the first NAL byte.
    pub const fn from_nal_header(b0: u8) -> u8 {
        b0 & 0x1F
    }
}

/// HEVC NAL unit types (`enum hevc_nal_unit_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum HevcNalUnitType {
    TrailN = 0,
    TrailR = 1,
    TsaN = 2,
    TsaR = 3,
    StsaN = 4,
    StsaR = 5,
    RadlN = 6,
    RadlR = 7,
    RaslN = 8,
    RaslR = 9,
    BlaWLp = 16,
    BlaWRadl = 17,
    BlaNLp = 18,
    IdrWRadl = 19,
    IdrNLp = 20,
    Cra = 21,
    IrapVcl22 = 22,
    IrapVcl23 = 23,
    Vps = 32,
    Sps = 33,
    Pps = 34,
    Aud = 35,
    Eos = 36,
    Eob = 37,
    Fd = 38,
    PrefSei = 39,
    SuffSei = 40,
}

impl HevcNalUnitType {
    /// Extracts the 6-bit HEVC NAL unit type (`(p[0] & 0x7E) >> 1`).
    pub const fn from_nal_header(b0: u8) -> u8 {
        (b0 & 0x7E) >> 1
    }

    /// Extracts the 6-bit HEVC `nuh_layer_id` from a 2-byte NAL header.
    pub const fn layer_id(b0: u8, b1: u8) -> u8 {
        ((b0 & 0x01) << 5) | (b1 >> 3)
    }
}

/// Frame crop offsets from SPS.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxxxFrameCrop {
    pub left_offset: u32,
    pub right_offset: u32,
    pub top_offset: u32,
    pub bottom_offset: u32,
}

/// VUI colour description parsed from H.264/HEVC SPS.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxxxVuiColour {
    pub video_signal_type_present_flag: bool,
    pub full_range: bool,
    pub colour_description_present_flag: bool,
    pub colour_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coefficients: u8,
}

/// Parsed H.264 Sequence Parameter Set (`h264_sequence_parameter_set_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct H264SequenceParameterSet {
    pub id: u8,
    pub profile: u8,
    pub level: u8,
    pub constraint_set_flags: u8,
    pub chroma_idc: u8,
    pub bit_depth_luma: u8,
    pub bit_depth_chroma: u8,
    pub separate_colour_planes_flag: bool,
    pub pic_width_in_mbs_minus1: u32,
    pub pic_height_in_map_units_minus1: u32,
    pub frame_crop: HxxxFrameCrop,
    pub frame_mbs_only_flag: bool,
    pub mb_adaptive_frame_field_flag: bool,
    pub vui_parameters_present_flag: bool,
    pub sar_num: i32,
    pub sar_den: i32,
    pub colour: HxxxVuiColour,
}

#[allow(non_camel_case_types)]
pub type h264_sequence_parameter_set_t = H264SequenceParameterSet;

impl Default for H264SequenceParameterSet {
    fn default() -> Self {
        Self {
            id: 0,
            profile: 0,
            level: 0,
            constraint_set_flags: 0,
            chroma_idc: 1,
            bit_depth_luma: 8,
            bit_depth_chroma: 8,
            separate_colour_planes_flag: false,
            pic_width_in_mbs_minus1: 0,
            pic_height_in_map_units_minus1: 0,
            frame_crop: HxxxFrameCrop::default(),
            frame_mbs_only_flag: true,
            mb_adaptive_frame_field_flag: false,
            vui_parameters_present_flag: false,
            sar_num: 1,
            sar_den: 1,
            colour: HxxxVuiColour::default(),
        }
    }
}

/// Parsed H.264 Picture Parameter Set (`h264_picture_parameter_set_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264PictureParameterSet {
    pub id: u8,
    pub sps_id: u8,
}

#[allow(non_camel_case_types)]
pub type h264_picture_parameter_set_t = H264PictureParameterSet;

/// Parsed H.264 Sequence Parameter Set Extension (`h264_sequence_parameter_set_extension_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264SequenceParameterSetExtension {
    pub sps_id: u8,
}

#[allow(non_camel_case_types)]
pub type h264_sequence_parameter_set_extension_t = H264SequenceParameterSetExtension;

/// Parsed HEVC Video Parameter Set (`hevc_video_parameter_set_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HevcVideoParameterSet {
    pub id: u8,
}

#[allow(non_camel_case_types)]
pub type hevc_video_parameter_set_t = HevcVideoParameterSet;

/// Parsed HEVC Sequence Parameter Set (`hevc_sequence_parameter_set_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HevcSequenceParameterSet {
    pub id: u8,
    pub vps_id: u8,
    pub general_profile_space: u8,
    pub general_tier_flag: bool,
    pub profile_idc: u8,
    pub general_profile_compatibility_flags: [u8; 4],
    pub general_constraint_indicator_flags: [u8; 6],
    pub level_idc: u8,
    pub chroma_format_idc: u8,
    pub separate_colour_plane_flag: bool,
    pub pic_width_in_luma_samples: u32,
    pub pic_height_in_luma_samples: u32,
    pub conformance_window: HxxxFrameCrop,
    pub bit_depth_luma: u8,
    pub bit_depth_chroma: u8,
    pub vui_parameters_present_flag: bool,
    pub sar_num: i32,
    pub sar_den: i32,
    pub colour: HxxxVuiColour,
}

#[allow(non_camel_case_types)]
pub type hevc_sequence_parameter_set_t = HevcSequenceParameterSet;

impl Default for HevcSequenceParameterSet {
    fn default() -> Self {
        Self {
            id: 0,
            vps_id: 0,
            general_profile_space: 0,
            general_tier_flag: false,
            profile_idc: 0,
            general_profile_compatibility_flags: [0; 4],
            general_constraint_indicator_flags: [0; 6],
            level_idc: 0,
            chroma_format_idc: 1,
            separate_colour_plane_flag: false,
            pic_width_in_luma_samples: 0,
            pic_height_in_luma_samples: 0,
            conformance_window: HxxxFrameCrop::default(),
            bit_depth_luma: 8,
            bit_depth_chroma: 8,
            vui_parameters_present_flag: false,
            sar_num: 1,
            sar_den: 1,
            colour: HxxxVuiColour::default(),
        }
    }
}

/// Parsed HEVC Picture Parameter Set (`hevc_picture_parameter_set_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HevcPictureParameterSet {
    pub id: u8,
    pub sps_id: u8,
}

#[allow(non_camel_case_types)]
pub type hevc_picture_parameter_set_t = HevcPictureParameterSet;

/// Safe Rust representation of the C `union` inside `struct hxxx_helper_nal`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum HxxxHelperNalData {
    #[default]
    None,
    H264Sps(H264SequenceParameterSet),
    H264Pps(H264PictureParameterSet),
    H264SpsExt(H264SequenceParameterSetExtension),
    HevcVps(HevcVideoParameterSet),
    HevcSps(HevcSequenceParameterSet),
    HevcPps(HevcPictureParameterSet),
}

/// Stored NAL unit buffer and decoded parameter-set payload (`struct hxxx_helper_nal`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HxxxHelperNal {
    pub b: Option<VlcFrame>,
    pub xps: HxxxHelperNalData,
}

#[allow(non_camel_case_types)]
pub type hxxx_helper_nal = HxxxHelperNal;

impl HxxxHelperNal {
    fn clear(&mut self) {
        self.b = None;
        self.xps = HxxxHelperNalData::None;
    }

    fn set_buffer(&mut self, nal: &[u8]) {
        match &mut self.b {
            Some(frame) => {
                frame.data.clear();
                frame.data.extend_from_slice(nal);
            }
            slot => {
                *slot = Some(VlcFrame::new(nal.to_vec()));
            }
        }
    }
}

/// H.264 parameter-set state inside [`HxxxHelper`].
#[derive(Debug, Clone, PartialEq)]
pub struct HxxxHelperH264 {
    pub sps_list: Vec<HxxxHelperNal>,
    pub pps_list: Vec<HxxxHelperNal>,
    pub spsext_list: Vec<HxxxHelperNal>,
    pub i_current_sps: u8,
    pub i_sps_count: u8,
    pub i_pps_count: u8,
    pub i_spsext_count: u8,
}

impl Default for HxxxHelperH264 {
    fn default() -> Self {
        Self::new()
    }
}

impl HxxxHelperH264 {
    pub fn new() -> Self {
        Self {
            sps_list: vec![HxxxHelperNal::default(); H264_MAX_NUM_SPS],
            pps_list: vec![HxxxHelperNal::default(); H264_MAX_NUM_PPS],
            spsext_list: vec![HxxxHelperNal::default(); H264_MAX_NUM_SPSEXT],
            i_current_sps: 0,
            i_sps_count: 0,
            i_pps_count: 0,
            i_spsext_count: 0,
        }
    }

    pub fn clear(&mut self) {
        for slot in &mut self.sps_list {
            slot.clear();
        }
        for slot in &mut self.pps_list {
            slot.clear();
        }
        for slot in &mut self.spsext_list {
            slot.clear();
        }
        self.i_current_sps = 0;
        self.i_sps_count = 0;
        self.i_pps_count = 0;
        self.i_spsext_count = 0;
    }

    fn current_sps(&self) -> Option<&HxxxHelperNal> {
        if self.i_sps_count == 0 {
            return None;
        }
        let slot = self.sps_list.get(self.i_current_sps as usize)?;
        if slot.b.is_some() {
            Some(slot)
        } else {
            None
        }
    }
}

/// HEVC parameter-set and SEI state inside [`HxxxHelper`].
#[derive(Debug, Clone, PartialEq)]
pub struct HxxxHelperHevc {
    pub sps_list: Vec<HxxxHelperNal>,
    pub pps_list: Vec<HxxxHelperNal>,
    pub vps_list: Vec<HxxxHelperNal>,
    pub sei_list: Vec<HxxxHelperNal>,
    pub i_current_sps: u8,
    pub i_current_vps: u8,
    pub i_sps_count: u8,
    pub i_pps_count: u8,
    pub i_vps_count: u8,
    pub i_sei_count: u8,
    pub i_previous_nal_type: u8,
}

impl Default for HxxxHelperHevc {
    fn default() -> Self {
        Self::new()
    }
}

impl HxxxHelperHevc {
    pub fn new() -> Self {
        Self {
            sps_list: vec![HxxxHelperNal::default(); HEVC_MAX_NUM_SPS],
            pps_list: vec![HxxxHelperNal::default(); HEVC_MAX_NUM_PPS],
            vps_list: vec![HxxxHelperNal::default(); HEVC_MAX_NUM_VPS],
            sei_list: vec![HxxxHelperNal::default(); HXXX_HELPER_SEI_COUNT],
            i_current_sps: 0,
            i_current_vps: 0,
            i_sps_count: 0,
            i_pps_count: 0,
            i_vps_count: 0,
            i_sei_count: 0,
            i_previous_nal_type: 0,
        }
    }

    pub fn clear_sei(&mut self) {
        for slot in self.sei_list.iter_mut().take(self.i_sei_count as usize) {
            slot.clear();
        }
        self.i_sei_count = 0;
    }

    pub fn clear(&mut self) {
        for slot in &mut self.vps_list {
            slot.clear();
        }
        for slot in &mut self.sps_list {
            slot.clear();
        }
        for slot in &mut self.pps_list {
            slot.clear();
        }
        self.clear_sei();
        self.i_current_sps = 0;
        self.i_current_vps = 0;
        self.i_sps_count = 0;
        self.i_pps_count = 0;
        self.i_vps_count = 0;
        self.i_previous_nal_type = 0;
    }

    fn current_sps(&self) -> Option<&HevcSequenceParameterSet> {
        let slot = self.sps_list.get(self.i_current_sps as usize)?;
        match &slot.xps {
            HxxxHelperNalData::HevcSps(sps) => Some(sps),
            _ => None,
        }
    }
}

/// Codec-specific parameter-set state (`union { h264; hevc; }`).
#[derive(Debug, Clone, PartialEq)]
pub enum HxxxHelperCodecState {
    H264(HxxxHelperH264),
    Hevc(HxxxHelperHevc),
}

/// AnnexB / avcC / hvcC stateful helper (`struct hxxx_helper`).
#[derive(Debug, Clone, PartialEq)]
pub struct HxxxHelper {
    pub i_codec: VlcFourcc,
    pub i_input_nal_length_size: u8,
    pub i_output_nal_length_size: u8,
    pub i_config_version_prev: u8,
    pub i_config_version: u8,
    pub state: HxxxHelperCodecState,
}

#[allow(non_camel_case_types)]
pub type hxxx_helper = HxxxHelper;

impl fmt::Display for HxxxHelper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "HxxxHelper(codec={}, in_len={}, out_len={}, cfg_ver={})",
            self.i_codec,
            self.i_input_nal_length_size,
            self.i_output_nal_length_size,
            self.i_config_version
        )
    }
}

#[inline]
const fn nal_length_valid(nal_length_size: u8) -> bool {
    nal_length_size == 1 || nal_length_size == 2 || nal_length_size == 4
}

impl HxxxHelper {
    /// Initializes a new [`HxxxHelper`] (`hxxx_helper_init`).
    ///
    /// - `input_length_size`: xvcC NAL length prefix size (`1`, `2`, `4`) or `0` for Annex B.
    /// - `output_length_size`: xvcC NAL length prefix size (`1`, `2`, `4`) or `0` for Annex B.
    ///
    /// If both `input_length_size` and `output_length_size` are non-zero, `output_length_size`
    /// is normalized to `input_length_size` (matching upstream prefix conversion rules).
    pub fn new(
        codec: VlcFourcc,
        input_length_size: u8,
        mut output_length_size: u8,
    ) -> VlcResult<Self> {
        if input_length_size != 0 && output_length_size != 0 {
            output_length_size = input_length_size;
        }
        let state = if codec == VLC_CODEC_H264 {
            HxxxHelperCodecState::H264(HxxxHelperH264::new())
        } else if codec == VLC_CODEC_HEVC {
            HxxxHelperCodecState::Hevc(HxxxHelperHevc::new())
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {codec} for hxxx_helper"
            )));
        };

        Ok(Self {
            i_codec: codec,
            i_input_nal_length_size: input_length_size,
            i_output_nal_length_size: output_length_size,
            i_config_version_prev: 0,
            i_config_version: 0,
            state,
        })
    }

    /// Releases all stored NALs and resets internal parameter-set state (`hxxx_helper_clean`).
    pub fn clean(&mut self) {
        match &mut self.state {
            HxxxHelperCodecState::H264(h) => h.clear(),
            HxxxHelperCodecState::Hevc(h) => h.clear(),
        }
    }

    /// Processes a single raw NAL unit without framing prefix (`hxxx_helper_process_nal`).
    pub fn process_nal(&mut self, nal: &[u8]) -> VlcResult<()> {
        match &mut self.state {
            HxxxHelperCodecState::H264(h) => {
                h264_parse_nal(h, &mut self.i_config_version, nal)
            }
            HxxxHelperCodecState::Hevc(h) => {
                hevc_parse_nal(h, &mut self.i_config_version, nal)
            }
        }
    }

    /// Processes a framed buffer (Annex B or xvcC) (`hxxx_helper_process_buffer`).
    pub fn process_buffer(&mut self, buffer: &[u8]) -> VlcResult<()> {
        if self.i_config_version_prev != self.i_config_version {
            self.i_config_version_prev = self.i_config_version;
        }

        if self.i_input_nal_length_size != 0 {
            if !nal_length_valid(self.i_input_nal_length_size) {
                return Err(VlcError::InvalidArg(format!(
                    "invalid input NAL length size {}",
                    self.i_input_nal_length_size
                )));
            }
            for nal in XvcNalIter::new(buffer, self.i_input_nal_length_size) {
                self.process_nal(nal)?;
            }
        } else {
            for nal in AnnexbNalIter::new(buffer) {
                self.process_nal(nal)?;
            }
        }

        Ok(())
    }

    /// Processes a frame and performs AnnexB <-> xvcC conversion if input and output
    /// framing formats differ (`hxxx_helper_process_block`).
    pub fn process_block(&mut self, mut block: VlcFrame) -> VlcResult<VlcFrame> {
        self.process_buffer(&block.data)?;

        if self.i_input_nal_length_size != self.i_output_nal_length_size {
            if self.i_input_nal_length_size != 0 && self.i_output_nal_length_size != 0 {
                return Ok(block);
            } else if self.i_output_nal_length_size != 0 {
                if !nal_length_valid(self.i_output_nal_length_size) {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid output NAL length size {}",
                        self.i_output_nal_length_size
                    )));
                }
                block.data = annexb_to_xvc(&block.data, self.i_output_nal_length_size)?;
            } else {
                block.data = xvc_to_annexb(&block.data, self.i_input_nal_length_size)?;
            }
        }

        Ok(block)
    }

    /// Parses codec extradata (`avcC`, `hvcC`, or Annex B) and updates input framing
    /// (`hxxx_helper_set_extra`).
    pub fn set_extra(&mut self, extra: &[u8]) -> VlcResult<()> {
        match self.i_codec {
            c if c == VLC_CODEC_H264 => self.h264_set_extra(extra),
            c if c == VLC_CODEC_HEVC => self.hevc_set_extra(extra),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported codec {}",
                self.i_codec
            ))),
        }
    }

    fn h264_set_extra(&mut self, extra: &[u8]) -> VlcResult<()> {
        if is_avcc(extra) {
            let nal_len_size = (extra[4] & 0x03) + 1;
            if !nal_length_valid(nal_len_size) {
                return Err(VlcError::Generic("invalid avcC NAL length size".into()));
            }
            self.i_input_nal_length_size = nal_len_size;
            if self.i_output_nal_length_size == 0 && self.i_input_nal_length_size != 4 {
                return Err(VlcError::Unsupported(
                    "avcC nal_length_size < 4 unsupported for AnnexB conversion".into(),
                ));
            }
            self.process_avcc(extra)
        } else if extra_is_annexb(extra) {
            self.i_input_nal_length_size = 0;
            if extra.is_empty() {
                Ok(())
            } else {
                self.process_buffer(extra)
            }
        } else {
            Err(VlcError::Generic("unrecognized H.264 extradata".into()))
        }
    }

    fn process_avcc(&mut self, buf: &[u8]) -> VlcResult<()> {
        if buf.len() < H264_MIN_AVCC_SIZE {
            return Err(VlcError::Generic("avcC buffer too short".into()));
        }
        let mut rest = &buf[5..];
        for j in 0..2 {
            if rest.is_empty() {
                break;
            }
            let num_nal = (rest[0] & if j == 0 { 0x1F } else { 0xFF }) as usize;
            rest = &rest[1..];
            for _ in 0..num_nal {
                if rest.len() < 2 {
                    break;
                }
                let nal_size = u16::from_be_bytes([rest[0], rest[1]]) as usize;
                if nal_size > rest.len() - 2 {
                    return Err(VlcError::Generic("truncated avcC NAL unit".into()));
                }
                self.process_nal(&rest[2..2 + nal_size])?;
                rest = &rest[2 + nal_size..];
            }
        }
        Ok(())
    }

    fn hevc_set_extra(&mut self, extra: &[u8]) -> VlcResult<()> {
        if is_hvcc(extra) {
            let nal_len_size = (extra[21] & 0x03) + 1;
            if !nal_length_valid(nal_len_size) {
                return Err(VlcError::Generic("invalid hvcC NAL length size".into()));
            }
            self.i_input_nal_length_size = nal_len_size;
            self.process_hvcc(extra)
        } else if extra_is_annexb(extra) {
            self.i_input_nal_length_size = 0;
            if extra.is_empty() {
                Ok(())
            } else {
                self.process_buffer(extra)
            }
        } else {
            Err(VlcError::Generic("unrecognized HEVC extradata".into()))
        }
    }

    fn process_hvcc(&mut self, buf: &[u8]) -> VlcResult<()> {
        if buf.len() < HEVC_MIN_HVCC_SIZE {
            return Err(VlcError::Generic("hvcC buffer too short".into()));
        }
        let num_arrays = buf[22] as usize;
        let mut rest = &buf[23..];
        for _ in 0..num_arrays {
            if rest.len() < 3 {
                return Err(VlcError::Generic("truncated hvcC array header".into()));
            }
            let num_nalu = u16::from_be_bytes([rest[1], rest[2]]) as usize;
            rest = &rest[3..];
            for _ in 0..num_nalu {
                if rest.len() < 2 {
                    return Err(VlcError::Generic("truncated hvcC NAL length".into()));
                }
                let nalu_len = u16::from_be_bytes([rest[0], rest[1]]) as usize;
                if rest.len() < 2 + nalu_len {
                    return Err(VlcError::Generic("truncated hvcC NAL payload".into()));
                }
                let _ = self.process_nal(&rest[2..2 + nalu_len]);
                rest = &rest[2 + nalu_len..];
            }
        }
        Ok(())
    }

    /// Returns `true` if configuration changed since the previous buffer call
    /// (`hxxx_helper_has_new_config`).
    pub const fn has_new_config(&self) -> bool {
        self.i_config_version != self.i_config_version_prev
    }

    /// Returns `true` when minimum required parameter sets have been collected
    /// (`hxxx_helper_has_config`).
    pub fn has_config(&self) -> bool {
        match &self.state {
            HxxxHelperCodecState::H264(h) => h.i_sps_count > 0 && h.i_pps_count > 0,
            HxxxHelperCodecState::Hevc(h) => {
                h.i_vps_count > 0 && h.i_sps_count > 0 && h.i_pps_count > 0
            }
        }
    }

    /// Builds an extradata frame chain formatted for `i_output_nal_length_size`
    /// (`hxxx_helper_get_extradata_chain`).
    pub fn get_extradata_chain(&self) -> Option<Vec<VlcFrame>> {
        match &self.state {
            HxxxHelperCodecState::H264(h) => {
                if self.i_output_nal_length_size != 0 {
                    build_avcc_config(h).map(|f| vec![f])
                } else {
                    build_h264_annexb_config(h)
                }
            }
            HxxxHelperCodecState::Hevc(h) => {
                if self.i_output_nal_length_size != 0 {
                    build_hvcc_config(h).map(|f| vec![f])
                } else {
                    build_hevc_annexb_config(h)
                }
            }
        }
    }

    /// Builds a single contiguous extradata frame (`hxxx_helper_get_extradata_block`).
    pub fn get_extradata_block(&self) -> Option<VlcFrame> {
        let chain = self.get_extradata_chain()?;
        let total: usize = chain.iter().map(|f| f.data.len()).sum();
        let mut out = Vec::with_capacity(total);
        for f in chain {
            out.extend_from_slice(&f.data);
        }
        Some(VlcFrame::new(out))
    }

    /// Returns the active SPS picture size and visible crop rectangle
    /// (`hxxx_helper_get_current_picture_size`).
    pub fn get_current_picture_size(&self) -> Option<HxxxPictureSize> {
        match &self.state {
            HxxxHelperCodecState::H264(h) => {
                let nal = h.current_sps()?;
                match &nal.xps {
                    HxxxHelperNalData::H264Sps(sps) => h264_picture_size(sps),
                    _ => None,
                }
            }
            HxxxHelperCodecState::Hevc(h) => {
                let sps = h.current_sps()?;
                hevc_picture_size(sps)
            }
        }
    }

    /// Returns the active sample aspect ratio `(num, den)` (`hxxx_helper_get_current_sar`).
    pub fn get_current_sar(&self) -> Option<(i32, i32)> {
        match &self.state {
            HxxxHelperCodecState::H264(h) => {
                let nal = h.current_sps()?;
                match &nal.xps {
                    HxxxHelperNalData::H264Sps(sps) => Some((sps.sar_num, sps.sar_den)),
                    _ => None,
                }
            }
            HxxxHelperCodecState::Hevc(h) => {
                let sps = h.current_sps()?;
                Some((sps.sar_num, sps.sar_den))
            }
        }
    }

    /// Returns `(profile, level)` from the active SPS (`hxxx_helper_get_current_profile_level`).
    pub fn get_current_profile_level(&self) -> Option<(u8, u8)> {
        match &self.state {
            HxxxHelperCodecState::H264(h) => {
                let nal = h.current_sps()?;
                match &nal.xps {
                    HxxxHelperNalData::H264Sps(sps) => Some((sps.profile, sps.level)),
                    _ => None,
                }
            }
            HxxxHelperCodecState::Hevc(h) => {
                let sps = h.current_sps()?;
                Some((sps.profile_idc, sps.level_idc))
            }
        }
    }

    /// Returns `(chroma_format_idc, depth_luma, depth_chroma)` from the active SPS
    /// (`hxxx_helper_get_chroma_chroma`).
    pub fn get_chroma_chroma(&self) -> Option<(u8, u8, u8)> {
        match &self.state {
            HxxxHelperCodecState::H264(h) => {
                let nal = h.current_sps()?;
                match &nal.xps {
                    HxxxHelperNalData::H264Sps(sps) => {
                        Some((sps.chroma_idc, sps.bit_depth_luma, sps.bit_depth_chroma))
                    }
                    _ => None,
                }
            }
            HxxxHelperCodecState::Hevc(h) => {
                let sps = h.current_sps()?;
                Some((
                    sps.chroma_format_idc,
                    sps.bit_depth_luma,
                    sps.bit_depth_chroma,
                ))
            }
        }
    }

    /// Returns colorimetry parameters from the active SPS VUI
    /// (`hxxx_helper_get_colorimetry`).
    pub fn get_colorimetry(&self) -> Option<HxxxColorimetry> {
        let colour = match &self.state {
            HxxxHelperCodecState::H264(h) => {
                let nal = h.current_sps()?;
                match &nal.xps {
                    HxxxHelperNalData::H264Sps(sps) => &sps.colour,
                    _ => return None,
                }
            }
            HxxxHelperCodecState::Hevc(h) => {
                let sps = h.current_sps()?;
                &sps.colour
            }
        };
        Some(map_vui_colour_to_vlc(colour))
    }
}

// ============================================================================
// C-signature wrapper functions mirroring `modules/codec/hxxx_helper.h`
// ============================================================================

/// Initializes an [`HxxxHelper`] instance (`hxxx_helper_init`).
pub fn hxxx_helper_init(
    codec: VlcFourcc,
    input_length_size: u8,
    output_length_size: u8,
) -> VlcResult<HxxxHelper> {
    HxxxHelper::new(codec, input_length_size, output_length_size)
}

/// Cleans an [`HxxxHelper`] instance (`hxxx_helper_clean`).
pub fn hxxx_helper_clean(hh: &mut HxxxHelper) {
    hh.clean();
}

/// Processes a single unframed NAL unit (`hxxx_helper_process_nal`).
pub fn hxxx_helper_process_nal(hh: &mut HxxxHelper, nal: &[u8]) -> VlcResult<()> {
    hh.process_nal(nal)
}

/// Processes a framed buffer (`hxxx_helper_process_buffer`).
pub fn hxxx_helper_process_buffer(hh: &mut HxxxHelper, buf: &[u8]) -> VlcResult<()> {
    hh.process_buffer(buf)
}

/// Processes a frame and converts AnnexB <-> xvcC if needed (`hxxx_helper_process_block`).
pub fn hxxx_helper_process_block(hh: &mut HxxxHelper, block: VlcFrame) -> VlcResult<VlcFrame> {
    hh.process_block(block)
}

/// Sets codec extradata and updates input framing (`hxxx_helper_set_extra`).
pub fn hxxx_helper_set_extra(hh: &mut HxxxHelper, extra: &[u8]) -> VlcResult<()> {
    hh.set_extra(extra)
}

/// Checks if configuration changed since last buffer call (`hxxx_helper_has_new_config`).
pub const fn hxxx_helper_has_new_config(hh: &HxxxHelper) -> bool {
    hh.has_new_config()
}

/// Checks if complete configuration parameters are available (`hxxx_helper_has_config`).
pub fn hxxx_helper_has_config(hh: &HxxxHelper) -> bool {
    hh.has_config()
}

/// Builds extradata frame chain (`hxxx_helper_get_extradata_chain`).
pub fn hxxx_helper_get_extradata_chain(hh: &HxxxHelper) -> Option<Vec<VlcFrame>> {
    hh.get_extradata_chain()
}

/// Builds contiguous extradata frame (`hxxx_helper_get_extradata_block`).
pub fn hxxx_helper_get_extradata_block(hh: &HxxxHelper) -> Option<VlcFrame> {
    hh.get_extradata_block()
}

/// Queries active picture dimensions (`hxxx_helper_get_current_picture_size`).
pub fn hxxx_helper_get_current_picture_size(hh: &HxxxHelper) -> Option<HxxxPictureSize> {
    hh.get_current_picture_size()
}

/// Queries active sample aspect ratio (`hxxx_helper_get_current_sar`).
pub fn hxxx_helper_get_current_sar(hh: &HxxxHelper) -> Option<(i32, i32)> {
    hh.get_current_sar()
}

/// Queries active profile and level (`hxxx_helper_get_current_profile_level`).
pub fn hxxx_helper_get_current_profile_level(hh: &HxxxHelper) -> Option<(u8, u8)> {
    hh.get_current_profile_level()
}

/// Queries active chroma format and luma/chroma bit depths (`hxxx_helper_get_chroma_chroma`).
pub fn hxxx_helper_get_chroma_chroma(hh: &HxxxHelper) -> Option<(u8, u8, u8)> {
    hh.get_chroma_chroma()
}

/// Queries active VUI colorimetry (`hxxx_helper_get_colorimetry`).
pub fn hxxx_helper_get_colorimetry(hh: &HxxxHelper) -> Option<HxxxColorimetry> {
    hh.get_colorimetry()
}

// ============================================================================
// Framing & NAL Iteration Helpers
// ============================================================================

#[inline]
fn is_avcc(extra: &[u8]) -> bool {
    extra.len() >= H264_MIN_AVCC_SIZE && extra[0] == 0x01
}

#[inline]
fn is_hvcc(extra: &[u8]) -> bool {
    extra.len() >= HEVC_MIN_HVCC_SIZE && extra[0] != 0x00
}

#[inline]
fn extra_is_annexb(extra: &[u8]) -> bool {
    extra.is_empty() || (extra.len() > 4 && extra.starts_with(&ANNEXB_STARTCODE4))
}

struct XvcNalIter<'a> {
    buf: &'a [u8],
    len_size: usize,
}

impl<'a> XvcNalIter<'a> {
    fn new(buf: &'a [u8], len_size: u8) -> Self {
        Self {
            buf,
            len_size: len_size as usize,
        }
    }
}

impl<'a> Iterator for XvcNalIter<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        if self.buf.len() < self.len_size {
            return None;
        }
        let nal_len = match self.len_size {
            1 => self.buf[0] as usize,
            2 => u16::from_be_bytes([self.buf[0], self.buf[1]]) as usize,
            4 => u32::from_be_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize,
            _ => return None,
        };
        let rest = &self.buf[self.len_size..];
        if nal_len > rest.len() {
            self.buf = &[];
            return None;
        }
        let (nal, next) = rest.split_at(nal_len);
        self.buf = next;
        Some(nal)
    }
}

fn find_annexb_startcode(buf: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i + 2 < buf.len() {
        if buf[i] == 0 && buf[i + 1] == 0 {
            if buf[i + 2] == 1 {
                if i > 0 && buf[i - 1] == 0 {
                    return Some((i - 1, 4));
                }
                return Some((i, 3));
            }
            if i + 3 < buf.len() && buf[i + 2] == 0 && buf[i + 3] == 1 {
                return Some((i, 4));
            }
        }
        i += 1;
    }
    None
}

struct AnnexbNalIter<'a> {
    buf: &'a [u8],
}

impl<'a> AnnexbNalIter<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf }
    }
}

impl<'a> Iterator for AnnexbNalIter<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        let (sc_pos, sc_len) = find_annexb_startcode(self.buf)?;
        let after_sc = &self.buf[sc_pos + sc_len..];
        if let Some((next_pos, _)) = find_annexb_startcode(after_sc) {
            let nal = &after_sc[..next_pos];
            self.buf = &after_sc[next_pos..];
            Some(nal)
        } else {
            self.buf = &[];
            if after_sc.is_empty() {
                None
            } else {
                Some(after_sc)
            }
        }
    }
}

fn annexb_to_xvc(buf: &[u8], len_size: u8) -> VlcResult<Vec<u8>> {
    let mut out = Vec::with_capacity(buf.len());
    for nal in AnnexbNalIter::new(buf) {
        match len_size {
            1 => {
                let len = u8::try_from(nal.len())
                    .map_err(|_| VlcError::Generic("NAL exceeds 1-byte length prefix".into()))?;
                out.push(len);
            }
            2 => {
                let len = u16::try_from(nal.len())
                    .map_err(|_| VlcError::Generic("NAL exceeds 2-byte length prefix".into()))?;
                out.extend_from_slice(&len.to_be_bytes());
            }
            4 => {
                let len = u32::try_from(nal.len())
                    .map_err(|_| VlcError::Generic("NAL exceeds 4-byte length prefix".into()))?;
                out.extend_from_slice(&len.to_be_bytes());
            }
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "unsupported NAL length size {len_size}"
                )));
            }
        }
        out.extend_from_slice(nal);
    }
    Ok(out)
}

fn xvc_to_annexb(buf: &[u8], len_size: u8) -> VlcResult<Vec<u8>> {
    if !nal_length_valid(len_size) {
        return Err(VlcError::InvalidArg(format!(
            "unsupported NAL length size {len_size}"
        )));
    }
    let mut out = Vec::with_capacity(buf.len() + 16);
    for nal in XvcNalIter::new(buf, len_size) {
        out.extend_from_slice(&ANNEXB_STARTCODE4);
        out.extend_from_slice(nal);
    }
    Ok(out)
}

// ============================================================================
// RBSP & Exp-Golomb Bitstream Parsing
// ============================================================================

fn rbsp_unescape(nal: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(nal.len());
    let mut zeros = 0u32;
    for &b in nal {
        if zeros >= 2 && b == 0x03 {
            zeros = 0;
            continue;
        }
        out.push(b);
        if b == 0x00 {
            zeros = zeros.saturating_add(1);
        } else {
            zeros = 0;
        }
    }
    out
}

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn remaining_bits(&self) -> usize {
        self.data.len().saturating_mul(8).saturating_sub(self.bit_pos)
    }

    fn skip_bits(&mut self, n: usize) -> Option<()> {
        if self.remaining_bits() < n {
            return None;
        }
        self.bit_pos += n;
        Some(())
    }

    fn read_bit(&mut self) -> Option<u32> {
        if self.remaining_bits() < 1 {
            return None;
        }
        let byte = self.data[self.bit_pos >> 3];
        let shift = 7 - (self.bit_pos & 7);
        self.bit_pos += 1;
        Some(((byte >> shift) & 1) as u32)
    }

    fn read_flag(&mut self) -> Option<bool> {
        self.read_bit().map(|b| b != 0)
    }

    fn read_bits(&mut self, n: usize) -> Option<u32> {
        if n > 32 || self.remaining_bits() < n {
            return None;
        }
        let mut val = 0u32;
        for _ in 0..n {
            val = (val << 1) | self.read_bit()?;
        }
        Some(val)
    }

    fn read_ue(&mut self) -> Option<u32> {
        let mut lz = 0usize;
        while self.read_bit()? == 0 {
            lz += 1;
            if lz > 31 {
                return None;
            }
        }
        if lz == 0 {
            return Some(0);
        }
        let suffix = self.read_bits(lz)?;
        ((1u32 << lz) - 1).checked_add(suffix)
    }

    fn read_se(&mut self) -> Option<i32> {
        let k = self.read_ue()?;
        if k & 1 == 1 {
            Some(((k + 1) >> 1) as i32)
        } else {
            Some(-((k >> 1) as i32))
        }
    }
}

const SAR_TABLE: [(i32, i32); 17] = [
    (0, 1),     // 0: Unspecified
    (1, 1),     // 1: 1:1
    (12, 11),   // 2
    (10, 11),   // 3
    (16, 11),   // 4
    (40, 33),   // 5
    (24, 11),   // 6
    (20, 11),   // 7
    (32, 11),   // 8
    (80, 33),   // 9
    (18, 11),   // 10
    (15, 11),   // 11
    (64, 33),   // 12
    (160, 99),  // 13
    (4, 3),     // 14
    (3, 2),     // 15
    (2, 1),     // 16
];

fn parse_vui_sar_and_colour(
    bs: &mut BitReader<'_>,
) -> Option<(i32, i32, HxxxVuiColour)> {
    let mut sar_num = 1i32;
    let mut sar_den = 1i32;
    let mut colour = HxxxVuiColour::default();

    let aspect_ratio_info_present_flag = bs.read_flag()?;
    if aspect_ratio_info_present_flag {
        let aspect_ratio_idc = bs.read_bits(8)? as usize;
        if aspect_ratio_idc == 255 {
            let w = bs.read_bits(16)? as i32;
            let h = bs.read_bits(16)? as i32;
            if w > 0 && h > 0 {
                sar_num = w;
                sar_den = h;
            }
        } else if aspect_ratio_idc > 0 && aspect_ratio_idc < SAR_TABLE.len() {
            let (n, d) = SAR_TABLE[aspect_ratio_idc];
            sar_num = n;
            sar_den = d;
        }
    }

    if bs.read_flag()? {
        let _overscan_appropriate_flag = bs.read_flag()?;
    }

    let video_signal_type_present_flag = bs.read_flag()?;
    colour.video_signal_type_present_flag = video_signal_type_present_flag;
    if video_signal_type_present_flag {
        let _video_format = bs.read_bits(3)?;
        colour.full_range = bs.read_flag()?;
        colour.colour_description_present_flag = bs.read_flag()?;
        if colour.colour_description_present_flag {
            colour.colour_primaries = bs.read_bits(8)? as u8;
            colour.transfer_characteristics = bs.read_bits(8)? as u8;
            colour.matrix_coefficients = bs.read_bits(8)? as u8;
        }
    }

    Some((sar_num, sar_den, colour))
}

fn map_vui_colour_to_vlc(colour: &HxxxVuiColour) -> HxxxColorimetry {
    let primaries = match colour.colour_primaries {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::Fcc1953,
        5 => VideoColorPrimaries::Bt601_625,
        6 | 7 => VideoColorPrimaries::Bt601_525,
        9 => VideoColorPrimaries::Bt2020,
        11 | 12 => VideoColorPrimaries::DciP3,
        _ => VideoColorPrimaries::Undef,
    };

    let transfer = match colour.transfer_characteristics {
        1 | 6 | 14 | 15 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    };

    let colorspace = match colour.matrix_coefficients {
        1 => VideoColorSpace::Bt709,
        5 | 6 | 7 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    };

    let full_range = if colour.video_signal_type_present_flag {
        if colour.full_range {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        }
    } else {
        VideoColorRange::Undef
    };

    HxxxColorimetry {
        primaries,
        transfer,
        colorspace,
        full_range,
    }
}

// ============================================================================
// H.264 NAL Parsing & Geometry
// ============================================================================

fn skip_h264_scaling_list(bs: &mut BitReader<'_>, size: usize) -> Option<()> {
    let mut last_scale = 8i32;
    let mut next_scale = 8i32;
    for _ in 0..size {
        if next_scale != 0 {
            let delta = bs.read_se()?;
            next_scale = (last_scale + delta + 256) % 256;
        }
        last_scale = if next_scale == 0 {
            last_scale
        } else {
            next_scale
        };
    }
    Some(())
}

fn h264_decode_sps(nal: &[u8]) -> Option<H264SequenceParameterSet> {
    if nal.len() < 4 {
        return None;
    }
    let rbsp = rbsp_unescape(&nal[1..]);
    let mut bs = BitReader::new(&rbsp);

    let profile = bs.read_bits(8)? as u8;
    let constraint_set_flags = bs.read_bits(8)? as u8;
    let level = bs.read_bits(8)? as u8;
    let id = bs.read_ue()?;
    if id as usize > H264_SPS_ID_MAX {
        return None;
    }

    let mut sps = H264SequenceParameterSet {
        id: id as u8,
        profile,
        level,
        constraint_set_flags,
        ..H264SequenceParameterSet::default()
    };

    if matches!(
        profile,
        100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128 | 138 | 139 | 134 | 135
    ) {
        let chroma_idc = bs.read_ue()?;
        if chroma_idc > 3 {
            return None;
        }
        sps.chroma_idc = chroma_idc as u8;
        if chroma_idc == 3 {
            sps.separate_colour_planes_flag = bs.read_flag()?;
        }
        let bit_depth_luma_minus8 = bs.read_ue()?;
        let bit_depth_chroma_minus8 = bs.read_ue()?;
        sps.bit_depth_luma = (bit_depth_luma_minus8 as u8).saturating_add(8);
        sps.bit_depth_chroma = (bit_depth_chroma_minus8 as u8).saturating_add(8);
        let _qpprime_y_zero = bs.read_flag()?;
        if bs.read_flag()? {
            let count = if chroma_idc != 3 { 8 } else { 12 };
            for i in 0..count {
                if bs.read_flag()? {
                    skip_h264_scaling_list(&mut bs, if i < 6 { 16 } else { 64 })?;
                }
            }
        }
    }

    let _log2_max_frame_num_minus4 = bs.read_ue()?;
    let poc_type = bs.read_ue()?;
    if poc_type == 0 {
        let _log2_max_poc_lsb_minus4 = bs.read_ue()?;
    } else if poc_type == 1 {
        let _delta_poc_always_zero = bs.read_flag()?;
        let _offset_non_ref = bs.read_se()?;
        let _offset_top_bottom = bs.read_se()?;
        let num_ref = bs.read_ue()?;
        for _ in 0..num_ref {
            let _offset = bs.read_se()?;
        }
    }

    let _max_num_ref_frames = bs.read_ue()?;
    let _gaps_allowed = bs.read_flag()?;
    sps.pic_width_in_mbs_minus1 = bs.read_ue()?;
    sps.pic_height_in_map_units_minus1 = bs.read_ue()?;
    sps.frame_mbs_only_flag = bs.read_flag()?;
    if !sps.frame_mbs_only_flag {
        sps.mb_adaptive_frame_field_flag = bs.read_flag()?;
    }
    let _direct_8x8 = bs.read_flag()?;
    if bs.read_flag()? {
        sps.frame_crop.left_offset = bs.read_ue()?;
        sps.frame_crop.right_offset = bs.read_ue()?;
        sps.frame_crop.top_offset = bs.read_ue()?;
        sps.frame_crop.bottom_offset = bs.read_ue()?;
    }
    sps.vui_parameters_present_flag = bs.read_flag()?;
    if sps.vui_parameters_present_flag {
        if let Some((sar_num, sar_den, colour)) = parse_vui_sar_and_colour(&mut bs) {
            sps.sar_num = sar_num;
            sps.sar_den = sar_den;
            sps.colour = colour;
        }
    }

    Some(sps)
}

fn h264_decode_pps(nal: &[u8]) -> Option<H264PictureParameterSet> {
    if nal.len() < 2 {
        return None;
    }
    let rbsp = rbsp_unescape(&nal[1..]);
    let mut bs = BitReader::new(&rbsp);
    let id = bs.read_ue()?;
    let sps_id = bs.read_ue()?;
    if id as usize > H264_PPS_ID_MAX || sps_id as usize > H264_SPS_ID_MAX {
        return None;
    }
    Some(H264PictureParameterSet {
        id: id as u8,
        sps_id: sps_id as u8,
    })
}

fn h264_decode_sps_ext(nal: &[u8]) -> Option<H264SequenceParameterSetExtension> {
    if nal.len() < 2 {
        return None;
    }
    let rbsp = rbsp_unescape(&nal[1..]);
    let mut bs = BitReader::new(&rbsp);
    let sps_id = bs.read_ue()?;
    if sps_id as usize > H264_SPSEXT_ID_MAX {
        return None;
    }
    Some(H264SequenceParameterSetExtension {
        sps_id: sps_id as u8,
    })
}

fn h264_picture_size(sps: &H264SequenceParameterSet) -> Option<HxxxPictureSize> {
    let width = sps.pic_width_in_mbs_minus1.checked_add(1)?.checked_mul(16)?;
    let frame_mbs = if sps.frame_mbs_only_flag { 1u32 } else { 2u32 };
    let height = sps
        .pic_height_in_map_units_minus1
        .checked_add(1)?
        .checked_mul(16)?
        .checked_mul(frame_mbs)?;

    let (crop_unit_x, crop_unit_y) = if sps.separate_colour_planes_flag || sps.chroma_idc == 0 {
        (1u32, frame_mbs)
    } else if sps.chroma_idc == 1 {
        (2u32, 2 * frame_mbs)
    } else if sps.chroma_idc == 2 {
        (2u32, frame_mbs)
    } else {
        (1u32, frame_mbs)
    };

    let ox = sps.frame_crop.left_offset.saturating_mul(crop_unit_x);
    let oy = sps.frame_crop.top_offset.saturating_mul(crop_unit_y);
    let rx = sps.frame_crop.right_offset.saturating_mul(crop_unit_x);
    let by = sps.frame_crop.bottom_offset.saturating_mul(crop_unit_y);

    let visible_width = width.saturating_sub(ox.saturating_add(rx));
    let visible_height = height.saturating_sub(oy.saturating_add(by));

    Some(HxxxPictureSize {
        ox,
        oy,
        width,
        height,
        visible_width,
        visible_height,
    })
}

fn helper_search_nal(list: &[HxxxHelperNal], nal: &[u8]) -> bool {
    list.iter()
        .any(|slot| slot.b.as_ref().is_some_and(|f| f.data.as_slice() == nal))
}

fn h264_parse_nal(
    h: &mut HxxxHelperH264,
    config_version: &mut u8,
    nal: &[u8],
) -> VlcResult<()> {
    if nal.len() < 2 {
        return Err(VlcError::Generic("H.264 NAL too short".into()));
    }
    let nal_type = H264NalUnitType::from_nal_header(nal[0]);

    if nal_type == H264NalUnitType::Sps as u8 {
        if helper_search_nal(&h.sps_list, nal) {
            return Ok(());
        }
        let sps = h264_decode_sps(nal)
            .ok_or_else(|| VlcError::Generic("failed to decode H.264 SPS".into()))?;
        let id = sps.id as usize;
        let slot = &mut h.sps_list[id];
        if slot.b.is_none() {
            h.i_sps_count = h.i_sps_count.saturating_add(1);
        }
        slot.set_buffer(nal);
        slot.xps = HxxxHelperNalData::H264Sps(sps);
        h.i_current_sps = id as u8;
        *config_version = config_version.wrapping_add(1);
    } else if nal_type == H264NalUnitType::Pps as u8 {
        if helper_search_nal(&h.pps_list, nal) {
            return Ok(());
        }
        let pps = h264_decode_pps(nal)
            .ok_or_else(|| VlcError::Generic("failed to decode H.264 PPS".into()))?;
        let id = pps.id as usize;
        let slot = &mut h.pps_list[id];
        if slot.b.is_none() {
            h.i_pps_count = h.i_pps_count.saturating_add(1);
        }
        slot.set_buffer(nal);
        slot.xps = HxxxHelperNalData::H264Pps(pps);
        *config_version = config_version.wrapping_add(1);
    } else if nal_type == H264NalUnitType::SpsExt as u8 {
        if helper_search_nal(&h.spsext_list, nal) {
            return Ok(());
        }
        let spsext = h264_decode_sps_ext(nal)
            .ok_or_else(|| VlcError::Generic("failed to decode H.264 SPSEXT".into()))?;
        let id = spsext.sps_id as usize;
        let slot = &mut h.spsext_list[id];
        if slot.b.is_none() {
            h.i_spsext_count = h.i_spsext_count.saturating_add(1);
        }
        slot.set_buffer(nal);
        slot.xps = HxxxHelperNalData::H264SpsExt(spsext);
        *config_version = config_version.wrapping_add(1);
    } else if nal_type <= H264NalUnitType::SliceIdr as u8 && nal_type != 0 {
        if h.i_sps_count > 1 {
            let rbsp = rbsp_unescape(&nal[1..]);
            let mut bs = BitReader::new(&rbsp);
            let _first_mb = bs.read_ue();
            let _slice_type = bs.read_ue();
            let pps_id = bs
                .read_ue()
                .ok_or_else(|| VlcError::Generic("failed to read slice PPS id".into()))?;
            if pps_id as usize > H264_PPS_ID_MAX {
                return Err(VlcError::Generic("H.264 slice PPS id out of range".into()));
            }
            let sps_id = match &h.pps_list[pps_id as usize].xps {
                HxxxHelperNalData::H264Pps(pps) => pps.sps_id,
                _ => return Err(VlcError::Generic("referenced H.264 PPS missing".into())),
            };
            if h.sps_list[sps_id as usize].b.is_none() {
                return Err(VlcError::Generic("referenced H.264 SPS missing".into()));
            }
            if sps_id != h.i_current_sps {
                h.i_current_sps = sps_id;
                *config_version = config_version.wrapping_add(1);
            }
        }
    }

    Ok(())
}

// ============================================================================
// HEVC NAL Parsing & Geometry
// ============================================================================

fn hevc_decode_vps(nal: &[u8]) -> Option<HevcVideoParameterSet> {
    if nal.len() < 3 {
        return None;
    }
    let id = (nal[2] >> 4) & 0x0F;
    Some(HevcVideoParameterSet { id })
}

fn skip_hevc_profile_tier_level(
    bs: &mut BitReader<'_>,
    profile_present: bool,
    max_sub_layers_minus1: u8,
) -> Option<(u8, bool, u8, [u8; 4], [u8; 6], u8)> {
    let mut profile_space = 0u8;
    let mut tier_flag = false;
    let mut profile_idc = 0u8;
    let mut compat = [0u8; 4];
    let mut constraint = [0u8; 6];

    if profile_present {
        profile_space = bs.read_bits(2)? as u8;
        tier_flag = bs.read_flag()?;
        profile_idc = bs.read_bits(5)? as u8;
        for c in &mut compat {
            *c = bs.read_bits(8)? as u8;
        }
        for c in &mut constraint {
            *c = bs.read_bits(8)? as u8;
        }
    }
    let level_idc = bs.read_bits(8)? as u8;

    let mut sub_profile = [false; 8];
    let mut sub_level = [false; 8];
    for i in 0..max_sub_layers_minus1 as usize {
        sub_profile[i] = bs.read_flag()?;
        sub_level[i] = bs.read_flag()?;
    }
    if max_sub_layers_minus1 > 0 {
        for _ in max_sub_layers_minus1..8 {
            bs.skip_bits(2)?;
        }
    }
    for i in 0..max_sub_layers_minus1 as usize {
        if sub_profile[i] {
            bs.skip_bits(88)?;
        }
        if sub_level[i] {
            bs.skip_bits(8)?;
        }
    }

    Some((
        profile_space,
        tier_flag,
        profile_idc,
        compat,
        constraint,
        level_idc,
    ))
}

fn skip_hevc_scaling_list_data(bs: &mut BitReader<'_>) -> Option<()> {
    for size_id in 0..4 {
        let matrix_step = if size_id == 3 { 3 } else { 1 };
        let mut matrix_id = 0;
        while matrix_id < 6 {
            let pred_mode = bs.read_flag()?;
            if !pred_mode {
                let _pred_matrix_id_delta = bs.read_ue()?;
            } else {
                let coef_num = 64usize.min(1 << (4 + (size_id << 1)));
                if size_id > 1 {
                    let _dc_coef_minus8 = bs.read_se()?;
                }
                for _ in 0..coef_num {
                    let _delta_coef = bs.read_se()?;
                }
            }
            matrix_id += matrix_step;
        }
    }
    Some(())
}

fn skip_hevc_st_ref_pic_set(
    bs: &mut BitReader<'_>,
    st_rps_idx: usize,
    num_short_term_ref_pic_sets: usize,
    num_delta_pocs: &mut [usize],
) -> Option<()> {
    let inter_ref_pic_set_prediction_flag = if st_rps_idx != 0 {
        bs.read_flag()?
    } else {
        false
    };

    if inter_ref_pic_set_prediction_flag {
        let delta_idx_minus1 = if st_rps_idx == num_short_term_ref_pic_sets {
            bs.read_ue()? as usize
        } else {
            0
        };
        let _delta_rps_sign = bs.read_flag()?;
        let _abs_delta_rps_minus1 = bs.read_ue()?;
        let ref_rps_idx = st_rps_idx.checked_sub(delta_idx_minus1 + 1)?;
        let num_ref = *num_delta_pocs.get(ref_rps_idx)?;
        let mut count = 0usize;
        for _ in 0..=num_ref {
            let used = bs.read_flag()?;
            let use_delta = if !used { bs.read_flag()? } else { true };
            if used || use_delta {
                count += 1;
            }
        }
        num_delta_pocs[st_rps_idx] = count;
    } else {
        let num_negative_pics = bs.read_ue()? as usize;
        let num_positive_pics = bs.read_ue()? as usize;
        for _ in 0..num_negative_pics {
            let _delta_poc_s0_minus1 = bs.read_ue()?;
            let _used_by_curr_pic_s0_flag = bs.read_flag()?;
        }
        for _ in 0..num_positive_pics {
            let _delta_poc_s1_minus1 = bs.read_ue()?;
            let _used_by_curr_pic_s1_flag = bs.read_flag()?;
        }
        num_delta_pocs[st_rps_idx] = num_negative_pics + num_positive_pics;
    }
    Some(())
}

fn hevc_decode_sps(nal: &[u8]) -> Option<HevcSequenceParameterSet> {
    if nal.len() < 4 {
        return None;
    }
    let rbsp = rbsp_unescape(&nal[2..]);
    let mut bs = BitReader::new(&rbsp);

    let vps_id = bs.read_bits(4)? as u8;
    let max_sub_layers_minus1 = bs.read_bits(3)? as u8;
    let _temporal_id_nesting_flag = bs.read_flag()?;

    let (
        general_profile_space,
        general_tier_flag,
        profile_idc,
        general_profile_compatibility_flags,
        general_constraint_indicator_flags,
        level_idc,
    ) = skip_hevc_profile_tier_level(&mut bs, true, max_sub_layers_minus1)?;

    let sps_id = bs.read_ue()?;
    if sps_id as usize > HEVC_SPS_ID_MAX {
        return None;
    }

    let chroma_format_idc = bs.read_ue()?;
    if chroma_format_idc > 3 {
        return None;
    }
    let separate_colour_plane_flag = if chroma_format_idc == 3 {
        bs.read_flag()?
    } else {
        false
    };

    let pic_width_in_luma_samples = bs.read_ue()?;
    let pic_height_in_luma_samples = bs.read_ue()?;

    let mut conformance_window = HxxxFrameCrop::default();
    if bs.read_flag()? {
        conformance_window.left_offset = bs.read_ue()?;
        conformance_window.right_offset = bs.read_ue()?;
        conformance_window.top_offset = bs.read_ue()?;
        conformance_window.bottom_offset = bs.read_ue()?;
    }

    let bit_depth_luma = (bs.read_ue()? as u8).saturating_add(8);
    let bit_depth_chroma = (bs.read_ue()? as u8).saturating_add(8);

    let mut sps = HevcSequenceParameterSet {
        id: sps_id as u8,
        vps_id,
        general_profile_space,
        general_tier_flag,
        profile_idc,
        general_profile_compatibility_flags,
        general_constraint_indicator_flags,
        level_idc,
        chroma_format_idc: chroma_format_idc as u8,
        separate_colour_plane_flag,
        pic_width_in_luma_samples,
        pic_height_in_luma_samples,
        conformance_window,
        bit_depth_luma,
        bit_depth_chroma,
        ..HevcSequenceParameterSet::default()
    };

    // Parse remaining SPS syntax up to VUI so SAR and colorimetry are extracted when present.
    let parse_vui = (|| -> Option<(i32, i32, HxxxVuiColour)> {
        let _log2_max_poc_lsb_minus4 = bs.read_ue()?;
        let sub_layer_ordering = bs.read_flag()?;
        let start = if sub_layer_ordering {
            0
        } else {
            max_sub_layers_minus1
        };
        for _ in start..=max_sub_layers_minus1 {
            let _max_dec_pic_buffering_minus1 = bs.read_ue()?;
            let _max_num_reorder_pics = bs.read_ue()?;
            let _max_latency_increase_plus1 = bs.read_ue()?;
        }
        let _log2_min_luma_cb_size_minus3 = bs.read_ue()?;
        let _log2_diff_max_min_luma_cb_size = bs.read_ue()?;
        let _log2_min_luma_tb_size_minus2 = bs.read_ue()?;
        let _log2_diff_max_min_luma_tb_size = bs.read_ue()?;
        let _max_transform_hierarchy_depth_inter = bs.read_ue()?;
        let _max_transform_hierarchy_depth_intra = bs.read_ue()?;

        if bs.read_flag()? && bs.read_flag()? {
            skip_hevc_scaling_list_data(&mut bs)?;
        }
        let _amp_enabled = bs.read_flag()?;
        let _sao_enabled = bs.read_flag()?;
        if bs.read_flag()? {
            bs.skip_bits(8)?;
            let _log2_min_pcm_cb = bs.read_ue()?;
            let _log2_diff_pcm_cb = bs.read_ue()?;
            let _pcm_loop_filter_disabled = bs.read_flag()?;
        }

        let num_st_rps = bs.read_ue()? as usize;
        if num_st_rps > 64 {
            return None;
        }
        let mut num_delta_pocs = vec![0usize; num_st_rps + 1];
        for i in 0..num_st_rps {
            skip_hevc_st_ref_pic_set(&mut bs, i, num_st_rps, &mut num_delta_pocs)?;
        }

        if bs.read_flag()? {
            let num_lt_sps = bs.read_ue()?;
            for _ in 0..num_lt_sps {
                let _lt_poc_lsb = bs.read_bits(_log2_max_poc_lsb_minus4 as usize + 4)?;
                let _used_by_curr = bs.read_flag()?;
            }
        }
        let _temporal_mvp = bs.read_flag()?;
        let _strong_intra_smoothing = bs.read_flag()?;

        if bs.read_flag()? {
            sps.vui_parameters_present_flag = true;
            parse_vui_sar_and_colour(&mut bs)
        } else {
            None
        }
    })();

    if let Some((sar_num, sar_den, colour)) = parse_vui {
        sps.sar_num = sar_num;
        sps.sar_den = sar_den;
        sps.colour = colour;
    }

    Some(sps)
}

fn hevc_decode_pps(nal: &[u8]) -> Option<HevcPictureParameterSet> {
    if nal.len() < 3 {
        return None;
    }
    let rbsp = rbsp_unescape(&nal[2..]);
    let mut bs = BitReader::new(&rbsp);
    let id = bs.read_ue()?;
    let sps_id = bs.read_ue()?;
    if id as usize > HEVC_PPS_ID_MAX || sps_id as usize > HEVC_SPS_ID_MAX {
        return None;
    }
    Some(HevcPictureParameterSet {
        id: id as u8,
        sps_id: sps_id as u8,
    })
}

fn hevc_picture_size(sps: &HevcSequenceParameterSet) -> Option<HxxxPictureSize> {
    let width = sps.pic_width_in_luma_samples;
    let height = sps.pic_height_in_luma_samples;
    if width == 0 || height == 0 {
        return None;
    }

    let (sub_width_c, sub_height_c) = if sps.separate_colour_plane_flag || sps.chroma_format_idc == 0
    {
        (1u32, 1u32)
    } else if sps.chroma_format_idc == 1 {
        (2u32, 2u32)
    } else if sps.chroma_format_idc == 2 {
        (2u32, 1u32)
    } else {
        (1u32, 1u32)
    };

    let ox = sps.conformance_window.left_offset.saturating_mul(sub_width_c);
    let oy = sps.conformance_window.top_offset.saturating_mul(sub_height_c);
    let rx = sps.conformance_window.right_offset.saturating_mul(sub_width_c);
    let by = sps.conformance_window.bottom_offset.saturating_mul(sub_height_c);

    let visible_width = width.saturating_sub(ox.saturating_add(rx));
    let visible_height = height.saturating_sub(oy.saturating_add(by));

    Some(HxxxPictureSize {
        ox,
        oy,
        width,
        height,
        visible_width,
        visible_height,
    })
}

fn hevc_check_sei_au(h: &mut HxxxHelperHevc, nal_type: u8) {
    if (nal_type <= HevcNalUnitType::IrapVcl23 as u8
        && h.i_previous_nal_type != HevcNalUnitType::PrefSei as u8)
        || (nal_type == HevcNalUnitType::PrefSei as u8
            && h.i_previous_nal_type != HevcNalUnitType::PrefSei as u8)
    {
        h.clear_sei();
    }
    h.i_previous_nal_type = nal_type;
}

fn hevc_load_sei(h: &mut HxxxHelperHevc, nal: &[u8]) {
    let idx = h.i_sei_count as usize;
    if idx >= HXXX_HELPER_SEI_COUNT {
        return;
    }
    h.sei_list[idx].set_buffer(nal);
    h.sei_list[idx].xps = HxxxHelperNalData::None;
    h.i_sei_count += 1;
}

fn hevc_parse_nal(
    h: &mut HxxxHelperHevc,
    config_version: &mut u8,
    nal: &[u8],
) -> VlcResult<()> {
    if nal.len() < 2 {
        return Err(VlcError::Generic("HEVC NAL too short".into()));
    }
    if HevcNalUnitType::layer_id(nal[0], nal[1]) > 0 {
        return Ok(());
    }

    let nal_type = HevcNalUnitType::from_nal_header(nal[0]);
    hevc_check_sei_au(h, nal_type);

    if nal_type == HevcNalUnitType::Vps as u8 {
        if helper_search_nal(&h.vps_list, nal) {
            return Ok(());
        }
        let vps = hevc_decode_vps(nal)
            .ok_or_else(|| VlcError::Generic("failed to decode HEVC VPS".into()))?;
        let id = vps.id as usize;
        let slot = &mut h.vps_list[id];
        if slot.b.is_none() {
            h.i_vps_count = h.i_vps_count.saturating_add(1);
        }
        slot.set_buffer(nal);
        slot.xps = HxxxHelperNalData::HevcVps(vps);
        *config_version = config_version.wrapping_add(1);
    } else if nal_type == HevcNalUnitType::Sps as u8 {
        if helper_search_nal(&h.sps_list, nal) {
            return Ok(());
        }
        let sps = hevc_decode_sps(nal)
            .ok_or_else(|| VlcError::Generic("failed to decode HEVC SPS".into()))?;
        let id = sps.id as usize;
        let slot = &mut h.sps_list[id];
        if slot.b.is_none() {
            h.i_sps_count = h.i_sps_count.saturating_add(1);
        }
        slot.set_buffer(nal);
        slot.xps = HxxxHelperNalData::HevcSps(sps);
        h.i_current_sps = id as u8;
        *config_version = config_version.wrapping_add(1);
    } else if nal_type == HevcNalUnitType::Pps as u8 {
        if helper_search_nal(&h.pps_list, nal) {
            return Ok(());
        }
        let pps = hevc_decode_pps(nal)
            .ok_or_else(|| VlcError::Generic("failed to decode HEVC PPS".into()))?;
        let id = pps.id as usize;
        let slot = &mut h.pps_list[id];
        if slot.b.is_none() {
            h.i_pps_count = h.i_pps_count.saturating_add(1);
        }
        slot.set_buffer(nal);
        slot.xps = HxxxHelperNalData::HevcPps(pps);
        *config_version = config_version.wrapping_add(1);
    } else if nal_type <= HevcNalUnitType::IrapVcl23 as u8 {
        if h.i_sps_count > 1 || h.i_vps_count > 1 {
            let rbsp = rbsp_unescape(&nal[2..]);
            let mut bs = BitReader::new(&rbsp);
            let _first_slice_segment_in_pic_flag = bs
                .read_flag()
                .ok_or_else(|| VlcError::Generic("truncated HEVC slice header".into()))?;
            if (HevcNalUnitType::BlaWLp as u8..=HevcNalUnitType::IrapVcl23 as u8)
                .contains(&nal_type)
            {
                let _no_output_of_prior_pics_flag = bs
                    .read_flag()
                    .ok_or_else(|| VlcError::Generic("truncated HEVC IRAP slice".into()))?;
            }
            let pps_id = bs
                .read_ue()
                .ok_or_else(|| VlcError::Generic("failed to read HEVC slice PPS id".into()))?;
            if pps_id as usize > HEVC_PPS_ID_MAX {
                return Err(VlcError::Generic("HEVC slice PPS id out of range".into()));
            }
            let sps_id = match &h.pps_list[pps_id as usize].xps {
                HxxxHelperNalData::HevcPps(pps) => pps.sps_id,
                _ => return Err(VlcError::Generic("referenced HEVC PPS missing".into())),
            };
            let vps_id = match &h.sps_list[sps_id as usize].xps {
                HxxxHelperNalData::HevcSps(sps) => sps.vps_id,
                _ => return Err(VlcError::Generic("referenced HEVC SPS missing".into())),
            };
            if sps_id != h.i_current_sps || vps_id != h.i_current_vps {
                h.i_current_sps = sps_id;
                h.i_current_vps = vps_id;
                *config_version = config_version.wrapping_add(1);
            }
        }
    } else if nal_type == HevcNalUnitType::PrefSei as u8
        || nal_type == HevcNalUnitType::SuffSei as u8
    {
        hevc_load_sei(h, nal);
    }

    Ok(())
}

// ============================================================================
// Extradata Builders (Annex B, avcC, hvcC)
// ============================================================================

fn build_annexb_chain(lists: &[&[HxxxHelperNal]]) -> Option<Vec<VlcFrame>> {
    let mut frames = Vec::with_capacity(lists.len());
    for list in lists {
        let mut buf = Vec::new();
        for slot in *list {
            if let Some(frame) = &slot.b {
                buf.extend_from_slice(&ANNEXB_STARTCODE4);
                buf.extend_from_slice(&frame.data);
            }
        }
        frames.push(VlcFrame::new(buf));
    }
    Some(frames)
}

fn build_h264_annexb_config(h: &HxxxHelperH264) -> Option<Vec<VlcFrame>> {
    if h.i_sps_count == 0 || h.i_pps_count == 0 {
        return None;
    }
    build_annexb_chain(&[&h.sps_list, &h.pps_list, &h.spsext_list])
}

fn build_hevc_annexb_config(h: &HxxxHelperHevc) -> Option<Vec<VlcFrame>> {
    if h.i_vps_count == 0 || h.i_sps_count == 0 || h.i_pps_count == 0 {
        return None;
    }
    build_annexb_chain(&[&h.vps_list, &h.sps_list, &h.pps_list])
}

fn build_avcc_config(h: &HxxxHelperH264) -> Option<VlcFrame> {
    if h.i_sps_count == 0 || h.i_pps_count == 0 {
        return None;
    }

    let sps_nals: Vec<&[u8]> = h
        .sps_list
        .iter()
        .filter_map(|n| n.b.as_ref().map(|f| f.data.as_slice()))
        .collect();
    let pps_nals: Vec<&[u8]> = h
        .pps_list
        .iter()
        .filter_map(|n| n.b.as_ref().map(|f| f.data.as_slice()))
        .collect();
    let spsext_nals: Vec<&[u8]> = h
        .spsext_list
        .iter()
        .filter_map(|n| n.b.as_ref().map(|f| f.data.as_slice()))
        .collect();

    let first_sps = sps_nals.first()?;
    if first_sps.len() < 4 || sps_nals.len() > 31 || pps_nals.len() > 255 {
        return None;
    }

    let mut out = Vec::new();
    out.push(0x01); // configurationVersion
    out.push(first_sps[1]); // AVCProfileIndication
    out.push(first_sps[2]); // profile_compatibility
    out.push(first_sps[3]); // AVCLevelIndication
    out.push(0xFF); // 6 reserved 1-bits + lengthSizeMinusOne = 3 (4 bytes)
    out.push(0xE0 | (sps_nals.len() as u8 & 0x1F));

    for nal in &sps_nals {
        let len = u16::try_from(nal.len()).ok()?;
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(nal);
    }

    out.push(pps_nals.len() as u8);
    for nal in &pps_nals {
        let len = u16::try_from(nal.len()).ok()?;
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(nal);
    }

    if matches!(first_sps[1], 100 | 110 | 122 | 144) && !spsext_nals.is_empty() {
        let (chroma_idc, depth_luma, depth_chroma) = match h.current_sps().map(|s| &s.xps) {
            Some(HxxxHelperNalData::H264Sps(sps)) => {
                (sps.chroma_idc, sps.bit_depth_luma, sps.bit_depth_chroma)
            }
            _ => (1, 8, 8),
        };
        out.push(0xFC | (chroma_idc & 0x03));
        out.push(0xF8 | (depth_luma.saturating_sub(8) & 0x07));
        out.push(0xF8 | (depth_chroma.saturating_sub(8) & 0x07));
        out.push(spsext_nals.len() as u8);
        for nal in &spsext_nals {
            let len = u16::try_from(nal.len()).ok()?;
            out.extend_from_slice(&len.to_be_bytes());
            out.extend_from_slice(nal);
        }
    }

    Some(VlcFrame::new(out))
}

fn build_hvcc_config(h: &HxxxHelperHevc) -> Option<VlcFrame> {
    if h.i_vps_count == 0 || h.i_sps_count == 0 || h.i_pps_count == 0 {
        return None;
    }

    let vps_nals: Vec<&[u8]> = h
        .vps_list
        .iter()
        .filter_map(|n| n.b.as_ref().map(|f| f.data.as_slice()))
        .collect();
    let sps_nals: Vec<&[u8]> = h
        .sps_list
        .iter()
        .filter_map(|n| n.b.as_ref().map(|f| f.data.as_slice()))
        .collect();
    let pps_nals: Vec<&[u8]> = h
        .pps_list
        .iter()
        .filter_map(|n| n.b.as_ref().map(|f| f.data.as_slice()))
        .collect();
    let pref_sei: Vec<&[u8]> = h
        .sei_list
        .iter()
        .take(h.i_sei_count as usize)
        .filter_map(|n| n.b.as_ref().map(|f| f.data.as_slice()))
        .filter(|d| !d.is_empty() && HevcNalUnitType::from_nal_header(d[0]) == HevcNalUnitType::PrefSei as u8)
        .collect();
    let suff_sei: Vec<&[u8]> = h
        .sei_list
        .iter()
        .take(h.i_sei_count as usize)
        .filter_map(|n| n.b.as_ref().map(|f| f.data.as_slice()))
        .filter(|d| !d.is_empty() && HevcNalUnitType::from_nal_header(d[0]) == HevcNalUnitType::SuffSei as u8)
        .collect();

    let sps = h.current_sps().or_else(|| {
        h.sps_list.iter().find_map(|n| match &n.xps {
            HxxxHelperNalData::HevcSps(s) => Some(s),
            _ => None,
        })
    })?;

    let mut arrays: Vec<(u8, &[&[u8]])> = vec![
        (HevcNalUnitType::Vps as u8, &vps_nals),
        (HevcNalUnitType::Sps as u8, &sps_nals),
        (HevcNalUnitType::Pps as u8, &pps_nals),
    ];
    if !pref_sei.is_empty() {
        arrays.push((HevcNalUnitType::PrefSei as u8, &pref_sei));
    }
    if !suff_sei.is_empty() {
        arrays.push((HevcNalUnitType::SuffSei as u8, &suff_sei));
    }

    let mut out = Vec::with_capacity(64);
    out.push(0x01); // configurationVersion
    let ptl0 = ((sps.general_profile_space & 0x03) << 6)
        | (if sps.general_tier_flag { 0x20 } else { 0x00 })
        | (sps.profile_idc & 0x1F);
    out.push(ptl0);
    out.extend_from_slice(&sps.general_profile_compatibility_flags);
    out.extend_from_slice(&sps.general_constraint_indicator_flags);
    out.push(sps.level_idc);
    out.extend_from_slice(&0xF000u16.to_be_bytes()); // min_spatial_segmentation_idc = 0
    out.push(0xFC); // parallelismType = 0
    out.push(0xFC | (sps.chroma_format_idc & 0x03));
    out.push(0xF8 | (sps.bit_depth_luma.saturating_sub(8) & 0x07));
    out.push(0xF8 | (sps.bit_depth_chroma.saturating_sub(8) & 0x07));
    out.extend_from_slice(&0u16.to_be_bytes()); // avgFrameRate
    out.push(0x07); // temporalIdNested=1, lengthSizeMinusOne=3 (4 bytes)
    out.push(arrays.len() as u8);

    for (nal_type, nal_list) in arrays {
        out.push(0x80 | (nal_type & 0x3F)); // array_completeness = 1
        out.extend_from_slice(&(nal_list.len() as u16).to_be_bytes());
        for nal in nal_list {
            let len = u16::try_from(nal.len()).ok()?;
            out.extend_from_slice(&len.to_be_bytes());
            out.extend_from_slice(nal);
        }
    }

    Some(VlcFrame::new(out))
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

        fn write_bits(&mut self, val: u32, n: u8) {
            for i in (0..n).rev() {
                self.write_bit(((val >> i) & 1) as u8);
            }
        }

        fn write_ue(&mut self, val: u32) {
            let code = val + 1;
            let len = 32 - code.leading_zeros();
            for _ in 0..(len - 1) {
                self.write_bit(0);
            }
            self.write_bits(code, len as u8);
        }

        fn finish_rbsp(mut self) -> Vec<u8> {
            // rbsp_trailing_bits: 1 followed by zeros to byte boundary
            self.write_bit(1);
            if self.bits > 0 {
                self.cur <<= 8 - self.bits;
                self.bytes.push(self.cur);
            }
            self.bytes
        }
    }

    fn build_h264_sps(id: u32, width_mbs: u32, height_mbs: u32, sar_idc: Option<u8>) -> Vec<u8> {
        let mut bw = BitWriter::new();
        bw.write_bits(66, 8); // Baseline profile
        bw.write_bits(0xC0, 8); // constraint flags
        bw.write_bits(30, 8); // level 3.0
        bw.write_ue(id);
        bw.write_ue(0); // log2_max_frame_num_minus4
        bw.write_ue(0); // pic_order_cnt_type
        bw.write_ue(0); // log2_max_pic_order_cnt_lsb_minus4
        bw.write_ue(1); // max_num_ref_frames
        bw.write_bit(0); // gaps_in_frame_num_value_allowed_flag
        bw.write_ue(width_mbs - 1);
        bw.write_ue(height_mbs - 1);
        bw.write_bit(1); // frame_mbs_only_flag
        bw.write_bit(0); // direct_8x8_inference_flag
        bw.write_bit(0); // frame_cropping_flag
        if let Some(idc) = sar_idc {
            bw.write_bit(1); // vui_parameters_present_flag
            bw.write_bit(1); // aspect_ratio_info_present_flag
            bw.write_bits(idc as u32, 8);
            bw.write_bit(0); // overscan_info_present_flag
            bw.write_bit(1); // video_signal_type_present_flag
            bw.write_bits(5, 3); // video_format = unspecified
            bw.write_bit(0); // video_full_range_flag = limited
            bw.write_bit(1); // colour_description_present_flag
            bw.write_bits(1, 8); // BT.709 primaries
            bw.write_bits(1, 8); // BT.709 transfer
            bw.write_bits(1, 8); // BT.709 matrix
        } else {
            bw.write_bit(0); // vui_parameters_present_flag
        }
        let mut nal = vec![0x67]; // NAL_SPS
        nal.extend_from_slice(&bw.finish_rbsp());
        nal
    }

    fn build_h264_pps(pps_id: u32, sps_id: u32) -> Vec<u8> {
        let mut bw = BitWriter::new();
        bw.write_ue(pps_id);
        bw.write_ue(sps_id);
        let mut nal = vec![0x68]; // NAL_PPS
        nal.extend_from_slice(&bw.finish_rbsp());
        nal
    }

    fn build_h264_idr_slice(pps_id: u32) -> Vec<u8> {
        let mut bw = BitWriter::new();
        bw.write_ue(0); // first_mb_in_slice
        bw.write_ue(7); // slice_type = I
        bw.write_ue(pps_id);
        let mut nal = vec![0x65]; // NAL_SLICE_IDR
        nal.extend_from_slice(&bw.finish_rbsp());
        nal
    }

    #[test]
    fn test_h264_annexb_geometry_and_xvc_conversion() {
        let mut hh = hxxx_helper_init(VLC_CODEC_H264, 0, 4).unwrap();
        let sps = build_h264_sps(0, 40, 30, Some(14)); // 640x480, SAR 4:3, BT.709
        let pps = build_h264_pps(0, 0);

        let mut extra = Vec::new();
        extra.extend_from_slice(&ANNEXB_STARTCODE4);
        extra.extend_from_slice(&sps);
        extra.extend_from_slice(&ANNEXB_STARTCODE4);
        extra.extend_from_slice(&pps);

        hxxx_helper_set_extra(&mut hh, &extra).unwrap();
        assert!(hxxx_helper_has_config(&hh));
        assert!(hxxx_helper_has_new_config(&hh));

        let size = hxxx_helper_get_current_picture_size(&hh).unwrap();
        assert_eq!(size.width, 640);
        assert_eq!(size.height, 480);
        assert_eq!(size.visible_width, 640);
        assert_eq!(size.visible_height, 480);
        assert_eq!(hxxx_helper_get_current_sar(&hh), Some((4, 3)));
        assert_eq!(hxxx_helper_get_current_profile_level(&hh), Some((66, 30)));
        assert_eq!(hxxx_helper_get_chroma_chroma(&hh), Some((1, 8, 8)));

        let col = hxxx_helper_get_colorimetry(&hh).unwrap();
        assert_eq!(col.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(col.transfer, VideoTransferFunc::Bt709);
        assert_eq!(col.colorspace, VideoColorSpace::Bt709);
        assert_eq!(col.full_range, VideoColorRange::Limited);

        let avcc = hxxx_helper_get_extradata_block(&hh).unwrap();
        assert_eq!(avcc.data[0], 0x01);
        assert_eq!(avcc.data[1], 66);

        let slice = build_h264_idr_slice(0);
        let mut annexb_frame = Vec::new();
        annexb_frame.extend_from_slice(&ANNEXB_STARTCODE4);
        annexb_frame.extend_from_slice(&slice);
        let out = hxxx_helper_process_block(&mut hh, VlcFrame::new(annexb_frame)).unwrap();
        assert_eq!(out.data.len(), 4 + slice.len());
        assert_eq!(u32::from_be_bytes(out.data[..4].try_into().unwrap()) as usize, slice.len());
        assert_eq!(&out.data[4..], slice.as_slice());
    }

    #[test]
    fn test_h264_avcc_to_annexb_and_short_length_rejection() {
        let mut hh_src = hxxx_helper_init(VLC_CODEC_H264, 0, 4).unwrap();
        let sps = build_h264_sps(0, 20, 15, None);
        let pps = build_h264_pps(0, 0);
        let mut annexb_extra = Vec::new();
        annexb_extra.extend_from_slice(&ANNEXB_STARTCODE4);
        annexb_extra.extend_from_slice(&sps);
        annexb_extra.extend_from_slice(&ANNEXB_STARTCODE4);
        annexb_extra.extend_from_slice(&pps);
        hxxx_helper_set_extra(&mut hh_src, &annexb_extra).unwrap();
        let mut avcc = hxxx_helper_get_extradata_block(&hh_src).unwrap().data;

        let mut hh_dst = hxxx_helper_init(VLC_CODEC_H264, 0, 0).unwrap();
        hxxx_helper_set_extra(&mut hh_dst, &avcc).unwrap();
        assert_eq!(hh_dst.i_input_nal_length_size, 4);

        let slice = build_h264_idr_slice(0);
        let mut xvc_pkt = (slice.len() as u32).to_be_bytes().to_vec();
        xvc_pkt.extend_from_slice(&slice);
        let out = hxxx_helper_process_block(&mut hh_dst, VlcFrame::new(xvc_pkt)).unwrap();
        assert!(out.data.starts_with(&ANNEXB_STARTCODE4));
        assert_eq!(&out.data[4..], slice.as_slice());

        // Upstream rejects nal_length_size < 4 when output is AnnexB.
        avcc[4] = 0xFD; // lengthSizeMinusOne = 1 (2 bytes)
        assert!(hxxx_helper_set_extra(&mut hh_dst, &avcc).is_err());
    }

    #[test]
    fn test_h264_multi_sps_switch() {
        let mut hh = hxxx_helper_init(VLC_CODEC_H264, 0, 0).unwrap();
        let sps0 = build_h264_sps(0, 40, 30, None);
        let sps1 = build_h264_sps(1, 80, 45, None);
        let pps0 = build_h264_pps(0, 0);
        let pps1 = build_h264_pps(1, 1);

        hxxx_helper_process_nal(&mut hh, &sps0).unwrap();
        hxxx_helper_process_nal(&mut hh, &sps1).unwrap();
        hxxx_helper_process_nal(&mut hh, &pps0).unwrap();
        hxxx_helper_process_nal(&mut hh, &pps1).unwrap();

        let slice_pps0 = build_h264_idr_slice(0);
        let mut buf0 = ANNEXB_STARTCODE4.to_vec();
        buf0.extend_from_slice(&slice_pps0);
        hxxx_helper_process_buffer(&mut hh, &buf0).unwrap();
        assert!(hxxx_helper_has_new_config(&hh));
        assert_eq!(hxxx_helper_get_current_picture_size(&hh).unwrap().width, 640);

        let slice_pps1 = build_h264_idr_slice(1);
        let mut buf1 = ANNEXB_STARTCODE4.to_vec();
        buf1.extend_from_slice(&slice_pps1);
        hxxx_helper_process_buffer(&mut hh, &buf1).unwrap();
        assert!(hxxx_helper_has_new_config(&hh));
        assert_eq!(hxxx_helper_get_current_picture_size(&hh).unwrap().width, 1280);
    }

    #[test]
    fn test_hevc_hvcc_colorimetry_and_sei_clean() {
        let vps = vec![0x40, 0x01, 0x0C, 0x01, 0xFF, 0xFF];

        let mut sps_bw = BitWriter::new();
        sps_bw.write_bits(0, 4); // vps_id
        sps_bw.write_bits(0, 3); // max_sub_layers_minus1
        sps_bw.write_bit(1); // temporal_id_nesting_flag
        sps_bw.write_bits(0, 2); // profile_space
        sps_bw.write_bit(0); // tier_flag
        sps_bw.write_bits(2, 5); // Main 10
        sps_bw.write_bits(0x6000_0000, 32);
        sps_bw.write_bits(0x9000, 16);
        sps_bw.write_bits(0, 32);
        sps_bw.write_bits(153, 8); // level 5.1
        sps_bw.write_ue(0); // sps_id
        sps_bw.write_ue(1); // chroma_format_idc = 4:2:0
        sps_bw.write_ue(1920);
        sps_bw.write_ue(1088);
        sps_bw.write_bit(1); // conformance_window_flag
        sps_bw.write_ue(0);
        sps_bw.write_ue(0);
        sps_bw.write_ue(0);
        sps_bw.write_ue(4); // bottom crop = 4 * 2 = 8 -> 1080
        sps_bw.write_ue(2); // bit_depth_luma_minus8 = 2 (10-bit)
        sps_bw.write_ue(2); // bit_depth_chroma_minus8 = 2 (10-bit)
        sps_bw.write_ue(4); // log2_max_poc_lsb_minus4
        sps_bw.write_bit(1); // sub_layer_ordering_info_present_flag
        sps_bw.write_ue(4);
        sps_bw.write_ue(2);
        sps_bw.write_ue(0);
        sps_bw.write_ue(0);
        sps_bw.write_ue(2);
        sps_bw.write_ue(0);
        sps_bw.write_ue(2);
        sps_bw.write_ue(1);
        sps_bw.write_ue(1);
        sps_bw.write_bit(0); // scaling_list_enabled
        sps_bw.write_bit(0); // amp_enabled
        sps_bw.write_bit(1); // sao_enabled
        sps_bw.write_bit(0); // pcm_enabled
        sps_bw.write_ue(0); // num_short_term_ref_pic_sets
        sps_bw.write_bit(0); // long_term_ref_pics_present
        sps_bw.write_bit(1); // temporal_mvp
        sps_bw.write_bit(1); // strong_intra_smoothing
        sps_bw.write_bit(1); // vui_parameters_present_flag
        sps_bw.write_bit(1); // aspect_ratio_info_present_flag
        sps_bw.write_bits(1, 8); // 1:1
        sps_bw.write_bit(0); // overscan_info_present
        sps_bw.write_bit(1); // video_signal_type_present
        sps_bw.write_bits(5, 3);
        sps_bw.write_bit(0); // limited
        sps_bw.write_bit(1); // colour_description_present
        sps_bw.write_bits(9, 8); // BT.2020
        sps_bw.write_bits(16, 8); // SMPTE ST 2084 (PQ)
        sps_bw.write_bits(9, 8); // BT.2020
        let mut sps = vec![0x42, 0x01];
        sps.extend_from_slice(&sps_bw.finish_rbsp());

        let mut pps_bw = BitWriter::new();
        pps_bw.write_ue(0);
        pps_bw.write_ue(0);
        let mut pps = vec![0x44, 0x01];
        pps.extend_from_slice(&pps_bw.finish_rbsp());

        let mut hh_src = hxxx_helper_init(VLC_CODEC_HEVC, 0, 4).unwrap();
        hxxx_helper_process_nal(&mut hh_src, &vps).unwrap();
        hxxx_helper_process_nal(&mut hh_src, &sps).unwrap();
        hxxx_helper_process_nal(&mut hh_src, &pps).unwrap();
        let pref_sei = vec![(39 << 1), 0x01, 0x04, 0x01, 0x80];
        hxxx_helper_process_nal(&mut hh_src, &pref_sei).unwrap();
        assert!(hxxx_helper_has_config(&hh_src));
        let hvcc = hxxx_helper_get_extradata_block(&hh_src).unwrap().data;

        let mut hh = hxxx_helper_init(VLC_CODEC_HEVC, 0, 0).unwrap();
        hxxx_helper_set_extra(&mut hh, &hvcc).unwrap();
        assert!(hxxx_helper_has_config(&hh));
        assert_eq!(hh.i_input_nal_length_size, 4);

        let size = hxxx_helper_get_current_picture_size(&hh).unwrap();
        assert_eq!(size.width, 1920);
        assert_eq!(size.height, 1088);
        assert_eq!(size.visible_width, 1920);
        assert_eq!(size.visible_height, 1080);
        assert_eq!(hxxx_helper_get_chroma_chroma(&hh), Some((1, 10, 10)));
        assert_eq!(hxxx_helper_get_current_profile_level(&hh), Some((2, 153)));

        let col = hxxx_helper_get_colorimetry(&hh).unwrap();
        assert_eq!(col.primaries, VideoColorPrimaries::Bt2020);
        assert_eq!(col.transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(col.colorspace, VideoColorSpace::Bt2020);
        assert_eq!(col.full_range, VideoColorRange::Limited);

        let chain = hxxx_helper_get_extradata_chain(&hh).unwrap();
        assert_eq!(chain.len(), 3);
        assert!(chain[0].data.starts_with(&ANNEXB_STARTCODE4));

        // Transitioning to a VCL NAL after PREF_SEI clears SEI on the subsequent VCL/PREF_SEI.
        let idr_nal = vec![(19 << 1), 0x01, 0xAF];
        hxxx_helper_process_nal(&mut hh, &idr_nal).unwrap();
        hxxx_helper_process_nal(&mut hh, &pref_sei).unwrap();
        if let HxxxHelperCodecState::Hevc(ref hevc) = hh.state {
            assert_eq!(hevc.i_sei_count, 1);
        }

        hxxx_helper_clean(&mut hh);
        assert!(!hxxx_helper_has_config(&hh));
    }
}
