//! Pure-Rust port of `videolan/vlc` `modules/packetizer/h264_slice.c`
//! (and matching declarations from `modules/packetizer/h264_slice.h`,
//! `modules/packetizer/h264_nal.h`, and `modules/packetizer/hxxx_ep3b.h`).
//!
//! Copyright (C) 2001-17 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (`LGPL-2.1-or-later`).

#[allow(unused_imports)]
use crate::prelude::*;

/// H.264 CAVLC 4:4:4 Intra profile (`PROFILE_H264_CAVLC_INTRA`).
pub const PROFILE_H264_CAVLC_INTRA: u8 = 44;

/// Maximum valid Picture Parameter Set ID (`H264_PPS_ID_MAX`).
pub const H264_PPS_ID_MAX: u32 = 255;

/// H.264 NAL unit type constants (`enum h264_nal_unit_type_e`).
pub const H264_NAL_UNKNOWN: i32 = 0;
pub const H264_NAL_SLICE: i32 = 1;
pub const H264_NAL_SLICE_DPA: i32 = 2;
pub const H264_NAL_SLICE_DPB: i32 = 3;
pub const H264_NAL_SLICE_DPC: i32 = 4;
pub const H264_NAL_SLICE_IDR: i32 = 5;
pub const H264_NAL_SLICE_EXT: i32 = 20;
pub const H264_NAL_SLICE_3D_EXT: i32 = 21;

/// H.264 slice coding type (`enum h264_slice_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum H264SliceType {
    P = 0,
    B = 1,
    I = 2,
    Sp = 3,
    Si = 4,
    #[default]
    Unknown = 5,
}

impl H264SliceType {
    /// Converts a raw `slice_type % 5` value into `H264SliceType`.
    pub const fn from_mod5(val: u32) -> Self {
        match val {
            0 => Self::P,
            1 => Self::B,
            2 => Self::I,
            3 => Self::Sp,
            4 => Self::Si,
            _ => Self::Unknown,
        }
    }
}

/// H.264 slice picture structure (`enum h264_slice_struct_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum H264SliceStruct {
    #[default]
    Frame,
    Field,
    Mbaff,
}

/// VUI fields of `h264_sequence_parameter_set_t` required by slice/POC/timing helpers.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct H264SpsVui {
    pub b_pic_struct_present_flag: bool,
    pub i_max_num_reorder_frames: u8,
}

/// Minimal self-contained H.264 Sequence Parameter Set (`h264_sequence_parameter_set_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct H264SequenceParameterSet {
    pub i_id: u8,
    pub i_profile: u8,
    pub b_separate_colour_planes_flag: u8,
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
    pub vui: H264SpsVui,
}

impl Default for H264SequenceParameterSet {
    fn default() -> Self {
        Self {
            i_id: 0,
            i_profile: 0,
            b_separate_colour_planes_flag: 0,
            frame_mbs_only_flag: 1,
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
            vui: H264SpsVui::default(),
        }
    }
}

/// Minimal self-contained H.264 Picture Parameter Set (`h264_picture_parameter_set_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct H264PictureParameterSet {
    pub i_id: u8,
    pub i_sps_id: u8,
    pub i_pic_order_present_flag: u8,
    pub i_redundant_pic_present_flag: u8,
    pub weighted_pred_flag: u8,
    pub weighted_bipred_idc: u8,
    pub num_ref_idx_l01_default_active_minus1: [u32; 2],
}

/// Parsed H.264 slice header (`struct h264_slice_s` / `h264_slice_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct H264Slice {
    pub i_nal_type: i32,
    pub i_nal_ref_idc: i32,

    pub slice_type: H264SliceType,
    pub i_pic_parameter_set_id: u32,
    pub i_frame_num: u32,

    pub i_field_pic_flag: i32,
    pub i_bottom_field_flag: i32,

    pub i_idr_pic_id: u32,

    pub i_pic_order_cnt_type: u32,
    pub i_pic_order_cnt_lsb: i32,
    pub i_delta_pic_order_cnt_bottom: i32,

    pub i_delta_pic_order_cnt0: i32,
    pub i_delta_pic_order_cnt1: i32,

    pub no_output_of_prior_pics_flag: bool,
    pub has_mmco5: bool,
}

/// Previous POC state for `H264PocContext`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264PrevPicOrderCnt {
    pub lsb: i32,
    pub msb: i32,
}

/// Persistent POC calculation context (`h264_poc_context_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264PocContext {
    pub prev_pic_order_cnt: H264PrevPicOrderCnt,
    pub prev_frame_num: u32,
    pub prev_frame_num_offset: u32,
    pub prev_ref_picture_tfoc: i32,
    pub prev_ref_picture_is_bottom_field: bool,
    pub prev_ref_picture_has_mmco5: bool,
}

impl H264PocContext {
    /// Creates a zero-initialized POC context (`h264_poc_context_init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the POC context to its initial state (`h264_poc_context_init`).
    pub fn init(&mut self) {
        self.prev_pic_order_cnt.lsb = 0;
        self.prev_pic_order_cnt.msb = 0;
        self.prev_frame_num = 0;
        self.prev_frame_num_offset = 0;
        self.prev_ref_picture_is_bottom_field = false;
        self.prev_ref_picture_has_mmco5 = false;
    }
}

