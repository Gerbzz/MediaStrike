//! Pure-Rust port of `videolan/vlc` (`modules/demux/adaptive/playlist/CodecDescription.hpp`).
//!
//! Copyright (C) 2021 - VideoLabs, VideoLAN and VLC Authors
//!
//! Upstream provenance: LGPL-2.1-or-later (and compatible with GPL-2.0-or-later,
//! as published by the Free Software Foundation).

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// FourCC constants used when resolving adaptive codec strings (`FormatNamespace`).
const FOURCC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
const FOURCC_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"avc1");
const FOURCC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
const FOURCC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
const FOURCC_CAVS: VlcFourcc = VlcFourcc::from_bytes(*b"CAVS");
const FOURCC_CAVS2: VlcFourcc = VlcFourcc::from_bytes(*b"AVS2");
const FOURCC_CAVS3: VlcFourcc = VlcFourcc::from_bytes(*b"AVS3");
const FOURCC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
const FOURCC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
const FOURCC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"VVC1");
const FOURCC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"WVC1");
const FOURCC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
const FOURCC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
const FOURCC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
const FOURCC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
const FOURCC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
const FOURCC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
const FOURCC_AC4: VlcFourcc = VlcFourcc::from_bytes(*b"ac-4");
const FOURCC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
const FOURCC_DTSH: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
const FOURCC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
const FOURCC_VORB: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
const FOURCC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
const FOURCC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"ttml");
const FOURCC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

/// AAC Low Complexity profile constant (`AAC_PROFILE_LC`).
const AAC_PROFILE_LC: i32 = 2;

/// Generic integer/unsigned ratio matching `Ratio<T>` in `tools/Properties.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Ratio<T> {
    m_num: T,
    m_den: T,
}

impl<T: Default> Default for Ratio<T> {
    fn default() -> Self {
        Self {
            m_num: T::default(),
            m_den: T::default(),
        }
    }
}

impl<T: Copy> Ratio<T> {
    /// Constructs a new ratio with numerator `n` and denominator `d`.
    pub const fn new(n: T, d: T) -> Self {
        Self { m_num: n, m_den: d }
    }

    /// Returns the numerator (`Ratio::num()`).
    pub const fn num(self) -> T {
        self.m_num
    }

    /// Returns the denominator (`Ratio::den()`).
    pub const fn den(self) -> T {
        self.m_den
    }

    /// Returns the numerator interpreted as width (`Ratio::width()`).
    pub const fn width(self) -> T {
        self.m_num
    }

    /// Returns the denominator interpreted as height (`Ratio::height()`).
    pub const fn height(self) -> T {
        self.m_den
    }
}

impl Ratio<u32> {
    /// Returns `true` when both numerator and denominator are non-zero (`Ratio::isValid()`).
    pub const fn is_valid(self) -> bool {
        self.m_num != 0 && self.m_den != 0
    }
}

/// Sample aspect ratio (`adaptive::AspectRatio = Ratio<unsigned int>`).
pub type AspectRatio = Ratio<u32>;

/// Frame or sample rate (`adaptive::Rate = Ratio<unsigned int>`).
pub type Rate = Ratio<u32>;

/// Video elementary stream properties (`video_format_t` subset used by `CodecDescription`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

/// Audio elementary stream properties (`audio_format_t` subset used by `CodecDescription`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AudioFormat {
    pub i_rate: u32,
    pub i_channels: u32,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_profile: i32,
    pub i_level: i32,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::init(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl EsFormat {
    /// Initializes an elementary stream format (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            i_cat: cat,
            i_codec: codec,
            i_profile: -1,
            i_level: -1,
            psz_language: None,
            psz_description: None,
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
        }
    }

    /// Re-initializes category and codec while preserving metadata semantics (`es_format_Change`).
    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.i_cat = cat;
        self.i_codec = codec;
        self.i_profile = -1;
        self.i_level = -1;
        self.video = VideoFormat::default();
        self.audio = AudioFormat::default();
    }
}

/// Parses a two-character (or short) hexadecimal prefix from an RFC 6381 element.
fn parse_hex_prefix(s: &str, max_digits: usize) -> Option<i32> {
    let end = s
        .char_indices()
        .take(max_digits)
        .last()
        .map(|(idx, ch)| idx + ch.len_utf8())
        .unwrap_or(0);
    if end == 0 {
        return None;
    }
    i32::from_str_radix(&s[..end], 16).ok()
}

