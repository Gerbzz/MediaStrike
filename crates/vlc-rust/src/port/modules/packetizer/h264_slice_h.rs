//! Pure-Rust port of `videolan/vlc` [`modules/packetizer/h264_slice.h`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/packetizer/h264_slice.h)
//! (with slice header parsing and Picture Order Count helpers from `modules/packetizer/h264_slice.c`).
//!
//! Copyright (C) 2001-2017 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::fmt;

use crate::prelude::*;

/// Maximum Picture Parameter Set ID in H.264 (`H264_PPS_ID_MAX`).
pub const H264_PPS_ID_MAX: u32 = 255;

/// CAVLC 4:4:4 Intra profile (`PROFILE_H264_CAVLC_INTRA`).
pub const PROFILE_H264_CAVLC_INTRA: u8 = 44;

/// H.264 NAL unit types referenced by slice parsing and POC computation.
pub const H264_NAL_SLICE: u8 = 1;
pub const H264_NAL_SLICE_IDR: u8 = 5;
pub const H264_NAL_SLICE_EXT: u8 = 20;
pub const H264_NAL_SLICE_3D_EXT: u8 = 21;

/// H.264 slice coding type (`enum h264_slice_type_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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
    /// Converts a raw H.264 `slice_type` (0..=9, reduced modulo 5) into [`H264SliceType`].
    pub const fn from_raw(slice_type: u32) -> Option<Self> {
        if slice_type > 9 {
            return None;
        }
        match slice_type % 5 {
            0 => Some(Self::P),
            1 => Some(Self::B),
            2 => Some(Self::I),
            3 => Some(Self::Sp),
            4 => Some(Self::Si),
            _ => None,
        }
    }
}

/// H.264 picture/macroblock coding structure (`enum h264_slice_struct_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum H264SliceStruct {
    #[default]
    Frame = 0,
    Field = 1,
    Mbaff = 2,
}

/// Video Usability Information subset needed by slice POC, timing, and reordering helpers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct H264VuiParameters {
    pub pic_struct_present_flag: bool,
    pub max_num_reorder_frames: u8,
}

/// Minimal Sequence Parameter Set fields required by `h264_slice` operations
/// (`h264_sequence_parameter_set_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct H264SequenceParameterSet {
    pub id: u8,
    pub profile: u8,
    pub separate_colour_planes_flag: bool,
    pub frame_mbs_only_flag: bool,
    pub mb_adaptive_frame_field_flag: bool,
    pub log2_max_frame_num: u32,
    pub pic_order_cnt_type: u32,
    pub delta_pic_order_always_zero_flag: bool,
    pub offset_for_non_ref_pic: i32,
    pub offset_for_top_to_bottom_field: i32,
    pub num_ref_frames_in_pic_order_cnt_cycle: u32,
    pub offset_for_ref_frame: [i32; 255],
    pub log2_max_pic_order_cnt_lsb: u32,
    pub vui_parameters_present_flag: bool,
    pub vui: H264VuiParameters,
}

impl Default for H264SequenceParameterSet {
    fn default() -> Self {
        Self {
            id: 0,
            profile: 0,
            separate_colour_planes_flag: false,
            frame_mbs_only_flag: true,
            mb_adaptive_frame_field_flag: false,
            log2_max_frame_num: 0,
            pic_order_cnt_type: 0,
            delta_pic_order_always_zero_flag: false,
            offset_for_non_ref_pic: 0,
            offset_for_top_to_bottom_field: 0,
            num_ref_frames_in_pic_order_cnt_cycle: 0,
            offset_for_ref_frame: [0; 255],
            log2_max_pic_order_cnt_lsb: 0,
            vui_parameters_present_flag: false,
            vui: H264VuiParameters::default(),
        }
    }
}

/// Minimal Picture Parameter Set fields required by `h264_slice` operations
/// (`h264_picture_parameter_set_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct H264PictureParameterSet {
    pub id: u8,
    pub sps_id: u8,
    pub pic_order_present_flag: bool,
    pub redundant_pic_present_flag: bool,
    pub weighted_pred_flag: bool,
    pub weighted_bipred_idc: u8,
    pub num_ref_idx_l01_default_active_minus1: [u32; 2],
}

/// Decoded H.264 slice header representation (`struct h264_slice_s` / `h264_slice_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct H264Slice {
    pub nal_type: u8,
    pub nal_ref_idc: u32,
    pub slice_type: H264SliceType,
    pub slice_struct: H264SliceStruct,
    pub pic_parameter_set_id: u32,
    pub frame_num: u32,
    pub field_pic_flag: bool,
    pub bottom_field_flag: bool,
    pub idr_pic_id: u32,
    pub pic_order_cnt_type: u32,
    pub pic_order_cnt_lsb: i32,
    pub delta_pic_order_cnt_bottom: i32,
    pub delta_pic_order_cnt0: i32,
    pub delta_pic_order_cnt1: i32,
    pub no_output_of_prior_pics_flag: bool,
    pub has_mmco5: bool,
}

