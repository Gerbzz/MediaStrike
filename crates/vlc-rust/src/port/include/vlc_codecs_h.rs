//! Pure-Rust port of `videolan/vlc` [`include/vlc_codecs.h`].
//!
//! Codec-related structures, WAVE format tags, GUID subformats, Microsoft
//! speaker masks, and FourCC mapping helpers needed by demuxers and decoders.
//!
//! Upstream provenance:
//! - Source: `include/vlc_codecs.h` (VideoLAN / VLC)
//! - Copyright (C) 1999-2001 VLC authors and VideoLAN
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Helper constructing a `VlcFourcc` from 4 ASCII/raw bytes (mirrors `VLC_FOURCC`).
const fn fourcc(a: u8, b: u8, c: u8, d: u8) -> VlcFourcc {
    VlcFourcc::from_bytes([a, b, c, d])
}

// Local self-contained copies of `VLC_CODEC_*` constants from `vlc_fourcc.h`
// referenced by `wave_format_tag_to_fourcc` and `sub_format_tag_to_fourcc`.
const VLC_CODEC_UNKNOWN: VlcFourcc = fourcc(b'u', b'n', b'd', b'f');
const VLC_CODEC_S8: VlcFourcc = fourcc(b's', b'8', b' ', b' ');
const VLC_CODEC_S16L: VlcFourcc = fourcc(b's', b'1', b'6', b'l');
const VLC_CODEC_S24L: VlcFourcc = fourcc(b's', b'2', b'4', b'l');
const VLC_CODEC_S32L: VlcFourcc = fourcc(b's', b'3', b'2', b'l');
const VLC_CODEC_ADPCM_MS: VlcFourcc = fourcc(b'm', b's', 0x00, 0x02);
const VLC_CODEC_F32L: VlcFourcc = fourcc(b'f', b'3', b'2', b'l');
const VLC_CODEC_F64L: VlcFourcc = fourcc(b'f', b'6', b'4', b'l');
const VLC_CODEC_ALAW: VlcFourcc = fourcc(b'a', b'l', b'a', b'w');
const VLC_CODEC_MULAW: VlcFourcc = fourcc(b'm', b'l', b'a', b'w');
const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = fourcc(b'm', b's', 0x00, 0x11);
const VLC_CODEC_ADPCM_CREATIVE: VlcFourcc = fourcc(b'm', b's', 0x00, 0xC0);
const VLC_CODEC_ADPCM_YAMAHA: VlcFourcc = fourcc(b'm', b's', 0x00, 0x20);
const VLC_CODEC_TRUESPEECH: VlcFourcc = fourcc(0x22, 0x00, 0x00, 0x00);
const VLC_CODEC_GSM_MS: VlcFourcc = fourcc(b'a', b'g', b's', b'm');
const VLC_CODEC_ADPCM_G726: VlcFourcc = fourcc(b'g', b'7', b'2', b'6');
const VLC_CODEC_G723_1: VlcFourcc = fourcc(b'g', b'7', b'2', 0x31);
const VLC_CODEC_MP3: VlcFourcc = fourcc(b'm', b'p', b'3', b' ');
const VLC_CODEC_MPGA: VlcFourcc = fourcc(b'm', b'p', b'g', b'a');
const VLC_CODEC_AMR_NB: VlcFourcc = fourcc(b's', b'a', b'm', b'r');
const VLC_CODEC_AMR_WB: VlcFourcc = fourcc(b's', b'a', b'w', b'b');
const VLC_CODEC_SIPR: VlcFourcc = fourcc(b's', b'i', b'p', b'r');
const VLC_CODEC_A52: VlcFourcc = fourcc(b'a', b'5', b'2', b' ');
const VLC_CODEC_WMA1: VlcFourcc = fourcc(b'W', b'M', b'A', b'1');
const VLC_CODEC_WMA2: VlcFourcc = fourcc(b'W', b'M', b'A', b'2');
const VLC_CODEC_WMAP: VlcFourcc = fourcc(b'W', b'M', b'A', b'P');
const VLC_CODEC_WMAL: VlcFourcc = fourcc(b'W', b'M', b'A', b'L');
const VLC_CODEC_WMAS: VlcFourcc = fourcc(b'W', b'M', b'A', b'S');
const VLC_CODEC_ATRAC3: VlcFourcc = fourcc(b'a', b't', b'r', b'c');
const VLC_CODEC_ADPCM_DK3: VlcFourcc = fourcc(b'm', b's', 0x00, 0x62);
const VLC_CODEC_ADPCM_DK4: VlcFourcc = fourcc(b'm', b's', 0x00, 0x61);
const VLC_CODEC_DTS: VlcFourcc = fourcc(b'd', b't', b's', b' ');
const VLC_CODEC_MP4A: VlcFourcc = fourcc(b'm', b'p', b'4', b'a');
const VLC_CODEC_ALAC: VlcFourcc = fourcc(b'a', b'l', b'a', b'c');
const VLC_CODEC_OPUS: VlcFourcc = fourcc(b'O', b'p', b'u', b's');
const VLC_CODEC_VORBIS: VlcFourcc = fourcc(b'v', b'o', b'r', b'b');
const VLC_CODEC_SPEEX: VlcFourcc = fourcc(b's', b'p', b'x', b' ');
const VLC_CODEC_FLAC: VlcFourcc = fourcc(b'f', b'l', b'a', b'c');
const VLC_CODEC_ULEAD_DV_AUDIO_NTSC: VlcFourcc = fourcc(b'm', b's', 0x02, 0x15);
const VLC_CODEC_ULEAD_DV_AUDIO_PAL: VlcFourcc = fourcc(b'm', b's', 0x02, 0x16);
const VLC_CODEC_IMC: VlcFourcc = fourcc(0x01, 0x04, 0x00, 0x00);
const VLC_CODEC_INDEO_AUDIO: VlcFourcc = fourcc(b'm', b's', 0x04, 0x02);
const VLC_CODEC_METASOUND: VlcFourcc = fourcc(b'm', b's', 0x00, 0x75);
const VLC_CODEC_ON2AVC: VlcFourcc = fourcc(b'm', b's', 0x05, 0x00);
const VLC_CODEC_ATRAC3P: VlcFourcc = fourcc(b'a', b't', b'r', b'p');
const VLC_CODEC_DFPWM: VlcFourcc = fourcc(b'D', b'F', b'P', b'W');