/// Maps an MPEG-4 Systems ObjectTypeIndication to `(codec, default_profile)`.
fn mpeg4_codec_by_object_type(object_type: u8) -> Option<(VlcFourcc, i32)> {
    match object_type {
        0x20 => Some((FOURCC_MP4V, -1)),
        0x21 => Some((FOURCC_AVC1, -1)),
        0x40 => Some((FOURCC_MP4A, -1)),
        0x60..=0x65 => Some((FOURCC_MP2V, -1)),
        0x66 => Some((FOURCC_MP4A, 1)), // AAC Main
        0x67 => Some((FOURCC_MP4A, 2)), // AAC LC
        0x68 => Some((FOURCC_MP4A, 3)), // AAC SSR
        0x69 | 0x6B => Some((FOURCC_MPGA, -1)),
        0x6A => Some((FOURCC_MP1V, -1)),
        0xA5 => Some((FOURCC_A52, -1)),
        0xA6 => Some((FOURCC_EAC3, -1)),
        0xA9 => Some((FOURCC_DTS, -1)),
        0xDD => Some((FOURCC_VORB, -1)),
        _ => None,
    }
}

/// Applies RFC 6381 section 3.3 MPEG-4 codec elements (`mp4a.*` / `mp4v.*`).
fn parse_mpeg4_elements(fmt: &mut EsFormat, elements: &[&str]) {
    let Some(first) = elements.first() else {
        return;
    };
    let Some(obj_val) = parse_hex_prefix(first, 2) else {
        return;
    };
    let Ok(object_type) = u8::try_from(obj_val) else {
        return;
    };
    let Some((codec, profile)) = mpeg4_codec_by_object_type(object_type) else {
        return;
    };
    fmt.i_codec = codec;
    fmt.i_profile = profile;

    if object_type == 0x40 {
        if let Some(second) = elements.get(1) {
            if let Some(p) = parse_hex_prefix(second, 2) {
                fmt.i_profile = p;
            }
        }
    }
}

