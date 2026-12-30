//! Pure-Rust port of `videolan/vlc` `modules/packetizer/h266_nal.h`
//! (H.266 / VVC NAL unit types, parameter set parsing, POC calculation, and
//! `VVCDecoderConfigurationRecord` helpers).
//!
//! Upstream provenance:
//! - Header: `modules/packetizer/h266_nal.h` (with implementation semantics from
//!   `modules/packetizer/h266_nal.c`, `h26x_nal_common.h`, `hxxx_ep3b.h`, and
//!   `iso_color_tables.h`)
//! - Copyright (C) 2019 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`),
//!   also compatible with GNU General Public License v2.0 or later (`GPL-2.0-or-later`).

use std::borrow::Cow;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Self-contained colorimetry enums (mirrors `include/vlc_es.h`)
// ---------------------------------------------------------------------------

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Fcc1953 = 6,
}

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601_525;
    pub const SMPTE_240: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

/// C-compatible alias for [`VideoColorPrimaries`].
#[allow(non_camel_case_types)]
pub type video_color_primaries_t = VideoColorPrimaries;

/// Video transfer functions (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
}

/// C-compatible alias for [`VideoTransferFunc`].
#[allow(non_camel_case_types)]
pub type video_transfer_func_t = VideoTransferFunc;

/// Video YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

/// C-compatible alias for [`VideoColorSpace`].
#[allow(non_camel_case_types)]
pub type video_color_space_t = VideoColorSpace;

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

/// C-compatible alias for [`VideoColorRange`].
#[allow(non_camel_case_types)]
pub type video_color_range_t = VideoColorRange;

// ---------------------------------------------------------------------------
// H.266 constants & profile / NAL / slice enumerations
// ---------------------------------------------------------------------------

/// H.266 general profile IDC values (`enum h266_general_profile_idc_e`).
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

impl H266GeneralProfileIdc {
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            1 => Some(Self::Main10),
            17 => Some(Self::MultilayerMain10),
            33 => Some(Self::Main10_444),
            49 => Some(Self::MultilayerMain10_444),
            64 => Some(Self::MainStillPicture),
            97 => Some(Self::MainStillPicture444),
            _ => None,
        }
    }
}

/// C-compatible alias for [`H266GeneralProfileIdc`].
#[allow(non_camel_case_types)]
pub type h266_general_profile_idc_e = H266GeneralProfileIdc;

pub const H266_PROFILE_IDC_MAIN_10: u8 = H266GeneralProfileIdc::Main10 as u8;
pub const H266_PROFILE_IDC_MULTILAYER_MAIN_10: u8 =
    H266GeneralProfileIdc::MultilayerMain10 as u8;
pub const H266_PROFILE_IDC_MAIN_10_444: u8 = H266GeneralProfileIdc::Main10_444 as u8;
pub const H266_PROFILE_IDC_MULTILAYER_MAIN_10_444: u8 =
    H266GeneralProfileIdc::MultilayerMain10_444 as u8;
pub const H266_PROFILE_IDC_MAIN_STILL_PICTURE: u8 =
    H266GeneralProfileIdc::MainStillPicture as u8;
pub const H266_PROFILE_IDC_MAIN_STILL_PICTURE_444: u8 =
    H266GeneralProfileIdc::MainStillPicture444 as u8;

pub const H266_VPS_ID_MAX: u8 = 15;
pub const H266_SPS_ID_MAX: u8 = 15;
pub const H266_PPS_ID_MAX: u8 = 63;
/// Maximum number of stored VPS entries (ID 0 denotes optional/absent VPS).
pub const H266_MAX_NUM_VPS: usize = H266_VPS_ID_MAX as usize;
pub const H266_MAX_NUM_SPS: usize = H266_SPS_ID_MAX as usize + 1;
pub const H266_MAX_NUM_PPS: usize = H266_PPS_ID_MAX as usize + 1;

pub const H266_MIN_CONSTRAINT_BITS: usize = 71;
pub const H266_MAX_CONSTRAINT_ADDITIONAL_BITS: usize = 256;

/// Computes the byte count needed for `bits` general constraint bits (`H266_CONSTRAINT_BYTES`).
pub const fn h266_constraint_bytes(bits: usize) -> usize {
    (bits + 7) / 8
}

pub const H266_MAX_CONSTRAINT_BYTES: usize =
    h266_constraint_bytes(H266_MIN_CONSTRAINT_BITS + H266_MAX_CONSTRAINT_ADDITIONAL_BITS);
/// Values 56..=63 are reserved.
pub const H266_MAX_NUH_LAYER_ID: u8 = 55;
pub const H266_MAX_NUM_PTL_SUBLAYERS: usize = 7;
pub const H266_MAX_NUM_SUBLAYERS: usize = 1 + H266_MAX_NUM_PTL_SUBLAYERS;
pub const H266_MAX_NUM_SUB_PROFILES: usize = 256;
pub const H266_MAX_NUM_SEI: usize = 16;

const H266_MAX_NUM_LAYER_OLSS: usize = 257;
const H266_MAX_NUM_DPB_PARAMS: usize = H266_MAX_NUM_LAYER_OLSS;
const H266_DCI_MAX_NUM_PTLS_MINUS1: u8 = 14;
const H266_MAX_SLICE_PER_AU: u32 = 1000;

/// H.266 / VVC NAL unit types (`enum h266_nal_unit_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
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
    /// Converts a 5-bit NAL unit type (`0..=31`) into [`H266NalUnitType`].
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

/// C-compatible alias for [`H266NalUnitType`].
#[allow(non_camel_case_types)]
pub type h266_nal_unit_type_e = H266NalUnitType;

pub const H266_NAL_TRAIL: H266NalUnitType = H266NalUnitType::Trail;
pub const H266_NAL_STSA: H266NalUnitType = H266NalUnitType::Stsa;
pub const H266_NAL_RADL: H266NalUnitType = H266NalUnitType::Radl;
pub const H266_NAL_RASL: H266NalUnitType = H266NalUnitType::Rasl;
pub const H266_NAL_RSV_VCL_4: H266NalUnitType = H266NalUnitType::RsvVcl4;
pub const H266_NAL_RSV_VCL_5: H266NalUnitType = H266NalUnitType::RsvVcl5;
pub const H266_NAL_RSV_VCL_6: H266NalUnitType = H266NalUnitType::RsvVcl6;
pub const H266_NAL_IDR_W_RADL: H266NalUnitType = H266NalUnitType::IdrWRadl;
pub const H266_NAL_IDR_N_LP: H266NalUnitType = H266NalUnitType::IdrNLp;
pub const H266_NAL_CRA: H266NalUnitType = H266NalUnitType::Cra;
pub const H266_NAL_GDR: H266NalUnitType = H266NalUnitType::Gdr;
pub const H266_NAL_RSV_IRAP_11: H266NalUnitType = H266NalUnitType::RsvIrap11;
pub const H266_NAL_OPI: H266NalUnitType = H266NalUnitType::Opi;
pub const H266_NAL_DCI: H266NalUnitType = H266NalUnitType::Dci;
pub const H266_NAL_VPS: H266NalUnitType = H266NalUnitType::Vps;
pub const H266_NAL_SPS: H266NalUnitType = H266NalUnitType::Sps;
pub const H266_NAL_PPS: H266NalUnitType = H266NalUnitType::Pps;
pub const H266_NAL_PREFIX_APS: H266NalUnitType = H266NalUnitType::PrefixAps;
pub const H266_NAL_SUFFIX_APS: H266NalUnitType = H266NalUnitType::SuffixAps;
pub const H266_NAL_PH: H266NalUnitType = H266NalUnitType::Ph;
pub const H266_NAL_AUD: H266NalUnitType = H266NalUnitType::Aud;
pub const H266_NAL_EOS: H266NalUnitType = H266NalUnitType::Eos;
pub const H266_NAL_EOB: H266NalUnitType = H266NalUnitType::Eob;
pub const H266_NAL_PREFIX_SEI: H266NalUnitType = H266NalUnitType::PrefixSei;
pub const H266_NAL_SUFFIX_SEI: H266NalUnitType = H266NalUnitType::SuffixSei;
pub const H266_NAL_FD: H266NalUnitType = H266NalUnitType::Fd;
pub const H266_NAL_RSV_NVCL_26: H266NalUnitType = H266NalUnitType::RsvNvcl26;
pub const H266_NAL_RSV_NVCL_27: H266NalUnitType = H266NalUnitType::RsvNvcl27;
pub const H266_NAL_UNSPEC_28: H266NalUnitType = H266NalUnitType::Unspec28;
pub const H266_NAL_UNSPEC_29: H266NalUnitType = H266NalUnitType::Unspec29;
pub const H266_NAL_UNSPEC_30: H266NalUnitType = H266NalUnitType::Unspec30;
pub const H266_NAL_UNSPEC_31: H266NalUnitType = H266NalUnitType::Unspec31;

/// Extracts the H.266 NAL unit type from the 2-byte NAL unit header (`h266_getNALType`).
#[inline]
pub const fn h266_get_nal_type(buf: &[u8]) -> Option<H266NalUnitType> {
    if buf.len() < 2 {
        return None;
    }
    H266NalUnitType::from_u8(buf[1] >> 3)
}

/// C-named wrapper for [`h266_get_nal_type`].
#[inline]
#[allow(non_snake_case)]
pub const fn h266_getNALType(buf: &[u8]) -> Option<H266NalUnitType> {
    h266_get_nal_type(buf)
}

/// Extracts `nuh_layer_id` from byte 0 of the H.266 NAL unit header (`h266_getNALLayer`).
#[inline]
pub const fn h266_get_nal_layer(buf: &[u8]) -> Option<u8> {
    if buf.is_empty() {
        return None;
    }
    Some(buf[0] & 0x3f)
}

/// C-named wrapper for [`h266_get_nal_layer`].
#[inline]
#[allow(non_snake_case)]
pub const fn h266_getNALLayer(buf: &[u8]) -> Option<u8> {
    h266_get_nal_layer(buf)
}

/// H.266 slice type (`enum h266_slice_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum H266SliceType {
    #[default]
    Unknown = -1,
    B = 0,
    P = 1,
    I = 2,
}

/// C-compatible alias for [`H266SliceType`].
#[allow(non_camel_case_types)]
pub type h266_slice_type_e = H266SliceType;

pub const H266_SLICE_TYPE_UNK: H266SliceType = H266SliceType::Unknown;
pub const H266_SLICE_TYPE_B: H266SliceType = H266SliceType::B;
pub const H266_SLICE_TYPE_P: H266SliceType = H266SliceType::P;
pub const H266_SLICE_TYPE_I: H266SliceType = H266SliceType::I;

// ---------------------------------------------------------------------------
// Internal H.26x common helpers & ISO 23001-8 color tables
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
struct H26xConfWindow {
    left_offset: u32,
    right_offset: u32,
    top_offset: u32,
    bottom_offset: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
struct H26xAspectRatio {
    aspect_ratio_idc: u8,
    sar_width: u16,
    sar_height: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct H26xColourDescription {
    colour_primaries: u8,
    transfer_characteristics: u8,
    matrix_coeffs: u8,
    full_range_flag: u8,
}

impl Default for H26xColourDescription {
    fn default() -> Self {
        Self {
            colour_primaries: 2,
            transfer_characteristics: 2,
            matrix_coeffs: 2,
            full_range_flag: 0,
        }
    }
}

#[inline]
const fn vlc_log2(v: u32) -> u32 {
    if v == 0 {
        0
    } else {
        v.ilog2()
    }
}

fn h26x_get_picture_size(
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

    let ox = conf_win.left_offset.checked_mul(sub_w)?;
    let oy = conf_win.top_offset.checked_mul(sub_h)?;
    let crop_w = conf_win
        .left_offset
        .checked_add(conf_win.right_offset)?
        .checked_mul(sub_w)?;
    let crop_h = conf_win
        .bottom_offset
        .checked_add(conf_win.top_offset)?
        .checked_mul(sub_h)?;

    let vw = w.checked_sub(crop_w)?;
    let vh = h.checked_sub(crop_h)?;

    Some(H266PictureSize {
        offset_x: ox,
        offset_y: oy,
        width: w,
        height: h,
        visible_width: vw,
        visible_height: vh,
    })
}

fn h26x_get_aspect_ratio(ar: &H26xAspectRatio) -> Option<VlcRational> {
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
    if ar.aspect_ratio_idc != 255 {
        if ar.aspect_ratio_idc == 0 || ar.aspect_ratio_idc >= 17 {
            return None;
        }
        let pair = AR_TABLE[(ar.aspect_ratio_idc - 1) as usize];
        Some(VlcRational::new(pair[0], pair[1]))
    } else {
        Some(VlcRational::new(
            u32::from(ar.sar_width),
            u32::from(ar.sar_height),
        ))
    }
}

const fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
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

const fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 | 6 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => VideoTransferFunc::BT2020,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

const fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

// ---------------------------------------------------------------------------
// Internal EP3B-capable BitReader & BitWriter
// ---------------------------------------------------------------------------

struct BitReader<'a> {
    buf: &'a [u8],
    pos: usize,
    cur_byte: u8,
    bits_left: u8,
    escaped: bool,
    ep3b_prev: u32,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(buf: &'a [u8], escaped: bool) -> Self {
        Self {
            buf,
            pos: 0,
            cur_byte: 0,
            bits_left: 0,
            escaped,
            ep3b_prev: 0,
            error: false,
        }
    }

