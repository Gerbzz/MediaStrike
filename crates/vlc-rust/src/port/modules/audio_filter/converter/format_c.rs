//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/converter/format.c`
//! ("Audio filter for PCM format conversion").
//!
//! Upstream provenance:
//! - Source: `modules/audio_filter/converter/format.c`
//! - Copyright (C) 2002-2005 VLC authors and VideoLAN, Copyright (C) 2010 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements direct sample-format conversions between `U8`, `S16N`, `FL32`,
//! `S32N`, and `FL64` PCM audio streams, plus `Open` / `FindConversion`
//! format negotiation.

use crate::prelude::*;

/// Unsigned 8-bit PCM (`VLC_CODEC_U8`).
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
/// Signed 16-bit little-endian PCM (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// Signed 16-bit big-endian PCM (`VLC_CODEC_S16B`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
/// Signed 32-bit little-endian PCM (`VLC_CODEC_S32L`).
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
/// Signed 32-bit big-endian PCM (`VLC_CODEC_S32B`).
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
/// 32-bit little-endian float PCM (`VLC_CODEC_F32L`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// 32-bit big-endian float PCM (`VLC_CODEC_F32B`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
/// 64-bit little-endian float PCM (`VLC_CODEC_F64L`).
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
/// 64-bit big-endian float PCM (`VLC_CODEC_F64B`).
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

/// Native-endian signed 16-bit PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
/// Native-endian signed 16-bit PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;

/// Native-endian signed 32-bit PCM (`VLC_CODEC_S32N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;
/// Native-endian signed 32-bit PCM (`VLC_CODEC_S32N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;

/// Native-endian 32-bit floating-point PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
/// Native-endian 32-bit floating-point PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;

/// Native-endian 64-bit floating-point PCM (`VLC_CODEC_FL64`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;
/// Native-endian 64-bit floating-point PCM (`VLC_CODEC_FL64`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;

/// Audio stream parameters checked by `AOUT_FMTS_SIMILAR`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub rate: u32,
    pub channel_type: u32,
    pub physical_channels: u32,
    pub chan_mode: u32,
    pub bits_per_sample: u16,
}

impl AudioFormat {
    /// Mirrors `AOUT_FMTS_SIMILAR(p_first, p_second)` from `vlc_aout.h`.
    pub const fn is_similar(&self, other: &Self) -> bool {
        self.rate == other.rate
            && self.channel_type == other.channel_type
            && self.physical_channels == other.physical_channels
            && self.chan_mode == other.chan_mode
    }
}

/// Elementary stream audio format descriptor (`es_format_t` subset used by `Open`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioEsFormat {
    pub codec: VlcFourcc,
    pub audio: AudioFormat,
}

/// Native PCM sample formats supported by `format.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PcmFormat {
    U8,
    S16N,
    Fl32,
    S32N,
    Fl64,
}

impl PcmFormat {
    pub const fn fourcc(self) -> VlcFourcc {
        match self {
            Self::U8 => VLC_CODEC_U8,
            Self::S16N => VLC_CODEC_S16N,
            Self::Fl32 => VLC_CODEC_FL32,
            Self::S32N => VLC_CODEC_S32N,
            Self::Fl64 => VLC_CODEC_FL64,
        }
    }

    pub const fn from_fourcc(fourcc: VlcFourcc) -> Option<Self> {
        if fourcc.0 == VLC_CODEC_U8.0 {
            Some(Self::U8)
        } else if fourcc.0 == VLC_CODEC_S16N.0 {
            Some(Self::S16N)
        } else if fourcc.0 == VLC_CODEC_FL32.0 {
            Some(Self::Fl32)
        } else if fourcc.0 == VLC_CODEC_S32N.0 {
            Some(Self::S32N)
        } else if fourcc.0 == VLC_CODEC_FL64.0 {
            Some(Self::Fl64)
        } else {
            None
        }
    }

    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::S16N => 2,
            Self::Fl32 | Self::S32N => 4,
            Self::Fl64 => 8,
        }
    }

    pub const fn bits_per_sample(self) -> u16 {
        (self.bytes_per_sample() * 8) as u16
    }
}