/// Read a little-endian `u16` at `offset` from `buf`, returning `VlcError::InvalidArg` on truncation.
#[inline]
fn read_u16_le(buf: &[u8], offset: usize) -> VlcResult<u16> {
    let slice = buf
        .get(offset..offset + 2)
        .ok_or_else(|| VlcError::InvalidArg(format!("truncated u16 at offset {offset}")))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

/// Read a little-endian `u32` at `offset` from `buf`, returning `VlcError::InvalidArg` on truncation.
#[inline]
fn read_u32_le(buf: &[u8], offset: usize) -> VlcResult<u32> {
    let slice = buf
        .get(offset..offset + 4)
        .ok_or_else(|| VlcError::InvalidArg(format!("truncated u32 at offset {offset}")))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Globally unique identifier (`GUID` / `vlc_guid_t`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// VLC alias for [`Guid`] (`vlc_guid_t`).
pub type VlcGuid = Guid;

impl Guid {
    /// Packed byte size of `GUID` (16 bytes).
    pub const SIZE: usize = 16;

    /// Construct a [`Guid`] from its components.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Parse a little-endian `GUID` from a byte slice of at least 16 bytes.
    pub fn from_le_bytes(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < Self::SIZE {
            return Err(VlcError::InvalidArg(format!(
                "GUID requires {} bytes, got {}",
                Self::SIZE,
                buf.len()
            )));
        }
        let data1 = read_u32_le(buf, 0)?;
        let data2 = read_u16_le(buf, 4)?;
        let data3 = read_u16_le(buf, 6)?;
        let mut data4 = [0u8; 8];
        data4.copy_from_slice(&buf[8..16]);
        Ok(Self {
            data1,
            data2,
            data3,
            data4,
        })
    }

    /// Serialize this `GUID` into its 16-byte little-endian representation.
    pub fn to_le_bytes(self) -> [u8; Self::SIZE] {
        let mut out = [0u8; Self::SIZE];
        out[0..4].copy_from_slice(&self.data1.to_le_bytes());
        out[4..6].copy_from_slice(&self.data2.to_le_bytes());
        out[6..8].copy_from_slice(&self.data3.to_le_bytes());
        out[8..16].copy_from_slice(&self.data4);
        out
    }
}

impl fmt::Display for Guid {
    /// Formats matching upstream `GUID_FMT`:
    /// `0x%8.8x-0x%4.4x-0x%4.4x-0x%2.2x...%2.2x`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "0x{:08x}-0x{:04x}-0x{:04x}-0x{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

/// Format a [`Guid`] according to upstream `GUID_FMT` / `GUID_PRINT`.
pub fn guid_format(guid: &Guid) -> String {
    guid.to_string()
}

/// RIFF/AVI/ASF `WAVEFORMATEX` audio format header (18 bytes packed).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WaveFormatEx {
    pub w_format_tag: u16,
    pub n_channels: u16,
    pub n_samples_per_sec: u32,
    pub n_avg_bytes_per_sec: u32,
    pub n_block_align: u16,
    pub w_bits_per_sample: u16,
    pub cb_size: u16,
}

impl WaveFormatEx {
    /// Packed byte size of `WAVEFORMATEX` (18 bytes).
    pub const SIZE: usize = 18;

    /// Parse a packed little-endian `WAVEFORMATEX` header.
    pub fn from_le_bytes(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < Self::SIZE {
            return Err(VlcError::InvalidArg(format!(
                "WAVEFORMATEX requires {} bytes, got {}",
                Self::SIZE,
                buf.len()
            )));
        }
        Ok(Self {
            w_format_tag: read_u16_le(buf, 0)?,
            n_channels: read_u16_le(buf, 2)?,
            n_samples_per_sec: read_u32_le(buf, 4)?,
            n_avg_bytes_per_sec: read_u32_le(buf, 8)?,
            n_block_align: read_u16_le(buf, 12)?,
            w_bits_per_sample: read_u16_le(buf, 14)?,
            cb_size: read_u16_le(buf, 16)?,
        })
    }

    /// Serialize into 18-byte little-endian `WAVEFORMATEX` layout.
    pub fn to_le_bytes(self) -> [u8; Self::SIZE] {
        let mut out = [0u8; Self::SIZE];
        out[0..2].copy_from_slice(&self.w_format_tag.to_le_bytes());
        out[2..4].copy_from_slice(&self.n_channels.to_le_bytes());
        out[4..8].copy_from_slice(&self.n_samples_per_sec.to_le_bytes());
        out[8..12].copy_from_slice(&self.n_avg_bytes_per_sec.to_le_bytes());
        out[12..14].copy_from_slice(&self.n_block_align.to_le_bytes());
        out[14..16].copy_from_slice(&self.w_bits_per_sample.to_le_bytes());
        out[16..18].copy_from_slice(&self.cb_size.to_le_bytes());
        out
    }
}

/// Safe representation of `WAVEFORMATEXTENSIBLE::Samples` union (`u16`).
#[repr(transparent)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WaveFormatExtensibleSamples(pub u16);

impl WaveFormatExtensibleSamples {
    /// Construct from `wValidBitsPerSample` (bits of precision).
    pub const fn from_valid_bits_per_sample(bits: u16) -> Self {
        Self(bits)
    }

    /// Construct from `wSamplesPerBlock` (valid if `wBitsPerSample == 0`).
    pub const fn from_samples_per_block(samples: u16) -> Self {
        Self(samples)
    }

    /// Construct from `wReserved` (zero if neither applies).
    pub const fn from_reserved(reserved: u16) -> Self {
        Self(reserved)
    }

    /// Bits of precision (`wValidBitsPerSample`).
    pub const fn valid_bits_per_sample(self) -> u16 {
        self.0
    }

    /// Samples per block (`wSamplesPerBlock`, valid if `wBitsPerSample == 0`).
    pub const fn samples_per_block(self) -> u16 {
        self.0
    }

    /// Reserved value (`wReserved`).
    pub const fn reserved(self) -> u16 {
        self.0
    }
}

/// `WAVEFORMATEXTENSIBLE` header (40 bytes packed).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WaveFormatExtensible {
    pub format: WaveFormatEx,
    pub samples: WaveFormatExtensibleSamples,
    pub dw_channel_mask: u32,
    pub sub_format: Guid,
}

impl WaveFormatExtensible {
    /// Packed byte size of `WAVEFORMATEXTENSIBLE` (40 bytes).
    pub const SIZE: usize = WaveFormatEx::SIZE + 2 + 4 + Guid::SIZE;

    /// Parse a packed little-endian `WAVEFORMATEXTENSIBLE` header.
    pub fn from_le_bytes(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < Self::SIZE {
            return Err(VlcError::InvalidArg(format!(
                "WAVEFORMATEXTENSIBLE requires {} bytes, got {}",
                Self::SIZE,
                buf.len()
            )));
        }
        Ok(Self {
            format: WaveFormatEx::from_le_bytes(&buf[0..18])?,
            samples: WaveFormatExtensibleSamples(read_u16_le(buf, 18)?),
            dw_channel_mask: read_u32_le(buf, 20)?,
            sub_format: Guid::from_le_bytes(&buf[24..40])?,
        })
    }

    /// Serialize into 40-byte little-endian `WAVEFORMATEXTENSIBLE` layout.
    pub fn to_le_bytes(self) -> [u8; Self::SIZE] {
        let mut out = [0u8; Self::SIZE];
        out[0..18].copy_from_slice(&self.format.to_le_bytes());
        out[18..20].copy_from_slice(&self.samples.0.to_le_bytes());
        out[20..24].copy_from_slice(&self.dw_channel_mask.to_le_bytes());
        out[24..40].copy_from_slice(&self.sub_format.to_le_bytes());
        out
    }
}

/// `WAVEFORMATEXTENSIBLE_IEC61937` header (52 bytes packed).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WaveFormatExtensibleIec61937 {
    pub format_ext: WaveFormatExtensible,
    pub dw_encoded_samples_per_sec: u32,
    pub dw_encoded_channel_count: u32,
    pub dw_average_bytes_per_sec: u32,
}

impl WaveFormatExtensibleIec61937 {
    /// Packed byte size of `WAVEFORMATEXTENSIBLE_IEC61937` (52 bytes).
    pub const SIZE: usize = WaveFormatExtensible::SIZE + 12;

    /// Parse a packed little-endian `WAVEFORMATEXTENSIBLE_IEC61937` header.
    pub fn from_le_bytes(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < Self::SIZE {
            return Err(VlcError::InvalidArg(format!(
                "WAVEFORMATEXTENSIBLE_IEC61937 requires {} bytes, got {}",
                Self::SIZE,
                buf.len()
            )));
        }
        Ok(Self {
            format_ext: WaveFormatExtensible::from_le_bytes(&buf[0..40])?,
            dw_encoded_samples_per_sec: read_u32_le(buf, 40)?,
            dw_encoded_channel_count: read_u32_le(buf, 44)?,
            dw_average_bytes_per_sec: read_u32_le(buf, 48)?,
        })
    }

    /// Serialize into 52-byte little-endian `WAVEFORMATEXTENSIBLE_IEC61937` layout.
    pub fn to_le_bytes(self) -> [u8; Self::SIZE] {
        let mut out = [0u8; Self::SIZE];
        out[0..40].copy_from_slice(&self.format_ext.to_le_bytes());
        out[40..44].copy_from_slice(&self.dw_encoded_samples_per_sec.to_le_bytes());
        out[44..48].copy_from_slice(&self.dw_encoded_channel_count.to_le_bytes());
        out[48..52].copy_from_slice(&self.dw_average_bytes_per_sec.to_le_bytes());
        out
    }
}

/// RIFF WAVE file header (`WAVEHEADER`, 44 bytes packed).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WaveHeader {
    pub main_chunk_id: u32,
    pub length: u32,
    pub chunk_type_id: u32,
    pub sub_chunk_id: u32,
    pub sub_chunk_length: u32,
    pub format: u16,
    pub modus: u16,
    pub sample_freq: u32,
    pub bytes_per_sec: u32,
    pub bytes_per_sample: u16,
    pub bits_per_sample: u16,
    pub data_chunk_id: u32,
    pub data_length: u32,
}

