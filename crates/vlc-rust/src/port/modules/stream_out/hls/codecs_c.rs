//! Pure-Rust port of `videolan/vlc` `modules/stream_out/hls/codecs.c` (and `codecs.h`).
//!
//! Formats elementary stream codec descriptors into RFC 6381 / RFC 8216 `CODECS`
//! attribute strings for HLS playlists (AVC, HEVC, MP4A/AAC, Opus, FLAC, AC-3,
//! E-AC-3, WebVTT), including Annex B NAL scanning and RBSP emulation-prevention
//! byte stripping for H.264/HEVC parameter sets.
//!
//! Upstream provenance: `videolan/vlc` (`modules/stream_out/hls/codecs.c`),
//! Copyright (C) 2023 VLC authors and VideoLAN, licensed under LGPL-2.1-or-later.

use std::fmt::Write as _;

use crate::prelude::*;

pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"TEXT");
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

const H264_NAL_SPS: u8 = 7;
const HEVC_NAL_VPS: u8 = 32;
const HEVC_NAL_SPS: u8 = 33;

/// Elementary stream descriptor subset required by HLS codec formatting (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub extra: Vec<u8>,
}

impl EsFormat {
    pub fn new(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Unknown,
            codec,
            profile: -1,
            extra: Vec::new(),
        }
    }

    pub fn with_category(mut self, category: EsCategory) -> Self {
        self.category = category;
        self
    }

    pub fn with_profile(mut self, profile: i32) -> Self {
        self.profile = profile;
        self
    }

    pub fn with_extra(mut self, extra: Vec<u8>) -> Self {
        self.extra = extra;
        self
    }
}

#[inline]
fn h264_get_nal_type(nal: &[u8]) -> u8 {
    nal[0] & 0x1f
}

#[inline]
fn hevc_get_nal_type(nal: &[u8]) -> u8 {
    (nal[0] & 0x7e) >> 1
}

fn find_annexb_startcode(data: &[u8]) -> Option<usize> {
    data.windows(3).position(|w| w == [0x00, 0x00, 0x01])
}

fn strip_annexb_startcode(nal: &mut &[u8]) -> bool {
    let mut bitflow: u32 = 0;
    let mut idx = 0;
    while idx < nal.len() && nal[idx] <= 1 {
        bitflow = (bitflow << 1) | u32::from(nal[idx] == 0);
        idx += 1;
        if (bitflow & 0x01) == 0 {
            if (bitflow & 0x06) == 0x06 {
                *nal = &nal[idx..];
                return true;
            }
            return false;
        }
    }
    false
}

struct HxxxIterator<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> HxxxIterator<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn next_annexb(&mut self) -> Option<&'a [u8]> {
        let start_rel = find_annexb_startcode(&self.data[self.pos..])?;
        let sc_pos = self.pos + start_rel;
        let after_sc = sc_pos + 3;
        let mut end = match find_annexb_startcode(&self.data[after_sc..]) {
            Some(rel) => after_sc + rel,
            None => self.data.len(),
        };

        while end > sc_pos && self.data[end - 1] == 0 {
            end -= 1;
        }

        self.pos = end;
        let mut nal = &self.data[sc_pos..end];
        if strip_annexb_startcode(&mut nal) {
            Some(nal)
        } else {
            None
        }
    }
}

/// Bitstream reader with H.26x emulation-prevention-three-byte (`0x00 0x00 0x03`) stripping,
/// matching `bs_t` + `hxxx_bsfw_ep3b_callbacks`.
struct Ep3bBitReader<'a> {
    data: &'a [u8],
    pos: Option<usize>,
    left: u8,
    error: bool,
    prev: u32,
}

