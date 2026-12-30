//! Pure-Rust port of `videolan/vlc` `modules/packetizer/dts_header.h`
//! (with header parsing and 14-bit/16-bit conversion matching `dts_header.c`).
//!
//! Upstream source: `modules/packetizer/dts_header.h`
//! Copyright (C) 2004-2016 VLC authors and VideoLAN
//! Authors: Gildas Bazin <gbazin@netcourrier.com>, Laurent Aimar
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) or GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream `videolan/vlc` provenance.

use crate::prelude::*;

/// Minimum byte length required to inspect a DTS frame header (`VLC_DTS_HEADER_SIZE`).
pub const VLC_DTS_HEADER_SIZE: usize = 14;

/// Invalid DTS profile sentinel (`PROFILE_DTS_INVALID`).
pub const PROFILE_DTS_INVALID: i32 = -1;
/// Standard DTS Coherent Acoustics core profile (`PROFILE_DTS`).
pub const PROFILE_DTS: i32 = 0;
/// DTS-HD High Resolution / Master Audio profile (`PROFILE_DTS_HD`).
pub const PROFILE_DTS_HD: i32 = 1;
/// DTS Express (LBR) profile (`PROFILE_DTS_EXPRESS`).
pub const PROFILE_DTS_EXPRESS: i32 = 2;

/// Bitfield of physical audio channels (`vlc_channel_mask` from `include/vlc_es.h`).
pub type VlcChannelMask = u16;

// Channel mask constants mirroring `include/vlc_es.h` (`AOUT_CHAN_*` / `AOUT_CHANS_*`).
const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;

const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
const AOUT_CHANS_3_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
const AOUT_CHANS_6_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
const AOUT_CHANS_6_0_BACK: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;

const AOUT_CHANMODE_DUALMONO: u16 = 0x1;

/// DTS bitstream syncword variants (`enum vlc_dts_syncword_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VlcDtsSyncword {
    #[default]
    None = 0,
    CoreBe = 1,
    CoreLe = 2,
    Core14BitsBe = 3,
    Core14BitsLe = 4,
    Substream = 5,
    /// Substreams internal syncs.
    SubstreamLbr = 6,
}

/// C-style alias for [`VlcDtsSyncword`] (`enum vlc_dts_syncword_e`).
pub type vlc_dts_syncword_e = VlcDtsSyncword;

pub const DTS_SYNC_NONE: VlcDtsSyncword = VlcDtsSyncword::None;
pub const DTS_SYNC_CORE_BE: VlcDtsSyncword = VlcDtsSyncword::CoreBe;
pub const DTS_SYNC_CORE_LE: VlcDtsSyncword = VlcDtsSyncword::CoreLe;
pub const DTS_SYNC_CORE_14BITS_BE: VlcDtsSyncword = VlcDtsSyncword::Core14BitsBe;
pub const DTS_SYNC_CORE_14BITS_LE: VlcDtsSyncword = VlcDtsSyncword::Core14BitsLe;
pub const DTS_SYNC_SUBSTREAM: VlcDtsSyncword = VlcDtsSyncword::Substream;
pub const DTS_SYNC_SUBSTREAM_LBR: VlcDtsSyncword = VlcDtsSyncword::SubstreamLbr;

/// Parsed DTS audio frame header (`vlc_dts_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcDtsHeader {
    pub syncword: VlcDtsSyncword,
    pub i_rate: u32,
    pub i_bitrate: u32,
    pub i_frame_size: u32,
    pub i_frame_length: u32,
    pub i_substream_header_size: u32,
    pub i_physical_channels: VlcChannelMask,
    pub i_chan_mode: u16,
}

/// C-style alias for [`VlcDtsHeader`] (`vlc_dts_header_t`).
pub type vlc_dts_header_t = VlcDtsHeader;

impl VlcDtsHeader {
    /// Parses a DTS header from `buffer` and returns a new [`VlcDtsHeader`].
    pub fn parse(buffer: &[u8]) -> VlcResult<Self> {
        let mut header = Self::default();
        header.parse_into(buffer)?;
        Ok(header)
    }

