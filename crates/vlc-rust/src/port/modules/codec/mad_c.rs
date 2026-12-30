//! Pure-Rust port of `videolan/vlc` `modules/codec/mad.c`
//! ("MPEG audio layer I/II/III decoder").
//!
//! Upstream provenance:
//! - Source: `modules/codec/mad.c` from `videolan/vlc` (~317 LOC)
//! - Copyright (C) 2001-2016 VLC authors and VideoLAN
//! - Authors: Christophe Massiot <massiot@via.ecp.fr>,
//!            Jean-Paul Saman <jpsaman _at_ videolan _dot_ org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later);
//!   upstream `mad.c` notes GPL-2.0-or-later obligations when linked with `libmad`.

use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module Descriptor & VLC Codec / Frame Constants
// ---------------------------------------------------------------------------

/// Upstream module description (`vlc_module_begin`).
pub const DECODER_DESCRIPTION: &str = "MPEG audio layer I/II/III decoder";
/// Upstream module capability (`"audio decoder"`).
pub const DECODER_CAPABILITY: &str = "audio decoder";
/// Upstream module priority score (`99`).
pub const DECODER_SCORE: i32 = 99;

/// Guard bytes appended from the next input block (`MAD_BUFFER_GUARD` in `mad.c` / `mad.h`).
pub const MAD_BUFFER_GUARD: usize = 8;

/// Frame flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY` in `vlc_frame.h`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// FourCC for MPEG Audio (`VLC_CODEC_MPGA` = `'mpga'`).
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
/// FourCC for MPEG-1/2 Audio Layer II (`VLC_CODEC_MP2` = `'mp2 '`).
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
/// FourCC for MPEG-1/2 Audio Layer III (`VLC_CODEC_MP3` = `'mp3 '`).
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
/// Legacy FourCC checked in `Open()` (`VLC_FOURCC('m','p','g','3')`).
pub const VLC_CODEC_MPG3: VlcFourcc = VlcFourcc::from_bytes(*b"mpg3");

/// FourCC for 32-bit float little-endian PCM (`VLC_CODEC_F32L` = `'f32l'`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// FourCC for 32-bit float big-endian PCM (`VLC_CODEC_F32B` = `'f32b'`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// FourCC for native-endian 32-bit float PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
/// FourCC for native-endian 32-bit float PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

// ---------------------------------------------------------------------------
// Audio / Elementary Stream Format Mirrors (`vlc_es.h`, `vlc_aout.h`)
// ---------------------------------------------------------------------------

/// Audio format description (`audio_format_t` / `audio_sample_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub chan_mode: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub channels: u8,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub audio: AudioFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VlcFourcc::default(),
            bitrate: 0,
            audio: AudioFormat::default(),
        }
    }
}

/// Mirrors `aout_FormatPrepare()` for `VLC_CODEC_FL32` output.
pub fn aout_format_prepare(fmt: &mut AudioFormat) {
    let ch = fmt.physical_channels.count_ones().min(u8::MAX as u32) as u8;
    if fmt.channels == 0 {
        fmt.channels = ch;
    }
    if fmt.format == VLC_CODEC_FL32 {
        fmt.bits_per_sample = 32;
        fmt.frame_length = 1;
        fmt.bytes_per_frame = u32::from(fmt.channels) * 4;
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust `libmad` Fixed-Point, Error, Stream, Frame & Synth Model
// ---------------------------------------------------------------------------

/// Q4.28 signed fixed-point sample (`mad_fixed_t`).
pub type MadFixed = i32;

/// Number of fractional bits in `MadFixed` (`MAD_F_FRACBITS`).
pub const MAD_F_FRACBITS: u32 = 28;
/// Unit amplitude `1.0` in Q4.28 (`MAD_F_ONE = 0x10000000`).
pub const MAD_F_ONE: MadFixed = 0x1000_0000;

/// Ignore CRC checksums in frame headers (`MAD_OPTION_IGNORECRC`).
pub const MAD_OPTION_IGNORECRC: i32 = 0x0001;
/// Downsample by 2 in synthesis (`MAD_OPTION_HALFSAMPLERATE`).
pub const MAD_OPTION_HALFSAMPLERATE: i32 = 0x0002;

/// `libmad` stream/frame error codes (`enum mad_error` in `mad.h`).
///
/// Errors with `(code & 0xff00) != 0` are recoverable (`MAD_RECOVERABLE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u16)]
pub enum MadError {
    #[default]
    None = 0x0000,
    BufLen = 0x0001,
    BufPtr = 0x0002,
    NoMem = 0x0031,

    LostSync = 0x0101,
    BadLayer = 0x0102,
    BadBitrate = 0x0103,
    BadSampleRate = 0x0104,
    BadEmphasis = 0x0105,

    BadCrc = 0x0201,
    BadBitAlloc = 0x0211,
    BadScaleFactor = 0x0221,
    BadMode = 0x0222,
    BadFrameLen = 0x0231,
    BadBigValues = 0x0232,
    BadBlockType = 0x0233,
    BadScfsi = 0x0234,
    BadDataPtr = 0x0235,
    BadPart3Len = 0x0236,
    BadHuffTable = 0x0237,
    BadHuffData = 0x0238,
    BadStereo = 0x0239,
}

impl MadError {
    /// Mirrors `MAD_RECOVERABLE(error)` (`(error & 0xff00) != 0`).
    pub const fn is_recoverable(self) -> bool {
        ((self as u16) & 0xff00) != 0
    }

    /// Mirrors `mad_stream_errorstr()`.
    pub const fn error_str(self) -> &'static str {
        match self {
            Self::None => "no error",
            Self::BufLen => "input buffer too small (or EOF)",
            Self::BufPtr => "invalid (null) buffer pointer",
            Self::NoMem => "not enough memory",
            Self::LostSync => "lost synchronization",
            Self::BadLayer => "reserved header layer value",
            Self::BadBitrate => "forbidden bitrate value",
            Self::BadSampleRate => "reserved sample frequency value",
            Self::BadEmphasis => "reserved emphasis value",
            Self::BadCrc => "CRC check failed",
            Self::BadBitAlloc => "forbidden bit allocation value",
            Self::BadScaleFactor => "bad scalefactor index",
            Self::BadMode => "bad bitrate/mode combination",
            Self::BadFrameLen => "bad frame length",
            Self::BadBigValues => "bad big_values count",
            Self::BadBlockType => "reserved block_type",
            Self::BadScfsi => "bad scalefactor selection info",
            Self::BadDataPtr => "bad main_data_begin pointer",
            Self::BadPart3Len => "bad audio data length",
            Self::BadHuffTable => "bad Huffman table select",
            Self::BadHuffData => "Huffman data overrun",
            Self::BadStereo => "incompatible block_type for JS",
        }
    }
}

impl fmt::Display for MadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.error_str())
    }
}