impl<'a> Ep3bBitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: None,
            left: 0,
            error: false,
            prev: 0,
        }
    }

    fn byte_forward(&mut self, count: usize) -> usize {
        let Some(mut p) = self.pos else {
            if self.data.is_empty() {
                return 0;
            }
            self.pos = Some(0);
            return 1;
        };

        let end = self.data.len();
        if p >= end {
            return 0;
        }

        for _ in 0..count {
            p += 1;
            if p >= end {
                break;
            }
            let b = self.data[p];
            self.prev = (self.prev << 1) | u32::from(b == 0);
            if b == 0x03 && (p + 1) != end && (self.prev & 0x06) == 0x06 {
                p += 1;
                self.prev = u32::from(self.data[p] == 0);
            }
        }
        self.pos = Some(p);
        count
    }

    fn refill(&mut self) -> i32 {
        if self.left == 0 {
            if self.byte_forward(1) != 1 {
                return -1;
            }
            if let Some(p) = self.pos {
                if p < self.data.len() {
                    self.left = 8;
                }
            }
        }
        if self.left > 0 { 0 } else { 1 }
    }

    fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        if self.refill() != 0 {
            self.error = true;
            return;
        }
        if count > usize::from(self.left) {
            count -= usize::from(self.left);
            self.left = 0;
            let bytes = count / 8;
            if bytes > 0 && self.byte_forward(bytes) != bytes {
                self.error = true;
                return;
            }
            count %= 8;
            if count > 0 {
                if self.refill() == 0 {
                    self.left = 8 - (count as u8);
                } else {
                    self.error = true;
                }
            }
        } else {
            self.left -= count as u8;
        }
    }

    fn read(&mut self, mut count: u8) -> u32 {
        let mut drop = 0u8;
        let mut result = 0u32;

        if count > 32 {
            drop = count - 32;
            count = 32;
        }

        while count > 0 {
            if self.refill() != 0 {
                self.error = true;
                break;
            }
            let cur_byte = match self.pos.and_then(|p| self.data.get(p).copied()) {
                Some(b) => b,
                None => {
                    self.error = true;
                    break;
                }
            };

            if self.left > count {
                let mask = (1u64 << count) - 1;
                let shr = self.left - count;
                result |= ((u64::from(cur_byte) >> shr) & mask) as u32;
                self.left -= count;
                break;
            } else {
                let mask = (1u64 << self.left) - 1;
                let shr = count - self.left;
                if shr >= 32 {
                    result = 0;
                } else {
                    result |= ((u64::from(cur_byte) & mask) << shr) as u32;
                }
                count -= self.left;
                self.left = 0;
            }
        }

        if drop > 0 {
            self.skip(usize::from(drop));
        }
        result
    }

    fn read1(&mut self) -> u32 {
        if self.refill() != 0 {
            self.error = true;
            return 0;
        }
        self.left -= 1;
        let cur_byte = self.pos.and_then(|p| self.data.get(p).copied()).unwrap_or(0);
        u32::from((cur_byte >> self.left) & 0x01)
    }
}

#[inline]
fn reverse_bits(input: u32) -> u32 {
    input.reverse_bits()
}

fn format_avc(ms: &mut String, fmt: &EsFormat) -> VlcResult<()> {
    let mut it = HxxxIterator::new(&fmt.extra);
    let nal = it
        .next_annexb()
        .filter(|n| !n.is_empty() && h264_get_nal_type(n) == H264_NAL_SPS);

    // NAL units aren't provisioned. Codec description will be minimal.
    let Some(nal) = nal else {
        return Ok(());
    };
    if nal.len() < 4 {
        return Ok(());
    }

    let profile = nal[1];
    let constraints = nal[2];
    let level = nal[3];
    write!(ms, "avc1.{profile:02X}{constraints:02X}{level:02X}").map_err(|_| VlcError::NoMem)
}

