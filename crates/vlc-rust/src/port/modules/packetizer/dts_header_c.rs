//! Pure-Rust port of `videolan/vlc` `modules/packetizer/dts_header.c` (and `dts_header.h`).
//!
//! Original VLC header:
//! Copyright (C) 2004-2009 VLC authors and VideoLAN
//! Authors: Gildas Bazin <gbazin@netcourrier.com>, Laurent Aimar
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::{VlcError, VlcResult};

/// Size in bytes required to parse a DTS frame header (`VLC_DTS_HEADER_SIZE`).
pub const VLC_DTS_HEADER_SIZE: usize = 14;

/// DTS profile constants from `dts_header.h`.
pub const PROFILE_DTS_INVALID: i32 = -1;
pub const PROFILE_DTS: i32 = 0;
pub const PROFILE_DTS_HD: i32 = 1;
pub const PROFILE_DTS_EXPRESS: i32 = 2;

/// Audio channel bitmask type (`vlc_channel_mask` in `include/vlc_es.h`).
pub type VlcChannelMask = u16;

/// Channel position flags from `include/vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_CENTER: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_6_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_6_0_BACK: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;

/// Dual-mono channel mode flag from `include/vlc_es.h`.
pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;

/// DTS syncword kind (`enum vlc_dts_syncword_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDtsSyncword {
    #[default]
    None = 0,
    CoreBe,
    CoreLe,
    Core14BitsBe,
    Core14BitsLe,
    Substream,
    SubstreamLbr,
}

/// Parsed DTS audio header (`vlc_dts_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

impl VlcDtsHeader {
    /// Parses a DTS header from `buffer` (requires at least `VLC_DTS_HEADER_SIZE` bytes).
    pub fn parse(buffer: &[u8]) -> VlcResult<Self> {
        let mut header = Self::default();
        vlc_dts_header_parse(&mut header, buffer)?;
        Ok(header)
    }
}

/// Minimal MSB-first bitstream reader matching VLC's `bs_t` behavior in `include/vlc_bits.h`.
struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bits_left: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bits_left: 0,
        }
    }

    fn refill(&mut self) -> bool {
        if self.bits_left == 0 {
            if self.byte_pos >= self.data.len() {
                return false;
            }
            self.bits_left = 8;
        }
        true
    }

    fn advance_byte(&mut self) {
        self.byte_pos = self.byte_pos.saturating_add(1);
        self.bits_left = 0;
    }

    fn skip(&mut self, mut count: usize) {
        while count > 0 {
            if !self.refill() {
                return;
            }
            let avail = self.bits_left as usize;
            if count >= avail {
                count -= avail;
                self.advance_byte();
            } else {
                self.bits_left -= count as u8;
                count = 0;
            }
        }
    }

    fn read1(&mut self) -> u32 {
        if !self.refill() {
            return 0;
        }
        self.bits_left -= 1;
        let bit = (self.data[self.byte_pos] >> self.bits_left) & 0x01;
        if self.bits_left == 0 {
            self.advance_byte();
        }
        bit as u32
    }

    fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0usize;
        if count > 32 {
            drop_bits = (count - 32) as usize;
            count = 32;
        }

        let mut result: u32 = 0;
        while count > 0 {
            if !self.refill() {
                break;
            }
            let cur_byte = self.data[self.byte_pos];
            if self.bits_left > count {
                let mask = (1u32 << count) - 1;
                let shr = self.bits_left - count;
                result |= ((cur_byte >> shr) as u32) & mask;
                self.bits_left -= count;
                count = 0;
            } else {
                let mask = (1u32 << self.bits_left) - 1;
                let shl = count - self.bits_left;
                if shl >= 32 {
                    result = 0;
                } else {
                    result |= ((cur_byte as u32) & mask) << shl;
                }
                count -= self.bits_left;
                self.advance_byte();
            }
        }

        if drop_bits > 0 {
            self.skip(drop_bits);
        }
        result
    }
}

