//! Pure-Rust port of `videolan/vlc` `modules/packetizer/a52.c`
//! (and its inline A/52 header, date, and block-bytestream helpers).
//!
//! Original C source: `modules/packetizer/a52.c`
//! Copyright (C) 2001-2016 VLC authors and VideoLAN
//! Authors: Stéphane Borel <stef@via.ecp.fr>,
//!          Christophe Massiot <massiot@via.ecp.fr>,
//!          Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;

use crate::prelude::*;

/// A/52 syncword bytes (`0x0b, 0x77`).
pub const A52_STARTCODE: [u8; 2] = [0x0b, 0x77];

/// Minimum AC-3 / E-AC-3 header size required by `vlc_a52_header_parse`.
pub const VLC_A52_MIN_HEADER_SIZE: usize = 8;
/// Maximum E-AC-3 BSI byte size.
pub const VLC_A52_EAC3_BSI_SIZE: usize = (532 + 7) / 8;
/// E-AC-3 header size including syncword.
pub const VLC_A52_EAC3_HEADER_SIZE: usize = VLC_A52_EAC3_BSI_SIZE + 2;
/// Profile marker set when an E-AC-3 dependent substream is merged.
pub const VLC_A52_PROFILE_EAC3_DEPENDENT: i32 = 1;

/// FourCC for AC-3 (`"a52 "`).
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
/// FourCC for E-AC-3 (`"eac3"`).
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");

/// Frame / block flags mirrored from `include/vlc_frame.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;

/// Audio channel bitmask type (`vlc_channel_mask` in `include/vlc_es.h`).
pub type VlcChannelMask = u16;

pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_CENTER: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;

pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;
pub const AOUT_CHANMODE_DOLBYSTEREO: u16 = 0x2;
pub const AOUT_CHANMODE_KARAOKE: u16 = 0x8;

/// Packetizer state machine states (`enum vlc_packetizer_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PacketizerState {
    #[default]
    NoSync,
    Sync,
    Header,
    NextSync,
    GetData,
    SendData,
    CustomFirst,
}

/// E-AC-3 stream type (`strmtyp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
pub enum Eac3StreamType {
    Independent = 0,
    Dependent = 1,
    Ac3Convert = 2,
    Reserved = 3,
}

impl Eac3StreamType {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Independent,
            1 => Self::Dependent,
            2 => Self::Ac3Convert,
            _ => Self::Reserved,
        }
    }
}

/// Codec-specific union fields of `vlc_a52_bitstream_info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcA52BitstreamExt {
    Ac3 {
        dsurmod: u8,
    },
    Eac3 {
        strmtyp: Eac3StreamType,
        frmsiz: u16,
        fscod2: u8,
        numblkscod: u8,
        substreamid: u8,
    },
}

impl Default for VlcA52BitstreamExt {
    fn default() -> Self {
        Self::Ac3 { dsurmod: 0 }
    }
}

/// Parsed AC-3 / E-AC-3 bitstream sync info (`struct vlc_a52_bitstream_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcA52BitstreamInfo {
    pub fscod: u8,
    pub frmsizcod: u8,
    pub bsid: u8,
    pub bsmod: u8,
    pub acmod: u8,
    pub lfeon: u8,
    pub ext: VlcA52BitstreamExt,
}

impl VlcA52BitstreamInfo {
    pub fn eac3_strmtyp(&self) -> Option<Eac3StreamType> {
        match self.ext {
            VlcA52BitstreamExt::Eac3 { strmtyp, .. } => Some(strmtyp),
            VlcA52BitstreamExt::Ac3 { .. } => None,
        }
    }
}

/// Parsed A/52 frame header (`vlc_a52_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcA52Header {
    pub b_eac3: bool,
    pub channels: u32,
    pub channels_conf: VlcChannelMask,
    pub chan_mode: u16,
    pub rate: u32,
    pub bitrate: u32,
    pub size: usize,
    pub samples: u32,
    pub bs: VlcA52BitstreamInfo,
    pub blocks_per_sync_frame: u8,
}

/// Big-endian bit reader mirroring VLC's `bs_t` for A/52 header parsing.
struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bits_left: u8,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bits_left: 0,
            error: false,
        }
    }

    fn read(&mut self, mut count: u8) -> u32 {
        let mut result: u32 = 0;
        while count > 0 {
            if self.bits_left == 0 {
                if self.byte_pos >= self.data.len() {
                    self.error = true;
                    return 0;
                }
                self.bits_left = 8;
            }
            let take = count.min(self.bits_left);
            let cur_byte = self.data[self.byte_pos];
            let shift = self.bits_left - take;
            let mask = ((1u16 << take) - 1) as u8;
            let bits = (cur_byte >> shift) & mask;
            result = (result << take) | (bits as u32);
            self.bits_left -= take;
            if self.bits_left == 0 {
                self.byte_pos += 1;
            }
            count -= take;
        }
        result
    }

    fn read1(&mut self) -> u32 {
        self.read(1)
    }

    fn skip(&mut self, mut count: usize) {
        while count > 0 {
            let step = count.min(32) as u8;
            let _ = self.read(step);
            count -= step as usize;
        }
    }

    fn align(&mut self) {
        if self.bits_left > 0 && self.bits_left < 8 {
            self.bits_left = 0;
            self.byte_pos += 1;
        }
    }
}

