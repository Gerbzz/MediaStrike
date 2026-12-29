//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/CodecDescription.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/CodecDescription.cpp` (and `CodecDescription.hpp`)
//! - Copyright (C) 2021 - VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) /
//!   compatible with `GPL-2.0-or-later`.

use std::collections::VecDeque;
use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// FourCC helper matching `VLC_FOURCC(a, b, c, d)`.
const fn fourcc(bytes: &[u8; 4]) -> VlcFourcc {
    VlcFourcc::from_bytes(*bytes)
}

/// Sentinel invalid/unset profile or level (`-1` in VLC `es_format_t`).
pub const ES_PROFILE_UNSET: i32 = -1;
/// AAC Low Complexity profile (`AAC_PROFILE_LC` = `MPEG4_AOT_AAC_LC - 1` = `1`).
pub const AAC_PROFILE_LC: i32 = 1;
/// DTS-HD profile (`PROFILE_DTS_HD` = `1`).
pub const PROFILE_DTS_HD: i32 = 1;
/// DTS Express profile (`PROFILE_DTS_EXPRESS` = `2`).
pub const PROFILE_DTS_EXPRESS: i32 = 2;

/// Ratio wrapper mirroring `adaptive::Ratio<T>` from `tools/Properties.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Ratio<T> {
    m_num: T,
    m_den: T,
}

impl<T: Copy + Default + PartialEq + From<u8>> Ratio<T> {
    /// Creates a new ratio `num / den`.
    pub const fn new(num: T, den: T) -> Self {
        Self {
            m_num: num,
            m_den: den,
        }
    }

    /// Returns `true` when both numerator and denominator are non-zero.
    pub fn is_valid(&self) -> bool {
        let zero = T::from(0);
        self.m_num != zero && self.m_den != zero
    }

    /// Returns the numerator.
    pub fn num(&self) -> T {
        self.m_num
    }

    /// Returns the denominator.
    pub fn den(&self) -> T {
        self.m_den
    }

    /// Alias for numerator (`width()` in `Properties.hpp`).
    pub fn width(&self) -> T {
        self.m_num
    }

    /// Alias for denominator (`height()` in `Properties.hpp`).
    pub fn height(&self) -> T {
        self.m_den
    }
}

impl From<Ratio<u32>> for VlcRational {
    fn from(r: Ratio<u32>) -> Self {
        VlcRational::new(r.m_num, r.m_den)
    }
}

impl From<VlcRational> for Ratio<u32> {
    fn from(r: VlcRational) -> Self {
        Ratio::new(r.num, r.den)
    }
}

/// Sample aspect ratio (`AspectRatio = Ratio<unsigned int>`).
pub type AspectRatio = Ratio<u32>;
/// Frame or sample rate (`Rate = Ratio<unsigned int>`).
pub type Rate = Ratio<u32>;

/// Video elementary stream sub-format fields (`video_format_t` subset).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Audio elementary stream sub-format fields (`audio_format_t` subset).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u32,
}

/// Elementary stream format description (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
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
    /// Initializes an `EsFormat` mirroring `es_format_Init`.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            id: -1,
            group: -1,
            priority: 0,
            language: None,
            description: None,
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
            bitrate: 0,
            profile: ES_PROFILE_UNSET,
            level: ES_PROFILE_UNSET,
            packetized: false,
            extra: Vec::new(),
        }
    }

    /// Changes category and codec while preserving metadata, mirroring `es_format_Change`.
    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.cat = cat;
        self.codec = codec;
    }
}

/// Parses a two-character (or arbitrary) hexadecimal prefix safely without panicking.
fn parse_hex_prefix(s: &str, max_chars: usize) -> Option<i32> {
    let slice: String = s.chars().take(max_chars).collect();
    if slice.is_empty() {
        return None;
    }
    i32::from_str_radix(&slice, 16).ok()
}