/// Initializes a `H264PocContext` (`h264_poc_context_init`).
pub fn h264_poc_context_init(ctx: &mut H264PocContext) {
    ctx.init();
}

/// Safe RBSP bitstream reader with inline H.26x emulation-prevention-three-byte
/// (`0x00 0x00 0x03`) stripping, matching `vlc_bits.h` + `hxxx_ep3b.h`.
struct Ep3bBitReader<'a> {
    data: &'a [u8],
    /// `None` before the first byte is loaded; `Some(i)` for current byte index (`data.len()` at EOF).
    pos: Option<usize>,
    left: u8,
    error: bool,
    prev_zeros: u32,
    bytepos: usize,
}

impl<'a> Ep3bBitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: None,
            left: 0,
            error: false,
            prev_zeros: 0,
            bytepos: 0,
        }
    }

    fn ep3b_advance(&mut self, count: usize) -> usize {
        let Some(mut idx) = self.pos else {
            self.pos = Some(0);
            self.bytepos = 1;
            return 1;
        };

        let len = self.data.len();
        if idx >= len {
            return 0;
        }

        for _ in 0..count {
            idx += 1;
            if idx >= len {
                self.pos = Some(len);
                return count;
            }

            let cur = self.data[idx];
            self.prev_zeros = (self.prev_zeros << 1) | u32::from(cur == 0);

            if cur == 0x03 && (idx + 1) != len && (self.prev_zeros & 0x06) == 0x06 {
                idx += 1;
                self.prev_zeros = u32::from(self.data[idx] == 0);
            }
        }

        self.pos = Some(idx);
        self.bytepos += count;
        count
    }

    /// Returns `0` when bits are available, `1` at EOF, `-1` on forward error.
    fn refill(&mut self) -> i32 {
        if self.left == 0 {
            if self.ep3b_advance(1) != 1 {
                return -1;
            }
            if self.pos.is_some_and(|idx| idx < self.data.len()) {
                self.left = 8;
            }
        }
        if self.left > 0 { 0 } else { 1 }
    }

    fn is_error(&self) -> bool {
        self.error
    }

    fn is_eof(&mut self) -> bool {
        self.refill() != 0
    }

    fn is_past_end(&self) -> bool {
        match self.pos {
            Some(idx) => idx >= self.data.len(),
            None => false,
        }
    }

    fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        if self.refill() != 0 {
            self.error = true;
            return;
        }
        if count > usize::from(self.left) {
            count -= usize::from(self.left);
            self.left = 0;
            let bytes = count / 8;
            if bytes != 0 && self.ep3b_advance(bytes) != bytes {
                self.error = true;
                return;
            }
            count %= 8;
            if count > 0 {
                if self.refill() == 0 {
                    self.left = 8 - (count as u8);
                } else {
                    self.error = true;
                }
            }
        } else {
            self.left -= count as u8;
        }
    }

    fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits: u8 = 0;
        let mut result: u32 = 0;

        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }

        while count > 0 {
            if self.refill() != 0 {
                self.error = true;
                break;
            }
            let cur_byte = self.data[self.pos.unwrap_or(0)];
            if self.left > count {
                let mask = ((1u64 << count) - 1) as u32;
                let shr = self.left - count;
                result |= (u32::from(cur_byte) >> shr) & mask;
                self.left -= count;
                break;
            } else {
                let mask = ((1u64 << self.left) - 1) as u32;
                let shl = count - self.left;
                if shl >= 32 {
                    result = 0;
                } else {
                    result |= (u32::from(cur_byte) & mask) << shl;
                }
                count -= self.left;
                self.left = 0;
            }
        }

        if drop_bits != 0 {
            self.skip(usize::from(drop_bits));
        }
        result
    }

    fn read1(&mut self) -> u32 {
        if self.refill() != 0 {
            self.error = true;
            return 0;
        }
        self.left -= 1;
        let cur_byte = self.data[self.pos.unwrap_or(0)];
        (u32::from(cur_byte) >> self.left) & 0x01
    }

    fn read_ue(&mut self) -> u32 {
        let mut i: u8 = 0;
        while !self.error && self.read1() == 0 && !self.is_past_end() && i < 31 {
            i += 1;
        }
        let prefix = (1u32 << i) - 1;
        prefix.wrapping_add(self.read(i))
    }

    fn read_se(&mut self) -> i32 {
        let val = self.read_ue();
        if (val & 0x01) != 0 {
            ((u64::from(val) + 1) / 2) as i32
        } else {
            -((u64::from(val) / 2) as i64) as i32
        }
    }
}

/// Returns the slice coding type (`h264_get_slice_type`).
pub fn h264_get_slice_type(slice: &H264Slice) -> H264SliceType {
    slice.slice_type
}