    /// Parses a DTS header from `buffer` into `self`.
    pub fn parse_into(&mut self, buffer: &[u8]) -> VlcResult<()> {
        if buffer.len() < VLC_DTS_HEADER_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "DTS header buffer too short: {} < {}",
                buffer.len(),
                VLC_DTS_HEADER_SIZE
            )));
        }

        let syncword = dts_header_get_syncword(buffer);
        self.syncword = syncword;

        match syncword {
            VlcDtsSyncword::None => Err(VlcError::InvalidArg("missing DTS syncword".to_string())),
            VlcDtsSyncword::CoreLe => {
                let mut conv = [0u8; VLC_DTS_HEADER_SIZE];
                buf_le_to_be(&mut conv, &buffer[..VLC_DTS_HEADER_SIZE]);
                parse_core(self, &conv)
            }
            VlcDtsSyncword::CoreBe => parse_core(self, &buffer[..VLC_DTS_HEADER_SIZE]),
            VlcDtsSyncword::Core14BitsBe | VlcDtsSyncword::Core14BitsLe => {
                let mut conv = [0u8; VLC_DTS_HEADER_SIZE];
                buf_14_to_16(
                    &mut conv,
                    &buffer[..VLC_DTS_HEADER_SIZE],
                    syncword == VlcDtsSyncword::Core14BitsLe,
                    false,
                );
                parse_core(self, &conv)
            }
            VlcDtsSyncword::Substream => parse_substream(self, &buffer[..VLC_DTS_HEADER_SIZE]),
            VlcDtsSyncword::SubstreamLbr => {
                parse_lbr_ext_substream(self, &buffer[..VLC_DTS_HEADER_SIZE])
            }
        }
    }

    /// Returns `true` if `buffer` begins with a valid DTS syncword (`vlc_dts_header_IsSync`).
    pub fn is_sync(buffer: &[u8]) -> bool {
        buffer.len() >= 6 && dts_header_get_syncword(buffer) != VlcDtsSyncword::None
    }

    /// Detects the DTS syncword at the start of `buffer`, if any.
    pub fn detect_syncword(buffer: &[u8]) -> VlcDtsSyncword {
        dts_header_get_syncword(buffer)
    }

    /// Converts a 14-bit packed DTS core stream in `src` into a 16-bit packed
    /// stream in `dst`, returning the number of bytes written (`vlc_dts_header_Convert14b16b`).
    pub fn convert_14b_to_16b(dst: &mut [u8], src: &[u8], out_le: bool) -> VlcResult<usize> {
        let required = src.len() * 14 / 16;
        if src.len() <= VLC_DTS_HEADER_SIZE || required > dst.len() {
            return Err(VlcError::InvalidArg(
                "invalid buffer sizes for 14-to-16 bit DTS conversion".to_string(),
            ));
        }

        let syncword = dts_header_get_syncword(src);
        if syncword != VlcDtsSyncword::Core14BitsBe && syncword != VlcDtsSyncword::Core14BitsLe {
            return Err(VlcError::InvalidArg(
                "source buffer does not start with a 14-bit DTS syncword".to_string(),
            ));
        }

        Ok(buf_14_to_16(
            dst,
            src,
            syncword == VlcDtsSyncword::Core14BitsLe,
            out_le,
        ))
    }
}

/// Parses a DTS header from `buffer` into `header` (`vlc_dts_header_Parse`).
///
/// Returns `0` (`VLC_SUCCESS`) on success or `-1` (`VLC_EGENERIC`) on failure.
pub fn vlc_dts_header_Parse(header: &mut VlcDtsHeader, buffer: &[u8]) -> i32 {
    if header.parse_into(buffer).is_ok() {
        0
    } else {
        -1
    }
}

/// Returns `true` if `buffer` starts with a recognized DTS syncword (`vlc_dts_header_IsSync`).
pub fn vlc_dts_header_IsSync(buffer: &[u8]) -> bool {
    VlcDtsHeader::is_sync(buffer)
}

/// Converts a 14-bit DTS stream in `src` into a 16-bit stream in `dst`
/// (`vlc_dts_header_Convert14b16b`).
///
/// Returns the number of output bytes written, or `-1` on invalid input/output buffers.
pub fn vlc_dts_header_Convert14b16b(dst: &mut [u8], src: &[u8], b_out_le: bool) -> isize {
    match VlcDtsHeader::convert_14b_to_16b(dst, src, b_out_le) {
        Ok(written) => isize::try_from(written).unwrap_or(-1),
        Err(_) => -1,
    }
}