impl H264Slice {
    /// Returns the slice coding type (`h264_get_slice_type`).
    pub const fn slice_type(&self) -> H264SliceType {
        self.slice_type
    }

    /// Returns the picture/macroblock coding structure (`h264_get_slice_struct`).
    pub const fn slice_struct(&self) -> H264SliceStruct {
        self.slice_struct
    }

    /// Returns `true` if this slice belongs to a field picture (`h264_is_field_pic`).
    pub const fn is_field_pic(&self) -> bool {
        self.field_pic_flag
    }

    /// Returns the referenced Picture Parameter Set ID (`h264_get_slice_pps_id`).
    pub const fn pps_id(&self) -> u32 {
        self.pic_parameter_set_id
    }

    /// Returns the decoded `frame_num` syntax element (`h264_get_frame_num`).
    pub const fn frame_num(&self) -> u32 {
        self.frame_num
    }

    /// Returns `nal_ref_idc` (`h264_get_nal_ref_idc`).
    pub const fn nal_ref_idc(&self) -> u32 {
        self.nal_ref_idc
    }

    /// Returns `true` if the slice contains Memory Management Control Operation 5 (`h264_has_mmco5`).
    pub const fn has_mmco5(&self) -> bool {
        self.has_mmco5
    }

    /// Returns `true` if this slice represents a top field or frame (`h264_slice_top_field`).
    pub const fn is_top_field(&self) -> bool {
        !self.bottom_field_flag
    }

    /// Copies `idr_pic_id` from `src` when `src` is an IDR slice (`h264_slice_copy_idr_id`).
    pub fn copy_idr_id_from(&mut self, src: &Self) {
        if src.nal_type == H264_NAL_SLICE_IDR {
            self.idr_pic_id = src.idr_pic_id;
        }
    }
}

/// Returns the slice coding type (`h264_get_slice_type`).
pub const fn h264_get_slice_type(slice: &H264Slice) -> H264SliceType {
    slice.slice_type()
}

/// Returns the slice coding structure (`h264_get_slice_struct`).
pub const fn h264_get_slice_struct(slice: &H264Slice) -> H264SliceStruct {
    slice.slice_struct()
}

/// Returns `true` if this slice belongs to a field picture (`h264_is_field_pic`).
pub const fn h264_is_field_pic(slice: &H264Slice) -> bool {
    slice.is_field_pic()
}

/// Returns the Picture Parameter Set ID (`h264_get_slice_pps_id`).
pub const fn h264_get_slice_pps_id(slice: &H264Slice) -> u32 {
    slice.pps_id()
}

/// Returns `frame_num` (`h264_get_frame_num`).
pub const fn h264_get_frame_num(slice: &H264Slice) -> u32 {
    slice.frame_num()
}

/// Returns `nal_ref_idc` (`h264_get_nal_ref_idc`).
pub const fn h264_get_nal_ref_idc(slice: &H264Slice) -> u32 {
    slice.nal_ref_idc()
}

/// Returns `true` if MMCO 5 was parsed in `dec_ref_pic_marking` (`h264_has_mmco5`).
pub const fn h264_has_mmco5(slice: &H264Slice) -> bool {
    slice.has_mmco5()
}

/// Releases a slice value (`h264_slice_release`).
pub fn h264_slice_release(_slice: H264Slice) {}

/// Copies `idr_pic_id` from `src` to `dst` if `src` is an IDR slice (`h264_slice_copy_idr_id`).
pub fn h264_slice_copy_idr_id(src: &H264Slice, dst: &mut H264Slice) {
    dst.copy_idr_id_from(src);
}

/// Returns `true` when the slice is not marked as a bottom field (`h264_slice_top_field`).
pub const fn h264_slice_top_field(slice: &H264Slice) -> bool {
    slice.is_top_field()
}

/// Previous picture order count `(lsb, msb)` pair inside [`H264PocContext`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264PrevPicOrderCnt {
    pub lsb: i32,
    pub msb: i32,
}

/// Picture Order Count tracking state across consecutive H.264 pictures (`h264_poc_context_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct H264PocContext {
    pub prev_pic_order_cnt: H264PrevPicOrderCnt,
    pub prev_frame_num: u32,
    pub prev_frame_num_offset: u32,
    pub prev_ref_picture_tfoc: i32,
    pub prev_ref_picture_is_bottom_field: bool,
    pub prev_ref_picture_has_mmco5: bool,
}