/// Returns `true` if the slice contains MMCO type 5 (`h264_has_mmco5`).
pub fn h264_has_mmco5(slice: &H264Slice) -> bool {
    slice.has_mmco5
}

/// Returns `true` if this is a field-coded slice (`h264_is_field_pic`).
pub fn h264_is_field_pic(slice: &H264Slice) -> bool {
    slice.i_field_pic_flag != 0
}

/// Returns the slice's referenced PPS ID (`h264_get_slice_pps_id`).
pub fn h264_get_slice_pps_id(slice: &H264Slice) -> u32 {
    slice.i_pic_parameter_set_id
}

/// Returns the slice's `frame_num` (`h264_get_frame_num`).
pub fn h264_get_frame_num(slice: &H264Slice) -> u32 {
    slice.i_frame_num
}

/// Returns the slice's `nal_ref_idc` (`h264_get_nal_ref_idc`).
pub fn h264_get_nal_ref_idc(slice: &H264Slice) -> u32 {
    slice.i_nal_ref_idc as u32
}

/// Releases an `H264Slice` (`h264_slice_release`).
pub fn h264_slice_release(slice: H264Slice) {
    drop(slice);
}

/// Copies `i_idr_pic_id` from `src` to `dst` when `src` is an IDR slice (`h264_slice_copy_idr_id`).
pub fn h264_slice_copy_idr_id(src: Option<&H264Slice>, dst: &mut H264Slice) {
    let Some(src) = src else {
        return;
    };
    if src.i_nal_type != H264_NAL_SLICE_IDR {
        return;
    }
    dst.i_idr_pic_id = src.i_idr_pic_id;
}

