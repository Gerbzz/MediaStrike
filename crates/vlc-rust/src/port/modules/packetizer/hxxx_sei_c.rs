//! Pure-Rust port of `videolan/vlc` `modules/packetizer/hxxx_sei.c`
//! (and accompanying `modules/packetizer/hxxx_sei.h` / `hxxx_ep3b.h` / `hxxx_nal.h`
//! primitives used directly by `hxxx_sei.c`).
//!
//! Upstream provenance:
//! - File: `modules/packetizer/hxxx_sei.c`
//! - Copyright (C) 2001-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides Annex-B startcode stripping, H.264/H.265 RBSP emulation-prevention
//! three-byte (`0x00 0x00 0x03`) bit-reading, and SEI NAL unit parsing for
//! picture timing, ITU-T T.35 closed captions (ATSC `GA94` and DirecTV),
//! recovery points, frame packing arrangements, SMPTE ST 2086 mastering display
//! colour volume, and CTA-861.3 content light level metadata.

use crate::prelude::*;

/// SEI payload type: Picture timing (`HXXX_SEI_PIC_TIMING`).
pub const HXXX_SEI_PIC_TIMING: u32 = 1;
/// SEI payload type: User data registered by Recommendation ITU-T T.35 (`HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35`).
pub const HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35: u32 = 4;
/// SEI payload type: Recovery point (`HXXX_SEI_RECOVERY_POINT`).
pub const HXXX_SEI_RECOVERY_POINT: u32 = 6;
/// SEI payload type: Frame packing arrangement (`HXXX_SEI_FRAME_PACKING_ARRANGEMENT`).
pub const HXXX_SEI_FRAME_PACKING_ARRANGEMENT: u32 = 45;
/// SEI payload type: Mastering display colour volume, SMPTE ST 2086 (`HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME`).
pub const HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME: u32 = 137;
/// SEI payload type: Content light level information, CTA-861.3 (`HXXX_SEI_CONTENT_LIGHT_LEVEL`).
pub const HXXX_SEI_CONTENT_LIGHT_LEVEL: u32 = 144;

/// Defined SEI payload types in H.264/H.265 Annex D (`enum hxxx_sei_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HxxxSeiType {
    PicTiming,
    UserDataRegisteredItuTT35,
    RecoveryPoint,
    FramePackingArrangement,
    MasteringDisplayColourVolume,
    ContentLightLevel,
    Other(u32),
}

impl HxxxSeiType {
    /// Converts a raw SEI `payloadType` integer into `HxxxSeiType`.
    pub const fn from_u32(val: u32) -> Self {
        match val {
            HXXX_SEI_PIC_TIMING => Self::PicTiming,
            HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35 => Self::UserDataRegisteredItuTT35,
            HXXX_SEI_RECOVERY_POINT => Self::RecoveryPoint,
            HXXX_SEI_FRAME_PACKING_ARRANGEMENT => Self::FramePackingArrangement,
            HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME => Self::MasteringDisplayColourVolume,
            HXXX_SEI_CONTENT_LIGHT_LEVEL => Self::ContentLightLevel,
            other => Self::Other(other),
        }
    }

    /// Returns the numeric SEI `payloadType` value.
    pub const fn as_u32(self) -> u32 {
        match self {
            Self::PicTiming => HXXX_SEI_PIC_TIMING,
            Self::UserDataRegisteredItuTT35 => HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35,
            Self::RecoveryPoint => HXXX_SEI_RECOVERY_POINT,
            Self::FramePackingArrangement => HXXX_SEI_FRAME_PACKING_ARRANGEMENT,
            Self::MasteringDisplayColourVolume => HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME,
            Self::ContentLightLevel => HXXX_SEI_CONTENT_LIGHT_LEVEL,
            Self::Other(v) => v,
        }
    }
}

impl From<u32> for HxxxSeiType {
    fn from(value: u32) -> Self {
        Self::from_u32(value)
    }
}

impl From<HxxxSeiType> for u32 {
    fn from(value: HxxxSeiType) -> Self {
        value.as_u32()
    }
}

/// ITU-T T.35 user data subtype (`enum hxxx_sei_t35_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HxxxSeiT35Type {
    Cc,
}