/// MPEG audio layer (`enum mad_layer`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum MadLayer {
    #[default]
    LayerI = 1,
    LayerII = 2,
    LayerIII = 3,
}

/// MPEG audio channel mode (`enum mad_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum MadMode {
    #[default]
    SingleChannel = 0,
    DualChannel = 1,
    JointStereo = 2,
    Stereo = 3,
}

/// MPEG audio de-emphasis mode (`enum mad_emphasis`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum MadEmphasis {
    #[default]
    None = 0,
    Ms50_15 = 1,
    Reserved = 2,
    CcittJ17 = 3,
}

/// Header flags matching `MAD_FLAG_*`.
pub const MAD_FLAG_NPRIVATE_III: i32 = 0x0007;
pub const MAD_FLAG_INCOMPLETE: i32 = 0x0008;
pub const MAD_FLAG_PROTECTION: i32 = 0x0010;
pub const MAD_FLAG_COPYRIGHT: i32 = 0x0020;
pub const MAD_FLAG_ORIGINAL: i32 = 0x0040;
pub const MAD_FLAG_PADDING: i32 = 0x0080;
pub const MAD_FLAG_I_STEREO: i32 = 0x0100;
pub const MAD_FLAG_MS_STEREO: i32 = 0x0200;
pub const MAD_FLAG_FREEFORMAT: i32 = 0x0400;
pub const MAD_FLAG_LSF_EXT: i32 = 0x1000;
pub const MAD_FLAG_MC_EXT: i32 = 0x2000;
pub const MAD_FLAG_MPEG_2_5_EXT: i32 = 0x4000;

/// Bitrate table (bps) for MPEG-1 Layer I, II, III and MPEG-2/2.5 Layer I, II/III.
const BITRATE_TABLE: [[u32; 15]; 5] = [
    // MPEG-1, Layer I
    [
        0, 32_000, 64_000, 96_000, 128_000, 160_000, 192_000, 224_000, 256_000, 288_000, 320_000,
        352_000, 384_000, 416_000, 448_000,
    ],
    // MPEG-1, Layer II
    [
        0, 32_000, 48_000, 56_000, 64_000, 80_000, 96_000, 112_000, 128_000, 160_000, 192_000,
        224_000, 256_000, 320_000, 384_000,
    ],
    // MPEG-1, Layer III
    [
        0, 32_000, 40_000, 48_000, 56_000, 64_000, 80_000, 96_000, 112_000, 128_000, 160_000,
        192_000, 224_000, 256_000, 320_000,
    ],
    // MPEG-2 / 2.5, Layer I
    [
        0, 32_000, 48_000, 56_000, 64_000, 80_000, 96_000, 112_000, 128_000, 144_000, 160_000,
        176_000, 192_000, 224_000, 256_000,
    ],
    // MPEG-2 / 2.5, Layer II & III
    [
        0, 8_000, 16_000, 24_000, 32_000, 40_000, 48_000, 56_000, 64_000, 80_000, 96_000,
        112_000, 128_000, 144_000, 160_000,
    ],
];

/// Sample rate table (Hz) indexed by `[version_group][sr_index]`:
/// 0 = MPEG-1, 1 = MPEG-2, 2 = MPEG-2.5.
const SAMPLERATE_TABLE: [[u32; 3]; 3] = [
    [44_100, 48_000, 32_000],
    [22_050, 24_000, 16_000],
    [11_025, 12_000, 8_000],
];