impl WaveHeader {
    /// Packed byte size of `WAVEHEADER` (44 bytes).
    pub const SIZE: usize = 44;

    /// Parse a packed little-endian `WAVEHEADER`.
    pub fn from_le_bytes(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < Self::SIZE {
            return Err(VlcError::InvalidArg(format!(
                "WAVEHEADER requires {} bytes, got {}",
                Self::SIZE,
                buf.len()
            )));
        }
        Ok(Self {
            main_chunk_id: read_u32_le(buf, 0)?,
            length: read_u32_le(buf, 4)?,
            chunk_type_id: read_u32_le(buf, 8)?,
            sub_chunk_id: read_u32_le(buf, 12)?,
            sub_chunk_length: read_u32_le(buf, 16)?,
            format: read_u16_le(buf, 20)?,
            modus: read_u16_le(buf, 22)?,
            sample_freq: read_u32_le(buf, 24)?,
            bytes_per_sec: read_u32_le(buf, 28)?,
            bytes_per_sample: read_u16_le(buf, 32)?,
            bits_per_sample: read_u16_le(buf, 34)?,
            data_chunk_id: read_u32_le(buf, 36)?,
            data_length: read_u32_le(buf, 40)?,
        })
    }

    /// Serialize into 44-byte little-endian `WAVEHEADER` layout.
    pub fn to_le_bytes(self) -> [u8; Self::SIZE] {
        let mut out = [0u8; Self::SIZE];
        out[0..4].copy_from_slice(&self.main_chunk_id.to_le_bytes());
        out[4..8].copy_from_slice(&self.length.to_le_bytes());
        out[8..12].copy_from_slice(&self.chunk_type_id.to_le_bytes());
        out[12..16].copy_from_slice(&self.sub_chunk_id.to_le_bytes());
        out[16..20].copy_from_slice(&self.sub_chunk_length.to_le_bytes());
        out[20..22].copy_from_slice(&self.format.to_le_bytes());
        out[22..24].copy_from_slice(&self.modus.to_le_bytes());
        out[24..28].copy_from_slice(&self.sample_freq.to_le_bytes());
        out[28..32].copy_from_slice(&self.bytes_per_sec.to_le_bytes());
        out[32..34].copy_from_slice(&self.bytes_per_sample.to_le_bytes());
        out[34..36].copy_from_slice(&self.bits_per_sample.to_le_bytes());
        out[36..40].copy_from_slice(&self.data_chunk_id.to_le_bytes());
        out[40..44].copy_from_slice(&self.data_length.to_le_bytes());
        out
    }
}