/// AC-3 Table 5.18 Frame Size Code Table (in 16-bit words): `[frmsizcod][2 - fscod]`.
const FRMSIZCOD_FSCOD_SIZES: [[u16; 3]; 38] = [
    // 32K, 44.1K, 48K
    [96, 69, 64],
    [96, 70, 64],
    [120, 87, 80],
    [120, 88, 80],
    [144, 104, 96],
    [144, 105, 96],
    [168, 121, 112],
    [168, 122, 112],
    [192, 139, 128],
    [192, 140, 128],
    [240, 174, 160],
    [240, 175, 160],
    [288, 208, 192],
    [288, 209, 192],
    [336, 243, 224],
    [336, 244, 224],
    [384, 278, 256],
    [384, 279, 256],
    [480, 348, 320],
    [480, 349, 320],
    [576, 417, 384],
    [576, 418, 384],
    [672, 487, 448],
    [672, 488, 448],
    [768, 557, 512],
    [768, 558, 512],
    [960, 696, 640],
    [960, 697, 640],
    [1152, 835, 768],
    [1152, 836, 768],
    [1344, 975, 896],
    [1344, 976, 896],
    [1536, 1114, 1024],
    [1536, 1115, 1024],
    [1728, 1253, 1152],
    [1728, 1254, 1152],
    [1920, 1393, 1280],
    [1920, 1394, 1280],
];

const FRMSIZCOD_BITRATES: [u16; 19] = [
    32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576, 640,
];

const ACMOD_CHAN_MASKS: [VlcChannelMask; 8] = [
    AOUT_CHANS_2_0,
    AOUT_CHAN_CENTER,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_3_0_BACK, // 2F1R
    AOUT_CHANS_4_0_BACK, // 3F1R
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
];

const FSCOD_SAMPLERATES: [u32; 3] = [48000, 44100, 32000];

/// Parse AC-3 sync info (`vlc_a52_ParseAc3BitstreamInfo`).
pub fn vlc_a52_parse_ac3_bitstream_info(buf: &[u8]) -> VlcResult<VlcA52BitstreamInfo> {
    let mut s = BitReader::new(buf);
    let fscod = s.read(2) as u8;
    if fscod == 3 {
        return Err(VlcError::Generic("invalid AC-3 fscod".into()));
    }
    let frmsizcod = s.read(6) as u8;
    if frmsizcod >= 38 {
        return Err(VlcError::Generic("invalid AC-3 frmsizcod".into()));
    }
    let bsid = s.read(5) as u8;
    let bsmod = s.read(3) as u8;
    let acmod = s.read(3) as u8;
    if (acmod & 0x1) != 0 && acmod != 0x1 {
        s.skip(2); // cmixlev
    }
    if (acmod & 0x4) != 0 {
        s.skip(2); // surmixlev
    }
    let dsurmod = if acmod == 0x2 { s.read(2) as u8 } else { 0 };
    let lfeon = s.read(1) as u8;
    if s.error {
        return Err(VlcError::Generic("truncated AC-3 bitstream info".into()));
    }

    Ok(VlcA52BitstreamInfo {
        fscod,
        frmsizcod,
        bsid,
        bsmod,
        acmod,
        lfeon,
        ext: VlcA52BitstreamExt::Ac3 { dsurmod },
    })
}

/// Parse AC-3 frame header (`vlc_a52_header_ParseAc3`).
pub fn vlc_a52_header_parse_ac3(buf: &[u8]) -> VlcResult<VlcA52Header> {
    if buf.len() < VLC_A52_MIN_HEADER_SIZE {
        return Err(VlcError::Generic("AC-3 header buffer too small".into()));
    }
    let bs = vlc_a52_parse_ac3_bitstream_info(&buf[4..VLC_A52_MIN_HEADER_SIZE])?;
    let dsurmod = match bs.ext {
        VlcA52BitstreamExt::Ac3 { dsurmod } => dsurmod,
        _ => 0,
    };

    let mut channels_conf = ACMOD_CHAN_MASKS[bs.acmod as usize];
    let mut chan_mode = 0u16;
    if dsurmod == 2 {
        chan_mode |= AOUT_CHANMODE_DOLBYSTEREO;
    }
    if bs.acmod == 0 {
        chan_mode |= AOUT_CHANMODE_DUALMONO;
    }
    if bs.bsmod == 7 && bs.acmod >= 3 {
        chan_mode |= AOUT_CHANMODE_KARAOKE;
    }
    if bs.lfeon != 0 {
        channels_conf |= AOUT_CHAN_LFE;
    }
    let channels = channels_conf.count_ones();

    let rate_shift = bs.bsid.clamp(8, 11) - 8;
    let bitrate = (FRMSIZCOD_BITRATES[(bs.frmsizcod >> 1) as usize] as u32 * 1000) >> rate_shift;
    let rate = FSCOD_SAMPLERATES[bs.fscod as usize] >> rate_shift;
    let size = (FRMSIZCOD_FSCOD_SIZES[bs.frmsizcod as usize][(2 - bs.fscod) as usize] as usize) * 2;
    let blocks_per_sync_frame = 6u8;
    let samples = (blocks_per_sync_frame as u32) * 256;

    Ok(VlcA52Header {
        b_eac3: false,
        channels,
        channels_conf,
        chan_mode,
        rate,
        bitrate,
        size,
        samples,
        bs,
        blocks_per_sync_frame,
    })
}