impl H264PocContext {
    /// Initializes a fresh POC context (`h264_poc_context_init`).
    pub fn init(&mut self) {
        self.prev_pic_order_cnt.lsb = 0;
        self.prev_pic_order_cnt.msb = 0;
        self.prev_frame_num = 0;
        self.prev_frame_num_offset = 0;
        self.prev_ref_picture_is_bottom_field = false;
        self.prev_ref_picture_has_mmco5 = false;
    }
}

/// Initializes a POC context (`h264_poc_context_init`).
pub fn h264_poc_context_init(ctx: &mut H264PocContext) {
    ctx.init();
}

/// Output of [`h264_compute_poc`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H264PocResult {
    pub picture_order_count: i32,
    pub top_field_order_cnt: i32,
    pub bottom_field_order_cnt: i32,
}

/// Emulation-prevention-3-byte-aware big-endian bitstream reader for H.264 NAL units.
struct Ep3bBitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    cur_byte: u8,
    bits_left: u8,
    consecutive_zeros: u8,
}

impl<'a> Ep3bBitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            cur_byte: 0,
            bits_left: 0,
            consecutive_zeros: 0,
        }
    }

    fn next_rbsp_byte(&mut self) -> VlcResult<u8> {
        loop {
            if self.byte_pos >= self.data.len() {
                return Err(VlcError::Eof);
            }
            let b = self.data[self.byte_pos];
            self.byte_pos += 1;
            if self.consecutive_zeros == 2 && b == 0x03 {
                self.consecutive_zeros = 0;
                continue;
            }
            if b == 0x00 {
                self.consecutive_zeros = self.consecutive_zeros.saturating_add(1).min(2);
            } else {
                self.consecutive_zeros = 0;
            }
            return Ok(b);
        }
    }

    fn read_bit(&mut self) -> VlcResult<bool> {
        if self.bits_left == 0 {
            self.cur_byte = self.next_rbsp_byte()?;
            self.bits_left = 8;
        }
        self.bits_left -= 1;
        Ok(((self.cur_byte >> self.bits_left) & 1) != 0)
    }

    fn read_bits(&mut self, count: u32) -> VlcResult<u32> {
        if count > 32 {
            return Err(VlcError::InvalidArg(format!("bit count {count} exceeds 32")));
        }
        let mut val = 0u32;
        for _ in 0..count {
            val = (val << 1) | u32::from(self.read_bit()?);
        }
        Ok(val)
    }

    fn read_ue(&mut self) -> VlcResult<u32> {
        let mut leading_zeros = 0u32;
        while !self.read_bit()? {
            leading_zeros += 1;
            if leading_zeros > 31 {
                return Err(VlcError::Generic("Exp-Golomb ue(v) overflow".to_string()));
            }
        }
        if leading_zeros == 0 {
            return Ok(0);
        }
        let suffix = self.read_bits(leading_zeros)?;
        let base = (1u64 << leading_zeros) - 1;
        let combined = base + u64::from(suffix);
        u32::try_from(combined)
            .map_err(|_| VlcError::Generic("Exp-Golomb ue(v) exceeds u32".to_string()))
    }

    fn read_se(&mut self) -> VlcResult<i32> {
        let code = self.read_ue()?;
        if code == 0 {
            return Ok(0);
        }
        let mag = (u64::from(code) + 1) >> 1;
        let signed = if (code & 1) != 0 {
            i64::try_from(mag)
        } else {
            i64::try_from(mag).map(|v| -v)
        }
        .map_err(|_| VlcError::Generic("Exp-Golomb se(v) range error".to_string()))?;

        i32::try_from(signed)
            .map_err(|_| VlcError::Generic("Exp-Golomb se(v) exceeds i32".to_string()))
    }
}

