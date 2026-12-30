//! Pure-Rust port of `videolan/vlc` `modules/packetizer/a52.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/packetizer/a52.h` (Copyright (C) 2001-2016 Laurent Aimar)
//! - Authors: Stéphane Borel, Christophe Massiot, Gildas Bazin, Laurent Aimar, Thomas Guillem
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

use crate::prelude::*;

/// Minimum AC-3 / E-AC-3 header size required by [`vlc_a52_header_parse`].
pub const VLC_A52_MIN_HEADER_SIZE: usize = 8;

/// Maximum E-AC-3 Bit Stream Information (BSI) payload size in bytes (`(532 + 7) / 8`).
pub const VLC_A52_EAC3_BSI_SIZE: usize = (532 + 7) / 8;

/// Total E-AC-3 header size including 2-byte syncword.
pub const VLC_A52_EAC3_HEADER_SIZE: usize = VLC_A52_EAC3_BSI_SIZE + 2;

/// Profile identifier for dependent E-AC-3 substreams.
pub const VLC_A52_PROFILE_EAC3_DEPENDENT: u32 = 1;

/// Bitmask of physical audio channels (`vlc_channel_mask` from `include/vlc_es.h`).
pub type VlcChannelMask = u16;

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

pub const AOUT_CHANMODE_DUALMONO: u32 = 0x1;
pub const AOUT_CHANMODE_DOLBYSTEREO: u32 = 0x2;
pub const AOUT_CHANMODE_BINAURAL: u32 = 0x4;
pub const AOUT_CHANMODE_KARAOKE: u32 = 0x8;

/// Default `acmod` -> VLC channel mask table (`p_acmod` in `vlc_a52_header_Parse`).
pub const VLC_A52_ACMOD_CHANNELS: [VlcChannelMask; 8] = [
    AOUT_CHANS_2_0,
    AOUT_CHAN_CENTER,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_3_0_BACK, // 2F1R
    AOUT_CHANS_4_0_BACK, // 3F1R
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
];

/// Sample rates indexed by `fscod` (`pi_fscod_samplerates` in `vlc_a52_header_Parse`).
pub const VLC_A52_FSCOD_SAMPLERATES: [u32; 3] = [48000, 44100, 32000];

/// AC-3 Table 5.18 Frame Size Code Table (`ppi_frmsizcod_fscod_sizes`), indexed by `[frmsizcod][2 - fscod]`.
/// Columns correspond to 32 kHz (`2 - 2`), 44.1 kHz (`2 - 1`), and 48 kHz (`2 - 0`) in 16-bit words.
const AC3_FRMSIZCOD_FSCOD_SIZES: [[u16; 3]; 38] = [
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

/// AC-3 nominal bitrates in kbps indexed by `frmsizcod >> 1`.
const AC3_FRMSIZCOD_BITRATES: [u16; 19] = [
    32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576, 640,
];

/// Number of audio blocks per syncframe indexed by `numblkscod`.
const EAC3_NUM_BLKS_COD: [u8; 4] = [1, 2, 3, 6];

/// E-AC-3 stream type (`strmtyp` in `struct vlc_a52_bitstream_info::eac3`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum Eac3StreamType {
    #[default]
    Independent = 0,
    Dependent = 1,
    Ac3Convert = 2,
    Reserved = 3,
}

impl From<u8> for Eac3StreamType {
    fn from(value: u8) -> Self {
        match value {
            0 => Self::Independent,
            1 => Self::Dependent,
            2 => Self::Ac3Convert,
            _ => Self::Reserved,
        }
    }
}

/// E-AC-3 specific bitstream info fields.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcA52Eac3Info {
    pub strmtyp: Eac3StreamType,
    pub i_frmsiz: u16,
    pub i_fscod2: u8,
    pub i_numblkscod: u8,
    pub i_substreamid: u8,
}

/// AC-3 specific bitstream info fields.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcA52Ac3Info {
    pub i_dsurmod: u8,
}

/// Codec-specific union payload for [`VlcA52BitstreamInfo`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcA52SpecificInfo {
    Ac3(VlcA52Ac3Info),
    Eac3(VlcA52Eac3Info),
}

impl Default for VlcA52SpecificInfo {
    fn default() -> Self {
        Self::Ac3(VlcA52Ac3Info::default())
    }
}

