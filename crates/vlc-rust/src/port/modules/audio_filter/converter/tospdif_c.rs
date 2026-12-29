//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/converter/tospdif.c`.
//!
//! Encapsulates AC-3 (A/52), E-AC-3, MLP / Dolby TrueHD, DTS, and DTS-HD
//! compressed audio frames into IEC 61937 S/PDIF packets (`spdi` / `spdb`).
//!
//! Upstream provenance: `modules/audio_filter/converter/tospdif.c`
//! Copyright (C) 2002, 2006-2016 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// Size of the IEC 61937 burst preamble (4 x 16-bit words = 8 bytes).
pub const SPDIF_HEADER_SIZE: usize = 8;

/// Standard size of an S/PDIF frame in bytes (`AOUT_SPDIF_SIZE`).
pub const AOUT_SPDIF_SIZE: usize = 6144;

/// Number of PCM samples per A/52 (AC-3) frame (`A52_FRAME_NB`).
pub const A52_FRAME_NB: usize = 1536;

/// Byte spacing per TrueHD sub-frame inside a 61440-byte MAT container.
pub const TRUEHD_FRAME_OFFSET: usize = 2560;

/// Total size in bytes of a MAT-encapsulated TrueHD S/PDIF packet.
pub const TRUEHD_MAT_FRAME_SIZE: usize = 61440;

/// IEC 61937 burst-info `Pa` syncword 1.
pub const IEC61937_SYNCWORD1: u16 = 0xf872;

/// IEC 61937 burst-info `Pb` syncword 2.
pub const IEC61937_SYNCWORD2: u16 = 0x4e1f;

/// IEC 61937 data-type codes (`Pc` low 5/7 bits).
pub const IEC61937_AC3: u16 = 0x01;
pub const IEC61937_EAC3: u16 = 0x15;
pub const IEC61937_TRUEHD: u16 = 0x16;
pub const IEC61937_DTS1: u16 = 0x0B;
pub const IEC61937_DTS2: u16 = 0x0C;
pub const IEC61937_DTS3: u16 = 0x0D;
pub const IEC61937_DTSHD: u16 = 0x11;

/// Supported input and output VLC FourCC codec identifiers.
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");

/// Minimum A/52 header size required for parsing (`VLC_A52_MIN_HEADER_SIZE`).
const VLC_A52_MIN_HEADER_SIZE: usize = 8;

/// Minimum DTS header size required for parsing (`VLC_DTS_HEADER_SIZE`).
const VLC_DTS_HEADER_SIZE: usize = 14;

/// Audio stream format descriptor matching the `audio_format_t` fields used by `tospdif.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SpdifAudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub bytes_per_frame: u32,
}

impl SpdifAudioFormat {
    pub const fn new(format: VlcFourcc, rate: u32, bytes_per_frame: u32) -> Self {
        Self {
            format,
            rate,
            bytes_per_frame,
        }
    }
}

/// Internal per-packetizer result matching `SPDIF_SUCCESS`, `SPDIF_MORE_DATA`, `SPDIF_ERROR`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SpdifStatus {
    Success,
    MoreData,
    Error,
}

/// Codec-specific accumulation state corresponding to the `filter_sys_t` union.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CodecState {
    None,
    Eac3 { nb_blocks: u32 },
    TrueHd { frame_count: u32 },
    DtsHd { skip: bool },
}

/// E-AC-3 stream type (`strmtyp` in A/52 Annex E).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Eac3StreamType {
    Independent = 0,
    Dependent = 1,
    Ac3Convert = 2,
    Reserved = 3,
}

/// Parsed AC-3 / E-AC-3 syncframe header (`vlc_a52_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct A52Header {
    pub b_eac3: bool,
    pub rate: u32,
    pub bitrate: u32,
    pub size: usize,
    pub samples: u32,
    pub bsmod: u8,
    pub blocks_per_sync_frame: u8,
    pub eac3_strmtyp: Eac3StreamType,
}

/// DTS syncword variants (`enum vlc_dts_syncword_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DtsSyncword {
    None,
    CoreBe,
    CoreLe,
    Core14BitsBe,
    Core14BitsLe,
    Substream,
    SubstreamLbr,
}

/// Parsed DTS frame header (`vlc_dts_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DtsHeader {
    pub syncword: DtsSyncword,
    pub rate: u32,
    pub bitrate: u32,
    pub frame_size: usize,
    pub frame_length: u32,
    pub substream_header_size: u32,
}

/// Big-endian bit reader matching VLC's `bs_t` subset needed by A/52 and DTS parsers.
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn read_bits(&mut self, count: u8) -> Option<u32> {
        if count == 0 {
            return Some(0);
        }
        if count > 32 {
            return None;
        }
        let total_bits = self.data.len().checked_mul(8)?;
        if self.bit_pos.checked_add(count as usize)? > total_bits {
            return None;
        }
        let mut val = 0u32;
        for _ in 0..count {
            let byte = self.data[self.bit_pos >> 3];
            let bit = (byte >> (7 - (self.bit_pos & 7))) & 1;
            val = (val << 1) | (bit as u32);
            self.bit_pos += 1;
        }
        Some(val)
    }

    fn read_bit(&mut self) -> Option<u8> {
        self.read_bits(1).map(|v| v as u8)
    }

    fn skip_bits(&mut self, count: usize) -> Option<()> {
        let total_bits = self.data.len().checked_mul(8)?;
        let next = self.bit_pos.checked_add(count)?;
        if next > total_bits {
            return None;
        }
        self.bit_pos = next;
        Some(())
    }
}

/// Aligns `value` up to the next multiple of `align` (power of two), matching `vlc_align`.
#[inline]
pub const fn vlc_align(value: usize, align: usize) -> usize {
    (value + align - 1) & !(align - 1)
}