fn format_hevc(ms: &mut String, fmt: &EsFormat) -> VlcResult<()> {
    ms.push_str("hvc1");

    let mut to_skip: usize = 8;
    let mut it = HxxxIterator::new(&fmt.extra);
    let nal = it.next_annexb().and_then(|n| {
        if n.is_empty() {
            return None;
        }
        match hevc_get_nal_type(n) {
            HEVC_NAL_SPS => Some(n),
            HEVC_NAL_VPS => {
                to_skip += 24;
                Some(n)
            }
            _ => None,
        }
    });

    // NAL units aren't provisioned. Codec description will be minimal.
    let Some(nal) = nal else {
        return Ok(());
    };
    if nal.len() < 2 {
        return Ok(());
    }

    let mut bs = Ep3bBitReader::new(&nal[2..]);
    bs.skip(to_skip);

    const PROFILE_SPACE_IDS: [&str; 4] = ["", "A", "B", "C"];
    let profile_space_id = PROFILE_SPACE_IDS[(bs.read(2) as usize) & 0x03];
    let tier_flag = if bs.read1() != 0 { 'H' } else { 'L' };
    let profile_idc = bs.read(5) as u8;
    let profile_compatibility_flag = reverse_bits(bs.read(32));

    let mut constraints = [0u8; 6];
    let mut cnstrflags: u8 = 0;
    for (i, slot) in constraints.iter_mut().enumerate() {
        let byte = bs.read(8) as u8;
        *slot = byte;
        cnstrflags |= u8::from(byte != 0) << i;
    }
    let level_idc = bs.read(8) as u8;

    write!(
        ms,
        "{profile_space_id}.{profile_idc}.{profile_compatibility_flag:X}.{tier_flag}{level_idc}"
    )
    .map_err(|_| VlcError::NoMem)?;

    let mut i = 0usize;
    while cnstrflags != 0 {
        write!(ms, ".{:02x}", constraints[i]).map_err(|_| VlcError::NoMem)?;
        i += 1;
        cnstrflags >>= 1;
    }

    Ok(())
}

fn format_mp4a(ms: &mut String, fmt: &EsFormat) -> VlcResult<()> {
    let oti: u32 = if fmt.profile == -1 {
        2
    } else {
        (fmt.profile as u32).wrapping_add(1)
    };
    write!(ms, "mp4a.40.{oti:02x}").map_err(|_| VlcError::NoMem)
}

fn format_opus(ms: &mut String, legacy: bool) -> VlcResult<()> {
    // Legacy lower-cased "opus" is required by some receivers (e.g. Chromecast
    // default receiver or old browsers).
    ms.push_str(if legacy { "opus" } else { "Opus" });
    Ok(())
}

fn format_flac(ms: &mut String, legacy: bool) -> VlcResult<()> {
    // Legacy lower-cased "flac" is required by some receivers (e.g. Chromecast
    // default receiver or old browsers).
    ms.push_str(if legacy { "flac" } else { "fLaC" });
    Ok(())
}

fn format_ac3(ms: &mut String, fmt: &EsFormat) -> VlcResult<()> {
    ms.push_str(if fmt.codec == VLC_CODEC_EAC3 {
        "ec-3"
    } else {
        "ac-3"
    });
    Ok(())
}

fn format_webvtt(ms: &mut String) -> VlcResult<()> {
    ms.push_str("wvtt");
    Ok(())
}

/// Appends the HLS RFC 6381/8216 codec string for `fmt` into `ms`.
pub fn hls_codec_format_into(
    ms: &mut String,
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
            "unsupported HLS codec: {other}"
        ))),
    }
}

/// Formats the HLS RFC 6381/8216 codec string for `fmt`.
pub fn hls_codec_format(fmt: &EsFormat, legacy_codecs: bool) -> VlcResult<String> {
    let mut out = String::new();
    hls_codec_format_into(&mut out, fmt, legacy_codecs)?;
    Ok(out)
}