    fn next_rbsp_byte(&mut self) -> Option<u8> {
        if self.pos >= self.buf.len() {
            self.error = true;
            return None;
        }
        let mut b = self.buf[self.pos];
        if self.escaped && self.pos > 0 {
            self.ep3b_prev = (self.ep3b_prev << 1) | u32::from(b == 0);
            if b == 0x03 && (self.pos + 1) < self.buf.len() && (self.ep3b_prev & 0x06) == 0x06 {
                self.pos += 1;
                b = self.buf[self.pos];
                self.ep3b_prev = u32::from(b == 0);
            }
        }
        self.pos += 1;
        Some(b)
    }

    #[inline]
    fn read_bit(&mut self) -> Option<u8> {
        if self.error {
            return None;
        }
        if self.bits_left == 0 {
            self.cur_byte = self.next_rbsp_byte()?;
            self.bits_left = 8;
        }
        self.bits_left -= 1;
        Some((self.cur_byte >> self.bits_left) & 1)
    }

    #[inline]
    fn read1(&mut self) -> u8 {
        self.read_bit().unwrap_or(0)
    }

    fn read_bits(&mut self, count: u8) -> Option<u32> {
        if count > 32 {
            self.error = true;
            return None;
        }
        let mut val = 0u32;
        for _ in 0..count {
            let bit = self.read_bit()?;
            val = (val << 1) | u32::from(bit);
        }
        Some(val)
    }

    #[inline]
    fn read(&mut self, count: u8) -> u32 {
        self.read_bits(count).unwrap_or(0)
    }

    fn skip(&mut self, mut count: usize) {
        while count > 0 && !self.error {
            if self.bits_left > 0 {
                let take = count.min(self.bits_left as usize);
                self.bits_left -= take as u8;
                count -= take;
            } else if !self.escaped && count >= 8 {
                let bytes = count / 8;
                let avail = self.buf.len().saturating_sub(self.pos);
                if bytes > avail {
                    self.pos = self.buf.len();
                    self.error = true;
                    return;
                }
                self.pos += bytes;
                count -= bytes * 8;
            } else {
                match self.next_rbsp_byte() {
                    Some(b) => {
                        self.cur_byte = b;
                        self.bits_left = 8;
                    }
                    None => return,
                }
            }
        }
    }

    fn read_ue(&mut self) -> u32 {
        let mut leading_zeros = 0u32;
        loop {
            let Some(bit) = self.read_bit() else {
                return 0;
            };
            if bit != 0 {
                break;
            }
            leading_zeros += 1;
            if leading_zeros >= 32 {
                self.error = true;
                return 0;
            }
        }
        if leading_zeros == 0 {
            return 0;
        }
        let Some(suffix) = self.read_bits(leading_zeros as u8) else {
            return 0;
        };
        let val = ((1u64 << leading_zeros) - 1) + u64::from(suffix);
        if val > u64::from(u32::MAX) {
            self.error = true;
            0
        } else {
            val as u32
        }
    }

    fn read_se(&mut self) -> i32 {
        let val = self.read_ue();
        if self.error || val == 0 {
            return 0;
        }
        let mag = u64::from(val).div_ceil(2);
        if (val & 1) != 0 {
            if mag > i32::MAX as u64 {
                self.error = true;
                0
            } else {
                mag as i32
            }
        } else {
            let neg = -(mag as i64);
            if neg < i64::from(i32::MIN) {
                self.error = true;
                0
            } else {
                neg as i32
            }
        }
    }

    #[inline]
    fn align(&mut self) {
        self.bits_left = 0;
    }

    #[inline]
    fn is_aligned(&self) -> bool {
        self.bits_left == 0
    }

    #[inline]
    fn is_eof(&self) -> bool {
        self.error || (self.bits_left == 0 && self.pos >= self.buf.len())
    }

    #[inline]
    fn byte_pos(&self) -> usize {
        self.pos
    }

    #[inline]
    fn has_error(&self) -> bool {
        self.error
    }
}

struct BitWriter {
    buf: Vec<u8>,
    cur_byte: u8,
    bits_used: u8,
}

impl BitWriter {
    fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
            cur_byte: 0,
            bits_used: 0,
        }
    }

    fn write_bits(&mut self, count: u8, val: u32) {
        for shift in (0..count).rev() {
            let bit = ((val >> shift) & 1) as u8;
            self.cur_byte = (self.cur_byte << 1) | bit;
            self.bits_used += 1;
            if self.bits_used == 8 {
                self.buf.push(self.cur_byte);
                self.cur_byte = 0;
                self.bits_used = 0;
            }
        }
    }

    #[inline]
    fn is_aligned(&self) -> bool {
        self.bits_used == 0
    }

    fn into_bytes(mut self) -> Vec<u8> {
        if self.bits_used > 0 {
            self.buf.push(self.cur_byte << (8 - self.bits_used));
        }
        self.buf
    }
}

// ---------------------------------------------------------------------------
// Profile, Tier & Level and DCR structures
// ---------------------------------------------------------------------------

/// General constraint info (`constraints_info` inside `h266_profile_tier_level_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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
            constraint_bytes: [0u8; H266_MAX_CONSTRAINT_BYTES],
        }
    }
}

/// Profile, tier and level descriptor (`h266_profile_tier_level_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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
            ptl_sublayer_level_present_flag: [0u8; H266_MAX_NUM_PTL_SUBLAYERS],
            ptl_sublayer_level_idc: [0u8; H266_MAX_NUM_PTL_SUBLAYERS],
            ptl_num_sub_profiles: 0,
            ptl_general_sub_profile_idc: [0u32; H266_MAX_NUM_SUB_PROFILES],
            constraints_info: H266ConstraintsInfo::default(),
        }
    }
}

/// C-compatible alias for [`H266ProfileTierLevel`].
#[allow(non_camel_case_types)]
pub type h266_profile_tier_level_t = H266ProfileTierLevel;

/// Checks whether `buf` begins with a valid `vvcC` (`VVCDecoderConfigurationRecord`) prefix
/// (`h266_isvvcC`).
#[inline]
pub const fn h266_is_vvcc(buf: &[u8]) -> bool {
    !buf.is_empty() && (buf[0] & 0xF8) == 0xF8
}

/// C-named wrapper for [`h266_is_vvcc`].
#[inline]
#[allow(non_snake_case)]
pub const fn h266_isvvcC(buf: &[u8]) -> bool {
    h266_is_vvcc(buf)
}

/// Computes the number of general constraint info bytes present in `ptl`
/// (`h266_gci_num_constraint_bytes`).
#[inline]
pub const fn h266_gci_num_constraint_bytes(ptl: &H266ProfileTierLevel) -> u8 {
    if ptl.constraints_info.gci_present == 0 {
        return 0;
    }
    h266_constraint_bytes(
        H266_MIN_CONSTRAINT_BITS + ptl.constraints_info.gci_num_additional_bits as usize,
    ) as u8
}

/// `VVCDecoderConfigurationRecord` header values (`struct h266_dcr_values`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

/// C-compatible alias for [`H266DcrValues`].
#[allow(non_camel_case_types)]
pub type h266_dcr_values = H266DcrValues;

/// Parameter set and SEI NAL collection for building or parsing `VVCDecoderConfigurationRecord`
/// (`struct h266_dcr_params`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct H266DcrParams<'a> {
    pub vps: Vec<Cow<'a, [u8]>>,
    pub sps: Vec<Cow<'a, [u8]>>,
    pub pps: Vec<Cow<'a, [u8]>>,
    pub seipref: Vec<Cow<'a, [u8]>>,
    pub seisuff: Vec<Cow<'a, [u8]>>,
    pub dci: Option<Cow<'a, [u8]>>,
    pub opi: Option<Cow<'a, [u8]>>,
    pub values: Option<H266DcrValues>,
}

/// C-compatible alias for [`H266DcrParams`].
#[allow(non_camel_case_types)]
pub type h266_dcr_params<'a> = H266DcrParams<'a>;

// ---------------------------------------------------------------------------
// Opaque / parsed parameter set & picture header structures
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
struct H266GeneralHrdParameters {
    num_units_in_tick: u32,
    time_scale: u32,
    general_nal_hrd_params_present_flag: u8,
    general_vcl_hrd_params_present_flag: u8,
    general_du_hrd_params_present_flag: u8,
    hrd_cpb_cnt_minus1: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
struct H266DpbParameters {
    dpb_max_dec_pic_buffering_minus1: u32,
    dpb_max_num_reorder_pics: u32,
    dpb_max_latency_increase_plus1: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
struct H266VuiChromaLoc {
    sample_loc_type_frame: u32,
    sample_loc_type_top_field: u32,
    sample_loc_type_bottom_field: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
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
    chroma: H266VuiChromaLoc,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
struct H266VpsPtEntry {
    present_flag: u8,
    max_temporal_id: u8,
}

/// Decoded H.266 Video Parameter Set (`h266_video_parameter_set_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct H266VideoParameterSet {
    vps_video_parameter_set_id: u8,
    vps_max_layers_minus1: u8,
    vps_max_sub_layers_minus1: u8,
    vps_default_ptl_dpb_hrd_max_tid_flag: u8,
    vps_all_independent_layers_flag: u8,
    vps_num_output_layer_sets_minus2: u8,
    vps_each_layer_is_an_ols_flag: u8,
    vps_num_ptls_minus1: u8,
    vps_pt: Vec<H266VpsPtEntry>,
    vps_num_dpb_params_minus1: u32,
    dpb_parameters: Vec<[H266DpbParameters; H266_MAX_NUM_PTL_SUBLAYERS]>,
    profile_tier_level: Vec<H266ProfileTierLevel>,
    general_hrd_parameters: H266GeneralHrdParameters,
}

/// C-compatible alias for [`H266VideoParameterSet`].
#[allow(non_camel_case_types)]
pub type h266_video_parameter_set_t = H266VideoParameterSet;

/// Decoded H.266 Sequence Parameter Set (`h266_sequence_parameter_set_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct H266SequenceParameterSet {
    sps_decoding_parameter_set_id: u8,
    sps_video_parameter_set_id: u8,
    sps_max_sublayers_minus1: u8,
    profile_tier_level: Vec<H266ProfileTierLevel>,
    sps_num_extra_ph_bits: u8,
    chroma_format_idc: u8,
    sps_ptl_dpb_hrd_params_present_flag: u8,
    pic_width_max_in_luma_samples: u32,
    pic_height_max_in_luma_samples: u32,
    sps_conformance_window_flag: u8,
    conf_win: H26xConfWindow,
    sps_bitdepth_minus8: u32,
    sps_log2_max_pic_order_cnt_lsb_minus4: u8,
    sps_poc_msb_cycle_flag: u8,
    sps_poc_msb_cycle_len_minus1: u32,
    dpb_parameters: [H266DpbParameters; H266_MAX_NUM_PTL_SUBLAYERS],
    general_hrd_parameters: H266GeneralHrdParameters,
    sps_weighted_pred_flag: u8,
    sps_weighted_bipred_flag: u8,
    sps_long_term_ref_pics_flag: u8,
    sps_inter_layer_prediction_enabled_flag: u8,
    vui_parameters_present_flag: u8,
    vui: H266VuiParameters,
}

/// C-compatible alias for [`H266SequenceParameterSet`].
#[allow(non_camel_case_types)]
pub type h266_sequence_parameter_set_t = H266SequenceParameterSet;

/// Decoded H.266 Picture Parameter Set (`h266_picture_parameter_set_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct H266PictureParameterSet {
    pps_pic_parameter_set_id: u8,
    pps_seq_parameter_set_id: u8,
    pps_pic_width_in_luma_samples: u32,
    pps_pic_height_in_luma_samples: u32,
    pps_conformance_window_flag: u8,
    conf_win: H26xConfWindow,
}