/// Decodes an H.264 slice header from a raw NAL unit buffer (`h264_decode_slice`).
///
/// `get_sps_pps` resolves a `pps_id` into its paired `(SPS, PPS)` parameter sets.
pub fn h264_decode_slice<'a, F>(buffer: &[u8], mut get_sps_pps: F) -> VlcResult<H264Slice>
where
    F: FnMut(u8) -> Option<(&'a H264SequenceParameterSet, &'a H264PictureParameterSet)>,
{
    if buffer.is_empty() {
        return Err(VlcError::InvalidArg("empty slice buffer".to_string()));
    }

    let mut br = Ep3bBitReader::new(buffer);

    // NAL unit header: forbidden_zero_bit(1) | nal_ref_idc(2) | nal_unit_type(5)
    let _forbidden_zero = br.read_bit()?;
    let nal_ref_idc = br.read_bits(2)?;
    let nal_type = br.read_bits(5)? as u8;

    // first_mb_in_slice
    let _first_mb_in_slice = br.read_ue()?;

    // slice_type
    let raw_slice_type = br.read_ue()?;
    let slice_type = H264SliceType::from_raw(raw_slice_type).ok_or_else(|| {
        VlcError::InvalidArg(format!("invalid H.264 slice_type: {raw_slice_type}"))
    })?;

    let pic_parameter_set_id = br.read_ue()?;
    if pic_parameter_set_id > H264_PPS_ID_MAX {
        return Err(VlcError::InvalidArg(format!(
            "pps_id {pic_parameter_set_id} exceeds {H264_PPS_ID_MAX}"
        )));
    }

    let (sps, pps) = get_sps_pps(pic_parameter_set_id as u8).ok_or_else(|| {
        VlcError::NotFound(format!("missing SPS/PPS for pps_id {pic_parameter_set_id}"))
    })?;

    let frame_num_bits = sps.log2_max_frame_num.saturating_add(4);
    let frame_num = br.read_bits(frame_num_bits)?;

    let mut field_pic_flag = false;
    let mut bottom_field_flag = false;
    if !sps.frame_mbs_only_flag {
        field_pic_flag = br.read_bit()?;
        if field_pic_flag {
            bottom_field_flag = br.read_bit()?;
        }
    }

    let slice_struct = if field_pic_flag {
        H264SliceStruct::Field
    } else if sps.mb_adaptive_frame_field_flag {
        H264SliceStruct::Mbaff
    } else {
        H264SliceStruct::Frame
    };

    let mut idr_pic_id = 0u32;
    if nal_type == H264_NAL_SLICE_IDR {
        idr_pic_id = br.read_ue()?;
        if idr_pic_id > 65535 {
            return Err(VlcError::InvalidArg(format!(
                "idr_pic_id {idr_pic_id} exceeds 65535"
            )));
        }
    }

    let pic_order_cnt_type = sps.pic_order_cnt_type;
    let mut pic_order_cnt_lsb = 0i32;
    let mut delta_pic_order_cnt_bottom = 0i32;
    let mut delta_pic_order_cnt0 = 0i32;
    let mut delta_pic_order_cnt1 = 0i32;

    if pic_order_cnt_type == 0 {
        let lsb_bits = sps.log2_max_pic_order_cnt_lsb.saturating_add(4);
        pic_order_cnt_lsb = br.read_bits(lsb_bits)? as i32;
        if pps.pic_order_present_flag && !field_pic_flag {
            delta_pic_order_cnt_bottom = br.read_se()?;
        }
    } else if pic_order_cnt_type == 1 && !sps.delta_pic_order_always_zero_flag {
        delta_pic_order_cnt0 = br.read_se()?;
        if pps.pic_order_present_flag && !field_pic_flag {
            delta_pic_order_cnt1 = br.read_se()?;
        }
    }

    if pps.redundant_pic_present_flag {
        let _redundant_pic_count = br.read_ue()?;
    }

    let mut num_ref_idx_l01_active_minus1 = pps.num_ref_idx_l01_default_active_minus1;
    let is_b_slice = raw_slice_type == 1 || raw_slice_type == 6;
    let is_p_sp_b_slice = matches!(raw_slice_type, 0 | 5 | 3 | 8 | 1 | 6);

    if is_b_slice {
        let _direct_spatial_mv_pred_flag = br.read_bit()?;
    }

    if is_p_sp_b_slice && br.read_bit()? {
        let l0 = br.read_ue()?;
        num_ref_idx_l01_active_minus1[0] = if l0 > 31 {
            pps.num_ref_idx_l01_default_active_minus1[0]
        } else {
            l0
        };
        if is_b_slice {
            let l1 = br.read_ue()?;
            num_ref_idx_l01_active_minus1[1] = if l1 > 31 {
                pps.num_ref_idx_l01_default_active_minus1[1]
            } else {
                l1
            };
        }
    }

    let mut slice = H264Slice {
        nal_type,
        nal_ref_idc,
        slice_type,
        slice_struct,
        pic_parameter_set_id,
        frame_num,
        field_pic_flag,
        bottom_field_flag,
        idr_pic_id,
        pic_order_cnt_type,
        pic_order_cnt_lsb,
        delta_pic_order_cnt_bottom,
        delta_pic_order_cnt0,
        delta_pic_order_cnt1,
        no_output_of_prior_pics_flag: false,
        has_mmco5: false,
    };

    // Further parsing is only needed to determine MMCO 5 presence for POC reset.
    if nal_type == H264_NAL_SLICE_IDR || nal_ref_idc == 0 {
        slice.has_mmco5 = false;
        return Ok(slice);
    }

    // ref_pic_list_[mvc_]modification()
    let is_mvc = nal_type == H264_NAL_SLICE_EXT || nal_type == H264_NAL_SLICE_3D_EXT;
    let mut list_count = 0usize;
    let base_type = raw_slice_type % 5;
    if base_type != 2 && base_type != 4 {
        list_count += 1;
    }
    if base_type == 1 {
        list_count += 1;
    }

    for _ in 0..list_count {
        if br.read_bit()? {
            loop {
                let modification_of_pic_nums_idc = br.read_ue()?;
                if modification_of_pic_nums_idc < 3
                    || (is_mvc
                        && (modification_of_pic_nums_idc == 4
                            || modification_of_pic_nums_idc == 5))
                {
                    let _ = br.read_ue()?;
                }
                if modification_of_pic_nums_idc == 3 {
                    break;
                }
            }
        }
    }

    // pred_weight_table()
    let has_weighted_pred = (pps.weighted_pred_flag && matches!(raw_slice_type, 0 | 5 | 3 | 8))
        || (pps.weighted_bipred_idc == 1 && is_b_slice);
    if has_weighted_pred {
        let _luma_log2_weight_denom = br.read_ue()?;
        if !sps.separate_colour_planes_flag {
            let _chroma_log2_weight_denom = br.read_ue()?;
        }
        let num_layers = if base_type == 1 { 2 } else { 1 };
        for layer in 0..num_layers {
            for _ in 0..=num_ref_idx_l01_active_minus1[layer] {
                if br.read_bit()? {
                    let _ = br.read_se()?;
                    let _ = br.read_se()?;
                }
                if !sps.separate_colour_planes_flag && br.read_bit()? {
                    let _ = br.read_se()?;
                    let _ = br.read_se()?;
                    let _ = br.read_se()?;
                    let _ = br.read_se()?;
                }
            }
        }
    }

    // dec_ref_pic_marking() (non-IDR reference picture here)
    if br.read_bit()? {
        loop {
            let mmco = br.read_ue()?;
            if mmco > 6 {
                return Err(VlcError::InvalidArg(format!("invalid MMCO opcode {mmco}")));
            }
            if mmco == 1 || mmco == 3 {
                let _ = br.read_ue()?;
            }
            if mmco == 2 {
                let _ = br.read_ue()?;
            }
            if mmco == 3 || mmco == 6 {
                let _ = br.read_ue()?;
            }
            if mmco == 4 {
                let _ = br.read_ue()?;
            }
            if mmco == 5 {
                slice.has_mmco5 = true;
                break;
            }
            if mmco == 0 {
                break;
            }
        }
    }

    Ok(slice)
}