/// Minimal MSB-first bitstream reader matching VLC's `bs_read`/`bs_skip` behavior
/// (zero-padded past end-of-buffer).
struct BitReader<'a> {
    buf: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, bit_pos: 0 }
    }

    fn skip(&mut self, bits: usize) {
        self.bit_pos = self.bit_pos.saturating_add(bits);
    }

    fn read(&mut self, bits: usize) -> u32 {
        debug_assert!(bits <= 32);
        let mut val = 0u32;
        for _ in 0..bits {
            let byte_idx = self.bit_pos >> 3;
            let bit_in_byte = 7 - (self.bit_pos & 7);
            let bit = self
                .buf
                .get(byte_idx)
                .map(|&b| u32::from((b >> bit_in_byte) & 1))
                .unwrap_or(0);
            val = (val << 1) | bit;
            self.bit_pos += 1;
        }
        val
    }

    fn read1(&mut self) -> u8 {
        self.read(1) as u8
    }
}

fn dts_header_get_syncword(buf: &[u8]) -> VlcDtsSyncword {
    if buf.len() < 4 {
        return VlcDtsSyncword::None;
    }
    if buf[..4] == [0x7F, 0xFE, 0x80, 0x01] {
        VlcDtsSyncword::CoreBe
    } else if buf[..4] == [0xFE, 0x7F, 0x01, 0x80] {
        VlcDtsSyncword::CoreLe
    } else if buf[..4] == [0x64, 0x58, 0x20, 0x25] {
        VlcDtsSyncword::Substream
    } else if buf.len() >= 6
        && buf[..4] == [0x1F, 0xFF, 0xE8, 0x00]
        && buf[4] == 0x07
        && (buf[5] & 0xf0) == 0xf0
    {
        VlcDtsSyncword::Core14BitsBe
    } else if buf.len() >= 6
        && buf[..4] == [0xFF, 0x1F, 0x00, 0xE8]
        && (buf[4] & 0xf0) == 0xf0
        && buf[5] == 0x07
    {
        VlcDtsSyncword::Core14BitsLe
    } else if buf[..4] == [0x0A, 0x80, 0x19, 0x21] {
        VlcDtsSyncword::SubstreamLbr
    } else {
        VlcDtsSyncword::None
    }
}

fn buf_le_to_be(out: &mut [u8], inp: &[u8]) {
    let pairs = inp.len().min(out.len()) / 2;
    for i in 0..pairs {
        out[i * 2] = inp[i * 2 + 1];
        out[i * 2 + 1] = inp[i * 2];
    }
}

fn buf_14_to_16(out: &mut [u8], inp: &[u8], in_le: bool, out_le: bool) -> usize {
    let mut cur: u8 = 0;
    let mut bits_out: usize = 0;
    let mut i_out: usize = 0;
    let in_le_off = usize::from(in_le);
    let out_le_off = usize::from(out_le);

    for i in 0..inp.len() {
        let (mut tmp, mut bits_in) = if i % 2 == 1 {
            let Some(&b) = inp.get(i - in_le_off) else {
                break;
            };
            (b, 8usize)
        } else {
            let Some(&b) = inp.get(i + in_le_off) else {
                break;
            };
            (b & 0x3F, 6usize)
        };

        if bits_out < 8 {
            let need = (8 - bits_out).min(bits_in);
            cur = cur.wrapping_shl(need as u32);
            cur |= tmp >> (bits_in - need);
            bits_in -= need;
            tmp &= ((1u16 << bits_in) - 1) as u8;
            bits_out += need;
        }

        if bits_out == 8 {
            let dst_idx = if i_out % 2 == 1 {
                i_out - out_le_off
            } else {
                i_out + out_le_off
            };
            if let Some(slot) = out.get_mut(dst_idx) {
                *slot = cur;
            }
            cur = 0;
            bits_out = 0;
            i_out += 1;
        }

        bits_out += bits_in;
        cur = cur.wrapping_shl(bits_in as u32);
        cur |= tmp;
    }

    i_out
}

fn dca_get_samplerate(sfreq: u8) -> u32 {
    // See ETSI TS 102 114, table 5-5
    const DCA_SAMPLERATES: [u32; 16] = [
        0, 8000, 16000, 32000, 0, 0, 11025, 22050, 44100, 0, 0, 12000, 24000, 48000, 96000, 192000,
    ];
    DCA_SAMPLERATES.get(sfreq as usize).copied().unwrap_or(0)
}