/// Parses an H.264 slice header from a raw NAL unit buffer (`h264_decode_slice`).
///
/// The caller supplies `get_sps_pps(pps_id)` which returns the referenced
/// `(SPS, PPS)` pair for `pps_id`, or `None` if unavailable.
pub fn h264_decode_slice<'a, F>(buffer: &[u8], mut get_sps_pps: F) -> Option<H264Slice>
where
    F: FnMut(u8) -> Option<(&'a H264SequenceParameterSet, &'a H264PictureParameterSet)>,
{
    let mut slice = H264Slice::default();
    let mut s = Ep3bBitReader::new(buffer);

    /* nal unit header */
    s.skip(1);
    let i_nal_ref_idc = s.read(2) as i32;
    let i_nal_type = s.read(5) as i32;

    /* first_mb_in_slice */
    let _first_mb = s.read_ue();

    /* slice_type */
    let i_slice_type = s.read_ue();
    if i_slice_type > 9 {
        return None;
    }
    slice.slice_type = H264SliceType::from_mod5(i_slice_type % 5);

    slice.i_nal_type = i_nal_type;
    slice.i_nal_ref_idc = i_nal_ref_idc;

    slice.i_pic_parameter_set_id = s.read_ue();
    if slice.i_pic_parameter_set_id > H264_PPS_ID_MAX {
        return None;
    }

    /* Bind matched/referred PPS and SPS */
    let (sps, pps) = get_sps_pps(slice.i_pic_parameter_set_id as u8)?;

    slice.i_frame_num = s.read(sps.i_log2_max_frame_num.saturating_add(4) as u8);

    if sps.frame_mbs_only_flag == 0 {
        /* field_pic_flag */
        slice.i_field_pic_flag = s.read(1) as i32;
        if slice.i_field_pic_flag != 0 {
            slice.i_bottom_field_flag = s.read(1) as i32;
        }
    }

    if slice.i_nal_type == H264_NAL_SLICE_IDR {
        slice.i_idr_pic_id = s.read_ue();
        if slice.i_idr_pic_id > 65535 {
            return None;
        }
    }

    slice.i_pic_order_cnt_type = sps.i_pic_order_cnt_type;
    if sps.i_pic_order_cnt_type == 0 {
        slice.i_pic_order_cnt_lsb =
            s.read(sps.i_log2_max_pic_order_cnt_lsb.saturating_add(4) as u8) as i32;
        if pps.i_pic_order_present_flag != 0 && slice.i_field_pic_flag == 0 {
            slice.i_delta_pic_order_cnt_bottom = s.read_se();
        }
    } else if sps.i_pic_order_cnt_type == 1 && sps.i_delta_pic_order_always_zero_flag == 0 {
        slice.i_delta_pic_order_cnt0 = s.read_se();
        if pps.i_pic_order_present_flag != 0 && slice.i_field_pic_flag == 0 {
            slice.i_delta_pic_order_cnt1 = s.read_se();
        }
    }

    if pps.i_redundant_pic_present_flag != 0 {
        let _redundant_pic_count = s.read_ue();
    }

    let mut num_ref_idx_l01_active_minus1 = pps.num_ref_idx_l01_default_active_minus1;

    if i_slice_type == 1 || i_slice_type == 6 {
        /* B slices: direct_spatial_mv_pred_flag */
        s.skip(1);
    }
    if matches!(i_slice_type, 0 | 5 | 3 | 8 | 1 | 6) {
        /* P SP B slices: num_ref_idx_active_override_flag */
        if s.read1() != 0 {
            num_ref_idx_l01_active_minus1[0] = s.read_ue();
            if num_ref_idx_l01_active_minus1[0] > 31 {
                num_ref_idx_l01_active_minus1[0] = pps.num_ref_idx_l01_default_active_minus1[0];
            }
            if i_slice_type == 1 || i_slice_type == 6 {
                num_ref_idx_l01_active_minus1[1] = s.read_ue();
                if num_ref_idx_l01_active_minus1[1] > 31 {
                    num_ref_idx_l01_active_minus1[1] =
                        pps.num_ref_idx_l01_default_active_minus1[1];
                }
            }
        }
    }

    /* BELOW, Further processing up to assert MMCO 5 presence for POC */
    if slice.i_nal_type == H264_NAL_SLICE_IDR || slice.i_nal_ref_idc == 0 {
        /* Early END, don't waste parsing below */
        slice.has_mmco5 = false;
        return Some(slice);
    }

    /* ref_pic_list_[mvc_]modification() */
    let b_mvc = slice.i_nal_type == H264_NAL_SLICE_EXT || slice.i_nal_type == H264_NAL_SLICE_3D_EXT;
    let mut num_lists: usize = 0;
    if i_slice_type % 5 != 2 && i_slice_type % 5 != 4 {
        num_lists += 1;
    }
    if i_slice_type % 5 == 1 {
        num_lists += 1;
    }

    for _ in 0..num_lists {
        if s.read1() != 0 {
            /* ref_pic_list_modification_flag_l{0,1} */
            loop {
                let mod_op = s.read_ue();
                if mod_op < 3 || (b_mvc && (mod_op == 4 || mod_op == 5)) {
                    let _ = s.read_ue();
                }
                if mod_op == 3 || s.is_eof() {
                    break;
                }
            }
        }
    }

    if s.is_error() {
        return None;
    }

    /* pred_weight_table() */
    if (pps.weighted_pred_flag != 0 && matches!(i_slice_type, 0 | 5 | 3 | 8))
        || (pps.weighted_bipred_idc == 1 && matches!(i_slice_type, 1 | 6))
    {
        let _luma_log2_weight_denom = s.read_ue();
        if sps.b_separate_colour_planes_flag == 0 {
            let _chroma_log2_weight_denom = s.read_ue();
        }

        let num_layers = if i_slice_type % 5 == 1 { 2 } else { 1 };
        for j in 0..num_layers {
            for _ in 0..=num_ref_idx_l01_active_minus1[j] {
                if s.read1() != 0 {
                    let _luma_weight = s.read_se();
                    let _luma_offset = s.read_se();
                }
                if sps.b_separate_colour_planes_flag == 0 && s.read1() != 0 {
                    let _ = s.read_se();
                    let _ = s.read_se();
                    let _ = s.read_se();
                    let _ = s.read_se();
                }
            }
        }
    }

    /* dec_ref_pic_marking() */
    if slice.i_nal_type == H264_NAL_SLICE_IDR {
        slice.no_output_of_prior_pics_flag = s.read1() != 0;
        s.skip(1); /* long_term_reference_flag */
    } else if s.read1() != 0 {
        /* adaptive_ref_pic_marking_mode_flag */
        loop {
            let mmco = s.read_ue();
            if mmco > 6 {
                return None;
            }
            if mmco == 1 || mmco == 3 {
                let _ = s.read_ue(); /* diff_pics_minus1 */
            }
            if mmco == 2 {
                let _ = s.read_ue(); /* long_term_pic_num */
            }
            if mmco == 3 || mmco == 6 {
                let _ = s.read_ue(); /* long_term_frame_idx */
            }
            if mmco == 4 {
                let _ = s.read_ue(); /* max_long_term_frame_idx_plus1 */
            }
            if mmco == 5 {
                slice.has_mmco5 = true;
                break; /* Early END */
            }
            if mmco == 0 {
                break;
            }
        }
    }

    if s.is_error() {
        return None;
    }

    Some(slice)
}

