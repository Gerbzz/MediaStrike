//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/FormatNamespace.cpp`.
//!
//! Copyright © 2019 VideoLabs, VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use crate::prelude::*;

/// Canonical VLC video codec FourCCs (`include/vlc_fourcc.h`).
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"avc1");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const VLC_CODEC_CAVS: VlcFourcc = VlcFourcc::from_bytes(*b"CAVS");
pub const VLC_CODEC_CAVS2: VlcFourcc = VlcFourcc::from_bytes(*b"AVS2");
pub const VLC_CODEC_CAVS3: VlcFourcc = VlcFourcc::from_bytes(*b"AVS3");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const VLC_CODEC_MJ2C: VlcFourcc = VlcFourcc::from_bytes(*b"MJ2C");

/// Canonical VLC audio codec FourCCs (`include/vlc_fourcc.h`).
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_ALS: VlcFourcc = VlcFourcc::from_bytes(*b"als ");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_AC4: VlcFourcc = VlcFourcc::from_bytes(*b"ac-4");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_QCELP: VlcFourcc = VlcFourcc::from_bytes(*b"Qclp");

/// Canonical VLC subtitle codec FourCCs (`include/vlc_fourcc.h`).
pub const VLC_CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"stpp");
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

/// Audio profile constants (`modules/packetizer/mpeg4audio.h` & `dts_header.h`).
pub const AAC_PROFILE_LC: i32 = 1;
pub const PROFILE_DTS_HD: i32 = 1;
pub const PROFILE_DTS_EXPRESS: i32 = 2;

/// Construct a FourCC from an MP4RA / Microsoft 4-byte code (`MP4RA` / `MSFCC`).
#[inline]
pub const fn mp4ra(fcc: [u8; 4]) -> VlcFourcc {
    VlcFourcc::from_bytes(fcc)
}

/// Construct a FourCC from a Microsoft Smooth Streaming 4-byte code (`MSFCC`).
#[inline]
pub const fn msfcc(fcc: [u8; 4]) -> VlcFourcc {
    mp4ra(fcc)
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::init(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl EsFormat {
    /// Mirrors `es_format_Init`.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            bitrate: 0,
            profile: -1,
            level: -1,
            packetized: true,
            extra: Vec::new(),
        }
    }

    /// Mirrors `es_format_Clean`.
    pub fn clean(&mut self) {
        self.extra.clear();
        self.cat = EsCategory::Unknown;
        self.codec = VlcFourcc(0);
        self.original_fourcc = VlcFourcc(0);
        self.bitrate = 0;
        self.profile = -1;
        self.level = -1;
        self.packetized = true;
    }

    /// Mirrors `es_format_Change`.
    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.clean();
        *self = Self::init(cat, codec);
    }
}

/// Mirrors `Helper::tokenize` from `modules/demux/adaptive/tools/Helper.cpp`.
fn tokenize(s: &str, sep: char) -> Vec<&str> {
    if s.is_empty() {
        return vec![""];
    }
    s.split(sep).collect()
}

/// Mirrors `std::stoi(s, nullptr, 16)` without panicking or throwing on suffixes/invalid input.
fn parse_hex_stoi(s: &str) -> Option<i32> {
    let mut rest = s.trim_start();
    if rest.is_empty() {
        return None;
    }

    let mut neg = false;
    if let Some(after) = rest.strip_prefix('-') {
        neg = true;
        rest = after;
    } else if let Some(after) = rest.strip_prefix('+') {
        rest = after;
    }

    if let Some(after) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        // Only consume `0x` if followed by a hex digit; otherwise `std::stoi` parses `0`.
        if after.as_bytes().first().is_some_and(|b| b.is_ascii_hexdigit()) {
            rest = after;
        }
    }

    let hex_len = rest
        .bytes()
        .take_while(|b| b.is_ascii_hexdigit())
        .count();
    if hex_len == 0 {
        return None;
    }

    let digits = &rest[..hex_len];
    let val = u32::from_str_radix(digits, 16).ok()?;
    let signed = if neg {
        (val as i64).wrapping_neg()
    } else {
        val as i64
    };
    i32::try_from(signed).ok()
}

