//! Pure-Rust port of `videolan/vlc` `modules/packetizer/hxxx_sei.h`
//! (and its associated `hxxx_sei.c` / `hxxx_ep3b.h` / `hxxx_nal.h` SEI parsing logic).
//!
//! Copyright (C) 2001-2016 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`). See the upstream `videolan/vlc` source at
//! `modules/packetizer/hxxx_sei.h` for full license and provenance details.

use crate::prelude::*;

/// Picture timing SEI payload type (`HXXX_SEI_PIC_TIMING`).
pub const HXXX_SEI_PIC_TIMING: u32 = 1;
/// ITU-T T.35 user data registered SEI payload type (`HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35`).
pub const HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35: u32 = 4;
/// Recovery point SEI payload type (`HXXX_SEI_RECOVERY_POINT`).
pub const HXXX_SEI_RECOVERY_POINT: u32 = 6;
/// Frame packing arrangement SEI payload type (`HXXX_SEI_FRAME_PACKING_ARRANGEMENT`).
pub const HXXX_SEI_FRAME_PACKING_ARRANGEMENT: u32 = 45;
/// Mastering display colour volume (SMPTE ST 2086) SEI payload type
/// (`HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME`).
pub const HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME: u32 = 137;
/// Content light level (CTA-861.3) SEI payload type (`HXXX_SEI_CONTENT_LIGHT_LEVEL`).
pub const HXXX_SEI_CONTENT_LIGHT_LEVEL: u32 = 144;

/// SEI payload types defined in H.264 / H.265 Annex D (`enum hxxx_sei_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum HxxxSeiType {
    PicTiming = HXXX_SEI_PIC_TIMING,
    UserDataRegisteredItuTT35 = HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35,
    RecoveryPoint = HXXX_SEI_RECOVERY_POINT,
    FramePackingArrangement = HXXX_SEI_FRAME_PACKING_ARRANGEMENT,
    MasteringDisplayColourVolume = HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME,
    ContentLightLevel = HXXX_SEI_CONTENT_LIGHT_LEVEL,
}

impl HxxxSeiType {
    /// Converts a raw `payloadType` integer to a known `HxxxSeiType`.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            HXXX_SEI_PIC_TIMING => Some(Self::PicTiming),
            HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35 => Some(Self::UserDataRegisteredItuTT35),
            HXXX_SEI_RECOVERY_POINT => Some(Self::RecoveryPoint),
            HXXX_SEI_FRAME_PACKING_ARRANGEMENT => Some(Self::FramePackingArrangement),
            HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME => Some(Self::MasteringDisplayColourVolume),
            HXXX_SEI_CONTENT_LIGHT_LEVEL => Some(Self::ContentLightLevel),
            _ => None,
        }
    }
}

impl TryFrom<u32> for HxxxSeiType {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::from_raw(value)
            .ok_or_else(|| VlcError::Unsupported(format!("unknown H.264/H.265 SEI type {value}")))
    }
}

/// ITU-T T.35 payload sub-type (`enum hxxx_sei_t35_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum HxxxSeiT35Type {
    #[default]
    Cc = 0,
}

/// Frame packing cancellation sentinel (`FRAME_PACKING_CANCEL`).
pub const FRAME_PACKING_CANCEL: i32 = -1;
/// Checkerboard interleaved frame packing (`FRAME_PACKING_INTERLEAVED_CHECKERBOARD`).
pub const FRAME_PACKING_INTERLEAVED_CHECKERBOARD: i32 = 0;
/// Column-interleaved frame packing (`FRAME_PACKING_INTERLEAVED_COLUMN`).
pub const FRAME_PACKING_INTERLEAVED_COLUMN: i32 = 1;
/// Row-interleaved frame packing (`FRAME_PACKING_INTERLEAVED_ROW`).
pub const FRAME_PACKING_INTERLEAVED_ROW: i32 = 2;
/// Side-by-side frame packing (`FRAME_PACKING_SIDE_BY_SIDE`).
pub const FRAME_PACKING_SIDE_BY_SIDE: i32 = 3;
/// Top-bottom frame packing (`FRAME_PACKING_TOP_BOTTOM`).
pub const FRAME_PACKING_TOP_BOTTOM: i32 = 4;
/// Temporal interleaving frame packing (`FRAME_PACKING_TEMPORAL`).
pub const FRAME_PACKING_TEMPORAL: i32 = 5;
/// 2D non-packed frame (`FRAME_PACKING_NONE_2D`).
pub const FRAME_PACKING_NONE_2D: i32 = 6;
/// Tiled frame packing (`FRAME_PACKING_TILED`).
pub const FRAME_PACKING_TILED: i32 = 7;