/// Computes `(picture_order_count, top_field_order_cnt, bottom_field_order_cnt)`
/// per ITU-T H.264 Section 8.2.1 (`h264_compute_poc`).
pub fn h264_compute_poc(
    sps: &H264SequenceParameterSet,
    slice: &H264Slice,
    ctx: &mut H264PocContext,
) -> (i32, i32, i32) {
    let mut t_foc: i32 = 0;
    let mut b_foc: i32 = 0;

    if sps.i_pic_order_cnt_type == 0 {
        let max_poc_lsb: u32 = 1u32.wrapping_shl(sps.i_log2_max_pic_order_cnt_lsb.wrapping_add(4));

        /* POC reference */
        if slice.i_nal_type == H264_NAL_SLICE_IDR {
            ctx.prev_pic_order_cnt.lsb = 0;
            ctx.prev_pic_order_cnt.msb = 0;
        } else if ctx.prev_ref_picture_has_mmco5 {
            ctx.prev_pic_order_cnt.msb = 0;
            if !ctx.prev_ref_picture_is_bottom_field {
                ctx.prev_pic_order_cnt.lsb = ctx.prev_ref_picture_tfoc;
            } else {
                ctx.prev_pic_order_cnt.lsb = 0;
            }
        }

        /* 8.2.1.1 */
        let mut poc_msb = ctx.prev_pic_order_cnt.msb;
        let order_diff =
            i64::from(slice.i_pic_order_cnt_lsb.wrapping_sub(ctx.prev_pic_order_cnt.lsb));
        let half_max = i64::from(max_poc_lsb / 2);
        if order_diff < 0 && -order_diff >= half_max {
            poc_msb = poc_msb.wrapping_add(max_poc_lsb as i32);
        } else if order_diff > half_max {
            poc_msb = poc_msb.wrapping_sub(max_poc_lsb as i32);
        }

        t_foc = poc_msb.wrapping_add(slice.i_pic_order_cnt_lsb);
        b_foc = t_foc;
        if slice.i_field_pic_flag != 0 {
            b_foc = b_foc.wrapping_add(slice.i_delta_pic_order_cnt_bottom);
        }

        /* Save from ref picture */
        if slice.i_nal_ref_idc != 0 {
            ctx.prev_ref_picture_is_bottom_field =
                slice.i_field_pic_flag != 0 && slice.i_bottom_field_flag != 0;
            ctx.prev_ref_picture_has_mmco5 = slice.has_mmco5;
            ctx.prev_ref_picture_tfoc = t_foc;
            ctx.prev_pic_order_cnt.lsb = slice.i_pic_order_cnt_lsb;
            ctx.prev_pic_order_cnt.msb = poc_msb;
        }
    } else {
        let max_frame_num: u32 = 1u32.wrapping_shl(sps.i_log2_max_frame_num.wrapping_add(4));
        let frame_num_offset: u32 = if slice.i_nal_type == H264_NAL_SLICE_IDR {
            0
        } else if ctx.prev_frame_num > slice.i_frame_num {
            ctx.prev_frame_num_offset.wrapping_add(max_frame_num)
        } else {
            ctx.prev_frame_num_offset
        };

        if sps.i_pic_order_cnt_type == 1 {
            let cycle_len = sps.i_num_ref_frames_in_pic_order_cnt_cycle.min(255);
            let mut abs_frame_num: u32 = if cycle_len != 0 {
                frame_num_offset.wrapping_add(slice.i_frame_num)
            } else {
                0
            };

            if slice.i_nal_ref_idc == 0 && abs_frame_num > 0 {
                abs_frame_num -= 1;
            }

            let mut expected_pic_order_cnt: u32 = 0;
            if abs_frame_num > 0 && cycle_len != 0 {
                let mut expected_delta_per_cycle: i32 = 0;
                for i in 0..cycle_len as usize {
                    expected_delta_per_cycle =
                        expected_delta_per_cycle.wrapping_add(sps.offset_for_ref_frame[i]);
                }

                let pic_order_cnt_cycle_cnt = (abs_frame_num - 1) / cycle_len;
                let frame_num_in_cycle = (abs_frame_num - 1) % cycle_len;

                expected_pic_order_cnt =
                    pic_order_cnt_cycle_cnt.wrapping_mul(expected_delta_per_cycle as u32);
                for i in 0..=frame_num_in_cycle as usize {
                    expected_pic_order_cnt =
                        expected_pic_order_cnt.wrapping_add(sps.offset_for_ref_frame[i] as u32);
                }
            }

            if slice.i_nal_ref_idc == 0 {
                expected_pic_order_cnt =
                    expected_pic_order_cnt.wrapping_add(sps.offset_for_non_ref_pic as u32);
            }

            t_foc = (expected_pic_order_cnt as i32).wrapping_add(slice.i_delta_pic_order_cnt0);
            if slice.i_field_pic_flag == 0 {
                b_foc = t_foc
                    .wrapping_add(sps.offset_for_top_to_bottom_field)
                    .wrapping_add(slice.i_delta_pic_order_cnt1);
            } else if slice.i_bottom_field_flag != 0 {
                b_foc = (expected_pic_order_cnt as i32)
                    .wrapping_add(sps.offset_for_top_to_bottom_field)
                    .wrapping_add(slice.i_delta_pic_order_cnt0);
            }
        } else if sps.i_pic_order_cnt_type == 2 {
            let temp_pic_order_cnt: u32 = if slice.i_nal_type == H264_NAL_SLICE_IDR {
                0
            } else if slice.i_nal_ref_idc == 0 {
                2u32.wrapping_mul(frame_num_offset.wrapping_add(slice.i_frame_num))
                    .wrapping_sub(1)
            } else {
                2u32.wrapping_mul(frame_num_offset.wrapping_add(slice.i_frame_num))
            };
            t_foc = temp_pic_order_cnt as i32;
            b_foc = t_foc;
        }

        ctx.prev_frame_num = slice.i_frame_num;
        if slice.has_mmco5 {
            ctx.prev_frame_num_offset = 0;
        } else {
            ctx.prev_frame_num_offset = frame_num_offset;
        }
    }

    /* 8.2.1 (8-1) */
    let picture_order_count = if slice.i_field_pic_flag == 0 {
        b_foc.min(t_foc)
    } else if slice.i_bottom_field_flag != 0 {
        b_foc
    } else {
        t_foc
    };

    (picture_order_count, t_foc, b_foc)
}

