//! Pure-Rust port of `videolan/vlc` `modules/packetizer/av1.c` (AV1 video packetizer).
//!
//! Upstream source: `modules/packetizer/av1.c`
//! Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later (see upstream COPYING).

use std::collections::VecDeque;

use crate::prelude::*;

/// FourCC for AV1 video (`av01`).
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");

/// Frame/block flags matching `include/vlc_frame.h` / `include/vlc_block.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 0x0040;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;
pub const BLOCK_FLAG_DROP: u32 = 1 << BLOCK_FLAG_PRIVATE_SHIFT;

/// AV1 profiles (`modules/packetizer/av1.h`).
pub const AV1_PROFILE_MAIN: i32 = 0;
pub const AV1_PROFILE_HIGH: i32 = 1;
pub const AV1_PROFILE_PROFESSIONNAL: i32 = 2;

const SELECT_SCREEN_CONTENT_TOOLS: u8 = 2;
const SELECT_INTEGER_MV: u8 = 2;
const AV1_OPERATING_POINTS_COUNT: usize = 32;

/// AV1 OBU types (`modules/packetizer/av1_obu.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
pub enum Av1ObuType {
    Reserved0 = 0,
    SequenceHeader = 1,
    TemporalDelimiter = 2,
    FrameHeader = 3,
    TileGroup = 4,
    Metadata = 5,
    Frame = 6,
    RedundantFrameHeader = 7,
    TileList = 8,
    Reserved9 = 9,
    Reserved10 = 10,
    Reserved11 = 11,
    Reserved12 = 12,
    Reserved13 = 13,
    Reserved14 = 14,
    Padding = 15,
}

impl Av1ObuType {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x0F {
            0 => Self::Reserved0,
            1 => Self::SequenceHeader,
            2 => Self::TemporalDelimiter,
            3 => Self::FrameHeader,
            4 => Self::TileGroup,
            5 => Self::Metadata,
            6 => Self::Frame,
            7 => Self::RedundantFrameHeader,
            8 => Self::TileList,
            9 => Self::Reserved9,
            10 => Self::Reserved10,
            11 => Self::Reserved11,
            12 => Self::Reserved12,
            13 => Self::Reserved13,
            14 => Self::Reserved14,
            _ => Self::Padding,
        }
    }
}

/// AV1 frame types (`modules/packetizer/av1_obu.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
pub enum Av1FrameType {
    Key = 0,
    Inter = 1,
    IntraOnly = 2,
    Switch = 3,
}

impl Av1FrameType {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x03 {
            0 => Self::Key,
            1 => Self::Inter,
            2 => Self::IntraOnly,
            _ => Self::Switch,
        }
    }
}

/// Video color primaries (`vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt709,
    Bt470M,
    Bt470Bg,
    Smpte170,
    Smpte240,
    Bt2020,
    DciP3,
    Ebu3213,
}

/// Video transfer function (`vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Bt709,
    Bt470M,
    Bt470Bg,
    Smpte240,
    Linear,
    Srgb,
    Bt2020,
    SmpteSt2084,
    Hlg,
}

/// Video YCbCr color space (`vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt709,
    Bt601,
    Bt2020,
}

/// Video color range (`vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Limited,
    Full,
}

/// Video elementary stream format properties (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Video,
            codec: VlcFourcc::default(),
            profile: -1,
            level: -1,
            packetized: false,
            video: VideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

impl EsFormat {
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            cat: EsCategory::Video,
            codec,
            ..Self::default()
        }
    }
}

/// Reads an unsigned LEB128 integer of up to 8 bytes (`leb128` in `av1_obu.h`).
pub fn leb128(buf: &[u8]) -> Option<(u64, usize)> {
    let mut val: u64 = 0;
    for (i, &b) in buf.iter().take(8).enumerate() {
        val |= u64::from(b & 0x7F) << (i * 7);
        if (b & 0x80) == 0 {
            return Some((val, i + 1));
        }
    }
    None
}

#[inline]
pub fn av1_obu_get_type(buf: &[u8]) -> Av1ObuType {
    Av1ObuType::from_u8((buf[0] >> 3) & 0x0F)
}

#[inline]
pub fn av1_obu_has_size_field(buf: &[u8]) -> bool {
    (buf[0] & 0x02) != 0
}

#[inline]
pub fn av1_obu_has_extension_field(buf: &[u8]) -> bool {
    (buf[0] & 0x04) != 0
}

#[inline]
pub fn av1_obu_is_valid(buf: &[u8]) -> bool {
    !buf.is_empty() && (buf[0] & 0x81) == 0
}

#[inline]
pub fn av1_obu_is_base_layer(buf: &[u8]) -> bool {
    !av1_obu_has_extension_field(buf) || buf.len() < 2 || (buf[1] >> 3) == 0
}

/// Computes the OBU payload size and LEB128 length (`AV1_OBUSize` in `av1_obu.h`).
pub fn av1_obu_size(buf: &[u8]) -> Option<(u32, usize)> {
    if !av1_obu_has_size_field(buf) {
        let ext = usize::from(av1_obu_has_extension_field(buf));
        if buf.len() < 1 + ext {
            return None;
        }
        let payload = buf.len() - 1 - ext;
        return u32::try_from(payload).ok().map(|s| (s, 0));
    }

    let offset = if av1_obu_has_extension_field(buf) {
        if buf.len() <= 1 {
            return None;
        }
        2
    } else {
        1
    };

    if offset > buf.len() {
        return None;
    }

    let (size, len) = leb128(&buf[offset..])?;
    let size_u32 = u32::try_from(size).ok()?;
    Some((size_u32, len))
}