/// Computes Picture Order Count (`PictureOrderCount`, `TopFieldOrderCnt`,
/// `BottomFieldOrderCnt`) per ITU-T H.264 §8.2.1 (`h264_compute_poc`).
pub fn h264_compute_poc(
    sps: &H264SequenceParameterSet,
    slice: &H264Slice,
    ctx: &mut H264PocContext,
) -> H264PocResult {
    let mut tfoc: i32 = 0;
    let mut bfoc: i32 = 0;

    if sps.pic_order_cnt_type == 0 {
        let shift = sps.log2_max_pic_order_cnt_lsb.saturating_add(4).min(30);
        let max_poc_lsb = 1i64 << shift;

        if slice.nal_type == H264_NAL_SLICE_IDR {
            ctx.prev_pic_order_cnt.lsb = 0;
            ctx.prev_pic_order_cnt.msb = 0;
        } else if ctx.prev_ref_picture_has_mmco5 {
            ctx.prev_pic_order_cnt.msb = 0;
            ctx.prev_pic_order_cnt.lsb = if !ctx.prev_ref_picture_is_bottom_field {
                ctx.prev_ref_picture_tfoc
            } else {
                0
            };
        }

        // 8.2.1.1
        let mut poc_msb = i64::from(ctx.prev_pic_order_cnt.msb);
        let order_diff =
            i64::from(slice.pic_order_cnt_lsb) - i64::from(ctx.prev_pic_order_cnt.lsb);
        if order_diff < 0 && -order_diff >= max_poc_lsb / 2 {
            poc_msb += max_poc_lsb;
        } else if order_diff > max_poc_lsb / 2 {
            poc_msb -= max_poc_lsb;
        }

        tfoc = poc_msb.saturating_add(i64::from(slice.pic_order_cnt_lsb)) as i32;
        bfoc = tfoc;
        if slice.field_pic_flag {
            bfoc = bfoc.saturating_add(slice.delta_pic_order_cnt_bottom);
        }

        if slice.nal_ref_idc != 0 {
            ctx.prev_ref_picture_is_bottom_field = slice.field_pic_flag && slice.bottom_field_flag;
            ctx.prev_ref_picture_has_mmco5 = slice.has_mmco5;
            ctx.prev_ref_picture_tfoc = tfoc;
            ctx.prev_pic_order_cnt.lsb = slice.pic_order_cnt_lsb;
            ctx.prev_pic_order_cnt.msb = poc_msb as i32;
        }
    } else {
        let shift = sps.log2_max_frame_num.saturating_add(4).min(30);
        let max_frame_num = 1u32 << shift;
        let frame_num_offset = if slice.nal_type == H264_NAL_SLICE_IDR {
            0
        } else if ctx.prev_frame_num > slice.frame_num {
            ctx.prev_frame_num_offset.wrapping_add(max_frame_num)
        } else {
            ctx.prev_frame_num_offset
        };

        if sps.pic_order_cnt_type == 1 {
            let cycle_len = sps.num_ref_frames_in_pic_order_cnt_cycle.min(255);
            let mut abs_frame_num = if cycle_len != 0 {
                frame_num_offset.wrapping_add(slice.frame_num)
            } else {
                0
            };

            if slice.nal_ref_idc == 0 && abs_frame_num > 0 {
                abs_frame_num -= 1;
            }

            let mut expected_poc: i64 = 0;
            if abs_frame_num > 0 && cycle_len > 0 {
                let mut expected_delta_per_cycle: i64 = 0;
                for &offset in &sps.offset_for_ref_frame[..cycle_len as usize] {
                    expected_delta_per_cycle += i64::from(offset);
                }
                let cycle_cnt = i64::from((abs_frame_num - 1) / cycle_len);
                let frame_in_cycle = ((abs_frame_num - 1) % cycle_len) as usize;
                expected_poc = cycle_cnt.saturating_mul(expected_delta_per_cycle);
                for &offset in &sps.offset_for_ref_frame[..=frame_in_cycle] {
                    expected_poc += i64::from(offset);
                }
            }

            if slice.nal_ref_idc == 0 {
                expected_poc += i64::from(sps.offset_for_non_ref_pic);
            }

            let tfoc_i64 = expected_poc + i64::from(slice.delta_pic_order_cnt0);
            tfoc = tfoc_i64 as i32;
            if !slice.field_pic_flag {
                bfoc = (tfoc_i64
                    + i64::from(sps.offset_for_top_to_bottom_field)
                    + i64::from(slice.delta_pic_order_cnt1)) as i32;
            } else if slice.bottom_field_flag {
                bfoc = (expected_poc
                    + i64::from(sps.offset_for_top_to_bottom_field)
                    + i64::from(slice.delta_pic_order_cnt0)) as i32;
            }
        } else if sps.pic_order_cnt_type == 2 {
            let temp_poc = if slice.nal_type == H264_NAL_SLICE_IDR {
                0
            } else if slice.nal_ref_idc == 0 {
                2i64 * i64::from(frame_num_offset.wrapping_add(slice.frame_num)) - 1
            } else {
                2i64 * i64::from(frame_num_offset.wrapping_add(slice.frame_num))
            };
            tfoc = temp_poc as i32;
            bfoc = temp_poc as i32;
        }

        ctx.prev_frame_num = slice.frame_num;
        ctx.prev_frame_num_offset = if slice.has_mmco5 { 0 } else { frame_num_offset };
    }

    // 8.2.1 (8-1)
    let picture_order_count = if !slice.field_pic_flag {
        tfoc.min(bfoc)
    } else if slice.bottom_field_flag {
        bfoc
    } else {
        tfoc
    };

    H264PocResult {
        picture_order_count,
        top_field_order_cnt: tfoc,
        bottom_field_order_cnt: bfoc,
    }
}

