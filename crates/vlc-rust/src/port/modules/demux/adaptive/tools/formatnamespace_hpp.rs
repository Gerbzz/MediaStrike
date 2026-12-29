//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/FormatNamespace.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/tools/FormatNamespace.hpp`
//! - Copyright (C) 2019 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// AAC Low Complexity profile index matching VLC's `AAC_PROFILE_LC`.
pub const AAC_PROFILE_LC: i32 = 1;

/// DTS-HD / DTS Express profile constants matching `mpeg4systems.h` / `dts_header.h`.
const PROFILE_DTS_HD: i32 = 1;
const PROFILE_DTS_EXPRESS: i32 = 2;

/// Unknown / unspecified profile or level sentinel matching `es_format_Init`.
pub const ES_FORMAT_UNSET: i32 = -1;

// VLC FourCC codec constants (`include/vlc_fourcc.h`).
const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
const VLC_CODEC_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"avc1");
const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");
const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
const VLC_CODEC_CAVS: VlcFourcc = VlcFourcc::from_bytes(*b"CAVS");
const VLC_CODEC_CAVS2: VlcFourcc = VlcFourcc::from_bytes(*b"AVS2");
const VLC_CODEC_CAVS3: VlcFourcc = VlcFourcc::from_bytes(*b"AVS3");
const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
const VLC_CODEC_MJ2C: VlcFourcc = VlcFourcc::from_bytes(*b"MJ2C");

const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
const VLC_CODEC_AC4: VlcFourcc = VlcFourcc::from_bytes(*b"ac-4");
const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
const VLC_CODEC_QCELP: VlcFourcc = VlcFourcc::from_bytes(*b"Qclp");

const VLC_CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"stpp");
const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

/// Elementary stream format descriptor (`es_format_t` subset used by `FormatNamespace`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    /// Elementary stream category (`i_cat`).
    pub cat: EsCategory,
    /// Codec FourCC (`i_codec`).
    pub codec: VlcFourcc,
    /// Codec profile (`i_profile`, `-1` when unset).
    pub i_profile: i32,
    /// Codec level (`i_level`, `-1` when unset).
    pub i_level: i32,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::init(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl EsFormat {
    /// Initializes an `EsFormat` matching `es_format_Init`.
    pub const fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            i_profile: ES_FORMAT_UNSET,
            i_level: ES_FORMAT_UNSET,
        }
    }

    /// Re-initializes the format for a new category and codec (`es_format_Change`).
    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.cat = cat;
        self.codec = codec;
        self.i_profile = ES_FORMAT_UNSET;
        self.i_level = ES_FORMAT_UNSET;
    }

    /// Resets the format back to its clean/unknown state (`es_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

/// Parses RFC 6381 / MP4RA / SmoothStreaming codec namespace strings into an `EsFormat`.
///
/// Mirrors `adaptive::FormatNamespace` from `modules/demux/adaptive/tools/FormatNamespace.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatNamespace {
    fmt: EsFormat,
}

impl FormatNamespace {
    /// Constructs a `FormatNamespace` by parsing `codec` (e.g. `"avc1.640028"` or `"mp4a.40.2"`).
    pub fn new(codec: &str) -> Self {
        let mut instance = Self {
            fmt: EsFormat::init(EsCategory::Unknown, VlcFourcc(0)),
        };
        instance.parse_string(codec);
        instance
    }

    /// Returns a reference to the resolved elementary stream format (`getFmt`).
    pub fn get_fmt(&self) -> &EsFormat {
        &self.fmt
    }

    fn parse_string(&mut self, codec_string: &str) {
        let mut tokens = codec_string.split('.').filter(|s| !s.is_empty());
        let Some(fourcc) = tokens.next() else {
            return;
        };

        let bytes = fourcc.as_bytes();
        if bytes.len() != 4 {
            return;
        }

        let fcc = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let elements: Vec<&str> = tokens.collect();
        self.parse(fcc, &elements);
    }