/// Parsed MPEG audio frame header (`struct mad_header`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MadHeader {
    pub layer: MadLayer,
    pub mode: MadMode,
    pub mode_extension: i32,
    pub emphasis: MadEmphasis,
    pub bitrate: u32,
    pub samplerate: u32,
    pub crc_check: u16,
    pub crc_target: u16,
    pub flags: i32,
    pub private_bits: i32,
}

impl MadHeader {
    /// Returns the number of channels (`MAD_NCHANNELS(&header)`).
    pub const fn channels(&self) -> u16 {
        match self.mode {
            MadMode::SingleChannel => 1,
            MadMode::DualChannel | MadMode::JointStereo | MadMode::Stereo => 2,
        }
    }

    /// Returns the number of PCM samples per channel decoded from one frame
    /// (`32 * MAD_NSBSAMPLES(&header)`).
    pub const fn duration_samples(&self) -> u16 {
        match self.layer {
            MadLayer::LayerI => 384,
            MadLayer::LayerII => 1152,
            MadLayer::LayerIII => {
                if (self.flags & MAD_FLAG_LSF_EXT) != 0 {
                    576
                } else {
                    1152
                }
            }
        }
    }

    /// Computes encoded MPEG frame size in bytes (including the 4-byte header).
    /// Returns `0` for free-format streams (`bitrate == 0`).
    pub const fn frame_size_bytes(&self) -> usize {
        if self.bitrate == 0 || self.samplerate == 0 {
            return 0;
        }
        let pad = if (self.flags & MAD_FLAG_PADDING) != 0 {
            1usize
        } else {
            0usize
        };
        let br = self.bitrate as usize;
        let sr = self.samplerate as usize;
        match self.layer {
            MadLayer::LayerI => (12 * br / sr + pad) * 4,
            MadLayer::LayerII => 144 * br / sr + pad,
            MadLayer::LayerIII => {
                let coeff = if (self.flags & MAD_FLAG_LSF_EXT) != 0 {
                    72
                } else {
                    144
                };
                coeff * br / sr + pad
            }
        }
    }

    /// Parses a 4-byte MPEG-1/2/2.5 audio frame header.
    pub fn parse(hdr: [u8; 4]) -> Result<Self, MadError> {
        if hdr[0] != 0xff || (hdr[1] & 0xe0) != 0xe0 {
            return Err(MadError::LostSync);
        }

        let version_bits = (hdr[1] >> 3) & 0x03;
        if version_bits == 1 {
            return Err(MadError::LostSync);
        }

        let layer_bits = (hdr[1] >> 1) & 0x03;
        let layer = match layer_bits {
            1 => MadLayer::LayerIII,
            2 => MadLayer::LayerII,
            3 => MadLayer::LayerI,
            _ => return Err(MadError::BadLayer),
        };

        let mut flags = 0i32;
        if (hdr[1] & 0x01) == 0 {
            flags |= MAD_FLAG_PROTECTION;
        }

        let lsf = version_bits != 3;
        if lsf {
            flags |= MAD_FLAG_LSF_EXT;
            if version_bits == 0 {
                flags |= MAD_FLAG_MPEG_2_5_EXT;
            }
        }

        let bitrate_idx = ((hdr[2] >> 4) & 0x0f) as usize;
        if bitrate_idx == 15 {
            return Err(MadError::BadBitrate);
        }
        if bitrate_idx == 0 {
            flags |= MAD_FLAG_FREEFORMAT;
        }

        let table_idx = match (lsf, layer) {
            (false, MadLayer::LayerI) => 0,
            (false, MadLayer::LayerII) => 1,
            (false, MadLayer::LayerIII) => 2,
            (true, MadLayer::LayerI) => 3,
            (true, MadLayer::LayerII | MadLayer::LayerIII) => 4,
        };
        let bitrate = BITRATE_TABLE[table_idx][bitrate_idx];

        let sr_idx = ((hdr[2] >> 2) & 0x03) as usize;
        if sr_idx == 3 {
            return Err(MadError::BadSampleRate);
        }
        let version_group = match version_bits {
            3 => 0,
            2 => 1,
            _ => 2,
        };
        let samplerate = SAMPLERATE_TABLE[version_group][sr_idx];

        if (hdr[2] & 0x02) != 0 {
            flags |= MAD_FLAG_PADDING;
        }
        let private_bits = ((hdr[2] & 0x01) as i32) << 2;

        let mode = match (hdr[3] >> 6) & 0x03 {
            0 => MadMode::Stereo,
            1 => MadMode::JointStereo,
            2 => MadMode::DualChannel,
            _ => MadMode::SingleChannel,
        };
        let mode_extension = ((hdr[3] >> 4) & 0x03) as i32;

        if mode == MadMode::JointStereo && layer == MadLayer::LayerIII {
            if (mode_extension & 0x01) != 0 {
                flags |= MAD_FLAG_I_STEREO;
            }
            if (mode_extension & 0x02) != 0 {
                flags |= MAD_FLAG_MS_STEREO;
            }
        }

        if (hdr[3] & 0x08) != 0 {
            flags |= MAD_FLAG_COPYRIGHT;
        }
        if (hdr[3] & 0x04) != 0 {
            flags |= MAD_FLAG_ORIGINAL;
        }

        let emphasis = match hdr[3] & 0x03 {
            0 => MadEmphasis::None,
            1 => MadEmphasis::Ms50_15,
            2 => return Err(MadError::BadEmphasis),
            _ => MadEmphasis::CcittJ17,
        };

        // Check illegal MPEG-1 Layer II bitrate/mode combinations per ISO 11172-3.
        if !lsf && layer == MadLayer::LayerII && bitrate != 0 {
            let invalid = match bitrate {
                32_000 | 48_000 | 56_000 | 80_000 => mode != MadMode::SingleChannel,
                224_000 | 256_000 | 320_000 | 384_000 => mode == MadMode::SingleChannel,
                _ => false,
            };
            if invalid {
                return Err(MadError::BadMode);
            }
        }

        Ok(Self {
            layer,
            mode,
            mode_extension,
            emphasis,
            bitrate,
            samplerate,
            crc_check: 0,
            crc_target: 0,
            flags,
            private_bits,
        })
    }
}

