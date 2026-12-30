//! Pure-Rust port of `videolan/vlc` header `modules/stream_out/hls/codecs.h`
//! (HLS `CODECS` attribute formatting and elementary stream support checks).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/stream_out/hls/codecs.h`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;

use crate::prelude::*;

/// Standard VLC numeric status codes used by C-compatible header entry points.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_ENOMEM: i32 = -12;
pub const VLC_ENOTSUP: i32 = -40;

/// HLS-relevant elementary stream codec FourCC constants (`vlc_fourcc.h`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"TEXT");
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

const H264_NAL_SPS: u8 = 7;
const HEVC_NAL_VPS: u8 = 32;
const HEVC_NAL_SPS: u8 = 33;

/// Growable in-memory byte/text stream mirroring `struct vlc_memstream`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMemstream {
    buf: Vec<u8>,
}

impl VlcMemstream {
    /// Creates an empty `VlcMemstream`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a UTF-8 string slice (`vlc_memstream_puts`).
    pub fn puts(&mut self, s: &str) -> VlcResult<usize> {
        self.buf.extend_from_slice(s.as_bytes());
        Ok(s.len())
    }

    /// Appends formatted text (`vlc_memstream_printf`).
    pub fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> VlcResult<()> {
        fmt::write(self, args).map_err(|e| VlcError::Generic(e.to_string()))
    }

    /// Returns the accumulated bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf
    }

    /// Returns the accumulated contents as UTF-8 when valid.
    pub fn as_str(&self) -> Result<&str, std::str::Utf8Error> {
        std::str::from_utf8(&self.buf)
    }

    /// Consumes the stream and returns the accumulated UTF-8 string.
    pub fn into_string(self) -> Result<String, std::string::FromUtf8Error> {
        String::from_utf8(self.buf)
    }

    /// Returns the current byte length.
    pub fn len(&self) -> usize {
        self.buf.len()
    }

    /// Returns `true` if no bytes have been written.
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Clears the stream buffer.
    pub fn clear(&mut self) {
        self.buf.clear();
    }
}

impl fmt::Write for VlcMemstream {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.buf.extend_from_slice(s.as_bytes());
        Ok(())
    }
}

/// Elementary stream format descriptor mirroring the fields of `es_format_t`
/// inspected by `modules/stream_out/hls/codecs.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            profile: -1,
            level: -1,
            extra: Vec::new(),
        }
    }
}

impl EsFormat {
    /// Creates a new elementary stream format with `profile = -1` and `level = -1`.
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            ..Self::default()
        }
    }

    /// Sets the codec profile (`i_profile`).
    pub fn with_profile(mut self, profile: i32) -> Self {
        self.profile = profile;
        self
    }

    /// Sets the codec level (`i_level`).
    pub fn with_level(mut self, level: i32) -> Self {
        self.level = level;
        self
    }

    /// Sets codec extradata (`p_extra` / `i_extra`).
    pub fn with_extra(mut self, extra: impl Into<Vec<u8>>) -> Self {
        self.extra = extra.into();
        self
    }
}

/// Trait capturing the public HLS codec contract declared by `codecs.h`.
pub trait HlsCodecFormatter {
    /// Formats the RFC 6381 / HLS `CODECS` attribute token into `ms`.
    fn format_hls_codec(&self, ms: &mut VlcMemstream, legacy_codecs: bool) -> VlcResult<()>;

    /// Returns `true` if this elementary stream codec is supported by HLS output.
    fn is_hls_supported(&self) -> bool;
}

impl HlsCodecFormatter for EsFormat {
    fn format_hls_codec(&self, ms: &mut VlcMemstream, legacy_codecs: bool) -> VlcResult<()> {
        hls_codec_format(ms, self, legacy_codecs)
    }

    fn is_hls_supported(&self) -> bool {
        hls_codec_is_supported(self)
    }
}

/// Formats an HLS `CODECS` attribute token for `fmt` into `ms`.
///
/// Mirrors `int hls_codec_Format(struct vlc_memstream *, const es_format_t *, bool legacy_codecs)`.
pub fn hls_codec_format(
    ms: &mut VlcMemstream,
    fmt: &EsFormat,
    legacy_codecs: bool,
) -> VlcResult<()> {
    match fmt.codec {
        VLC_CODEC_H264 => format_avc(ms, fmt),
        VLC_CODEC_HEVC => format_hevc(ms, fmt),
        VLC_CODEC_MP4A => format_mp4a(ms, fmt),
        VLC_CODEC_OPUS => format_opus(ms, legacy_codecs),
        VLC_CODEC_FLAC => format_flac(ms, legacy_codecs),
        VLC_CODEC_A52 | VLC_CODEC_EAC3 => format_ac3(ms, fmt),
        VLC_CODEC_TEXT | VLC_CODEC_WEBVTT => format_webvtt(ms),
        other => Err(VlcError::Unsupported(format!(
            "HLS codec {other} is not supported"
        ))),
    }
}