/// Video format header (`VLC_BITMAPINFOHEADER`, 40 bytes packed).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcBitmapInfoHeader {
    pub bi_size: u32,
    pub bi_width: u32,
    pub bi_height: u32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
    pub bi_x_pels_per_meter: u32,
    pub bi_y_pels_per_meter: u32,
    pub bi_clr_used: u32,
    pub bi_clr_important: u32,
}

impl VlcBitmapInfoHeader {
    /// Packed byte size of `VLC_BITMAPINFOHEADER` (40 bytes).
    pub const SIZE: usize = 40;

    /// Parse a packed little-endian `VLC_BITMAPINFOHEADER`.
    pub fn from_le_bytes(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < Self::SIZE {
            return Err(VlcError::InvalidArg(format!(
                "VLC_BITMAPINFOHEADER requires {} bytes, got {}",
                Self::SIZE,
                buf.len()
            )));
        }
        Ok(Self {
            bi_size: read_u32_le(buf, 0)?,
            bi_width: read_u32_le(buf, 4)?,
            bi_height: read_u32_le(buf, 8)?,
            bi_planes: read_u16_le(buf, 12)?,
            bi_bit_count: read_u16_le(buf, 14)?,
            bi_compression: read_u32_le(buf, 16)?,
            bi_size_image: read_u32_le(buf, 20)?,
            bi_x_pels_per_meter: read_u32_le(buf, 24)?,
            bi_y_pels_per_meter: read_u32_le(buf, 28)?,
            bi_clr_used: read_u32_le(buf, 32)?,
            bi_clr_important: read_u32_le(buf, 36)?,
        })
    }

    /// Serialize into 40-byte little-endian `VLC_BITMAPINFOHEADER` layout.
    pub fn to_le_bytes(self) -> [u8; Self::SIZE] {
        let mut out = [0u8; Self::SIZE];
        out[0..4].copy_from_slice(&self.bi_size.to_le_bytes());
        out[4..8].copy_from_slice(&self.bi_width.to_le_bytes());
        out[8..12].copy_from_slice(&self.bi_height.to_le_bytes());
        out[12..14].copy_from_slice(&self.bi_planes.to_le_bytes());
        out[14..16].copy_from_slice(&self.bi_bit_count.to_le_bytes());
        out[16..20].copy_from_slice(&self.bi_compression.to_le_bytes());
        out[20..24].copy_from_slice(&self.bi_size_image.to_le_bytes());
        out[24..28].copy_from_slice(&self.bi_x_pels_per_meter.to_le_bytes());
        out[28..32].copy_from_slice(&self.bi_y_pels_per_meter.to_le_bytes());
        out[32..36].copy_from_slice(&self.bi_clr_used.to_le_bytes());
        out[36..40].copy_from_slice(&self.bi_clr_important.to_le_bytes());
        out
    }
}

// ============================================================================
// WAVE format wFormatTag IDs
// ============================================================================

pub const WAVE_FORMAT_UNKNOWN: u16 = 0x0000;
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_ADPCM: u16 = 0x0002;
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
pub const WAVE_FORMAT_ALAW: u16 = 0x0006;
pub const WAVE_FORMAT_MULAW: u16 = 0x0007;
pub const WAVE_FORMAT_DTS: u16 = 0x0008;
pub const WAVE_FORMAT_WMAS: u16 = 0x000a;
pub const WAVE_FORMAT_IMA_ADPCM: u16 = 0x0011;
pub const WAVE_FORMAT_YAMAHA_ADPCM: u16 = 0x0020;
pub const WAVE_FORMAT_TRUESPEECH: u16 = 0x0022;
pub const WAVE_FORMAT_GSM610: u16 = 0x0031;
pub const WAVE_FORMAT_MSNAUDIO: u16 = 0x0032;
pub const WAVE_FORMAT_AMR_NB_2: u16 = 0x0038;
pub const WAVE_FORMAT_MSG723: u16 = 0x0042;
pub const WAVE_FORMAT_SHARP_G726: u16 = 0x0045;
pub const WAVE_FORMAT_MPEG: u16 = 0x0050;
pub const WAVE_FORMAT_MPEGLAYER3: u16 = 0x0055;
pub const WAVE_FORMAT_AMR_NARROWBAND: u16 = 0x0057;
pub const WAVE_FORMAT_AMR_WIDEBAND: u16 = 0x0058;
pub const WAVE_FORMAT_DK4: u16 = 0x0061;
pub const WAVE_FORMAT_DK3: u16 = 0x0062;
pub const WAVE_FORMAT_G726_ADPCM: u16 = 0x0064;
pub const WAVE_FORMAT_VOXWARE_RT29: u16 = 0x0075;
pub const WAVE_FORMAT_DOLBY_AC3_SPDIF: u16 = 0x0092;
pub const WAVE_FORMAT_AAC: u16 = 0x00FF;
pub const WAVE_FORMAT_VIVOG723: u16 = 0x0111;
pub const WAVE_FORMAT_SIPRO: u16 = 0x0130;
pub const WAVE_FORMAT_WMA1: u16 = 0x0160;
pub const WAVE_FORMAT_WMA2: u16 = 0x0161;
pub const WAVE_FORMAT_WMAP: u16 = 0x0162;
pub const WAVE_FORMAT_WMAL: u16 = 0x0163;
pub const WAVE_FORMAT_CREATIVE_ADPCM: u16 = 0x0200;
pub const WAVE_FORMAT_ULEAD_DV_AUDIO_NTSC: u16 = 0x0215;
pub const WAVE_FORMAT_ULEAD_DV_AUDIO_PAL: u16 = 0x0216;
pub const WAVE_FORMAT_ATRAC3: u16 = 0x0270;
pub const WAVE_FORMAT_SONY_ATRAC3: u16 = 0x0272;
pub const WAVE_FORMAT_IMC: u16 = 0x0401;
pub const WAVE_FORMAT_INDEO_AUDIO: u16 = 0x0402;
pub const WAVE_FORMAT_ON2_AVC: u16 = 0x0500;
pub const WAVE_FORMAT_ON2_AVC_2: u16 = 0x0501;
pub const WAVE_FORMAT_QNAP_ADTS: u16 = 0x0AAC;
pub const WAVE_FORMAT_AAC_ADTS: u16 = 0x1600;
pub const WAVE_FORMAT_AAC_2: u16 = 0x1601;
pub const WAVE_FORMAT_AAC_LATM: u16 = 0x1602;
pub const WAVE_FORMAT_HEAAC: u16 = 0x1610;
pub const WAVE_FORMAT_A52: u16 = 0x2000;
pub const WAVE_FORMAT_DTSINC_DTS: u16 = 0x2001;
pub const WAVE_FORMAT_DIVIO_AAC: u16 = 0x4143;
pub const WAVE_FORMAT_VORBIS: u16 = 0x566f;
pub const WAVE_FORMAT_VORB_1: u16 = 0x674f;
pub const WAVE_FORMAT_VORB_2: u16 = 0x6750;
pub const WAVE_FORMAT_VORB_3: u16 = 0x6751;
pub const WAVE_FORMAT_VORB_1PLUS: u16 = 0x676f;
pub const WAVE_FORMAT_VORB_2PLUS: u16 = 0x6770;
pub const WAVE_FORMAT_VORB_3PLUS: u16 = 0x6771;
pub const WAVE_FORMAT_ALAC: u16 = 0x6c61;
pub const WAVE_FORMAT_OPUS: u16 = 0x704f;
pub const WAVE_FORMAT_AVCODEC_AAC: u16 = 0x706D;
pub const WAVE_FORMAT_AMR_NB: u16 = 0x7361;
pub const WAVE_FORMAT_AMR_WB: u16 = 0x7362;
pub const WAVE_FORMAT_AMR_WP: u16 = 0x7363;
pub const WAVE_FORMAT_GSM_AMR_FIXED: u16 = 0x7A21;
pub const WAVE_FORMAT_GSM_AMR: u16 = 0x7A22;
pub const WAVE_FORMAT_G723_1: u16 = 0xa100;
pub const WAVE_FORMAT_AAC_MS: u16 = 0xa106;
pub const WAVE_FORMAT_AAC_3: u16 = 0xa106;
pub const WAVE_FORMAT_SPEEX: u16 = 0xa109;
pub const WAVE_FORMAT_FLAC: u16 = 0xf1ac;
pub const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