/// AC-3 / E-AC-3 bitstream info (`struct vlc_a52_bitstream_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcA52BitstreamInfo {
    pub i_fscod: u8,
    pub i_frmsizcod: u8,
    pub i_bsid: u8,
    pub i_bsmod: u8,
    pub i_acmod: u8,
    pub i_lfeon: u8,
    pub specific: VlcA52SpecificInfo,
}

impl VlcA52BitstreamInfo {
    /// Returns the AC-3 specific info when this bitstream is AC-3.
    pub fn ac3(&self) -> Option<&VlcA52Ac3Info> {
        match &self.specific {
            VlcA52SpecificInfo::Ac3(info) => Some(info),
            VlcA52SpecificInfo::Eac3(_) => None,
        }
    }

    /// Returns the E-AC-3 specific info when this bitstream is E-AC-3.
    pub fn eac3(&self) -> Option<&VlcA52Eac3Info> {
        match &self.specific {
            VlcA52SpecificInfo::Eac3(info) => Some(info),
            VlcA52SpecificInfo::Ac3(_) => None,
        }
    }
}

/// Parsed AC-3 or E-AC-3 frame header (`vlc_a52_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcA52Header {
    pub b_eac3: bool,
    pub i_channels: u32,
    pub i_channels_conf: VlcChannelMask,
    pub i_chan_mode: u32,
    pub i_rate: u32,
    pub i_bitrate: u32,
    pub i_size: u32,
    pub i_samples: u32,
    pub bs: VlcA52BitstreamInfo,
    pub i_blocks_per_sync_frame: u8,
}

/// Safe pure-Rust MSB-first bit reader matching `bs_t` in `include/vlc_bits.h`.
struct BitReader<'a> {
    data: &'a [u8],
    next_byte: usize,
    current_byte: u8,
    left: u8,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            next_byte: 0,
            current_byte: 0,
            left: 0,
            error: false,
        }
    }

    fn refill(&mut self) -> bool {
        if self.left == 0 {
            if self.next_byte >= self.data.len() {
                return false;
            }
            self.current_byte = self.data[self.next_byte];
            self.next_byte += 1;
            self.left = 8;
        }
        true
    }

    fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        if !self.refill() {
            self.error = true;
            return;
        }
        if count > self.left as usize {
            count -= self.left as usize;
            self.left = 0;
            let bytes = count / 8;
            if bytes > 0 {
                if self.next_byte + bytes > self.data.len() {
                    self.next_byte = self.data.len();
                    self.error = true;
                    return;
                }
                self.next_byte += bytes;
            }
            let rem = (count % 8) as u8;
            if rem > 0 {
                if self.refill() {
                    self.left = 8 - rem;
                } else {
                    self.error = true;
                }
            }
        } else {
            self.left -= count as u8;
        }
    }

    fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0u8;
        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }

        let mut result = 0u32;
        while count > 0 {
            if !self.refill() {
                self.error = true;
                break;
            }
            if self.left > count {
                let mask = (1u32 << count) - 1;
                let shr = self.left - count;
                result |= ((self.current_byte as u32) >> shr) & mask;
                self.left -= count;
                break;
            } else {
                let mask = (1u32 << self.left) - 1;
                let shr = count - self.left;
                if shr < 32 {
                    result |= ((self.current_byte as u32) & mask) << shr;
                }
                count -= self.left;
                self.left = 0;
            }
        }

        if drop_bits > 0 {
            self.skip(drop_bits as usize);
        }
        result
    }

    fn read1(&mut self) -> u32 {
        if !self.refill() {
            self.error = true;
            return 0;
        }
        self.left -= 1;
        ((self.current_byte >> self.left) & 0x01) as u32
    }

    fn align(&mut self) {
        if self.left % 8 != 0 {
            self.left = 0;
        }
    }
}