    fn parse(&mut self, fcc: VlcFourcc, elements: &[&str]) {
        match &fcc.to_bytes() {
            // VIDEO
            b"mp4v" => {
                // Set default if no elements
                self.fmt.change(EsCategory::Video, VLC_CODEC_MP4V);
                self.parse_mpeg4_elements(elements);
            }
            b"avc1" | b"avc2" | b"avc3" | b"avc4" | b"svc1" | b"mvc1" | b"mvc2" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_AVC1);
                if let Some(&sixbytes) = elements.first() {
                    if sixbytes.is_ascii() && sixbytes.len() == 6 {
                        if let Some(profile) = parse_hex_i32(&sixbytes[0..2]) {
                            self.fmt.i_profile = profile;
                        }
                        if let Some(level) = parse_hex_i32(&sixbytes[2..4]) {
                            self.fmt.i_level = level;
                        }
                    }
                }
            }
            b"hev1" | b"hev2" | b"hevc" | b"hvc1" | b"hvc2" | b"hvt1" | b"lhv1"
            | b"lhe1" | b"dvhe" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_HEVC);
            }
            b"av01" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_AV1);
                if elements.len() > 1 {
                    if let Some(profile) = parse_hex_i32(elements[0]) {
                        self.fmt.i_profile = profile;
                    }
                    if let Some(level) = parse_hex_i32(elements[1]) {
                        self.fmt.i_level = level;
                    }
                }
            }
            b"avs1" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_CAVS);
            }
            b"avs2" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_CAVS2);
            }
            b"avs3" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_CAVS3);
            }
            b"vp09" | b"vp08" => {
                let codec = if &fcc.to_bytes() == b"vp09" {
                    VLC_CODEC_VP9
                } else {
                    VLC_CODEC_VP8
                };
                self.fmt.change(EsCategory::Video, codec);
                if elements.len() > 1 {
                    if let Some(profile) = parse_hex_i32(elements[0]) {
                        self.fmt.i_profile = profile;
                    }
                    if let Some(level) = parse_hex_i32(elements[1]) {
                        self.fmt.i_level = level;
                    }
                }
            }
            b"vvc1" | b"vvi1" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_VVC);
                if let Some(&first) = elements.first() {
                    if let Some(profile) = parse_hex_i32(first) {
                        self.fmt.i_profile = profile;
                    }
                }
            }
            b"AVC1" | b"AVCB" | b"H264" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_AVC1);
            }
            b"WVC1" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_VC1);
            }

            // AUDIO
            b"mp4a" => {
                // Set default if no elements
                self.fmt.change(EsCategory::Audio, VLC_CODEC_MP4A);
                self.parse_mpeg4_elements(elements);
            }
            b"dtsh" => {
                self.fmt.change(EsCategory::Audio, VLC_CODEC_DTSHD);
            }
            b"ac-3" => {
                self.fmt.change(EsCategory::Audio, VLC_CODEC_A52);
            }
            b"ec-3" => {
                self.fmt.change(EsCategory::Audio, VLC_CODEC_EAC3);
            }
            b"ac-4" => {
                self.fmt.change(EsCategory::Audio, VLC_CODEC_AC4);
            }
            b"opus" => {
                self.fmt.change(EsCategory::Audio, VLC_CODEC_OPUS);
            }
            b"AACL" => {
                self.fmt.change(EsCategory::Audio, VLC_CODEC_MP4A);
                self.fmt.i_profile = AAC_PROFILE_LC;
            }
            b"WMAP" => {
                self.fmt.change(EsCategory::Audio, VLC_CODEC_WMAP);
            }

            // SUBTITLES
            b"stpp" | b"TTML" => {
                self.fmt.change(EsCategory::Spu, VLC_CODEC_TTML);
            }
            b"wvtt" => {
                self.fmt.change(EsCategory::Spu, VLC_CODEC_WEBVTT);
            }
            _ => {}
        }
    }

    fn parse_mpeg4_elements(&mut self, elements: &[&str]) {
        // As described in RFC 6381 3.3
        let Some(&first) = elements.first() else {
            return;
        };
        let Some(object_type) = parse_hex_prefix_u8(first, 2) else {
            return;
        };

        let Some((codec, profile)) = mpeg4_get_codec_by_object_type(object_type) else {
            return;
        };
        self.fmt.codec = codec;
        if let Some(p) = profile {
            self.fmt.i_profile = p;
        }

        if object_type == 0x40 {
            if let Some(&second) = elements.get(1) {
                if let Some(p) = parse_hex_prefix_u8(second, 2) {
                    self.fmt.i_profile = i32::from(p);
                }
            }
        }
    }
}

fn parse_hex_i32(s: &str) -> Option<i32> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    i32::from_str_radix(trimmed, 16).ok()
}

fn parse_hex_prefix_u8(s: &str, max_chars: usize) -> Option<u8> {
    let prefix: String = s.chars().take(max_chars).collect();
    if prefix.is_empty() {
        return None;
    }
    u8::from_str_radix(&prefix, 16).ok()
}