/// Function pointer type matching upstream `cvt_t` / `vlc_filter_operations::filter_audio`.
pub type ConversionFn = fn(VlcFrame) -> VlcFrame;

/// Entry in `cvt_directs[]` mapping `(src, dst)` to a conversion routine.
#[derive(Copy, Clone)]
pub struct ConversionEntry {
    pub src: VlcFourcc,
    pub dst: VlcFourcc,
    pub filter_audio: ConversionFn,
}

/// Opened PCM format converter instance mirroring `filter_t` configured by `Open`.
#[derive(Copy, Clone)]
pub struct PcmFormatConverter {
    pub fmt_in: AudioEsFormat,
    pub fmt_out: AudioEsFormat,
    pub filter_audio: ConversionFn,
}

impl PcmFormatConverter {
    /// Mirrors upstream `Open(vlc_object_t *)`.
    pub fn open(fmt_in: AudioEsFormat, fmt_out: AudioEsFormat) -> VlcResult<Self> {
        if !fmt_in.audio.is_similar(&fmt_out.audio) {
            return Err(VlcError::Generic(
                "audio formats are not similar for PCM conversion".to_string(),
            ));
        }
        if fmt_in.codec == fmt_out.codec {
            return Err(VlcError::Generic(
                "source and destination codecs are identical".to_string(),
            ));
        }
        let filter_audio = find_conversion(fmt_in.codec, fmt_out.codec).ok_or_else(|| {
            VlcError::Unsupported(format!(
                "unsupported PCM conversion {} -> {}",
                fmt_in.codec, fmt_out.codec
            ))
        })?;
        Ok(Self {
            fmt_in,
            fmt_out,
            filter_audio,
        })
    }

    /// Runs the selected PCM conversion on an audio frame.
    pub fn convert(&self, frame: VlcFrame) -> VlcFrame {
        (self.filter_audio)(frame)
    }
}

/// Shared sample-by-sample conversion helper.
///
/// Mirrors `block_CopyProperties` when allocating a wider output buffer (`OUT > IN`),
/// and converts in place without extra allocation when `OUT <= IN`, matching C.
fn convert_samples<const IN: usize, const OUT: usize>(
    mut frame: VlcFrame,
    convert: impl Fn([u8; IN]) -> [u8; OUT],
) -> VlcFrame {
    let count = frame.data.len() / IN;
    if OUT <= IN {
        for i in 0..count {
            let src_start = i * IN;
            let mut in_buf = [0u8; IN];
            in_buf.copy_from_slice(&frame.data[src_start..src_start + IN]);
            let out_buf = convert(in_buf);
            let dst_start = i * OUT;
            frame.data[dst_start..dst_start + OUT].copy_from_slice(&out_buf);
        }
        frame.data.truncate(count * OUT);
        frame
    } else {
        let mut out_data = Vec::with_capacity(count * OUT);
        for chunk in frame.data.chunks_exact(IN) {
            let mut in_buf = [0u8; IN];
            in_buf.copy_from_slice(chunk);
            out_data.extend_from_slice(&convert(in_buf));
        }
        VlcFrame {
            data: out_data,
            pts: frame.pts,
            dts: frame.dts,
            length: frame.length,
            flags: frame.flags,
            nb_samples: frame.nb_samples,
        }
    }
}

// =============================================================================
// Conversions from U8
// =============================================================================

/// Mirrors `U8toS16`.
pub fn u8_to_s16(frame: VlcFrame) -> VlcFrame {
    convert_samples::<1, 2>(frame, |[s]| {
        let v = (((s as i32) << 8) - 0x8000) as i16;
        v.to_ne_bytes()
    })
}

/// Mirrors `U8toFl32`.
pub fn u8_to_fl32(frame: VlcFrame) -> VlcFrame {
    convert_samples::<1, 4>(frame, |[s]| {
        let v = ((s as i32 - 128) as f32) / 128.0f32;
        v.to_ne_bytes()
    })
}