fn dca_get_bitrate(rate: u8) -> u32 {
    // See ETSI TS 102 114, table 5-7
    const DCA_BITRATES: [u32; 32] = [
        32000, 56000, 64000, 96000, 112000, 128000, 192000, 224000, 256000, 320000, 384000, 448000,
        512000, 576000, 640000, 768000, 896000, 1024000, 1152000, 1280000, 1344000, 1408000,
        1411200, 1472000, 1536000, 1920000, 2048000, 3072000, 3840000, 0, 0, 0,
    ];
    DCA_BITRATES.get(rate as usize).copied().unwrap_or(0)
}

fn dca_get_channels(amode: u8, lfe: bool, chan_mode: &mut u16) -> VlcChannelMask {
    let mut physical = match amode {
        0x0 => AOUT_CHANS_MONO,
        0x1 => {
            *chan_mode = AOUT_CHANMODE_DUALMONO;
            AOUT_CHANS_FRONT
        }
        0x2..=0x4 => AOUT_CHANS_FRONT,
        0x5 => AOUT_CHANS_3_0,
        0x6 => AOUT_CHANS_3_0_BACK,
        0x7 => AOUT_CHANS_4_0_BACK,
        0x8 => AOUT_CHANS_4_0,
        0x9 => AOUT_CHANS_5_0,
        0xA | 0xB => AOUT_CHANS_6_0,
        0xC => AOUT_CHANS_6_0_BACK,
        0xD..=0xF => AOUT_CHANS_7_0,
        _ => return 0,
    };
    if lfe {
        physical |= AOUT_CHAN_LFE;
    }
    physical
}

fn dca_get_lbr_channels(mut spkr_activity_mask: u16, chans: &mut VlcChannelMask) -> u8 {
    // ETSI TS 102 114, table 7-10
    const BITMASK: [(VlcChannelMask, u8); 16] = [
        (AOUT_CHAN_CENTER, 1),
        (AOUT_CHANS_FRONT, 2),
        (AOUT_CHANS_MIDDLE, 2),
        (AOUT_CHAN_LFE, 1),
        (AOUT_CHAN_REARCENTER, 1),
        (0, 2),
        (AOUT_CHANS_REAR, 2),
        (0, 1),
        (0, 1),
        (0, 2),
        (AOUT_CHANS_FRONT, 2),
        (AOUT_CHANS_MIDDLE, 2),
        (0, 1),
        (0, 2),
        (0, 1),
        (0, 2),
    ];

    let mut physical = 0u16;
    let mut channels = 0u8;
    let mut i = 0usize;
    while spkr_activity_mask != 0 && i < BITMASK.len() {
        if (spkr_activity_mask & 1) != 0 {
            physical |= BITMASK[i].0;
            channels = channels.saturating_add(BITMASK[i].1);
        }
        spkr_activity_mask >>= 1;
        i += 1;
    }
    *chans = physical;
    channels
}

fn parse_substream(header: &mut VlcDtsHeader, buffer: &[u8]) -> VlcResult<()> {
    let mut s = BitReader::new(buffer);
    s.skip(32 + 8 + 2);
    let header_size_type = s.read1();
    let (ext_ss_header_size, bits4_ex_ss_fsize) = if header_size_type == 0 {
        (s.read(8), s.read(16))
    } else {
        (s.read(12), s.read(20))
    };

    *header = VlcDtsHeader {
        syncword: VlcDtsSyncword::Substream,
        i_substream_header_size: ext_ss_header_size + 1,
        i_frame_size: bits4_ex_ss_fsize + 1,
        ..VlcDtsHeader::default()
    };
    Ok(())
}