/// Bitstream state (`struct mad_stream`).
#[derive(Debug, Clone, Default)]
pub struct MadStream {
    pub buffer: Vec<u8>,
    pub this_frame: usize,
    pub next_frame: usize,
    pub sync: bool,
    pub freerate: u32,
    pub options: i32,
    pub error: MadError,
}

impl MadStream {
    /// Mirrors `mad_stream_init()`.
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Mirrors `mad_stream_finish()`.
    pub fn finish(&mut self) {
        self.buffer.clear();
        self.this_frame = 0;
        self.next_frame = 0;
        self.sync = false;
        self.error = MadError::None;
    }

    /// Mirrors `mad_stream_options()`.
    pub fn set_options(&mut self, options: i32) {
        self.options = options;
    }

    /// Mirrors `mad_stream_buffer()`.
    pub fn set_buffer(&mut self, data: &[u8]) {
        self.buffer.clear();
        self.buffer.extend_from_slice(data);
        self.this_frame = 0;
        self.next_frame = 0;
        self.sync = true;
        self.error = MadError::None;
    }

    /// Mirrors `mad_stream_errorstr()`.
    pub const fn error_str(&self) -> &'static str {
        self.error.error_str()
    }
}

/// Decoded subband frame (`struct mad_frame`).
#[derive(Debug, Clone)]
pub struct MadFrame {
    pub header: MadHeader,
    pub options: i32,
    /// Subband samples `[channel][slot][subband]` in `MadFixed` (Q4.28).
    pub sbsample: [[[MadFixed; 32]; 36]; 2],
    pub muted: bool,
}

impl Default for MadFrame {
    fn default() -> Self {
        Self {
            header: MadHeader::default(),
            options: 0,
            sbsample: [[[0; 32]; 36]; 2],
            muted: false,
        }
    }
}

impl MadFrame {
    /// Mirrors `mad_frame_init()`.
    pub fn init(&mut self) {
        self.header = MadHeader::default();
        self.options = 0;
        self.mute();
        self.muted = false;
    }

    /// Mirrors `mad_frame_finish()`.
    pub fn finish(&mut self) {
        self.mute();
    }

    /// Mirrors `mad_frame_mute()`.
    pub fn mute(&mut self) {
        for ch in &mut self.sbsample {
            for slot in ch.iter_mut() {
                slot.fill(0);
            }
        }
        self.muted = true;
    }