/// Mirrors `U8toS32`.
pub fn u8_to_s32(frame: VlcFrame) -> VlcFrame {
    convert_samples::<1, 4>(frame, |[s]| {
        let v = (((s as u32) << 24).wrapping_sub(0x8000_0000)) as i32;
        v.to_ne_bytes()
    })
}

/// Mirrors `U8toFl64`.
pub fn u8_to_fl64(frame: VlcFrame) -> VlcFrame {
    convert_samples::<1, 8>(frame, |[s]| {
        let v = ((s as i32 - 128) as f64) / 128.0f64;
        v.to_ne_bytes()
    })
}

// =============================================================================
// Conversions from S16N
// =============================================================================

/// Mirrors `S16toU8`.
pub fn s16_to_u8(frame: VlcFrame) -> VlcFrame {
    convert_samples::<2, 1>(frame, |b| {
        let s = i16::from_ne_bytes(b) as i32;
        [((s + 32768) >> 8) as u8]
    })
}

/// Mirrors `S16toFl32` (Walken's IEEE-754 float bit-manipulation trick).
pub fn s16_to_fl32(frame: VlcFrame) -> VlcFrame {
    convert_samples::<2, 4>(frame, |b| {
        let s = i16::from_ne_bytes(b) as i32;
        let bits = s.wrapping_add(0x43c0_0000) as u32;
        let v = f32::from_bits(bits) - 384.0f32;
        v.to_ne_bytes()
    })
}

/// Mirrors `S16toS32`.
pub fn s16_to_s32(frame: VlcFrame) -> VlcFrame {
    convert_samples::<2, 4>(frame, |b| {
        let v = (i16::from_ne_bytes(b) as i32) << 16;
        v.to_ne_bytes()
    })
}

/// Mirrors `S16toFl64`.
///
/// Note: upstream `format.c` allocates `i_buffer * 4` (8 bytes per sample) and
/// divides `(double)*src++ / 32768.`, though `dst` was typed `float *` in C.
/// This pure-Rust port emits full 64-bit `f64` samples matching `VLC_CODEC_FL64`.
pub fn s16_to_fl64(frame: VlcFrame) -> VlcFrame {
    convert_samples::<2, 8>(frame, |b| {
        let v = (i16::from_ne_bytes(b) as f64) / 32768.0f64;
        v.to_ne_bytes()
    })
}

// =============================================================================
// Conversions from FL32
// =============================================================================

/// Mirrors `Fl32toU8`.
pub fn fl32_to_u8(frame: VlcFrame) -> VlcFrame {
    convert_samples::<4, 1>(frame, |b| {
        let s = f32::from_ne_bytes(b) * 128.0f32;
        let out = if s >= 127.0f32 {
            255u8
        } else if s <= -128.0f32 || s.is_nan() {
            if s.is_nan() { 128u8 } else { 0u8 }
        } else {
            (s.round() as i32 + 128).clamp(0, 255) as u8
        };
        [out]
    })
}

/// Mirrors `Fl32toS16` (Walken's IEEE-754 float bit-manipulation trick).
pub fn fl32_to_s16(frame: VlcFrame) -> VlcFrame {
    convert_samples::<4, 2>(frame, |b| {
        let s = f32::from_ne_bytes(b);
        let bits = (s + 384.0f32).to_bits() as i32;
        let out = if bits > 0x43c0_7fff {
            32767i16
        } else if bits < 0x43bf_8000 {
            -32768i16
        } else {
            (bits - 0x43c0_0000) as i16
        };
        out.to_ne_bytes()
    })
}

/// Mirrors `Fl32toS32`.
pub fn fl32_to_s32(frame: VlcFrame) -> VlcFrame {
    const SCALE: f32 = -(i32::MIN as f32);
    const MAX_F: f32 = i32::MAX as f32;
    const MIN_F: f32 = i32::MIN as f32;
    convert_samples::<4, 4>(frame, |b| {
        let s = f32::from_ne_bytes(b) * SCALE;
        let out = if s >= MAX_F {
            i32::MAX
        } else if s <= MIN_F {
            i32::MIN
        } else if s.is_nan() {
            0
        } else {
            s.round() as i32
        };
        out.to_ne_bytes()
    })
}