/// Maps an ISO/IEC 14496-1 ObjectTypeIndication to a VLC codec FourCC and optional profile,
/// mirroring `MPEG4_get_codec_by_ObjectType` in `modules/packetizer/mpeg4systems.h`.
fn mpeg4_codec_by_object_type(oti: u8) -> Option<(VlcFourcc, Option<i32>)> {
    match oti {
        0x20 => Some((fourcc(b"mp4v"), None)),
        0x21 => Some((fourcc(b"h264"), None)),
        0x23 => Some((fourcc(b"hevc"), None)),
        0x33 => Some((fourcc(b"h266"), None)),
        0x40 | 0x41 => Some((fourcc(b"mp4a"), None)),
        0x60..=0x65 | 0x6A => Some((fourcc(b"mpgv"), None)),
        0x66..=0x68 => Some((fourcc(b"mp4a"), None)),
        0x69 | 0x6B => Some((fourcc(b"mpga"), None)),
        0x6C => Some((fourcc(b"jpeg"), None)),
        0x6D => Some((fourcc(b"png "), None)),
        0x6E => Some((fourcc(b"MJ2C"), None)),
        0xA3 => Some((fourcc(b"VC-1"), None)),
        0xA4 => Some((fourcc(b"drac"), None)),
        0xA5 => Some((fourcc(b"a52 "), None)),
        0xA6 => Some((fourcc(b"eac3"), None)),
        0xA9 => Some((fourcc(b"dts "), None)),
        0xAA | 0xAB => Some((fourcc(b"dts "), Some(PROFILE_DTS_HD))),
        0xAC => Some((fourcc(b"dts "), Some(PROFILE_DTS_EXPRESS))),
        0xAD => Some((fourcc(b"Opus"), None)),
        0xB1 => Some((fourcc(b"VP90"), None)),
        0xDD => Some((fourcc(b"vorb"), None)),
        0xE1 => Some((fourcc(b"Qclp"), None)),
        _ => None,
    }
}

/// Self-contained RFC 6381 codec string parser mirroring `adaptive::FormatNamespace`.
struct FormatNamespace {
    fmt: EsFormat,
}

impl FormatNamespace {
    fn new(codec: &str) -> Self {
        let mut instance = Self {
            fmt: EsFormat::init(EsCategory::Unknown, VlcFourcc(0)),
        };
        instance.parse_string(codec);
        instance
    }

    fn parse_mpeg4_elements(&mut self, elements: &[&str]) {
        // As described in RFC 6381 section 3.3.
        let Some(first) = elements.first() else {
            return;
        };
        let Some(oti_val) = parse_hex_prefix(first, 2).and_then(|v| u8::try_from(v).ok()) else {
            return;
        };
        let Some((codec, profile)) = mpeg4_codec_by_object_type(oti_val) else {
            return;
        };
        self.fmt.codec = codec;
        if let Some(p) = profile {
            self.fmt.profile = p;
        }
        if oti_val == 0x40 {
            if let Some(second) = elements.get(1) {
                if let Some(p) = parse_hex_prefix(second, 2) {
                    self.fmt.profile = p;
                }
            }
        }
    }

    fn parse_string(&mut self, codec_string: &str) {
        let mut tokens = codec_string.split('.');
        let Some(fcc_str) = tokens.next() else {
            return;
        };
        let fcc_bytes = fcc_str.as_bytes();
        if fcc_bytes.len() != 4 {
            return;
        }
        let fcc = [fcc_bytes[0], fcc_bytes[1], fcc_bytes[2], fcc_bytes[3]];
        let elements: Vec<&str> = tokens.collect();
        self.parse(&fcc, &elements);
    }