/// Parse E-AC-3 sync info (`vlc_a52_ParseEac3BitstreamInfo`).
pub fn vlc_a52_parse_eac3_bitstream_info(buf: &[u8]) -> VlcResult<VlcA52BitstreamInfo> {
    let mut s = BitReader::new(buf);
    let strmtyp = Eac3StreamType::from_u8(s.read(2) as u8);
    let substreamid = s.read(3) as u8;
    let frmsiz = s.read(11) as u16;
    if frmsiz < 2 {
        return Err(VlcError::Generic("invalid E-AC-3 frmsiz".into()));
    }

    let fscod = s.read(2) as u8;
    let (fscod2, numblkscod) = if fscod == 0x03 {
        let f2 = s.read(2) as u8;
        if f2 == 0x03 {
            return Err(VlcError::Generic("invalid E-AC-3 fscod2".into()));
        }
        (f2, 0x03u8)
    } else {
        (0u8, s.read(2) as u8)
    };

    let acmod = s.read(3) as u8;
    let lfeon = s.read1() as u8;
    let bsid = s.read(5) as u8;

    if s.error {
        return Err(VlcError::Generic("truncated E-AC-3 bitstream info".into()));
    }

    if buf.len() <= VLC_A52_MIN_HEADER_SIZE {
        return Ok(VlcA52BitstreamInfo {
            fscod,
            frmsizcod: 0,
            bsid,
            bsmod: 0,
            acmod,
            lfeon,
            ext: VlcA52BitstreamExt::Eac3 {
                strmtyp,
                frmsiz,
                fscod2,
                numblkscod,
                substreamid,
            },
        });
    }

    s.skip(5); // dialnorm
    if s.read1() != 0 {
        s.skip(8); // compr
    }
    if acmod == 0x00 {
        s.skip(5);
        if s.read1() != 0 {
            s.skip(8); // compr2
        }
    }
    if strmtyp == Eac3StreamType::Dependent && s.read1() != 0 {
        s.skip(16); // chanmap
    }
    if s.read1() != 0 {
        // mixmdate
        if acmod > 0x02 {
            s.skip(2); // dmixmod
            if (acmod & 0x01) != 0 {
                s.skip(6); // ltrtcmixlev + lorocmixlev
            }
            if (acmod & 0x04) != 0 {
                s.skip(6); // ltrtsurmixlev + lorosurmixlev
            }
        }
        if lfeon != 0 && s.read1() != 0 {
            s.skip(5); // lfemixlevcode
        }
        if strmtyp == Eac3StreamType::Independent {
            if s.read1() != 0 {
                s.skip(6); // pgmscl
            }
            if acmod == 0x00 && s.read1() != 0 {
                s.skip(6); // pgmscl2
            }
            if s.read1() != 0 {
                s.skip(6); // extpgmscl
            }
            let mixdef = s.read(2) as u8;
            if mixdef == 0x01 {
                s.skip(5);
            } else if mixdef == 0x02 {
                s.skip(12);
            } else if mixdef == 0x03 {
                let mixdeflen = s.read(5) as usize + 2;
                for _ in 0..mixdeflen {
                    s.skip(8);
                }
                s.align();
            }
            if acmod < 0x02 {
                if s.read1() != 0 {
                    s.skip(14);
                }
                if acmod == 0x00 && s.read1() != 0 {
                    s.skip(14);
                }
            }
            if s.read1() != 0 {
                const BLKS_PER_SYNC: [usize; 4] = [1, 1, 2, 6];
                let nb = BLKS_PER_SYNC[numblkscod as usize];
                for _ in 0..nb {
                    if numblkscod == 0x00 {
                        s.skip(5);
                    }
                }
            }
        }
    }

    let bsmod = if s.read1() != 0 {
        s.read(3) as u8
    } else {
        0
    };

    Ok(VlcA52BitstreamInfo {
        fscod,
        frmsizcod: 0,
        bsid,
        bsmod,
        acmod,
        lfeon,
        ext: VlcA52BitstreamExt::Eac3 {
            strmtyp,
            frmsiz,
            fscod2,
            numblkscod,
            substreamid,
        },
    })
}