/// Returns `true` if `fmt.codec` is supported by the HLS stream output codec formatter.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hls_codec_is_supported_and_unsupported_error() {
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
            assert!(hls_codec_is_supported(&EsFormat::new(codec)));
        }

        let unsupported = EsFormat::new(VlcFourcc::from_bytes(*b"av01"));
        assert!(!hls_codec_is_supported(&unsupported));
        assert!(matches!(
            hls_codec_format(&unsupported, false),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn test_format_avc_sps_and_minimal() {
        let sps = EsFormat::new(VLC_CODEC_H264)
            .with_extra(vec![0x00, 0x00, 0x00, 0x01, 0x67, 0x64, 0x00, 0x1f]);
        assert_eq!(hls_codec_format(&sps, false).unwrap(), "avc1.64001F");

        // Non-SPS NAL or missing extra produces empty string with Ok.
        let pps = EsFormat::new(VLC_CODEC_H264)
            .with_extra(vec![0x00, 0x00, 0x00, 0x01, 0x68, 0xee, 0x3c, 0x80]);
        assert_eq!(hls_codec_format(&pps, false).unwrap(), "");

        let empty = EsFormat::new(VLC_CODEC_H264);
        assert_eq!(hls_codec_format(&empty, false).unwrap(), "");
    }

    #[test]
    fn test_format_hevc_sps_ep3b_vps_and_minimal() {
        // HEVC SPS with emulation prevention 0x03 bytes inside profile_compatibility_flags & constraints.
        let sps = EsFormat::new(VLC_CODEC_HEVC).with_extra(vec![
            0x00, 0x00, 0x00, 0x01, // 4-byte Annex B startcode
            0x42, 0x01, // NAL header (type 33 = SPS)
            0x01, // vps_id/sublayers/nesting (skipped 8 bits)
            0x01, // profile_space=0 (""), tier=0 ('L'), profile_idc=1
            0x60, 0x00, 0x00, 0x03, 0x00, // compat flags 0x60000000 -> reversed 0x6
            0x90, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, // constraints [0x90, 0, 0, 0, 0, 0]
            0x5d, // level_idc = 93
        ]);
        assert_eq!(hls_codec_format(&sps, false).unwrap(), "hvc1.1.6.L93.90");

        // HEVC VPS (skips 8 + 24 bits) with multi-byte constraints including intermediate 0x00.
        let vps = EsFormat::new(VLC_CODEC_HEVC).with_extra(vec![
            0x00, 0x00, 0x01, // 3-byte Annex B startcode
            0x40, 0x01, // NAL header (type 32 = VPS)
            0x0c, 0x01, 0xff, 0xff, // 32 skipped bits
            0x22, // profile_space=0 (""), tier=1 ('H'), profile_idc=2
            0x20, 0x00, 0x00, 0x00, // compat flags 0x20000000 -> reversed 0x4
            0x90, 0x00, 0x01, 0x00, 0x00, 0x00, // constraints -> .90.00.01
            0x96, // level_idc = 150
        ]);
        assert_eq!(
            hls_codec_format(&vps, false).unwrap(),
            "hvc1.2.4.H150.90.00.01"
        );

        let minimal = EsFormat::new(VLC_CODEC_HEVC);
        assert_eq!(hls_codec_format(&minimal, false).unwrap(), "hvc1");
    }

    #[test]
    fn test_format_audio_and_subtitles() {
        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_MP4A), false).unwrap(),
            "mp4a.40.02"
        );
        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_MP4A).with_profile(4), false).unwrap(),
            "mp4a.40.05"
        );
        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_MP4A).with_profile(28), false).unwrap(),
            "mp4a.40.1d"
        );

        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_OPUS), false).unwrap(),
            "Opus"
        );
        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_OPUS), true).unwrap(),
            "opus"
        );

        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_FLAC), false).unwrap(),
            "fLaC"
        );
        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_FLAC), true).unwrap(),
            "flac"
        );

        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_A52), false).unwrap(),
            "ac-3"
        );
        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_EAC3), false).unwrap(),
            "ec-3"
        );
        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_TEXT), false).unwrap(),
            "wvtt"
        );
        assert_eq!(
            hls_codec_format(&EsFormat::new(VLC_CODEC_WEBVTT), false).unwrap(),
            "wvtt"
        );
    }

    #[test]
    fn test_reverse_bits_helper() {
        assert_eq!(reverse_bits(0x0000_0000), 0x0000_0000);
        assert_eq!(reverse_bits(0x8000_0000), 0x0000_0001);
        assert_eq!(reverse_bits(0x6000_0000), 0x0000_0006);
        assert_eq!(reverse_bits(0x1234_5678), 0x1e6a_2c48);
    }
}