fn parse_lbr_ext_substream(header: &mut VlcDtsHeader, buffer: &[u8]) -> VlcResult<()> {
    // See ETSI TS 102 114, table 9-3
    const LBR_SAMPLERATES: [u32; 13] = [
        8000, 16000, 32000, 0, 0, 22050, 44100, 0, 0, 0, 12000, 24000, 48000,
    ];

    let mut s = BitReader::new(buffer);
    s.skip(32);
    let fmt_info_code = s.read(8) as u8;
    if fmt_info_code != 0x02 {
        return Err(VlcError::InvalidArg(
            "unexpected DTS LBR format info code".to_string(),
        ));
    }

    let rate_idx = s.read(8) as usize;
    let Some(&rate) = LBR_SAMPLERATES.get(rate_idx) else {
        return Err(VlcError::InvalidArg(
            "DTS LBR sample rate index out of range".to_string(),
        ));
    };

    header.i_rate = rate;
    header.i_frame_length = if rate < 16000 {
        1024
    } else if rate < 32000 {
        2048
    } else {
        4096
    };

    let spkrmask = s.read(16) as u16;
    dca_get_lbr_channels(spkrmask, &mut header.i_physical_channels);
    s.skip(16 + 8);
    let lbr_bitrate_ms_nybbles = s.read(8);
    s.skip(16);
    let lbr_scaled_bitrate_lsw = s.read(16);
    header.i_bitrate = lbr_scaled_bitrate_lsw | ((lbr_bitrate_ms_nybbles & 0xF0) << 12);
    header.i_frame_size = 0;
    header.i_substream_header_size = 0;
    header.i_chan_mode = 0;
    Ok(())
}