/// Mirrors `Fl32toFl64`.
pub fn fl32_to_fl64(frame: VlcFrame) -> VlcFrame {
    convert_samples::<4, 8>(frame, |b| {
        let v = f32::from_ne_bytes(b) as f64;
        v.to_ne_bytes()
    })
}

// =============================================================================
// Conversions from S32N
// =============================================================================

/// Mirrors `S32toU8`.
pub fn s32_to_u8(frame: VlcFrame) -> VlcFrame {
    convert_samples::<4, 1>(frame, |b| {
        let s = i32::from_ne_bytes(b);
        [((s >> 24) + 128) as u8]
    })
}

/// Mirrors `S32toS16`.
pub fn s32_to_s16(frame: VlcFrame) -> VlcFrame {
    convert_samples::<4, 2>(frame, |b| {
        let s = (i32::from_ne_bytes(b) >> 16) as i16;
        s.to_ne_bytes()
    })
}

/// Mirrors `S32toFl32`.
pub fn s32_to_fl32(frame: VlcFrame) -> VlcFrame {
    const SCALE: f32 = -(i32::MIN as f32);
    convert_samples::<4, 4>(frame, |b| {
        let v = (i32::from_ne_bytes(b) as f32) / SCALE;
        v.to_ne_bytes()
    })
}

/// Mirrors `S32toFl64`.
pub fn s32_to_fl64(frame: VlcFrame) -> VlcFrame {
    const SCALE: f64 = -(i32::MIN as f64);
    convert_samples::<4, 8>(frame, |b| {
        let v = (i32::from_ne_bytes(b) as f64) / SCALE;
        v.to_ne_bytes()
    })
}

// =============================================================================
// Conversions from FL64
// =============================================================================

/// Mirrors `Fl64toU8`.
pub fn fl64_to_u8(frame: VlcFrame) -> VlcFrame {
    convert_samples::<8, 1>(frame, |b| {
        let s = (f64::from_ne_bytes(b) * 128.0f64) as f32;
        let out = if s >= 127.0f32 {
            255u8
        } else if s <= -128.0f32 {
            0u8
        } else if s.is_nan() {
            128u8
        } else {
            ((s as f64).round() as i32 + 128).clamp(0, 255) as u8
        };
        [out]
    })
}

/// Mirrors `Fl64toS16`.
pub fn fl64_to_s16(frame: VlcFrame) -> VlcFrame {
    convert_samples::<8, 2>(frame, |b| {
        let v = f64::from_ne_bytes(b) * 32768.0f64;
        let out = if v >= 32767.0f64 {
            32767i16
        } else if v < -32768.0f64 {
            -32768i16
        } else if v.is_nan() {
            0i16
        } else {
            (v.round() as i32).clamp(-32768, 32767) as i16
        };
        out.to_ne_bytes()
    })
}

/// Mirrors `Fl64toFl32`.
pub fn fl64_to_fl32(frame: VlcFrame) -> VlcFrame {
    convert_samples::<8, 4>(frame, |b| {
        let v = f64::from_ne_bytes(b) as f32;
        v.to_ne_bytes()
    })
}

/// Mirrors `Fl64toS32`.
pub fn fl64_to_s32(frame: VlcFrame) -> VlcFrame {
    const SCALE: f64 = -(i32::MIN as f64);
    const MAX_F: f32 = i32::MAX as f32;
    const MIN_F: f32 = i32::MIN as f32;
    convert_samples::<8, 4>(frame, |b| {
        let s = (f64::from_ne_bytes(b) * SCALE) as f32;
        let out = if s >= MAX_F {
            i32::MAX
        } else if s <= MIN_F {
            i32::MIN
        } else if s.is_nan() {
            0
        } else {
            (s as f64).round() as i32
        };
        out.to_ne_bytes()
    })
}