/// Mirrors `MPEG4_get_codec_by_ObjectType` from `modules/packetizer/mpeg4systems.h`.
pub fn mpeg4_get_codec_by_object_type(
    oti: u8,
    dsi: &[u8],
) -> Option<(VlcFourcc, Option<i32>)> {
    match oti {
        0x20 => Some((VLC_CODEC_MP4V, None)),
        0x21 => Some((VLC_CODEC_H264, None)),
        0x23 => Some((VLC_CODEC_HEVC, None)),
        0x33 => Some((VLC_CODEC_VVC, None)),
        0x40 | 0x41 => {
            let codec = if dsi.len() >= 2 && dsi[0] == 0xF8 && (dsi[1] & 0xE0) == 0x80 {
                VLC_CODEC_ALS
            } else {
                VLC_CODEC_MP4A
            };
            Some((codec, None))
        }
        0x60..=0x65 | 0x6A => Some((VLC_CODEC_MPGV, None)),
        0x66..=0x68 => Some((VLC_CODEC_MP4A, None)),
        0x69 | 0x6B => Some((VLC_CODEC_MPGA, None)),
        0x6C => Some((VLC_CODEC_JPEG, None)),
        0x6D => Some((VLC_CODEC_PNG, None)),
        0x6E => Some((VLC_CODEC_MJ2C, None)),
        0xA3 => Some((VLC_CODEC_VC1, None)),
        0xA4 => Some((VLC_CODEC_DIRAC, None)),
        0xA5 => Some((VLC_CODEC_A52, None)),
        0xA6 => Some((VLC_CODEC_EAC3, None)),
        0xA9 => Some((VLC_CODEC_DTS, None)),
        0xAA | 0xAB => Some((VLC_CODEC_DTS, Some(PROFILE_DTS_HD))),
        0xAC => Some((VLC_CODEC_DTS, Some(PROFILE_DTS_EXPRESS))),
        0xAD => Some((VLC_CODEC_OPUS, None)),
        0xB1 => Some((VLC_CODEC_VP9, None)),
        0xDD => Some((VLC_CODEC_VORBIS, None)),
        0xE1 => Some((VLC_CODEC_QCELP, None)),
        _ => None,
    }
}

/// Mirrors `vlc_fourcc_GetCodec` for the FourCCs used by `FormatNamespace`.
pub fn vlc_fourcc_get_codec(cat: EsCategory, fcc: VlcFourcc) -> VlcFourcc {
    match cat {
        EsCategory::Video => match &fcc.to_bytes() {
            b"VP80" | b"vp08" => VLC_CODEC_VP8,
            b"VP90" | b"vp09" => VLC_CODEC_VP9,
            b"avc1" => VLC_CODEC_H264,
            b"hev1" | b"hvc1" | b"hevc" => VLC_CODEC_HEVC,
            _ => fcc,
        },
        EsCategory::Audio => match &fcc.to_bytes() {
            b"dtsh" | b"dts " | b"dtsc" | b"dtsb" | b"dtse" | b"dtsl" => VLC_CODEC_DTS,
            b"ac-3" | b"a52 " | b"a52b" | b"sac3" => VLC_CODEC_A52,
            b"ec-3" | b"eac3" => VLC_CODEC_EAC3,
            b"ac-4" => VLC_CODEC_AC4,
            b"opus" | b"Opus" => VLC_CODEC_OPUS,
            b"mp4a" | b"AACL" => VLC_CODEC_MP4A,
            _ => fcc,
        },
        EsCategory::Spu => match &fcc.to_bytes() {
            b"stpp" | b"TTML" => VLC_CODEC_TTML,
            b"wvtt" => VLC_CODEC_WEBVTT,
            _ => fcc,
        },
        EsCategory::Unknown | EsCategory::Data => fcc,
    }
}

/// Adaptive RFC 6381 / MP4RA / Smooth Streaming codec string parser (`adaptive::FormatNamespace`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatNamespace {
    fmt: EsFormat,
}

impl FormatNamespace {
    /// Parses a codec string (e.g. `"avc1.4d401f"`, `"mp4a.40.2"`, `"vp09.00.10.08"`).
    pub fn new(codec: &str) -> Self {
        let mut ns = Self {
            fmt: EsFormat::init(EsCategory::Unknown, VlcFourcc(0)),
        };
        ns.parse_string(codec);
        ns
    }

    /// Returns a reference to the resolved elementary stream format (`getFmt()`).
    pub fn get_fmt(&self) -> &EsFormat {
        &self.fmt
    }

    /// Consumes `self` and returns the resolved elementary stream format.
    pub fn into_fmt(self) -> EsFormat {
        self.fmt
    }