fn h264_infer_pic_struct(
    sps: &H264SequenceParameterSet,
    slice: &H264Slice,
    mut pic_struct: u8,
    t_foc: i32,
    b_foc: i32,
) -> u8 {
    /* See D-1 and note 6 */
    if !sps.vui.b_pic_struct_present_flag || pic_struct >= 9 {
        if slice.i_field_pic_flag != 0 {
            pic_struct = 1 + (slice.i_bottom_field_flag != 0) as u8;
        } else if t_foc == b_foc {
            pic_struct = 0;
        } else if t_foc < b_foc {
            pic_struct = 3;
        } else {
            pic_struct = 4;
        }
    }
    pic_struct
}

/// Returns the number of clock timestamps (`NumClockTS`) for the picture (`h264_get_num_ts`).
pub fn h264_get_num_ts(
    sps: &H264SequenceParameterSet,
    slice: &H264Slice,
    pic_struct: u8,
    t_foc: i32,
    b_foc: i32,
) -> u8 {
    let idx = h264_infer_pic_struct(sps, slice, pic_struct, t_foc, b_foc);
    /* !WARN modified with nuit field based multiplier for values 0, 7 and 8 */
    const RGI_NUMCLOCK: [u8; 9] = [2, 1, 1, 2, 2, 3, 3, 4, 6];
    RGI_NUMCLOCK[usize::from(idx)]
}

/// Returns `true` if the slice is a top field (or frame) (`h264_slice_top_field`).
pub fn h264_slice_top_field(slice: &H264Slice) -> bool {
    slice.i_bottom_field_flag == 0
}

/// Detects whether `cur` is the first VCL NAL unit of a primary coded picture
/// per ITU-T H.264 Section 7.4.1.2.4 (`h264_IsFirstVCLNALUnit`).
pub fn h264_is_first_vcl_nal_unit(prev: Option<&H264Slice>, cur: &H264Slice) -> bool {
    let Some(prev) = prev else {
        return true;
    };
    if cur.i_frame_num != prev.i_frame_num
        || cur.i_pic_parameter_set_id != prev.i_pic_parameter_set_id
        || cur.i_field_pic_flag != prev.i_field_pic_flag
        || (cur.i_nal_ref_idc == 0) != (prev.i_nal_ref_idc == 0)
    {
        return true;
    }
    if cur.i_field_pic_flag != 0 && cur.i_bottom_field_flag != prev.i_bottom_field_flag {
        return true;
    }
    if cur.i_pic_order_cnt_type == prev.i_pic_order_cnt_type {
        if cur.i_pic_order_cnt_type == 0
            && (cur.i_pic_order_cnt_lsb != prev.i_pic_order_cnt_lsb
                || cur.i_delta_pic_order_cnt_bottom != prev.i_delta_pic_order_cnt_bottom)
        {
            return true;
        } else if cur.i_pic_order_cnt_type == 1
            && (cur.i_delta_pic_order_cnt0 != prev.i_delta_pic_order_cnt0
                || cur.i_delta_pic_order_cnt1 != prev.i_delta_pic_order_cnt1)
        {
            return true;
        }
    }
    if (cur.i_nal_type == H264_NAL_SLICE_IDR || prev.i_nal_type == H264_NAL_SLICE_IDR)
        && (cur.i_nal_type != prev.i_nal_type || cur.i_idr_pic_id != prev.i_idr_pic_id)
    {
        return true;
    }
    false
}