    fn parse(&mut self, fcc: &[u8; 4], elements: &[&str]) {
        match fcc {
            // VIDEO
            b"mp4v" => {
                self.fmt.change(EsCategory::Video, fourcc(b"mp4v"));
                self.parse_mpeg4_elements(elements);
            }
            b"avc1" | b"avc2" | b"avc3" | b"avc4" | b"svc1" | b"mvc1" | b"mvc2" => {
                self.fmt.change(EsCategory::Video, fourcc(b"avc1"));
                if let Some(six_bytes) = elements.first() {
                    if six_bytes.len() == 6 {
                        if let Some(profile) =
                            six_bytes.get(0..2).and_then(|s| parse_hex_prefix(s, 2))
                        {
                            self.fmt.profile = profile;
                        }
                        if let Some(level) =
                            six_bytes.get(2..4).and_then(|s| parse_hex_prefix(s, 2))
                        {
                            self.fmt.level = level;
                        }
                    }
                }
            }
            b"hev1" | b"hev2" | b"hevc" | b"hvc1" | b"hvc2" | b"hvt1" | b"lhv1" | b"lhe1"
            | b"dvhe" => {
                self.fmt.change(EsCategory::Video, fourcc(b"hevc"));
            }
            b"av01" => {
                self.fmt.change(EsCategory::Video, fourcc(b"av01"));
                if elements.len() > 1 {
                    if let Some(profile) = i32::from_str_radix(elements[0], 16).ok() {
                        self.fmt.profile = profile;
                    }
                    if let Some(level) = i32::from_str_radix(elements[1], 16).ok() {
                        self.fmt.level = level;
                    }
                }
            }
            b"avs1" => {
                self.fmt.change(EsCategory::Video, fourcc(b"CAVS"));
            }
            b"avs2" => {
                self.fmt.change(EsCategory::Video, fourcc(b"AVS2"));
            }
            b"avs3" => {
                self.fmt.change(EsCategory::Video, fourcc(b"AVS3"));
            }
            b"vp09" | b"vp08" => {
                let codec = if fcc == b"vp09" {
                    fourcc(b"VP90")
                } else {
                    fourcc(b"VP80")
                };
                self.fmt.change(EsCategory::Video, codec);
                if elements.len() > 1 {
                    if let Some(profile) = i32::from_str_radix(elements[0], 16).ok() {
                        self.fmt.profile = profile;
                    }
                    if let Some(level) = i32::from_str_radix(elements[1], 16).ok() {
                        self.fmt.level = level;
                    }
                }
            }
            b"vvc1" | b"vvi1" => {
                self.fmt.change(EsCategory::Video, fourcc(b"h266"));
                if let Some(first) = elements.first() {
                    if let Some(profile) = i32::from_str_radix(first, 16).ok() {
                        self.fmt.profile = profile;
                    }
                }
            }
            b"AVC1" | b"AVCB" | b"H264" => {
                self.fmt.change(EsCategory::Video, fourcc(b"avc1"));
            }
            b"WVC1" => {
                self.fmt.change(EsCategory::Video, fourcc(b"VC-1"));
            }
            // AUDIO
            b"mp4a" => {
                self.fmt.change(EsCategory::Audio, fourcc(b"mp4a"));
                self.parse_mpeg4_elements(elements);
            }
            b"dtsh" => {
                self.fmt.change(EsCategory::Audio, fourcc(b"dtsh"));
            }
            b"ac-3" => {
                self.fmt.change(EsCategory::Audio, fourcc(b"a52 "));
            }
            b"ec-3" => {
                self.fmt.change(EsCategory::Audio, fourcc(b"eac3"));
            }
            b"ac-4" => {
                self.fmt.change(EsCategory::Audio, fourcc(b"ac-4"));
            }
            b"opus" => {
                self.fmt.change(EsCategory::Audio, fourcc(b"Opus"));
            }
            b"AACL" => {
                self.fmt.change(EsCategory::Audio, fourcc(b"mp4a"));
                self.fmt.profile = AAC_PROFILE_LC;
            }
            b"WMAP" => {
                self.fmt.change(EsCategory::Audio, fourcc(b"WMAP"));
            }
            // SUBTITLES
            b"stpp" | b"TTML" => {
                self.fmt.change(EsCategory::Spu, fourcc(b"stpp"));
            }
            b"wvtt" => {
                self.fmt.change(EsCategory::Spu, fourcc(b"wvtt"));
            }
            _ => {}
        }
    }
}

/// Adaptive playlist elementary stream codec descriptor (`adaptive::playlist::CodecDescription`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CodecDescription {
    fmt: EsFormat,
}

impl Default for CodecDescription {
    fn default() -> Self {
        Self::new()
    }
}