fn buf_le_to_be(out: &mut [u8], input: &[u8]) {
    let pairs = input.len().min(out.len()) / 2;
    for i in 0..pairs {
        out[i * 2] = input[i * 2 + 1];
        out[i * 2 + 1] = input[i * 2];
    }
}

fn buf_14_to_16(out: &mut [u8], input: &[u8], in_le: bool, out_le: bool) -> usize {
    let le = usize::from(in_le);
    let out_le_off = usize::from(out_le);

    let mut cur: u8 = 0;
    let mut bits_out: u8 = 0;
    let mut i_out: usize = 0;

    for i in 0..input.len() {
        let in_idx = if i % 2 != 0 { i - le } else { i + le };
        let Some(&raw) = input.get(in_idx) else {
            break;
        };

        let (mut tmp, mut bits_in): (u8, u8) = if i % 2 != 0 {
            (raw, 8)
        } else {
            (raw & 0x3F, 6)
        };

        if bits_out < 8 {
            let need = (8 - bits_out).min(bits_in);
            cur = ((cur as u16) << need) as u8;
            cur |= tmp >> (bits_in - need);
            bits_in -= need;
            tmp &= ((1u16 << bits_in) - 1) as u8;
            bits_out += need;
        }

        if bits_out == 8 {
            let out_idx = if i_out % 2 != 0 {
                i_out - out_le_off
            } else {
                i_out + out_le_off
            };
            if let Some(slot) = out.get_mut(out_idx) {
                *slot = cur;
            }
            cur = 0;
            bits_out = 0;
            i_out += 1;
        }

        bits_out += bits_in;
        cur = ((cur as u16) << bits_in) as u8;
        cur |= tmp;
    }

    i_out
}

fn dts_header_get_syncword(buf: &[u8]) -> VlcDtsSyncword {
    if buf.len() < 6 {
        return VlcDtsSyncword::None;
    }
    match &buf[..4] {
        [0x7F, 0xFE, 0x80, 0x01] => VlcDtsSyncword::CoreBe,
        [0xFE, 0x7F, 0x01, 0x80] => VlcDtsSyncword::CoreLe,
        [0x64, 0x58, 0x20, 0x25] => VlcDtsSyncword::Substream,
        [0x1F, 0xFF, 0xE8, 0x00] if buf[4] == 0x07 && (buf[5] & 0xf0) == 0xf0 => {
            VlcDtsSyncword::Core14BitsBe
        }
        [0xFF, 0x1F, 0x00, 0xE8] if (buf[4] & 0xf0) == 0xf0 && buf[5] == 0x07 => {
            VlcDtsSyncword::Core14BitsLe
        }
        [0x0A, 0x80, 0x19, 0x21] => VlcDtsSyncword::SubstreamLbr,
        _ => VlcDtsSyncword::None,
    }
}

/// Checks whether `buf` begins with a valid DTS syncword (`vlc_dts_header_IsSync`).
pub fn vlc_dts_header_is_sync(buf: &[u8]) -> bool {
    buf.len() >= 6 && dts_header_get_syncword(buf) != VlcDtsSyncword::None
}

fn dca_get_samplerate(sfreq: u8) -> u32 {
    /* See ETSI TS 102 114, table 5-5 */
    const DCA_SAMPLERATES: [u32; 16] = [
        0, 8000, 16000, 32000, 0, 0, 11025, 22050, 44100, 0, 0, 12000, 24000, 48000, 96000, 192000,
    ];
    DCA_SAMPLERATES.get(sfreq as usize).copied().unwrap_or(0)
}

fn dca_get_bitrate(rate: u8) -> u32 {
    /* See ETSI TS 102 114, table 5-7 */
    const DCA_BITRATES: [u32; 32] = [
        32000, 56000, 64000, 96000, 112000, 128000, 192000, 224000, 256000, 320000, 384000,
        448000, 512000, 576000, 640000, 768000, 896000, 1024000, 1152000, 1280000, 1344000,
        1408000, 1411200, 1472000, 1536000, 1920000, 2048000, 3072000, 3840000,
        /* 1: open, 2: variable, 3: lossless */
        0, 0, 0,
    ];
    DCA_BITRATES.get(rate as usize).copied().unwrap_or(0)
}