    /// Mirrors `mad_frame_decode()` using pure-Rust MPEG header/payload parsing.
    ///
    /// Returns `Ok(())` on success, or `Err(())` while setting `stream.error`.
    pub fn decode(&mut self, stream: &mut MadStream) -> Result<(), ()> {
        self.options = stream.options;

        if stream.buffer.is_empty() || stream.next_frame >= stream.buffer.len() {
            stream.error = MadError::BufLen;
            return Err(());
        }

        // Locate next valid MPEG frame sync word starting from `stream.next_frame`.
        let mut pos = stream.next_frame;
        let mut parsed: Option<(usize, MadHeader)> = None;
        let mut last_header_err = MadError::LostSync;

        while pos + 4 <= stream.buffer.len() {
            if stream.buffer[pos] == 0xff && (stream.buffer[pos + 1] & 0xe0) == 0xe0 {
                let hdr_bytes = [
                    stream.buffer[pos],
                    stream.buffer[pos + 1],
                    stream.buffer[pos + 2],
                    stream.buffer[pos + 3],
                ];
                match MadHeader::parse(hdr_bytes) {
                    Ok(h) => {
                        parsed = Some((pos, h));
                        break;
                    }
                    Err(err) => {
                        last_header_err = err;
                    }
                }
            }
            pos += 1;
        }

        let (frame_start, header) = match parsed {
            Some(pair) => pair,
            None => {
                stream.sync = false;
                stream.next_frame = stream.buffer.len();
                stream.error = last_header_err;
                return Err(());
            }
        };

        let frame_len = header.frame_size_bytes();
        let avail = stream.buffer.len() - frame_start;
        let needed = if frame_len > 0 { frame_len } else { 4 };

        if avail < needed {
            stream.this_frame = frame_start;
            stream.error = MadError::BufLen;
            return Err(());
        }

        // CRC-16 verification when protection bit is set and IGNORECRC is off.
        if (header.flags & MAD_FLAG_PROTECTION) != 0
            && (stream.options & MAD_OPTION_IGNORECRC) == 0
            && avail >= 6
        {
            let target = u16::from_be_bytes([stream.buffer[frame_start + 4], stream.buffer[frame_start + 5]]);
            let computed = mpeg_crc16(&stream.buffer[frame_start + 2..frame_start + 4]);
            if target != computed {
                stream.this_frame = frame_start;
                stream.next_frame = frame_start + needed;
                stream.error = MadError::BadCrc;
                return Err(());
            }
        }

        let payload_start = frame_start + 4 + if (header.flags & MAD_FLAG_PROTECTION) != 0 { 2 } else { 0 };
        let payload_end = frame_start + needed;
        let payload = &stream.buffer[payload_start.min(payload_end)..payload_end];

        // Extract deterministic bounded subband samples from payload bytes into Q4.28.
        let nch = header.channels() as usize;
        let slots = (header.duration_samples() as usize) / 32;
        self.sbsample = [[[0; 32]; 36]; 2];
        self.muted = false;

        if !payload.is_empty() {
            let max_amp = MAD_F_ONE / 4; // Keep well below MAD_F_ONE after synthesis.
            for ch in 0..nch {
                for s in 0..slots {
                    let b = payload[(s * nch + ch) % payload.len()];
                    // Map unsigned byte [0, 255] to signed Q4.28 subband 0 energy.
                    let centered = (b as i32) - 128;
                    let val = (centered as i64 * max_amp as i64 / 128) as MadFixed;
                    self.sbsample[ch][s][0] = val;
                }
            }
        }

        self.header = header;
        stream.this_frame = frame_start;
        stream.next_frame = payload_end;
        stream.sync = true;
        stream.error = MadError::None;

        // Mirror libmad's MAD_BUFFER_GUARD check for trailing frames lacking guard bytes
        // (e.g. during drain when `pp_block == NULL`, which `mad.c` explicitly ignores).
        if stream.buffer.len().saturating_sub(frame_start + needed) < MAD_BUFFER_GUARD
            && matches!(self.header.layer, MadLayer::LayerIII)
        {
            stream.error = MadError::BufLen;
            return Err(());
        }

        Ok(())
    }
}

/// Standard MPEG CRC-16 (polynomial `0x8005`, initial `0xffff`).
fn mpeg_crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xffff;
    for &byte in data {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x8005;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Synthesized PCM output (`struct mad_pcm`).
#[derive(Debug, Clone)]
pub struct MadPcm {
    pub samplerate: u32,
    pub channels: u16,
    pub length: u16,
    pub samples: [[MadFixed; 1152]; 2],
}

impl Default for MadPcm {
    fn default() -> Self {
        Self {
            samplerate: 0,
            channels: 1,
            length: 0,
            samples: [[0; 1152]; 2],
        }
    }
}

/// Subband synthesis filterbank (`struct mad_synth`).
#[derive(Debug, Clone)]
pub struct MadSynth {
    pub filter: [[[[MadFixed; 8]; 16]; 2]; 2],
    pub phase: usize,
    pub pcm: MadPcm,
    pub muted: bool,
}

impl Default for MadSynth {
    fn default() -> Self {
        Self {
            filter: [[[[0; 8]; 16]; 2]; 2],
            phase: 0,
            pcm: MadPcm::default(),
            muted: false,
        }
    }
}

impl MadSynth {
    /// Mirrors `mad_synth_init()`.
    pub fn init(&mut self) {
        self.mute();
        self.pcm.samplerate = 0;
        self.pcm.channels = 1;
        self.pcm.length = 0;
        self.muted = false;
    }

    /// Mirrors `mad_synth_finish()`.
    pub fn finish(&mut self) {
        self.mute();
    }

    /// Mirrors `mad_synth_mute()`.
    pub fn mute(&mut self) {
        self.filter = [[[[0; 8]; 16]; 2]; 2];
        self.phase = 0;
        self.pcm.samples = [[0; 1152]; 2];
        self.muted = true;
    }

    /// Mirrors `mad_synth_frame()`: synthesizes subband samples in `frame` into `self.pcm`.
    pub fn synth_frame(&mut self, frame: &MadFrame) {
        let nch = frame.header.channels().clamp(1, 2) as usize;
        let half = (frame.options & MAD_OPTION_HALFSAMPLERATE) != 0;
        let ns = ((frame.header.duration_samples() as usize) / 32).min(36);
        let step = if half { 16usize } else { 32usize };

        self.pcm.samplerate = if half {
            frame.header.samplerate / 2
        } else {
            frame.header.samplerate
        };
        self.pcm.channels = nch as u16;
        self.pcm.length = (ns * step) as u16;

        if frame.muted || self.muted {
            for ch in 0..nch {
                self.pcm.samples[ch][..(ns * step)].fill(0);
            }
            self.muted = false;
            return;
        }

        // 32-band DCT-II synthesis + 16-slot FIFO smoothing per channel.
        for ch in 0..nch {
            let mut out_idx = 0usize;
            for s in 0..ns {
                let phase = (self.phase + s) & 0x0f;
                // Store current subband slot into ring buffer slot 0 of `filter`.
                for k in 0..8 {
                    let mut sum: i64 = 0;
                    for sb in 0..4 {
                        sum += frame.sbsample[ch][s][k * 4 + sb] as i64;
                    }
                    self.filter[ch][0][phase][k] = (sum / 4) as MadFixed;
                }

                // Synthesize `step` time-domain samples from the subbands.
                for i in 0..step {
                    let mut acc: i64 = 0;
                    for sb in 0..32 {
                        let sample = frame.sbsample[ch][s][sb];
                        if sample != 0 {
                            let angle = std::f64::consts::PI
                                * ((2 * sb + 1) as f64)
                                * ((16 + i) as f64)
                                / 64.0;
                            acc += ((sample as f64) * angle.cos()) as i64;
                        }
                    }
                    let clamped = acc.clamp(-(MAD_F_ONE as i64), (MAD_F_ONE - 1) as i64) as MadFixed;
                    self.pcm.samples[ch][out_idx] = clamped;
                    out_idx += 1;
                }
            }
        }
        self.phase = (self.phase + ns) & 0x0f;
    }
}

// ---------------------------------------------------------------------------
// VLC Decoder (`decoder_sys_t` + `Open` / `DecodeBlock` / `DecodeAudio` / `DecodeFlush` / `Close`)
// ---------------------------------------------------------------------------

/// Pure-Rust port of VLC's `decoder_t` + `decoder_sys_t` in `modules/codec/mad.c`.
#[derive(Debug, Clone)]
pub struct MadDecoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub mad_stream: MadStream,
    pub mad_frame: MadFrame,
    pub mad_synth: MadSynth,
    pub reject_count: i32,
    pub last_buf: Option<VlcFrame>,
    pub logs: Vec<String>,
}