/// Parsed ITU-T T.35 user data payload (`itu_t35` in `hxxx_sei_data_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct HxxxItuT35Data<'a> {
    pub t35_type: HxxxSeiT35Type,
    pub cc_data: &'a [u8],
}

/// Frame packing arrangement type (`frame_packing.type` in `hxxx_sei_data_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum HxxxFramePackingType {
    Cancel,
    #[default]
    InterleavedCheckerboard,
    InterleavedColumn,
    InterleavedRow,
    SideBySide,
    TopBottom,
    Temporal,
    None2d,
    Tiled,
    Unknown(u8),
}

impl HxxxFramePackingType {
    /// Decodes the 7-bit `frame_packing_arrangement_type` field.
    pub const fn from_u8(val: u8) -> Self {
        match val {
            0 => Self::InterleavedCheckerboard,
            1 => Self::InterleavedColumn,
            2 => Self::InterleavedRow,
            3 => Self::SideBySide,
            4 => Self::TopBottom,
            5 => Self::Temporal,
            6 => Self::None2d,
            7 => Self::Tiled,
            other => Self::Unknown(other),
        }
    }

    /// Returns the C enum integer representation (`FRAME_PACKING_CANCEL = -1`, etc.).
    pub const fn as_i32(self) -> i32 {
        match self {
            Self::Cancel => -1,
            Self::InterleavedCheckerboard => 0,
            Self::InterleavedColumn => 1,
            Self::InterleavedRow => 2,
            Self::SideBySide => 3,
            Self::TopBottom => 4,
            Self::Temporal => 5,
            Self::None2d => 6,
            Self::Tiled => 7,
            Self::Unknown(v) => v as i32,
        }
    }
}

/// Parsed frame packing arrangement SEI payload (`frame_packing` in `hxxx_sei_data_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxxxFramePacking {
    pub packing_type: HxxxFramePackingType,
    pub b_flipped: bool,
    pub b_left_first: bool,
    pub b_fields: bool,
    pub b_frame0: bool,
}

/// SMPTE ST 2086 mastering display colour volume (`colour_volume` in `hxxx_sei_data_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxxxColourVolume {
    /// Display primaries `[Gx, Gy, Bx, By, Rx, Ry]`.
    pub primaries: [u16; 6],
    /// White point `[Wx, Wy]`.
    pub white_point: [u16; 2],
    /// Maximum display mastering luminance (in units of 0.0001 cd/m^2).
    pub max_luminance: u32,
    /// Minimum display mastering luminance (in units of 0.0001 cd/m^2).
    pub min_luminance: u32,
}

/// CTA-861.3 content light level (`content_light_lvl` in `hxxx_sei_data_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxxxContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Payload variant of `HxxxSeiData` matching the C union in `hxxx_sei_data_t`.
pub enum HxxxSeiPayload<'a, 'b> {
    /// Raw bitreader positioned at the start of SEI payload (used for
    /// `HXXX_SEI_PIC_TIMING` and `HXXX_SEI_RECOVERY_POINT`).
    RawBs(&'a mut Ep3bBitReader<'b>),
    /// ITU-T T.35 closed-caption payload (`HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35`).
    ItuT35(HxxxItuT35Data<'a>),
    /// Frame packing arrangement (`HXXX_SEI_FRAME_PACKING_ARRANGEMENT`).
    FramePacking(HxxxFramePacking),
    /// Mastering display colour volume (`HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME`).
    ColourVolume(HxxxColourVolume),
    /// Content light level (`HXXX_SEI_CONTENT_LIGHT_LEVEL`).
    ContentLightLevel(HxxxContentLightLevel),
}

/// SEI callback data passed to the caller (`hxxx_sei_data_t`).
pub struct HxxxSeiData<'a, 'b> {
    pub i_type: u32,
    pub payload: HxxxSeiPayload<'a, 'b>,
}

impl<'a, 'b> HxxxSeiData<'a, 'b> {
    /// Returns the typed `HxxxSeiType` corresponding to `i_type`.
    pub const fn sei_type(&self) -> HxxxSeiType {
        HxxxSeiType::from_u32(self.i_type)
    }
}

/// Strips any Annex-B startcode (`[0x00] 0x00 0x00 0x01`) from `data`,
/// returning the remaining NAL slice on success (`hxxx_strip_AnnexB_startcode`).
pub fn hxxx_strip_annexb_startcode(data: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    let mut idx = 0;

    while idx < data.len() && data[idx] <= 1 {
        let is_zero = if data[idx] == 0 { 1 } else { 0 };
        bitflow = (bitflow << 1) | is_zero;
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

/// Pure-Rust equivalent of VLC's `bs_t` configured with `hxxx_bsfw_ep3b_callbacks`
/// (`hxxx_ep3b.h`), reading bits while stripping RBSP emulation-prevention
/// `0x00 0x00 0x03` bytes on the fly.
pub struct Ep3bBitReader<'a> {
    data: &'a [u8],
    pos: Option<usize>,
    i_left: u8,
    b_error: bool,
    i_prev: u32,
    i_bytepos: usize,
}

impl<'a> Ep3bBitReader<'a> {
    /// Creates a new EP3B-aware bitreader over `data`.
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: None,
            i_left: 0,
            b_error: false,
            i_prev: 0,
            i_bytepos: 0,
        }
    }