/// Iterator over OBU units within a byte buffer (`AV1_OBU_iterator_ctx_t`).
#[derive(Debug, Clone)]
pub struct Av1ObuIterator<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Av1ObuIterator<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn next_obu(&mut self) -> Option<&'a [u8]> {
        let remain = &self.data[self.pos..];
        if !av1_obu_is_valid(remain) {
            return None;
        }
        if !av1_obu_has_size_field(remain) {
            self.pos = self.data.len();
            return Some(remain);
        }
        let (obu_size, size_len) = av1_obu_size(remain)?;
        if size_len == 0 {
            return None;
        }
        let ext_len = usize::from(av1_obu_has_extension_field(remain));
        let total_len = 1usize
            .checked_add(ext_len)?
            .checked_add(size_len)?
            .checked_add(obu_size as usize)?;
        if total_len > remain.len() {
            return None;
        }
        let obu = &remain[..total_len];
        self.pos += total_len;
        Some(obu)
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_pos: u8,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_pos: 0,
            error: false,
        }
    }

    fn read_bit(&mut self) -> u32 {
        self.read_bits(1)
    }

    fn read_bits(&mut self, n: u8) -> u32 {
        if n == 0 {
            return 0;
        }
        if n > 32 {
            self.error = true;
            return 0;
        }
        let mut val: u32 = 0;
        for _ in 0..n {
            if self.byte_pos >= self.data.len() {
                self.error = true;
                return 0;
            }
            let bit = u32::from((self.data[self.byte_pos] >> (7 - self.bit_pos)) & 1);
            val = (val << 1) | bit;
            self.bit_pos += 1;
            if self.bit_pos == 8 {
                self.bit_pos = 0;
                self.byte_pos += 1;
            }
        }
        val
    }

    fn skip_bits(&mut self, n: usize) {
        for _ in 0..n {
            let _ = self.read_bit();
        }
    }

    fn read_uvlc(&mut self) -> u32 {
        let mut leading_zeros: u8 = 0;
        loop {
            let done = self.read_bit();
            if self.error {
                return 0;
            }
            if done != 0 {
                break;
            }
            leading_zeros = leading_zeros.saturating_add(1);
            if leading_zeros >= 32 {
                return u32::MAX;
            }
        }
        if leading_zeros == 0 {
            return 0;
        }
        let val = self.read_bits(leading_zeros);
        ((1u32 << leading_zeros).wrapping_sub(1)).wrapping_add(val)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Av1HeaderInfo {
    obu_type: u8,
    temporal_id: u8,
    spatial_id: u8,
}

fn av1_read_header(bs: &mut BitReader<'_>) -> Option<Av1HeaderInfo> {
    if bs.read_bit() != 0 {
        return None;
    }
    let obu_type = bs.read_bits(4) as u8;
    let obu_extension_flag = bs.read_bit();
    let obu_has_size_field = bs.read_bit();
    if bs.read_bit() != 0 {
        return None;
    }
    let mut temporal_id = 0;
    let mut spatial_id = 0;
    if obu_extension_flag != 0 {
        temporal_id = bs.read_bits(3) as u8;
        spatial_id = bs.read_bits(2) as u8;
        bs.skip_bits(3);
    }
    if obu_has_size_field != 0 {
        for i in 0..8u8 {
            let v = bs.read_bits(8);
            if (v & 0x80) == 0 {
                break;
            }
            if i == 7 {
                return None;
            }
        }
    }
    if bs.error {
        return None;
    }
    Some(Av1HeaderInfo {
        obu_type,
        temporal_id,
        spatial_id,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Av1TimingInfo {
    num_units_in_display_tick: u32,
    time_scale: u32,
    equal_picture_interval: bool,
    num_ticks_per_picture_minus_1: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Av1DecoderModelInfo {
    buffer_delay_length_minus_1: u8,
    num_units_in_decoding_tick: u32,
    buffer_removal_time_length_minus_1: u8,
    frame_presentation_time_length_minus_1: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Av1OperatingParametersInfo {
    decoder_buffer_delay: u32,
    encoder_buffer_delay: u32,
    low_delay_mode_flag: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Av1OperatingPoint {
    operating_point_idc: u16,
    seq_level_idx: u8,
    seq_tier: u8,
    decoder_model_present_for_this_op: bool,
    operating_parameters_info: Av1OperatingParametersInfo,
    initial_display_delay_present_for_this_op: bool,
    initial_display_delay_minus_1: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Av1ColorConfig {
    high_bitdepth: bool,
    twelve_bit: bool,
    mono_chrome: bool,
    color_description_present_flag: bool,
    color_primaries: u8,
    transfer_characteristics: u8,
    matrix_coefficients: u8,
    color_range: bool,
    subsampling_x: u8,
    subsampling_y: u8,
    chroma_sample_position: u8,
    separate_uv_delta_q: bool,
}

fn av1_parse_color_config(bs: &mut BitReader<'_>, seq_profile: u8) -> Av1ColorConfig {
    let mut cc = Av1ColorConfig::default();
    cc.high_bitdepth = bs.read_bit() != 0;
    if seq_profile == 2 && cc.high_bitdepth {
        cc.twelve_bit = bs.read_bit() != 0;
    }
    if seq_profile != 1 {
        cc.mono_chrome = bs.read_bit() != 0;
    }
    let bit_depth = if cc.twelve_bit {
        12
    } else if cc.high_bitdepth {
        10
    } else {
        8
    };

    cc.color_description_present_flag = bs.read_bit() != 0;
    if cc.color_description_present_flag {
        cc.color_primaries = bs.read_bits(8) as u8;
        cc.transfer_characteristics = bs.read_bits(8) as u8;
        cc.matrix_coefficients = bs.read_bits(8) as u8;
    } else {
        cc.color_primaries = 2;
        cc.transfer_characteristics = 2;
        cc.matrix_coefficients = 2;
    }

    if cc.mono_chrome {
        cc.color_range = bs.read_bit() != 0;
        cc.subsampling_x = 1;
        cc.subsampling_y = 1;
    } else if cc.color_primaries == 1
        && cc.transfer_characteristics == 13
        && cc.matrix_coefficients == 0
    {
        cc.color_range = true;
        cc.subsampling_x = 0;
        cc.subsampling_y = 0;
    } else {
        cc.color_range = bs.read_bit() != 0;
        if seq_profile > 1 {
            if bit_depth == 12 {
                cc.subsampling_x = bs.read_bit() as u8;
                cc.subsampling_y = if cc.subsampling_x != 0 {
                    bs.read_bit() as u8
                } else {
                    0
                };
            } else {
                cc.subsampling_x = 1;
                cc.subsampling_y = 0;
            }
        } else if seq_profile == 1 {
            cc.subsampling_x = 0;
            cc.subsampling_y = 0;
        } else {
            cc.subsampling_x = 1;
            cc.subsampling_y = 1;
        }

        if cc.subsampling_x != 0 && cc.subsampling_y != 0 {
            cc.chroma_sample_position = bs.read_bits(2) as u8;
        }
    }

    cc.separate_uv_delta_q = bs.read_bit() != 0;
    cc
}

fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::Bt470M,
        5 => VideoColorPrimaries::Bt470Bg,
        6 => VideoColorPrimaries::Smpte170,
        7 => VideoColorPrimaries::Smpte240,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => VideoColorPrimaries::Ebu3213,
        _ => VideoColorPrimaries::Undef,
    }
}

fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 | 6 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => VideoTransferFunc::Bt2020,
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

/// Parsed AV1 sequence header OBU (`av1_OBU_sequence_header_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Av1SequenceHeader {
    obu_header: Av1HeaderInfo,
    seq_profile: u8,
    still_picture: bool,
    reduced_still_picture_header: bool,
    timing_info_present_flag: bool,
    timing_info: Av1TimingInfo,
    decoder_model_info_present_flag: bool,
    decoder_model_info: Av1DecoderModelInfo,
    initial_display_delay_present_flag: bool,
    operating_points_cnt_minus_1: u8,
    operating_points: [Av1OperatingPoint; AV1_OPERATING_POINTS_COUNT],
    max_frame_width_minus_1: u32,
    max_frame_height_minus_1: u32,
    frame_id_numbers_present_flag: bool,
    delta_frame_id_length_minus_2: u8,
    additional_frame_id_length_minus_1: u8,
    use_128x128_superblock: bool,
    enable_filter_intra: bool,
    enable_intra_edge_filter: bool,
    enable_interintra_compound: bool,
    enable_masked_compound: bool,
    enable_warped_motion: bool,
    enable_dual_filter: bool,
    enable_order_hint: bool,
    enable_jnt_comp: bool,
    enable_ref_frame_mvs: bool,
    seq_force_screen_content_tools: u8,
    seq_force_integer_mv: u8,
    order_hint_bits_minus_1: u8,
    enable_superres: bool,
    enable_cdef: bool,
    enable_restoration: bool,
    color_config: Av1ColorConfig,
    film_grain_params_present: bool,
}

impl Av1SequenceHeader {
    /// Parses an AV1 sequence header OBU (`AV1_OBU_parse_sequence_header`).
    pub fn parse(data: &[u8]) -> Option<Self> {
        let mut bs = BitReader::new(data);
        let obu_header = av1_read_header(&mut bs)?;

        let seq_profile = bs.read_bits(3) as u8;
        let still_picture = bs.read_bit() != 0;
        let reduced_still_picture_header = bs.read_bit() != 0;

        let mut timing_info_present_flag = false;
        let mut timing_info = Av1TimingInfo::default();
        let mut decoder_model_info_present_flag = false;
        let mut decoder_model_info = Av1DecoderModelInfo::default();
        let mut initial_display_delay_present_flag = false;
        let mut operating_points_cnt_minus_1 = 0u8;
        let mut operating_points: [Av1OperatingPoint; AV1_OPERATING_POINTS_COUNT] =
            std::array::from_fn(|_| Av1OperatingPoint::default());

        if reduced_still_picture_header {
            operating_points[0].seq_level_idx = bs.read_bits(5) as u8;
        } else {
            timing_info_present_flag = bs.read_bit() != 0;
            if timing_info_present_flag {
                timing_info.num_units_in_display_tick = bs.read_bits(32);
                timing_info.time_scale = bs.read_bits(32);
                timing_info.equal_picture_interval = bs.read_bit() != 0;
                if timing_info.equal_picture_interval {
                    timing_info.num_ticks_per_picture_minus_1 = bs.read_uvlc();
                }
                decoder_model_info_present_flag = bs.read_bit() != 0;
                if decoder_model_info_present_flag {
                    decoder_model_info.buffer_delay_length_minus_1 = bs.read_bits(5) as u8;
                    decoder_model_info.num_units_in_decoding_tick = bs.read_bits(32);
                    decoder_model_info.buffer_removal_time_length_minus_1 = bs.read_bits(5) as u8;
                    decoder_model_info.frame_presentation_time_length_minus_1 =
                        bs.read_bits(5) as u8;
                }
            }

            initial_display_delay_present_flag = bs.read_bit() != 0;
            operating_points_cnt_minus_1 = bs.read_bits(5) as u8;
            for op in operating_points
                .iter_mut()
                .take(usize::from(operating_points_cnt_minus_1) + 1)
            {
                op.operating_point_idc = bs.read_bits(12) as u16;
                op.seq_level_idx = bs.read_bits(5) as u8;
                if op.seq_level_idx > 7 {
                    op.seq_tier = bs.read_bit() as u8;
                }
                if decoder_model_info_present_flag {
                    op.decoder_model_present_for_this_op = bs.read_bit() != 0;
                    if op.decoder_model_present_for_this_op {
                        let bits = 1 + decoder_model_info.buffer_delay_length_minus_1;
                        op.operating_parameters_info.decoder_buffer_delay = bs.read_bits(bits);
                        op.operating_parameters_info.encoder_buffer_delay = bs.read_bits(bits);
                        op.operating_parameters_info.low_delay_mode_flag = bs.read_bit() != 0;
                    }
                }
                if initial_display_delay_present_flag {
                    op.initial_display_delay_present_for_this_op = bs.read_bit() != 0;
                    if op.initial_display_delay_present_for_this_op {
                        op.initial_display_delay_minus_1 = bs.read_bits(4) as u8;
                    }
                }
            }
        }

        let frame_width_bits_minus_1 = bs.read_bits(4) as u8;
        let frame_height_bits_minus_1 = bs.read_bits(4) as u8;
        let max_frame_width_minus_1 = bs.read_bits(1 + frame_width_bits_minus_1);
        let max_frame_height_minus_1 = bs.read_bits(1 + frame_height_bits_minus_1);

        let mut frame_id_numbers_present_flag = false;
        let mut delta_frame_id_length_minus_2 = 0u8;
        let mut additional_frame_id_length_minus_1 = 0u8;
        if !reduced_still_picture_header {
            frame_id_numbers_present_flag = bs.read_bit() != 0;
            if frame_id_numbers_present_flag {
                delta_frame_id_length_minus_2 = bs.read_bits(4) as u8;
                additional_frame_id_length_minus_1 = bs.read_bits(3) as u8;
            }
        }

        let use_128x128_superblock = bs.read_bit() != 0;
        let enable_filter_intra = bs.read_bit() != 0;
        let enable_intra_edge_filter = bs.read_bit() != 0;

        let mut enable_interintra_compound = false;
        let mut enable_masked_compound = false;
        let mut enable_warped_motion = false;
        let mut enable_dual_filter = false;
        let mut enable_order_hint = false;
        let mut enable_jnt_comp = false;
        let mut enable_ref_frame_mvs = false;
        let mut seq_force_screen_content_tools = SELECT_SCREEN_CONTENT_TOOLS;
        let mut seq_force_integer_mv = SELECT_INTEGER_MV;
        let mut order_hint_bits_minus_1 = 0u8;

        if !reduced_still_picture_header {
            enable_interintra_compound = bs.read_bit() != 0;
            enable_masked_compound = bs.read_bit() != 0;
            enable_warped_motion = bs.read_bit() != 0;
            enable_dual_filter = bs.read_bit() != 0;
            enable_order_hint = bs.read_bit() != 0;
            if enable_order_hint {
                enable_jnt_comp = bs.read_bit() != 0;
                enable_ref_frame_mvs = bs.read_bit() != 0;
            }
            let seq_choose_screen_content_tools = bs.read_bit() != 0;
            if !seq_choose_screen_content_tools {
                seq_force_screen_content_tools = bs.read_bit() as u8;
            }
            if seq_force_screen_content_tools != 0 {
                let seq_choose_integer_mv = bs.read_bit() != 0;
                if !seq_choose_integer_mv {
                    seq_force_integer_mv = bs.read_bit() as u8;
                }
            }
            if enable_order_hint {
                order_hint_bits_minus_1 = bs.read_bits(3) as u8;
            }
        }

        let enable_superres = bs.read_bit() != 0;
        let enable_cdef = bs.read_bit() != 0;
        let enable_restoration = bs.read_bit() != 0;
        let color_config = av1_parse_color_config(&mut bs, seq_profile);

        if bs.error {
            return None;
        }

        let film_grain_params_present = bs.read_bit() != 0;

        Some(Self {
            obu_header,
            seq_profile,
            still_picture,
            reduced_still_picture_header,
            timing_info_present_flag,
            timing_info,
            decoder_model_info_present_flag,
            decoder_model_info,
            initial_display_delay_present_flag,
            operating_points_cnt_minus_1,
            operating_points,
            max_frame_width_minus_1,
            max_frame_height_minus_1,
            frame_id_numbers_present_flag,
            delta_frame_id_length_minus_2,
            additional_frame_id_length_minus_1,
            use_128x128_superblock,
            enable_filter_intra,
            enable_intra_edge_filter,
            enable_interintra_compound,
            enable_masked_compound,
            enable_warped_motion,
            enable_dual_filter,
            enable_order_hint,
            enable_jnt_comp,
            enable_ref_frame_mvs,
            seq_force_screen_content_tools,
            seq_force_integer_mv,
            order_hint_bits_minus_1,
            enable_superres,
            enable_cdef,
            enable_restoration,
            color_config,
            film_grain_params_present,
        })
    }

    pub fn profile_level(&self) -> (i32, i32, i32) {
        (
            i32::from(self.seq_profile),
            i32::from(self.operating_points[0].seq_level_idx),
            i32::from(self.operating_points[0].seq_tier),
        )
    }

    pub fn frame_max_dimensions(&self) -> (u32, u32) {
        (
            self.max_frame_width_minus_1.saturating_add(1),
            self.max_frame_height_minus_1.saturating_add(1),
        )
    }

    pub fn frame_rate(&self) -> Option<(u32, u32)> {
        if !self.timing_info_present_flag || !self.timing_info.equal_picture_interval {
            return None;
        }
        let num = self
            .timing_info
            .num_ticks_per_picture_minus_1
            .saturating_add(1)
            .saturating_mul(self.timing_info.num_units_in_display_tick);
        Some((num, self.timing_info.time_scale))
    }

    pub fn colorimetry(
        &self,
    ) -> Option<(
        VideoColorPrimaries,
        VideoTransferFunc,
        VideoColorSpace,
        VideoColorRange,
    )> {
        if !self.color_config.color_description_present_flag {
            return None;
        }
        let prim = iso_23001_8_cp_to_vlc_primaries(self.color_config.color_primaries);
        let xfer = iso_23001_8_tc_to_vlc_xfer(self.color_config.transfer_characteristics);
        let space = iso_23001_8_mc_to_vlc_coeffs(self.color_config.matrix_coefficients);
        let range = if self.color_config.color_range {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        };
        Some((prim, xfer, space, range))
    }
}

/// Parsed AV1 frame header OBU (`av1_OBU_frame_header_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Av1FrameHeader {
    frame_type: Av1FrameType,
    show_frame: bool,
}

impl Av1FrameHeader {
    /// Parses an AV1 frame or frame-header OBU (`AV1_OBU_parse_frame_header`).
    pub fn parse(data: &[u8], seq: &Av1SequenceHeader) -> Option<Self> {
        let mut bs = BitReader::new(data);
        let _hdr = av1_read_header(&mut bs)?;

        let (frame_type, show_frame) = if seq.reduced_still_picture_header {
            (Av1FrameType::Key, true)
        } else {
            let show_existing_frame = bs.read_bit() != 0;
            if show_existing_frame {
                let _frame_to_show_map_idx = bs.read_bits(3);
                if seq.decoder_model_info_present_flag && !seq.timing_info.equal_picture_interval {
                    let bits = 1 + seq.decoder_model_info.frame_presentation_time_length_minus_1;
                    let _frame_presentation_time = bs.read_bits(bits);
                }
                if seq.frame_id_numbers_present_flag {
                    let id_len = seq.additional_frame_id_length_minus_1
                        + seq.delta_frame_id_length_minus_2
                        + 3;
                    let _display_frame_id = bs.read_bits(id_len);
                }
                if bs.error {
                    return None;
                }
                (Av1FrameType::Inter, true)
            } else {
                let ft = Av1FrameType::from_u8(bs.read_bits(2) as u8);
                let sf = bs.read_bit() != 0;
                if bs.error {
                    return None;
                }
                (ft, sf)
            }
        };

        Some(Self {
            frame_type,
            show_frame,
        })
    }

    pub fn frame_type(&self) -> Av1FrameType {
        self.frame_type
    }

    pub fn visibility(&self) -> bool {
        self.show_frame
    }
}

/// Builds an ISOBMFF `av1C` `AV1CodecConfigurationRecord` (`AV1_create_DecoderConfigurationRecord`).
pub fn av1_create_decoder_configuration_record(
    seq: &Av1SequenceHeader,
    obus: &[&[u8]],
) -> Vec<u8> {
    let total_obu_bytes: usize = obus.iter().map(|o| o.len()).sum();
    let mut out = Vec::with_capacity(4 + total_obu_bytes);

    let b0: u8 = (1 << 7) | 1; // marker(1)=1 | version(7)=1
    let b1: u8 = ((seq.seq_profile & 0x07) << 5) | (seq.operating_points[0].seq_level_idx & 0x1F);
    let b2: u8 = ((seq.operating_points[0].seq_tier & 0x01) << 7)
        | (u8::from(seq.color_config.high_bitdepth) << 6)
        | (u8::from(seq.color_config.twelve_bit) << 5)
        | (u8::from(seq.color_config.mono_chrome) << 4)
        | ((seq.color_config.subsampling_x & 0x01) << 3)
        | ((seq.color_config.subsampling_y & 0x01) << 2)
        | (seq.color_config.chroma_sample_position & 0x03);
    let b3: u8 = 0x00;

    out.extend_from_slice(&[b0, b1, b2, b3]);
    for obu in obus {
        out.extend_from_slice(obu);
    }
    out
}

#[derive(Debug, Default)]
struct TemporalUnitQueues {
    has_visible_frame: bool,
    pre: Vec<VlcFrame>,
    frame: Vec<VlcFrame>,
    post: Vec<VlcFrame>,
    dts: VlcTick,
    pts: VlcTick,
}

impl TemporalUnitQueues {
    fn new() -> Self {
        Self {
            has_visible_frame: false,
            pre: Vec::new(),
            frame: Vec::new(),
            post: Vec::new(),
            dts: VLC_TICK_INVALID,
            pts: VLC_TICK_INVALID,
        }
    }

    fn record_timestamps(&mut self, frame: &VlcFrame) {
        if self.dts == VLC_TICK_INVALID {
            self.dts = frame.dts;
            self.pts = frame.pts;
        }
    }
}

/// Internal AV1 packetizer state (`av1_sys_t`).
#[derive(Debug)]
struct Av1Sys {
    obus: VecDeque<VlcFrame>,
    sequence_header_block: Option<VlcFrame>,
    sequence_header: Option<Av1SequenceHeader>,
    sequence_header_changed: bool,
    tu: TemporalUnitQueues,
    seen: u32,
    next_block_flags: u32,
}

impl Av1Sys {
    fn new() -> Self {
        Self {
            obus: VecDeque::new(),
            sequence_header_block: None,
            sequence_header: None,
            sequence_header_changed: false,
            tu: TemporalUnitQueues::new(),
            seen: 0,
            next_block_flags: 0,
        }
    }
}

fn chain_gather(mut chain: Vec<VlcFrame>) -> Option<VlcFrame> {
    if chain.is_empty() {
        return None;
    }
    if chain.len() == 1 {
        return chain.pop();
    }
    let total_len: usize = chain.iter().map(|f| f.data.len()).sum();
    let total_duration: VlcTick = chain.iter().fold(0i64, |acc, f| acc.saturating_add(f.length));
    let mut gathered = Vec::with_capacity(total_len);
    for f in &chain {
        gathered.extend_from_slice(&f.data);
    }
    let first = &chain[0];
    let mut out = VlcFrame::new(gathered);
    out.flags = first.flags;
    out.pts = first.pts;
    out.dts = first.dts;
    out.length = total_duration;
    Some(out)
}

/// AV1 video packetizer (`modules/packetizer/av1.c`).
#[derive(Debug)]
pub struct Av1Packetizer {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    sys: Av1Sys,
}

impl Av1Packetizer {
    /// Opens the AV1 packetizer (`Open` in `av1.c`).
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_AV1 {
            return Err(VlcError::Generic("input codec is not AV1".to_string()));
        }
        let mut fmt_out = fmt_in.clone();
        fmt_out.packetized = true;
        Ok(Self {
            fmt_in,
            fmt_out,
            sys: Av1Sys::new(),
        })
    }

    /// Flushes all buffered OBUs and temporal unit queues (`PacketizeFlush` in `av1.c`).
    pub fn flush(&mut self) {
        let _ = self.output_queues(false);

        if self.sys.sequence_header.take().is_some() {
            self.sys.sequence_header_changed = true;
        }
        self.sys.sequence_header_block = None;
        self.sys.obus.clear();

        self.sys.tu.dts = VLC_TICK_INVALID;
        self.sys.tu.pts = VLC_TICK_INVALID;
        self.sys.tu.has_visible_frame = false;
        self.sys.seen = 0;
        self.sys.next_block_flags = BLOCK_FLAG_DISCONTINUITY;
    }

    /// Packetizes OBUs following VLC's `PacketizeOBU(p_dec, pp_block)` contract.
    ///
    /// - Pass `Some(&mut Some(frame))` to feed a frame (consumed into `None` when accepted/dropped).
    /// - Pass `Some(&mut None)` to continue draining OBUs queued inside the previous input frame.
    /// - Pass `None` to drain all buffered OBUs including any trailing temporal unit.
    pub fn packetize(&mut self, mut block_slot: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let has_input = block_slot
            .as_ref()
            .is_some_and(|slot| slot.is_some());

        if has_input {
            let flags = block_slot
                .as_ref()
                .and_then(|s| s.as_ref())
                .map_or(0, |b| b.flags);

            if (flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                // First always drain complete blocks before discontinuity.
                if let Some(drain) = self.packetize(None) {
                    return Some(drain);
                }

                self.flush();

                if (flags & BLOCK_FLAG_CORRUPTED) != 0 {
                    if let Some(slot) = block_slot.as_mut() {
                        **slot = None;
                    }
                    return None;
                }
            }

            if let Some(slot) = block_slot.as_mut() {
                if let Some(b) = slot.take() {
                    if !av1_obu_is_valid(&b.data) {
                        return None;
                    }
                    self.sys.obus.push_back(b);
                }
            }
        }

        let mut output: Option<Vec<VlcFrame>> = None;
        while !self.sys.obus.is_empty() {
            let obu_len = {
                let frag = self.sys.obus.front()?;
                let mut it = Av1ObuIterator::new(&frag.data);
                it.next_obu().map(|obu| obu.len())
            };

            let Some(obu_len) = obu_len else {
                // Invalid OBU header in sequence, discard fragment.
                self.sys.obus.pop_front();
                continue;
            };

            let front_len = self.sys.obus.front().map_or(0, |f| f.data.len());
            let obublock = if obu_len == front_len {
                self.sys.obus.pop_front()?
            } else {
                let frag = self.sys.obus.front_mut()?;
                let mut sub = VlcFrame::new(frag.data[..obu_len].to_vec());
                sub.dts = frag.dts;
                sub.pts = frag.pts;
                sub.flags = frag.flags;
                frag.data.drain(..obu_len);
                frag.flags = 0;
                frag.dts = VLC_TICK_INVALID;
                frag.pts = VLC_TICK_INVALID;
                sub
            };

            output = self.parse_obu_block(obublock);
            if output.is_some() {
                break;
            }
        }

        if output.is_none() && block_slot.is_none() {
            let valid = self.sys.sequence_header_block.is_some();
            let chain = self.output_queues(valid);
            if !chain.is_empty() {
                output = Some(chain);
            }
        }

        if let Some(chain) = output {
            let gathered = self.gather_and_validate_chain(chain);
            self.update_decoder_format();
            return gathered;
        }

        None
    }

    /// Convenience helper: feeds a single input frame and collects all ready output frames.
    pub fn packetize_frame(&mut self, frame: VlcFrame) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        let mut slot = Some(frame);
        while slot.is_some() {
            if let Some(pkt) = self.packetize(Some(&mut slot)) {
                out.push(pkt);
            } else if slot.is_some() {
                // Safety valve if a frame could not be consumed.
                break;
            }
        }
        while let Some(pkt) = self.packetize(Some(&mut None)) {
            out.push(pkt);
        }
        out
    }

    /// Convenience helper: drains any remaining buffered temporal unit at EOS.
    pub fn drain(&mut self) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        while let Some(pkt) = self.packetize(None) {
            out.push(pkt);
        }
        out
    }

    fn update_decoder_format(&mut self) {
        let Some(seq) = self.sys.sequence_header.as_ref() else {
            return;
        };

        if self.fmt_in.profile < AV1_PROFILE_MAIN {
            let (profile, level, _tier) = seq.profile_level();
            if self.fmt_out.profile != profile || self.fmt_out.level != level {
                self.fmt_out.profile = profile;
                self.fmt_out.level = level;
            }
        }

        let (wnum, hden) = seq.frame_max_dimensions();
        if (self.fmt_in.video.visible_height == 0
            || self.fmt_in.video.visible_width == 0
            || self.sys.sequence_header_changed)
            && (self.fmt_out.video.visible_width != wnum
                || self.fmt_out.video.visible_height != hden)
        {
            self.fmt_out.video.width = wnum;
            self.fmt_out.video.visible_width = wnum;
            self.fmt_out.video.height = hden;
            self.fmt_out.video.visible_height = hden;
        }

        if self.fmt_in.video.frame_rate == 0 || self.fmt_in.video.frame_rate_base == 0 {
            if let Some((fr_num, fr_den)) = seq.frame_rate() {
                if self.fmt_out.video.frame_rate != fr_num
                    || self.fmt_out.video.frame_rate_base != fr_den
                {
                    self.fmt_out.video.frame_rate = fr_num;
                    self.fmt_out.video.frame_rate_base = fr_den;
                }
            }
        }

        if self.fmt_in.video.primaries == VideoColorPrimaries::Undef {
            if let Some((prim, xfer, space, full)) = seq.colorimetry() {
                if prim != VideoColorPrimaries::Undef
                    && (self.fmt_out.video.primaries != prim
                        || self.fmt_out.video.transfer != xfer
                        || self.fmt_out.video.space != space)
                {
                    self.fmt_out.video.primaries = prim;
                    self.fmt_out.video.transfer = xfer;
                    self.fmt_out.video.space = space;
                    self.fmt_out.video.color_range = full;
                }
            }
        }

        if self.sys.sequence_header_changed && !self.fmt_out.extra.is_empty() {
            self.fmt_out.extra.clear();
        }

        if self.fmt_out.extra.len() <= 4 {
            self.fmt_out.extra.clear();
            if let Some(seq_block) = self.sys.sequence_header_block.as_ref() {
                self.fmt_out.extra =
                    av1_create_decoder_configuration_record(seq, &[&seq_block.data]);
            }
        }

        self.sys.sequence_header_changed = false;
    }

    fn output_queues(&mut self, valid: bool) -> Vec<VlcFrame> {
        let mut output = Vec::new();
        let mut flags = 0u32;

        if !self.sys.tu.pre.is_empty() {
            output.append(&mut self.sys.tu.pre);
        }

        if !self.sys.tu.frame.is_empty() {
            flags |= self.sys.tu.frame[0].flags;
            output.append(&mut self.sys.tu.frame);
        }

        if !self.sys.tu.post.is_empty() {
            output.append(&mut self.sys.tu.post);
        }

        if let Some(first) = output.first_mut() {
            first.dts = self.sys.tu.dts;
            first.pts = self.sys.tu.pts;
            first.flags |= flags;
            if !valid {
                first.flags |= BLOCK_FLAG_DROP;
            } else {
                first.flags |= self.sys.next_block_flags;
                self.sys.next_block_flags = 0;
            }
        }

        self.sys.tu.has_visible_frame = false;
        self.sys.tu.dts = VLC_TICK_INVALID;
        self.sys.tu.pts = VLC_TICK_INVALID;
        self.sys.seen = 0;

        output
    }

    fn gather_and_validate_chain(&self, output_chain: Vec<VlcFrame>) -> Option<VlcFrame> {
        if output_chain.is_empty() {
            return None;
        }
        if (output_chain[0].flags & BLOCK_FLAG_DROP) != 0 {
            return None;
        }
        let gathered = chain_gather(output_chain)?;
        if (gathered.flags & BLOCK_FLAG_DROP) != 0 {
            return None;
        }
        Some(gathered)
    }

    fn parse_obu_block(&mut self, mut obu: VlcFrame) -> Option<Vec<VlcFrame>> {
        if obu.data.is_empty() {
            return None;
        }

        let mut output: Option<Vec<VlcFrame>> = None;
        let obu_type = av1_obu_get_type(&obu.data);
        let base_layer = av1_obu_is_base_layer(&obu.data);

        match obu_type {
            Av1ObuType::SequenceHeader => {
                if !self.sys.tu.frame.is_empty() || !self.sys.tu.post.is_empty() {
                    let valid = self.sys.sequence_header.is_some();
                    let chain = self.output_queues(valid);
                    if !chain.is_empty() {
                        output = Some(chain);
                    }
                }

                if base_layer {
                    let differs = self
                        .sys
                        .sequence_header_block
                        .as_ref()
                        .map_or(true, |prev| prev.data != obu.data);
                    if differs {
                        self.sys.sequence_header_block = Some(obu.clone());
                    }

                    if let Some(new_seq_header) = Av1SequenceHeader::parse(&obu.data) {
                        let changed = self
                            .sys
                            .sequence_header
                            .as_ref()
                            .map_or(true, |cur| cur != &new_seq_header);
                        if changed {
                            if self.sys.sequence_header.is_some() {
                                self.sys.sequence_header_changed = true;
                            }
                            self.sys.sequence_header = Some(new_seq_header);
                        }
                    }
                }

                self.sys.tu.record_timestamps(&obu);
                self.sys.tu.pre.push(obu);
            }

            Av1ObuType::TemporalDelimiter => {
                let valid = self.sys.sequence_header_block.is_some();
                let chain = self.output_queues(valid);
                if !chain.is_empty() {
                    output = Some(chain);
                }
                self.sys.tu.record_timestamps(&obu);
                self.sys.tu.pre.push(obu);
            }

            Av1ObuType::Frame | Av1ObuType::FrameHeader => {
                if base_layer {
                    if let Some(seq) = self.sys.sequence_header.as_ref() {
                        if let Some(fh) = Av1FrameHeader::parse(&obu.data, seq) {
                            // Matches upstream C `p_sys->i_seen & AV1_OBU_TEMPORAL_DELIMITER`.
                            if (self.sys.seen & u32::from(Av1ObuType::TemporalDelimiter as u8)) != 0
                                && self.sys.tu.has_visible_frame
                            {
                                let chain = self.output_queues(true);
                                if !chain.is_empty() {
                                    output = Some(chain);
                                }
                            }

                            match fh.frame_type() {
                                Av1FrameType::Key | Av1FrameType::IntraOnly => {
                                    obu.flags |= BLOCK_FLAG_TYPE_I;
                                }
                                Av1FrameType::Inter => {
                                    obu.flags |= BLOCK_FLAG_TYPE_P;
                                }
                                Av1FrameType::Switch => {}
                            }

                            self.sys.tu.has_visible_frame |= fh.visibility();
                        }
                    }
                }

                if output.is_none() && !self.sys.tu.post.is_empty() {
                    let valid = self.sys.sequence_header.is_some();
                    let chain = self.output_queues(valid);
                    if !chain.is_empty() {
                        output = Some(chain);
                    }
                }

                self.sys.tu.record_timestamps(&obu);
                self.sys.tu.frame.push(obu);
            }

            Av1ObuType::Metadata => {
                if !self.sys.tu.frame.is_empty() || !self.sys.tu.post.is_empty() {
                    let valid = self.sys.sequence_header.is_some();
                    let chain = self.output_queues(valid);
                    if !chain.is_empty() {
                        output = Some(chain);
                    }
                }
                self.sys.tu.record_timestamps(&obu);
                self.sys.tu.pre.push(obu);
            }

            Av1ObuType::TileGroup | Av1ObuType::TileList => {
                if !self.sys.tu.post.is_empty() {
                    let valid = self.sys.sequence_header.is_some();
                    let chain = self.output_queues(valid);
                    if !chain.is_empty() {
                        output = Some(chain);
                    }
                }
                self.sys.tu.record_timestamps(&obu);
                self.sys.tu.frame.push(obu);
            }

            Av1ObuType::RedundantFrameHeader | Av1ObuType::Padding | _ => {
                // Discarded in upstream av1.c.
            }
        }

        if base_layer {
            self.sys.seen |= 1u32 << (obu_type as u8);
        }

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a minimal valid OBU with `obu_has_size_field = 1`.
    fn make_obu(obu_type: Av1ObuType, payload: &[u8]) -> Vec<u8> {
        let header = ((obu_type as u8) << 3) | 0x02; // has_size_field = 1
        let mut out = Vec::with_capacity(2 + payload.len());
        out.push(header);
        // Encode payload.len() as LEB128 (test payloads are < 128 bytes).
        out.push(payload.len() as u8);
        out.extend_from_slice(payload);
        out
    }

    /// Builds a minimal reduced-still-picture Sequence Header OBU (1920x1080, Main, level 4.0).
    fn sample_seq_header_obu() -> Vec<u8> {
        // Bit layout after OBU header + size:
        // seq_profile(3)=0, still_picture(1)=1, reduced_still_picture_header(1)=1
        // seq_level_idx[0](5)=8 (level 4.0)
        // frame_width_bits_minus_1(4)=10 (11 bits), frame_height_bits_minus_1(4)=10 (11 bits)
        // max_frame_width_minus_1(11)=1919, max_frame_height_minus_1(11)=1079
        // use_128x128_superblock(1)=0, enable_filter_intra(1)=0, enable_intra_edge_filter(1)=0
        // enable_superres(1)=0, enable_cdef(1)=1, enable_restoration(1)=0
        // color_config: high_bitdepth(1)=0, mono_chrome(1)=0, color_desc(1)=1,
        //   cp(8)=1(BT709), tc(8)=1(BT709), mc(8)=1(BT709), color_range(1)=0,
        //   chroma_sample_pos(2)=0, separate_uv_delta_q(1)=0
        // film_grain_params_present(1)=0
        let mut bits: Vec<u8> = Vec::new();
        let mut push_bits = |val: u32, count: u8| {
            for i in (0..count).rev() {
                bits.push(((val >> i) & 1) as u8);
            }
        };
        push_bits(0, 3); // seq_profile = 0 (Main)
        push_bits(1, 1); // still_picture = 1
        push_bits(1, 1); // reduced_still_picture_header = 1
        push_bits(8, 5); // seq_level_idx[0] = 8
        push_bits(10, 4); // frame_width_bits_minus_1 = 10 -> 11 bits
        push_bits(10, 4); // frame_height_bits_minus_1 = 10 -> 11 bits
        push_bits(1919, 11); // max_frame_width_minus_1
        push_bits(1079, 11); // max_frame_height_minus_1
        push_bits(0, 1); // use_128x128_superblock
        push_bits(0, 1); // enable_filter_intra
        push_bits(0, 1); // enable_intra_edge_filter
        push_bits(0, 1); // enable_superres
        push_bits(1, 1); // enable_cdef
        push_bits(0, 1); // enable_restoration
        push_bits(0, 1); // high_bitdepth
        push_bits(0, 1); // mono_chrome
        push_bits(1, 1); // color_description_present_flag
        push_bits(1, 8); // color_primaries = BT.709
        push_bits(1, 8); // transfer_characteristics = BT.709
        push_bits(1, 8); // matrix_coefficients = BT.709
        push_bits(0, 1); // color_range = limited
        push_bits(0, 2); // chroma_sample_position
        push_bits(0, 1); // separate_uv_delta_q
        push_bits(0, 1); // film_grain_params_present

        let mut payload = Vec::new();
        for chunk in bits.chunks(8) {
            let mut byte = 0u8;
            for (idx, &b) in chunk.iter().enumerate() {
                byte |= b << (7 - idx);
            }
            payload.push(byte);
        }
        make_obu(Av1ObuType::SequenceHeader, &payload)
    }

    #[test]
    fn open_rejects_non_av1_codec() {
        let fmt = EsFormat::new_video(VlcFourcc::from_bytes(*b"H264"));
        let err = Av1Packetizer::open(fmt).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn obu_iterator_and_leb128_round_trip() {
        let td = make_obu(Av1ObuType::TemporalDelimiter, &[]);
        let pad = make_obu(Av1ObuType::Padding, &[0xAA, 0xBB, 0xCC]);
        let mut buf = Vec::new();
        buf.extend_from_slice(&td);
        buf.extend_from_slice(&pad);

        let mut it = Av1ObuIterator::new(&buf);
        let first = it.next_obu().expect("first OBU");
        assert_eq!(av1_obu_get_type(first), Av1ObuType::TemporalDelimiter);
        assert_eq!(first.len(), 2);

        let second = it.next_obu().expect("second OBU");
        assert_eq!(av1_obu_get_type(second), Av1ObuType::Padding);
        assert_eq!(second.len(), 5);
        assert!(it.next_obu().is_none());

        // Multi-byte LEB128 check: 300 = 0xAC 0x02
        assert_eq!(leb128(&[0xAC, 0x02]), Some((300, 2)));
        assert!(!av1_obu_is_valid(&[0x80])); // forbidden bit set
    }

    #[test]
    fn packetizes_sequence_header_and_keyframe_updates_format() {
        let mut pkt = Av1Packetizer::open(EsFormat::new_video(VLC_CODEC_AV1)).unwrap();
        assert!(pkt.fmt_out.packetized);

        let td = make_obu(Av1ObuType::TemporalDelimiter, &[]);
        let seq = sample_seq_header_obu();
        let frame_obu = make_obu(Av1ObuType::Frame, &[0x12, 0x34, 0x56]);

        let mut tu1 = Vec::new();
        tu1.extend_from_slice(&td);
        tu1.extend_from_slice(&seq);
        tu1.extend_from_slice(&frame_obu);

        let mut in_frame = VlcFrame::new(tu1.clone());
        in_frame.pts = 100_000;
        in_frame.dts = 90_000;

        // First TU is emitted when next TemporalDelimiter arrives or on drain.
        assert!(pkt.packetize_frame(in_frame).is_empty());

        let drained = pkt.drain();
        assert_eq!(drained.len(), 1);
        let out = &drained[0];
        assert_eq!(out.pts, 100_000);
        assert_eq!(out.dts, 90_000);
        assert_ne!(out.flags & BLOCK_FLAG_TYPE_I, 0);
        assert_eq!(out.data, tu1);

        assert_eq!(pkt.fmt_out.profile, AV1_PROFILE_MAIN);
        assert_eq!(pkt.fmt_out.level, 8);
        assert_eq!(pkt.fmt_out.video.visible_width, 1920);
        assert_eq!(pkt.fmt_out.video.visible_height, 1080);
        assert_eq!(pkt.fmt_out.video.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(pkt.fmt_out.video.transfer, VideoTransferFunc::Bt709);
        assert_eq!(pkt.fmt_out.video.space, VideoColorSpace::Bt709);
        assert_eq!(pkt.fmt_out.video.color_range, VideoColorRange::Limited);
        assert_eq!(pkt.fmt_out.extra.len(), 4 + seq.len());
        assert_eq!(pkt.fmt_out.extra[0], 0x81);
    }

    #[test]
    fn drops_pre_sequence_frames_and_handles_discontinuity() {
        let mut pkt = Av1Packetizer::open(EsFormat::new_video(VLC_CODEC_AV1)).unwrap();

        // Feed a frame before any sequence header arrives; drain should drop it.
        let td = make_obu(Av1ObuType::TemporalDelimiter, &[]);
        let orphan = make_obu(Av1ObuType::Frame, &[0x01, 0x02]);
        let mut pre_buf = Vec::new();
        pre_buf.extend_from_slice(&td);
        pre_buf.extend_from_slice(&orphan);

        let mut f0 = VlcFrame::new(pre_buf);
        f0.pts = 10_000;
        f0.dts = 10_000;
        assert!(pkt.packetize_frame(f0).is_empty());
        assert!(pkt.drain().is_empty());

        // Feed a valid TU, then follow with a DISCONTINUITY frame carrying another TU.
        let seq = sample_seq_header_obu();
        let frame_obu = make_obu(Av1ObuType::Frame, &[0x55]);
        let mut valid_tu = Vec::new();
        valid_tu.extend_from_slice(&td);
        valid_tu.extend_from_slice(&seq);
        valid_tu.extend_from_slice(&frame_obu);

        let mut f1 = VlcFrame::new(valid_tu.clone());
        f1.pts = 20_000;
        f1.dts = 20_000;
        assert!(pkt.packetize_frame(f1).is_empty());

        let mut f2 = VlcFrame::new(valid_tu);
        f2.pts = 60_000;
        f2.dts = 60_000;
        f2.flags = BLOCK_FLAG_DISCONTINUITY;

        let out = pkt.packetize_frame(f2);
        // f1 was drained before the discontinuity flush; f2 remains buffered until next TD or drain.
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pts, 20_000);
        assert_eq!(out[0].flags & BLOCK_FLAG_DISCONTINUITY, 0);

        let out2 = pkt.drain();
        assert_eq!(out2.len(), 1);
        assert_eq!(out2[0].pts, 60_000);
        assert_ne!(out2[0].flags & BLOCK_FLAG_DISCONTINUITY, 0);
    }
}