    fn parse_mpeg4_elements(&mut self, elements: &[&str]) {
        // As described in RFC 6381 3.3
        let Some(first) = elements.first() else {
            return;
        };
        let prefix = first.get(..2).unwrap_or(first);
        let Some(oti_i32) = parse_hex_stoi(prefix) else {
            return;
        };
        let object_type = (oti_i32 & 0xFF) as u8;

        let Some((codec, profile)) = mpeg4_get_codec_by_object_type(object_type, &[]) else {
            return;
        };
        self.fmt.codec = codec;
        if let Some(p) = profile {
            self.fmt.profile = p;
        }

        if object_type == 0x40
            && let Some(second) = elements.get(1)
        {
            let prof_prefix = second.get(..2).unwrap_or(second);
            if let Some(p) = parse_hex_stoi(prof_prefix) {
                self.fmt.profile = p;
            }
        }
    }

    fn parse_string(&mut self, codecstring: &str) {
        let tokens = tokenize(codecstring, '.');
        let Some(&fourcc_str) = tokens.first() else {
            return;
        };
        let fcc_bytes: [u8; 4] = match fourcc_str.as_bytes().try_into() {
            Ok(b) => b,
            Err(_) => return,
        };
        let elements = &tokens[1..];
        self.parse(mp4ra(fcc_bytes), elements);
    }