fn dca_get_channels(amode: u8, lfe: bool, chan_mode: &mut u16) -> VlcChannelMask {
    /* See ETSI TS 102 114, table 5-4 */
    let mut physical_channels = match amode {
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
        physical_channels |= AOUT_CHAN_LFE;
    }

    physical_channels
}

fn dca_get_lbr_channels(mut spkr_activity_mask: u16, chans: &mut VlcChannelMask) -> u8 {
    /* table 7-10 */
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

    let mut physical_channels: VlcChannelMask = 0;
    let mut channels: u8 = 0;
    let mut idx = 0usize;

    while spkr_activity_mask != 0 {
        if (spkr_activity_mask & 1) != 0 {
            physical_channels |= BITMASK[idx].0;
            channels = channels.saturating_add(BITMASK[idx].1);
        }
        spkr_activity_mask >>= 1;
        idx += 1;
    }

    *chans = physical_channels;
    channels
}

fn dts_header_parse_substream(header: &mut VlcDtsHeader, buffer: &[u8]) -> VlcResult<()> {
    let mut s = BitReader::new(&buffer[..VLC_DTS_HEADER_SIZE]);
    s.skip(32 /*SYNCEXTSSH*/ + 8 /*UserDefinedBits*/ + 2 /*nExtSSIndex*/);
    let header_size_type = s.read1();
    let (ext_ss_header_size, bits_for_ext_ss_fsize) = if header_size_type == 0 {
        (s.read(8 /*nuBits4Header*/), s.read(16))
    } else {
        (s.read(12 /*nuBits4Header*/), s.read(20))
    };

    *header = VlcDtsHeader::default();
    header.syncword = VlcDtsSyncword::Substream;
    header.i_substream_header_size = ext_ss_header_size + 1;
    header.i_frame_size = bits_for_ext_ss_fsize + 1;
    Ok(())
}

fn dts_header_parse_lbr_ext_substream(header: &mut VlcDtsHeader, buffer: &[u8]) -> VlcResult<()> {
    /* See ETSI TS 102 114, table 9-3 */
    const LBR_SAMPLERATES: [u32; 13] = [
        8000, 16000, 32000, 0, 0, 22050, 44100, 0, 0, 0, 12000, 24000, 48000,
    ];

    let mut s = BitReader::new(&buffer[..VLC_DTS_HEADER_SIZE]);
    s.skip(32 /*SYNCEXTSSH*/);
    let fmt_info_code = s.read(8) as u8;
    if fmt_info_code != 0x02 /*LBR_HDRCODE_DECODERINIT*/ {
        return Err(VlcError::Generic("invalid DTS LBR format info code".into()));
    }

    let rate_idx = s.read(8) as usize;
    let Some(&rate) = LBR_SAMPLERATES.get(rate_idx) else {
        return Err(VlcError::Generic("invalid DTS LBR sample rate index".into()));
    };

    header.i_rate = rate;
    header.i_frame_length = if header.i_rate < 16000 {
        1024
    } else if header.i_rate < 32000 {
        2048
    } else {
        4096
    };

    let spkrmask = s.read(16) as u16;
    dca_get_lbr_channels(spkrmask, &mut header.i_physical_channels);
    s.skip(16);
    s.skip(8);
    let lbr_bitrate_ms_nybbles = s.read(8);
    s.skip(16);
    let lbr_scaled_bitrate_lsw = s.read(16);
    header.i_bitrate = lbr_scaled_bitrate_lsw | ((lbr_bitrate_ms_nybbles & 0xF0) << 12);
    header.i_frame_size = 0;
    Ok(())
}