// ============================================================================
// GUID SubFormat IDs
// ============================================================================

pub const VLC_KSDATAFORMAT_SUBTYPE_ATRAC3P: Guid =
    Guid::new(0xE923_AABF, 0xCB58, 0x4471, [0xA1, 0x19, 0xFF, 0xFA, 0x01, 0xE4, 0xCE, 0x62]);
pub const VLC_KSDATAFORMAT_SUBTYPE_UNKNOWN: Guid =
    Guid::new(0x0000_0000, 0x0000, 0x0000, [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
pub const VLC_WAVEFORMATEX_GUIDBASE: Guid =
    Guid::new(0x0000_0000, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const VLC_AMBISONIC_SUBTYPE_PCM: Guid =
    Guid::new(0x0000_0001, 0x0721, 0x11D3, [0x86, 0x44, 0xC8, 0xC1, 0xCA, 0x00, 0x00, 0x00]);
pub const VLC_AMBISONIC_SUBTYPE_IEEE_FLOAT: Guid =
    Guid::new(0x0000_0003, 0x0721, 0x11D3, [0x86, 0x44, 0xC8, 0xC1, 0xCA, 0x00, 0x00, 0x00]);
pub const VLC_DFPWM_SUBTYPE: Guid =
    Guid::new(0x38FA_C13A, 0x1D81, 0x6143, [0xA4, 0x0D, 0xCE, 0x53, 0xCA, 0x60, 0x7C, 0xD1]);

// ============================================================================
// Microsoft speaker definitions
// ============================================================================

pub const WAVE_SPEAKER_FRONT_LEFT: u32 = 0x1;
pub const WAVE_SPEAKER_FRONT_RIGHT: u32 = 0x2;
pub const WAVE_SPEAKER_FRONT_CENTER: u32 = 0x4;
pub const WAVE_SPEAKER_LOW_FREQUENCY: u32 = 0x8;
pub const WAVE_SPEAKER_BACK_LEFT: u32 = 0x10;
pub const WAVE_SPEAKER_BACK_RIGHT: u32 = 0x20;
pub const WAVE_SPEAKER_FRONT_LEFT_OF_CENTER: u32 = 0x40;
pub const WAVE_SPEAKER_FRONT_RIGHT_OF_CENTER: u32 = 0x80;
pub const WAVE_SPEAKER_BACK_CENTER: u32 = 0x100;
pub const WAVE_SPEAKER_SIDE_LEFT: u32 = 0x200;
pub const WAVE_SPEAKER_SIDE_RIGHT: u32 = 0x400;
pub const WAVE_SPEAKER_TOP_CENTER: u32 = 0x800;
pub const WAVE_SPEAKER_TOP_FRONT_LEFT: u32 = 0x1000;
pub const WAVE_SPEAKER_TOP_FRONT_CENTER: u32 = 0x2000;
pub const WAVE_SPEAKER_TOP_FRONT_RIGHT: u32 = 0x4000;
pub const WAVE_SPEAKER_TOP_BACK_LEFT: u32 = 0x8000;
pub const WAVE_SPEAKER_TOP_BACK_CENTER: u32 = 0x1_0000;
pub const WAVE_SPEAKER_TOP_BACK_RIGHT: u32 = 0x2_0000;

/// Entry mapping a `WAVEFORMATEX` `wFormatTag` to a VLC FourCC and human-readable name.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WaveFormatTagEntry {
    pub tag: u16,
    pub fourcc: VlcFourcc,
    pub name: &'static str,
}

/// Ordered mapping table from `wFormatTag` to VLC FourCC (`wave_format_tag_to_fourcc`).
pub const WAVE_FORMAT_TAG_TO_FOURCC: &[WaveFormatTagEntry] = &[
    WaveFormatTagEntry { tag: WAVE_FORMAT_PCM, fourcc: fourcc(b'a', b'r', b'a', b'w'), name: "Raw audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_PCM, fourcc: VLC_CODEC_S8, name: "PCM S8 audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_PCM, fourcc: VLC_CODEC_S16L, name: "PCM S16L audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_PCM, fourcc: VLC_CODEC_S24L, name: "PCM S24L audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_PCM, fourcc: VLC_CODEC_S32L, name: "PCM S32L audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_ADPCM, fourcc: VLC_CODEC_ADPCM_MS, name: "ADPCM" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_IEEE_FLOAT, fourcc: fourcc(b'a', b'f', b'l', b't'), name: "IEEE Float audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_IEEE_FLOAT, fourcc: VLC_CODEC_F32L, name: "PCM 32 (Float) audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_IEEE_FLOAT, fourcc: VLC_CODEC_F64L, name: "PCM 64 (Float) audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_ALAW, fourcc: VLC_CODEC_ALAW, name: "A-Law" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_MULAW, fourcc: VLC_CODEC_MULAW, name: "Mu-Law" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_IMA_ADPCM, fourcc: VLC_CODEC_ADPCM_IMA_WAV, name: "Ima-ADPCM" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_CREATIVE_ADPCM, fourcc: VLC_CODEC_ADPCM_CREATIVE, name: "Creative ADPCM" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_YAMAHA_ADPCM, fourcc: VLC_CODEC_ADPCM_YAMAHA, name: "Yamaha ADPCM" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_TRUESPEECH, fourcc: VLC_CODEC_TRUESPEECH, name: "Truespeech" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_GSM610, fourcc: VLC_CODEC_GSM_MS, name: "Microsoft WAV GSM" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_MSNAUDIO, fourcc: VLC_CODEC_GSM_MS, name: "Microsoft MSN Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_SHARP_G726, fourcc: VLC_CODEC_ADPCM_G726, name: "G.726 ADPCM" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_G726_ADPCM, fourcc: VLC_CODEC_ADPCM_G726, name: "G.726 ADPCM" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_G723_1, fourcc: VLC_CODEC_G723_1, name: "G.723.1" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_MSG723, fourcc: VLC_CODEC_G723_1, name: "Microsoft G.723 [G723.1]" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_VIVOG723, fourcc: VLC_CODEC_G723_1, name: "Vivo G.723.1" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_MPEGLAYER3, fourcc: VLC_CODEC_MP3, name: "Mpeg Audio Layer 3" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_MPEG, fourcc: VLC_CODEC_MPGA, name: "Mpeg Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AMR_NARROWBAND, fourcc: VLC_CODEC_AMR_NB, name: "AMR NB" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AMR_NB, fourcc: VLC_CODEC_AMR_NB, name: "AMR NB" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AMR_NB_2, fourcc: VLC_CODEC_AMR_NB, name: "AMR NB" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AMR_WIDEBAND, fourcc: VLC_CODEC_AMR_WB, name: "AMR Wideband" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AMR_WB, fourcc: VLC_CODEC_AMR_WB, name: "AMR Wideband" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_SIPRO, fourcc: VLC_CODEC_SIPR, name: "Sipr Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_A52, fourcc: VLC_CODEC_A52, name: "DVM AC-3" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_WMA1, fourcc: VLC_CODEC_WMA1, name: "Window Media Audio v1" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_WMA2, fourcc: VLC_CODEC_WMA2, name: "Window Media Audio v2" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_WMAP, fourcc: VLC_CODEC_WMAP, name: "Window Media Audio 9 Professional" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_WMAL, fourcc: VLC_CODEC_WMAL, name: "Window Media Audio 9 Lossless" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_WMAS, fourcc: VLC_CODEC_WMAS, name: "Window Media Audio 9 Speech" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_ATRAC3, fourcc: VLC_CODEC_ATRAC3, name: "Sony Atrac3" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_SONY_ATRAC3, fourcc: VLC_CODEC_ATRAC3, name: "Sony Atrac3" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_DK3, fourcc: VLC_CODEC_ADPCM_DK3, name: "Duck DK3" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_DK4, fourcc: VLC_CODEC_ADPCM_DK4, name: "Duck DK4" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_DTSINC_DTS, fourcc: VLC_CODEC_DTS, name: "DTS Coherent Acoustics" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_DTS, fourcc: VLC_CODEC_DTS, name: "DTS Coherent Acoustics" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_DIVIO_AAC, fourcc: VLC_CODEC_MP4A, name: "MPEG-4 Audio (Divio)" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AAC, fourcc: VLC_CODEC_MP4A, name: "MPEG-4 Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_QNAP_ADTS, fourcc: VLC_CODEC_MP4A, name: "MPEG-4 ADTS Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AAC_ADTS, fourcc: VLC_CODEC_MP4A, name: "MPEG-4 ADTS Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AAC_2, fourcc: VLC_CODEC_MP4A, name: "MPEG-4 Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AAC_3, fourcc: VLC_CODEC_MP4A, name: "MPEG-4 Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AAC_LATM, fourcc: VLC_CODEC_MP4A, name: "MPEG-4 LATM Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_HEAAC, fourcc: VLC_CODEC_MP4A, name: "MPEG-4 Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_ALAC, fourcc: VLC_CODEC_ALAC, name: "Apple Lossless" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_OPUS, fourcc: VLC_CODEC_OPUS, name: "Opus Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AVCODEC_AAC, fourcc: VLC_CODEC_MP4A, name: "MPEG-4 Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_AAC_MS, fourcc: VLC_CODEC_MP4A, name: "MPEG-4 Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_VORBIS, fourcc: VLC_CODEC_VORBIS, name: "Vorbis Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_VORB_1, fourcc: fourcc(b'v', b'o', b'r', b'1'), name: "Vorbis 1 Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_VORB_1PLUS, fourcc: fourcc(b'v', b'o', b'1', b'+'), name: "Vorbis 1+ Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_VORB_2, fourcc: fourcc(b'v', b'o', b'r', b'2'), name: "Vorbis 2 Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_VORB_2PLUS, fourcc: fourcc(b'v', b'o', b'2', b'+'), name: "Vorbis 2+ Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_VORB_3, fourcc: fourcc(b'v', b'o', b'r', b'3'), name: "Vorbis 3 Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_VORB_3PLUS, fourcc: fourcc(b'v', b'o', b'3', b'+'), name: "Vorbis 3+ Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_SPEEX, fourcc: VLC_CODEC_SPEEX, name: "Speex Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_FLAC, fourcc: VLC_CODEC_FLAC, name: "FLAC Audio" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_GSM_AMR_FIXED, fourcc: VLC_CODEC_AMR_NB, name: "GSM-AMR Audio CBR, no SID" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_GSM_AMR, fourcc: VLC_CODEC_AMR_NB, name: "GSM-AMR Audio VBR, SID" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_ULEAD_DV_AUDIO_NTSC, fourcc: VLC_CODEC_ULEAD_DV_AUDIO_NTSC, name: "Ulead DV audio NTSC" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_ULEAD_DV_AUDIO_PAL, fourcc: VLC_CODEC_ULEAD_DV_AUDIO_PAL, name: "Ulead DV audio PAL" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_IMC, fourcc: VLC_CODEC_IMC, name: "IMC" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_INDEO_AUDIO, fourcc: VLC_CODEC_INDEO_AUDIO, name: "Indeo Audio Coder" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_VOXWARE_RT29, fourcc: VLC_CODEC_METASOUND, name: "VoxWare MetaSound" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_ON2_AVC, fourcc: VLC_CODEC_ON2AVC, name: "On2 Audio for Video Codec (VP7)" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_ON2_AVC_2, fourcc: VLC_CODEC_ON2AVC, name: "On2 Audio for Video Codec (VP6)" },
    WaveFormatTagEntry { tag: WAVE_FORMAT_UNKNOWN, fourcc: VLC_CODEC_UNKNOWN, name: "Unknown" },
];

/// Map a `WAVEFORMATEX` `wFormatTag` to `(VlcFourcc, name)`.
///
/// Mirrors `wf_tag_to_fourcc`: returns `(VLC_CODEC_UNKNOWN, "Unknown")` when
/// `tag` is `0` (`WAVE_FORMAT_UNKNOWN`) or not present in [`WAVE_FORMAT_TAG_TO_FOURCC`].
pub fn wf_tag_to_fourcc(tag: u16) -> (VlcFourcc, &'static str) {
    for entry in WAVE_FORMAT_TAG_TO_FOURCC {
        if entry.tag == 0 || entry.tag == tag {
            return (entry.fourcc, entry.name);
        }
    }
    (VLC_CODEC_UNKNOWN, "Unknown")
}

/// Map a `VlcFourcc` to the first matching `WAVEFORMATEX` `wFormatTag`.
///
/// Mirrors `fourcc_to_wf_tag`: returns `WAVE_FORMAT_UNKNOWN` (`0x0000`) when
/// no entry matches.
pub fn fourcc_to_wf_tag(fcc: VlcFourcc) -> u16 {
    for entry in WAVE_FORMAT_TAG_TO_FOURCC {
        if entry.tag == 0 || entry.fourcc == fcc {
            return entry.tag;
        }
    }
    WAVE_FORMAT_UNKNOWN
}

/// Entry mapping a `WAVEFORMATEXTENSIBLE` `SubFormat` GUID to a VLC FourCC and name.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SubFormatTagEntry {
    pub guid_tag: Guid,
    pub fourcc: VlcFourcc,
    pub name: &'static str,
}

/// Ordered mapping table from `SubFormat` GUID to VLC FourCC (`sub_format_tag_to_fourcc`).
pub const SUB_FORMAT_TAG_TO_FOURCC: &[SubFormatTagEntry] = &[
    SubFormatTagEntry {
        guid_tag: VLC_AMBISONIC_SUBTYPE_PCM,
        fourcc: fourcc(b'a', b'r', b'a', b'w'),
        name: "Ambisonic B format (PCM)",
    },
    SubFormatTagEntry {
        guid_tag: VLC_AMBISONIC_SUBTYPE_IEEE_FLOAT,
        fourcc: fourcc(b'a', b'f', b'l', b't'),
        name: "Ambisonic B format (IEEE float)",
    },
    SubFormatTagEntry {
        guid_tag: VLC_KSDATAFORMAT_SUBTYPE_ATRAC3P,
        fourcc: VLC_CODEC_ATRAC3P,
        name: "Sony Atrac3+",
    },
    SubFormatTagEntry {
        guid_tag: VLC_DFPWM_SUBTYPE,
        fourcc: VLC_CODEC_DFPWM,
        name: "DFPWMa",
    },
    SubFormatTagEntry {
        guid_tag: VLC_KSDATAFORMAT_SUBTYPE_UNKNOWN,
        fourcc: VLC_CODEC_UNKNOWN,
        name: "Unknown",
    },
];

/// Compare the base fields (`data2`, `data3`, `data4`) of two GUIDs.
///
/// Mirrors `guidcmpbase`: returns `true` when `data2`, `data3`, and `data4` match.
#[inline]
pub fn guidcmpbase(s1: &Guid, s2: &Guid) -> bool {
    s1.data2 == s2.data2 && s1.data3 == s2.data3 && s1.data4 == s2.data4
}

/// Compare two GUIDs for full equality.
///
/// Mirrors `guidcmp`: returns `true` if identical, `false` otherwise.
#[inline]
pub fn guidcmp(s1: &Guid, s2: &Guid) -> bool {
    s1.data1 == s2.data1 && guidcmpbase(s1, s2)
}

/// Map a `WAVEFORMATEXTENSIBLE` `SubFormat` GUID to `(VlcFourcc, name)`.
///
/// Mirrors `sf_tag_to_fourcc`: checks [`SUB_FORMAT_TAG_TO_FOURCC`] first, and
/// if not found and the base GUID matches [`VLC_WAVEFORMATEX_GUIDBASE`],
/// delegates `guid_tag.data1 as u16` to [`wf_tag_to_fourcc`]. Otherwise returns
/// `(VLC_CODEC_UNKNOWN, "Unknown")`.
pub fn sf_tag_to_fourcc(guid_tag: &Guid) -> (VlcFourcc, &'static str) {
    for entry in SUB_FORMAT_TAG_TO_FOURCC {
        if guidcmp(&entry.guid_tag, &VLC_KSDATAFORMAT_SUBTYPE_UNKNOWN) {
            break;
        }
        if guidcmp(&entry.guid_tag, guid_tag) {
            return (entry.fourcc, entry.name);
        }
    }

    if guidcmpbase(guid_tag, &VLC_WAVEFORMATEX_GUIDBASE) {
        wf_tag_to_fourcc(guid_tag.data1 as u16)
    } else {
        (VLC_CODEC_UNKNOWN, "Unknown")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wf_tag_and_fourcc_roundtrip() {
        let (fcc, name) = wf_tag_to_fourcc(WAVE_FORMAT_PCM);
        assert_eq!(fcc, fourcc(b'a', b'r', b'a', b'w'));
        assert_eq!(name, "Raw audio");

        let (mp3_fcc, mp3_name) = wf_tag_to_fourcc(WAVE_FORMAT_MPEGLAYER3);
        assert_eq!(mp3_fcc, VLC_CODEC_MP3);
        assert_eq!(mp3_name, "Mpeg Audio Layer 3");
        assert_eq!(fourcc_to_wf_tag(VLC_CODEC_MP3), WAVE_FORMAT_MPEGLAYER3);

        // Unknown tag and fourcc fall back to unknown sentinel.
        let (unk_fcc, unk_name) = wf_tag_to_fourcc(0x9999);
        assert_eq!(unk_fcc, VLC_CODEC_UNKNOWN);
        assert_eq!(unk_name, "Unknown");
        assert_eq!(fourcc_to_wf_tag(fourcc(b'z', b'z', b'z', b'z')), WAVE_FORMAT_UNKNOWN);
    }

    #[test]
    fn sf_tag_lookup_and_guidbase_fallback() {
        let (atrac_fcc, atrac_name) = sf_tag_to_fourcc(&VLC_KSDATAFORMAT_SUBTYPE_ATRAC3P);
        assert_eq!(atrac_fcc, VLC_CODEC_ATRAC3P);
        assert_eq!(atrac_name, "Sony Atrac3+");

        // Construct a WAVEFORMATEX-derived GUID for WAVE_FORMAT_FLAC (0xf1ac).
        let mut flac_guid = VLC_WAVEFORMATEX_GUIDBASE;
        flac_guid.data1 = u32::from(WAVE_FORMAT_FLAC);
        assert!(guidcmpbase(&flac_guid, &VLC_WAVEFORMATEX_GUIDBASE));
        assert!(!guidcmp(&flac_guid, &VLC_WAVEFORMATEX_GUIDBASE));

        let (flac_fcc, flac_name) = sf_tag_to_fourcc(&flac_guid);
        assert_eq!(flac_fcc, VLC_CODEC_FLAC);
        assert_eq!(flac_name, "FLAC Audio");

        // Unrelated GUID returns Unknown.
        let other = Guid::new(1, 2, 3, [4; 8]);
        assert_eq!(sf_tag_to_fourcc(&other), (VLC_CODEC_UNKNOWN, "Unknown"));
    }

    #[test]
    fn binary_headers_roundtrip_and_reject_short_buffers() {
        let wf_ext = WaveFormatExtensible {
            format: WaveFormatEx {
                w_format_tag: WAVE_FORMAT_EXTENSIBLE,
                n_channels: 6,
                n_samples_per_sec: 48_000,
                n_avg_bytes_per_sec: 1_152_000,
                n_block_align: 24,
                w_bits_per_sample: 32,
                cb_size: 22,
            },
            samples: WaveFormatExtensibleSamples::from_valid_bits_per_sample(24),
            dw_channel_mask: WAVE_SPEAKER_FRONT_LEFT
                | WAVE_SPEAKER_FRONT_RIGHT
                | WAVE_SPEAKER_FRONT_CENTER
                | WAVE_SPEAKER_LOW_FREQUENCY
                | WAVE_SPEAKER_BACK_LEFT
                | WAVE_SPEAKER_BACK_RIGHT,
            sub_format: VLC_AMBISONIC_SUBTYPE_IEEE_FLOAT,
        };
        let bytes = wf_ext.to_le_bytes();
        assert_eq!(WaveFormatExtensible::from_le_bytes(&bytes), Ok(wf_ext));
        assert!(WaveFormatExtensible::from_le_bytes(&bytes[..39]).is_err());

        let iec = WaveFormatExtensibleIec61937 {
            format_ext: wf_ext,
            dw_encoded_samples_per_sec: 192_000,
            dw_encoded_channel_count: 8,
            dw_average_bytes_per_sec: 768_000,
        };
        let iec_bytes = iec.to_le_bytes();
        assert_eq!(WaveFormatExtensibleIec61937::from_le_bytes(&iec_bytes), Ok(iec));

        let bih = VlcBitmapInfoHeader {
            bi_size: 40,
            bi_width: 1920,
            bi_height: 1080,
            bi_planes: 1,
            bi_bit_count: 24,
            bi_compression: u32::from_le_bytes(*b"H264"),
            bi_size_image: 1920 * 1080 * 3,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };
        assert_eq!(VlcBitmapInfoHeader::from_le_bytes(&bih.to_le_bytes()), Ok(bih));
        assert!(VlcBitmapInfoHeader::from_le_bytes(&[0u8; 39]).is_err());
    }

    #[test]
    fn wave_header_and_guid_display() {
        let wh = WaveHeader {
            main_chunk_id: u32::from_le_bytes(*b"RIFF"),
            length: 1000,
            chunk_type_id: u32::from_le_bytes(*b"WAVE"),
            sub_chunk_id: u32::from_le_bytes(*b"fmt "),
            sub_chunk_length: 16,
            format: WAVE_FORMAT_PCM,
            modus: 2,
            sample_freq: 44_100,
            bytes_per_sec: 176_400,
            bytes_per_sample: 4,
            bits_per_sample: 16,
            data_chunk_id: u32::from_le_bytes(*b"data"),
            data_length: 964,
        };
        assert_eq!(WaveHeader::from_le_bytes(&wh.to_le_bytes()), Ok(wh));

        assert_eq!(
            guid_format(&VLC_WAVEFORMATEX_GUIDBASE),
            "0x00000000-0x0000-0x0010-0x800000aa00389b71"
        );
    }
}