fn h264_infer_pic_struct(
    sps: &H264SequenceParameterSet,
    slice: &H264Slice,
    pic_struct: u8,
    tfoc: i32,
    bfoc: i32,
) -> u8 {
    // See Annex D Table D-1 and note 6
    if !sps.vui.pic_struct_present_flag || pic_struct >= 9 {
        if slice.field_pic_flag {
            1 + u8::from(slice.bottom_field_flag)
        } else if tfoc == bfoc {
            0
        } else if tfoc < bfoc {
            3
        } else {
            4
        }
    } else {
        pic_struct
    }
}

/// Returns the number of clock timestamps (`NumClockTS`) for the picture (`h264_get_num_ts`).
pub fn h264_get_num_ts(
    sps: &H264SequenceParameterSet,
    slice: &H264Slice,
    pic_struct: u8,
    tfoc: i32,
    bfoc: i32,
) -> u8 {
    const NUM_CLOCK: [u8; 9] = [2, 1, 1, 2, 2, 3, 3, 4, 6];
    let resolved = h264_infer_pic_struct(sps, slice, pic_struct, tfoc, bfoc);
    NUM_CLOCK[resolved as usize]
}

/// Detects whether `cur` is the first VCL NAL unit of a new primary coded picture
/// per ITU-T H.264 §7.4.1.2.4 (`h264_IsFirstVCLNALUnit`).
pub fn h264_is_first_vcl_nal_unit(prev: Option<&H264Slice>, cur: &H264Slice) -> bool {
    let Some(prev) = prev else {
        return true;
    };

    if cur.frame_num != prev.frame_num
        || cur.pic_parameter_set_id != prev.pic_parameter_set_id
        || cur.field_pic_flag != prev.field_pic_flag
        || (cur.nal_ref_idc != 0) != (prev.nal_ref_idc != 0)
    {
        return true;
    }

    if cur.field_pic_flag && cur.bottom_field_flag != prev.bottom_field_flag {
        return true;
    }

    if cur.pic_order_cnt_type == prev.pic_order_cnt_type {
        if cur.pic_order_cnt_type == 0
            && (cur.pic_order_cnt_lsb != prev.pic_order_cnt_lsb
                || cur.delta_pic_order_cnt_bottom != prev.delta_pic_order_cnt_bottom)
        {
            return true;
        } else if cur.pic_order_cnt_type == 1
            && (cur.delta_pic_order_cnt0 != prev.delta_pic_order_cnt0
                || cur.delta_pic_order_cnt1 != prev.delta_pic_order_cnt1)
        {
            return true;
        }
    }

    if (cur.nal_type == H264_NAL_SLICE_IDR || prev.nal_type == H264_NAL_SLICE_IDR)
        && (cur.nal_type != prev.nal_type || cur.idr_pic_id != prev.idr_pic_id)
    {
        return true;
    }

    false
}