    /// Equivalent to `hxxx_bsfw_byte_forward_ep3b` + `hxxx_ep3b_to_rbsp`.
    fn forward_bytes(&mut self, i_count: usize) -> usize {
        let Some(mut cur) = self.pos else {
            self.pos = Some(0);
            self.i_bytepos = 1;
            return 1;
        };

        let end = self.data.len();
        if cur >= end {
            return 0;
        }

        for _ in 0..i_count {
            cur += 1;
            if cur >= end {
                break;
            }

            let byte = self.data[cur];
            self.i_prev = (self.i_prev << 1) | u32::from(byte == 0);

            if byte == 0x03 && (cur + 1) != end && (self.i_prev & 0x06) == 0x06 {
                cur += 1;
                self.i_prev = u32::from(self.data[cur] == 0);
            }
        }

        self.pos = Some(cur);
        self.i_bytepos += i_count;
        i_count
    }

    /// Equivalent to `bs_refill`: returns `0` if bits are available, `1` on EOF,
    /// or `-1` if advancing past end failed.
    fn refill(&mut self) -> i32 {
        if self.i_left == 0 {
            if self.forward_bytes(1) != 1 {
                return -1;
            }
            if let Some(cur) = self.pos
                && cur < self.data.len()
            {
                self.i_left = 8;
            }
        }
        if self.i_left > 0 { 0 } else { 1 }
    }

    /// Returns `true` if a read or skip encountered an error (`bs_error`).
    pub fn error(&self) -> bool {
        self.b_error
    }

    /// Returns `true` if the bitreader has reached EOF (`bs_eof`).
    pub fn eof(&mut self) -> bool {
        self.refill() != 0
    }

    /// Returns `true` if the reader is byte-aligned (`bs_aligned`).
    pub fn aligned(&self) -> bool {
        self.i_left.is_multiple_of(8)
    }

    /// Returns the current RBSP bit position (`bs_pos`).
    pub fn pos(&self) -> usize {
        8 * self.i_bytepos - usize::from(self.i_left)
    }

    /// Skips `i_count` RBSP bits (`bs_skip`).
    pub fn skip(&mut self, mut i_count: usize) {
        if i_count == 0 {
            return;
        }

        if self.refill() != 0 {
            self.b_error = true;
            return;
        }

        if i_count > usize::from(self.i_left) {
            i_count -= usize::from(self.i_left);
            self.i_left = 0;
            let bytes = i_count / 8;
            if bytes != 0 && self.forward_bytes(bytes) != bytes {
                self.b_error = true;
                return;
            }
            i_count %= 8;
            if i_count > 0 {
                if self.refill() == 0 {
                    self.i_left = 8 - (i_count as u8);
                } else {
                    self.b_error = true;
                }
            }
        } else {
            self.i_left -= i_count as u8;
        }
    }