/// Parses an RFC 6381 / adaptive manifest codec string into an [`EsFormat`].
fn parse_codec_string(codec_string: &str) -> EsFormat {
    let mut fmt = EsFormat::init(EsCategory::Unknown, VlcFourcc(0));
    let mut tokens = codec_string.split('.').filter(|t| !t.is_empty());
    let Some(fourcc_str) = tokens.next() else {
        return fmt;
    };
    if fourcc_str.len() != 4 || !fourcc_str.is_ascii() {
        return fmt;
    }
    let elements: Vec<&str> = tokens.collect();

    match fourcc_str {
        // Video codecs
        "mp4v" => {
            fmt.change(EsCategory::Video, FOURCC_MP4V);
            parse_mpeg4_elements(&mut fmt, &elements);
        }
        "avc1" | "avc2" | "avc3" | "avc4" | "svc1" | "mvc1" | "mvc2" => {
            fmt.change(EsCategory::Video, FOURCC_AVC1);
            if let Some(sixbytes) = elements.first().filter(|s| s.len() == 6 && s.is_ascii()) {
                if let Some(profile) = parse_hex_prefix(&sixbytes[0..2], 2) {
                    fmt.i_profile = profile;
                }
                if let Some(level) = parse_hex_prefix(&sixbytes[4..6], 2) {
                    fmt.i_level = level;
                }
            }
        }
        "hev1" | "hev2" | "hevc" | "hvc1" | "hvc2" | "hvt1" | "lhv1" | "lhe1" | "dvhe" => {
            fmt.change(EsCategory::Video, FOURCC_HEVC);
        }
        "av01" => {
            fmt.change(EsCategory::Video, FOURCC_AV1);
            if elements.len() > 1 {
                if let Some(profile) = parse_hex_prefix(elements[0], elements[0].len()) {
                    fmt.i_profile = profile;
                }
                if let Some(level) = parse_hex_prefix(elements[1], elements[1].len()) {
                    fmt.i_level = level;
                }
            }
        }
        "avs1" => fmt.change(EsCategory::Video, FOURCC_CAVS),
        "avs2" => fmt.change(EsCategory::Video, FOURCC_CAVS2),
        "avs3" => fmt.change(EsCategory::Video, FOURCC_CAVS3),
        "vp09" | "vp08" => {
            let codec = if fourcc_str == "vp09" {
                FOURCC_VP9
            } else {
                FOURCC_VP8
            };
            fmt.change(EsCategory::Video, codec);
            if elements.len() > 1 {
                if let Some(profile) = parse_hex_prefix(elements[0], elements[0].len()) {
                    fmt.i_profile = profile;
                }
                if let Some(level) = parse_hex_prefix(elements[1], elements[1].len()) {
                    fmt.i_level = level;
                }
            }
        }
        "vvc1" | "vvi1" => {
            fmt.change(EsCategory::Video, FOURCC_VVC);
            if let Some(first) = elements.first() {
                if let Some(profile) = parse_hex_prefix(first, first.len()) {
                    fmt.i_profile = profile;
                }
            }
        }
        "AVC1" | "AVCB" | "H264" => {
            fmt.change(EsCategory::Video, FOURCC_AVC1);
        }
        "WVC1" => {
            fmt.change(EsCategory::Video, FOURCC_VC1);
        }

        // Audio codecs
        "mp4a" => {
            fmt.change(EsCategory::Audio, FOURCC_MP4A);
            parse_mpeg4_elements(&mut fmt, &elements);
        }
        "dtsh" => fmt.change(EsCategory::Audio, FOURCC_DTSH),
        "ac-3" => fmt.change(EsCategory::Audio, FOURCC_A52),
        "ec-3" => fmt.change(EsCategory::Audio, FOURCC_EAC3),
        "ac-4" => fmt.change(EsCategory::Audio, FOURCC_AC4),
        "opus" => fmt.change(EsCategory::Audio, FOURCC_OPUS),
        "AACL" => {
            fmt.change(EsCategory::Audio, FOURCC_MP4A);
            fmt.i_profile = AAC_PROFILE_LC;
        }
        "WMAP" => {
            fmt.change(EsCategory::Audio, FOURCC_WMAP);
        }

        // Subtitles
        "stpp" | "TTML" => {
            fmt.change(EsCategory::Spu, FOURCC_TTML);
        }
        "wvtt" => {
            fmt.change(EsCategory::Spu, FOURCC_WEBVTT);
        }

        _ => {}
    }

    fmt
}

/// Codec and elementary stream format description (`adaptive::playlist::CodecDescription`).
///
/// Mirrors `modules/demux/adaptive/playlist/CodecDescription.hpp` and its
/// implementation in `CodecDescription.cpp`.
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
    /// Creates an uninitialized `CodecDescription` (`UNKNOWN_ES`, codec `0`).
    pub fn new() -> Self {
        Self {
            fmt: EsFormat::init(EsCategory::Unknown, VlcFourcc(0)),
        }
    }

    /// Creates a `CodecDescription` initialized from an RFC 6381 / manifest codec string.
    pub fn from_codec(codec: &str) -> Self {
        Self {
            fmt: parse_codec_string(codec),
        }
    }

    /// Returns a reference to the underlying `EsFormat` (`CodecDescription::getFmt()`).
    pub fn get_fmt(&self) -> &EsFormat {
        &self.fmt
    }

    /// Sets visible video dimensions when category is [`EsCategory::Video`] and both are non-zero.
    pub fn set_dimensions(&mut self, w: u32, h: u32) {
        if self.fmt.i_cat != EsCategory::Video || w == 0 || h == 0 {
            return;
        }
        self.fmt.video.i_visible_width = w;
        self.fmt.video.i_visible_height = h;
    }

    /// Sets the human-readable stream description (`CodecDescription::setDescription`).
    pub fn set_description(&mut self, description: impl Into<String>) {
        self.fmt.psz_description = Some(description.into());
    }

    /// Sets the stream language tag (`CodecDescription::setLanguage`).
    pub fn set_language(&mut self, language: impl Into<String>) {
        self.fmt.psz_language = Some(language.into());
    }

    /// Sets the pixel sample aspect ratio when category is [`EsCategory::Video`] and `r` is valid.
    pub fn set_aspect_ratio(&mut self, r: AspectRatio) {
        if self.fmt.i_cat != EsCategory::Video || !r.is_valid() {
            return;
        }
        self.fmt.video.i_sar_num = r.num();
        self.fmt.video.i_sar_den = r.den();
    }

    /// Sets the video frame rate when category is [`EsCategory::Video`] and `r` is valid.
    pub fn set_frame_rate(&mut self, r: Rate) {
        if self.fmt.i_cat != EsCategory::Video || !r.is_valid() {
            return;
        }
        self.fmt.video.i_frame_rate = r.num();
        self.fmt.video.i_frame_rate_base = r.den();
    }

    /// Sets the audio sample rate when category is [`EsCategory::Audio`] and `r` is valid.
    pub fn set_sample_rate(&mut self, r: Rate) {
        if self.fmt.i_cat != EsCategory::Audio || !r.is_valid() {
            return;
        }
        self.fmt.audio.i_rate = r.num();
    }

    /// Sets the audio channel count (`CodecDescription::setChannelsCount`).
    pub fn set_channels_count(&mut self, c: u32) {
        self.fmt.audio.i_channels = c;
    }
}