/// C-compatible alias for [`H266PictureParameterSet`].
#[allow(non_camel_case_types)]
pub type h266_picture_parameter_set_t = H266PictureParameterSet;

/// Decoded H.266 Decoding Capability Information (`h266_decoding_capability_information_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct H266DecodingCapabilityInformation {
    dci_num_ptls_minus1: u8,
    profile_tier_level: Vec<H266ProfileTierLevel>,
}

/// C-compatible alias for [`H266DecodingCapabilityInformation`].
#[allow(non_camel_case_types)]
pub type h266_decoding_capability_information_t = H266DecodingCapabilityInformation;

/// Decoded H.266 Picture Header (`h266_picture_header_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct H266PictureHeader {
    nal_type: H266NalUnitType,
    nuh_temporal_id_plus1: u8,
    ph_gdr_or_irap_pic_flag: u8,
    ph_gdr_pic_flag: u8,
    ph_inter_slice_allowed_flag: u8,
    ph_intra_slice_allowed_flag: u8,
    ph_non_ref_pic_flag: u8,
    ph_pic_parameter_set_id: u32,
    ph_pic_order_cnt_lsb: u32,
    ph_recovery_poc_cnt: u32,
    ph_poc_msb_cycle_present_flag: u8,
    ph_poc_msb_cycle_val: u32,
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

/// C-compatible alias for [`H266PictureHeader`].
#[allow(non_camel_case_types)]
pub type h266_picture_header_t = H266PictureHeader;

/// Matched parameter sets returned by the xPS lookup callback (`pf_get_matchedh266xps`).
#[derive(Debug, Copy, Clone, Default)]
pub struct H266MatchedXps<'a> {
    pub pps: Option<&'a H266PictureParameterSet>,
    pub sps: Option<&'a H266SequenceParameterSet>,
    pub vps: Option<&'a H266VideoParameterSet>,
}

/// Picture dimensions and conformance crop offsets returned by [`h266_get_picture_size`].
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct H266PictureSize {
    pub offset_x: u32,
    pub offset_y: u32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

/// Colorimetry metadata returned by [`h266_get_colorimetry`].
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct H266Colorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub colorspace: VideoColorSpace,
    pub full_range: VideoColorRange,
}

// ---------------------------------------------------------------------------
// RBSP parsing helpers
// ---------------------------------------------------------------------------

fn h266_parse_general_constraint_info(bs: &mut BitReader<'_>, ptl: &mut H266ProfileTierLevel) -> bool {
    ptl.constraints_info.gci_present = bs.read1();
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
        bs.skip(usize::from(gci_num_additional_bits));
    }
    bs.align();
    !bs.has_error()
}

fn h266_parse_profile_tier_level(
    bs: &mut BitReader<'_>,
    profile_tier_present_flag: u8,
    max_num_sub_layers_minus1: u8,
    ptl: &mut H266ProfileTierLevel,
) -> bool {
    if usize::from(max_num_sub_layers_minus1) >= H266_MAX_NUM_PTL_SUBLAYERS {
        return false;
    }

    if profile_tier_present_flag != 0 {
        ptl.general_profile_idc = bs.read(7) as u8;
        ptl.general_tier_flag = bs.read1();
    }
    ptl.general_level_idc = bs.read(8) as u8;
    ptl.ptl_frame_only_constraint_flag = bs.read(1) as u8;
    ptl.ptl_multilayer_enabled_flag = bs.read(1) as u8;

    if profile_tier_present_flag != 0 && !h266_parse_general_constraint_info(bs, ptl) {
        return false;
    }

    for i in 0..usize::from(max_num_sub_layers_minus1) {
        ptl.ptl_sublayer_level_present_flag[i] = bs.read1();
    }

    bs.align();

    for i in 0..usize::from(max_num_sub_layers_minus1) {
        if ptl.ptl_sublayer_level_present_flag[i] != 0 {
            ptl.ptl_sublayer_level_idc[i] = bs.read(8) as u8;
        }
    }

    if profile_tier_present_flag != 0 {
        ptl.ptl_num_sub_profiles = bs.read(8) as u8;
        for i in 0..usize::from(ptl.ptl_num_sub_profiles) {
            ptl.ptl_general_sub_profile_idc[i] = bs.read(32);
        }
    }

    !bs.has_error()
}