fn mpeg4_get_codec_by_object_type(oti: u8) -> Option<(VlcFourcc, Option<i32>)> {
    let res = match oti {
        0x20 => (VLC_CODEC_MP4V, None),
        0x21 => (VLC_CODEC_H264, None),
        0x23 => (VLC_CODEC_HEVC, None),
        0x33 => (VLC_CODEC_VVC, None),
        0x40 | 0x41 => (VLC_CODEC_MP4A, None),
        0x60..=0x65 | 0x6A => (VLC_CODEC_MPGV, None),
        0x66..=0x68 => (VLC_CODEC_MP4A, None),
        0x69 | 0x6B => (VLC_CODEC_MPGA, None),
        0x6C => (VLC_CODEC_JPEG, None),
        0x6D => (VLC_CODEC_PNG, None),
        0x6E => (VLC_CODEC_MJ2C, None),
        0xA3 => (VLC_CODEC_VC1, None),
        0xA4 => (VLC_CODEC_DIRAC, None),
        0xA5 => (VLC_CODEC_A52, None),
        0xA6 => (VLC_CODEC_EAC3, None),
        0xA9 => (VLC_CODEC_DTS, None),
        0xAA | 0xAB => (VLC_CODEC_DTS, Some(PROFILE_DTS_HD)),
        0xAC => (VLC_CODEC_DTS, Some(PROFILE_DTS_EXPRESS)),
        0xAD => (VLC_CODEC_OPUS, None),
        0xB1 => (VLC_CODEC_VP9, None),
        0xDD => (VLC_CODEC_VORBIS, None),
        0xE1 => (VLC_CODEC_QCELP, None),
        _ => return None,
    };
    Some(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_video_codecs_and_profiles() {
        let avc = FormatNamespace::new("avc1.640028");
        assert_eq!(avc.get_fmt().cat, EsCategory::Video);
        assert_eq!(avc.get_fmt().codec, VLC_CODEC_AVC1);
        assert_eq!(avc.get_fmt().i_profile, 0x64);
        assert_eq!(avc.get_fmt().i_level, 0x00);

        let hevc = FormatNamespace::new("hev1.1.6.L93.B0");
        assert_eq!(hevc.get_fmt().cat, EsCategory::Video);
        assert_eq!(hevc.get_fmt().codec, VLC_CODEC_HEVC);

        let vp9 = FormatNamespace::new("vp09.00.10.08");
        assert_eq!(vp9.get_fmt().cat, EsCategory::Video);
        assert_eq!(vp9.get_fmt().codec, VLC_CODEC_VP9);
        assert_eq!(vp9.get_fmt().i_profile, 0);
        assert_eq!(vp9.get_fmt().i_level, 0x10);
    }

    #[test]
    fn parses_audio_and_mpeg4_object_types() {
        let aac_lc = FormatNamespace::new("mp4a.40.2");
        assert_eq!(aac_lc.get_fmt().cat, EsCategory::Audio);
        assert_eq!(aac_lc.get_fmt().codec, VLC_CODEC_MP4A);
        assert_eq!(aac_lc.get_fmt().i_profile, 2);

        let ms_aacl = FormatNamespace::new("AACL");
        assert_eq!(ms_aacl.get_fmt().cat, EsCategory::Audio);
        assert_eq!(ms_aacl.get_fmt().codec, VLC_CODEC_MP4A);
        assert_eq!(ms_aacl.get_fmt().i_profile, AAC_PROFILE_LC);

        let eac3 = FormatNamespace::new("ec-3");
        assert_eq!(eac3.get_fmt().cat, EsCategory::Audio);
        assert_eq!(eac3.get_fmt().codec, VLC_CODEC_EAC3);

        let opus = FormatNamespace::new("opus");
        assert_eq!(opus.get_fmt().cat, EsCategory::Audio);
        assert_eq!(opus.get_fmt().codec, VLC_CODEC_OPUS);
    }

    #[test]
    fn parses_subtitle_codecs() {
        let ttml = FormatNamespace::new("stpp");
        assert_eq!(ttml.get_fmt().cat, EsCategory::Spu);
        assert_eq!(ttml.get_fmt().codec, VLC_CODEC_TTML);

        let ms_ttml = FormatNamespace::new("TTML");
        assert_eq!(ms_ttml.get_fmt().cat, EsCategory::Spu);
        assert_eq!(ms_ttml.get_fmt().codec, VLC_CODEC_TTML);

        let webvtt = FormatNamespace::new("wvtt");
        assert_eq!(webvtt.get_fmt().cat, EsCategory::Spu);
        assert_eq!(webvtt.get_fmt().codec, VLC_CODEC_WEBVTT);
    }

    #[test]
    fn handles_empty_or_malformed_strings_safely() {
        for input in ["", "x", "toolong.123"] {
            let ns = FormatNamespace::new(input);
            assert_eq!(ns.get_fmt().cat, EsCategory::Unknown);
            assert_eq!(ns.get_fmt().codec, VlcFourcc(0));
            assert_eq!(ns.get_fmt().i_profile, ES_FORMAT_UNSET);
            assert_eq!(ns.get_fmt().i_level, ES_FORMAT_UNSET);
        }

        let bad_avc = FormatNamespace::new("avc1.zzzzzz");
        assert_eq!(bad_avc.get_fmt().cat, EsCategory::Video);
        assert_eq!(bad_avc.get_fmt().codec, VLC_CODEC_AVC1);
        assert_eq!(bad_avc.get_fmt().i_profile, ES_FORMAT_UNSET);
        assert_eq!(bad_avc.get_fmt().i_level, ES_FORMAT_UNSET);

        let bad_mp4a = FormatNamespace::new("mp4a.zz.qq");
        assert_eq!(bad_mp4a.get_fmt().cat, EsCategory::Audio);
        assert_eq!(bad_mp4a.get_fmt().codec, VLC_CODEC_MP4A);
        assert_eq!(bad_mp4a.get_fmt().i_profile, ES_FORMAT_UNSET);
    }
}