fn dts_header_parse_core(header: &mut VlcDtsHeader, buffer: &[u8]) -> VlcResult<()> {
    let mut s = BitReader::new(&buffer[..VLC_DTS_HEADER_SIZE]);
    s.skip(32 /*SYNC*/ + 1 /*FTYPE*/ + 5 /*SHORT*/ + 1 /*CPF*/);

    let nblks = s.read(7) as u8;
    if nblks < 5 {
        return Err(VlcError::Generic("invalid DTS core nblks".into()));
    }

    let fsize = s.read(14) as u16;
    if fsize < 95 {
        return Err(VlcError::Generic("invalid DTS core fsize".into()));
    }

    let amode = s.read(6) as u8;
    let sfreq = s.read(4) as u8;
    let rate = s.read(5) as u8;
    s.skip(
        1 /*FixedBit*/ + 1 /*DYNF*/ + 1 /*TIMEF*/ + 1 /*AUXF*/ + 1 /*HDCD*/ + 3 /*EXT_AUDIO_ID*/
            + 1 /*EXT_AUDIO*/ + 1, /*ASPF*/
    );
    let lff = s.read(2) as u8;
    let lfe = lff == 1 || lff == 2;

    header.i_rate = dca_get_samplerate(sfreq);
    header.i_bitrate = dca_get_bitrate(rate);
    header.i_frame_size = (fsize as u32) + 1;
    if header.syncword == VlcDtsSyncword::Core14BitsLe
        || header.syncword == VlcDtsSyncword::Core14BitsBe
    {
        header.i_frame_size = header.i_frame_size * 16 / 14;
    }
    /* See ETSI TS 102 114, table 5-2 */
    header.i_frame_length = ((nblks as u32) + 1) * 32;
    header.i_chan_mode = 0;
    header.i_physical_channels = dca_get_channels(amode, lfe, &mut header.i_chan_mode);

    if header.i_rate == 0
        || header.i_frame_size == 0
        || header.i_frame_length == 0
        || header.i_physical_channels == 0
    {
        return Err(VlcError::Generic("invalid DTS core header fields".into()));
    }

    Ok(())
}

/// Converts a 14-bit packed DTS frame into 16-bit packed bytes (`vlc_dts_header_Convert14b16b`).
///
/// Returns the number of output bytes written, or `Err` if the input is too small,
/// the destination buffer is too small, or the syncword is not 14-bit DTS.
pub fn vlc_dts_header_convert_14b16b(
    dst: &mut [u8],
    src: &[u8],
    out_le: bool,
) -> VlcResult<usize> {
    let required_dst = (src.len() as u128).saturating_mul(14) / 16;
    if src.len() <= VLC_DTS_HEADER_SIZE || required_dst > dst.len() as u128 {
        return Err(VlcError::InvalidArg(
            "invalid buffer lengths for 14-bit to 16-bit DTS conversion".into(),
        ));
    }

    let syncword = dts_header_get_syncword(src);
    if syncword != VlcDtsSyncword::Core14BitsBe && syncword != VlcDtsSyncword::Core14BitsLe {
        return Err(VlcError::Generic(
            "source buffer does not start with 14-bit DTS syncword".into(),
        ));
    }

    Ok(buf_14_to_16(
        dst,
        src,
        syncword == VlcDtsSyncword::Core14BitsLe,
        out_le,
    ))
}