/// Returns `true` if `fmt`'s codec is supported for HLS output.
///
/// Mirrors `bool hls_codec_IsSupported(const es_format_t *)`.
pub fn hls_codec_is_supported(fmt: &EsFormat) -> bool {
    matches!(
        fmt.codec,
        VLC_CODEC_H264
            | VLC_CODEC_HEVC
            | VLC_CODEC_MP4A
            | VLC_CODEC_OPUS
            | VLC_CODEC_FLAC
            | VLC_CODEC_A52
            | VLC_CODEC_EAC3
            | VLC_CODEC_TEXT
            | VLC_CODEC_WEBVTT
    )
}

/// C-ABI-named entry point for `hls_codec_Format` from `modules/stream_out/hls/codecs.h`.
#[allow(non_snake_case)]
pub fn hls_codec_Format(
    ms: &mut VlcMemstream,
    fmt: &EsFormat,
    legacy_codecs: bool,
) -> i32 {
    match hls_codec_format(ms, fmt, legacy_codecs) {
        Ok(()) => VLC_SUCCESS,
        Err(VlcError::NoMem) => VLC_ENOMEM,
        Err(_) => VLC_ENOTSUP,
    }
}

/// C-ABI-named entry point for `hls_codec_IsSupported` from `modules/stream_out/hls/codecs.h`.
#[allow(non_snake_case)]
pub fn hls_codec_IsSupported(fmt: &EsFormat) -> bool {
    hls_codec_is_supported(fmt)
}

fn format_avc(ms: &mut VlcMemstream, fmt: &EsFormat) -> VlcResult<()> {
    let nal = first_annexb_nal(&fmt.extra).filter(|n| (n[0] & 0x1F) == H264_NAL_SPS);
    let Some(nal) = nal else {
        return Ok(());
    };
    if nal.len() < 4 {
        return Ok(());
    }
    let profile = nal[1];
    let constraints = nal[2];
    let level = nal[3];
    ms.write_fmt(format_args!("avc1.{profile:02X}{constraints:02X}{level:02X}"))
}

fn format_hevc(ms: &mut VlcMemstream, fmt: &EsFormat) -> VlcResult<()> {
    ms.puts("hvc1")?;

    let Some(nal) = first_annexb_nal(&fmt.extra) else {
        return Ok(());
    };
    let nal_type = (nal[0] >> 1) & 0x3F;
    let to_skip: usize = match nal_type {
        HEVC_NAL_SPS => 8,
        HEVC_NAL_VPS => 8 + 24,
        _ => return Ok(()),
    };
    if nal.len() <= 2 {
        return Ok(());
    }

    let mut bs = Ep3bBitReader::new(&nal[2..]);
    bs.skip(to_skip);

    let profile_space_ids = ["", "A", "B", "C"];
    let profile_space_id = profile_space_ids[(bs.read_bits(2) & 0x03) as usize];
    let tier_flag = if bs.read_bit() != 0 { 'H' } else { 'L' };
    let profile_idc = bs.read_bits(5) as u8;
    let profile_compatibility_flag = bs.read_bits(32).reverse_bits();

    let mut constraints = [0u8; 6];
    let mut cnstrflags: u8 = 0;
    for (i, c) in constraints.iter_mut().enumerate() {
        *c = bs.read_bits(8) as u8;
        if *c != 0 {
            cnstrflags |= 1 << i;
        }
    }
    let level_idc = bs.read_bits(8) as u8;

    ms.write_fmt(format_args!(
        "{profile_space_id}.{profile_idc}.{profile_compatibility_flag:X}.{tier_flag}{level_idc}"
    ))?;

    let mut i = 0usize;
    while cnstrflags != 0 {
        ms.write_fmt(format_args!(".{:02x}", constraints[i]))?;
        i += 1;
        cnstrflags >>= 1;
    }

    Ok(())
}

fn format_mp4a(ms: &mut VlcMemstream, fmt: &EsFormat) -> VlcResult<()> {
    let obj_type = if fmt.profile < 0 {
        2u32
    } else {
        (fmt.profile as u32).saturating_add(1)
    };
    ms.write_fmt(format_args!("mp4a.40.{obj_type:02x}"))
}

fn format_opus(ms: &mut VlcMemstream, legacy: bool) -> VlcResult<()> {
    ms.puts(if legacy { "opus" } else { "Opus" })?;
    Ok(())
}