/// Parses AC-3 sync info starting after the 2-byte syncword and 2-byte CRC1
/// (`vlc_a52_ParseAc3BitstreamInfo`).
pub fn vlc_a52_parse_ac3_bitstream_info(buf: &[u8]) -> VlcResult<VlcA52BitstreamInfo> {
    let mut s = BitReader::new(buf);

    // cf. AC-3 spec 5.3.2
    let i_fscod = s.read(2) as u8;
    if i_fscod == 3 {
        return Err(VlcError::Generic("invalid AC-3 fscod (3)".into()));
    }
    let i_frmsizcod = s.read(6) as u8;
    if i_frmsizcod >= 38 {
        return Err(VlcError::Generic("invalid AC-3 frmsizcod (>= 38)".into()));
    }
    let i_bsid = s.read(5) as u8;
    let i_bsmod = s.read(3) as u8;
    let i_acmod = s.read(3) as u8;
    if (i_acmod & 0x1) != 0 && i_acmod != 0x1 {
        // if 3 front channels
        s.skip(2); // i_cmixlev
    }
    if (i_acmod & 0x4) != 0 {
        // if a surround channel exists
        s.skip(2); // i_surmixlev
    }
    // if in 2/0 mode
    let i_dsurmod = if i_acmod == 0x2 { s.read(2) as u8 } else { 0 };
    let i_lfeon = s.read(1) as u8;

    Ok(VlcA52BitstreamInfo {
        i_fscod,
        i_frmsizcod,
        i_bsid,
        i_bsmod,
        i_acmod,
        i_lfeon,
        specific: VlcA52SpecificInfo::Ac3(VlcA52Ac3Info { i_dsurmod }),
    })
}

/// Parses an AC-3 header from a frame buffer starting at the `0x0b 0x77` syncword
/// (`vlc_a52_header_ParseAc3`).
pub fn vlc_a52_header_parse_ac3(
    buf: &[u8],
    acmod_map: &[VlcChannelMask; 8],
    fscod_samplerates: &[u32; 3],
) -> VlcResult<VlcA52Header> {
    if buf.len() < VLC_A52_MIN_HEADER_SIZE {
        return Err(VlcError::InvalidArg("AC-3 buffer smaller than minimum header size".into()));
    }

    // Start code (2 bytes) + CRC (2 bytes) skipped before BSI
    let bs = vlc_a52_parse_ac3_bitstream_info(&buf[4..VLC_A52_MIN_HEADER_SIZE])?;
    let ac3_info = bs.ac3().copied().unwrap_or_default();

    let mut channels_conf = acmod_map[bs.i_acmod as usize];
    let mut chan_mode = 0u32;
    if ac3_info.i_dsurmod == 2 {
        chan_mode |= AOUT_CHANMODE_DOLBYSTEREO;
    }
    if bs.i_acmod == 0 {
        chan_mode |= AOUT_CHANMODE_DUALMONO;
    }
    if bs.i_bsmod == 7 && bs.i_acmod >= 3 {
        chan_mode |= AOUT_CHANMODE_KARAOKE;
    }

    if bs.i_lfeon != 0 {
        channels_conf |= AOUT_CHAN_LFE;
    }

    let channels = channels_conf.count_ones();
    let rate_shift = bs.i_bsid.clamp(8, 11) - 8;
    let bitrate = (AC3_FRMSIZCOD_BITRATES[(bs.i_frmsizcod >> 1) as usize] as u32 * 1000) >> rate_shift;
    let rate = fscod_samplerates[bs.i_fscod as usize] >> rate_shift;
    let size = AC3_FRMSIZCOD_FSCOD_SIZES[bs.i_frmsizcod as usize][2 - bs.i_fscod as usize] as u32 * 2;
    let blocks_per_sync_frame = 6u8;
    let samples = blocks_per_sync_frame as u32 * 256;

    Ok(VlcA52Header {
        b_eac3: false,
        i_channels: channels,
        i_channels_conf: channels_conf,
        i_chan_mode: chan_mode,
        i_rate: rate,
        i_bitrate: bitrate,
        i_size: size,
        i_samples: samples,
        bs,
        i_blocks_per_sync_frame: blocks_per_sync_frame,
    })
}