/// Parse E-AC-3 frame header (`vlc_a52_header_ParseEac3`).
pub fn vlc_a52_header_parse_eac3(buf: &[u8]) -> VlcResult<VlcA52Header> {
    if buf.len() < VLC_A52_MIN_HEADER_SIZE {
        return Err(VlcError::Generic("E-AC-3 header buffer too small".into()));
    }
    let bs = vlc_a52_parse_eac3_bitstream_info(&buf[2..VLC_A52_MIN_HEADER_SIZE])?;
    let (frmsiz, fscod2, numblkscod) = match bs.ext {
        VlcA52BitstreamExt::Eac3 {
            frmsiz,
            fscod2,
            numblkscod,
            ..
        } => (frmsiz, fscod2, numblkscod),
        _ => return Err(VlcError::Generic("expected E-AC-3 bitstream info".into())),
    };

    let size = 2 * (frmsiz as usize + 1);
    let (rate, blocks_per_sync_frame) = if bs.fscod == 0x03 {
        (FSCOD_SAMPLERATES[fscod2 as usize] / 2, 6u8)
    } else {
        const NUMBLKSCOD: [u8; 4] = [1, 2, 3, 6];
        (
            FSCOD_SAMPLERATES[bs.fscod as usize],
            NUMBLKSCOD[numblkscod as usize],
        )
    };

    let mut channels_conf = ACMOD_CHAN_MASKS[bs.acmod as usize];
    let chan_mode = if bs.acmod == 0 {
        AOUT_CHANMODE_DUALMONO
    } else {
        0
    };
    if bs.lfeon != 0 {
        channels_conf |= AOUT_CHAN_LFE;
    }
    let channels = channels_conf.count_ones();
    let samples = (blocks_per_sync_frame as u32) * 256;
    let bitrate = ((8u64 * (size as u64) * (rate as u64)) / (samples as u64)) as u32;

    Ok(VlcA52Header {
        b_eac3: true,
        channels,
        channels_conf,
        chan_mode,
        rate,
        bitrate,
        size,
        samples,
        bs,
        blocks_per_sync_frame,
    })
}

/// Parse an AC-3 or E-AC-3 frame header (`vlc_a52_header_Parse`).
///
/// Only recognizes big-endian bitstreams starting with `0x0b, 0x77`.
pub fn vlc_a52_header_parse(buf: &[u8]) -> VlcResult<VlcA52Header> {
    if buf.len() < VLC_A52_MIN_HEADER_SIZE {
        return Err(VlcError::Generic("A/52 header buffer too small".into()));
    }
    if buf[0] != A52_STARTCODE[0] || buf[1] != A52_STARTCODE[1] {
        return Err(VlcError::Generic("missing A/52 syncword".into()));
    }
    let bsid = buf[5] >> 3;
    if bsid <= 10 {
        vlc_a52_header_parse_ac3(buf)
    } else if bsid <= 16 {
        vlc_a52_header_parse_eac3(buf)
    } else {
        Err(VlcError::Generic("unsupported A/52 bsid".into()))
    }
}

/// Error-free Bresenham timestamp tracker (`date_t` from `include/vlc_tick.h` / `src/misc/mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Date {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Date {
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = num;
        self.divider_den = den;
        self.remainder = 0;
    }

    pub fn change(&mut self, num: u32, den: u32) {
        assert!(self.divider_num != 0);
        let rem = (self.remainder as u64) * (num as u64) / (self.divider_num as u64);
        self.remainder = rem as u32;
        self.divider_num = num;
        self.divider_den = den;
    }

    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    pub const fn get(&self) -> VlcTick {
        self.date
    }

    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        assert!(self.divider_num != 0);
        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let den = self.divider_num as i128;
        let quot = (dividend / den) as i64;
        let rem = (dividend % den) as u32;

        self.date += quot;
        self.remainder += rem;
        if self.remainder >= self.divider_num {
            self.date += 1;
            self.remainder -= self.divider_num;
        }
        self.date
    }
}

/// Safe block chain bytestream (`block_bytestream_t` from `include/vlc_block_helper.h`).
#[derive(Debug, Clone, Default)]
pub struct BlockBytestream {
    blocks: VecDeque<VlcFrame>,
    block_offset: usize,
    total_bytes: usize,
}

impl BlockBytestream {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn empty(&mut self) {
        self.blocks.clear();
        self.block_offset = 0;
        self.total_bytes = 0;
    }

    pub fn push(&mut self, frame: VlcFrame) {
        self.total_bytes += frame.data.len();
        self.blocks.push_back(frame);
    }

    pub fn remaining(&self) -> usize {
        self.total_bytes.saturating_sub(self.block_offset)
    }

    pub fn head_mut(&mut self) -> Option<&mut VlcFrame> {
        self.blocks.front_mut()
    }

    pub fn flush(&mut self) {
        while let Some(front) = self.blocks.front() {
            if self.block_offset >= front.data.len() {
                let removed = self.blocks.pop_front().expect("front checked");
                self.total_bytes -= removed.data.len();
                self.block_offset = 0;
            } else {
                break;
            }
        }
    }

    pub fn pop(&mut self) -> Option<VlcFrame> {
        self.flush();
        if self.blocks.is_empty() {
            return None;
        }
        if self.blocks.len() == 1 {
            let mut block = self.blocks.pop_front().expect("len == 1");
            if self.block_offset > 0 {
                block.data.drain(..self.block_offset);
            }
            self.block_offset = 0;
            self.total_bytes = 0;
            return Some(block);
        }
        let back = self.blocks.pop_back()?;
        self.total_bytes -= back.data.len();
        Some(back)
    }

    pub fn wait_bytes(&self, needed: usize) -> bool {
        self.remaining() >= needed
    }

    pub fn peek_bytes(&self, dst: &mut [u8]) -> bool {
        self.peek_offset_bytes(0, dst)
    }