/// Returns `true` when PTS and DTS can be swapped for the slice (`h264_CanSwapPTSWithDTS`).
pub fn h264_can_swap_pts_with_dts(slice: &H264Slice, sps: &H264SequenceParameterSet) -> bool {
    if slice.i_nal_ref_idc == 0 && slice.slice_type == H264SliceType::B {
        true
    } else if sps.vui_parameters_present_flag {
        sps.vui.i_max_num_reorder_frames == 0
    } else {
        sps.i_profile == PROFILE_H264_CAVLC_INTRA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simple MSB-first bit writer for building deterministic H.264 slice NAL test payloads.
    struct BitWriter {
        buf: Vec<u8>,
        cur: u8,
        used: u8,
    }

    impl BitWriter {
        fn new() -> Self {
            Self {
                buf: Vec::new(),
                cur: 0,
                used: 0,
            }
        }

        fn write_bits(&mut self, val: u32, bits: u8) {
            for shift in (0..bits).rev() {
                let bit = ((val >> shift) & 1) as u8;
                self.cur = (self.cur << 1) | bit;
                self.used += 1;
                if self.used == 8 {
                    self.buf.push(self.cur);
                    self.cur = 0;
                    self.used = 0;
                }
            }
        }

        fn write_ue(&mut self, val: u32) {
            let code = val + 1;
            let len = 32 - code.leading_zeros() as u8;
            self.write_bits(0, len - 1);
            self.write_bits(code, len);
        }

        fn finish(mut self) -> Vec<u8> {
            if self.used > 0 {
                self.cur <<= 8 - self.used;
                self.buf.push(self.cur);
            }
            self.buf
        }
    }

    #[test]
    fn decode_idr_slice_and_ep3b_stripping() {
        let sps = H264SequenceParameterSet {
            i_log2_max_frame_num: 0, // 4 bits
            frame_mbs_only_flag: 1,
            i_pic_order_cnt_type: 0,
            i_log2_max_pic_order_cnt_lsb: 2, // 6 bits
            ..Default::default()
        };
        let pps = H264PictureParameterSet::default();

        // Construct IDR slice header: nal_ref_idc=3, nal_type=5 (0x65),
        // first_mb=0, slice_type=7 (I -> mod5=2), pps_id=0, frame_num=0,
        // idr_pic_id=1, poc_lsb=12.
        let mut bw = BitWriter::new();
        bw.write_bits(0, 1); // forbidden_zero_bit
        bw.write_bits(3, 2); // nal_ref_idc
        bw.write_bits(5, 5); // nal_type = IDR
        bw.write_ue(0); // first_mb_in_slice
        bw.write_ue(7); // slice_type = 7 (I)
        bw.write_ue(0); // pps_id
        bw.write_bits(0, 4); // frame_num (4 bits)
        bw.write_ue(1); // idr_pic_id
        bw.write_bits(12, 6); // pic_order_cnt_lsb (6 bits)
        let rbsp = bw.finish();

        // Insert 0x00 0x00 0x03 emulation prevention before a trailing byte after header,
        // plus test direct EP3B stripping inside a non-ref B-slice.
        let slice = h264_decode_slice(&rbsp, |id| if id == 0 { Some((&sps, &pps)) } else { None })
            .expect("valid IDR slice");

        assert_eq!(h264_get_slice_type(&slice), H264SliceType::I);
        assert_eq!(h264_get_nal_ref_idc(&slice), 3);
        assert_eq!(h264_get_slice_pps_id(&slice), 0);
        assert_eq!(h264_get_frame_num(&slice), 0);
        assert_eq!(slice.i_idr_pic_id, 1);
        assert_eq!(slice.i_pic_order_cnt_lsb, 12);
        assert!(!h264_has_mmco5(&slice));

        // Build non-reference B-slice with an embedded 0x00 0x00 0x03 sequence:
        // Byte 0: 0x01 (ref=0, type=1)
        // Byte 1: 0xA8 = 1 (first_mb=0) | 010 (slice_type=1) | 1 (pps_id=0) | 000 (top 3 bits of frame_num)
        // Byte 2: 0x00 (next 8 bits of 16-bit frame_num)
        // Byte 3: 0x00 (bottom 5 bits of frame_num + top 3 bits 000 of 8-bit poc_lsb)
        // Byte 4: 0x03 (EP3B, must be stripped!)
        // Byte 5: 0xA8 (top 5 bits 10101 = bottom 5 bits of poc_lsb -> 21; remaining 3 bits 000)
        let sps16 = H264SequenceParameterSet {
            i_log2_max_frame_num: 12, // 16 bits
            frame_mbs_only_flag: 1,
            i_pic_order_cnt_type: 0,
            i_log2_max_pic_order_cnt_lsb: 4, // 8 bits
            ..Default::default()
        };
        let raw_ep3b = [0x01u8, 0xA8, 0x00, 0x00, 0x03, 0xA8];
        let b_slice =
            h264_decode_slice(&raw_ep3b, |_| Some((&sps16, &pps))).expect("EP3B B-slice");
        assert_eq!(h264_get_slice_type(&b_slice), H264SliceType::B);
        assert_eq!(h264_get_frame_num(&b_slice), 0);
        assert_eq!(b_slice.i_pic_order_cnt_lsb, 21);
        assert!(h264_can_swap_pts_with_dts(&b_slice, &sps16));
    }

    #[test]
    fn decode_reference_slice_with_mmco5() {
        let sps = H264SequenceParameterSet {
            i_log2_max_frame_num: 0,
            frame_mbs_only_flag: 1,
            i_pic_order_cnt_type: 2,
            ..Default::default()
        };
        let pps = H264PictureParameterSet::default();

        let mut bw = BitWriter::new();
        bw.write_bits(0, 1);
        bw.write_bits(2, 2); // nal_ref_idc = 2
        bw.write_bits(1, 5); // nal_type = 1 (non-IDR ref)
        bw.write_ue(0); // first_mb_in_slice
        bw.write_ue(0); // slice_type = 0 (P)
        bw.write_ue(0); // pps_id
        bw.write_bits(3, 4); // frame_num = 3
        bw.write_bits(0, 1); // num_ref_idx_active_override_flag = 0
        bw.write_bits(0, 1); // ref_pic_list_modification_flag_l0 = 0
        bw.write_bits(1, 1); // adaptive_ref_pic_marking_mode_flag = 1
        bw.write_ue(5); // mmco = 5 (early end)
        let bytes = bw.finish();

        let slice = h264_decode_slice(&bytes, |_| Some((&sps, &pps))).expect("P-slice with MMCO5");
        assert_eq!(h264_get_slice_type(&slice), H264SliceType::P);
        assert_eq!(h264_get_frame_num(&slice), 3);
        assert!(h264_has_mmco5(&slice));
    }

    #[test]
    fn poc_computation_type0_wrap_and_type2() {
        // POC type 0 with wrap-around
        let sps0 = H264SequenceParameterSet {
            i_pic_order_cnt_type: 0,
            i_log2_max_pic_order_cnt_lsb: 0, // maxPocLSB = 16
            ..Default::default()
        };
        let mut ctx = H264PocContext::new();

        let idr = H264Slice {
            i_nal_type: H264_NAL_SLICE_IDR,
            i_nal_ref_idc: 3,
            i_pic_order_cnt_lsb: 0,
            ..Default::default()
        };
        assert_eq!(h264_compute_poc(&sps0, &idr, &mut ctx), (0, 0, 0));

        // Step within MaxPicOrderCntLsb/2 (8) so msb does not wrap backwards.
        let ref0 = H264Slice {
            i_nal_type: H264_NAL_SLICE,
            i_nal_ref_idc: 2,
            i_pic_order_cnt_lsb: 6,
            ..Default::default()
        };
        assert_eq!(h264_compute_poc(&sps0, &ref0, &mut ctx), (6, 6, 6));

        let ref1 = H264Slice {
            i_nal_type: H264_NAL_SLICE,
            i_nal_ref_idc: 2,
            i_pic_order_cnt_lsb: 12,
            ..Default::default()
        };
        assert_eq!(h264_compute_poc(&sps0, &ref1, &mut ctx), (12, 12, 12));

        // Wrap around: 2 - 12 = -10 <= -(16/2) => msb += 16 => poc = 18
        let ref2 = H264Slice {
            i_nal_type: H264_NAL_SLICE,
            i_nal_ref_idc: 2,
            i_pic_order_cnt_lsb: 2,
            ..Default::default()
        };
        assert_eq!(h264_compute_poc(&sps0, &ref2, &mut ctx), (18, 18, 18));

        // POC type 2
        let sps2 = H264SequenceParameterSet {
            i_pic_order_cnt_type: 2,
            i_log2_max_frame_num: 0, // maxFrameNum = 16
            ..Default::default()
        };
        let mut ctx2 = H264PocContext::new();
        assert_eq!(h264_compute_poc(&sps2, &idr, &mut ctx2), (0, 0, 0));
        let non_ref = H264Slice {
            i_nal_type: H264_NAL_SLICE,
            i_nal_ref_idc: 0,
            i_frame_num: 1,
            ..Default::default()
        };
        assert_eq!(h264_compute_poc(&sps2, &non_ref, &mut ctx2), (1, 1, 1));
    }

    #[test]
    fn first_vcl_nal_unit_and_idr_copy() {
        let s1 = H264Slice {
            i_nal_type: H264_NAL_SLICE_IDR,
            i_nal_ref_idc: 3,
            i_frame_num: 0,
            i_pic_parameter_set_id: 0,
            i_idr_pic_id: 42,
            ..Default::default()
        };
        let mut s2 = H264Slice {
            i_nal_type: H264_NAL_SLICE_IDR,
            i_nal_ref_idc: 3,
            i_frame_num: 0,
            i_pic_parameter_set_id: 0,
            i_idr_pic_id: 0,
            ..Default::default()
        };

        assert!(h264_is_first_vcl_nal_unit(None, &s1));
        assert!(h264_is_first_vcl_nal_unit(Some(&s1), &s2));

        h264_slice_copy_idr_id(Some(&s1), &mut s2);
        assert_eq!(s2.i_idr_pic_id, 42);
        assert!(!h264_is_first_vcl_nal_unit(Some(&s1), &s2));

        s2.i_frame_num = 1;
        assert!(h264_is_first_vcl_nal_unit(Some(&s1), &s2));
    }

    #[test]
    fn num_ts_and_field_helpers() {
        let sps = H264SequenceParameterSet::default();
        let frame_slice = H264Slice::default();
        assert!(!h264_is_field_pic(&frame_slice));
        assert!(h264_slice_top_field(&frame_slice));
        assert_eq!(h264_get_num_ts(&sps, &frame_slice, 9, 10, 10), 2);
        assert_eq!(h264_get_num_ts(&sps, &frame_slice, 9, 10, 12), 2);

        let bottom_field = H264Slice {
            i_field_pic_flag: 1,
            i_bottom_field_flag: 1,
            ..Default::default()
        };
        assert!(h264_is_field_pic(&bottom_field));
        assert!(!h264_slice_top_field(&bottom_field));
        assert_eq!(h264_get_num_ts(&sps, &bottom_field, 9, 10, 11), 1);
    }
}