impl CodecDescription {
    /// Creates an empty `CodecDescription` with `EsCategory::Unknown` and codec `0`.
    pub fn new() -> Self {
        Self {
            fmt: EsFormat::init(EsCategory::Unknown, VlcFourcc(0)),
        }
    }

    /// Creates a `CodecDescription` parsed from an RFC 6381 / adaptive codec string.
    pub fn from_codec(codec: &str) -> Self {
        let fnsp = FormatNamespace::new(codec);
        Self { fmt: fnsp.fmt }
    }

    /// Returns a reference to the underlying `EsFormat`.
    pub fn get_fmt(&self) -> &EsFormat {
        &self.fmt
    }

    /// Sets visible video dimensions when the stream category is `EsCategory::Video`
    /// and both `w` and `h` are non-zero.
    pub fn set_dimensions(&mut self, w: u32, h: u32) {
        if self.fmt.cat != EsCategory::Video || w == 0 || h == 0 {
            return;
        }
        self.fmt.video.visible_width = w;
        self.fmt.video.visible_height = h;
    }

    /// Sets the human-readable track description (`psz_description`).
    pub fn set_description(&mut self, d: impl Into<String>) {
        self.fmt.description = Some(d.into());
    }

    /// Sets the human-readable track language (`psz_language`).
    pub fn set_language(&mut self, l: impl Into<String>) {
        self.fmt.language = Some(l.into());
    }

    /// Sets video sample aspect ratio when `EsCategory::Video` and `r.is_valid()`.
    pub fn set_aspect_ratio(&mut self, r: &AspectRatio) {
        if self.fmt.cat != EsCategory::Video || !r.is_valid() {
            return;
        }
        self.fmt.video.sar_num = r.num();
        self.fmt.video.sar_den = r.den();
    }

    /// Sets video frame rate when `EsCategory::Video` and `r.is_valid()`.
    pub fn set_frame_rate(&mut self, r: &Rate) {
        if self.fmt.cat != EsCategory::Video || !r.is_valid() {
            return;
        }
        self.fmt.video.frame_rate = r.num();
        self.fmt.video.frame_rate_base = r.den();
    }

    /// Sets audio sample rate when `EsCategory::Audio` and `r.is_valid()`.
    pub fn set_sample_rate(&mut self, r: &Rate) {
        if self.fmt.cat != EsCategory::Audio || !r.is_valid() {
            return;
        }
        self.fmt.audio.rate = r.num();
    }

    /// Sets audio channels count (`fmt.audio.i_channels`).
    pub fn set_channels_count(&mut self, c: u32) {
        self.fmt.audio.channels = c;
    }
}

/// Owned list of `CodecDescription` entries (`adaptive::playlist::CodecDescriptionList`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CodecDescriptionList {
    items: VecDeque<CodecDescription>,
}

impl CodecDescriptionList {
    /// Creates an empty `CodecDescriptionList`.
    pub fn new() -> Self {
        Self {
            items: VecDeque::new(),
        }
    }

    /// Appends a `CodecDescription` to the back of the list.
    pub fn push_back(&mut self, item: CodecDescription) {
        self.items.push_back(item);
    }

    /// Removes and returns the front `CodecDescription`, if any.
    pub fn pop_front(&mut self) -> Option<CodecDescription> {
        self.items.pop_front()
    }

    /// Returns a reference to the front `CodecDescription`, if any.
    pub fn front(&self) -> Option<&CodecDescription> {
        self.items.front()
    }

    /// Returns `true` if the list contains no elements.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the number of elements in the list.
    pub fn len(&self) -> usize {
        self.items.len()
    }
}

impl Deref for CodecDescriptionList {
    type Target = VecDeque<CodecDescription>;

    fn deref(&self) -> &Self::Target {
        &self.items
    }
}

impl DerefMut for CodecDescriptionList {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.items
    }
}