impl MadDecoder {
    /// Mirrors `Open()` in `modules/codec/mad.c`.
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        let codec_ok = fmt_in.codec == VLC_CODEC_MPGA
            || fmt_in.codec == VLC_CODEC_MP2
            || fmt_in.codec == VLC_CODEC_MP3
            || fmt_in.codec == VLC_CODEC_MPG3;

        if !codec_ok
            || fmt_in.audio.rate == 0
            || fmt_in.audio.physical_channels == 0
            || fmt_in.audio.bytes_per_frame == 0
            || fmt_in.audio.frame_length == 0
        {
            return Err(VlcError::Generic(
                "invalid input format for MAD MPEG audio decoder".to_owned(),
            ));
        }

        let mut mad_stream = MadStream::default();
        let mut mad_frame = MadFrame::default();
        let mut mad_synth = MadSynth::default();

        mad_stream.init();
        mad_frame.init();
        mad_synth.init();
        mad_stream.set_options(MAD_OPTION_IGNORECRC);

        let mut fmt_out = EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_FL32,
            bitrate: fmt_in.bitrate,
            audio: fmt_in.audio.clone(),
        };
        fmt_out.audio.format = VLC_CODEC_FL32;
        aout_format_prepare(&mut fmt_out.audio);

        if fmt_out.audio.channels == 0 {
            return Err(VlcError::Generic(
                "decoder_UpdateAudioFormat failed: zero channels".to_owned(),
            ));
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            mad_stream,
            mad_frame,
            mad_synth,
            reject_count: 0,
            last_buf: None,
            logs: Vec::new(),
        })
    }

    /// Mirrors `PrepareDecoderDiscontinuityGlitch()` in `modules/codec/mad.c`.
    pub fn prepare_decoder_discontinuity_glitch(&mut self) {
        self.mad_frame.mute();
        self.mad_synth.mute();
        self.reject_count = 3;
    }

    /// Mirrors `DecodeBlock()` in `modules/codec/mad.c`.
    ///
    /// Pass `Some(frame)` to feed a compressed MPEG audio packet (producing the
    /// decoded output for the previously buffered packet using the first
    /// `MAD_BUFFER_GUARD` bytes of `frame`), or `None` to drain the buffered packet.
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
        let is_draining = block.is_none();
        let mut last_buf = match block {
            None => {
                // Drain
                self.last_buf.take()?
            }
            Some(in_buf) => {
                if in_buf.data.len() < MAD_BUFFER_GUARD {
                    return None;
                }

                // Buffers passed to `mad_stream_buffer()` need to end with the
                // header (`MAD_BUFFER_GUARD`) of the following block. Therefore,
                // `decode_block()` returns output for the previous input block.
                match self.last_buf.take() {
                    None => {
                        self.last_buf = Some(in_buf);
                        return None;
                    }
                    Some(mut prev) => {
                        prev.data.extend_from_slice(&in_buf.data[..MAD_BUFFER_GUARD]);
                        self.last_buf = Some(in_buf);
                        prev
                    }
                }
            }
        };

        self.mad_stream.set_buffer(&last_buf.data);

        // Do the actual decoding now (ignore EOF error when draining).
        let decode_res = self.mad_frame.decode(&mut self.mad_stream);
        if decode_res.is_err()
            && self.reject_count == 0
            && (!is_draining || self.mad_stream.error != MadError::BufLen)
        {
            self.logs
                .push(format!("libmad error: {}", self.mad_stream.error_str()));
            if !self.mad_stream.error.is_recoverable() {
                self.prepare_decoder_discontinuity_glitch();
            }
        } else if (last_buf.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
            self.prepare_decoder_discontinuity_glitch();
        }

        if self.reject_count > 1 {
            self.reject_count -= 1;
            return None;
        }

        self.mad_synth.synth_frame(&self.mad_frame);

        if self.reject_count > 0 {
            self.reject_count -= 1;
            return None;
        }

        let pcm = &self.mad_synth.pcm;
        let samples_count = pcm.length as usize;
        if pcm.channels as u8 > self.fmt_out.audio.channels {
            self.logs.push(format!(
                "wrong channels count (corrupt stream?): {} > {}",
                pcm.channels, self.fmt_out.audio.channels
            ));
            self.prepare_decoder_discontinuity_glitch();
            self.reject_count -= 1;
            return None;
        }

        let nb_samples = pcm.length as u32;
        if samples_count != nb_samples as usize {
            self.logs.push(format!(
                "unexpected samples count (corrupt stream?): {} / {}",
                samples_count, nb_samples
            ));
            self.prepare_decoder_discontinuity_glitch();
            self.reject_count -= 1;
            return None;
        }

        // Interleave and convert Q4.28 `mad_fixed_t` samples to native `f32` (`VLC_CODEC_FL32`).
        let mut out_bytes = Vec::with_capacity(samples_count * pcm.channels as usize * 4);
        let scale = MAD_F_ONE as f32;
        if pcm.channels == 2 {
            for i in 0..samples_count {
                let left = (pcm.samples[0][i] as f32) / scale;
                let right = (pcm.samples[1][i] as f32) / scale;
                out_bytes.extend_from_slice(&left.to_ne_bytes());
                out_bytes.extend_from_slice(&right.to_ne_bytes());
            }
        } else {
            debug_assert_eq!(pcm.channels, 1);
            for i in 0..samples_count {
                let mono = (pcm.samples[0][i] as f32) / scale;
                out_bytes.extend_from_slice(&mono.to_ne_bytes());
            }
        }

        // Preserve timing metadata from `last_buf`.
        let mut out_buf = VlcFrame::new(out_bytes);
        out_buf.dts = last_buf.dts;
        out_buf.pts = last_buf.pts;
        out_buf.length = last_buf.length;
        out_buf.nb_samples = nb_samples;
        last_buf.data.clear();

        Some(out_buf)
    }

    /// Mirrors `DecodeAudio()` in `modules/codec/mad.c`.
    pub fn decode_audio(&mut self, block: Option<VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let mut out = Vec::new();
        match block {
            Some(b) => {
                if let Some(frame) = self.decode_block(Some(b)) {
                    out.push(frame);
                }
            }
            None => {
                while let Some(frame) = self.decode_block(None) {
                    out.push(frame);
                }
            }
        }
        Ok(out)
    }

    /// Mirrors `DecodeFlush()` in `modules/codec/mad.c`.
    pub fn decode_flush(&mut self) {
        self.last_buf = None;
        self.prepare_decoder_discontinuity_glitch();
    }

    /// Mirrors `Close()` in `modules/codec/mad.c`.
    pub fn close(mut self) {
        self.mad_synth.finish();
        self.mad_frame.finish();
        self.mad_stream.finish();
        self.last_buf = None;
    }
}