/// Parses E-AC-3 sync info starting after the 2-byte syncword
/// (`vlc_a52_ParseEac3BitstreamInfo`).
pub fn vlc_a52_parse_eac3_bitstream_info(buf: &[u8]) -> VlcResult<VlcA52BitstreamInfo> {
    let mut s = BitReader::new(buf);

    let strmtyp = Eac3StreamType::from(s.read(2) as u8);
    let i_substreamid = s.read(3) as u8;

    let i_frmsiz = s.read(11) as u16;
    if i_frmsiz < 2 {
        return Err(VlcError::Generic("invalid E-AC-3 frmsiz (< 2)".into()));
    }

    let i_fscod = s.read(2) as u8;
    let (i_fscod2, i_numblkscod) = if i_fscod == 0x03 {
        let fscod2 = s.read(2) as u8;
        if fscod2 == 0x03 {
            return Err(VlcError::Generic("invalid E-AC-3 fscod2 (3)".into()));
        }
        (fscod2, 0x03u8)
    } else {
        (0u8, s.read(2) as u8)
    };

    let i_acmod = s.read(3) as u8;
    let i_lfeon = s.read1() as u8;
    let i_bsid = s.read(5) as u8;

    let mut info = VlcA52BitstreamInfo {
        i_fscod,
        i_frmsizcod: 0,
        i_bsid,
        i_bsmod: 0,
        i_acmod,
        i_lfeon,
        specific: VlcA52SpecificInfo::Eac3(VlcA52Eac3Info {
            strmtyp,
            i_frmsiz,
            i_fscod2,
            i_numblkscod,
            i_substreamid,
        }),
    };

    if buf.len() <= VLC_A52_MIN_HEADER_SIZE {
        info.i_bsmod = 0;
        return Ok(info);
    }

    s.skip(5); // dialnorm
    if s.read1() != 0 {
        s.skip(8); // compr
    }

    if i_acmod == 0x00 {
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
        if i_acmod > 0x02 {
            s.skip(2); // dmixmod
            if (i_acmod & 0x01) != 0 {
                s.skip(6); // ltrtcmixlev + lorocmixlev
            }
            if (i_acmod & 0x04) != 0 {
                s.skip(6); // ltrtsurmixlev + lorosurmixlev
            }
        }

        if i_lfeon != 0 && s.read1() != 0 {
            s.skip(5); // lfemixlevcode
        }

        if strmtyp == Eac3StreamType::Independent {
            if s.read1() != 0 {
                s.skip(6); // pgmscl
            }
            if i_acmod == 0x00 && s.read1() != 0 {
                s.skip(6); // pgmscl2
            }
            if s.read1() != 0 {
                s.skip(6); // extpgmscl
            }
            let i_mixdef = s.read(2) as u8;
            if i_mixdef == 0x01 {
                s.skip(5); // premixcmpsel + drcsrc + premixcmpscl
            } else if i_mixdef == 0x02 {
                s.skip(12); // mixdata
            } else if i_mixdef == 0x03 {
                let mixdeflen = s.read(5) as usize + 2;
                for _ in 0..mixdeflen {
                    s.skip(8);
                }
                s.align();
            }
            if i_acmod < 0x02 {
                if s.read1() != 0 {
                    s.skip(14); // panmean + paninfo
                }
                if i_acmod == 0x00 && s.read1() != 0 {
                    s.skip(14); // panmean2 + paninfo2
                }
            }
            if s.read1() != 0 {
                const BLKS_PER_SYNC_FRAME: [usize; 4] = [1, 1, 2, 6];
                let nb = BLKS_PER_SYNC_FRAME[(i_numblkscod as usize) & 0x03];
                for _ in 0..nb {
                    if i_numblkscod == 0x00 {
                        s.skip(5); // blkmixcfginfo[N]
                    }
                }
            }
        }
    }

    if s.read1() != 0 {
        // infomdate
        info.i_bsmod = s.read(3) as u8;
    } else {
        info.i_bsmod = 0;
    }

    Ok(info)
}