impl IntoIterator for CodecDescriptionList {
    type Item = CodecDescription;
    type IntoIter = std::collections::vec_deque::IntoIter<CodecDescription>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_unknown_codec_init() {
        let empty = CodecDescription::new();
        assert_eq!(empty.get_fmt().cat, EsCategory::Unknown);
        assert_eq!(empty.get_fmt().codec, VlcFourcc(0));
        assert_eq!(empty.get_fmt().profile, ES_PROFILE_UNSET);

        let unknown = CodecDescription::from_codec("zz");
        assert_eq!(unknown.get_fmt().cat, EsCategory::Unknown);
        assert_eq!(unknown.get_fmt().codec, VlcFourcc(0));
    }

    #[test]
    fn video_codec_parsing_and_setters() {
        let mut desc = CodecDescription::from_codec("avc1.64001f");
        assert_eq!(desc.get_fmt().cat, EsCategory::Video);
        assert_eq!(desc.get_fmt().codec, VlcFourcc::from_bytes(*b"avc1"));
        assert_eq!(desc.get_fmt().profile, 0x64);
        assert_eq!(desc.get_fmt().level, 0x00);

        desc.set_dimensions(1920, 1080);
        desc.set_dimensions(0, 720); // ignored when width is 0
        assert_eq!(desc.get_fmt().video.visible_width, 1920);
        assert_eq!(desc.get_fmt().video.visible_height, 1080);

        desc.set_aspect_ratio(&AspectRatio::new(16, 9));
        desc.set_aspect_ratio(&AspectRatio::new(0, 1)); // invalid, ignored
        assert_eq!(desc.get_fmt().video.sar_num, 16);
        assert_eq!(desc.get_fmt().video.sar_den, 9);

        desc.set_frame_rate(&Rate::new(24000, 1001));
        assert_eq!(desc.get_fmt().video.frame_rate, 24000);
        assert_eq!(desc.get_fmt().video.frame_rate_base, 1001);

        // Audio sample rate setter must be a no-op on VIDEO_ES.
        desc.set_sample_rate(&Rate::new(48000, 1));
        assert_eq!(desc.get_fmt().audio.rate, 0);
    }

    #[test]
    fn audio_and_subtitle_codec_parsing_and_metadata() {
        let mut aac = CodecDescription::from_codec("mp4a.40.2");
        assert_eq!(aac.get_fmt().cat, EsCategory::Audio);
        assert_eq!(aac.get_fmt().codec, VlcFourcc::from_bytes(*b"mp4a"));
        assert_eq!(aac.get_fmt().profile, 2);

        aac.set_sample_rate(&Rate::new(48000, 1));
        aac.set_channels_count(6);
        aac.set_language("eng");
        aac.set_description("Surround 5.1");
        // Video dimensions must be a no-op on AUDIO_ES.
        aac.set_dimensions(1280, 720);

        assert_eq!(aac.get_fmt().audio.rate, 48000);
        assert_eq!(aac.get_fmt().audio.channels, 6);
        assert_eq!(aac.get_fmt().language.as_deref(), Some("eng"));
        assert_eq!(aac.get_fmt().description.as_deref(), Some("Surround 5.1"));
        assert_eq!(aac.get_fmt().video.visible_width, 0);

        let subs = CodecDescription::from_codec("wvtt");
        assert_eq!(subs.get_fmt().cat, EsCategory::Spu);
        assert_eq!(subs.get_fmt().codec, VlcFourcc::from_bytes(*b"wvtt"));
    }

    #[test]
    fn codec_description_list_lifecycle() {
        let mut list = CodecDescriptionList::new();
        assert!(list.is_empty());

        list.push_back(CodecDescription::from_codec("hevc"));
        list.push_back(CodecDescription::from_codec("ec-3"));
        assert_eq!(list.len(), 2);
        assert_eq!(
            list.front().map(|d| d.get_fmt().codec),
            Some(VlcFourcc::from_bytes(*b"hevc"))
        );

        let popped = list.pop_front().expect("front item exists");
        assert_eq!(popped.get_fmt().cat, EsCategory::Video);
        assert_eq!(list.len(), 1);

        let second = list.pop_front().expect("second item exists");
        assert_eq!(second.get_fmt().cat, EsCategory::Audio);
        assert_eq!(second.get_fmt().codec, VlcFourcc::from_bytes(*b"eac3"));
        assert!(list.is_empty());
    }
}