/// Parses a DTS header (`vlc_dts_header_Parse`).
pub fn vlc_dts_header_parse(header: &mut VlcDtsHeader, buffer: &[u8]) -> VlcResult<()> {
    if buffer.len() < VLC_DTS_HEADER_SIZE {
        return Err(VlcError::InvalidArg(
            "buffer smaller than VLC_DTS_HEADER_SIZE".into(),
        ));
    }

    header.syncword = dts_header_get_syncword(buffer);
    match header.syncword {
        VlcDtsSyncword::None => Err(VlcError::Generic("no DTS syncword found".into())),
        VlcDtsSyncword::CoreLe => {
            let mut conv_buf = [0u8; VLC_DTS_HEADER_SIZE];
            buf_le_to_be(&mut conv_buf, &buffer[..VLC_DTS_HEADER_SIZE]);
            dts_header_parse_core(header, &conv_buf)
        }
        VlcDtsSyncword::CoreBe => dts_header_parse_core(header, buffer),
        VlcDtsSyncword::Core14BitsBe | VlcDtsSyncword::Core14BitsLe => {
            let mut conv_buf = [0u8; VLC_DTS_HEADER_SIZE];
            buf_14_to_16(
                &mut conv_buf,
                &buffer[..VLC_DTS_HEADER_SIZE],
                header.syncword == VlcDtsSyncword::Core14BitsLe,
                false,
            );
            dts_header_parse_core(header, &conv_buf)
        }
        VlcDtsSyncword::Substream => dts_header_parse_substream(header, buffer),
        VlcDtsSyncword::SubstreamLbr => dts_header_parse_lbr_ext_substream(header, buffer),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_core_be_header() -> [u8; VLC_DTS_HEADER_SIZE] {
        // 48 kHz (sfreq=13), 1536 kbps (rate=24), 5.1 (amode=9, lff=2),
        // 512 samples (nblks=15), 2013 bytes (fsize=2012).
        [
            0x7F, 0xFE, 0x80, 0x01, 0xFC, 0x3C, 0x7D, 0xC2, 0x77, 0x00, 0x04, 0x00, 0x00, 0x00,
        ]
    }

    fn pack_16_to_14_be(src: &[u8; 14]) -> [u8; 16] {
        let mut out = [0u8; 16];
        let mut bit_idx = 0usize;
        for (i, slot) in out.iter_mut().enumerate() {
            let nbits = if i % 2 == 0 { 6 } else { 8 };
            let mut val = 0u8;
            for _ in 0..nbits {
                let byte = src[bit_idx / 8];
                let bit = (byte >> (7 - (bit_idx % 8))) & 1;
                val = (val << 1) | bit;
                bit_idx += 1;
            }
            *slot = val;
        }
        out
    }

    #[test]
    fn is_sync_recognizes_all_syncwords_and_rejects_invalid() {
        assert!(!vlc_dts_header_is_sync(&[0x7F, 0xFE, 0x80, 0x01, 0x00]));
        assert!(vlc_dts_header_is_sync(&[0x7F, 0xFE, 0x80, 0x01, 0x00, 0x00]));
        assert!(vlc_dts_header_is_sync(&[0xFE, 0x7F, 0x01, 0x80, 0x00, 0x00]));
        assert!(vlc_dts_header_is_sync(&[0x64, 0x58, 0x20, 0x25, 0x00, 0x00]));
        assert!(vlc_dts_header_is_sync(&[0x1F, 0xFF, 0xE8, 0x00, 0x07, 0xF0]));
        assert!(vlc_dts_header_is_sync(&[0xFF, 0x1F, 0x00, 0xE8, 0xF1, 0x07]));
        assert!(vlc_dts_header_is_sync(&[0x0A, 0x80, 0x19, 0x21, 0x00, 0x00]));
        assert!(!vlc_dts_header_is_sync(&[0x1F, 0xFF, 0xE8, 0x00, 0x07, 0x00]));
        assert!(!vlc_dts_header_is_sync(&[0x00; 8]));
    }

    #[test]
    fn parse_core_be_and_le_headers() {
        let be = sample_core_be_header();
        let h_be = VlcDtsHeader::parse(&be).expect("valid BE DTS core header");
        assert_eq!(h_be.syncword, VlcDtsSyncword::CoreBe);
        assert_eq!(h_be.i_rate, 48_000);
        assert_eq!(h_be.i_bitrate, 1_536_000);
        assert_eq!(h_be.i_frame_size, 2013);
        assert_eq!(h_be.i_frame_length, 512);
        assert_eq!(h_be.i_chan_mode, 0);
        assert_eq!(h_be.i_physical_channels, AOUT_CHANS_5_0 | AOUT_CHAN_LFE);

        let mut le = [0u8; VLC_DTS_HEADER_SIZE];
        buf_le_to_be(&mut le, &be);
        let h_le = VlcDtsHeader::parse(&le).expect("valid LE DTS core header");
        assert_eq!(h_le.syncword, VlcDtsSyncword::CoreLe);
        assert_eq!(h_le.i_rate, h_be.i_rate);
        assert_eq!(h_le.i_bitrate, h_be.i_bitrate);
        assert_eq!(h_le.i_frame_size, h_be.i_frame_size);
        assert_eq!(h_le.i_frame_length, h_be.i_frame_length);
        assert_eq!(h_le.i_physical_channels, h_be.i_physical_channels);
    }

    #[test]
    fn convert_14b16b_and_parse_14bit_core() {
        let be = sample_core_be_header();
        let mut be14 = pack_16_to_14_be(&be);
        // Set upper framing bits in byte 2 to match DTS 14-bit syncword (0x1FFFE800).
        be14[2] |= 0xC0;

        let mut le14 = [0u8; 16];
        buf_le_to_be(&mut le14, &be14);

        let mut converted_be = [0u8; 14];
        let written = vlc_dts_header_convert_14b16b(&mut converted_be, &be14, false)
            .expect("14-bit BE conversion should succeed");
        assert_eq!(written, 14);
        assert_eq!(converted_be, be);

        let mut converted_le = [0u8; 14];
        let written_le = vlc_dts_header_convert_14b16b(&mut converted_le, &le14, true)
            .expect("14-bit LE conversion should succeed");
        assert_eq!(written_le, 14);
        let mut expected_le = [0u8; 14];
        buf_le_to_be(&mut expected_le, &be);
        assert_eq!(converted_le, expected_le);

        let h_14be = VlcDtsHeader::parse(&be14).expect("14-bit BE header");
        let h_14le = VlcDtsHeader::parse(&le14).expect("14-bit LE header");
        assert_eq!(h_14be.syncword, VlcDtsSyncword::Core14BitsBe);
        assert_eq!(h_14le.syncword, VlcDtsSyncword::Core14BitsLe);
        assert_eq!(h_14be.i_frame_size, 2013 * 16 / 14);
        assert_eq!(h_14le.i_frame_size, 2013 * 16 / 14);
        assert_eq!(h_14be.i_rate, 48_000);
    }

    #[test]
    fn parse_substream_lbr_and_error_cases() {
        // Substream with bHeaderSizeType = 0: header_size = 0x10 (+1 = 17), fsize = 0x0200 (+1 = 513)
        let substream_short = [
            0x64, 0x58, 0x20, 0x25, 0x00, 0x02, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        let h_sub = VlcDtsHeader::parse(&substream_short).expect("valid substream header");
        assert_eq!(h_sub.syncword, VlcDtsSyncword::Substream);
        assert_eq!(h_sub.i_substream_header_size, 17);
        assert_eq!(h_sub.i_frame_size, 513);

        // LBR substream: ucFmtInfoCode=0x02, rate_idx=12 (48 kHz -> len 4096), spkrmask=0x0003 (C + L + R)
        let lbr = [
            0x0A, 0x80, 0x19, 0x21, 0x02, 0x0C, 0x00, 0x03, 0x00, 0x00, 0x00, 0x50, 0x00, 0x00,
        ];
        let h_lbr = VlcDtsHeader::parse(&lbr).expect("valid LBR header");
        assert_eq!(h_lbr.syncword, VlcDtsSyncword::SubstreamLbr);
        assert_eq!(h_lbr.i_rate, 48_000);
        assert_eq!(h_lbr.i_frame_length, 4096);
        assert_eq!(h_lbr.i_physical_channels, AOUT_CHAN_CENTER | AOUT_CHANS_FRONT);
        assert_eq!(h_lbr.i_bitrate, 0x50 << 12);
        assert_eq!(h_lbr.i_frame_size, 0);

        // Too short & bad LBR format code
        assert!(VlcDtsHeader::parse(&[0x7F, 0xFE, 0x80, 0x01]).is_err());
        let mut bad_lbr = lbr;
        bad_lbr[4] = 0x01;
        assert!(VlcDtsHeader::parse(&bad_lbr).is_err());
    }
}