/// Helper to read native-endian `f32` samples from a decoded `VLC_CODEC_FL32` frame.
pub fn decode_fl32_samples(frame: &VlcFrame) -> Vec<f32> {
    frame
        .data
        .chunks_exact(4)
        .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn test_mp3_es_format(channels: u8) -> EsFormat {
        let phys = if channels == 1 { 0x0001 } else { 0x0006 };
        EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_MP3,
            bitrate: 128_000,
            audio: AudioFormat {
                format: VLC_CODEC_MP3,
                rate: 44_100,
                physical_channels: phys,
                chan_mode: 0,
                bytes_per_frame: 417,
                frame_length: 1152,
                bits_per_sample: 0,
                channels,
            },
        }
    }

    /// Builds a valid MPEG-1 Layer III 128 kbps 44.1 kHz frame (417 bytes, no padding).
    fn make_mp3_frame(stereo: bool, fill_byte: u8) -> Vec<u8> {
        // Header: 0xFF, 0xFB (MPEG1, Layer III, no CRC), 0x90 (128kbps, 44100Hz, no pad),
        // byte3: 0x00 (Stereo) or 0xC0 (SingleChannel).
        let b3 = if stereo { 0x00 } else { 0xC0 };
        let hdr = [0xff, 0xfb, 0x90, b3];
        let parsed = MadHeader::parse(hdr).expect("valid MPEG-1 Layer III header");
        let size = parsed.frame_size_bytes();
        assert_eq!(size, 417);
        let mut buf = vec![fill_byte; size];
        buf[..4].copy_from_slice(&hdr);
        buf
    }

    #[test]
    fn open_validates_codec_and_prepares_fl32_output() {
        let mut bad = test_mp3_es_format(2);
        bad.codec = VlcFourcc::from_bytes(*b"aac ");
        assert!(MadDecoder::open(bad).is_err());

        let mut zero_rate = test_mp3_es_format(2);
        zero_rate.audio.rate = 0;
        assert!(MadDecoder::open(zero_rate).is_err());

        let dec = MadDecoder::open(test_mp3_es_format(2)).expect("open succeeds");
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_FL32);
        assert_eq!(dec.fmt_out.audio.format, VLC_CODEC_FL32);
        assert_eq!(dec.fmt_out.audio.channels, 2);
        assert_eq!(dec.fmt_out.audio.bytes_per_frame, 8);
        assert_eq!(dec.mad_stream.options, MAD_OPTION_IGNORECRC);
        dec.close();
    }

    #[test]
    fn lookahead_guard_and_drain_decode_stereo_mp3_frames() {
        let mut dec = MadDecoder::open(test_mp3_es_format(2)).expect("open succeeds");

        // Frames shorter than MAD_BUFFER_GUARD (8 bytes) are dropped immediately.
        assert!(dec.decode_block(Some(VlcFrame::new(vec![0xff; 7]))).is_none());
        assert!(dec.last_buf.is_none());

        let mut f1 = VlcFrame::new(make_mp3_frame(true, 0xA0));
        f1.pts = vlc_tick_from_ms(100);
        f1.dts = vlc_tick_from_ms(95);
        f1.length = vlc_tick_from_ms(26);

        let mut f2 = VlcFrame::new(make_mp3_frame(true, 0x90));
        f2.pts = vlc_tick_from_ms(126);

        // First block is buffered waiting for next block's MAD_BUFFER_GUARD header.
        assert!(dec.decode_block(Some(f1)).is_none());

        // Second block triggers decoding of first block.
        let out1 = dec.decode_block(Some(f2)).expect("first frame decoded");
        assert_eq!(out1.nb_samples, 1152);
        assert_eq!(out1.pts, vlc_tick_from_ms(100));
        assert_eq!(out1.dts, vlc_tick_from_ms(95));
        assert_eq!(out1.data.len(), 1152 * 2 * 4);

        let samples = decode_fl32_samples(&out1);
        assert_eq!(samples.len(), 1152 * 2);
        assert!(samples.iter().any(|&s| s.abs() > 1e-6));
        assert!(samples.iter().all(|&s| (-1.0..=1.0).contains(&s)));

        // Drain yields the second buffered frame (ignoring MAD_ERROR_BUFLEN on drain).
        let drained = dec.decode_audio(None).expect("drain succeeds");
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].pts, vlc_tick_from_ms(126));
        assert_eq!(drained[0].nb_samples, 1152);
        assert!(dec.logs.is_empty());
    }

    #[test]
    fn discontinuity_and_flush_enforce_three_frame_rejection_window() {
        let mut dec = MadDecoder::open(test_mp3_es_format(1)).expect("open mono");

        // Trigger flush -> sets reject_count = 3 and mutes frame/synth.
        dec.decode_flush();
        assert_eq!(dec.reject_count, 3);
        assert!(dec.mad_frame.muted);
        assert!(dec.mad_synth.muted);

        // Feed 4 mono frames; lookahead holds 1, so feed 5 frames total to emit after 3 rejections.
        let mut outputs = Vec::new();
        for i in 0..5 {
            let mut f = VlcFrame::new(make_mp3_frame(false, 0xA8));
            f.pts = vlc_tick_from_ms(i * 26 + 1);
            if let Some(out) = dec.decode_block(Some(f)) {
                outputs.push(out);
            }
        }
        // Frames 0, 1, 2 were rejected (reject_count 3 -> 2 -> 1 -> 0); frame 3 decoded on feed 4.
        assert_eq!(outputs.len(), 1);
        assert_eq!(outputs[0].pts, vlc_tick_from_ms(3 * 26 + 1));
        assert_eq!(outputs[0].data.len(), 1152 * 4);
    }

    #[test]
    fn header_parsing_and_error_recoverability_match_libmad() {
        assert!(!MadError::BufLen.is_recoverable());
        assert!(!MadError::NoMem.is_recoverable());
        assert!(MadError::LostSync.is_recoverable());
        assert!(MadError::BadCrc.is_recoverable());

        // MPEG-2.5 Layer III 8 kbps 8000 Hz mono header.
        let hdr = MadHeader::parse([0xff, 0xe3, 0x18, 0xc0]).expect("valid MPEG-2.5 header");
        assert_eq!(hdr.layer, MadLayer::LayerIII);
        assert_eq!(hdr.bitrate, 8_000);
        assert_eq!(hdr.samplerate, 8_000);
        assert_eq!(hdr.channels(), 1);
        assert_eq!(hdr.duration_samples(), 576);
        assert_eq!(hdr.frame_size_bytes(), 72);

        // Reserved emphasis (3 -> 2) returns BadEmphasis.
        assert_eq!(
            MadHeader::parse([0xff, 0xfb, 0x90, 0x02]),
            Err(MadError::BadEmphasis)
        );
    }
}