/// Parses an E-AC-3 header from a frame buffer starting at the `0x0b 0x77` syncword
/// (`vlc_a52_header_ParseEac3`).
pub fn vlc_a52_header_parse_eac3(
    buf: &[u8],
    acmod_map: &[VlcChannelMask; 8],
    fscod_samplerates: &[u32; 3],
) -> VlcResult<VlcA52Header> {
    if buf.len() < VLC_A52_MIN_HEADER_SIZE {
        return Err(VlcError::InvalidArg("E-AC-3 buffer smaller than minimum header size".into()));
    }

    // Start code (2 bytes) skipped before BSI
    let bs = vlc_a52_parse_eac3_bitstream_info(&buf[2..VLC_A52_MIN_HEADER_SIZE])?;
    let eac3 = bs.eac3().copied().unwrap_or_default();

    let size = 2 * (eac3.i_frmsiz as u32 + 1);
    let (rate, blocks_per_sync_frame) = if bs.i_fscod == 0x03 {
        (fscod_samplerates[eac3.i_fscod2 as usize] / 2, 6u8)
    } else {
        (
            fscod_samplerates[bs.i_fscod as usize],
            EAC3_NUM_BLKS_COD[eac3.i_numblkscod as usize],
        )
    };

    let mut channels_conf = acmod_map[bs.i_acmod as usize];
    let chan_mode = if bs.i_acmod == 0 { AOUT_CHANMODE_DUALMONO } else { 0 };
    if bs.i_lfeon != 0 {
        channels_conf |= AOUT_CHAN_LFE;
    }

    let channels = channels_conf.count_ones();
    let samples = blocks_per_sync_frame as u32 * 256;
    let bitrate = ((8u64 * size as u64 * rate as u64) / samples as u64) as u32;

    Ok(VlcA52Header {
        b_eac3: true,
        i_channels: channels,
        i_channels_conf: channels_conf,
        i_chan_mode: chan_mode,
        i_rate: rate,
        i_bitrate: bitrate,
        i_size: size,
        i_samples: samples,
        bs,
        i_blocks_per_sync_frame: blocks_per_sync_frame,
    })
}