/// Frame packing arrangement types (`frame_packing.type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum HxxxSeiFramePackingType {
    Cancel = FRAME_PACKING_CANCEL,
    InterleavedCheckerboard = FRAME_PACKING_INTERLEAVED_CHECKERBOARD,
    InterleavedColumn = FRAME_PACKING_INTERLEAVED_COLUMN,
    InterleavedRow = FRAME_PACKING_INTERLEAVED_ROW,
    SideBySide = FRAME_PACKING_SIDE_BY_SIDE,
    TopBottom = FRAME_PACKING_TOP_BOTTOM,
    Temporal = FRAME_PACKING_TEMPORAL,
    None2d = FRAME_PACKING_NONE_2D,
    Tiled = FRAME_PACKING_TILED,
}

impl HxxxSeiFramePackingType {
    /// Converts a raw frame packing arrangement integer to `HxxxSeiFramePackingType`.
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            FRAME_PACKING_CANCEL => Some(Self::Cancel),
            FRAME_PACKING_INTERLEAVED_CHECKERBOARD => Some(Self::InterleavedCheckerboard),
            FRAME_PACKING_INTERLEAVED_COLUMN => Some(Self::InterleavedColumn),
            FRAME_PACKING_INTERLEAVED_ROW => Some(Self::InterleavedRow),
            FRAME_PACKING_SIDE_BY_SIDE => Some(Self::SideBySide),
            FRAME_PACKING_TOP_BOTTOM => Some(Self::TopBottom),
            FRAME_PACKING_TEMPORAL => Some(Self::Temporal),
            FRAME_PACKING_NONE_2D => Some(Self::None2d),
            FRAME_PACKING_TILED => Some(Self::Tiled),
            _ => None,
        }
    }
}

impl TryFrom<i32> for HxxxSeiFramePackingType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::Unsupported(format!("unknown frame packing arrangement type {value}"))
        })
    }
}

/// Registered ITU-T T.35 user data payload (`hxxx_sei_data_t::itu_t35`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct HxxxSeiItuT35<'a> {
    pub t35_type: HxxxSeiT35Type,
    pub cc_data: &'a [u8],
}

/// Frame packing arrangement payload (`hxxx_sei_data_t::frame_packing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct HxxxSeiFramePacking {
    pub packing_type: HxxxSeiFramePackingType,
    pub flipped: bool,
    pub left_first: bool,
    pub fields: bool,
    pub frame0: bool,
}