    fn parse(&mut self, fcc: VlcFourcc, elements: &[&str]) {
        match &fcc.to_bytes() {
            // VIDEO
            b"mp4v" => {
                // set default if no elements
                self.fmt.change(EsCategory::Video, VLC_CODEC_MP4V);
                self.parse_mpeg4_elements(elements);
            }
            b"avc1" | b"avc2" | b"avc3" | b"avc4" | b"svc1" | b"mvc1" | b"mvc2" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_AVC1);
                if let Some(&sixbytes) = elements.first()
                    && sixbytes.len() == 6
                    && sixbytes.is_char_boundary(2)
                    && sixbytes.is_char_boundary(4)
                {
                    if let Some(profile) = parse_hex_stoi(&sixbytes[0..2]) {
                        self.fmt.profile = profile;
                    }
                    if let Some(level) = parse_hex_stoi(&sixbytes[2..4]) {
                        self.fmt.level = level;
                    }
                }
            }
            b"hev1" | b"hev2" | b"hevc" | b"hvc1" | b"hvc2" | b"hvt1" | b"lhv1"
            | b"lhe1" | b"dvhe" => {
                // DolbyVision ("dvh1" intentionally omitted upstream due to collision with DV)
                self.fmt.change(EsCategory::Video, VLC_CODEC_HEVC);
            }
            b"av01" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_AV1);
                if elements.len() > 1 {
                    if let Some(profile) = parse_hex_stoi(elements[0]) {
                        self.fmt.profile = profile;
                    }
                    if let Some(level) = parse_hex_stoi(elements[1]) {
                        self.fmt.level = level;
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
                let raw_codec = if fcc == mp4ra(*b"vp09") {
                    VLC_CODEC_VP9
                } else {
                    VLC_CODEC_VP8
                };
                self.fmt.change(
                    EsCategory::Video,
                    vlc_fourcc_get_codec(EsCategory::Video, raw_codec),
                );
                if elements.len() > 1 {
                    if let Some(profile) = parse_hex_stoi(elements[0]) {
                        self.fmt.profile = profile;
                    }
                    if let Some(level) = parse_hex_stoi(elements[1]) {
                        self.fmt.level = level;
                    }
                }
            }
            b"vvc1" | b"vvi1" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_VVC);
                if let Some(&first) = elements.first()
                    && let Some(profile) = parse_hex_stoi(first)
                {
                    self.fmt.profile = profile;
                }
            }
            b"AVC1" | b"AVCB" | b"H264" => {
                self.fmt.change(EsCategory::Video, msfcc(*b"avc1"));
            }
            b"WVC1" => {
                self.fmt.change(EsCategory::Video, VLC_CODEC_VC1);
            }
            // AUDIO
            b"mp4a" => {
                // set default if no elements
                self.fmt.change(EsCategory::Audio, VLC_CODEC_MP4A);
                self.parse_mpeg4_elements(elements);
            }
            b"dtsh" | b"ac-3" | b"ec-3" | b"ac-4" | b"opus" => {
                self.fmt.change(
                    EsCategory::Audio,
                    vlc_fourcc_get_codec(EsCategory::Audio, fcc),
                );
            }
            b"AACL" => {
                self.fmt.change(EsCategory::Audio, VLC_CODEC_MP4A);
                self.fmt.profile = AAC_PROFILE_LC;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_avc_and_hevc_and_av1() {
        let avc = FormatNamespace::new("avc1.4d401f");
        assert_eq!(avc.get_fmt().cat, EsCategory::Video);
        assert_eq!(avc.get_fmt().codec, VLC_CODEC_AVC1);
        assert_eq!(avc.get_fmt().profile, 0x4d);
        assert_eq!(avc.get_fmt().level, 0x40);

        let hevc = FormatNamespace::new("hvc1.1.6.L93.B0");
        assert_eq!(hevc.get_fmt().cat, EsCategory::Video);
        assert_eq!(hevc.get_fmt().codec, VLC_CODEC_HEVC);

        let av1 = FormatNamespace::new("av01.0.04M.08");
        assert_eq!(av1.get_fmt().cat, EsCategory::Video);
        assert_eq!(av1.get_fmt().codec, VLC_CODEC_AV1);
        assert_eq!(av1.get_fmt().profile, 0);
        assert_eq!(av1.get_fmt().level, 4);
    }

    #[test]
    fn parses_mpeg4_audio_and_object_types() {
        let aac_lc = FormatNamespace::new("mp4a.40.2");
        assert_eq!(aac_lc.get_fmt().cat, EsCategory::Audio);
        assert_eq!(aac_lc.get_fmt().codec, VLC_CODEC_MP4A);
        assert_eq!(aac_lc.get_fmt().profile, 2);

        let mp3 = FormatNamespace::new("mp4a.6b");
        assert_eq!(mp3.get_fmt().cat, EsCategory::Audio);
        assert_eq!(mp3.get_fmt().codec, VLC_CODEC_MPGA);

        let dtsh = FormatNamespace::new("mp4a.ab");
        assert_eq!(dtsh.get_fmt().cat, EsCategory::Audio);
        assert_eq!(dtsh.get_fmt().codec, VLC_CODEC_DTS);
        assert_eq!(dtsh.get_fmt().profile, PROFILE_DTS_HD);

        let aacl = FormatNamespace::new("AACL");
        assert_eq!(aacl.get_fmt().cat, EsCategory::Audio);
        assert_eq!(aacl.get_fmt().codec, VLC_CODEC_MP4A);
        assert_eq!(aacl.get_fmt().profile, AAC_PROFILE_LC);
    }

    #[test]
    fn parses_audio_and_subtitle_codecs() {
        let opus = FormatNamespace::new("opus");
        assert_eq!(opus.get_fmt().cat, EsCategory::Audio);
        assert_eq!(opus.get_fmt().codec, VLC_CODEC_OPUS);

        let eac3 = FormatNamespace::new("ec-3");
        assert_eq!(eac3.get_fmt().cat, EsCategory::Audio);
        assert_eq!(eac3.get_fmt().codec, VLC_CODEC_EAC3);

        let ttml = FormatNamespace::new("stpp.ttml.im1t");
        assert_eq!(ttml.get_fmt().cat, EsCategory::Spu);
        assert_eq!(ttml.get_fmt().codec, VLC_CODEC_TTML);

        let wvtt = FormatNamespace::new("wvtt");
        assert_eq!(wvtt.get_fmt().cat, EsCategory::Spu);
        assert_eq!(wvtt.get_fmt().codec, VLC_CODEC_WEBVTT);
    }

    #[test]
    fn parses_vp9_vvc_and_unknown_inputs_safely() {
        let vp9 = FormatNamespace::new("vp09.00.10.08");
        assert_eq!(vp9.get_fmt().cat, EsCategory::Video);
        assert_eq!(vp9.get_fmt().codec, VLC_CODEC_VP9);
        assert_eq!(vp9.get_fmt().profile, 0);
        assert_eq!(vp9.get_fmt().level, 0x10);

        let vvc = FormatNamespace::new("vvc1.1.L93.C0");
        assert_eq!(vvc.get_fmt().cat, EsCategory::Video);
        assert_eq!(vvc.get_fmt().codec, VLC_CODEC_VVC);
        assert_eq!(vvc.get_fmt().profile, 1);

        let empty = FormatNamespace::new("");
        assert_eq!(empty.get_fmt().cat, EsCategory::Unknown);
        assert_eq!(empty.get_fmt().codec, VlcFourcc(0));

        let short = FormatNamespace::new("abc");
        assert_eq!(short.get_fmt().cat, EsCategory::Unknown);
        assert_eq!(short.get_fmt().codec, VlcFourcc(0));
    }
}