fn parse_core(header: &mut VlcDtsHeader, buffer: &[u8]) -> VlcResult<()> {
    let mut s = BitReader::new(buffer);
    s.skip(32 + 1 + 5 + 1);
    let nblks = s.read(7);
    if nblks < 5 {
        return Err(VlcError::InvalidArg("invalid DTS core nblks".to_string()));
    }
    let fsize = s.read(14);
    if fsize < 95 {
        return Err(VlcError::InvalidArg("invalid DTS core fsize".to_string()));
    }
    let amode = s.read(6) as u8;
    let sfreq = s.read(4) as u8;
    let rate = s.read(5) as u8;
    s.skip(1 + 1 + 1 + 1 + 1 + 3 + 1 + 1);
    let lff = s.read(2) as u8;
    let lfe = lff == 1 || lff == 2;

    header.i_rate = dca_get_samplerate(sfreq);
    header.i_bitrate = dca_get_bitrate(rate);
    header.i_frame_size = fsize + 1;
    if header.syncword == VlcDtsSyncword::Core14BitsLe
        || header.syncword == VlcDtsSyncword::Core14BitsBe
    {
        header.i_frame_size = header.i_frame_size * 16 / 14;
    }
    // See ETSI TS 102 114, table 5-2
    header.i_frame_length = (nblks + 1) * 32;
    header.i_substream_header_size = 0;
    header.i_chan_mode = 0;
    header.i_physical_channels = dca_get_channels(amode, lfe, &mut header.i_chan_mode);

    if header.i_rate == 0
        || header.i_frame_size == 0
        || header.i_frame_length == 0
        || header.i_physical_channels == 0
    {
        return Err(VlcError::InvalidArg(
            "invalid DTS core header parameters".to_string(),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_sync_detection() {
        assert_eq!(VLC_DTS_HEADER_SIZE, 14);
        assert_eq!(PROFILE_DTS_INVALID, -1);
        assert_eq!(PROFILE_DTS, 0);
        assert_eq!(PROFILE_DTS_HD, 1);
        assert_eq!(PROFILE_DTS_EXPRESS, 2);

        assert!(!vlc_dts_header_IsSync(&[0x7F, 0xFE, 0x80, 0x01, 0x00]));
        assert!(vlc_dts_header_IsSync(&[0x7F, 0xFE, 0x80, 0x01, 0x00, 0x00]));
        assert!(vlc_dts_header_IsSync(&[0xFE, 0x7F, 0x01, 0x80, 0x00, 0x00]));
        assert!(vlc_dts_header_IsSync(&[0x64, 0x58, 0x20, 0x25, 0x00, 0x00]));
        assert!(vlc_dts_header_IsSync(&[0x1F, 0xFF, 0xE8, 0x00, 0x07, 0xF1]));
        assert!(vlc_dts_header_IsSync(&[0xFF, 0x1F, 0x00, 0xE8, 0xF2, 0x07]));
        assert!(vlc_dts_header_IsSync(&[0x0A, 0x80, 0x19, 0x21, 0x00, 0x00]));
        assert!(!vlc_dts_header_IsSync(&[0x00; 6]));
    }

    #[test]
    fn parse_core_be_and_le_headers() {
        // Core BE: 48 kHz, 1536 kbps, 5.1 channels, 512 samples/frame, 2013-byte frame.
        let core_be: [u8; VLC_DTS_HEADER_SIZE] = [
            0x7F, 0xFE, 0x80, 0x01, 0xFC, 0x3C, 0x7D, 0xC2, 0x77, 0x00, 0x04, 0x00, 0x00, 0x00,
        ];
        let mut hdr = VlcDtsHeader::default();
        assert_eq!(vlc_dts_header_Parse(&mut hdr, &core_be), 0);
        assert_eq!(hdr.syncword, DTS_SYNC_CORE_BE);
        assert_eq!(hdr.i_rate, 48_000);
        assert_eq!(hdr.i_bitrate, 1_536_000);
        assert_eq!(hdr.i_frame_size, 2013);
        assert_eq!(hdr.i_frame_length, 512);
        assert_eq!(
            hdr.i_physical_channels,
            AOUT_CHANS_5_0 | AOUT_CHAN_LFE
        );
        assert_eq!(hdr.i_chan_mode, 0);

        let mut core_le = [0u8; VLC_DTS_HEADER_SIZE];
        for i in 0..(VLC_DTS_HEADER_SIZE / 2) {
            core_le[i * 2] = core_be[i * 2 + 1];
            core_le[i * 2 + 1] = core_be[i * 2];
        }
        let parsed_le = VlcDtsHeader::parse(&core_le).expect("LE core header should parse");
        assert_eq!(parsed_le.syncword, DTS_SYNC_CORE_LE);
        assert_eq!(parsed_le.i_rate, 48_000);
        assert_eq!(parsed_le.i_bitrate, 1_536_000);
        assert_eq!(parsed_le.i_frame_size, 2013);
        assert_eq!(parsed_le.i_frame_length, 512);
    }

    #[test]
    fn parse_substream_and_lbr_headers() {
        let substream: [u8; VLC_DTS_HEADER_SIZE] = [
            0x64, 0x58, 0x20, 0x25, 0x00, 0x43, 0xE0, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        let hdr = VlcDtsHeader::parse(&substream).expect("substream header should parse");
        assert_eq!(hdr.syncword, DTS_SYNC_SUBSTREAM);
        assert_eq!(hdr.i_substream_header_size, 32);
        assert_eq!(hdr.i_frame_size, 1025);

        let mut lbr = [0u8; VLC_DTS_HEADER_SIZE];
        lbr[..4].copy_from_slice(&[0x0A, 0x80, 0x19, 0x21]);
        lbr[4] = 0x02; // LBR_HDRCODE_DECODERINIT
        lbr[5] = 12; // 48000 Hz
        lbr[6] = 0x00;
        lbr[7] = 0x03; // Center + Front L/R
        let lbr_hdr = VlcDtsHeader::parse(&lbr).expect("LBR header should parse");
        assert_eq!(lbr_hdr.syncword, DTS_SYNC_SUBSTREAM_LBR);
        assert_eq!(lbr_hdr.i_rate, 48_000);
        assert_eq!(lbr_hdr.i_frame_length, 4096);
        assert_eq!(lbr_hdr.i_physical_channels, AOUT_CHANS_3_0);
    }

    #[test]
    fn convert_14bit_to_16bit_be_and_le() {
        let src14: [u8; 16] = [
            0x1F, 0xFF, 0xE8, 0x00, 0x07, 0xF0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00,
        ];
        let mut dst_be = [0u8; 14];
        let written_be = vlc_dts_header_Convert14b16b(&mut dst_be, &src14, false);
        assert_eq!(written_be, 14);
        assert_eq!(&dst_be[..5], &[0x7F, 0xFE, 0x80, 0x01, 0xFC]);

        let mut dst_le = [0u8; 14];
        let written_le = vlc_dts_header_Convert14b16b(&mut dst_le, &src14, true);
        assert_eq!(written_le, 14);
        assert_eq!(&dst_le[..4], &[0xFE, 0x7F, 0x01, 0x80]);

        // Reject short source, small destination, and non-14-bit syncword.
        assert_eq!(vlc_dts_header_Convert14b16b(&mut dst_be, &src14[..14], false), -1);
        assert_eq!(vlc_dts_header_Convert14b16b(&mut dst_be[..10], &src14, false), -1);
        assert_eq!(vlc_dts_header_Convert14b16b(&mut dst_be, &[0x7F; 16], false), -1);
    }
}