    /// Reads up to 32 bits (`bs_read`), skipping any excess bits if `i_count > 32`.
    pub fn read(&mut self, mut i_count: u8) -> u32 {
        let mut i_drop: u8 = 0;
        let mut i_result: u32 = 0;

        if i_count > 32 {
            i_drop = i_count - 32;
            i_count = 32;
        }

        while i_count > 0 {
            if self.refill() != 0 {
                self.b_error = true;
                break;
            }

            let cur_byte = match self.pos {
                Some(idx) if idx < self.data.len() => u32::from(self.data[idx]),
                _ => {
                    self.b_error = true;
                    break;
                }
            };

            if self.i_left > i_count {
                let mask = (1u32 << i_count) - 1;
                let i_shr = self.i_left - i_count;
                i_result |= (cur_byte >> i_shr) & mask;
                self.i_left -= i_count;
                break;
            } else {
                let mask = (1u32 << self.i_left) - 1;
                let i_shr = i_count - self.i_left;
                if i_shr >= 32 {
                    i_result = 0;
                } else {
                    i_result |= (cur_byte & mask) << i_shr;
                }
                i_count -= self.i_left;
                self.i_left = 0;
            }
        }

        if i_drop != 0 {
            self.skip(usize::from(i_drop));
        }

        i_result
    }

    /// Reads 1 bit as a `u32` (`0` or `1`, matching `bs_read1`).
    fn read1_u32(&mut self) -> u32 {
        if self.refill() != 0 {
            self.b_error = true;
            return 0;
        }
        self.i_left -= 1;
        match self.pos {
            Some(idx) if idx < self.data.len() => (u32::from(self.data[idx]) >> self.i_left) & 0x01,
            _ => {
                self.b_error = true;
                0
            }
        }
    }

    /// Reads 1 bit as a `bool` (`bs_read1`).
    pub fn read1(&mut self) -> bool {
        self.read1_u32() != 0
    }

    /// Reads an unsigned Exp-Golomb code (`bs_read_ue`).
    pub fn read_ue(&mut self) -> u32 {
        let mut i: u32 = 0;
        while !self.b_error
            && self.read1_u32() == 0
            && self.pos.is_some_and(|p| p < self.data.len())
            && i < 31
        {
            i += 1;
        }
        ((1u32 << i) - 1).wrapping_add(self.read(i as u8))
    }

    /// Reads a signed Exp-Golomb code (`bs_read_se`).
    pub fn read_se(&mut self) -> i32 {
        let val = self.read_ue();
        if (val & 0x01) != 0 {
            ((val + 1) / 2) as i32
        } else {
            -((val / 2) as i32)
        }
    }
}

/// Parses a `frame_packing_arrangement` SEI payload (`HXXX_SEI_FRAME_PACKING_ARRANGEMENT`)
/// from `bs`.
pub fn parse_frame_packing_arrangement(bs: &mut Ep3bBitReader<'_>) -> HxxxFramePacking {
    let mut fp = HxxxFramePacking::default();
    let _id = bs.read_ue();
    if !bs.read1() {
        fp.packing_type = HxxxFramePackingType::from_u8(bs.read(7) as u8);
        bs.skip(1);
        fp.b_left_first = bs.read(6) != 2;
        fp.b_flipped = bs.read1();
        fp.b_fields = bs.read1();
        fp.b_frame0 = bs.read1();
    } else {
        fp.packing_type = HxxxFramePackingType::Cancel;
    }
    fp
}

/// Parses an Annex-B prefixed SEI NAL unit (`HxxxParse_AnnexB_SEI`).
///
/// Strips the `[0x00] 0x00 0x00 0x01` startcode if present and delegates to
/// [`hxxx_parse_sei`].
pub fn hxxx_parse_annexb_sei<F>(buf: &[u8], header_len: u8, callback: F)
where
    F: FnMut(&mut HxxxSeiData<'_, '_>) -> bool,
{
    if let Some(nal) = hxxx_strip_annexb_startcode(buf) {
        hxxx_parse_sei(nal, header_len, callback);
    }
}