/// Mastering display colour volume payload (`hxxx_sei_data_t::colour_volume`, SMPTE ST 2086).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxxxSeiColourVolume {
    /// Display primaries in order G, B, R as `(x, y)` pairs.
    pub primaries: [u16; 6],
    /// White point `(x, y)`.
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// Content light level payload (`hxxx_sei_data_t::content_light_lvl`, CTA-861.3).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxxxSeiContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Safe bitstream reader interface exposed to SEI callbacks for raw payloads
/// (such as `HXXX_SEI_PIC_TIMING` and `HXXX_SEI_RECOVERY_POINT`).
pub trait SeiBitReader {
    /// Reads up to 32 bits MSB-first; sets `error()` on EOF or invalid count.
    fn read_bits(&mut self, count: u8) -> u32;
    /// Reads a single bit as `bool`.
    fn read_bit(&mut self) -> bool;
    /// Reads an unsigned Exp-Golomb coded syntax element `ue(v)`.
    fn read_ue(&mut self) -> u32;
    /// Skips `count` bits.
    fn skip_bits(&mut self, count: usize);
    /// Returns the number of RBSP bits consumed so far.
    fn pos_bits(&self) -> usize;
    /// Returns `true` when aligned on a byte boundary.
    fn aligned(&self) -> bool;
    /// Returns `true` when no more bits remain.
    fn eof(&self) -> bool;
    /// Returns `true` if a read or skip exceeded the available bitstream.
    fn error(&self) -> bool;
}

/// Safe RBSP bitstream reader that strips H.264/H.265 emulation prevention
/// three-byte sequences (`0x00 0x00 0x03`) on the fly.
#[derive(Debug, Clone)]
pub struct HxxxSeiBitReader<'a> {
    data: &'a [u8],
    byte_idx: usize,
    zeros: u8,
    cur_byte: u8,
    bits_left: u8,
    bit_pos: usize,
    error: bool,
}

impl<'a> HxxxSeiBitReader<'a> {
    /// Creates a new EP3B-stripping bitstream reader over raw NAL payload bytes.
    pub const fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_idx: 0,
            zeros: 0,
            cur_byte: 0,
            bits_left: 0,
            bit_pos: 0,
            error: false,
        }
    }

    fn next_rbsp_byte(&mut self) -> Option<u8> {
        while self.byte_idx < self.data.len() {
            let b = self.data[self.byte_idx];
            self.byte_idx += 1;

            if self.zeros >= 2 && b == 0x03 && self.byte_idx < self.data.len() {
                self.zeros = 0;
                continue;
            }

            self.zeros = if b == 0x00 {
                self.zeros.saturating_add(1).min(2)
            } else {
                0
            };
            return Some(b);
        }
        None
    }
}