fn format_flac(ms: &mut VlcMemstream, legacy: bool) -> VlcResult<()> {
    ms.puts(if legacy { "flac" } else { "fLaC" })?;
    Ok(())
}

fn format_ac3(ms: &mut VlcMemstream, fmt: &EsFormat) -> VlcResult<()> {
    let tag = if fmt.codec == VLC_CODEC_EAC3 {
        "ec-3"
    } else {
        "ac-3"
    };
    ms.puts(tag)?;
    Ok(())
}

fn format_webvtt(ms: &mut VlcMemstream) -> VlcResult<()> {
    ms.puts("wvtt")?;
    Ok(())
}

/// Extracts the first non-empty Annex-B NAL unit (without start code) from `data`.
fn first_annexb_nal(data: &[u8]) -> Option<&[u8]> {
    let start = find_start_code(data, 0)?;
    let end = find_start_code_offset(data, start).unwrap_or(data.len());
    if start < end {
        Some(&data[start..end])
    } else {
        None
    }
}

/// Returns the byte offset immediately after the first Annex-B start code at or after `from`.
fn find_start_code(data: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 2 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 {
            if data[i + 2] == 1 {
                return Some(i + 3);
            }
            if i + 3 < data.len() && data[i + 2] == 0 && data[i + 3] == 1 {
                return Some(i + 4);
            }
        }
        i += 1;
    }
    None
}