/// Parses an AC-3 or E-AC-3 frame header (`vlc_a52_header_Parse`).
///
/// Only recognizes big-endian bitstreams starting with `0x0b, 0x77`.
pub fn vlc_a52_header_parse(buffer: &[u8]) -> VlcResult<VlcA52Header> {
    if buffer.len() < VLC_A52_MIN_HEADER_SIZE {
        return Err(VlcError::Generic("A/52 buffer too short".into()));
    }

    // Check syncword
    if buffer[0] != 0x0b || buffer[1] != 0x77 {
        return Err(VlcError::Generic("invalid A/52 syncword".into()));
    }

    // Check bsid (cf. Annex E 2.3.1.6 of AC-3 spec)
    let bsid = buffer[5] >> 3;
    if bsid <= 10 {
        vlc_a52_header_parse_ac3(buffer, &VLC_A52_ACMOD_CHANNELS, &VLC_A52_FSCOD_SAMPLERATES)
    } else if bsid <= 16 {
        vlc_a52_header_parse_eac3(buffer, &VLC_A52_ACMOD_CHANNELS, &VLC_A52_FSCOD_SAMPLERATES)
    } else {
        Err(VlcError::Generic("unsupported A/52 bsid (> 16)".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ac3_5_1_48khz_448kbps() {
        // Syncword 0x0b77, CRC1 0x0000, fscod=0 (48k), frmsizcod=30 (448kbps),
        // bsid=8, bsmod=0, acmod=7 (5ch), cmixlev=0, surmixlev=0, lfeon=1.
        let frame = [0x0b, 0x77, 0x00, 0x00, 0x1e, 0x40, 0xe1, 0x00];
        let hdr = vlc_a52_header_parse(&frame).expect("valid AC-3 5.1 header");

        assert!(!hdr.b_eac3);
        assert_eq!(hdr.i_rate, 48_000);
        assert_eq!(hdr.i_bitrate, 448_000);
        assert_eq!(hdr.i_size, 1792);
        assert_eq!(hdr.i_channels, 6);
        assert_eq!(hdr.i_channels_conf, AOUT_CHANS_5_0 | AOUT_CHAN_LFE);
        assert_eq!(hdr.i_chan_mode, 0);
        assert_eq!(hdr.i_blocks_per_sync_frame, 6);
        assert_eq!(hdr.i_samples, 1536);
        assert_eq!(hdr.bs.i_bsid, 8);
        assert_eq!(hdr.bs.i_acmod, 7);
        assert_eq!(hdr.bs.i_lfeon, 1);
    }

    #[test]
    fn parse_ac3_dolby_stereo_half_rate() {
        // fscod=1 (44.1k), frmsizcod=19 (160kbps -> 80kbps at bsid=9),
        // bsid=9 (rate_shift=1), bsmod=0, acmod=2 (2/0), dsurmod=2, lfeon=0.
        let frame = [0x0b, 0x77, 0x12, 0x34, 0x53, 0x48, 0x50, 0x00];
        let hdr = vlc_a52_header_parse(&frame).expect("valid AC-3 2/0 header");

        assert!(!hdr.b_eac3);
        assert_eq!(hdr.i_rate, 22_050);
        assert_eq!(hdr.i_bitrate, 80_000);
        assert_eq!(hdr.i_size, 698);
        assert_eq!(hdr.i_channels, 2);
        assert_eq!(hdr.i_chan_mode, AOUT_CHANMODE_DOLBYSTEREO);
        assert_eq!(hdr.bs.ac3().unwrap().i_dsurmod, 2);
    }

    #[test]
    fn parse_eac3_independent_5_1() {
        // strmtyp=0, substreamid=0, frmsiz=127 (size=256), fscod=0 (48k),
        // numblkscod=3 (6 blocks), acmod=7, lfeon=1, bsid=16.
        let frame = [0x0b, 0x77, 0x00, 0x7f, 0x3f, 0x80, 0x00, 0x00];
        let hdr = vlc_a52_header_parse(&frame).expect("valid E-AC-3 header");

        assert!(hdr.b_eac3);
        assert_eq!(hdr.i_size, 256);
        assert_eq!(hdr.i_rate, 48_000);
        assert_eq!(hdr.i_blocks_per_sync_frame, 6);
        assert_eq!(hdr.i_samples, 1536);
        assert_eq!(hdr.i_channels, 6);
        assert_eq!(hdr.i_bitrate, 64_000);
        let eac3 = hdr.bs.eac3().expect("E-AC-3 specific info");
        assert_eq!(eac3.strmtyp, Eac3StreamType::Independent);
        assert_eq!(eac3.i_frmsiz, 127);
    }

    #[test]
    fn parse_eac3_full_bsi_with_bsmod() {
        // 10-byte buffer (> VLC_A52_MIN_HEADER_SIZE) after syncword to exercise extended BSI path:
        // strmtyp=0, substreamid=1, frmsiz=199 (0x0c7), fscod=0, numblkscod=3, acmod=2, lfeon=0, bsid=16.
        // Byte0..3 (after syncword): 00_001_000 11000111 00_11_010_0 10000_...
        // Following bits: dialnorm(5)=00000, compre(1)=0, mixmdate(1)=0, infomdate(1)=1, bsmod(3)=101 (5)
        // Bitstream after bsid(5): 00000_0_0_1_101_00000 -> byte3 low 3 bits = 000, byte4 = 00001101 = 0x0d, byte5 = 0x00
        let bsi = [0x08, 0xc7, 0x34, 0x80, 0x0d, 0x00, 0x00, 0x00, 0x00];
        let info = vlc_a52_parse_eac3_bitstream_info(&bsi).expect("valid full E-AC-3 BSI");
        assert_eq!(info.i_bsid, 16);
        assert_eq!(info.i_bsmod, 5);
        assert_eq!(info.eac3().unwrap().i_substreamid, 1);
    }

    #[test]
    fn reject_invalid_headers() {
        assert!(vlc_a52_header_parse(&[0x0b, 0x77, 0, 0, 0, 0, 0]).is_err()); // too short
        assert!(vlc_a52_header_parse(&[0x0b, 0x76, 0, 0, 0, 0x40, 0, 0]).is_err()); // bad syncword
        assert!(vlc_a52_header_parse(&[0x0b, 0x77, 0, 0, 0xc0, 0x40, 0, 0]).is_err()); // fscod == 3
        assert!(vlc_a52_header_parse(&[0x0b, 0x77, 0, 0, 0x26, 0x40, 0, 0]).is_err()); // frmsizcod == 38
        assert!(vlc_a52_header_parse(&[0x0b, 0x77, 0, 0, 0x00, 0x88, 0, 0]).is_err()); // bsid == 17
        assert!(vlc_a52_header_parse(&[0x0b, 0x77, 0x00, 0x01, 0x3f, 0x80, 0, 0]).is_err()); // eac3 frmsiz < 2
    }
}