impl SeiBitReader for HxxxSeiBitReader<'_> {
    fn read_bits(&mut self, count: u8) -> u32 {
        if count == 0 {
            return 0;
        }
        if count > 32 {
            self.error = true;
            return 0;
        }

        let mut remaining = count;
        let mut value = 0u32;

        while remaining > 0 {
            if self.bits_left == 0 {
                let Some(next) = self.next_rbsp_byte() else {
                    self.error = true;
                    return 0;
                };
                self.cur_byte = next;
                self.bits_left = 8;
            }

            let take = remaining.min(self.bits_left);
            let shift = self.bits_left - take;
            let mask = ((1u16 << take) - 1) as u8;
            let bits = ((self.cur_byte >> shift) & mask) as u32;
            value = (value << take) | bits;
            self.bits_left -= take;
            self.bit_pos += take as usize;
            remaining -= take;
        }

        value
    }

    fn read_bit(&mut self) -> bool {
        self.read_bits(1) != 0
    }

    fn read_ue(&mut self) -> u32 {
        let mut leading_zeros = 0u8;
        while !self.read_bit() {
            if self.error {
                return 0;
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
        let suffix = self.read_bits(leading_zeros);
        if self.error {
            return 0;
        }
        ((1u32 << leading_zeros) - 1).wrapping_add(suffix)
    }

    fn skip_bits(&mut self, mut count: usize) {
        if count <= self.bits_left as usize {
            self.bits_left -= count as u8;
            self.bit_pos += count;
            return;
        }

        count -= self.bits_left as usize;
        self.bit_pos += self.bits_left as usize;
        self.bits_left = 0;

        while count >= 8 {
            if self.next_rbsp_byte().is_none() {
                self.error = true;
                return;
            }
            self.bit_pos += 8;
            count -= 8;
        }

        if count > 0 {
            let _ = self.read_bits(count as u8);
        }
    }

    fn pos_bits(&self) -> usize {
        self.bit_pos
    }

    fn aligned(&self) -> bool {
        self.bits_left == 0 || self.bits_left == 8
    }

    fn eof(&self) -> bool {
        self.bits_left == 0 && self.byte_idx >= self.data.len()
    }

    fn error(&self) -> bool {
        self.error
    }
}

/// Decoded payload variant for [`HxxxSeiData`] (safe equivalent of the C `union`).
pub enum HxxxSeiPayload<'a> {
    /// Raw bitstream reader for common/caller-decoded SEI payloads (`PicTiming`, `RecoveryPoint`).
    RawBs(&'a mut dyn SeiBitReader),
    /// Registered ITU-T T.35 user data (closed captions).
    ItuT35(HxxxSeiItuT35<'a>),
    /// Frame packing arrangement parameters.
    FramePacking(HxxxSeiFramePacking),
    /// Mastering display colour volume (SMPTE ST 2086).
    ColourVolume(HxxxSeiColourVolume),
    /// Content light level (CTA-861.3).
    ContentLightLevel(HxxxSeiContentLightLevel),
}

/// Parsed SEI message passed to the `hxxx_parse_sei` callback (`hxxx_sei_data_t`).
pub struct HxxxSeiData<'a> {
    pub sei_type: u32,
    pub payload: HxxxSeiPayload<'a>,
}

/// Strips a leading Annex B start code (`[00] 00 00 01`) from `buf`.
///
/// Mirrors `hxxx_strip_AnnexB_startcode` from `hxxx_nal.h`.
pub fn hxxx_strip_annex_b_startcode(buf: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    let mut idx = 0usize;

    while idx < buf.len() && buf[idx] <= 1 {
        let is_zero = u32::from(buf[idx] == 0);
        bitflow = (bitflow << 1) | is_zero;
        idx += 1;
        if (bitflow & 0x01) == 0 {
            if (bitflow & 0x06) == 0x06 {
                return Some(&buf[idx..]);
            }
            return None;
        }
    }
    None
}

/// Parses an Annex B SEI NAL unit after stripping its leading start code
/// (`HxxxParse_AnnexB_SEI`).
pub fn hxxx_parse_annex_b_sei<F>(buf: &[u8], header_len: u8, callback: F)
where
    F: FnMut(&mut HxxxSeiData<'_>) -> bool,
{
    if let Some(nal) = hxxx_strip_annex_b_startcode(buf) {
        hxxx_parse_sei(nal, header_len, callback);
    }
}

/// Parses one or more SEI messages from a NAL unit buffer (`HxxxParseSEI`).
///
/// `header_len` is the NAL unit header size in bytes (1 for AVC, 2 for HEVC).
/// Parsing continues while `callback` returns `true` and aligned SEI messages remain.
pub fn hxxx_parse_sei<F>(buf: &[u8], header_len: u8, mut callback: F)
where
    F: FnMut(&mut HxxxSeiData<'_>) -> bool,
{
    let header_len = header_len as usize;
    if buf.len() <= header_len {
        return;
    }

    let mut bs = HxxxSeiBitReader::new(&buf[header_len..]);
    let mut keep_going = true;

    while !bs.eof() && bs.aligned() && keep_going {
        let mut sei_type: u32 = 0;
        while !bs.eof() {
            let byte = bs.read_bits(8) as u8;
            sei_type = sei_type.saturating_add(u32::from(byte));
            if byte != 0xff {
                break;
            }
        }
        if bs.error() {
            return;
        }

        let mut sei_size: u32 = 0;
        while !bs.eof() {
            let byte = bs.read_bits(8) as u8;
            sei_size = sei_size.saturating_add(u32::from(byte));
            if byte != 0xff {
                break;
            }
        }
        if bs.error() {
            return;
        }
        if bs.eof() {
            break;
        }

        let start_bit_pos = bs.pos_bits();

        match sei_type {
            HXXX_SEI_PIC_TIMING | HXXX_SEI_RECOVERY_POINT => {
                let mut data = HxxxSeiData {
                    sei_type,
                    payload: HxxxSeiPayload::RawBs(&mut bs),
                };
                keep_going = callback(&mut data);
            }
            HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35 => {
                let cap = (sei_size as usize).min(buf.len());
                let mut t35 = Vec::with_capacity(cap);
                for _ in 0..sei_size {
                    if bs.eof() {
                        break;
                    }
                    t35.push(bs.read_bits(8) as u8);
                }
                if !bs.error() && t35.len() > 4 && t35[0] == 0xb5 {
                    if t35[1] == 0x00 && t35[2] == 0x31 && t35.len() > 7 {
                        let fourcc = VlcFourcc::from_bytes([t35[3], t35[4], t35[5], t35[6]]);
                        if fourcc == VlcFourcc::from_bytes(*b"GA94") && t35[7] == 0x03 {
                            let mut data = HxxxSeiData {
                                sei_type,
                                payload: HxxxSeiPayload::ItuT35(HxxxSeiItuT35 {
                                    t35_type: HxxxSeiT35Type::Cc,
                                    cc_data: &t35[8..],
                                }),
                            };
                            keep_going = callback(&mut data);
                        }
                    } else if t35[1] == 0x00 && t35[2] == 0x2f && t35[3] == 0x03 && t35.len() > 5
                    {
                        let mut data = HxxxSeiData {
                            sei_type,
                            payload: HxxxSeiPayload::ItuT35(HxxxSeiItuT35 {
                                t35_type: HxxxSeiT35Type::Cc,
                                cc_data: &t35[5..],
                            }),
                        };
                        keep_going = callback(&mut data);
                    }
                }
            }
            HXXX_SEI_FRAME_PACKING_ARRANGEMENT => {
                let _id = bs.read_ue();
                let fp = if bs.read_bit() {
                    Some(HxxxSeiFramePacking {
                        packing_type: HxxxSeiFramePackingType::Cancel,
                        flipped: false,
                        left_first: false,
                        fields: false,
                        frame0: false,
                    })
                } else {
                    let raw_type = bs.read_bits(7) as i32;
                    bs.skip_bits(1);
                    let left_first = bs.read_bits(6) != 2;
                    let flipped = bs.read_bit();
                    let fields = bs.read_bit();
                    let frame0 = bs.read_bit();
                    HxxxSeiFramePackingType::from_raw(raw_type).map(|packing_type| {
                        HxxxSeiFramePacking {
                            packing_type,
                            flipped,
                            left_first,
                            fields,
                            frame0,
                        }
                    })
                };
                if !bs.error() {
                    if let Some(frame_packing) = fp {
                        let mut data = HxxxSeiData {
                            sei_type,
                            payload: HxxxSeiPayload::FramePacking(frame_packing),
                        };
                        keep_going = callback(&mut data);
                    }
                }
            }
            HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME => {
                let mut primaries = [0u16; 6];
                for p in &mut primaries {
                    *p = bs.read_bits(16) as u16;
                }
                let mut white_point = [0u16; 2];
                for w in &mut white_point {
                    *w = bs.read_bits(16) as u16;
                }
                let max_luminance = bs.read_bits(32);
                let min_luminance = bs.read_bits(32);
                if !bs.error() {
                    let mut data = HxxxSeiData {
                        sei_type,
                        payload: HxxxSeiPayload::ColourVolume(HxxxSeiColourVolume {
                            primaries,
                            white_point,
                            max_luminance,
                            min_luminance,
                        }),
                    };
                    keep_going = callback(&mut data);
                }
            }
            HXXX_SEI_CONTENT_LIGHT_LEVEL => {
                let max_cll = bs.read_bits(16) as u16;
                let max_fall = bs.read_bits(16) as u16;
                if !bs.error() {
                    let mut data = HxxxSeiData {
                        sei_type,
                        payload: HxxxSeiPayload::ContentLightLevel(HxxxSeiContentLightLevel {
                            max_cll,
                            max_fall,
                        }),
                    };
                    keep_going = callback(&mut data);
                }
            }
            _ => {}
        }

        let end_bit_pos = bs.pos_bits();
        let consumed_bits = end_bit_pos.saturating_sub(start_bit_pos);
        let payload_bits = (sei_size as usize).saturating_mul(8);
        if consumed_bits > payload_bits {
            break;
        }
        bs.skip_bits(payload_bits - consumed_bits);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sei_constants_and_enums_match_upstream() {
        assert_eq!(HXXX_SEI_PIC_TIMING, 1);
        assert_eq!(HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35, 4);
        assert_eq!(HXXX_SEI_RECOVERY_POINT, 6);
        assert_eq!(HXXX_SEI_FRAME_PACKING_ARRANGEMENT, 45);
        assert_eq!(HXXX_SEI_MASTERING_DISPLAY_COLOUR_VOLUME, 137);
        assert_eq!(HXXX_SEI_CONTENT_LIGHT_LEVEL, 144);

        assert_eq!(HxxxSeiType::try_from(137), Ok(HxxxSeiType::MasteringDisplayColourVolume));
        assert!(HxxxSeiType::try_from(999).is_err());

        assert_eq!(HxxxSeiFramePackingType::Cancel as i32, -1);
        assert_eq!(HxxxSeiFramePackingType::SideBySide as i32, 3);
        assert_eq!(HxxxSeiFramePackingType::Tiled as i32, 7);
        assert_eq!(
            HxxxSeiFramePackingType::try_from(-1),
            Ok(HxxxSeiFramePackingType::Cancel)
        );
        assert!(HxxxSeiFramePackingType::try_from(8).is_err());
        assert_eq!(HxxxSeiT35Type::default(), HxxxSeiT35Type::Cc);
    }

    #[test]
    fn parse_annex_b_hdr_mastering_and_cll_with_ep3b() {
        // Annex B 4-byte start code + 2-byte HEVC NAL header (0x4e, 0x01)
        let mut nal = vec![0x00, 0x00, 0x00, 0x01, 0x4e, 0x01];
        // SEI 1: Mastering Display Colour Volume (type = 137, size = 24)
        nal.extend_from_slice(&[137, 24]);
        // Primaries G(x,y), B(x,y), R(x,y) + white point (x,y): include 0x00 0x00 0x03 0x01 EP3B
        nal.extend_from_slice(&[
            0x33, 0xc2, // G.x = 13250
            0x86, 0xc4, // G.y = 34500
            0x1d, 0x4c, // B.x = 7500
            0x0b, 0xb8, // B.y = 3000
            0x84, 0xd0, // R.x = 34000
            0x3e, 0x80, // R.y = 16000
            0x3d, 0x13, // W.x = 15635
            0x40, 0x42, // W.y = 16450
            0x00, 0x98, 0x96, 0x80, // max_luminance = 10_000_000 (1000 nits)
            0x00, 0x00, 0x03, 0x00, 0x32, // EP3B -> min_luminance = 0x00000032 = 50 (0.005 nits)
        ]);
        // SEI 2: Content Light Level (type = 144, size = 4)
        nal.extend_from_slice(&[144, 4, 0x03, 0xe8, 0x01, 0x90]); // MaxCLL=1000, MaxFALL=400
        // RBSP trailing bits
        nal.push(0x80);

        let mut got_colour = None;
        let mut got_cll = None;

        hxxx_parse_annex_b_sei(&nal, 2, |data| {
            match data.payload {
                HxxxSeiPayload::ColourVolume(cv) => got_colour = Some(cv),
                HxxxSeiPayload::ContentLightLevel(cll) => got_cll = Some(cll),
                _ => {}
            }
            true
        });

        assert_eq!(
            got_colour,
            Some(HxxxSeiColourVolume {
                primaries: [13250, 34500, 7500, 3000, 34000, 16000],
                white_point: [15635, 16450],
                max_luminance: 10_000_000,
                min_luminance: 50,
            })
        );
        assert_eq!(
            got_cll,
            Some(HxxxSeiContentLightLevel {
                max_cll: 1000,
                max_fall: 400,
            })
        );
    }

    #[test]
    fn parse_itu_t35_atsc_and_directv_cc() {
        // 1-byte AVC SEI NAL header (0x06)
        let mut nal = vec![0x06];
        // Unknown SEI (type = 0, size = 2) to verify skipping
        nal.extend_from_slice(&[0, 2, 0xaa, 0xbb]);
        // ATSC / GA94 T.35 SEI (type = 4, size = 11)
        nal.extend_from_slice(&[4, 11, 0xb5, 0x00, 0x31, b'G', b'A', b'9', b'4', 0x03, 0x41, 0x42, 0xff]);
        // DirecTV T.35 SEI (type = 4, size = 7)
        nal.extend_from_slice(&[4, 7, 0xb5, 0x00, 0x2f, 0x03, 0xff, 0x10, 0x20]);
        nal.push(0x80);

        let mut cc_packets: Vec<Vec<u8>> = Vec::new();
        hxxx_parse_sei(&nal, 1, |data| {
            if let HxxxSeiPayload::ItuT35(t35) = data.payload {
                assert_eq!(t35.t35_type, HxxxSeiT35Type::Cc);
                cc_packets.push(t35.cc_data.to_vec());
            }
            true
        });

        assert_eq!(cc_packets, vec![vec![0x41, 0x42, 0xff], vec![0x10, 0x20]]);
    }

    #[test]
    fn parse_raw_bs_advances_and_frame_packing_decodes() {
        // AVC SEI NAL: PicTiming (type=1, size=2) followed by FramePacking (type=45, size=3)
        // PicTiming bytes: [0xAB, 0xCD] (callback reads only 4 bits; parser skips remaining 12)
        // FramePacking:
        //   ue(0) => 1 bit ('1')
        //   cancel=0 => 1 bit ('0')
        //   type=SideBySide(3) => 7 bits ('0000011')
        //   quincunx=0 => 1 bit ('0')
        //   interpretation=2 => 6 bits ('000010') -> left_first = false
        //   flipped=1, fields=0, frame0=1 => 3 bits ('101')
        //   pad to 24 bits: 1_0_0000011_0_000010_101_00000 = 0b1000_0001_1000_0010_1010_0000
        //                 = [0x81, 0x82, 0xA0]
        let nal = [
            0x06, // AVC NAL header
            1, 2, 0xAB, 0xCD, // PicTiming
            45, 3, 0x81, 0x82, 0xA0, // FramePacking
            6, 1, 0x00, // RecoveryPoint (stopped early after FramePacking if desired)
            0x80,
        ];

        let mut seen_types = Vec::new();
        let mut pic_nibble = None;
        let mut fp_seen = None;

        hxxx_parse_sei(&nal, 1, |data| {
            seen_types.push(data.sei_type);
            match &mut data.payload {
                HxxxSeiPayload::RawBs(bs) if data.sei_type == HXXX_SEI_PIC_TIMING => {
                    pic_nibble = Some(bs.read_bits(4));
                    true
                }
                HxxxSeiPayload::FramePacking(fp) => {
                    fp_seen = Some(*fp);
                    false // Stop before RecoveryPoint
                }
                _ => true,
            }
        });

        assert_eq!(seen_types, vec![HXXX_SEI_PIC_TIMING, HXXX_SEI_FRAME_PACKING_ARRANGEMENT]);
        assert_eq!(pic_nibble, Some(0xA));
        assert_eq!(
            fp_seen,
            Some(HxxxSeiFramePacking {
                packing_type: HxxxSeiFramePackingType::SideBySide,
                flipped: true,
                left_first: false,
                fields: false,
                frame0: true,
            })
        );
    }
}