/// Direct conversion table mirroring `cvt_directs[]` in `format.c`.
pub const CVT_DIRECTS: &[ConversionEntry] = &[
    ConversionEntry { src: VLC_CODEC_U8,   dst: VLC_CODEC_S16N, filter_audio: u8_to_s16 },
    ConversionEntry { src: VLC_CODEC_U8,   dst: VLC_CODEC_FL32, filter_audio: u8_to_fl32 },
    ConversionEntry { src: VLC_CODEC_U8,   dst: VLC_CODEC_S32N, filter_audio: u8_to_s32 },
    ConversionEntry { src: VLC_CODEC_U8,   dst: VLC_CODEC_FL64, filter_audio: u8_to_fl64 },

    ConversionEntry { src: VLC_CODEC_S16N, dst: VLC_CODEC_U8,   filter_audio: s16_to_u8 },
    ConversionEntry { src: VLC_CODEC_S16N, dst: VLC_CODEC_FL32, filter_audio: s16_to_fl32 },
    ConversionEntry { src: VLC_CODEC_S16N, dst: VLC_CODEC_S32N, filter_audio: s16_to_s32 },
    ConversionEntry { src: VLC_CODEC_S16N, dst: VLC_CODEC_FL64, filter_audio: s16_to_fl64 },

    ConversionEntry { src: VLC_CODEC_FL32, dst: VLC_CODEC_U8,   filter_audio: fl32_to_u8 },
    ConversionEntry { src: VLC_CODEC_FL32, dst: VLC_CODEC_S16N, filter_audio: fl32_to_s16 },
    ConversionEntry { src: VLC_CODEC_FL32, dst: VLC_CODEC_S32N, filter_audio: fl32_to_s32 },
    ConversionEntry { src: VLC_CODEC_FL32, dst: VLC_CODEC_FL64, filter_audio: fl32_to_fl64 },

    ConversionEntry { src: VLC_CODEC_S32N, dst: VLC_CODEC_U8,   filter_audio: s32_to_u8 },
    ConversionEntry { src: VLC_CODEC_S32N, dst: VLC_CODEC_S16N, filter_audio: s32_to_s16 },
    ConversionEntry { src: VLC_CODEC_S32N, dst: VLC_CODEC_FL32, filter_audio: s32_to_fl32 },
    ConversionEntry { src: VLC_CODEC_S32N, dst: VLC_CODEC_FL64, filter_audio: s32_to_fl64 },

    ConversionEntry { src: VLC_CODEC_FL64, dst: VLC_CODEC_U8,   filter_audio: fl64_to_u8 },
    ConversionEntry { src: VLC_CODEC_FL64, dst: VLC_CODEC_S16N, filter_audio: fl64_to_s16 },
    ConversionEntry { src: VLC_CODEC_FL64, dst: VLC_CODEC_FL32, filter_audio: fl64_to_fl32 },
    ConversionEntry { src: VLC_CODEC_FL64, dst: VLC_CODEC_S32N, filter_audio: fl64_to_s32 },
];