/// Returns the byte offset of the beginning of the next Annex-B start code at or after `from`.
fn find_start_code_offset(data: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 2 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 {
            if data[i + 2] == 1 {
                return Some(i);
            }
            if i + 3 < data.len() && data[i + 2] == 0 && data[i + 3] == 1 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Bitstream reader with H.264/HEVC emulation-prevention-three-byte (`0x00 0x00 0x03`) stripping.
struct Ep3bBitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    zero_run: u8,
    cur_byte: u8,
    bits_left: u8,
}

impl<'a> Ep3bBitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            zero_run: 0,
            cur_byte: 0,
            bits_left: 0,
        }
    }

    fn next_rbsp_byte(&mut self) -> u8 {
        while self.byte_pos < self.data.len() {
            let b = self.data[self.byte_pos];
            self.byte_pos += 1;
            if self.zero_run >= 2 && b == 0x03 {
                self.zero_run = 0;
                continue;
            }
            if b == 0x00 {
                self.zero_run = self.zero_run.saturating_add(1);
            } else {
                self.zero_run = 0;
            }
            return b;
        }
        0
    }

    fn read_bit(&mut self) -> u32 {
        if self.bits_left == 0 {
            self.cur_byte = self.next_rbsp_byte();
            self.bits_left = 8;
        }
        self.bits_left -= 1;
        ((self.cur_byte >> self.bits_left) & 1) as u32
    }

    fn read_bits(&mut self, count: usize) -> u32 {
        let mut val = 0u32;
        for _ in 0..count {
            val = (val << 1) | self.read_bit();
        }
        val
    }

    fn skip(&mut self, count: usize) {
        for _ in 0..count {
            let _ = self.read_bit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_and_unsupported_codecs() {
        let supported = [
            VLC_CODEC_H264,
            VLC_CODEC_HEVC,
            VLC_CODEC_MP4A,
            VLC_CODEC_OPUS,
            VLC_CODEC_FLAC,
            VLC_CODEC_A52,
            VLC_CODEC_EAC3,
            VLC_CODEC_TEXT,
            VLC_CODEC_WEBVTT,
        ];
        for codec in supported {
            let fmt = EsFormat::new(EsCategory::Audio, codec);
            assert!(hls_codec_is_supported(&fmt));
            assert!(hls_codec_IsSupported(&fmt));
            assert!(fmt.is_hls_supported());
        }

        let unsupported = EsFormat::new(
            EsCategory::Video,
            VlcFourcc::from_bytes(*b"vp90"),
        );
        assert!(!hls_codec_is_supported(&unsupported));
        let mut ms = VlcMemstream::new();
        assert!(matches!(
            hls_codec_format(&mut ms, &unsupported, false),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn format_avc_with_and_without_sps() {
        // Annex-B SPS NAL: High profile (0x64), constraint flags (0x00), level 4.0 (0x28).
        let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264)
            .with_extra(vec![0x00, 0x00, 0x00, 0x01, 0x67, 0x64, 0x00, 0x28]);
        let mut ms = VlcMemstream::new();
        hls_codec_format(&mut ms, &fmt, false).unwrap();
        assert_eq!(ms.as_str().unwrap(), "avc1.640028");

        // Missing SPS keeps minimal output and succeeds.
        let minimal = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        let mut ms_min = VlcMemstream::new();
        hls_codec_format(&mut ms_min, &minimal, false).unwrap();
        assert!(ms_min.is_empty());
    }

    #[test]
    fn format_hevc_sps_and_minimal() {
        // Minimal output without extradata emits "hvc1".
        let minimal = EsFormat::new(EsCategory::Video, VLC_CODEC_HEVC);
        let mut ms_min = VlcMemstream::new();
        hls_codec_format(&mut ms_min, &minimal, false).unwrap();
        assert_eq!(ms_min.as_str().unwrap(), "hvc1");

        // HEVC SPS NAL (nal_unit_type = 33 -> 0x42, 0x01):
        // skip 8 bits (vps_id/max_sub_layers/temporal_id_nesting),
        // then profile_space=0 (""), tier=0 ('L'), profile_idc=1 (Main),
        // compat=0x60000000 (reverse_bits -> 0x6), constraint[0]=0xB0, rest 0, level_idc=93 (3.1).
        let mut nal = vec![0x00, 0x00, 0x01, 0x42, 0x01, 0x01];
        // general_profile_space(2)=0, general_tier_flag(1)=0, general_profile_idc(5)=1 -> 0x01
        nal.push(0x01);
        // general_profile_compatibility_flags = 0x60000000 (big-endian)
        nal.extend_from_slice(&[0x60, 0x00, 0x00, 0x00]);
        // 6 constraint bytes: 0xB0, 0, 0, 0, 0, 0
        nal.extend_from_slice(&[0xB0, 0x00, 0x00, 0x00, 0x00, 0x00]);
        // general_level_idc = 93
        nal.push(93);

        let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_HEVC).with_extra(nal);
        let mut ms = VlcMemstream::new();
        hls_codec_format(&mut ms, &fmt, false).unwrap();
        assert_eq!(ms.as_str().unwrap(), "hvc1.1.6.L93.b0");
    }

    #[test]
    fn format_audio_and_subtitle_codecs_legacy_and_modern() {
        let mut ms = VlcMemstream::new();

        let mp4a_default = EsFormat::new(EsCategory::Audio, VLC_CODEC_MP4A);
        hls_codec_format(&mut ms, &mp4a_default, false).unwrap();
        assert_eq!(ms.as_str().unwrap(), "mp4a.40.02");

        ms.clear();
        let mp4a_he = EsFormat::new(EsCategory::Audio, VLC_CODEC_MP4A).with_profile(4);
        hls_codec_format(&mut ms, &mp4a_he, false).unwrap();
        assert_eq!(ms.as_str().unwrap(), "mp4a.40.05");

        ms.clear();
        let opus = EsFormat::new(EsCategory::Audio, VLC_CODEC_OPUS);
        hls_codec_format(&mut ms, &opus, false).unwrap();
        assert_eq!(ms.as_str().unwrap(), "Opus");
        ms.clear();
        hls_codec_format(&mut ms, &opus, true).unwrap();
        assert_eq!(ms.as_str().unwrap(), "opus");

        ms.clear();
        let flac = EsFormat::new(EsCategory::Audio, VLC_CODEC_FLAC);
        hls_codec_format(&mut ms, &flac, false).unwrap();
        assert_eq!(ms.as_str().unwrap(), "fLaC");
        ms.clear();
        hls_codec_format(&mut ms, &flac, true).unwrap();
        assert_eq!(ms.as_str().unwrap(), "flac");

        ms.clear();
        hls_codec_format(&mut ms, &EsFormat::new(EsCategory::Audio, VLC_CODEC_A52), false).unwrap();
        assert_eq!(ms.as_str().unwrap(), "ac-3");

        ms.clear();
        hls_codec_format(&mut ms, &EsFormat::new(EsCategory::Audio, VLC_CODEC_EAC3), false).unwrap();
        assert_eq!(ms.as_str().unwrap(), "ec-3");

        ms.clear();
        hls_codec_format(&mut ms, &EsFormat::new(EsCategory::Spu, VLC_CODEC_TEXT), false).unwrap();
        assert_eq!(ms.as_str().unwrap(), "wvtt");
    }

    #[test]
    fn c_abi_style_entry_points_and_memstream() {
        let fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_WEBVTT);
        let mut ms = VlcMemstream::new();
        assert_eq!(hls_codec_Format(&mut ms, &fmt, false), VLC_SUCCESS);
        assert_eq!(ms.into_string().unwrap(), "wvtt");

        let bad = EsFormat::new(EsCategory::Data, VlcFourcc::from_bytes(*b"meta"));
        let mut ms_bad = VlcMemstream::new();
        assert_eq!(hls_codec_Format(&mut ms_bad, &bad, false), VLC_ENOTSUP);
    }
}