    pub fn peek_offset_bytes(&self, peek_offset: usize, dst: &mut [u8]) -> bool {
        if self.remaining() < peek_offset + dst.len() {
            return false;
        }
        let mut skip = peek_offset;
        let mut out_pos = 0usize;
        for (idx, blk) in self.blocks.iter().enumerate() {
            let mut offset = if idx == 0 { self.block_offset } else { 0 };
            let avail = blk.data.len().saturating_sub(offset);
            if skip >= avail {
                skip -= avail;
                continue;
            }
            offset += skip;
            skip = 0;
            let to_copy = (dst.len() - out_pos).min(blk.data.len() - offset);
            dst[out_pos..out_pos + to_copy]
                .copy_from_slice(&blk.data[offset..offset + to_copy]);
            out_pos += to_copy;
            if out_pos == dst.len() {
                break;
            }
        }
        out_pos == dst.len()
    }

    pub fn get_bytes(&mut self, mut dst: Option<&mut [u8]>, count: usize) -> bool {
        if self.remaining() < count {
            return false;
        }
        let mut rem = count;
        let mut out_pos = 0usize;
        while rem > 0 {
            let front = match self.blocks.front() {
                Some(b) => b,
                None => return false,
            };
            let avail = front.data.len() - self.block_offset;
            let take = rem.min(avail);
            if let Some(ref mut buf) = dst {
                buf[out_pos..out_pos + take]
                    .copy_from_slice(&front.data[self.block_offset..self.block_offset + take]);
                out_pos += take;
            }
            self.block_offset += take;
            rem -= take;
            if self.block_offset == front.data.len() {
                let removed = self.blocks.pop_front().expect("front checked");
                self.total_bytes -= removed.data.len();
                self.block_offset = 0;
            }
        }
        true
    }

    pub fn skip_bytes(&mut self, count: usize) -> bool {
        self.get_bytes(None, count)
    }

    pub fn skip_byte(&mut self) -> bool {
        self.get_bytes(None, 1)
    }

    /// Search for `startcode` starting at `*offset` relative to the current read cursor.
    /// Mirrors `block_FindStartcodeFromOffset` (returns `true` on match).
    pub fn find_startcode_from_offset(&self, offset: &mut usize, startcode: &[u8]) -> bool {
        if startcode.is_empty() || self.remaining() < *offset + startcode.len() {
            return false;
        }

        // Locate starting block and offset within that block.
        let mut target = *offset + self.block_offset;
        let mut start_blk = 0usize;
        let mut start_in_blk = 0usize;
        let mut found_start = false;
        for (idx, blk) in self.blocks.iter().enumerate() {
            if target < blk.data.len() {
                start_blk = idx;
                start_in_blk = target;
                found_start = true;
                break;
            }
            target -= blk.data.len();
        }
        if !found_start {
            return false;
        }

        *offset -= start_in_blk;
        let mut match_len = 0usize;
        let mut backup_blk = 0usize;
        let mut backup_in_blk = 0usize;
        let mut backup_caller_offset = 0usize;

        let mut blk_idx = start_blk;
        let mut pos_in_blk = start_in_blk;
        while blk_idx < self.blocks.len() {
            let blk = &self.blocks[blk_idx];
            while pos_in_blk < blk.data.len() {
                if blk.data[pos_in_blk] == startcode[match_len] {
                    if match_len == 0 {
                        backup_blk = blk_idx;
                        backup_in_blk = pos_in_blk;
                        backup_caller_offset = *offset;
                    }
                    if match_len + 1 == startcode.len() {
                        *offset = (*offset + pos_in_blk) - match_len;
                        return true;
                    }
                    match_len += 1;
                    pos_in_blk += 1;
                } else if match_len != 0 {
                    blk_idx = backup_blk;
                    pos_in_blk = backup_in_blk + 1;
                    *offset = backup_caller_offset;
                    match_len = 0;
                    break;
                } else {
                    pos_in_blk += 1;
                }
            }
            if pos_in_blk >= self.blocks[blk_idx].data.len() {
                *offset += pos_in_blk;
                blk_idx += 1;
                pos_in_blk = 0;
            }
        }

        *offset = offset.saturating_sub(match_len);
        false
    }
}

/// Audio format description (`audio_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: VlcChannelMask,
    pub chan_mode: u16,
    pub bytes_per_frame: usize,
    pub frame_length: u32,
    pub channels: u32,
}

/// Elementary stream format description (`es_format_t` subset needed by A/52 packetizer).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub bitrate: u32,
    pub audio: AudioFormat,
}

/// A/52 (AC-3 & E-AC-3) audio packetizer (`decoder_sys_t` + callbacks in `modules/packetizer/a52.c`).
#[derive(Debug, Clone)]
pub struct A52Packetizer {
    state: PacketizerState,
    bytestream: BlockBytestream,
    end_date: Date,
    prev_bytestream_pts: VlcTick,
    discontinuity: bool,
    frame: VlcA52Header,
    input_size: usize,
    fmt_out: EsFormat,
}