impl From<&str> for CodecDescription {
    fn from(codec: &str) -> Self {
        Self::from_codec(codec)
    }
}

impl From<String> for CodecDescription {
    fn from(codec: String) -> Self {
        Self::from_codec(&codec)
    }
}

/// Non-copyable owning list of [`CodecDescription`] items (`adaptive::playlist::CodecDescriptionList`).
///
/// Matches the upstream `std::list<CodecDescription *>` subclass whose copy
/// constructor and copy assignment operator are deleted and whose destructor
/// frees all owned entries.
#[derive(Debug, Default)]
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

    /// Appends a [`CodecDescription`] to the back of the list.
    pub fn push_back(&mut self, desc: CodecDescription) {
        self.items.push_back(desc);
    }

    /// Prepends a [`CodecDescription`] to the front of the list.
    pub fn push_front(&mut self, desc: CodecDescription) {
        self.items.push_front(desc);
    }

    /// Removes and returns the first [`CodecDescription`], if any.
    pub fn pop_front(&mut self) -> Option<CodecDescription> {
        self.items.pop_front()
    }

    /// Removes and returns the last [`CodecDescription`], if any.
    pub fn pop_back(&mut self) -> Option<CodecDescription> {
        self.items.pop_back()
    }

    /// Returns a reference to the first [`CodecDescription`], if any.
    pub fn front(&self) -> Option<&CodecDescription> {
        self.items.front()
    }

    /// Returns a reference to the last [`CodecDescription`], if any.
    pub fn back(&self) -> Option<&CodecDescription> {
        self.items.back()
    }

    /// Returns the number of entries in the list.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the list contains no entries.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Clears all entries from the list.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Returns an iterator over shared references to the entries.
    pub fn iter(&self) -> std::collections::vec_deque::Iter<'_, CodecDescription> {
        self.items.iter()
    }

    /// Returns an iterator over mutable references to the entries.
    pub fn iter_mut(&mut self) -> std::collections::vec_deque::IterMut<'_, CodecDescription> {
        self.items.iter_mut()
    }
}

impl IntoIterator for CodecDescriptionList {
    type Item = CodecDescription;
    type IntoIter = std::collections::vec_deque::IntoIter<CodecDescription>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'a> IntoIterator for &'a CodecDescriptionList {
    type Item = &'a CodecDescription;
    type IntoIter = std::collections::vec_deque::Iter<'a, CodecDescription>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<'a> IntoIterator for &'a mut CodecDescriptionList {
    type Item = &'a mut CodecDescription;
    type IntoIter = std::collections::vec_deque::IterMut<'a, CodecDescription>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter_mut()
    }
}