fn h266_parse_general_hrd_parameters(
    bs: &mut BitReader<'_>,
    hrd: &mut H266GeneralHrdParameters,
) -> bool {
    hrd.num_units_in_tick = bs.read(32);
    hrd.time_scale = bs.read(32);
    hrd.general_nal_hrd_params_present_flag = bs.read1();
    hrd.general_vcl_hrd_params_present_flag = bs.read1();
    if hrd.general_nal_hrd_params_present_flag != 0 || hrd.general_vcl_hrd_params_present_flag != 0 {
        bs.skip(1);
        hrd.general_du_hrd_params_present_flag = bs.read1();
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
    !bs.has_error()
}

fn h266_parse_sublayer_hrd_parameters(bs: &mut BitReader<'_>, hrd: &H266GeneralHrdParameters) -> bool {
    for _ in 0..=hrd.hrd_cpb_cnt_minus1 {
        bs.read_ue();
        bs.read_ue();
        if hrd.general_du_hrd_params_present_flag != 0 {
            bs.read_ue();
            bs.read_ue();
        }
        bs.skip(1);
        if bs.has_error() {
            return false;
        }
    }
    !bs.has_error()
}

fn h266_parse_ols_timing_hrd_parameters(
    bs: &mut BitReader<'_>,
    first_sub_layer: u8,
    max_sub_layers_val: u8,
    hrd: &H266GeneralHrdParameters,
) -> bool {
    for _ in first_sub_layer..=max_sub_layers_val {
        let mut fixed_pic_rate_within_cvs_flag = 0u8;
        if bs.read1() == 0 {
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
        if hrd.general_nal_hrd_params_present_flag != 0
            && !h266_parse_sublayer_hrd_parameters(bs, hrd)
        {
            return false;
        }
        if hrd.general_vcl_hrd_params_present_flag != 0
            && !h266_parse_sublayer_hrd_parameters(bs, hrd)
        {
            return false;
        }
    }
    !bs.has_error()
}

fn h266_parse_dpb_parameters(
    bs: &mut BitReader<'_>,
    max_sublayers_minus1: u8,
    sublayer_info_flag: u8,
    dpb: &mut [H266DpbParameters; H266_MAX_NUM_PTL_SUBLAYERS],
) -> bool {
    if usize::from(max_sublayers_minus1) >= H266_MAX_NUM_PTL_SUBLAYERS {
        return false;
    }
    let start = if sublayer_info_flag != 0 {
        0
    } else {
        usize::from(max_sublayers_minus1)
    };
    for entry in &mut dpb[start..=usize::from(max_sublayers_minus1)] {
        entry.dpb_max_dec_pic_buffering_minus1 = bs.read_ue();
        entry.dpb_max_num_reorder_pics = bs.read_ue();
        entry.dpb_max_latency_increase_plus1 = bs.read_ue();
    }
    !bs.has_error()
}

fn h266_parse_vui_parameters(bs: &mut BitReader<'_>, vui: &mut H266VuiParameters) -> bool {
    vui.progressive_source_flag = bs.read1();
    vui.interlaced_source_flag = bs.read1();
    bs.skip(2);
    vui.aspect_ratio_info_present_flag = bs.read1();
    if vui.aspect_ratio_info_present_flag != 0 {
        vui.aspect_ratio_constant_flag = bs.read1();
        vui.ar.aspect_ratio_idc = bs.read(8) as u8;
        if vui.ar.aspect_ratio_idc == 255 {
            vui.ar.sar_width = bs.read(16) as u16;
            vui.ar.sar_height = bs.read(16) as u16;
        }
    }
    vui.overscan_info_present_flag = bs.read1();
    if vui.overscan_info_present_flag != 0 {
        vui.overscan_appropriate_flag = bs.read1();
    }
    vui.colour_description_present_flag = bs.read1();
    if vui.colour_description_present_flag != 0 {
        vui.colour.colour_primaries = bs.read(8) as u8;
        vui.colour.transfer_characteristics = bs.read(8) as u8;
        vui.colour.matrix_coeffs = bs.read(8) as u8;
        vui.colour.full_range_flag = bs.read1();
    } else {
        vui.colour = H26xColourDescription::default();
    }
    vui.chroma_loc_info_present_flag = bs.read1();
    if vui.chroma_loc_info_present_flag != 0 {
        if vui.progressive_source_flag != 0 && vui.interlaced_source_flag == 0 {
            vui.chroma.sample_loc_type_frame = bs.read_ue();
        } else {
            vui.chroma.sample_loc_type_top_field = bs.read_ue();
            vui.chroma.sample_loc_type_bottom_field = bs.read_ue();
        }
    }
    !bs.has_error()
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
    if usize::from(vps.vps_max_sub_layers_minus1) >= H266_MAX_NUM_PTL_SUBLAYERS {
        return false;
    }
    if vps.vps_max_layers_minus1 != 0 {
        if vps.vps_max_sub_layers_minus1 != 0 {
            vps.vps_default_ptl_dpb_hrd_max_tid_flag = bs.read1();
        }
        vps.vps_all_independent_layers_flag = bs.read1();
    }
    for i in 0..=vps.vps_max_layers_minus1 {
        bs.skip(6);
        if i > 0 && vps.vps_all_independent_layers_flag == 0 && bs.read1() == 0 {
            let vps_max_tid_ref_present_flag = bs.read1();
            for _ in 0..i {
                if bs.read1() != 0 && vps_max_tid_ref_present_flag != 0 {
                    bs.skip(3);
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
            vps_ols_mode_idc = bs.read(2) as u8;
            if vps_ols_mode_idc == 2 {
                vps.vps_num_output_layer_sets_minus2 = bs.read(8) as u8;
                let count = usize::from(vps.vps_num_output_layer_sets_minus2) + 1;
                for _ in 1..=count {
                    bs.skip(1 + usize::from(vps.vps_max_layers_minus1));
                }
            }
        }
        vps.vps_num_ptls_minus1 = bs.read(8) as u8;
    }

    let num_ptls = usize::from(vps.vps_num_ptls_minus1) + 1;
    vps.vps_pt.resize(num_ptls, H266VpsPtEntry::default());
    vps.profile_tier_level
        .resize(num_ptls, H266ProfileTierLevel::default());

    for i in 0..num_ptls {
        vps.vps_pt[i].present_flag = if i > 0 { bs.read1() } else { 1 };
        if vps.vps_default_ptl_dpb_hrd_max_tid_flag == 0 {
            vps.vps_pt[i].max_temporal_id = bs.read(3) as u8;
        }
    }

    bs.align();

    for i in 0..num_ptls {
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
    let total_num_olss: usize = if ols_mode_idc == 2 {
        usize::from(vps.vps_num_output_layer_sets_minus2) + 2
    } else {
        usize::from(vps.vps_max_layers_minus1) + 1
    };

    for _ in 0..total_num_olss {
        if vps.vps_num_ptls_minus1 != 0 && num_ptls != total_num_olss {
            bs.skip(8);
        }
    }

    if vps.vps_each_layer_is_an_ols_flag == 0 {
        vps.vps_num_dpb_params_minus1 = bs.read_ue();
        if vps.vps_num_dpb_params_minus1 as usize + 1 >= H266_MAX_NUM_DPB_PARAMS {
            return false;
        }
        let vps_sublayer_dpb_params_present_flag = if vps.vps_num_dpb_params_minus1 != 0 {
            bs.read1()
        } else {
            0
        };
        let vps_num_dpb_params = vps.vps_num_dpb_params_minus1 as usize + 1;
        vps.dpb_parameters
            .resize(vps_num_dpb_params, [H266DpbParameters::default(); H266_MAX_NUM_PTL_SUBLAYERS]);
        for i in 0..vps_num_dpb_params {
            let vps_dpb_max_tid = if vps.vps_default_ptl_dpb_hrd_max_tid_flag == 0 {
                bs.read(3) as u8
            } else {
                vps.vps_max_sub_layers_minus1
            };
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

    !bs.has_error()
}

fn h266_parse_pic_reflist(
    bs: &mut BitReader<'_>,
    sps_num_ref_pic_lists: u32,
    rpls_idx: u32,
    sps: &H266SequenceParameterSet,
) -> bool {
    let num_entries = bs.read_ue();
    if num_entries > 16 + 13 {
        return false;
    }
    let mut ltrp_in_header_flag = 0u8;
    if sps.sps_long_term_ref_pics_flag != 0 && rpls_idx < sps_num_ref_pic_lists && num_entries != 0 {
        ltrp_in_header_flag = bs.read1();
    }

    for i in 0..num_entries {
        let inter_layer_ref_pic_flag = if sps.sps_inter_layer_prediction_enabled_flag != 0 {
            bs.read1()
        } else {
            0
        };
        if inter_layer_ref_pic_flag == 0 {
            let st_ref_pic_flag = if sps.sps_long_term_ref_pics_flag != 0 {
                bs.read1()
            } else {
                1
            };
            if st_ref_pic_flag != 0 {
                let abs_delta_poc_st = bs.read_ue();
                if abs_delta_poc_st > (1 << 15) - 1 {
                    return false;
                }
                let mut abs_val = abs_delta_poc_st;
                if i == 0 || (sps.sps_weighted_pred_flag == 0 && sps.sps_weighted_bipred_flag == 0) {
                    abs_val += 1;
                }
                if abs_val > 0 {
                    bs.skip(1);
                }
            } else if ltrp_in_header_flag == 0 {
                bs.skip(usize::from(sps.sps_log2_max_pic_order_cnt_lsb_minus4) + 4);
            }
        } else {
            bs.read_ue();
        }
        if bs.has_error() {
            return false;
        }
    }

    !bs.has_error()
}

fn h266_parse_sequence_parameter_set_rbsp(
    bs: &mut BitReader<'_>,
    sps: &mut H266SequenceParameterSet,
) -> bool {
    sps.sps_decoding_parameter_set_id = bs.read(4) as u8;
    sps.sps_video_parameter_set_id = bs.read(4) as u8;
    sps.sps_max_sublayers_minus1 = bs.read(3) as u8;
    if usize::from(sps.sps_max_sublayers_minus1) >= H266_MAX_NUM_PTL_SUBLAYERS {
        return false;
    }
    sps.chroma_format_idc = bs.read(2) as u8;
    let sps_log2_ctu_size_minus5 = bs.read(2) as u8;
    sps.sps_ptl_dpb_hrd_params_present_flag = bs.read(1) as u8;

    sps.profile_tier_level
        .resize(H266_MAX_NUM_PTL_SUBLAYERS, H266ProfileTierLevel::default());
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
    let ctb_size_y = 1u32 << ctb_log2_size_y;

    bs.skip(1); // sps_gdr_enabled_flag
    if bs.read1() != 0 {
        // sps_ref_pic_resampling_enabled_flag
        bs.skip(1); // sps_res_change_in_clvs_allowed_flag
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
        // sps_subpic_info_present_flag
        let sps_num_subpics_minus1 = bs.read_ue();
        if sps_num_subpics_minus1 >= H266_MAX_SLICE_PER_AU {
            return false;
        }
        let mut sps_independent_subpics_flag = 0u8;
        let mut sps_subpic_same_size_flag = 0u8;
        if sps_num_subpics_minus1 != 0 {
            sps_independent_subpics_flag = bs.read1();
            sps_subpic_same_size_flag = bs.read1();
        }

        if sps_num_subpics_minus1 > 0 {
            let tmp_width_val =
                sps.pic_width_max_in_luma_samples.saturating_add(ctb_size_y - 1) / ctb_size_y;
            let tmp_height_val =
                sps.pic_height_max_in_luma_samples.saturating_add(ctb_size_y - 1) / ctb_size_y;
            let readsize_w = vlc_log2(tmp_width_val) as usize;
            let readsize_h = vlc_log2(tmp_height_val) as usize;

            for i in 0..=sps_num_subpics_minus1 {
                if sps_subpic_same_size_flag == 0 || i == 0 {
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
                    if i < sps_num_subpics_minus1 && sps.pic_height_max_in_luma_samples > ctb_size_y
                    {
                        bs.skip(readsize_h);
                    }
                }
                if sps_independent_subpics_flag == 0 {
                    bs.skip(1);
                    bs.skip(1);
                }
                if bs.has_error() {
                    return false;
                }
            }
        }

        let sps_subpic_id_len_minus1 = bs.read_ue();
        if sps_subpic_id_len_minus1 > 15 {
            return false;
        }
        if bs.read(1) != 0 && bs.read(1) != 0 {
            for _ in 0..=sps_num_subpics_minus1 {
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
            > (32 - 5) - u32::from(sps.sps_log2_max_pic_order_cnt_lsb_minus4)
        {
            return false;
        }
    }

    let mut extra_ph_bits = bs.read(2) * 8;
    while extra_ph_bits > 0 {
        sps.sps_num_extra_ph_bits = sps.sps_num_extra_ph_bits.saturating_add(bs.read(1) as u8);
        extra_ph_bits -= 1;
    }
    let extra_sh_bits = (bs.read(2) * 8) as usize;
    bs.skip(extra_sh_bits);

    if sps.sps_ptl_dpb_hrd_params_present_flag != 0 {
        let sps_sublayer_dpb_params_flag = if sps.sps_max_sublayers_minus1 != 0 {
            bs.read(1) as u8
        } else {
            0
        };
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
        bs.read_ue();
        bs.read_ue();
    }

    let sps_qtbtt_dual_tree_intra_flag = if sps.chroma_format_idc != 0 {
        bs.read1()
    } else {
        0
    };
    if sps_qtbtt_dual_tree_intra_flag != 0 {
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

    let sps_max_luma_transform_size_64_flag = if ctb_size_y > 32 { bs.read(1) as u8 } else { 0 };

    let sps_transform_skip_enabled_flag = bs.read1();
    if sps_transform_skip_enabled_flag != 0 {
        bs.read_ue();
        bs.skip(1);
    }

    if bs.read1() != 0 {
        bs.skip(1);
        bs.skip(1);
    }

    let sps_lfnst_enabled_flag = bs.read(1) as u8;

    if sps.chroma_format_idc != 0 {
        let sps_joint_cbcr_enabled_flag = bs.read1();
        let sps_same_qp_table_for_chroma_flag = bs.read1();
        let num_qp_tables = if sps_same_qp_table_for_chroma_flag != 0 {
            1
        } else if sps_joint_cbcr_enabled_flag != 0 {
            3
        } else {
            2
        };
        let qp_bd_offset = 6 * (sps.sps_bitdepth_minus8 as i32);
        for _ in 0..num_qp_tables {
            let sps_qp_table_start_minus26 = bs.read_se();
            if sps_qp_table_start_minus26 < (-26 - qp_bd_offset)
                || sps_qp_table_start_minus26 > 36
            {
                return false;
            }
            let sps_num_points_in_qp_table_minus1 = bs.read_ue();
            if sps_num_points_in_qp_table_minus1 > (36 - sps_qp_table_start_minus26) as u32 {
                return false;
            }
            for _ in 0..=sps_num_points_in_qp_table_minus1 {
                bs.read_ue();
                bs.read_ue();
            }
        }
    }

    bs.skip(1); // sps_sao_enabled_flag
    if bs.read1() != 0 && sps.chroma_format_idc != 0 {
        bs.skip(1);
    }

    bs.skip(1); // sps_lmcs_enabled_flag
    sps.sps_weighted_pred_flag = bs.read1();
    sps.sps_weighted_bipred_flag = bs.read1();
    sps.sps_long_term_ref_pics_flag = bs.read1();

    if sps.sps_video_parameter_set_id != 0 {
        sps.sps_inter_layer_prediction_enabled_flag = bs.read1();
    }

    bs.skip(1);
    let sps_rpl1_same_as_rpl0_flag = bs.read1();
    for _ in 0..(2 - sps_rpl1_same_as_rpl0_flag) {
        let sps_num_ref_pic_lists = bs.read_ue();
        if sps_num_ref_pic_lists > 64 {
            return false;
        }
        for j in 0..sps_num_ref_pic_lists {
            if !h266_parse_pic_reflist(bs, sps_num_ref_pic_lists, j, sps) {
                return false;
            }
        }
    }

    bs.skip(1);
    if bs.read1() != 0 {
        bs.skip(1);
    }

    let sps_amvr_enabled_flag = bs.read(1) as u8;
    if bs.read1() != 0 {
        bs.skip(1);
    }

    bs.skip(1);
    if bs.read1() != 0 {
        bs.skip(1);
    }

    if bs.read1() != 0 {
        bs.skip(1);
    }

    let sps_six_minus_max_num_merge_cand = bs.read_ue();
    if sps_six_minus_max_num_merge_cand > 6 {
        return false;
    }
    bs.skip(1);
    if bs.read1() != 0 {
        bs.read_ue();
        bs.skip(1);
        if sps_amvr_enabled_flag != 0 {
            bs.skip(1);
        }
        if bs.read1() != 0 {
            bs.skip(1);
        }
    }

    bs.skip(2);
    let max_num_merge_cand = 6 - sps_six_minus_max_num_merge_cand;
    if max_num_merge_cand >= 2 && bs.read(1) != 0 && max_num_merge_cand >= 3 {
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
        bs.read_ue();
    }
    if bs.read1() != 0 {
        let sps_num_ladf_intervals_minus2 = bs.read(2) as u8;
        bs.read_se();
        for _ in 0..(sps_num_ladf_intervals_minus2 + 1) {
            bs.read_se();
            bs.read_ue();
        }
    }

    if bs.read1() != 0 {
        if sps_lfnst_enabled_flag != 0 {
            bs.skip(1);
        }
        if sps_act_enabled_flag != 0 && bs.read1() != 0 {
            bs.skip(1);
        }
    }

    bs.skip(2);
    if bs.read1() != 0 && bs.read1() != 0 {
        let num_ver = bs.read_ue();
        if num_ver > 3 {
            return false;
        }
        for _ in 0..num_ver {
            bs.read_ue();
        }
        let num_hor = bs.read_ue();
        if num_hor > 3 {
            return false;
        }
        for _ in 0..num_hor {
            bs.read_ue();
        }
    }

    if sps.sps_ptl_dpb_hrd_params_present_flag != 0 && bs.read1() != 0 {
        if !h266_parse_general_hrd_parameters(bs, &mut sps.general_hrd_parameters) {
            return false;
        }
        let first_sub_layer = if sps.sps_max_sublayers_minus1 != 0 && bs.read1() != 0 {
            0
        } else {
            sps.sps_max_sublayers_minus1
        };
        if !h266_parse_ols_timing_hrd_parameters(
            bs,
            first_sub_layer,
            sps.sps_max_sublayers_minus1,
            &sps.general_hrd_parameters,
        ) {
            return false;
        }
    }

    bs.skip(1);

    sps.vui_parameters_present_flag = bs.read1();
    if sps.vui_parameters_present_flag != 0 {
        let _sps_vui_payload_size_minus1 = bs.read_ue();
        bs.align();
        if !h266_parse_vui_parameters(bs, &mut sps.vui) {
            return false;
        }
    }

    !bs.has_error()
}

fn h266_parse_picture_parameter_set_rbsp(
    bs: &mut BitReader<'_>,
    pps: &mut H266PictureParameterSet,
) -> bool {
    pps.pps_pic_parameter_set_id = bs.read(6) as u8;
    pps.pps_seq_parameter_set_id = bs.read(4) as u8;
    bs.skip(1);
    pps.pps_pic_width_in_luma_samples = bs.read_ue();
    pps.pps_pic_height_in_luma_samples = bs.read_ue();
    pps.pps_conformance_window_flag = bs.read1();
    if pps.pps_conformance_window_flag != 0 {
        pps.conf_win.left_offset = bs.read_ue();
        pps.conf_win.right_offset = bs.read_ue();
        pps.conf_win.top_offset = bs.read_ue();
        pps.conf_win.bottom_offset = bs.read_ue();
    }
    !bs.has_error()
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
    let count = usize::from(dci.dci_num_ptls_minus1) + 1;
    dci.profile_tier_level
        .resize(count, H266ProfileTierLevel::default());
    for i in 0..count {
        if !h266_parse_profile_tier_level(bs, 1, 0, &mut dci.profile_tier_level[i]) {
            return false;
        }
    }
    !bs.has_error()
}

fn h266_generic_decode<T: Default>(
    buf: &[u8],
    escaped: bool,
    decode_rbsp: fn(&mut BitReader<'_>, &mut T) -> bool,
) -> Option<T> {
    let mut item = T::default();
    let mut bs = BitReader::new(buf, escaped);
    let zeroes = bs.read(2) as u8;
    let nuh_layer_id = bs.read(6) as u8;
    bs.skip(8);
    if bs.has_error() || zeroes != 0 || nuh_layer_id > H266_MAX_NUH_LAYER_ID {
        return None;
    }
    if decode_rbsp(&mut bs, &mut item) {
        Some(item)
    } else {
        None
    }
}

fn h266_parse_picture_header_rbsp<'a, F>(
    bs: &mut BitReader<'_>,
    get_matched_xps: &mut F,
    ph: &mut H266PictureHeader,
) -> bool
where
    F: FnMut(u8) -> H266MatchedXps<'a>,
{
    ph.ph_gdr_or_irap_pic_flag = bs.read1();
    ph.ph_non_ref_pic_flag = bs.read1();
    if ph.ph_gdr_or_irap_pic_flag != 0 {
        ph.ph_gdr_pic_flag = bs.read1();
    }
    ph.ph_inter_slice_allowed_flag = bs.read1();
    if ph.ph_inter_slice_allowed_flag != 0 {
        ph.ph_intra_slice_allowed_flag = bs.read1();
    } else {
        ph.ph_intra_slice_allowed_flag = 1;
    }
    ph.ph_pic_parameter_set_id = bs.read_ue();
    if ph.ph_pic_parameter_set_id > u32::from(H266_PPS_ID_MAX) {
        return false;
    }
    let matched = get_matched_xps(ph.ph_pic_parameter_set_id as u8);
    let Some(sps) = matched.sps else {
        return false;
    };
    let poc_lsb_bits = sps.sps_log2_max_pic_order_cnt_lsb_minus4.min(12) + 4;
    ph.ph_pic_order_cnt_lsb = bs.read(poc_lsb_bits);
    if ph.ph_gdr_pic_flag != 0 {
        ph.ph_recovery_poc_cnt = bs.read_ue();
    }
    bs.skip(usize::from(sps.sps_num_extra_ph_bits));
    if sps.sps_poc_msb_cycle_flag != 0 {
        ph.ph_poc_msb_cycle_present_flag = bs.read(1) as u8;
        if ph.ph_poc_msb_cycle_present_flag != 0 {
            let msb_bits = (sps.sps_poc_msb_cycle_len_minus1 + 1).min(32) as u8;
            ph.ph_poc_msb_cycle_val = bs.read(msb_bits);
        }
    }
    !bs.has_error()
}

fn h266_decode_picture_or_slice_header<'a, F>(
    buf: &[u8],
    escaped: bool,
    mut get_matched_xps: F,
    slice_mode: bool,
) -> Option<H266PictureHeader>
where
    F: FnMut(u8) -> H266MatchedXps<'a>,
{
    let mut bs = BitReader::new(buf, escaped);
    bs.skip(8);
    let nal_type_raw = bs.read(5) as u8;
    let nal_type = H266NalUnitType::from_u8(nal_type_raw)?;
    let nuh_temporal_id_plus1 = bs.read(3) as u8;
    if bs.has_error() {
        return None;
    }
    if slice_mode && bs.read1() == 0 {
        return None;
    }
    let mut ph = H266PictureHeader {
        nal_type,
        nuh_temporal_id_plus1,
        ..H266PictureHeader::default()
    };
    if h266_parse_picture_header_rbsp(&mut bs, &mut get_matched_xps, &mut ph) {
        Some(ph)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Public decoding, release, and accessor APIs
// ---------------------------------------------------------------------------

/// Decodes an H.266 Video Parameter Set NAL unit (`h266_decode_vps`).
pub fn h266_decode_vps(buf: &[u8], escaped: bool) -> Option<H266VideoParameterSet> {
    h266_generic_decode(buf, escaped, h266_parse_video_parameter_set_rbsp)
}

/// Decodes an H.266 Sequence Parameter Set NAL unit (`h266_decode_sps`).
pub fn h266_decode_sps(buf: &[u8], escaped: bool) -> Option<H266SequenceParameterSet> {
    h266_generic_decode(buf, escaped, h266_parse_sequence_parameter_set_rbsp)
}

/// Decodes an H.266 Picture Parameter Set NAL unit (`h266_decode_pps`).
pub fn h266_decode_pps(buf: &[u8], escaped: bool) -> Option<H266PictureParameterSet> {
    h266_generic_decode(buf, escaped, h266_parse_picture_parameter_set_rbsp)
}

/// Decodes an H.266 Decoding Capability Information NAL unit (`h266_decode_dci`).
pub fn h266_decode_dci(buf: &[u8], escaped: bool) -> Option<H266DecodingCapabilityInformation> {
    h266_generic_decode(buf, escaped, h266_parse_decoding_capability_information_rbsp)
}

/// Decodes an H.266 Picture Header NAL unit (`h266_decode_picture_header`).
pub fn h266_decode_picture_header<'a, F>(
    buf: &[u8],
    escaped: bool,
    get_matched_xps: F,
) -> Option<H266PictureHeader>
where
    F: FnMut(u8) -> H266MatchedXps<'a>,
{
    h266_decode_picture_or_slice_header(buf, escaped, get_matched_xps, false)
}

/// Decodes an H.266 Slice Header carrying an inline Picture Header (`h266_decode_slice_header`).
pub fn h266_decode_slice_header<'a, F>(
    buf: &[u8],
    escaped: bool,
    get_matched_xps: F,
) -> Option<H266PictureHeader>
where
    F: FnMut(u8) -> H266MatchedXps<'a>,
{
    h266_decode_picture_or_slice_header(buf, escaped, get_matched_xps, true)
}

/// Releases an [`H266VideoParameterSet`] (`h266_rbsp_release_vps`).
#[inline]
pub fn h266_rbsp_release_vps(vps: H266VideoParameterSet) {
    drop(vps);
}

/// Releases an [`H266SequenceParameterSet`] (`h266_rbsp_release_sps`).
#[inline]
pub fn h266_rbsp_release_sps(sps: H266SequenceParameterSet) {
    drop(sps);
}

/// Releases an [`H266PictureParameterSet`] (`h266_rbsp_release_pps`).
#[inline]
pub fn h266_rbsp_release_pps(pps: H266PictureParameterSet) {
    drop(pps);
}

/// Releases an [`H266DecodingCapabilityInformation`] (`h266_rbsp_release_dci`).
#[inline]
pub fn h266_rbsp_release_dci(dci: H266DecodingCapabilityInformation) {
    drop(dci);
}

/// Releases an [`H266PictureHeader`] (`h266_rbsp_release_picture_header`).
#[inline]
pub fn h266_rbsp_release_picture_header(ph: H266PictureHeader) {
    drop(ph);
}

/// Returns `sps_video_parameter_set_id` (`h266_get_sps_vps_id`).
#[inline]
pub const fn h266_get_sps_vps_id(sps: &H266SequenceParameterSet) -> u8 {
    sps.sps_video_parameter_set_id
}

/// Returns `pps_seq_parameter_set_id` (`h266_get_pps_sps_id`).
#[inline]
pub const fn h266_get_pps_sps_id(pps: &H266PictureParameterSet) -> u8 {
    pps.pps_seq_parameter_set_id
}

/// Returns `ph_pic_parameter_set_id` (`h266_get_picture_header_pps_id`).
#[inline]
pub const fn h266_get_picture_header_pps_id(ph: &H266PictureHeader) -> u8 {
    ph.ph_pic_parameter_set_id as u8
}

/// Returns `ph_pic_order_cnt_lsb` (`h266_get_picture_header_poc_lsb`).
#[inline]
pub const fn h266_get_picture_header_poc_lsb(ph: &H266PictureHeader) -> u32 {
    ph.ph_pic_order_cnt_lsb
}

/// Quickly extracts the VPS, SPS, or PPS identifier from a raw NAL buffer (`h266_get_xps_id`).
pub fn h266_get_xps_id(buf: &[u8]) -> Option<u8> {
    if buf.len() < 3 {
        return None;
    }
    let nal_type = h266_get_nal_type(buf)?;
    let mut bs = BitReader::new(&buf[2..], false);
    match nal_type {
        H266NalUnitType::Pps => {
            let id = bs.read(6) as u8;
            if id > H266_PPS_ID_MAX {
                None
            } else {
                Some(id)
            }
        }
        H266NalUnitType::Sps => {
            let id = bs.read(4) as u8;
            if id > H266_SPS_ID_MAX {
                None
            } else {
                Some(id)
            }
        }
        _ => {
            let id = bs.read(4) as u8;
            if id > H266_VPS_ID_MAX || id == 0 {
                None
            } else {
                Some(id)
            }
        }
    }
}

/// Extracts `(general_profile_idc, general_level_idc)` from DCI or SPS (`h266_get_profile_tier_level`).
pub fn h266_get_profile_tier_level(
    dci: Option<&H266DecodingCapabilityInformation>,
    sps: Option<&H266SequenceParameterSet>,
) -> Option<(u8, u8)> {
    let ptl = if let Some(dci) = dci {
        dci.profile_tier_level.first()?
    } else if let Some(sps) = sps {
        if sps.sps_ptl_dpb_hrd_params_present_flag == 0 {
            return None;
        }
        sps.profile_tier_level.first()?
    } else {
        return None;
    };
    Some((ptl.general_profile_idc, ptl.general_level_idc))
}

/// Extracts coded and cropped picture dimensions from an SPS (`h266_get_picture_size`).
pub fn h266_get_picture_size(sps: &H266SequenceParameterSet) -> Option<H266PictureSize> {
    h26x_get_picture_size(
        sps.chroma_format_idc,
        sps.pic_width_max_in_luma_samples,
        sps.pic_height_max_in_luma_samples,
        &sps.conf_win,
    )
}

/// Extracts the frame rate `(time_scale / num_units_in_tick)` from SPS HRD parameters
/// (`h266_get_frame_rate`).
pub fn h266_get_frame_rate(
    sps: &H266SequenceParameterSet,
    _vps: Option<&H266VideoParameterSet>,
) -> Option<VlcRational> {
    let num = sps.general_hrd_parameters.time_scale;
    let den = sps.general_hrd_parameters.num_units_in_tick;
    if num != 0 && den != 0 {
        Some(VlcRational::new(num, den))
    } else {
        None
    }
}

/// Extracts the sample aspect ratio from SPS VUI parameters (`h266_get_aspect_ratio`).
pub fn h266_get_aspect_ratio(sps: &H266SequenceParameterSet) -> Option<VlcRational> {
    if sps.vui.aspect_ratio_info_present_flag == 0 {
        return None;
    }
    h26x_get_aspect_ratio(&sps.vui.ar)
}

/// Returns `(chroma_format_idc, luma_bit_depth, chroma_bit_depth)` (`h266_get_chroma_luma`).
#[inline]
pub const fn h266_get_chroma_luma(sps: &H266SequenceParameterSet) -> (u8, u8, u8) {
    let depth = (sps.sps_bitdepth_minus8 + 8) as u8;
    (sps.chroma_format_idc, depth, depth)
}

/// Extracts VLC colorimetry metadata from SPS VUI parameters (`h266_get_colorimetry`).
pub fn h266_get_colorimetry(sps: &H266SequenceParameterSet) -> Option<H266Colorimetry> {
    if sps.vui_parameters_present_flag == 0 {
        return None;
    }
    Some(H266Colorimetry {
        primaries: iso_23001_8_cp_to_vlc_primaries(sps.vui.colour.colour_primaries),
        transfer: iso_23001_8_tc_to_vlc_xfer(sps.vui.colour.transfer_characteristics),
        colorspace: iso_23001_8_mc_to_vlc_coeffs(sps.vui.colour.matrix_coeffs),
        full_range: if sps.vui.colour.full_range_flag != 0 {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        },
    })
}

/// Infers the slice type from the picture header (`h266_get_slice_type`).
#[inline]
pub const fn h266_get_slice_type(ph: &H266PictureHeader) -> H266SliceType {
    if ph.ph_inter_slice_allowed_flag == 0 {
        H266SliceType::I
    } else {
        H266SliceType::Unknown
    }
}

// ---------------------------------------------------------------------------
// POC computing (Section 8.3.1 of H.266 / VVC)
// ---------------------------------------------------------------------------

/// Previous Tid0 picture order count state inside [`H266PocCtx`].
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct H266PrevTid0PicOrderCnt {
    pub lsb: i32,
    pub msb: i32,
}

/// Picture Order Count tracking context (`h266_poc_ctx_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct H266PocCtx {
    pub prev_tid0_pic_order_cnt: H266PrevTid0PicOrderCnt,
    pub handle_cra_as_clvs_start_flag: bool,
    /// Must be set on stream start or on `H266_NAL_EOS`.
    pub first_picture: bool,
}

impl Default for H266PocCtx {
    fn default() -> Self {
        Self {
            prev_tid0_pic_order_cnt: H266PrevTid0PicOrderCnt::default(),
            handle_cra_as_clvs_start_flag: false,
            first_picture: true,
        }
    }
}

/// C-compatible alias for [`H266PocCtx`].
#[allow(non_camel_case_types)]
pub type h266_poc_ctx_t = H266PocCtx;

/// Resets an [`H266PocCtx`] to initial state (`h266_poc_ctx_init`).
#[inline]
pub fn h266_poc_ctx_init(ctx: &mut H266PocCtx) {
    ctx.prev_tid0_pic_order_cnt.lsb = 0;
    ctx.prev_tid0_pic_order_cnt.msb = 0;
    ctx.first_picture = true;
    ctx.handle_cra_as_clvs_start_flag = false;
}

/// Computes the Picture Order Count for a picture/slice header and updates `ctx`
/// (`h266_compute_picture_order_count`).
pub fn h266_compute_picture_order_count(
    sps: &H266SequenceParameterSet,
    ph: &H266PictureHeader,
    ctx: &mut H266PocCtx,
) -> i32 {
    let no_output_before_recovery_flag = ctx.first_picture
        || ph.nal_type == H266NalUnitType::IdrWRadl
        || ph.nal_type == H266NalUnitType::IdrNLp
        || ctx.handle_cra_as_clvs_start_flag;

    let is_clvss = ph.nal_type >= H266NalUnitType::IdrWRadl
        && ph.nal_type <= H266NalUnitType::RsvIrap11
        && no_output_before_recovery_flag;

    let max_poc_lsb: i64 = 1i64 << (sps.sps_log2_max_pic_order_cnt_lsb_minus4.min(12) + 4);

    let poc_msb: i64 = if ph.ph_poc_msb_cycle_present_flag != 0 {
        i64::from(ph.ph_poc_msb_cycle_val).saturating_mul(max_poc_lsb)
    } else if is_clvss {
        0
    } else {
        let prev_lsb = ctx.prev_tid0_pic_order_cnt.lsb;
        let prev_msb = ctx.prev_tid0_pic_order_cnt.msb;
        let mut msb = i64::from(prev_msb);
        let order_diff = i64::from(ph.ph_pic_order_cnt_lsb) - i64::from(prev_lsb);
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
        ctx.prev_tid0_pic_order_cnt.msb = poc_msb as i32;
        ctx.prev_tid0_pic_order_cnt.lsb = ph.ph_pic_order_cnt_lsb as i32;
    }

    ctx.first_picture = false;

    (poc_msb + i64::from(ph.ph_pic_order_cnt_lsb)) as i32
}

// ---------------------------------------------------------------------------
// VVCDecoderConfigurationRecord & Annex-B extradata builders / parsers
// ---------------------------------------------------------------------------

/// Appends a parameter-set or SEI NAL unit to `params` (`h266_add_NALtoParams`).
pub fn h266_add_nal_to_params<'a>(nal: &'a [u8], params: &mut H266DcrParams<'a>) {
    if nal.len() < 2 || nal.len() > usize::from(u16::MAX) {
        return;
    }
    let Some(nal_type) = h266_get_nal_type(nal) else {
        return;
    };
    match nal_type {
        H266NalUnitType::Opi => params.opi = Some(Cow::Borrowed(nal)),
        H266NalUnitType::Dci => params.dci = Some(Cow::Borrowed(nal)),
        H266NalUnitType::Vps => {
            if params.vps.len() < H266_MAX_NUM_VPS {
                params.vps.push(Cow::Borrowed(nal));
            }
        }
        H266NalUnitType::Sps => {
            if params.sps.len() < H266_MAX_NUM_SPS {
                params.sps.push(Cow::Borrowed(nal));
            }
        }
        H266NalUnitType::Pps => {
            if params.pps.len() < H266_MAX_NUM_PPS {
                params.pps.push(Cow::Borrowed(nal));
            }
        }
        H266NalUnitType::PrefixSei => {
            if params.seipref.len() < H266_MAX_NUM_SEI {
                params.seipref.push(Cow::Borrowed(nal));
            }
        }
        H266NalUnitType::SuffixSei => {
            if params.seisuff.len() < H266_MAX_NUM_SEI {
                params.seisuff.push(Cow::Borrowed(nal));
            }
        }
        _ => {}
    }
}

/// C-named wrapper for [`h266_add_nal_to_params`].
#[allow(non_snake_case)]
pub fn h266_add_NALtoParams<'a>(nal: &'a [u8], params: &mut H266DcrParams<'a>) {
    h266_add_nal_to_params(nal, params);
}

fn write_dcr_nal_array(
    out: &mut Vec<u8>,
    nal_type: H266NalUnitType,
    completeness: bool,
    nals: &[Cow<'_, [u8]>],
) {
    if nals.is_empty() {
        return;
    }
    let header_byte = (nal_type as u8) | if completeness { 0x80 } else { 0 };
    out.push(header_byte);
    out.extend_from_slice(&(nals.len() as u16).to_be_bytes());
    for nal in nals {
        out.extend_from_slice(&(nal.len() as u16).to_be_bytes());
        out.extend_from_slice(nal.as_ref());
    }
}

/// Serializes a `VVCDecoderConfigurationRecord` from `params`
/// (`h266_create_DecoderConfigurationRecord`).
pub fn h266_create_decoder_configuration_record(
    params: &H266DcrParams<'_>,
    completeness: bool,
) -> Option<Vec<u8>> {
    let values = if let Some(v) = params.values {
        v
    } else {
        let first_sps = params.sps.first()?;
        let sps = h266_decode_sps(first_sps.as_ref(), true)?;
        let sz = h266_get_picture_size(&sps).unwrap_or_default();
        H266DcrValues {
            nal_length_size: 4,
            ptl_present_flag: sps.sps_ptl_dpb_hrd_params_present_flag,
            ols_idx: 0,
            num_sublayers: sps.sps_max_sublayers_minus1 + 1,
            constant_frame_rate: 1,
            chroma_format_idc: sps.chroma_format_idc,
            bit_depth_minus8: sps.sps_bitdepth_minus8 as u8,
            ptl: sps.profile_tier_level.first().copied().unwrap_or_default(),
            max_picture_width: sz.visible_width as u16,
            max_picture_height: sz.visible_height as u16,
            avg_frame_rate: 0,
        }
    };

    if values.nal_length_size != 1 && values.nal_length_size != 2 && values.nal_length_size != 4 {
        return None;
    }
    if usize::from(values.num_sublayers) > H266_MAX_NUM_SUBLAYERS {
        return None;
    }

    let num_bytes_constraint_info = h266_gci_num_constraint_bytes(&values.ptl);
    if usize::from(num_bytes_constraint_info) > H266_MAX_CONSTRAINT_BYTES {
        return None;
    }

    let mut out = Vec::new();
    let byte0 = 0xF8 | ((values.nal_length_size - 1) << 1) | (values.ptl_present_flag & 1);
    out.push(byte0);

    if values.ptl_present_flag != 0 {
        let mut bw = BitWriter::with_capacity(64);
        bw.write_bits(9, u32::from(values.ols_idx));
        bw.write_bits(3, u32::from(values.num_sublayers));
        bw.write_bits(2, u32::from(values.constant_frame_rate));
        bw.write_bits(2, u32::from(values.chroma_format_idc));
        bw.write_bits(3, u32::from(values.bit_depth_minus8));
        bw.write_bits(5, 0x1f); // reserved

        bw.write_bits(2, 0x00); // reserved
        bw.write_bits(6, u32::from(num_bytes_constraint_info.max(1)));
        bw.write_bits(7, u32::from(values.ptl.general_profile_idc));
        bw.write_bits(1, u32::from(values.ptl.general_tier_flag));
        bw.write_bits(8, u32::from(values.ptl.general_level_idc));

        bw.write_bits(1, u32::from(values.ptl.ptl_frame_only_constraint_flag));
        bw.write_bits(1, u32::from(values.ptl.ptl_multilayer_enabled_flag));
        if num_bytes_constraint_info != 0 {
            let n = usize::from(num_bytes_constraint_info);
            for i in 0..n {
                let bits = if i + 1 < n { 8 } else { 6 };
                bw.write_bits(bits, u32::from(values.ptl.constraints_info.constraint_bytes[i]));
            }
        } else {
            bw.write_bits(6, 0);
        }
        debug_assert!(bw.is_aligned());

        let sublayer_count = values.num_sublayers.saturating_sub(1);
        if values.num_sublayers > 1 {
            bw.write_bits(8 - sublayer_count, 0x00);
            for i in 0..usize::from(sublayer_count) {
                bw.write_bits(
                    1,
                    u32::from(values.ptl.ptl_sublayer_level_present_flag[i] != 0),
                );
            }
        }
        for i in 0..usize::from(sublayer_count) {
            if values.ptl.ptl_sublayer_level_present_flag[i] != 0 {
                bw.write_bits(8, u32::from(values.ptl.ptl_sublayer_level_idc[i]));
            }
        }
        debug_assert!(bw.is_aligned());

        bw.write_bits(8, u32::from(values.ptl.ptl_num_sub_profiles));
        for i in 0..usize::from(values.ptl.ptl_num_sub_profiles) {
            bw.write_bits(32, values.ptl.ptl_general_sub_profile_idc[i]);
        }

        bw.write_bits(16, u32::from(values.max_picture_width));
        bw.write_bits(16, u32::from(values.max_picture_height));
        bw.write_bits(16, u32::from(values.avg_frame_rate));
        out.extend_from_slice(&bw.into_bytes());
    }

    let num_arrays = u8::from(params.opi.is_some())
        + u8::from(params.dci.is_some())
        + u8::from(!params.vps.is_empty())
        + u8::from(!params.sps.is_empty())
        + u8::from(!params.pps.is_empty())
        + u8::from(!params.seipref.is_empty())
        + u8::from(!params.seisuff.is_empty());
    out.push(num_arrays);

    let comp_flag = if completeness { 0x80 } else { 0 };
    if let Some(opi) = &params.opi {
        out.push((H266NalUnitType::Opi as u8) | comp_flag);
        out.extend_from_slice(&(opi.len() as u16).to_be_bytes());
        out.extend_from_slice(opi.as_ref());
    }
    if let Some(dci) = &params.dci {
        out.push((H266NalUnitType::Dci as u8) | comp_flag);
        out.extend_from_slice(&(dci.len() as u16).to_be_bytes());
        out.extend_from_slice(dci.as_ref());
    }
    write_dcr_nal_array(&mut out, H266NalUnitType::Vps, completeness, &params.vps);
    write_dcr_nal_array(&mut out, H266NalUnitType::Sps, completeness, &params.sps);
    write_dcr_nal_array(&mut out, H266NalUnitType::Pps, completeness, &params.pps);
    write_dcr_nal_array(
        &mut out,
        H266NalUnitType::PrefixSei,
        completeness,
        &params.seipref,
    );
    write_dcr_nal_array(
        &mut out,
        H266NalUnitType::SuffixSei,
        completeness,
        &params.seisuff,
    );

    Some(out)
}

/// C-named wrapper for [`h266_create_decoder_configuration_record`].
#[allow(non_snake_case)]
pub fn h266_create_DecoderConfigurationRecord(
    params: &H266DcrParams<'_>,
    completeness: bool,
) -> Option<Vec<u8>> {
    h266_create_decoder_configuration_record(params, completeness)
}

/// Parses a `VVCDecoderConfigurationRecord` buffer into `params`
/// (`h266_parse_DecoderConfigurationRecord`).
pub fn h266_parse_decoder_configuration_record<'a>(
    buf: &'a [u8],
    params: &mut H266DcrParams<'a>,
) -> bool {
    let Some(values) = params.values.as_mut() else {
        return false;
    };

    let offset = {
        let mut bs = BitReader::new(buf, false);
        bs.skip(5);
        values.nal_length_size = (bs.read(2) as u8) + 1;
        if values.nal_length_size == 3 {
            return false;
        }
        values.ptl_present_flag = bs.read(1) as u8;
        if values.ptl_present_flag != 0 {
            values.ols_idx = bs.read(9) as u16;
            values.num_sublayers = bs.read(3) as u8;
            values.constant_frame_rate = bs.read(2) as u8;
            values.chroma_format_idc = bs.read(2) as u8;
            values.bit_depth_minus8 = bs.read(3) as u8;
            bs.skip(5); // reserved

            bs.skip(2); // reserved
            let num_bytes_constraint_info = bs.read(6) as usize;
            if num_bytes_constraint_info > H266_MAX_CONSTRAINT_BYTES {
                return false;
            }
            let ptl = &mut values.ptl;
            ptl.constraints_info.gci_present = u8::from(num_bytes_constraint_info > 1);
            if num_bytes_constraint_info * 8 > H266_MIN_CONSTRAINT_BITS {
                ptl.constraints_info.gci_num_additional_bits =
                    (num_bytes_constraint_info * 8 - H266_MIN_CONSTRAINT_BITS) as u8;
            } else {
                ptl.constraints_info.gci_num_additional_bits = 0;
            }

            ptl.general_profile_idc = bs.read(7) as u8;
            ptl.general_tier_flag = bs.read(1) as u8;
            ptl.general_level_idc = bs.read(8) as u8;

            ptl.ptl_frame_only_constraint_flag = bs.read(1) as u8;
            ptl.ptl_multilayer_enabled_flag = bs.read(1) as u8;
            if num_bytes_constraint_info > 0 {
                for i in 0..(num_bytes_constraint_info - 1) {
                    ptl.constraints_info.constraint_bytes[i] = bs.read(8) as u8;
                }
                ptl.constraints_info.constraint_bytes[num_bytes_constraint_info - 1] =
                    bs.read(6) as u8;
            } else {
                bs.skip(6);
            }

            if !bs.is_aligned() {
                return false;
            }
            if values.num_sublayers > 1 {
                let sub = usize::from(values.num_sublayers - 1);
                if sub > H266_MAX_NUM_PTL_SUBLAYERS {
                    return false;
                }
                bs.skip(8 - sub);
                for i in 0..sub {
                    ptl.ptl_sublayer_level_present_flag[i] = bs.read(1) as u8;
                }
                for i in 0..sub {
                    if ptl.ptl_sublayer_level_present_flag[i] != 0 {
                        ptl.ptl_sublayer_level_idc[i] = bs.read(8) as u8;
                    }
                }
                if !bs.is_aligned() {
                    return false;
                }
            }

            ptl.ptl_num_sub_profiles = bs.read(8) as u8;
            for i in 0..usize::from(ptl.ptl_num_sub_profiles) {
                ptl.ptl_general_sub_profile_idc[i] = bs.read(32);
            }
            values.max_picture_width = bs.read(16) as u16;
            values.max_picture_height = bs.read(16) as u16;
            values.avg_frame_rate = bs.read(16) as u16;
        }
        if !bs.is_aligned() || bs.is_eof() {
            return false;
        }
        bs.byte_pos()
    };

    let mut rem = &buf[offset..];
    if rem.is_empty() {
        return false;
    }
    let num_array = rem[0];
    rem = &rem[1..];

    for _ in 0..num_array {
        if rem.len() < 3 {
            return false;
        }
        let Some(nal_type) = H266NalUnitType::from_u8(rem[0] & 0x1f) else {
            return false;
        };
        rem = &rem[1..];

        let num_nal = if nal_type != H266NalUnitType::Opi && nal_type != H266NalUnitType::Dci {
            if rem.len() < 3 {
                return false;
            }
            let n = u16::from_be_bytes([rem[0], rem[1]]);
            rem = &rem[2..];
            n
        } else {
            1
        };

        for _ in 0..num_nal {
            if rem.len() < 2 {
                return false;
            }
            let nalu_length = usize::from(u16::from_be_bytes([rem[0], rem[1]]));
            if rem.len() < nalu_length + 2 {
                return false;
            }
            h266_add_nal_to_params(&rem[2..2 + nalu_length], params);
            rem = &rem[2 + nalu_length..];
        }
    }

    true
}

/// C-named wrapper for [`h266_parse_decoder_configuration_record`].
#[allow(non_snake_case)]
pub fn h266_parse_DecoderConfigurationRecord<'a>(
    buf: &'a [u8],
    params: &mut H266DcrParams<'a>,
) -> bool {
    h266_parse_decoder_configuration_record(buf, params)
}

/// Builds Annex-B extradata (`0x00 0x00 0x00 0x01` start-code prefixed NAL units) from `params`
/// (`h266_create_AnnexbExtradataFromParams`).
pub fn h266_create_annexb_extradata_from_params(params: &H266DcrParams<'_>) -> Vec<u8> {
    let single_opi = params.opi.as_deref();
    let single_dci = params.dci.as_deref();

    let total_size: usize = single_opi.map_or(0, |s| 4 + s.len())
        + single_dci.map_or(0, |s| 4 + s.len())
        + params.vps.iter().map(|s| 4 + s.len()).sum::<usize>()
        + params.sps.iter().map(|s| 4 + s.len()).sum::<usize>()
        + params.pps.iter().map(|s| 4 + s.len()).sum::<usize>()
        + params.seipref.iter().map(|s| 4 + s.len()).sum::<usize>()
        + params.seisuff.iter().map(|s| 4 + s.len()).sum::<usize>();

    let mut out = Vec::with_capacity(total_size);
    let append_nal = |dst: &mut Vec<u8>, nal: &[u8]| {
        dst.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
        dst.extend_from_slice(nal);
    };

    if let Some(opi) = single_opi {
        append_nal(&mut out, opi);
    }
    if let Some(dci) = single_dci {
        append_nal(&mut out, dci);
    }
    for nal in &params.vps {
        append_nal(&mut out, nal.as_ref());
    }
    for nal in &params.sps {
        append_nal(&mut out, nal.as_ref());
    }
    for nal in &params.pps {
        append_nal(&mut out, nal.as_ref());
    }
    for nal in &params.seipref {
        append_nal(&mut out, nal.as_ref());
    }
    for nal in &params.seisuff {
        append_nal(&mut out, nal.as_ref());
    }
    out
}

/// C-named wrapper for [`h266_create_annexb_extradata_from_params`].
#[allow(non_snake_case)]
pub fn h266_create_AnnexbExtradataFromParams(params: &H266DcrParams<'_>) -> Vec<u8> {
    h266_create_annexb_extradata_from_params(params)
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn write_ue(bw: &mut BitWriter, val: u32) {
        let code_num = val + 1;
        let leading_zeros = 31 - code_num.leading_zeros();
        bw.write_bits(leading_zeros as u8, 0);
        bw.write_bits((leading_zeros + 1) as u8, code_num);
    }

    fn write_se(bw: &mut BitWriter, val: i32) {
        let mapped = if val <= 0 {
            ((-val) as u32) * 2
        } else {
            (val as u32) * 2 - 1
        };
        write_ue(bw, mapped);
    }

    fn build_minimal_sps_nal() -> Vec<u8> {
        let mut bw = BitWriter::with_capacity(64);
        // NAL header: layer=0, type=SPS(15), tid_plus1=1
        bw.write_bits(2, 0);
        bw.write_bits(6, 0);
        bw.write_bits(5, H266NalUnitType::Sps as u8 as u32);
        bw.write_bits(3, 1);

        // sps_decoding_parameter_set_id(4)=0, sps_video_parameter_set_id(4)=1
        bw.write_bits(4, 0);
        bw.write_bits(4, 1);
        // sps_max_sublayers_minus1(3)=0, chroma_format_idc(2)=1 (4:2:0), log2_ctu_size_minus5(2)=2 (128)
        bw.write_bits(3, 0);
        bw.write_bits(2, 1);
        bw.write_bits(2, 2);
        // sps_ptl_dpb_hrd_params_present_flag = 1
        bw.write_bits(1, 1);
        // PTL: profile=Main10(1), tier=0, level=51, frame_only=1, multilayer=0, gci_present=0
        bw.write_bits(7, u32::from(H266_PROFILE_IDC_MAIN_10));
        bw.write_bits(1, 0);
        bw.write_bits(8, 51);
        bw.write_bits(1, 1);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0); // gci_present = 0
        // align to byte boundary (6 bits padding)
        while !bw.is_aligned() {
            bw.write_bits(1, 0);
        }
        // ptl_num_sub_profiles = 0
        bw.write_bits(8, 0);

        // sps_gdr_enabled_flag=0, sps_ref_pic_resampling_enabled_flag=0
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        // width=1920, height=1088, conformance_window=1 (bottom=4 -> visible=1080)
        write_ue(&mut bw, 1920);
        write_ue(&mut bw, 1088);
        bw.write_bits(1, 1);
        write_ue(&mut bw, 0);
        write_ue(&mut bw, 0);
        write_ue(&mut bw, 0);
        write_ue(&mut bw, 4);

        // sps_subpic_info_present_flag=0
        bw.write_bits(1, 0);
        // sps_bitdepth_minus8=2 (10-bit), 2 skipped bits, log2_max_poc_lsb_minus4=4 (8 bits -> 256)
        write_ue(&mut bw, 2);
        bw.write_bits(2, 0);
        bw.write_bits(4, 4);
        // sps_poc_msb_cycle_flag=0, extra_ph_bytes=0, extra_sh_bytes=0
        bw.write_bits(1, 0);
        bw.write_bits(2, 0);
        bw.write_bits(2, 0);
        // dpb_parameters (sublayers=0)
        write_ue(&mut bw, 4);
        write_ue(&mut bw, 2);
        write_ue(&mut bw, 0);

        // log2_min_luma_coding_block_size_minus2, partition_constraints, mtt depths
        write_ue(&mut bw, 0);
        bw.write_bits(1, 0);
        write_ue(&mut bw, 0);
        write_ue(&mut bw, 0); // intra mtt=0
        bw.write_bits(1, 0); // dual_tree_intra=0
        write_ue(&mut bw, 0);
        write_ue(&mut bw, 0); // inter mtt=0
        bw.write_bits(1, 0); // max_luma_transform_size_64_flag=0 (ctb_size_y=128 > 32)
        bw.write_bits(1, 0); // transform_skip=0
        bw.write_bits(1, 0); // mts=0
        bw.write_bits(1, 0); // lfnst=0

        // chroma QP tables (chroma_format_idc=1)
        bw.write_bits(1, 0); // joint_cbcr=0
        bw.write_bits(1, 1); // same_qp_table=1
        write_se(&mut bw, 0);
        write_ue(&mut bw, 0);
        write_ue(&mut bw, 0);
        write_ue(&mut bw, 0);

        // sao=0, alf=0, lmcs=0, weighted_pred=0, weighted_bipred=0, long_term_ref=0, inter_layer=0
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0); // vps_id == 1 -> inter_layer_prediction_enabled_flag
        // idr_rpl_present_flag=0, rpl1_same_as_rpl0=1
        bw.write_bits(1, 0);
        bw.write_bits(1, 1);
        write_ue(&mut bw, 0); // sps_num_ref_pic_lists[0] = 0

        // sbtmvp=0, tmwp=0, amvr=0, bdof=0, smvd=0, dmvr=0, mmvd=0
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        // six_minus_max_num_merge_cand=1 (max=5), sbt=0, affine=0, 2 skipped, gpm=0
        write_ue(&mut bw, 1);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(2, 0);
        bw.write_bits(1, 0); // gpm=0

        // log2_parallel_merge_level, 3 skipped, cclm(chroma!=0)=0, chroma420(2)=0, palette=0
        write_ue(&mut bw, 0);
        bw.write_bits(3, 0);
        bw.write_bits(1, 0);
        bw.write_bits(2, 0);
        bw.write_bits(1, 0);
        // ibc=0, ladf=0, explicit_scaling=0, 2 skipped, virtual_boundaries=0
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);
        bw.write_bits(2, 0);
        bw.write_bits(1, 0);

        // timing_hrd_params_present_flag = 1
        bw.write_bits(1, 1);
        bw.write_bits(32, 1001); // num_units_in_tick
        bw.write_bits(32, 60000); // time_scale
        bw.write_bits(1, 0); // general_nal_hrd=0
        bw.write_bits(1, 0); // general_vcl_hrd=0
        // fixed_pic_rate_general_flag=1 for sublayer 0
        bw.write_bits(1, 1);

        // 1 skipped bit before VUI
        bw.write_bits(1, 0);
        // vui_parameters_present_flag = 1
        bw.write_bits(1, 1);
        write_ue(&mut bw, 5); // vui_payload_size_minus1
        while !bw.is_aligned() {
            bw.write_bits(1, 0);
        }
        // VUI: progressive=1, interlaced=0, 2 skipped, ar_present=1, ar_const=1, idc=1 (1:1)
        bw.write_bits(1, 1);
        bw.write_bits(1, 0);
        bw.write_bits(2, 0);
        bw.write_bits(1, 1);
        bw.write_bits(1, 1);
        bw.write_bits(8, 1);
        // overscan=0, colour_description=1 (BT.709, BT.709, BT.709, limited=0), chroma_loc=0
        bw.write_bits(1, 0);
        bw.write_bits(1, 1);
        bw.write_bits(8, 1);
        bw.write_bits(8, 1);
        bw.write_bits(8, 1);
        bw.write_bits(1, 0);
        bw.write_bits(1, 0);

        bw.into_bytes()
    }

    #[test]
    fn test_nal_header_constants_and_xps_id() {
        assert_eq!(H266_MAX_CONSTRAINT_BYTES, 41);
        assert!(h266_isvvcC(&[0xF8 | (3 << 1)]));
        assert!(!h266_isvvcC(&[0x70]));
        assert!(!h266_isvvcC(&[]));

        let sps_hdr = [0x04u8, (H266NalUnitType::Sps as u8) << 3 | 0x01, 0x35];
        assert_eq!(h266_get_nal_layer(&sps_hdr), Some(0x04));
        assert_eq!(h266_get_nal_type(&sps_hdr), Some(H266NalUnitType::Sps));
        // Upper 4 bits of byte[2] = 0x35 >> 4 = 3
        assert_eq!(h266_get_xps_id(&sps_hdr), Some(3));

        let vps_zero = [0x00u8, (H266NalUnitType::Vps as u8) << 3 | 0x01, 0x00];
        assert_eq!(h266_get_xps_id(&vps_zero), None);

        let pps_hdr = [0x00u8, (H266NalUnitType::Pps as u8) << 3 | 0x01, 0xFC];
        assert_eq!(h266_get_xps_id(&pps_hdr), Some(63));
    }

    #[test]
    fn test_sps_decode_and_metadata_queries() {
        let sps_nal = build_minimal_sps_nal();
        let sps = h266_decode_sps(&sps_nal, false).expect("valid SPS must decode");

        assert_eq!(h266_get_sps_vps_id(&sps), 1);
        assert_eq!(
            h266_get_profile_tier_level(None, Some(&sps)),
            Some((H266_PROFILE_IDC_MAIN_10, 51))
        );
        assert_eq!(h266_get_chroma_luma(&sps), (1, 10, 10));
        assert_eq!(
            h266_get_picture_size(&sps),
            Some(H266PictureSize {
                offset_x: 0,
                offset_y: 0,
                width: 1920,
                height: 1088,
                visible_width: 1920,
                visible_height: 1080,
            })
        );
        assert_eq!(
            h266_get_frame_rate(&sps, None),
            Some(VlcRational::new(60000, 1001))
        );
        assert_eq!(h266_get_aspect_ratio(&sps), Some(VlcRational::new(1, 1)));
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
    fn test_poc_computation_and_wraparound() {
        let sps = h266_decode_sps(&build_minimal_sps_nal(), false).unwrap();
        let mut ctx = H266PocCtx::default();
        h266_poc_ctx_init(&mut ctx);

        let idr = H266PictureHeader {
            nal_type: H266NalUnitType::IdrNLp,
            nuh_temporal_id_plus1: 1,
            ph_pic_order_cnt_lsb: 0,
            ..H266PictureHeader::default()
        };
        assert_eq!(h266_compute_picture_order_count(&sps, &idr, &mut ctx), 0);
        assert_eq!(h266_get_slice_type(&idr), H266SliceType::I);

        // MaxPicOrderCntLsb = 256, half = 128. Jump from 0 -> 200 triggers negative MSB wrap.
        let trail_200 = H266PictureHeader {
            nal_type: H266NalUnitType::Trail,
            nuh_temporal_id_plus1: 1,
            ph_pic_order_cnt_lsb: 200,
            ph_inter_slice_allowed_flag: 1,
            ..H266PictureHeader::default()
        };
        assert_eq!(
            h266_compute_picture_order_count(&sps, &trail_200, &mut ctx),
            -56
        );
        assert_eq!(h266_get_slice_type(&trail_200), H266SliceType::Unknown);

        // Jump from 200 -> 10: orderDiff = -190 <= -128 -> positive MSB wrap (-256 + 256 + 10 = 10).
        let trail_10 = H266PictureHeader {
            nal_type: H266NalUnitType::Trail,
            nuh_temporal_id_plus1: 1,
            ph_pic_order_cnt_lsb: 10,
            ..H266PictureHeader::default()
        };
        assert_eq!(
            h266_compute_picture_order_count(&sps, &trail_10, &mut ctx),
            10
        );
    }

    #[test]
    fn test_dcr_roundtrip_and_annexb() {
        let sps_nal = build_minimal_sps_nal();
        // Minimal PPS (id=3, sps=0, w=1920, h=1088, conf_win=0)
        let mut pps_bw = BitWriter::with_capacity(16);
        pps_bw.write_bits(8, 0);
        pps_bw.write_bits(5, H266NalUnitType::Pps as u8 as u32);
        pps_bw.write_bits(3, 1);
        pps_bw.write_bits(6, 3);
        pps_bw.write_bits(4, 0);
        pps_bw.write_bits(1, 0);
        write_ue(&mut pps_bw, 1920);
        write_ue(&mut pps_bw, 1088);
        pps_bw.write_bits(1, 0);
        let pps_nal = pps_bw.into_bytes();

        let mut params = H266DcrParams::default();
        h266_add_nal_to_params(&sps_nal, &mut params);
        h266_add_nal_to_params(&pps_nal, &mut params);
        assert_eq!(params.sps.len(), 1);
        assert_eq!(params.pps.len(), 1);

        let dcr = h266_create_decoder_configuration_record(&params, true)
            .expect("DCR creation must succeed");
        assert!(h266_is_vvcc(&dcr));

        let mut parsed = H266DcrParams {
            values: Some(H266DcrValues::default()),
            ..H266DcrParams::default()
        };
        assert!(h266_parse_decoder_configuration_record(&dcr, &mut parsed));
        let v = parsed.values.unwrap();
        assert_eq!(v.nal_length_size, 4);
        assert_eq!(v.ptl_present_flag, 1);
        assert_eq!(v.max_picture_width, 1920);
        assert_eq!(v.max_picture_height, 1080);
        assert_eq!(v.ptl.general_profile_idc, H266_PROFILE_IDC_MAIN_10);
        assert_eq!(v.ptl.general_level_idc, 51);
        assert_eq!(parsed.sps.len(), 1);
        assert_eq!(parsed.pps.len(), 1);
        assert_eq!(parsed.sps[0].as_ref(), sps_nal.as_slice());
        assert_eq!(parsed.pps[0].as_ref(), pps_nal.as_slice());

        let annexb = h266_create_annexb_extradata_from_params(&parsed);
        assert_eq!(
            annexb.len(),
            4 + sps_nal.len() + 4 + pps_nal.len()
        );
        assert_eq!(&annexb[..4], &[0, 0, 0, 1]);
    }

    #[test]
    fn test_dci_pps_and_picture_slice_header_decode() {
        let sps = h266_decode_sps(&build_minimal_sps_nal(), false).unwrap();

        // Build minimal DCI
        let mut dci_bw = BitWriter::with_capacity(16);
        dci_bw.write_bits(8, 0);
        dci_bw.write_bits(5, H266NalUnitType::Dci as u8 as u32);
        dci_bw.write_bits(3, 1);
        dci_bw.write_bits(4, 0); // dci_reserved_zero_4bits
        dci_bw.write_bits(4, 0); // dci_num_ptls_minus1 = 0
        dci_bw.write_bits(7, u32::from(H266_PROFILE_IDC_MAIN_10_444));
        dci_bw.write_bits(1, 0);
        dci_bw.write_bits(8, 63);
        dci_bw.write_bits(1, 0);
        dci_bw.write_bits(1, 0);
        dci_bw.write_bits(1, 0); // gci_present = 0
        while !dci_bw.is_aligned() {
            dci_bw.write_bits(1, 0);
        }
        dci_bw.write_bits(8, 0); // ptl_num_sub_profiles
        let dci = h266_decode_dci(&dci_bw.into_bytes(), false).expect("valid DCI");
        assert_eq!(
            h266_get_profile_tier_level(Some(&dci), Some(&sps)),
            Some((H266_PROFILE_IDC_MAIN_10_444, 63))
        );

        // Build minimal Picture Header (pps_id=2, poc_lsb=42)
        let mut ph_bw = BitWriter::with_capacity(16);
        ph_bw.write_bits(8, 0);
        ph_bw.write_bits(5, H266NalUnitType::Ph as u8 as u32);
        ph_bw.write_bits(3, 1);
        ph_bw.write_bits(1, 0); // gdr_or_irap = 0
        ph_bw.write_bits(1, 0); // non_ref = 0
        ph_bw.write_bits(1, 0); // inter_slice_allowed = 0
        write_ue(&mut ph_bw, 2); // pps_id = 2
        ph_bw.write_bits(8, 42); // poc_lsb (log2_max_poc_lsb = 8)
        let ph_nal = ph_bw.into_bytes();

        let ph = h266_decode_picture_header(&ph_nal, false, |pps_id| {
            assert_eq!(pps_id, 2);
            H266MatchedXps {
                pps: None,
                sps: Some(&sps),
                vps: None,
            }
        })
        .expect("valid PH");
        assert_eq!(h266_get_picture_header_pps_id(&ph), 2);
        assert_eq!(h266_get_picture_header_poc_lsb(&ph), 42);
        assert_eq!(h266_get_slice_type(&ph), H266SliceType::I);

        // Verify PPS decoding & slice header with inline PH
        let mut pps_bw = BitWriter::with_capacity(16);
        pps_bw.write_bits(8, 0);
        pps_bw.write_bits(5, H266NalUnitType::Pps as u8 as u32);
        pps_bw.write_bits(3, 1);
        pps_bw.write_bits(6, 2); // pps_id = 2
        pps_bw.write_bits(4, 1); // sps_id = 1
        pps_bw.write_bits(1, 0);
        write_ue(&mut pps_bw, 1920);
        write_ue(&mut pps_bw, 1088);
        pps_bw.write_bits(1, 0);
        let pps = h266_decode_pps(&pps_bw.into_bytes(), false).expect("valid PPS");
        assert_eq!(h266_get_pps_sps_id(&pps), 1);

        let mut sh_bw = BitWriter::with_capacity(16);
        sh_bw.write_bits(8, 0);
        sh_bw.write_bits(5, H266NalUnitType::Trail as u8 as u32);
        sh_bw.write_bits(3, 1);
        sh_bw.write_bits(1, 1); // sh_picture_header_in_slice_header_flag = 1
        sh_bw.write_bits(1, 0); // gdr_or_irap = 0
        sh_bw.write_bits(1, 0); // non_ref = 0
        sh_bw.write_bits(1, 1); // inter_slice_allowed = 1
        sh_bw.write_bits(1, 1); // intra_slice_allowed = 1
        write_ue(&mut sh_bw, 2); // pps_id = 2
        sh_bw.write_bits(8, 77); // poc_lsb
        let sh = h266_decode_slice_header(&sh_bw.into_bytes(), false, |_| H266MatchedXps {
            pps: Some(&pps),
            sps: Some(&sps),
            vps: None,
        })
        .expect("valid slice header");
        assert_eq!(h266_get_picture_header_poc_lsb(&sh), 77);
        assert_eq!(h266_get_slice_type(&sh), H266SliceType::Unknown);
    }
}