/// Returns `true` if PTS and DTS may be swapped safely (`h264_CanSwapPTSWithDTS`).
pub const fn h264_can_swap_pts_with_dts(
    slice: &H264Slice,
    sps: &H264SequenceParameterSet,
) -> bool {
    if slice.nal_ref_idc == 0 && matches!(slice.slice_type, H264SliceType::B) {
        true
    } else if sps.vui_parameters_present_flag {
        sps.vui.max_num_reorder_frames == 0
    } else {
        sps.profile == PROFILE_H264_CAVLC_INTRA
    }
}

impl fmt::Display for H264SliceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::P => "P",
            Self::B => "B",
            Self::I => "I",
            Self::Sp => "SP",
            Self::Si => "SI",
            Self::Unknown => "UNKNOWN",
        };
        f.write_str(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_ue(mut val: u32, bits: &mut Vec<bool>) {
        let code_num = val + 1;
        let len = 32 - code_num.leading_zeros();
        for _ in 0..(len - 1) {
            bits.push(false);
        }
        val = code_num;
        for i in (0..len).rev() {
            bits.push(((val >> i) & 1) != 0);
        }
    }

    fn encode_bits(val: u32, count: u32, bits: &mut Vec<bool>) {
        for i in (0..count).rev() {
            bits.push(((val >> i) & 1) != 0);
        }
    }

    fn pack_bits(bits: &[bool]) -> Vec<u8> {
        let mut out = Vec::new();
        for chunk in bits.chunks(8) {
            let mut b = 0u8;
            for (idx, &bit) in chunk.iter().enumerate() {
                if bit {
                    b |= 1u8 << (7 - idx);
                }
            }
            out.push(b);
        }
        out
    }

    #[test]
    fn test_decode_idr_slice_and_accessors() {
        let sps = H264SequenceParameterSet {
            log2_max_frame_num: 0, // 4 bits
            pic_order_cnt_type: 0,
            log2_max_pic_order_cnt_lsb: 2, // 6 bits
            frame_mbs_only_flag: true,
            ..Default::default()
        };
        let pps = H264PictureParameterSet::default();

        // NAL header: forbidden=0, nal_ref_idc=3, nal_type=5 (IDR) => 0x65
        let mut bits = Vec::new();
        encode_bits(0x65, 8, &mut bits);
        encode_ue(0, &mut bits); // first_mb_in_slice
        encode_ue(7, &mut bits); // slice_type = 7 (I slice, 7 % 5 == 2)
        encode_ue(0, &mut bits); // pps_id
        encode_bits(0, 4, &mut bits); // frame_num
        encode_ue(3, &mut bits); // idr_pic_id
        encode_bits(12, 6, &mut bits); // pic_order_cnt_lsb
        let nal = pack_bits(&bits);

        let slice = h264_decode_slice(&nal, |pps_id| {
            assert_eq!(pps_id, 0);
            Some((&sps, &pps))
        })
        .expect("IDR slice should decode");

        assert_eq!(h264_get_slice_type(&slice), H264SliceType::I);
        assert_eq!(h264_get_slice_struct(&slice), H264SliceStruct::Frame);
        assert!(!h264_is_field_pic(&slice));
        assert_eq!(h264_get_slice_pps_id(&slice), 0);
        assert_eq!(h264_get_frame_num(&slice), 0);
        assert_eq!(h264_get_nal_ref_idc(&slice), 3);
        assert!(!h264_has_mmco5(&slice));
        assert!(h264_slice_top_field(&slice));
        assert_eq!(slice.idr_pic_id, 3);
        assert_eq!(slice.pic_order_cnt_lsb, 12);
    }

    #[test]
    fn test_poc_type_0_wraparound_and_mmco5_reset() {
        let sps = H264SequenceParameterSet {
            pic_order_cnt_type: 0,
            log2_max_pic_order_cnt_lsb: 0, // maxPocLSB = 16
            ..Default::default()
        };
        let mut ctx = H264PocContext::default();
        h264_poc_context_init(&mut ctx);

        let idr = H264Slice {
            nal_type: H264_NAL_SLICE_IDR,
            nal_ref_idc: 3,
            pic_order_cnt_lsb: 0,
            ..Default::default()
        };
        let poc0 = h264_compute_poc(&sps, &idr, &mut ctx);
        assert_eq!(poc0.picture_order_count, 0);

        let ref6 = H264Slice {
            nal_type: H264_NAL_SLICE,
            nal_ref_idc: 2,
            pic_order_cnt_lsb: 6,
            ..Default::default()
        };
        let poc6 = h264_compute_poc(&sps, &ref6, &mut ctx);
        assert_eq!(poc6.picture_order_count, 6);

        let ref12 = H264Slice {
            nal_type: H264_NAL_SLICE,
            nal_ref_idc: 2,
            pic_order_cnt_lsb: 12,
            ..Default::default()
        };
        let poc12 = h264_compute_poc(&sps, &ref12, &mut ctx);
        assert_eq!(poc12.picture_order_count, 12);

        // LSB wraps from 12 to 2 -> order_diff = -10 <= -8, so MSB increments by 16 -> POC = 18
        let wrapped = H264Slice {
            nal_type: H264_NAL_SLICE,
            nal_ref_idc: 2,
            pic_order_cnt_lsb: 2,
            has_mmco5: true,
            ..Default::default()
        };
        let poc18 = h264_compute_poc(&sps, &wrapped, &mut ctx);
        assert_eq!(poc18.picture_order_count, 18);

        // Next picture after MMCO5 resets MSB to 0 and sets prev_pic_order_cnt.lsb = prev TFOC (18).
        // With lsb = 14, order_diff = 14 - 18 = -4, so POC = 14 (msb = 0).
        let after_mmco5 = H264Slice {
            nal_type: H264_NAL_SLICE,
            nal_ref_idc: 2,
            pic_order_cnt_lsb: 14,
            ..Default::default()
        };
        let poc_after = h264_compute_poc(&sps, &after_mmco5, &mut ctx);
        assert_eq!(poc_after.picture_order_count, 14);
    }

    #[test]
    fn test_first_vcl_nal_unit_and_idr_copy() {
        let mut s1 = H264Slice {
            nal_type: H264_NAL_SLICE_IDR,
            nal_ref_idc: 3,
            frame_num: 0,
            pic_parameter_set_id: 0,
            idr_pic_id: 42,
            ..Default::default()
        };
        let mut s2 = s1.clone();
        s2.idr_pic_id = 0;

        assert!(h264_is_first_vcl_nal_unit(None, &s1));
        assert!(h264_is_first_vcl_nal_unit(Some(&s1), &s2));

        h264_slice_copy_idr_id(&s1, &mut s2);
        assert_eq!(s2.idr_pic_id, 42);
        assert!(!h264_is_first_vcl_nal_unit(Some(&s1), &s2));

        s1.nal_ref_idc = 0;
        assert!(h264_is_first_vcl_nal_unit(Some(&s1), &s2));
    }

    #[test]
    fn test_num_ts_and_swap_pts_with_dts() {
        let mut sps = H264SequenceParameterSet::default();
        let frame_slice = H264Slice {
            nal_ref_idc: 0,
            slice_type: H264SliceType::B,
            ..Default::default()
        };
        assert_eq!(h264_get_num_ts(&sps, &frame_slice, 9, 10, 10), 2);
        assert_eq!(h264_get_num_ts(&sps, &frame_slice, 9, 10, 11), 2);
        assert!(h264_can_swap_pts_with_dts(&frame_slice, &sps));

        let ref_slice = H264Slice {
            nal_ref_idc: 2,
            slice_type: H264SliceType::P,
            field_pic_flag: true,
            bottom_field_flag: true,
            ..Default::default()
        };
        assert_eq!(h264_get_num_ts(&sps, &ref_slice, 9, 10, 12), 1);
        assert!(!h264_can_swap_pts_with_dts(&ref_slice, &sps));

        sps.profile = PROFILE_H264_CAVLC_INTRA;
        assert!(h264_can_swap_pts_with_dts(&ref_slice, &sps));

        sps.vui_parameters_present_flag = true;
        sps.vui.max_num_reorder_frames = 1;
        assert!(!h264_can_swap_pts_with_dts(&ref_slice, &sps));
    }
}