impl fmt::Display for CodecDescription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CodecDescription(cat={:?}, codec={}, profile={}, level={})",
            self.fmt.i_cat, self.fmt.i_codec, self.fmt.i_profile, self.fmt.i_level
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_description_and_category_guards() {
        let mut desc = CodecDescription::new();
        assert_eq!(desc.get_fmt().i_cat, EsCategory::Unknown);
        assert_eq!(desc.get_fmt().i_codec, VlcFourcc(0));

        // Video and audio setters must ignore updates when category mismatches.
        desc.set_dimensions(1920, 1080);
        desc.set_aspect_ratio(AspectRatio::new(16, 9));
        desc.set_frame_rate(Rate::new(60, 1));
        desc.set_sample_rate(Rate::new(48_000, 1));
        assert_eq!(desc.get_fmt().video.i_visible_width, 0);
        assert_eq!(desc.get_fmt().video.i_sar_num, 0);
        assert_eq!(desc.get_fmt().video.i_frame_rate, 0);
        assert_eq!(desc.get_fmt().audio.i_rate, 0);

        // Language, description, and channel count still apply as in upstream C++.
        desc.set_language("en");
        desc.set_description("Main stream");
        desc.set_channels_count(2);
        assert_eq!(desc.get_fmt().psz_language.as_deref(), Some("en"));
        assert_eq!(desc.get_fmt().psz_description.as_deref(), Some("Main stream"));
        assert_eq!(desc.get_fmt().audio.i_channels, 2);
    }

    #[test]
    fn video_codec_parsing_and_property_setters() {
        let mut desc = CodecDescription::from_codec("avc1.640028");
        assert_eq!(desc.get_fmt().i_cat, EsCategory::Video);
        assert_eq!(desc.get_fmt().i_codec, FOURCC_AVC1);
        assert_eq!(desc.get_fmt().i_profile, 0x64);
        assert_eq!(desc.get_fmt().i_level, 0x28);

        desc.set_dimensions(1920, 1080);
        desc.set_aspect_ratio(AspectRatio::new(1, 1));
        desc.set_frame_rate(Rate::new(24_000, 1001));
        assert_eq!(desc.get_fmt().video.i_visible_width, 1920);
        assert_eq!(desc.get_fmt().video.i_visible_height, 1080);
        assert_eq!(desc.get_fmt().video.i_sar_num, 1);
        assert_eq!(desc.get_fmt().video.i_sar_den, 1);
        assert_eq!(desc.get_fmt().video.i_frame_rate, 24_000);
        assert_eq!(desc.get_fmt().video.i_frame_rate_base, 1001);

        // Invalid (zero) dimensions, aspect ratio, or rate must be ignored.
        desc.set_dimensions(0, 720);
        desc.set_aspect_ratio(AspectRatio::new(0, 1));
        desc.set_frame_rate(Rate::new(30, 0));
        assert_eq!(desc.get_fmt().video.i_visible_width, 1920);
        assert_eq!(desc.get_fmt().video.i_sar_num, 1);
        assert_eq!(desc.get_fmt().video.i_frame_rate, 24_000);
    }

    #[test]
    fn audio_and_subtitle_codec_parsing() {
        let mut aac = CodecDescription::from_codec("mp4a.40.2");
        assert_eq!(aac.get_fmt().i_cat, EsCategory::Audio);
        assert_eq!(aac.get_fmt().i_codec, FOURCC_MP4A);
        assert_eq!(aac.get_fmt().i_profile, 2);

        aac.set_sample_rate(Rate::new(48_000, 1));
        aac.set_channels_count(6);
        assert_eq!(aac.get_fmt().audio.i_rate, 48_000);
        assert_eq!(aac.get_fmt().audio.i_channels, 6);

        let eac3 = CodecDescription::from_codec("ec-3");
        assert_eq!(eac3.get_fmt().i_cat, EsCategory::Audio);
        assert_eq!(eac3.get_fmt().i_codec, FOURCC_EAC3);

        let ttml = CodecDescription::from_codec("stpp");
        assert_eq!(ttml.get_fmt().i_cat, EsCategory::Spu);
        assert_eq!(ttml.get_fmt().i_codec, FOURCC_TTML);
    }

    #[test]
    fn codec_description_list_operations() {
        let mut list = CodecDescriptionList::new();
        assert!(list.is_empty());
        assert_eq!(list.len(), 0);

        list.push_back(CodecDescription::from_codec("avc1.4D401F"));
        list.push_back(CodecDescription::from_codec("mp4a.40.2"));
        list.push_front(CodecDescription::from_codec("wvtt"));

        assert_eq!(list.len(), 3);
        assert_eq!(list.front().unwrap().get_fmt().i_codec, FOURCC_WEBVTT);
        assert_eq!(list.back().unwrap().get_fmt().i_codec, FOURCC_MP4A);

        let first = list.pop_front().unwrap();
        assert_eq!(first.get_fmt().i_cat, EsCategory::Spu);
        assert_eq!(list.len(), 2);

        list.clear();
        assert!(list.is_empty());
    }
}