impl A52Packetizer {
    /// Port of `Open(vlc_object_t *)`.
    /// Accepts `VLC_CODEC_A52` and `VLC_CODEC_EAC3` (passthrough only).
    pub fn open(fmt_in: &EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_EAC3 && fmt_in.codec != VLC_CODEC_A52 {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {} for A/52 packetizer",
                fmt_in.codec
            )));
        }

        let mut fmt_out = *fmt_in;
        fmt_out.audio.rate = 0;

        Ok(Self {
            state: PacketizerState::NoSync,
            bytestream: BlockBytestream::new(),
            end_date: Date::default(),
            prev_bytestream_pts: VLC_TICK_INVALID,
            discontinuity: false,
            frame: VlcA52Header::default(),
            input_size: 0,
            fmt_out,
        })
    }

    /// Current output ES format (`p_dec->fmt_out`).
    pub const fn fmt_out(&self) -> &EsFormat {
        &self.fmt_out
    }

    /// Current internal packetizer state.
    pub const fn state(&self) -> PacketizerState {
        self.state
    }

    /// Port of `PacketizeFlush(decoder_t *)`.
    pub fn flush(&mut self) {
        self.discontinuity = true;
        self.end_date.set(VLC_TICK_INVALID);
        self.state = PacketizerState::NoSync;
        self.prev_bytestream_pts = VLC_TICK_INVALID;
        self.bytestream.empty();
    }

    /// Port of `GetOutBuffer(decoder_t *)`.
    fn get_out_buffer(&mut self) -> Option<VlcFrame> {
        assert!(self.frame.rate > 0);

        let mut out = VlcFrame::new(vec![0u8; self.input_size]);

        if self.fmt_out.audio.rate != self.frame.rate {
            if self.end_date.divider_num != 0 {
                self.end_date.change(self.frame.rate, 1);
            } else {
                self.end_date.init(self.frame.rate, 1);
            }
        }

        if let Some(bshead) = self.bytestream.head_mut() {
            // Ensure we can recover if there's only dts set
            if self.end_date.get() == VLC_TICK_INVALID && bshead.pts == VLC_TICK_INVALID {
                bshead.pts = bshead.dts;
            }

            if bshead.pts != VLC_TICK_INVALID && bshead.pts != self.end_date.get() {
                // Make sure we don't reuse the same pts twice
                // as A/52 in PES sends multiple times the same pts
                if bshead.pts != self.prev_bytestream_pts {
                    let mut tempdate = self.end_date;
                    tempdate.increment(self.frame.samples);
                    let samplesduration = tempdate.get() - self.end_date.get();
                    if (bshead.pts as i128 - self.end_date.get() as i128).abs()
                        > samplesduration as i128
                    {
                        self.end_date.set(bshead.pts);
                    }
                    self.prev_bytestream_pts = bshead.pts;
                    bshead.pts = VLC_TICK_INVALID;
                }
            }
        }

        self.fmt_out.audio.rate = self.frame.rate;
        self.fmt_out.audio.channels = self.frame.channels;
        if self.fmt_out.audio.bytes_per_frame < self.frame.size {
            self.fmt_out.audio.bytes_per_frame = self.frame.size;
        }
        self.fmt_out.audio.frame_length = self.frame.samples;
        self.fmt_out.audio.chan_mode = self.frame.chan_mode;
        self.fmt_out.audio.physical_channels = self.frame.channels_conf;
        self.fmt_out.bitrate = self.frame.bitrate;

        out.nb_samples = self.frame.samples;
        out.pts = self.end_date.get();
        out.dts = out.pts;
        if out.pts != VLC_TICK_INVALID {
            out.length = self.end_date.increment(out.nb_samples) - out.pts;
        }

        Some(out)
    }

    /// Port of `PacketizeBlock(decoder_t *p_dec, block_t **pp_block)`.
    ///
    /// Pass `Some(&mut opt_block)` for normal packetization (where `opt_block` may be
    /// updated with remaining unconsumed data on output, matching VLC's `pp_block`),
    /// or `None` to drain buffered frames.
    pub fn packetize(&mut self, mut pp_block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let mut is_draining = true;

        if let Some(slot) = pp_block.as_mut() {
            if let Some(block) = slot.as_ref() {
                is_draining = false;
                let flags = block.flags;
                if (flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                    // First always drain complete blocks before discontinuity
                    if let Some(drain) = self.packetize(None) {
                        return Some(drain);
                    }

                    self.flush();

                    if (flags & BLOCK_FLAG_CORRUPTED) != 0 {
                        **slot = None;
                        return None;
                    }
                }

                if let Some(b) = slot.take() {
                    self.bytestream.push(b);
                }
            }
        }

        let mut header = [0u8; VLC_A52_MIN_HEADER_SIZE];

        loop {
            match self.state {
                PacketizerState::NoSync => {
                    while self.bytestream.peek_bytes(&mut header[..A52_STARTCODE.len()]) {
                        if header[..A52_STARTCODE.len()] == A52_STARTCODE {
                            self.state = PacketizerState::Sync;
                            break;
                        }
                        self.bytestream.skip_byte();
                    }
                    if self.state != PacketizerState::Sync {
                        self.bytestream.flush();
                        return None;
                    }
                    // fallthrough to Sync
                }

                PacketizerState::Sync => {
                    self.state = PacketizerState::Header;
                    // fallthrough to Header
                }

                PacketizerState::Header => {
                    if !self.bytestream.peek_bytes(&mut header) {
                        return None;
                    }

                    let parsed = match vlc_a52_header_parse(&header) {
                        Ok(h) => h,
                        Err(_) => {
                            // emulated sync word
                            self.bytestream.skip_byte();
                            self.state = PacketizerState::NoSync;
                            continue;
                        }
                    };

                    if parsed.b_eac3
                        && parsed.bs.eac3_strmtyp() == Some(Eac3StreamType::Dependent)
                    {
                        // starting with dependent stream, skip it
                        self.state = PacketizerState::NoSync;
                        if !self.bytestream.skip_bytes(parsed.size) {
                            return None;
                        }
                        continue;
                    }

                    self.frame = parsed;
                    self.input_size = self.frame.size;
                    self.state = PacketizerState::NextSync;
                    // fallthrough to NextSync
                }

                PacketizerState::NextSync => {
                    if !self
                        .bytestream
                        .peek_offset_bytes(self.input_size, &mut header)
                    {
                        if is_draining {
                            self.state = PacketizerState::GetData;
                            continue;
                        }
                        return None;
                    }

                    if header[0] == 0 || header[1] == 0 {
                        // A52 wav files and audio CD's use stuffing
                        self.state = PacketizerState::GetData;
                        continue;
                    }

                    if header[..A52_STARTCODE.len()] != A52_STARTCODE {
                        let mut offset = VLC_A52_MIN_HEADER_SIZE;
                        if self
                            .bytestream
                            .find_startcode_from_offset(&mut offset, &A52_STARTCODE)
                        {
                            if offset < self.input_size {
                                self.input_size = offset;
                            }
                        } else {
                            self.state = PacketizerState::NoSync;
                            self.bytestream.skip_byte();
                            continue;
                        }
                    }

                    if let Ok(a52) = vlc_a52_header_parse(&header) {
                        if a52.b_eac3
                            && a52.bs.eac3_strmtyp() == Some(Eac3StreamType::Dependent)
                        {
                            self.input_size += a52.size;
                            self.fmt_out.codec = VLC_CODEC_A52;
                            self.fmt_out.profile = VLC_A52_PROFILE_EAC3_DEPENDENT;
                        }
                    }

                    self.state = PacketizerState::GetData;
                }

                PacketizerState::GetData => {
                    if !self.bytestream.wait_bytes(self.input_size) {
                        return None;
                    }
                    self.state = PacketizerState::SendData;
                    // fallthrough to SendData
                }

                PacketizerState::SendData => {
                    let mut out_buffer = self.get_out_buffer()?;
                    let len = out_buffer.data.len();
                    self.bytestream.get_bytes(Some(&mut out_buffer.data[..len]), len);

                    self.state = PacketizerState::NoSync;

                    if out_buffer.dts == VLC_TICK_INVALID {
                        return None;
                    }

                    if self.discontinuity {
                        out_buffer.flags |= BLOCK_FLAG_DISCONTINUITY;
                        self.discontinuity = false;
                    }

                    if let Some(slot) = pp_block {
                        *slot = self.bytestream.pop();
                    }

                    return Some(out_buffer);
                }

                PacketizerState::CustomFirst => {
                    return None;
                }
            }
        }
    }

    /// Convenience helper: feed a single input frame (or `None` to drain) and collect all emitted frames.
    pub fn packetize_all(&mut self, block: Option<VlcFrame>) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        match block {
            Some(b) => {
                let mut slot = Some(b);
                while slot.is_some() {
                    if let Some(frame) = self.packetize(Some(&mut slot)) {
                        out.push(frame);
                    } else {
                        break;
                    }
                }
            }
            None => {
                while let Some(frame) = self.packetize(None) {
                    out.push(frame);
                }
            }
        }
        out
    }

    /// Port of `Close(vlc_object_t *)`.
    pub fn close(mut self) {
        self.bytestream.empty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ac3_frame(pts: VlcTick) -> VlcFrame {
        // 48 kHz, frmsizcod = 28 (384 kbps, 1536 bytes), bsid = 8, acmod = 7 (3/2), lfeon = 1 (5.1)
        let mut data = vec![0xAAu8; 1536];
        data[0] = 0x0b;
        data[1] = 0x77;
        data[2] = 0x00;
        data[3] = 0x00;
        data[4] = 0x1c; // fscod=0, frmsizcod=28
        data[5] = 0x40; // bsid=8, bsmod=0
        data[6] = 0xe1; // acmod=7 (111), cmixlev=00, surmixlev=00, lfeon=1
        data[7] = 0x00;
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.dts = pts;
        frame
    }

    fn make_eac3_frame(strmtyp: u8, frmsiz_words: u16, pts: VlcTick) -> VlcFrame {
        let size = 2 * (frmsiz_words as usize + 1);
        let mut data = vec![0x55u8; size];
        data[0] = 0x0b;
        data[1] = 0x77;
        // strmtyp (2 bits), substreamid (3 bits = 0), frmsiz (11 bits)
        data[2] = ((strmtyp & 0x03) << 6) | (((frmsiz_words >> 8) & 0x07) as u8);
        data[3] = (frmsiz_words & 0xff) as u8;
        // fscod=0 (00), numblkscod=3 (11 -> 6 blocks), acmod=7 (111), lfeon=1 (1)
        data[4] = 0x3f;
        // bsid=16 (10000 << 3 = 0x80)
        data[5] = 0x80;
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.dts = pts;
        frame
    }

    #[test]
    fn open_validates_codec() {
        let mut fmt = EsFormat {
            category: EsCategory::Audio,
            codec: VlcFourcc::from_bytes(*b"mp4a"),
            ..EsFormat::default()
        };
        assert!(A52Packetizer::open(&fmt).is_err());

        fmt.codec = VLC_CODEC_A52;
        fmt.audio.rate = 48000;
        let pkt = A52Packetizer::open(&fmt).expect("A52 open should succeed");
        assert_eq!(pkt.fmt_out().codec, VLC_CODEC_A52);
        assert_eq!(pkt.fmt_out().audio.rate, 0);
        assert_eq!(pkt.state(), PacketizerState::NoSync);
    }

    #[test]
    fn parse_ac3_and_eac3_headers() {
        let ac3 = make_ac3_frame(VLC_TICK_0);
        let h_ac3 = vlc_a52_header_parse(&ac3.data).expect("valid AC-3 header");
        assert!(!h_ac3.b_eac3);
        assert_eq!(h_ac3.rate, 48000);
        assert_eq!(h_ac3.bitrate, 384_000);
        assert_eq!(h_ac3.size, 1536);
        assert_eq!(h_ac3.samples, 1536);
        assert_eq!(h_ac3.channels, 6);
        assert_eq!(h_ac3.channels_conf, AOUT_CHANS_5_0 | AOUT_CHAN_LFE);

        let eac3 = make_eac3_frame(0, 127, VLC_TICK_0);
        let h_eac3 = vlc_a52_header_parse(&eac3.data).expect("valid E-AC-3 header");
        assert!(h_eac3.b_eac3);
        assert_eq!(h_eac3.rate, 48000);
        assert_eq!(h_eac3.size, 256);
        assert_eq!(h_eac3.samples, 1536);
        assert_eq!(h_eac3.channels, 6);
        assert_eq!(h_eac3.bitrate, 64_000);
    }

    #[test]
    fn packetize_skips_garbage_and_syncs_two_frames() {
        let fmt = EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_A52,
            ..EsFormat::default()
        };
        let mut pkt = A52Packetizer::open(&fmt).unwrap();

        let f1 = make_ac3_frame(1_000_000);
        let f2 = make_ac3_frame(1_032_000);

        // Prepend junk + an emulated syncword (0x0b, 0x77 with invalid fscod=3 -> 0xc0 at +4)
        let mut combined = vec![0x00, 0x11, 0x0b, 0x77, 0x00, 0x00, 0xc0, 0x40, 0x00, 0x00];
        combined.extend_from_slice(&f1.data);
        combined.extend_from_slice(&f2.data);

        let mut input = VlcFrame::new(combined);
        input.pts = 1_000_000;
        input.dts = 1_000_000;

        let mut out = pkt.packetize_all(Some(input));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].data.len(), 1536);
        assert_eq!(out[0].pts, 1_000_000);
        assert_eq!(out[0].length, 32_000);
        assert_eq!(out[0].nb_samples, 1536);

        // Drain the second frame
        let drained = pkt.packetize_all(None);
        assert_eq!(drained.len(), 1);
        out.extend(drained);
        assert_eq!(out[1].data.len(), 1536);
        assert_eq!(out[1].pts, 1_032_000);
        assert_eq!(out[1].length, 32_000);
        assert_eq!(pkt.fmt_out().audio.rate, 48000);
        assert_eq!(pkt.fmt_out().audio.channels, 6);
    }

    #[test]
    fn eac3_dependent_stream_merges_with_independent_frame() {
        let fmt = EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_EAC3,
            ..EsFormat::default()
        };
        let mut pkt = A52Packetizer::open(&fmt).unwrap();

        let indep = make_eac3_frame(0, 127, 500_000); // 256 bytes
        let dep = make_eac3_frame(1, 63, 500_000); // 128 bytes dependent

        let mut buf = Vec::new();
        buf.extend_from_slice(&indep.data);
        buf.extend_from_slice(&dep.data);

        let mut frame = VlcFrame::new(buf);
        frame.pts = 500_000;
        frame.dts = 500_000;

        // First call buffers; drain emits merged 384-byte frame
        let mut out = pkt.packetize_all(Some(frame));
        out.extend(pkt.packetize_all(None));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].data.len(), 256 + 128);
        assert_eq!(pkt.fmt_out().codec, VLC_CODEC_A52);
        assert_eq!(pkt.fmt_out().profile, VLC_A52_PROFILE_EAC3_DEPENDENT);
    }

    #[test]
    fn discontinuity_drains_and_marks_next_frame() {
        let fmt = EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_A52,
            ..EsFormat::default()
        };
        let mut pkt = A52Packetizer::open(&fmt).unwrap();

        let f1 = make_ac3_frame(100_000);
        assert!(pkt.packetize_all(Some(f1)).is_empty());

        let mut f2 = make_ac3_frame(500_000);
        f2.flags = BLOCK_FLAG_DISCONTINUITY;

        let out = pkt.packetize_all(Some(f2));
        // Should emit drained f1 first (no discontinuity flag), then hold f2 until next sync/drain
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pts, 100_000);
        assert_eq!(out[0].flags & BLOCK_FLAG_DISCONTINUITY, 0);

        let drained = pkt.packetize_all(None);
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].pts, 500_000);
        assert_ne!(drained[0].flags & BLOCK_FLAG_DISCONTINUITY, 0);
    }
}