/// Mirrors `FindConversion(vlc_fourcc_t src, vlc_fourcc_t dst)`.
pub fn find_conversion(src: VlcFourcc, dst: VlcFourcc) -> Option<ConversionFn> {
    CVT_DIRECTS
        .iter()
        .find(|entry| entry.src == src && entry.dst == dst)
        .map(|entry| entry.filter_audio)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_audio_fmt(bits: u16) -> AudioFormat {
        AudioFormat {
            rate: 48_000,
            channel_type: 0,
            physical_channels: 0x3,
            chan_mode: 0,
            bits_per_sample: bits,
        }
    }

    #[test]
    fn open_validates_similarity_and_lookup_table() {
        assert_eq!(CVT_DIRECTS.len(), 20);
        assert!(find_conversion(VLC_CODEC_U8, VLC_CODEC_U8).is_none());
        assert!(find_conversion(VLC_CODEC_S16N, VLC_CODEC_FL32).is_some());

        let in_fmt = AudioEsFormat {
            codec: VLC_CODEC_S16N,
            audio: sample_audio_fmt(16),
        };
        let out_fmt = AudioEsFormat {
            codec: VLC_CODEC_FL32,
            audio: sample_audio_fmt(32),
        };
        assert!(PcmFormatConverter::open(in_fmt, out_fmt).is_ok());

        // Same codec must fail.
        assert!(PcmFormatConverter::open(in_fmt, in_fmt).is_err());

        // Mismatched sample rate must fail AOUT_FMTS_SIMILAR.
        let mut diff_rate = out_fmt;
        diff_rate.audio.rate = 44_100;
        assert!(PcmFormatConverter::open(in_fmt, diff_rate).is_err());
    }

    #[test]
    fn u8_conversions_and_frame_properties() {
        let mut frame = VlcFrame::new(vec![0u8, 128u8, 255u8]);
        frame.pts = vlc_tick_from_ms(42);
        frame.nb_samples = 3;
        frame.flags = 0x5;

        let s16 = u8_to_s16(frame.clone());
        assert_eq!(s16.pts, frame.pts);
        assert_eq!(s16.nb_samples, 3);
        assert_eq!(s16.flags, 0x5);
        let s16_vals: Vec<i16> = s16
            .data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(s16_vals, vec![-32768, 0, 32512]);

        let fl32 = u8_to_fl32(frame.clone());
        let fl32_vals: Vec<f32> = fl32
            .data
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(fl32_vals, vec![-1.0f32, 0.0f32, 127.0f32 / 128.0f32]);

        let s32 = u8_to_s32(frame);
        let s32_vals: Vec<i32> = s32
            .data
            .chunks_exact(4)
            .map(|c| i32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(s32_vals, vec![i32::MIN, 0, 0x7f00_0000]);
    }

    #[test]
    fn walken_s16_fl32_roundtrip_and_clamping() {
        let mut s16_bytes = Vec::new();
        for s in [-32768i16, -16384, 0, 16384, 32767] {
            s16_bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let f32_frame = s16_to_fl32(VlcFrame::new(s16_bytes));
        let f32_vals: Vec<f32> = f32_frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(
            f32_vals,
            vec![-1.0f32, -0.5f32, 0.0f32, 0.5f32, 32767.0f32 / 32768.0f32]
        );

        // Round-trip back to S16N plus out-of-range saturation checks.
        let mut clamp_bytes = f32_frame.data;
        clamp_bytes.extend_from_slice(&1.5f32.to_ne_bytes());
        clamp_bytes.extend_from_slice(&(-1.5f32).to_ne_bytes());
        let s16_rt = fl32_to_s16(VlcFrame::new(clamp_bytes));
        let s16_vals: Vec<i16> = s16_rt
            .data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(s16_vals, vec![-32768, -16384, 0, 16384, 32767, 32767, -32768]);
    }

    #[test]
    fn fl64_and_s32_saturation_and_scaling() {
        let mut f64_bytes = Vec::new();
        for v in [-1.5f64, -1.0, 0.0, 0.5, 1.5] {
            f64_bytes.extend_from_slice(&v.to_ne_bytes());
        }
        let s16 = fl64_to_s16(VlcFrame::new(f64_bytes.clone()));
        let s16_vals: Vec<i16> = s16
            .data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(s16_vals, vec![-32768, -32768, 0, 16384, 32767]);

        let s32 = fl64_to_s32(VlcFrame::new(f64_bytes));
        let s32_vals: Vec<i32> = s32
            .data
            .chunks_exact(4)
            .map(|c| i32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(
            s32_vals,
            vec![i32::MIN, i32::MIN, 0, 1_073_741_824, i32::MAX]
        );

        let back_f64 = s32_to_fl64(VlcFrame::new(s32.data));
        let f64_vals: Vec<f64> = back_f64
            .data
            .chunks_exact(8)
            .map(|c| f64::from_ne_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
            .collect();
        assert_eq!(f64_vals[0], -1.0f64);
        assert_eq!(f64_vals[2], 0.0f64);
        assert_eq!(f64_vals[3], 0.5f64);
    }
}