/// Parses an AVC/HEVC SEI NAL unit (`HxxxParseSEI`).
///
/// Skips `header_len` NAL unit header bytes (`1` for H.264, `2` for HEVC),
/// strips emulation prevention `0x00 0x00 0x03` bytes on the fly, and invokes
/// `callback` for each recognized SEI payload until `callback` returns `false`
/// or the NAL unit ends.
pub fn hxxx_parse_sei<F>(buf: &[u8], header_len: u8, mut callback: F)
where
    F: FnMut(&mut HxxxSeiData<'_, '_>) -> bool,
{
    let header = usize::from(header_len);
    if buf.len() <= header {
        return;
    }

    let mut bs = Ep3bBitReader::new(&buf[header..]);
    let mut b_continue = true;

    while !bs.eof() && bs.aligned() && b_continue {
        /* Read type */
        let mut i_type: u32 = 0;
        while !bs.eof() {
            let i_byte = bs.read(8);
            i_type = i_type.wrapping_add(i_byte);
            if i_byte != 0xff {
                break;
            }
        }
        if bs.error() {
            return;
        }

        /* Read size */
        let mut i_size: u32 = 0;
        while !bs.eof() {
            let i_byte = bs.read(8);
            i_size = i_size.wrapping_add(i_byte);
            if i_byte != 0xff {
                break;
            }
        }
        if bs.error() {
            return;
        }

        /* Check room */
        if bs.eof() {
            break;
        }

        /* Save start offset */
        let i_start_bit_pos = bs.pos();

        match i_type {
            /* Look for pic timing, do not decode locally */
            HXXX_SEI_PIC_TIMING => {
                let mut sei_data = HxxxSeiData {
                    i_type,
                    payload: HxxxSeiPayload::RawBs(&mut bs),
                };
                b_continue = callback(&mut sei_data);
            }

            /* Look for user_data_registered_itu_t_t35 */
            HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35 => {
                let mut t35 = Vec::new();
                for _ in 0..i_size {
                    if bs.eof() {
                        break;
                    }
                    t35.push(bs.read(8) as u8);
                }

                if !bs.error() {
                    let i_t35 = t35.len();
                    /* TS 101 154 Auxiliary Data and H264/AVC video */
                    if i_t35 > 4 && t35[0] == 0xb5
                    /* United States */
                    {
                        if t35[1] == 0x00
                            && t35[2] == 0x31
                            /* US provider code for ATSC / DVB1 */
                            && i_t35 > 7
                        {
                            let fourcc = VlcFourcc::from_bytes([t35[3], t35[4], t35[5], t35[6]]);
                            if fourcc == VlcFourcc::from_bytes(*b"GA94") && t35[7] == 0x03 {
                                let mut sei_data = HxxxSeiData {
                                    i_type,
                                    payload: HxxxSeiPayload::ItuT35(HxxxItuT35Data {
                                        t35_type: HxxxSeiT35Type::Cc,
                                        cc_data: &t35[8..],
                                    }),
                                };
                                b_continue = callback(&mut sei_data);
                            }
                        } else if t35[1] == 0x00
                            && t35[2] == 0x2f
                            /* US provider code for DirecTV */
                            && t35[3] == 0x03
                            && i_t35 > 5
                        {
                            /* DirecTV does not use GA94 user_data identifier */
                            let mut sei_data = HxxxSeiData {
                                i_type,
                                payload: HxxxSeiPayload::ItuT35(HxxxItuT35Data {
                                    t35_type: HxxxSeiT35Type::Cc,
                                    cc_data: &t35[5..],
                                }),
                            };
                            b_continue = callback(&mut sei_data);
                        }
                    }
                }
            }

            HXXX_SEI_FRAME_PACKING_ARRANGEMENT => {
                let _ = parse_frame_packing_arrangement(&mut bs);
            }

            /* Look for SEI recovery point */
            HXXX_SEI_RECOVERY_POINT => {
                let mut sei_data = HxxxSeiData {
                    i_type,
                    payload: HxxxSeiPayload::RawBs(&mut bs),
                };
                b_continue = callback(&mut sei_data);
            }

            HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME => {
                let mut primaries = [0u16; 6];
                for p in &mut primaries {
                    *p = bs.read(16) as u16;
                }
                let mut white_point = [0u16; 2];
                for w in &mut white_point {
                    *w = bs.read(16) as u16;
                }
                let max_luminance = bs.read(32);
                let min_luminance = bs.read(32);
                if !bs.error() {
                    let mut sei_data = HxxxSeiData {
                        i_type,
                        payload: HxxxSeiPayload::ColourVolume(HxxxColourVolume {
                            primaries,
                            white_point,
                            max_luminance,
                            min_luminance,
                        }),
                    };
                    b_continue = callback(&mut sei_data);
                }
            }

            HXXX_SEI_CONTENT_LIGHT_LEVEL => {
                let max_cll = bs.read(16) as u16;
                let max_fall = bs.read(16) as u16;
                if !bs.error() {
                    let mut sei_data = HxxxSeiData {
                        i_type,
                        payload: HxxxSeiPayload::ContentLightLevel(HxxxContentLightLevel {
                            max_cll,
                            max_fall,
                        }),
                    };
                    b_continue = callback(&mut sei_data);
                }
            }

            _ => {
                /* Will skip */
            }
        }

        let i_end_bit_pos = bs.pos();
        let Some(payload_bits) = (i_size as usize).checked_mul(8) else {
            break;
        };
        let consumed_bits = i_end_bit_pos.saturating_sub(i_start_bit_pos);

        /* Skip unparsed content */
        if consumed_bits > payload_bits {
            /* Something went wrong with _ue reads */
            break;
        }
        bs.skip(payload_bits - consumed_bits);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_annexb_startcode() {
        assert_eq!(
            hxxx_strip_annexb_startcode(&[0x00, 0x00, 0x01, 0x06, 0x80]),
            Some(&[0x06, 0x80][..])
        );
        assert_eq!(
            hxxx_strip_annexb_startcode(&[0x00, 0x00, 0x00, 0x01, 0x4E, 0x01]),
            Some(&[0x4E, 0x01][..])
        );
        assert_eq!(hxxx_strip_annexb_startcode(&[0x00, 0x01, 0x06]), None);
        assert_eq!(hxxx_strip_annexb_startcode(&[0x00, 0x02, 0x01, 0x06]), None);
        assert_eq!(hxxx_strip_annexb_startcode(&[]), None);
    }

    #[test]
    fn test_parse_hdr_mastering_display_and_cll_via_annexb() {
        // Annex-B 4-byte startcode + 1-byte H.264 SEI NAL header (0x06)
        // + unknown SEI (type 99, size 2, bytes 0xAA, 0xBB)
        // + Mastering Display Colour Volume (type 137, size 24)
        // + Content Light Level (type 144, size 4)
        // + RBSP trailing stop bit (0x80)
        let mut nal = vec![0x00, 0x00, 0x00, 0x01, 0x06];
        // Unknown SEI type 99, size 2
        nal.extend_from_slice(&[99, 2, 0xAA, 0xBB]);
        // Mastering Display Colour Volume: type 137, size 24
        nal.extend_from_slice(&[137, 24]);
        let primaries: [u16; 6] = [13250, 34500, 7500, 3000, 34000, 16000];
        let white_point: [u16; 2] = [15635, 16450];
        let max_lum: u32 = 10_000_000;
        let min_lum: u32 = 50;
        for p in primaries {
            nal.extend_from_slice(&p.to_be_bytes());
        }
        for w in white_point {
            nal.extend_from_slice(&w.to_be_bytes());
        }
        nal.extend_from_slice(&max_lum.to_be_bytes());
        nal.extend_from_slice(&min_lum.to_be_bytes());
        // Content Light Level: type 144, size 4
        nal.extend_from_slice(&[144, 4]);
        nal.extend_from_slice(&1000u16.to_be_bytes());
        nal.extend_from_slice(&400u16.to_be_bytes());
        nal.push(0x80);

        let mut seen_cv = None;
        let mut seen_cll = None;

        hxxx_parse_annexb_sei(&nal, 1, |sei| {
            match &sei.payload {
                HxxxSeiPayload::ColourVolume(cv) => seen_cv = Some(*cv),
                HxxxSeiPayload::ContentLightLevel(cll) => seen_cll = Some(*cll),
                _ => {}
            }
            true
        });

        assert_eq!(
            seen_cv,
            Some(HxxxColourVolume {
                primaries,
                white_point,
                max_luminance: max_lum,
                min_luminance: min_lum,
            })
        );
        assert_eq!(
            seen_cll,
            Some(HxxxContentLightLevel {
                max_cll: 1000,
                max_fall: 400,
            })
        );
    }

    #[test]
    fn test_parse_t35_atsc_and_directv_with_ep3b() {
        // 2-byte HEVC SEI prefix NAL header (0x4E, 0x01)
        // First SEI: ATSC GA94 CC with an embedded 0x00 0x00 0x03 0x01 EP3B sequence
        // Logical T.35 bytes: b5 00 31 'G' 'A' '9' '4' 03 | 00 00 01 FF  (12 bytes)
        // Raw RBSP+EP3B bytes: b5 00 31 'G' 'A' '9' '4' 03 00 00 03 01 FF
        let mut nal = vec![
            0x4E, 0x01,
            HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35 as u8, 12,
            0xb5, 0x00, 0x31, b'G', b'A', b'9', b'4', 0x03,
            0x00, 0x00, 0x03, 0x01, 0xFF,
        ];
        // Second SEI: DirecTV CC (type 4, size 7: b5 00 2f 03 00 0x11 0x22)
        nal.extend_from_slice(&[
            HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35 as u8, 7,
            0xb5, 0x00, 0x2f, 0x03, 0x99, 0x11, 0x22,
            0x80,
        ]);

        let mut cc_packets: Vec<Vec<u8>> = Vec::new();
        hxxx_parse_sei(&nal, 2, |sei| {
            if let HxxxSeiPayload::ItuT35(t35) = &sei.payload {
                assert_eq!(t35.t35_type, HxxxSeiT35Type::Cc);
                cc_packets.push(t35.cc_data.to_vec());
            }
            true
        });

        assert_eq!(
            cc_packets,
            vec![vec![0x00, 0x00, 0x01, 0xFF], vec![0x11, 0x22]]
        );
    }

    #[test]
    fn test_parse_raw_pic_timing_recovery_and_early_stop() {
        // Pic Timing (type 1, size 2, bytes [0xA0, 0x55]) followed by
        // Recovery Point (type 6, size 2, bytes [0x80, 0x00]) followed by
        // Content Light Level (type 144, size 4) that should NOT be reached
        // when callback returns false on Recovery Point.
        let nal = vec![
            0x06,
            HXXX_SEI_PIC_TIMING as u8, 2, 0xA0, 0x55,
            HXXX_SEI_RECOVERY_POINT as u8, 2, 0x80, 0x00,
            HXXX_SEI_CONTENT_LIGHT_LEVEL as u8, 4, 0x01, 0x02, 0x03, 0x04,
            0x80,
        ];

        let mut visited_types = Vec::new();
        let mut pic_timing_nibble = 0;
        let mut recovery_frame_cnt = u32::MAX;

        hxxx_parse_sei(&nal, 1, |sei| {
            visited_types.push(sei.i_type);
            match &mut sei.payload {
                HxxxSeiPayload::RawBs(bs) if sei.i_type == HXXX_SEI_PIC_TIMING => {
                    // Read only 4 bits; hxxx_parse_sei must skip the remaining 12 bits.
                    pic_timing_nibble = bs.read(4);
                    true
                }
                HxxxSeiPayload::RawBs(bs) if sei.i_type == HXXX_SEI_RECOVERY_POINT => {
                    recovery_frame_cnt = bs.read_ue();
                    false
                }
                _ => true,
            }
        });

        assert_eq!(visited_types, vec![HXXX_SEI_PIC_TIMING, HXXX_SEI_RECOVERY_POINT]);
        assert_eq!(pic_timing_nibble, 0xA);
        assert_eq!(recovery_frame_cnt, 0);

        // Verify frame packing arrangement helper directly (active + cancel).
        // ue(0) = 1 bit ('1'), cancel=0 ('0'), type=3 (SideBySide, 7 bits: 0000011),
        // quincunx=0 ('0'), intpr=2 (6 bits: 000010 -> b_left_first=false),
        // flipped=1, fields=0, frame0=1 => total 18 bits:
        // 10_0000011_0_000010_101 -> 10000001 10000010 10100000 = [0x81, 0x82, 0xA0]
        let mut bs = Ep3bBitReader::new(&[0x81, 0x82, 0xA0]);
        let fp = parse_frame_packing_arrangement(&mut bs);
        assert_eq!(
            fp,
            HxxxFramePacking {
                packing_type: HxxxFramePackingType::SideBySide,
                b_flipped: true,
                b_left_first: false,
                b_fields: false,
                b_frame0: true,
            }
        );

        // ue(0) = '1', cancel=1 ('1') => 11000000 = [0xC0]
        let mut bs_cancel = Ep3bBitReader::new(&[0xC0]);
        let fp_cancel = parse_frame_packing_arrangement(&mut bs_cancel);
        assert_eq!(fp_cancel.packing_type, HxxxFramePackingType::Cancel);
    }
}