/// Parses an AC-3 or E-AC-3 big-endian syncframe header (`vlc_a52_header_Parse`).
pub fn parse_a52_header(buf: &[u8]) -> VlcResult<A52Header> {
    const FSCOD_SAMPLERATES: [u32; 3] = [48000, 44100, 32000];
    const FRMSIZCOD_FSLUT: [[u16; 3]; 38] = [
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
    const FRMSIZCOD_BITRATES: [u32; 19] = [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576, 640,
    ];

    if buf.len() < VLC_A52_MIN_HEADER_SIZE {
        return Err(VlcError::Generic("A/52 buffer too short".into()));
    }
    if buf[0] != 0x0b || buf[1] != 0x77 {
        return Err(VlcError::Generic("invalid A/52 syncword".into()));
    }

    let bsid = buf[5] >> 3;
    if bsid <= 10 {
        let mut s = BitReader::new(&buf[4..VLC_A52_MIN_HEADER_SIZE]);
        let fscod = s
            .read_bits(2)
            .ok_or_else(|| VlcError::Generic("truncated AC-3 fscod".into()))?
            as usize;
        if fscod == 3 {
            return Err(VlcError::Generic("invalid AC-3 fscod".into()));
        }
        let frmsizcod = s
            .read_bits(6)
            .ok_or_else(|| VlcError::Generic("truncated AC-3 frmsizcod".into()))?
            as usize;
        if frmsizcod >= 38 {
            return Err(VlcError::Generic("invalid AC-3 frmsizcod".into()));
        }
        let parsed_bsid = s
            .read_bits(5)
            .ok_or_else(|| VlcError::Generic("truncated AC-3 bsid".into()))?
            as u8;
        let bsmod = s
            .read_bits(3)
            .ok_or_else(|| VlcError::Generic("truncated AC-3 bsmod".into()))?
            as u8;

        let rate_shift = parsed_bsid.clamp(8, 11) - 8;
        let bitrate = (FRMSIZCOD_BITRATES[frmsizcod >> 1] * 1000) >> rate_shift;
        let rate = FSCOD_SAMPLERATES[fscod] >> rate_shift;
        let size = (FRMSIZCOD_FSLUT[frmsizcod][2 - fscod] as usize) * 2;
        let blocks_per_sync_frame = 6u8;
        let samples = (blocks_per_sync_frame as u32) * 256;

        Ok(A52Header {
            b_eac3: false,
            rate,
            bitrate,
            size,
            samples,
            bsmod,
            blocks_per_sync_frame,
            eac3_strmtyp: Eac3StreamType::Independent,
        })
    } else if bsid <= 16 {
        let mut s = BitReader::new(&buf[2..VLC_A52_MIN_HEADER_SIZE]);
        let strmtyp_raw = s
            .read_bits(2)
            .ok_or_else(|| VlcError::Generic("truncated E-AC-3 strmtyp".into()))?;
        let eac3_strmtyp = match strmtyp_raw {
            0 => Eac3StreamType::Independent,
            1 => Eac3StreamType::Dependent,
            2 => Eac3StreamType::Ac3Convert,
            _ => Eac3StreamType::Reserved,
        };
        let _substreamid = s
            .read_bits(3)
            .ok_or_else(|| VlcError::Generic("truncated E-AC-3 substreamid".into()))?;
        let frmsiz = s
            .read_bits(11)
            .ok_or_else(|| VlcError::Generic("truncated E-AC-3 frmsiz".into()))?;
        if frmsiz < 2 {
            return Err(VlcError::Generic("invalid E-AC-3 frmsiz".into()));
        }
        let fscod = s
            .read_bits(2)
            .ok_or_else(|| VlcError::Generic("truncated E-AC-3 fscod".into()))?
            as usize;
        let (fscod2, numblkscod) = if fscod == 0x03 {
            let f2 = s
                .read_bits(2)
                .ok_or_else(|| VlcError::Generic("truncated E-AC-3 fscod2".into()))?
                as usize;
            if f2 == 0x03 {
                return Err(VlcError::Generic("invalid E-AC-3 fscod2".into()));
            }
            (f2, 0x03usize)
        } else {
            let nb = s
                .read_bits(2)
                .ok_or_else(|| VlcError::Generic("truncated E-AC-3 numblkscod".into()))?
                as usize;
            (0usize, nb)
        };
        let _acmod = s
            .read_bits(3)
            .ok_or_else(|| VlcError::Generic("truncated E-AC-3 acmod".into()))?;
        let _lfeon = s
            .read_bit()
            .ok_or_else(|| VlcError::Generic("truncated E-AC-3 lfeon".into()))?;
        let _bsid = s
            .read_bits(5)
            .ok_or_else(|| VlcError::Generic("truncated E-AC-3 bsid".into()))?;

        let size = 2 * (frmsiz as usize + 1);
        let (rate, blocks_per_sync_frame) = if fscod == 0x03 {
            (FSCOD_SAMPLERATES[fscod2] / 2, 6u8)
        } else {
            const NUMBLKSCOD: [u8; 4] = [1, 2, 3, 6];
            (FSCOD_SAMPLERATES[fscod], NUMBLKSCOD[numblkscod])
        };
        let samples = (blocks_per_sync_frame as u32) * 256;
        let bitrate = ((8u64 * (size as u64) * (rate as u64))
            / ((blocks_per_sync_frame as u64) * 256)) as u32;

        Ok(A52Header {
            b_eac3: true,
            rate,
            bitrate,
            size,
            samples,
            bsmod: 0,
            blocks_per_sync_frame,
            eac3_strmtyp,
        })
    } else {
        Err(VlcError::Generic("unsupported A/52 bsid".into()))
    }
}

fn dts_header_get_syncword(buf: &[u8]) -> DtsSyncword {
    if buf.len() < 6 {
        return DtsSyncword::None;
    }
    let head = &buf[..4];
    if head == [0x7F, 0xFE, 0x80, 0x01] {
        DtsSyncword::CoreBe
    } else if head == [0xFE, 0x7F, 0x01, 0x80] {
        DtsSyncword::CoreLe
    } else if head == [0x64, 0x58, 0x20, 0x25] {
        DtsSyncword::Substream
    } else if head == [0x1F, 0xFF, 0xE8, 0x00] && buf[4] == 0x07 && (buf[5] & 0xf0) == 0xf0 {
        DtsSyncword::Core14BitsBe
    } else if head == [0xFF, 0x1F, 0x00, 0xE8] && (buf[4] & 0xf0) == 0xf0 && buf[5] == 0x07 {
        DtsSyncword::Core14BitsLe
    } else if head == [0x0A, 0x80, 0x19, 0x21] {
        DtsSyncword::SubstreamLbr
    } else {
        DtsSyncword::None
    }
}

fn buf_le_to_be(out: &mut [u8], src: &[u8]) {
    let pairs = src.len().min(out.len()) / 2;
    for i in 0..pairs {
        out[i * 2] = src[i * 2 + 1];
        out[i * 2 + 1] = src[i * 2];
    }
}

fn buf_14_to_16(out: &mut [u8], src: &[u8], in_le: bool, out_le: bool) -> Option<usize> {
    let i_le = usize::from(in_le);
    let o_le = usize::from(out_le);
    let mut cur: u8 = 0;
    let mut bits_out: u8 = 0;
    let mut i_out: usize = 0;

    for i in 0..src.len() {
        let (mut tmp, mut bits_in): (u8, u8) = if i % 2 != 0 {
            let idx = i.checked_sub(i_le)?;
            (*src.get(idx)?, 8)
        } else {
            let idx = i.checked_add(i_le)?;
            (*src.get(idx)? & 0x3F, 6)
        };

        if bits_out < 8 {
            let need = (8 - bits_out).min(bits_in);
            cur = cur.wrapping_shl(need as u32) | (tmp >> (bits_in - need));
            let rem = bits_in - need;
            tmp = if rem == 0 {
                0
            } else {
                tmp & ((1u8 << rem) - 1)
            };
            bits_in -= need;
            bits_out += need;
        }

        if bits_out == 8 {
            let out_idx = if i_out % 2 != 0 {
                i_out.checked_sub(o_le)?
            } else {
                i_out.checked_add(o_le)?
            };
            *out.get_mut(out_idx)? = cur;
            cur = 0;
            bits_out = 0;
            i_out += 1;
        }

        bits_out += bits_in;
        cur = cur.wrapping_shl(bits_in as u32) | tmp;
    }

    Some(i_out)
}

fn dca_get_samplerate(sfreq: u8) -> u32 {
    const DCA_SAMPLERATES: [u32; 16] = [
        0, 8000, 16000, 32000, 0, 0, 11025, 22050, 44100, 0, 0, 12000, 24000, 48000, 96000, 192000,
    ];
    DCA_SAMPLERATES.get(sfreq as usize).copied().unwrap_or(0)
}

fn dca_get_bitrate(rate: u8) -> u32 {
    const DCA_BITRATES: [u32; 32] = [
        32000, 56000, 64000, 96000, 112000, 128000, 192000, 224000, 256000, 320000, 384000,
        448000, 512000, 576000, 640000, 768000, 896000, 1024000, 1152000, 1280000, 1344000,
        1408000, 1411200, 1472000, 1536000, 1920000, 2048000, 3072000, 3840000, 0, 0, 0,
    ];
    DCA_BITRATES.get(rate as usize).copied().unwrap_or(0)
}

fn dts_header_parse_substream(buf: &[u8]) -> VlcResult<DtsHeader> {
    let mut s = BitReader::new(&buf[..VLC_DTS_HEADER_SIZE]);
    s.skip_bits(32 + 8 + 2)
        .ok_or_else(|| VlcError::Generic("truncated DTS substream".into()))?;
    let header_size_type = s
        .read_bit()
        .ok_or_else(|| VlcError::Generic("truncated DTS substream".into()))?;
    let (ext_ss_header_size, exss_fsize) = if header_size_type == 0 {
        let h = s
            .read_bits(8)
            .ok_or_else(|| VlcError::Generic("truncated DTS substream".into()))?;
        let f = s
            .read_bits(16)
            .ok_or_else(|| VlcError::Generic("truncated DTS substream".into()))?;
        (h, f)
    } else {
        let h = s
            .read_bits(12)
            .ok_or_else(|| VlcError::Generic("truncated DTS substream".into()))?;
        let f = s
            .read_bits(20)
            .ok_or_else(|| VlcError::Generic("truncated DTS substream".into()))?;
        (h, f)
    };
    Ok(DtsHeader {
        syncword: DtsSyncword::Substream,
        rate: 0,
        bitrate: 0,
        frame_size: exss_fsize as usize + 1,
        frame_length: 0,
        substream_header_size: ext_ss_header_size + 1,
    })
}

fn dts_header_parse_lbr_ext_substream(buf: &[u8]) -> VlcResult<DtsHeader> {
    const LBR_SAMPLERATES: [u32; 13] = [
        8000, 16000, 32000, 0, 0, 22050, 44100, 0, 0, 0, 12000, 24000, 48000,
    ];
    let mut s = BitReader::new(&buf[..VLC_DTS_HEADER_SIZE]);
    s.skip_bits(32)
        .ok_or_else(|| VlcError::Generic("truncated DTS LBR".into()))?;
    let fmt_info_code = s
        .read_bits(8)
        .ok_or_else(|| VlcError::Generic("truncated DTS LBR".into()))?;
    if fmt_info_code != 0x02 {
        return Err(VlcError::Generic("unexpected DTS LBR info code".into()));
    }
    let rate_idx = s
        .read_bits(8)
        .ok_or_else(|| VlcError::Generic("truncated DTS LBR rate".into()))?
        as usize;
    let rate = *LBR_SAMPLERATES
        .get(rate_idx)
        .ok_or_else(|| VlcError::Generic("invalid DTS LBR samplerate".into()))?;
    let frame_length = if rate < 16000 {
        1024
    } else if rate < 32000 {
        2048
    } else {
        4096
    };
    s.skip_bits(16 + 16 + 8)
        .ok_or_else(|| VlcError::Generic("truncated DTS LBR fields".into()))?;
    let ms_nybbles = s
        .read_bits(8)
        .ok_or_else(|| VlcError::Generic("truncated DTS LBR bitrate".into()))?;
    s.skip_bits(16)
        .ok_or_else(|| VlcError::Generic("truncated DTS LBR fields".into()))?;
    let lsw = s
        .read_bits(16)
        .ok_or_else(|| VlcError::Generic("truncated DTS LBR bitrate".into()))?;
    let bitrate = lsw | ((ms_nybbles & 0xF0) << 12);

    Ok(DtsHeader {
        syncword: DtsSyncword::SubstreamLbr,
        rate,
        bitrate,
        frame_size: 0,
        frame_length,
        substream_header_size: 0,
    })
}

fn dts_header_parse_core(syncword: DtsSyncword, buf: &[u8]) -> VlcResult<DtsHeader> {
    let mut s = BitReader::new(&buf[..VLC_DTS_HEADER_SIZE]);
    s.skip_bits(32 + 1 + 5 + 1)
        .ok_or_else(|| VlcError::Generic("truncated DTS core header".into()))?;
    let nblks = s
        .read_bits(7)
        .ok_or_else(|| VlcError::Generic("truncated DTS nblks".into()))?;
    if nblks < 5 {
        return Err(VlcError::Generic("invalid DTS nblks".into()));
    }
    let fsize = s
        .read_bits(14)
        .ok_or_else(|| VlcError::Generic("truncated DTS fsize".into()))?;
    if fsize < 95 {
        return Err(VlcError::Generic("invalid DTS fsize".into()));
    }
    let amode = s
        .read_bits(6)
        .ok_or_else(|| VlcError::Generic("truncated DTS amode".into()))?;
    if amode >= 0x10 {
        return Err(VlcError::Generic("unsupported DTS amode".into()));
    }
    let sfreq = s
        .read_bits(4)
        .ok_or_else(|| VlcError::Generic("truncated DTS sfreq".into()))? as u8;
    let rate_code = s
        .read_bits(5)
        .ok_or_else(|| VlcError::Generic("truncated DTS rate".into()))? as u8;

    let rate = dca_get_samplerate(sfreq);
    let bitrate = dca_get_bitrate(rate_code);
    let mut frame_size = fsize as usize + 1;
    if matches!(
        syncword,
        DtsSyncword::Core14BitsLe | DtsSyncword::Core14BitsBe
    ) {
        frame_size = frame_size * 16 / 14;
    }
    let frame_length = (nblks + 1) * 32;

    if rate == 0 || frame_size == 0 || frame_length == 0 {
        return Err(VlcError::Generic("invalid DTS core parameters".into()));
    }

    Ok(DtsHeader {
        syncword,
        rate,
        bitrate,
        frame_size,
        frame_length,
        substream_header_size: 0,
    })
}

/// Parses a DTS core or substream header (`vlc_dts_header_Parse`).
pub fn parse_dts_header(buf: &[u8]) -> VlcResult<DtsHeader> {
    if buf.len() < VLC_DTS_HEADER_SIZE {
        return Err(VlcError::Generic("DTS buffer too short".into()));
    }
    let syncword = dts_header_get_syncword(buf);
    match syncword {
        DtsSyncword::None => Err(VlcError::Generic("invalid DTS syncword".into())),
        DtsSyncword::CoreLe => {
            let mut conv = [0u8; VLC_DTS_HEADER_SIZE];
            buf_le_to_be(&mut conv, &buf[..VLC_DTS_HEADER_SIZE]);
            dts_header_parse_core(syncword, &conv)
        }
        DtsSyncword::CoreBe => dts_header_parse_core(syncword, buf),
        DtsSyncword::Core14BitsBe | DtsSyncword::Core14BitsLe => {
            let mut conv = [0u8; VLC_DTS_HEADER_SIZE];
            buf_14_to_16(
                &mut conv,
                &buf[..VLC_DTS_HEADER_SIZE],
                syncword == DtsSyncword::Core14BitsLe,
                false,
            )
            .ok_or_else(|| VlcError::Generic("failed 14b->16b DTS header convert".into()))?;
            dts_header_parse_core(syncword, &conv)
        }
        DtsSyncword::Substream => dts_header_parse_substream(buf),
        DtsSyncword::SubstreamLbr => dts_header_parse_lbr_ext_substream(buf),
    }
}

/// Converts a 14-bit packed DTS stream into 16-bit S/PDIF payload (`vlc_dts_header_Convert14b16b`).
pub fn convert_dts_14b_to_16b(dst: &mut [u8], src: &[u8], out_le: bool) -> Option<usize> {
    let required = src.len() * 14 / 16;
    if src.len() <= VLC_DTS_HEADER_SIZE || required > dst.len() {
        return None;
    }
    let syncword = dts_header_get_syncword(src);
    if !matches!(
        syncword,
        DtsSyncword::Core14BitsBe | DtsSyncword::Core14BitsLe
    ) {
        return None;
    }
    buf_14_to_16(
        dst,
        src,
        syncword == DtsSyncword::Core14BitsLe,
        out_le,
    )
}

/// Maps a DTS-HD repetition period (in IEC 60958 frames) to the IEC 61937 subtype (`dtshd_get_subtype`).
#[inline]
pub const fn dtshd_get_subtype(frame_length: u32) -> Option<u8> {
    match frame_length {
        512 => Some(0x0),
        1024 => Some(0x1),
        2048 => Some(0x2),
        4096 => Some(0x3),
        8192 => Some(0x4),
        16384 => Some(0x5),
        _ => None,
    }
}

/// Pure-Rust state machine for the VLC `tospdif` audio converter filter.
///
/// Mirrors `filter_t` + `filter_sys_t` and exposes `open`, `do_work`, `flush`, and `close`.
#[derive(Debug)]
pub struct ToSpdifFilter {
    pub fmt_in: SpdifAudioFormat,
    pub fmt_out: SpdifAudioFormat,
    out_buf: Option<VlcFrame>,
    out_offset: usize,
    codec_state: CodecState,
}

impl ToSpdifFilter {
    /// Opens and validates a `tospdif` converter filter instance (`Open`).
    pub fn open(fmt_in: SpdifAudioFormat, fmt_out: SpdifAudioFormat) -> VlcResult<Self> {
        let valid_in = fmt_in.format == VLC_CODEC_DTS
            || fmt_in.format == VLC_CODEC_DTSHD
            || fmt_in.format == VLC_CODEC_A52
            || fmt_in.format == VLC_CODEC_EAC3
            || fmt_in.format == VLC_CODEC_MLP
            || fmt_in.format == VLC_CODEC_TRUEHD;

        let valid_out =
            fmt_out.format == VLC_CODEC_SPDIFL || fmt_out.format == VLC_CODEC_SPDIFB;

        if !valid_in || !valid_out {
            return Err(VlcError::Generic(
                "unsupported input or output format for tospdif".into(),
            ));
        }

        let codec_state = if fmt_in.format == VLC_CODEC_EAC3 {
            CodecState::Eac3 { nb_blocks: 0 }
        } else if fmt_in.format == VLC_CODEC_TRUEHD || fmt_in.format == VLC_CODEC_MLP {
            CodecState::TrueHd { frame_count: 0 }
        } else if fmt_in.format == VLC_CODEC_DTSHD {
            CodecState::DtsHd { skip: false }
        } else {
            CodecState::None
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            out_buf: None,
            out_offset: 0,
            codec_state,
        })
    }

    /// Returns the current codec state for inspection.
    pub fn codec_state(&self) -> CodecState {
        self.codec_state
    }

    /// Flushes any partially accumulated S/PDIF output buffer and codec counters (`Flush`).
    pub fn flush(&mut self) {
        self.out_buf = None;
        self.out_offset = 0;
        if self.fmt_in.format == VLC_CODEC_TRUEHD || self.fmt_in.format == VLC_CODEC_MLP {
            self.codec_state = CodecState::TrueHd { frame_count: 0 };
        } else if self.fmt_in.format == VLC_CODEC_EAC3 {
            self.codec_state = CodecState::Eac3 { nb_blocks: 0 };
        }
    }

    /// Closes the filter, flushing internal buffers (`Close`).
    pub fn close(mut self) {
        self.flush();
    }

    /// Processes one compressed audio frame, returning a completed S/PDIF frame when ready (`DoWork`).
    ///
    /// On error, the filter flushes partial state and returns `None`, matching VLC `DoWork`.
    pub fn do_work(&mut self, mut in_buf: VlcFrame) -> Option<VlcFrame> {
        let status = if self.fmt_in.format == VLC_CODEC_A52 {
            self.write_buffer_ac3(&mut in_buf)
        } else if self.fmt_in.format == VLC_CODEC_EAC3 {
            self.write_buffer_eac3(&in_buf)
        } else if self.fmt_in.format == VLC_CODEC_MLP || self.fmt_in.format == VLC_CODEC_TRUEHD {
            self.write_buffer_truehd(&in_buf)
        } else if self.fmt_in.format == VLC_CODEC_DTSHD {
            self.write_buffer_dtshd(&mut in_buf)
        } else if self.fmt_in.format == VLC_CODEC_DTS {
            self.write_buffer_dts(&mut in_buf)
        } else {
            SpdifStatus::Error
        };

        match status {
            SpdifStatus::Success => {
                let out = self.out_buf.take()?;
                debug_assert_eq!(out.data.len(), self.out_offset);
                self.out_offset = 0;
                Some(out)
            }
            SpdifStatus::MoreData => None,
            SpdifStatus::Error => {
                self.flush();
                None
            }
        }
    }

    fn is_big_endian(&self, in_buf: &VlcFrame) -> VlcResult<bool> {
        if self.fmt_in.format == VLC_CODEC_A52
            || self.fmt_in.format == VLC_CODEC_EAC3
            || self.fmt_in.format == VLC_CODEC_MLP
            || self.fmt_in.format == VLC_CODEC_TRUEHD
        {
            Ok(true)
        } else if self.fmt_in.format == VLC_CODEC_DTS || self.fmt_in.format == VLC_CODEC_DTSHD {
            let first = *in_buf
                .data
                .first()
                .ok_or_else(|| VlcError::Generic("empty DTS input buffer".into()))?;
            Ok(first == 0x1F || first == 0x7F)
        } else {
            Err(VlcError::Unsupported("unexpected input codec".into()))
        }
    }

    #[inline]
    fn output_big_endian(&self) -> bool {
        self.fmt_out.format == VLC_CODEC_SPDIFB
    }

    fn set_16(&self, dst: &mut [u8], val: u16) {
        if self.output_big_endian() {
            dst[..2].copy_from_slice(&val.to_be_bytes());
        } else {
            dst[..2].copy_from_slice(&val.to_le_bytes());
        }
    }

    fn write_16(&mut self, val: u16) -> SpdifStatus {
        let out_be = self.output_big_endian();
        let Some(out_buf) = self.out_buf.as_mut() else {
            return SpdifStatus::Error;
        };
        if out_buf.data.len().saturating_sub(self.out_offset) < 2 {
            return SpdifStatus::Error;
        }
        let slice = &mut out_buf.data[self.out_offset..self.out_offset + 2];
        if out_be {
            slice.copy_from_slice(&val.to_be_bytes());
        } else {
            slice.copy_from_slice(&val.to_le_bytes());
        }
        self.out_offset += 2;
        SpdifStatus::Success
    }

    fn write_padding(&mut self, size: usize) -> SpdifStatus {
        let Some(out_buf) = self.out_buf.as_mut() else {
            return SpdifStatus::Error;
        };
        if out_buf.data.len().saturating_sub(self.out_offset) < size {
            return SpdifStatus::Error;
        }
        out_buf.data[self.out_offset..self.out_offset + size].fill(0);
        self.out_offset += size;
        SpdifStatus::Success
    }

    fn write_data(&mut self, data: &[u8], input_big_endian: bool) -> SpdifStatus {
        let output_big_endian = self.output_big_endian();
        let Some(out_buf) = self.out_buf.as_mut() else {
            return SpdifStatus::Error;
        };
        let aligned_needed = if data.len() & 1 != 0 {
            data.len() + 1
        } else {
            data.len()
        };
        if out_buf.data.len().saturating_sub(self.out_offset) < aligned_needed {
            return SpdifStatus::Error;
        }

        let even_len = data.len() & !1;
        let out_slice = &mut out_buf.data[self.out_offset..self.out_offset + even_len];
        if input_big_endian != output_big_endian {
            for (dst_pair, src_pair) in out_slice.chunks_exact_mut(2).zip(data[..even_len].chunks_exact(2)) {
                dst_pair[0] = src_pair[1];
                dst_pair[1] = src_pair[0];
            }
        } else {
            out_slice.copy_from_slice(&data[..even_len]);
        }
        self.out_offset += even_len;

        if data.len() & 1 != 0 {
            let last_word = (data[data.len() - 1] as u16) << 8;
            let tail = &mut out_buf.data[self.out_offset..self.out_offset + 2];
            if output_big_endian {
                tail.copy_from_slice(&last_word.to_be_bytes());
            } else {
                tail.copy_from_slice(&last_word.to_le_bytes());
            }
            self.out_offset += 2;
        }

        SpdifStatus::Success
    }

    fn write_buffer(&mut self, in_buf: &VlcFrame) -> SpdifStatus {
        let Ok(input_be) = self.is_big_endian(in_buf) else {
            return SpdifStatus::Error;
        };
        if self.write_data(&in_buf.data, input_be) != SpdifStatus::Success {
            return SpdifStatus::Error;
        }
        if let Some(out_buf) = self.out_buf.as_mut() {
            out_buf.length = out_buf.length.saturating_add(in_buf.length);
            SpdifStatus::Success
        } else {
            SpdifStatus::Error
        }
    }

    fn write_init(&mut self, in_buf: &VlcFrame, out_size: usize, nb_samples: u32) -> SpdifStatus {
        if self.out_buf.is_some() || out_size <= SPDIF_HEADER_SIZE || (out_size & 3) != 0 {
            return SpdifStatus::Error;
        }
        let mut out = VlcFrame::new(vec![0u8; out_size]);
        out.dts = in_buf.dts;
        out.pts = in_buf.pts;
        out.nb_samples = nb_samples;
        self.out_buf = Some(out);
        self.out_offset = SPDIF_HEADER_SIZE;
        SpdifStatus::Success
    }

    fn write_finalize(&mut self, data_type: u16, length_mul: u8) -> SpdifStatus {
        if data_type == 0
            || self.out_offset <= SPDIF_HEADER_SIZE
            || (length_mul != 1 && length_mul != 8)
        {
            return SpdifStatus::Error;
        }
        let payload_len = self.out_offset - SPDIF_HEADER_SIZE;
        let pc_length = (payload_len * length_mul as usize) as u16;
        let out_be = self.output_big_endian();

        let remaining = {
            let Some(out_buf) = self.out_buf.as_mut() else {
                return SpdifStatus::Error;
            };
            let set16 = |dst: &mut [u8], v: u16| {
                if out_be {
                    dst.copy_from_slice(&v.to_be_bytes());
                } else {
                    dst.copy_from_slice(&v.to_le_bytes());
                }
            };
            set16(&mut out_buf.data[0..2], IEC61937_SYNCWORD1);
            set16(&mut out_buf.data[2..4], IEC61937_SYNCWORD2);
            set16(&mut out_buf.data[4..6], data_type);
            set16(&mut out_buf.data[6..8], pc_length);
            out_buf.data.len().saturating_sub(self.out_offset)
        };

        if remaining > 0 {
            return self.write_padding(remaining);
        }
        let _ = self.output_big_endian();
        SpdifStatus::Success
    }

    fn write_buffer_ac3(&mut self, in_buf: &mut VlcFrame) -> SpdifStatus {
        const A52_SIZE: usize = A52_FRAME_NB * 4;

        if in_buf.data.len() < 6
            || in_buf.data.len() + SPDIF_HEADER_SIZE > A52_SIZE
            || in_buf.nb_samples != A52_FRAME_NB as u32
        {
            let Ok(a52) = parse_a52_header(&in_buf.data) else {
                return SpdifStatus::Error;
            };
            if a52.b_eac3 || a52.size > in_buf.data.len() {
                return SpdifStatus::Error;
            }
            in_buf.data.truncate(a52.size);
            in_buf.nb_samples = a52.samples;
        }

        if in_buf.data.len() < 6
            || in_buf.data.len() + SPDIF_HEADER_SIZE > A52_SIZE
            || self.write_init(in_buf, A52_SIZE, A52_FRAME_NB as u32) != SpdifStatus::Success
        {
            return SpdifStatus::Error;
        }
        if self.write_buffer(in_buf) != SpdifStatus::Success {
            return SpdifStatus::Error;
        }
        let bsmod = ((in_buf.data[5] & 0x7) as u16) << 8;
        self.write_finalize(IEC61937_AC3 | bsmod, 8)
    }

    fn write_buffer_eac3(&mut self, in_buf: &VlcFrame) -> SpdifStatus {
        let Ok(a52) = parse_a52_header(&in_buf.data) else {
            return SpdifStatus::Error;
        };
        if a52.size > in_buf.data.len() {
            return SpdifStatus::Error;
        }

        if in_buf.data.len() > a52.size {
            let dep_buf = &in_buf.data[a52.size..];
            let Ok(a52_dep) = parse_a52_header(dep_buf) else {
                return SpdifStatus::Error;
            };
            if a52_dep.size > dep_buf.len()
                || !a52_dep.b_eac3
                || a52_dep.eac3_strmtyp != Eac3StreamType::Dependent
                || in_buf.data.len() > a52.size + a52_dep.size
            {
                return SpdifStatus::Error;
            }
        }

        if self.out_buf.is_none()
            && self.write_init(in_buf, AOUT_SPDIF_SIZE * 4, AOUT_SPDIF_SIZE as u32)
                != SpdifStatus::Success
        {
            return SpdifStatus::Error;
        }

        let Some(out_buf) = self.out_buf.as_ref() else {
            return SpdifStatus::Error;
        };
        if in_buf.data.len() > out_buf.data.len().saturating_sub(self.out_offset) {
            return SpdifStatus::Error;
        }

        if self.write_buffer(in_buf) != SpdifStatus::Success {
            return SpdifStatus::Error;
        }

        let nb_blocks = match &mut self.codec_state {
            CodecState::Eac3 { nb_blocks } => {
                *nb_blocks += a52.blocks_per_sync_frame as u32;
                *nb_blocks
            }
            _ => {
                let nb = a52.blocks_per_sync_frame as u32;
                self.codec_state = CodecState::Eac3 { nb_blocks: nb };
                nb
            }
        };

        if nb_blocks < 6 {
            return SpdifStatus::MoreData;
        } else if nb_blocks > 6 {
            return SpdifStatus::Error;
        }

        if self.write_finalize(IEC61937_EAC3, 1) != SpdifStatus::Success {
            return SpdifStatus::Error;
        }
        self.codec_state = CodecState::Eac3 { nb_blocks: 0 };
        SpdifStatus::Success
    }

    fn write_buffer_truehd(&mut self, in_buf: &VlcFrame) -> SpdifStatus {
        const MAT_START_CODE: [u8; 20] = [
            0x07, 0x9E, 0x00, 0x03, 0x84, 0x01, 0x01, 0x01, 0x80, 0x00, 0x56, 0xA5, 0x3B, 0xF4,
            0x81, 0x83, 0x49, 0x80, 0x77, 0xE0,
        ];
        const MAT_MIDDLE_CODE: [u8; 12] = [
            0xC3, 0xC1, 0x42, 0x49, 0x3B, 0xFA, 0x82, 0x83, 0x49, 0x80, 0x77, 0xE0,
        ];
        const MAT_END_CODE: [u8; 16] = [
            0xC3, 0xC2, 0xC0, 0xC4, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x97, 0x11,
        ];

        if self.out_buf.is_none()
            && self.write_init(
                in_buf,
                TRUEHD_MAT_FRAME_SIZE,
                (TRUEHD_MAT_FRAME_SIZE / 16) as u32,
            ) != SpdifStatus::Success
        {
            return SpdifStatus::Error;
        }

        let frame_count = match self.codec_state {
            CodecState::TrueHd { frame_count } => frame_count,
            _ => 0,
        };

        let in_len = in_buf.data.len() as isize;
        let padding_signed: isize;

        if frame_count == 0 {
            if self.write_data(&MAT_START_CODE, true) != SpdifStatus::Success {
                return SpdifStatus::Error;
            }
            padding_signed =
                TRUEHD_FRAME_OFFSET as isize - in_len - 20 - SPDIF_HEADER_SIZE as isize;
        } else if frame_count == 11 {
            padding_signed = TRUEHD_FRAME_OFFSET as isize - in_len - 4;
        } else if frame_count == 12 {
            if self.write_data(&MAT_MIDDLE_CODE, true) != SpdifStatus::Success {
                return SpdifStatus::Error;
            }
            padding_signed = TRUEHD_FRAME_OFFSET as isize - in_len - (12 - 4);
        } else if frame_count == 23 {
            padding_signed = TRUEHD_FRAME_OFFSET as isize - in_len - 24;
            if padding_signed < 0 {
                return SpdifStatus::Error;
            }
            let padding = padding_signed as usize;
            let remaining = self
                .out_buf
                .as_ref()
                .map(|b| b.data.len().saturating_sub(self.out_offset))
                .unwrap_or(0);
            if in_buf.data.len() + padding > remaining {
                return SpdifStatus::Error;
            }
            if self.write_buffer(in_buf) != SpdifStatus::Success
                || self.write_padding(padding) != SpdifStatus::Success
                || self.write_data(&MAT_END_CODE, true) != SpdifStatus::Success
                || self.write_finalize(IEC61937_TRUEHD, 1) != SpdifStatus::Success
            {
                return SpdifStatus::Error;
            }
            self.codec_state = CodecState::TrueHd { frame_count: 0 };
            return SpdifStatus::Success;
        } else {
            padding_signed = TRUEHD_FRAME_OFFSET as isize - in_len;
        }

        if padding_signed < 0 {
            return SpdifStatus::Error;
        }
        let padding = padding_signed as usize;
        let remaining = self
            .out_buf
            .as_ref()
            .map(|b| b.data.len().saturating_sub(self.out_offset))
            .unwrap_or(0);
        if in_buf.data.len() + padding > remaining {
            return SpdifStatus::Error;
        }

        if self.write_buffer(in_buf) != SpdifStatus::Success
            || self.write_padding(padding) != SpdifStatus::Success
        {
            return SpdifStatus::Error;
        }
        self.codec_state = CodecState::TrueHd {
            frame_count: frame_count + 1,
        };
        SpdifStatus::MoreData
    }

    fn write_buffer_dts(&mut self, in_buf: &mut VlcFrame) -> SpdifStatus {
        let Ok(core) = parse_dts_header(&in_buf.data) else {
            return SpdifStatus::Error;
        };
        if core.frame_size > in_buf.data.len() {
            return SpdifStatus::Error;
        }
        in_buf.nb_samples = core.frame_length;
        in_buf.data.truncate(core.frame_size);

        let data_type = match in_buf.nb_samples {
            512 => IEC61937_DTS1,
            1024 => IEC61937_DTS2,
            2048 => IEC61937_DTS3,
            _ => return SpdifStatus::Error,
        };

        let out_size = (in_buf.nb_samples as usize) * 4;
        if matches!(
            core.syncword,
            DtsSyncword::Core14BitsBe | DtsSyncword::Core14BitsLe
        ) {
            if in_buf.data.len() > out_size {
                return SpdifStatus::Error;
            }
            if self.write_init(in_buf, out_size, in_buf.nb_samples) != SpdifStatus::Success {
                return SpdifStatus::Error;
            }
            let out_le = self.fmt_out.format == VLC_CODEC_SPDIFL;
            let converted = {
                let Some(out_buf) = self.out_buf.as_mut() else {
                    return SpdifStatus::Error;
                };
                convert_dts_14b_to_16b(&mut out_buf.data[self.out_offset..], &in_buf.data, out_le)
            };
            let Some(conv_size) = converted else {
                return SpdifStatus::Error;
            };
            self.out_offset += conv_size;
            if let Some(out_buf) = self.out_buf.as_mut() {
                out_buf.length = out_buf.length.saturating_add(in_buf.length);
            }
        } else {
            if in_buf.data.len() + SPDIF_HEADER_SIZE > out_size {
                return SpdifStatus::Error;
            }
            if self.write_init(in_buf, out_size, in_buf.nb_samples) != SpdifStatus::Success {
                return SpdifStatus::Error;
            }
            if self.write_buffer(in_buf) != SpdifStatus::Success {
                return SpdifStatus::Error;
            }
        }

        self.write_finalize(data_type, 8)
    }

    fn write_buffer_dtshd(&mut self, in_buf: &mut VlcFrame) -> SpdifStatus {
        const DTSHD_START_CODE: [u8; 10] =
            [0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xfe, 0xfe];

        let Ok(core) = parse_dts_header(&in_buf.data) else {
            return SpdifStatus::Error;
        };
        if core.rate == 0 || self.fmt_out.bytes_per_frame == 0 {
            return SpdifStatus::Error;
        }
        let period =
            ((self.fmt_out.rate as u64) * (core.frame_length as u64) / (core.rate as u64)) as u32;
        let Some(subtype) = dtshd_get_subtype(period) else {
            return SpdifStatus::Error;
        };

        let mut in_size = DTSHD_START_CODE.len() + 2 + in_buf.data.len();
        let out_size = (period as usize) * 4;
        let data_type = IEC61937_DTSHD | ((subtype as u16) << 8);

        let skip = matches!(self.codec_state, CodecState::DtsHd { skip: true });
        if skip || in_size + SPDIF_HEADER_SIZE > out_size {
            if core.frame_size > in_buf.data.len() {
                return SpdifStatus::Error;
            }
            in_buf.data.truncate(core.frame_size);
            in_size = DTSHD_START_CODE.len() + 2 + in_buf.data.len();
            if in_size + SPDIF_HEADER_SIZE > out_size {
                return SpdifStatus::Error;
            }
            self.codec_state = CodecState::DtsHd { skip: true };
        }

        let nb_samples = (out_size / self.fmt_out.bytes_per_frame as usize) as u32;
        if self.write_init(in_buf, out_size, nb_samples) != SpdifStatus::Success {
            return SpdifStatus::Error;
        }
        if self.write_data(&DTSHD_START_CODE, true) != SpdifStatus::Success
            || self.write_16(in_buf.data.len() as u16) != SpdifStatus::Success
            || self.write_buffer(in_buf) != SpdifStatus::Success
        {
            return SpdifStatus::Error;
        }

        let align = vlc_align(in_size + 0x8, 0x10) - 0x8;
        let remaining = self
            .out_buf
            .as_ref()
            .map(|b| b.data.len().saturating_sub(self.out_offset))
            .unwrap_or(0);
        if align > in_size
            && align - in_size <= remaining
            && self.write_padding(align - in_size) != SpdifStatus::Success
        {
            return SpdifStatus::Error;
        }

        self.write_finalize(data_type, 1)
    }

    /// Exposes `set_16` helper for direct IEC 61937 word formatting tests.
    pub fn encode_word(&self, dst: &mut [u8], val: u16) {
        self.set_16(dst, val);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spdif_formats(in_codec: VlcFourcc, out_codec: VlcFourcc) -> (SpdifAudioFormat, SpdifAudioFormat) {
        (
            SpdifAudioFormat::new(in_codec, 48000, 0),
            SpdifAudioFormat::new(out_codec, 48000, 4),
        )
    }

    #[test]
    fn open_validates_supported_codecs() {
        let (fin, fout) = spdif_formats(VLC_CODEC_A52, VLC_CODEC_SPDIFL);
        assert!(ToSpdifFilter::open(fin, fout).is_ok());

        let (bad_in, fout) = spdif_formats(VLC_CODEC_MPGA, VLC_CODEC_SPDIFL);
        assert!(ToSpdifFilter::open(bad_in, fout).is_err());

        let (fin, bad_out) = spdif_formats(VLC_CODEC_A52, VLC_CODEC_S16L);
        assert!(ToSpdifFilter::open(fin, bad_out).is_err());
    }

    const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
    const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

    #[test]
    fn ac3_encapsulation_writes_iec61937_header_and_swabs_le() {
        let (fin, fout) = spdif_formats(VLC_CODEC_A52, VLC_CODEC_SPDIFL);
        let mut filter = ToSpdifFilter::open(fin, fout).expect("valid AC-3 -> SPDIFL");

        // 16-byte synthetic AC-3 payload: sync 0x0b77, bsmod=3 at byte[5] & 0x7
        let mut payload = vec![0u8; 16];
        payload[0] = 0x0b;
        payload[1] = 0x77;
        payload[5] = 0x43; // bsid=8 (AC-3), bsmod=3
        payload[6] = 0xAA;
        payload[7] = 0xBB;

        let mut frame = VlcFrame::new(payload);
        frame.nb_samples = A52_FRAME_NB as u32;
        frame.pts = 123_456;
        frame.length = 32_000;

        let out = filter.do_work(frame).expect("AC-3 outputs one S/PDIF packet");
        assert_eq!(out.data.len(), A52_FRAME_NB * 4);
        assert_eq!(out.nb_samples, A52_FRAME_NB as u32);
        assert_eq!(out.pts, 123_456);
        assert_eq!(out.length, 32_000);

        // Little-endian IEC 61937 header: Pa=0xf872, Pb=0x4e1f, Pc=0x0301, Pd=16*8=128 bits
        assert_eq!(u16::from_le_bytes([out.data[0], out.data[1]]), IEC61937_SYNCWORD1);
        assert_eq!(u16::from_le_bytes([out.data[2], out.data[3]]), IEC61937_SYNCWORD2);
        assert_eq!(
            u16::from_le_bytes([out.data[4], out.data[5]]),
            IEC61937_AC3 | (3 << 8)
        );
        assert_eq!(u16::from_le_bytes([out.data[6], out.data[7]]), 128);
        // Big-endian AC-3 input was swabbed for SPDIFL output
        assert_eq!(&out.data[8..10], &[0x77, 0x0b]);
        assert_eq!(&out.data[14..16], &[0xBB, 0xAA]);
    }

    #[test]
    fn eac3_accumulates_six_blocks_and_flushes_cleanly() {
        let (fin, fout) = spdif_formats(VLC_CODEC_EAC3, VLC_CODEC_SPDIFB);
        let mut filter = ToSpdifFilter::open(fin, fout).expect("valid EAC3 -> SPDIFB");

        // Build minimal 12-byte E-AC-3 independent syncframe with 2 blocks (numblkscod = 1 => 2 blocks):
        // Byte 0..2: 0x0b 0x77
        // Byte 2..4: strmtyp(2b)=0, substreamid(3b)=0, frmsiz(11b)=5 => size = 2*(5+1) = 12 bytes
        // Byte 4: fscod(2b)=0 (48kHz), numblkscod(2b)=1 (2 blocks), acmod(3b)=7, lfeon(1b)=1
        // Byte 5: bsid(5b)=16 (0x80)
        let mut eac3_pkt = vec![0u8; 12];
        eac3_pkt[0] = 0x0b;
        eac3_pkt[1] = 0x77;
        eac3_pkt[2] = 0x00;
        eac3_pkt[3] = 0x05;
        eac3_pkt[4] = (0b00 << 6) | (0b01 << 4) | (0b111 << 1) | 1;
        eac3_pkt[5] = 16 << 3;

        assert!(filter.do_work(VlcFrame::new(eac3_pkt.clone())).is_none());
        assert_eq!(filter.codec_state(), CodecState::Eac3 { nb_blocks: 2 });

        assert!(filter.do_work(VlcFrame::new(eac3_pkt.clone())).is_none());
        assert_eq!(filter.codec_state(), CodecState::Eac3 { nb_blocks: 4 });

        let out = filter
            .do_work(VlcFrame::new(eac3_pkt))
            .expect("6 blocks complete one E-AC-3 S/PDIF packet");
        assert_eq!(out.data.len(), AOUT_SPDIF_SIZE * 4);
        assert_eq!(filter.codec_state(), CodecState::Eac3 { nb_blocks: 0 });
        assert_eq!(u16::from_be_bytes([out.data[4], out.data[5]]), IEC61937_EAC3);
        assert_eq!(u16::from_be_bytes([out.data[6], out.data[7]]), 36);
    }

    #[test]
    fn truehd_encapsulates_24_frames_into_mat_container() {
        let (fin, fout) = spdif_formats(VLC_CODEC_TRUEHD, VLC_CODEC_SPDIFB);
        let mut filter = ToSpdifFilter::open(fin, fout).expect("valid TRUEHD -> SPDIFB");

        let thd_frame = vec![0xA5u8; 64];
        for i in 0..23 {
            let res = filter.do_work(VlcFrame::new(thd_frame.clone()));
            assert!(res.is_none(), "frame {i} should buffer");
        }
        assert_eq!(filter.codec_state(), CodecState::TrueHd { frame_count: 23 });

        let out = filter
            .do_work(VlcFrame::new(thd_frame))
            .expect("24th frame completes MAT packet");
        assert_eq!(out.data.len(), TRUEHD_MAT_FRAME_SIZE);
        assert_eq!(out.nb_samples, (TRUEHD_MAT_FRAME_SIZE / 16) as u32);
        assert_eq!(filter.codec_state(), CodecState::TrueHd { frame_count: 0 });
        assert_eq!(
            u16::from_be_bytes([out.data[4], out.data[5]]),
            IEC61937_TRUEHD
        );
        assert_eq!(
            u16::from_be_bytes([out.data[6], out.data[7]]),
            (TRUEHD_MAT_FRAME_SIZE - SPDIF_HEADER_SIZE - 8) as u16
        );
    }

    #[test]
    fn dtshd_subtypes_and_dts_core_parse() {
        assert_eq!(dtshd_get_subtype(512), Some(0));
        assert_eq!(dtshd_get_subtype(16384), Some(5));
        assert_eq!(dtshd_get_subtype(3072), None);

        // Minimal 14-byte DTS BE core header:
        // sync=0x7FFE8001, ftype=1, short=31, cpf=0, nblks=15 (512 samples),
        // fsize=95 (96 bytes), amode=2 (stereo), sfreq=13 (48kHz), rate=12 (512kbps)
        let mut hdr = [0u8; 96];
        hdr[0..4].copy_from_slice(&[0x7F, 0xFE, 0x80, 0x01]);
        // bits 32..39: ftype(1)=1, short(5)=31, cpf(1)=0, nblks[6](1)=0 => 0b1_11111_0_0 = 0xFC
        // bits 40..47: nblks[5:0]=15 (0b001111), fsize[13:12]=0 => 0b001111_00 = 0x3C
        // bits 48..55: fsize[11:4]=0b0000_0101 = 0x05
        // bits 56..63: fsize[3:0]=0b1111 (95 = 0x5F), amode[5:2]=0 => 0xF0
        // bits 64..71: amode[1:0]=2, sfreq=13 (0b1101), rate[4:3]=1 => 0b10_1101_01 = 0xB5
        // bits 72..79: rate[2:0]=4 (12=0b01100) ...
        hdr[4] = 0xFC;
        hdr[5] = 0x3C;
        hdr[6] = 0x05;
        hdr[7] = 0xF0;
        hdr[8] = 0xB5;
        hdr[9] = 0x80;

        let parsed = parse_dts_header(&hdr).expect("valid DTS core header");
        assert_eq!(parsed.syncword, DtsSyncword::CoreBe);
        assert_eq!(parsed.rate, 48000);
        assert_eq!(parsed.frame_size, 96);
        assert_eq!(parsed.frame_length, 512);

        let (fin, fout) = spdif_formats(VLC_CODEC_DTS, VLC_CODEC_SPDIFL);
        let mut filter = ToSpdifFilter::open(fin, fout).expect("valid DTS -> SPDIFL");
        let out = filter
            .do_work(VlcFrame::new(hdr.to_vec()))
            .expect("DTS outputs IEC61937_DTS1 frame");
        assert_eq!(out.data.len(), 512 * 4);
        assert_eq!(u16::from_le_bytes([out.data[4], out.data[5]]), IEC61937_DTS1);
        assert_eq!(u16::from_le_bytes([out.data[6], out.data[7]]), 96 * 8);
    }
}
