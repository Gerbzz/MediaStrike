//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/playlist/Parser.cpp`
//! (`hls::playlist::M3U8Parser`).
//!
//! Upstream provenance:
//! - Source file: `modules/demux/hls/playlist/Parser.cpp` (with supporting tag,
//!   attribute, timescale, UTC conversion, and codec namespace semantics from
//!   `Tags.hpp`/`Tags.cpp`, `Conversions.cpp`, `FormatNamespace.cpp`, and `Helper.cpp`).
//! - Copyright © 2015 - VideoLAN and VLC Authors.
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::{HashMap, VecDeque};
use std::io::BufRead;

use crate::prelude::*;

/// Converts floating-point seconds to `VlcTick`, matching VLC's `vlc_tick_from_sec(double)`.
#[inline]
fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    if !sec.is_finite() {
        return 0;
    }
    (sec * CLOCK_FREQ as f64) as VlcTick
}

/// Converts fractional samples (`num / den` seconds) to `VlcTick`,
/// matching VLC's `vlc_tick_from_samples(num, den)`.
#[inline]
fn vlc_tick_from_samples(num: i64, den: i64) -> VlcTick {
    if den <= 0 {
        return 0;
    }
    ((num as i128 * CLOCK_FREQ as i128) / den as i128) as VlcTick
}

/// Reduces `num / den` into a `VlcRational`, matching VLC's `vlc_ureduce`.
///
/// When `max_val == 0`, reduces by GCD without clamping; otherwise clamps the
/// numerator/denominator via continued-fraction convergents.
pub fn vlc_ureduce(num: u64, den: u64, max_val: u64) -> VlcRational {
    if den == 0 {
        return VlcRational::new(0, 0);
    }
    if num == 0 {
        return VlcRational::new(0, 1);
    }

    let g = gcd_u64(num, den);
    let mut n = num / g;
    let mut d = den / g;

    if max_val > 0 && (n > max_val || d > max_val) {
        let mut a0_n = 0u64;
        let mut a0_d = 1u64;
        let mut a1_n = 1u64;
        let mut a1_d = 0u64;
        let mut rem_n = n;
        let mut rem_d = d;

        while rem_d != 0 {
            let q = rem_n / rem_d;
            let next_n = a0_n.saturating_add(q.saturating_mul(a1_n));
            let next_d = a0_d.saturating_add(q.saturating_mul(a1_d));
            if next_n > max_val || next_d > max_val {
                break;
            }
            a0_n = a1_n;
            a0_d = a1_d;
            a1_n = next_n;
            a1_d = next_d;
            let r = rem_n % rem_d;
            rem_n = rem_d;
            rem_d = r;
        }
        n = a1_n;
        d = a1_d;
    }

    VlcRational::new(
        u32::try_from(n).unwrap_or(u32::MAX),
        u32::try_from(d).unwrap_or(u32::MAX),
    )
}

#[inline]
fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Timescale converter matching `adaptive::playlist::Timescale`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Timescale {
    pub scale: u64,
}

impl Default for Timescale {
    fn default() -> Self {
        Self {
            scale: CLOCK_FREQ as u64,
        }
    }
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    /// Converts a `VlcTick` (in `CLOCK_FREQ` units) to scaled units.
    pub fn to_scaled(self, time: VlcTick) -> VlcTick {
        if self.scale == CLOCK_FREQ as u64 {
            return time;
        }
        ((time as i128 * self.scale as i128) / CLOCK_FREQ as i128) as VlcTick
    }

    /// Converts scaled units back to `VlcTick` (`CLOCK_FREQ` units).
    pub fn to_time(self, scaled: VlcTick) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        if self.scale == CLOCK_FREQ as u64 {
            return scaled;
        }
        ((scaled as i128 * CLOCK_FREQ as i128) / self.scale as i128) as VlcTick
    }
}

/// URL/path helper routines mirroring `adaptive::Helper`.
pub mod helper {
    /// Returns the directory portion before the last `'/'`, or the input if none.
    pub fn get_directory_path(path: &str) -> String {
        match path.rfind('/') {
            Some(pos) => path[..pos].to_string(),
            None => path.to_string(),
        }
    }

    /// Splits `s` on every occurrence of `delim` (preserving empty segments).
    pub fn tokenize(s: &str, delim: char) -> Vec<String> {
        s.split(delim).map(str::to_string).collect()
    }

    /// Unescapes backslash-escaped characters (`\x` -> `x`).
    pub fn unescape(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                if let Some(escaped) = chars.next() {
                    out.push(escaped);
                } else {
                    break;
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    /// Returns true if a URL already starts with an RFC 3986 scheme (`scheme://` or `scheme:`).
    pub fn url_has_scheme(url: &str) -> bool {
        let bytes = url.as_bytes();
        let Some((&first, rest)) = bytes.split_first() else {
            return false;
        };
        if !first.is_ascii_alphabetic() {
            return false;
        }
        for &b in rest {
            if b == b':' {
                return true;
            }
            if !(b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.') {
                return false;
            }
        }
        false
    }
}

/// Parses an ISO-8601 / RFC 3339 UTC timestamp string (e.g. `2020-01-02T03:04:05.500Z`
/// or `2020-01-02T03:04:05+02:00`) into microseconds since the Unix epoch,
/// matching `UTCTime` in `adaptive/tools/Conversions.cpp`.
pub fn parse_utc_time(input: &str) -> VlcTick {
    let s = input.trim();
    if s.is_empty() {
        return 0;
    }

    let (date_part, rest) = match s.find('T') {
        Some(idx) => (&s[..idx], Some(&s[idx + 1..])),
        None => (s, None),
    };

    let mut date_nums = [0i64; 3];
    let mut date_iter = date_part.split('-');
    for slot in &mut date_nums {
        let Some(tok) = date_iter.next() else {
            return 0;
        };
        let Ok(val) = tok.parse::<i64>() else {
            return 0;
        };
        *slot = val;
    }

    let (year, month, day) = (date_nums[0], date_nums[1], date_nums[2]);
    let mut hour = 0i64;
    let mut minute = 0i64;
    let mut second = 0i64;
    let mut frac_num = 0i64;
    let mut frac_den = 1i64;
    let mut tz_minutes = 0i64;

    if let Some(time_and_tz) = rest {
        let bytes = time_and_tz.as_bytes();
        let mut pos = 0usize;

        // Parse HH:MM:SS
        let parse_two = |b: &[u8], idx: &mut usize| -> Option<i64> {
            let start = *idx;
            while *idx < b.len() && b[*idx].is_ascii_digit() {
                *idx += 1;
            }
            if *idx == start {
                return None;
            }
            std::str::from_utf8(&b[start..*idx]).ok()?.parse::<i64>().ok()
        };

        hour = match parse_two(bytes, &mut pos) {
            Some(v) => v,
            None => return 0,
        };
        if pos < bytes.len() && bytes[pos] == b':' {
            pos += 1;
            minute = match parse_two(bytes, &mut pos) {
                Some(v) => v,
                None => return 0,
            };
        }
        if pos < bytes.len() && bytes[pos] == b':' {
            pos += 1;
            second = match parse_two(bytes, &mut pos) {
                Some(v) => v,
                None => return 0,
            };
        }

        // Optional fractional seconds
        if pos < bytes.len() && bytes[pos] == b'.' {
            pos += 1;
            while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                if frac_den <= 1_000_000_000 {
                    frac_num = frac_num * 10 + (bytes[pos] - b'0') as i64;
                    frac_den *= 10;
                }
                pos += 1;
            }
        }

        // Optional timezone: 'Z', '+HH:MM', '+HHMM', '-HH:MM', '-HHMM', '+HH'
        if pos < bytes.len() {
            if bytes[pos] == b'Z' || bytes[pos] == b'z' {
                // UTC
            } else if bytes[pos] == b'+' || bytes[pos] == b'-' {
                let sign = if bytes[pos] == b'+' { 1i64 } else { -1i64 };
                let tz_str = &time_and_tz[pos + 1..];
                let tz_tok = tz_str.split_whitespace().next().unwrap_or("");
                if tz_tok.len() >= 4 {
                    let Ok(hh) = tz_tok[..2].parse::<i64>() else {
                        return 0;
                    };
                    let mm_str = if tz_tok.len() >= 5 && tz_tok.as_bytes()[2] == b':' {
                        &tz_tok[3..5]
                    } else {
                        &tz_tok[2..4]
                    };
                    let Ok(mm) = mm_str.parse::<i64>() else {
                        return 0;
                    };
                    tz_minutes = sign * (hh * 60 + mm);
                } else if !tz_tok.is_empty() {
                    let Ok(hh) = tz_tok.parse::<i64>() else {
                        return 0;
                    };
                    tz_minutes = sign * hh * 60;
                }
            }
        }
    }

    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + hour * 3_600 + minute * 60 + second + tz_minutes * -60;
    let ms = secs.saturating_mul(1_000);
    let mut tick = vlc_tick_from_ms(ms);
    if frac_den > 1 {
        tick = tick.saturating_add(vlc_tick_from_samples(frac_num, frac_den));
    }
    tick
}

/// Converts Gregorian `(year, month 1..=12, day 1..=31)` to days since 1970-01-01
/// (Howard Hinnant's civil-date algorithm, equivalent to UTC `timegm`).
#[inline]
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Classifies an RFC 6381 / MP4RA / Microsoft codec string into an `EsCategory`,
/// matching `adaptive::FormatNamespace` in `FormatNamespace.cpp`.
pub fn format_namespace_category(codec: &str) -> EsCategory {
    let mut tokens = codec.split('.');
    let Some(fourcc) = tokens.next() else {
        return EsCategory::Unknown;
    };
    if fourcc.len() != 4 {
        return EsCategory::Unknown;
    }

    match fourcc {
        // VIDEO
        "mp4v" | "avc1" | "avc2" | "avc3" | "avc4" | "svc1" | "mvc1" | "mvc2" | "hev1"
        | "hev2" | "hevc" | "hvc1" | "hvc2" | "hvt1" | "lhv1" | "lhe1" | "dvhe" | "av01"
        | "avs1" | "avs2" | "avs3" | "vp09" | "vp08" | "vvc1" | "vvi1" | "AVC1" | "AVCB"
        | "H264" | "WVC1" => EsCategory::Video,

        // AUDIO
        "mp4a" | "dtsh" | "ac-3" | "ec-3" | "ac-4" | "opus" | "AACL" | "WMAP" => {
            EsCategory::Audio
        }

        // SUBTITLES
        "stpp" | "TTML" | "wvtt" => EsCategory::Spu,

        _ => EsCategory::Unknown,
    }
}

/// Parsed HLS tag attribute (`hls::playlist::Attribute`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub value: String,
}

impl Attribute {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }

    /// Parses leading unsigned decimal integer, returning `0` on failure.
    pub fn decimal(&self) -> u64 {
        let s = self.value.trim_start();
        let end = s
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(s.len());
        if end == 0 {
            return 0;
        }
        s[..end].parse::<u64>().unwrap_or(0)
    }

    /// Parses leading floating-point value in the C locale, returning `0.0` on failure.
    pub fn floating_point(&self) -> f64 {
        let s = self.value.trim_start();
        if s.is_empty() {
            return 0.0;
        }
        // Match istream >> double prefix behavior
        let mut end = 0usize;
        let bytes = s.as_bytes();
        if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
            end += 1;
        }
        let mut has_digit = false;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            has_digit = true;
            end += 1;
        }
        if end < bytes.len() && bytes[end] == b'.' {
            end += 1;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                has_digit = true;
                end += 1;
            }
        }
        if has_digit && end < bytes.len() && (bytes[end] == b'e' || bytes[end] == b'E') {
            let exp_start = end;
            end += 1;
            if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
                end += 1;
            }
            let mut exp_digits = false;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                exp_digits = true;
                end += 1;
            }
            if !exp_digits {
                end = exp_start;
            }
        }
        if !has_digit {
            return 0.0;
        }
        s[..end].parse::<f64>().unwrap_or(0.0)
    }

    /// Strips surrounding quotes if present and unescapes backslash sequences.
    pub fn quoted_string(&self) -> String {
        if !self.value.starts_with('"') {
            return self.value.clone();
        }
        if self.value.len() < 2 {
            return String::new();
        }
        let inner = &self.value[1..self.value.len() - 1];
        helper::unescape(inner)
    }

    /// Returns a copy with `quoted_string()` applied to `value`.
    pub fn unescape_quotes(&self) -> Self {
        Self::new(self.name.clone(), self.quoted_string())
    }

    /// Decodes `0x...` / `0X...` hexadecimal byte sequence.
    pub fn hex_sequence(&self) -> Vec<u8> {
        let mut ret = Vec::new();
        if self.value.len() > 2
            && (self.value.starts_with("0x") || self.value.starts_with("0X"))
        {
            let hex = &self.value.as_bytes()[2..];
            let mut i = 0;
            while i + 2 <= hex.len() {
                if let Ok(pair) = std::str::from_utf8(&hex[i..i + 2])
                    && let Ok(byte) = u8::from_str_radix(pair, 16)
                {
                    ret.push(byte);
                }
                i += 2;
            }
        }
        ret
    }

    /// Parses `<length>[@<offset>]` byte range, matching `Attribute::getByteRange`.
    pub fn byte_range(&self) -> Option<(Option<usize>, usize)> {
        let s = self.value.trim_start();
        let len_end = s
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(s.len());
        if len_end == 0 {
            return None;
        }
        let length = s[..len_end].parse::<usize>().ok()?;
        let rest = &s[len_end..];
        let offset = if let Some(after_at) = rest.strip_prefix('@') {
            let off_end = after_at
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(after_at.len());
            if off_end == 0 {
                return None;
            }
            Some(after_at[..off_end].parse::<usize>().ok()?)
        } else {
            None
        };
        Some((offset, length))
    }

    /// Parses `<width>x<height>`, returning `(0, 0)` on invalid components.
    pub fn resolution(&self) -> (i32, i32) {
        let s = self.value.trim_start();
        let Some(x_pos) = s.find('x') else {
            let w = s.parse::<i32>().unwrap_or(0);
            return (w, 0);
        };
        let w = s[..x_pos].parse::<i32>().unwrap_or(0);
        let h_part = &s[x_pos + 1..];
        let h_end = h_part
            .find(|c: char| !c.is_ascii_digit() && c != '-')
            .unwrap_or(h_part.len());
        let h = h_part[..h_end].parse::<i32>().unwrap_or(0);
        (w, h)
    }
}

/// Tag variant discriminant matching `Tag`, `SingleValueTag`, `AttributesTag`, and `ValuesListTag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TagType {
    // Simple Tag
    ExtXDiscontinuity,
    ExtXEndList,
    ExtXIFramesOnly,

    // SingleValueTag
    Uri,
    ExtXVersion,
    ExtXByteRange,
    ExtXProgramDateTime,
    ExtXTargetDuration,
    ExtXMediaSequence,
    ExtXDiscontinuitySequence,
    ExtXPlaylistType,

    // AttributesTag
    ExtXKey,
    ExtXMap,
    ExtXMedia,
    ExtXStart,
    ExtXStreamInf,
    ExtXSessionKey,

    // ValuesListTag
    ExtInf,
}

/// Parsed M3U8 tag entry (`Tag`, `SingleValueTag`, `AttributesTag`, or `ValuesListTag`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HlsTag {
    Simple(TagType),
    SingleValue {
        tag_type: TagType,
        value: Attribute,
    },
    Attributes {
        tag_type: TagType,
        attributes: Vec<Attribute>,
    },
}

impl HlsTag {
    pub fn get_type(&self) -> TagType {
        match self {
            Self::Simple(t) => *t,
            Self::SingleValue { tag_type, .. } => *tag_type,
            Self::Attributes { tag_type, .. } => *tag_type,
        }
    }

    pub fn single_value(&self) -> Option<&Attribute> {
        match self {
            Self::SingleValue { value, .. } => Some(value),
            _ => None,
        }
    }

    pub fn get_attribute_by_name(&self, name: &str) -> Option<&Attribute> {
        match self {
            Self::Attributes { attributes, .. } => attributes.iter().find(|a| a.name == name),
            _ => None,
        }
    }

    pub fn add_attribute(&mut self, attr: Attribute) {
        if let Self::Attributes { attributes, .. } = self {
            attributes.push(attr);
        }
    }

    pub fn new_attributes_tag(tag_type: TagType, raw: &str) -> Self {
        let attributes = if tag_type == TagType::ExtInf {
            parse_values_list_attributes(raw)
        } else {
            parse_key_value_attributes(raw)
        };
        Self::Attributes {
            tag_type,
            attributes,
        }
    }
}

/// Parses `KEY=VALUE,KEY2="VALUE2"` attribute lists, matching `AttributesTag::parseAttributes`.
fn parse_key_value_attributes(field: &str) -> Vec<Attribute> {
    let mut attributes = Vec::new();
    let bytes = field.as_bytes();
    let mut pos = 0usize;

    while pos < bytes.len() {
        let mut attr_name = String::new();
        while pos < bytes.len() {
            let c = bytes[pos] as char;
            pos += 1;
            if c.is_ascii_uppercase() || c == '-' {
                attr_name.push(c);
            } else if c == '=' {
                break;
            }
        }

        let mut attr_value = String::new();
        let mut b_quoted = false;
        while pos < bytes.len() {
            let c = bytes[pos] as char;
            if c == '\\' && b_quoted {
                pos += 1;
                if pos < bytes.len() {
                    attr_value.push(bytes[pos] as char);
                    pos += 1;
                }
                continue;
            } else if c == ',' && !b_quoted {
                pos += 1;
                break;
            } else if c == '"' {
                b_quoted = !b_quoted;
                attr_value.push(c);
                pos += 1;
                if !b_quoted {
                    break;
                }
                continue;
            } else if !b_quoted && (c < '-' || c > 'z') {
                pos += 1;
                continue;
            }
            attr_value.push(c);
            pos += 1;
        }

        if !attr_name.is_empty() {
            attributes.push(Attribute::new(attr_name, attr_value));
        }
    }

    attributes
}

/// Parses `#EXTINF:<duration>,[title]` matching `ValuesListTag::parseAttributes`.
fn parse_values_list_attributes(field: &str) -> Vec<Attribute> {
    if let Some(pos) = field.find(',') {
        vec![
            Attribute::new("DURATION", &field[..pos]),
            Attribute::new("TITLE", &field[pos..]),
        ]
    } else {
        vec![Attribute::new("DURATION", field)]
    }
}

/// Creates a typed `HlsTag` from an `#EXT...` tag name (without `#`) or `""` for a URI line,
/// matching `TagFactory::createTagByName` in `Tags.cpp`.
pub fn create_tag_by_name(name: &str, value: &str) -> Option<HlsTag> {
    let tag_type = match name {
        "EXT-X-BYTERANGE" => TagType::ExtXByteRange,
        "EXT-X-DISCONTINUITY" => TagType::ExtXDiscontinuity,
        "EXT-X-KEY" => TagType::ExtXKey,
        "EXT-X-MAP" => TagType::ExtXMap,
        "EXT-X-PROGRAM-DATE-TIME" => TagType::ExtXProgramDateTime,
        "EXT-X-TARGETDURATION" => TagType::ExtXTargetDuration,
        "EXT-X-MEDIA-SEQUENCE" => TagType::ExtXMediaSequence,
        "EXT-X-DISCONTINUITY-SEQUENCE" => TagType::ExtXDiscontinuitySequence,
        "EXT-X-ENDLIST" => TagType::ExtXEndList,
        "EXT-X-PLAYLIST-TYPE" => TagType::ExtXPlaylistType,
        "EXT-X-I-FRAMES-ONLY" => TagType::ExtXIFramesOnly,
        "EXT-X-MEDIA" => TagType::ExtXMedia,
        "EXT-X-START" => TagType::ExtXStart,
        "EXT-X-STREAM-INF" => TagType::ExtXStreamInf,
        "EXT-X-SESSION-KEY" => TagType::ExtXSessionKey,
        "EXTINF" => TagType::ExtInf,
        "" => TagType::Uri,
        _ => return None,
    };

    Some(match tag_type {
        TagType::ExtXDiscontinuity | TagType::ExtXEndList | TagType::ExtXIFramesOnly => {
            HlsTag::Simple(tag_type)
        }
        TagType::Uri
        | TagType::ExtXVersion
        | TagType::ExtXByteRange
        | TagType::ExtXProgramDateTime
        | TagType::ExtXTargetDuration
        | TagType::ExtXMediaSequence
        | TagType::ExtXDiscontinuitySequence
        | TagType::ExtXPlaylistType => HlsTag::SingleValue {
            tag_type,
            value: Attribute::new("", value),
        },
        TagType::ExtInf => HlsTag::new_attributes_tag(tag_type, value),
        TagType::ExtXKey
        | TagType::ExtXSessionKey
        | TagType::ExtXMap
        | TagType::ExtXMedia
        | TagType::ExtXStart
        | TagType::ExtXStreamInf => HlsTag::new_attributes_tag(tag_type, value),
    })
}

/// Segment encryption method (`adaptive::encryption::CommonEncryption::Method`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum EncryptionMethod {
    #[default]
    None,
    Aes128,
}

/// Segment encryption parameters (`adaptive::encryption::CommonEncryption`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommonEncryption {
    pub method: EncryptionMethod,
    pub uri: String,
    pub iv: Vec<u8>,
}

/// Adaptation set role (`adaptive::playlist::Role::Value`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Role {
    Main,
    Alternate,
    Supplementary,
    Subtitle,
}

/// Stream format classification (`adaptive::StreamFormat::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum StreamFormat {
    #[default]
    Unknown,
    Unsupported,
}

/// Initialization segment (`adaptive::playlist::InitSegment`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitSegment {
    pub source_url: String,
    pub byte_range: Option<(usize, usize)>,
}

/// Media segment (`hls::playlist::HLSSegment`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsSegment {
    pub sequence_number: u64,
    pub source_url: String,
    pub duration: VlcTick,
    pub start_time: VlcTick,
    pub display_time: VlcTick,
    pub byte_range: Option<(usize, usize)>,
    pub discontinuity_sequence_number: u64,
    pub discontinuity: bool,
    pub encryption: Option<CommonEncryption>,
}

impl HlsSegment {
    pub fn new(sequence_number: u64) -> Self {
        Self {
            sequence_number,
            source_url: String::new(),
            duration: 0,
            start_time: 0,
            display_time: VLC_TICK_INVALID,
            byte_range: None,
            discontinuity_sequence_number: 0,
            discontinuity: false,
            encryption: None,
        }
    }
}

/// List of segments for a representation (`adaptive::playlist::SegmentList`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentList {
    pub relative_timestamps: bool,
    pub initialisation_segment: Option<InitSegment>,
    pub segments: Vec<HlsSegment>,
}

impl SegmentList {
    pub fn new(relative_timestamps: bool) -> Self {
        Self {
            relative_timestamps,
            initialisation_segment: None,
            segments: Vec::new(),
        }
    }
}

/// HLS representation (`hls::playlist::HLSRepresentation`).
#[derive(Debug, Clone, PartialEq)]
pub struct HlsRepresentation {
    pub id: String,
    pub playlist_url: String,
    pub base_url: Option<String>,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
    pub frame_rate: VlcRational,
    pub channels: u32,
    pub codecs: Vec<String>,
    pub stream_format: StreamFormat,
    pub target_duration: u64,
    pub timescale: Timescale,
    pub b_loaded: bool,
    pub b_live: bool,
    pub segment_list: Option<SegmentList>,
    pub next_update_sequence: Option<u64>,
    pub update_immediate: bool,
}

impl HlsRepresentation {
    pub fn new() -> Self {
        Self {
            id: String::new(),
            playlist_url: String::new(),
            base_url: None,
            bandwidth: 0,
            width: 0,
            height: 0,
            frame_rate: VlcRational::default(),
            channels: 0,
            codecs: Vec::new(),
            stream_format: StreamFormat::Unknown,
            target_duration: 0,
            timescale: Timescale::default(),
            b_loaded: false,
            b_live: false,
            segment_list: None,
            next_update_sequence: None,
            update_immediate: false,
        }
    }

    pub fn is_live(&self) -> bool {
        self.b_live
    }

    pub fn schedule_next_update(&mut self, seq: u64, immediate: bool) {
        self.next_update_sequence = Some(seq);
        self.update_immediate = immediate;
    }
}

impl Default for HlsRepresentation {
    fn default() -> Self {
        Self::new()
    }
}

/// Adaptation set (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BaseAdaptationSet {
    pub id: Option<String>,
    pub role: Option<Role>,
    pub lang: Option<String>,
    pub description: String,
    pub representations: Vec<HlsRepresentation>,
}

impl BaseAdaptationSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_representation(&mut self, rep: HlsRepresentation) {
        self.representations.push(rep);
    }
}

/// Period container (`adaptive::playlist::BasePeriod`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BasePeriod {
    pub adaptation_sets: Vec<BaseAdaptationSet>,
}

impl BasePeriod {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_adaptation_set(&mut self, set: BaseAdaptationSet) {
        self.adaptation_sets.push(set);
    }
}

/// Parsed M3U8 playlist (`hls::playlist::M3U8`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct M3u8Playlist {
    pub playlist_url: String,
    pub periods: Vec<BasePeriod>,
    pub duration: VlcTick,
    pub presentation_start_offset: VlcTick,
}

impl M3u8Playlist {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_live(&self) -> bool {
        self.periods.iter().any(|p| {
            p.adaptation_sets
                .iter()
                .any(|s| s.representations.iter().any(HlsRepresentation::is_live))
        })
    }
}

/// Resource callback abstraction corresponding to `adaptive::SharedResources`
/// (HTTP playlist retrieval and keyring session-key preloading).
pub trait PlaylistResourceProvider {
    /// Fetches a sub-playlist body by URL (for `append_segments_from_playlist_uri`).
    fn retrieve_playlist(&self, url: &str) -> Option<Vec<u8>>;
    /// Preloads an encryption key into the keyring (for `EXT-X-SESSION-KEY`).
    fn preload_key(&mut self, _uri: &str) {}
}

/// Default no-op resource provider when no network/keyring backend is attached.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullResourceProvider;

impl PlaylistResourceProvider for NullResourceProvider {
    fn retrieve_playlist(&self, _url: &str) -> Option<Vec<u8>> {
        None
    }
}

fn get_tags_from_list(list: &[HlsTag], tag_type: TagType) -> Vec<&HlsTag> {
    list.iter().filter(|t| t.get_type() == tag_type).collect()
}

fn get_tag_from_list(list: &[HlsTag], tag_type: TagType) -> Option<&HlsTag> {
    list.iter().find(|t| t.get_type() == tag_type)
}

/// Parses `#EXT-X-KEY` or `#EXT-X-SESSION-KEY` into `CommonEncryption`,
/// matching `parseEncryption` in `Parser.cpp`.
pub fn parse_encryption(
    keytag: &HlsTag,
    playlist_url: &str,
    encryption: &mut CommonEncryption,
) -> bool {
    let method_ok = keytag
        .get_attribute_by_name("METHOD")
        .is_some_and(|a| a.value == "AES-128");
    let uri_attr = keytag.get_attribute_by_name("URI");

    if method_ok && let Some(uri_attr) = uri_attr {
        encryption.method = EncryptionMethod::Aes128;
        let mut key_url = uri_attr.quoted_string();
        if !helper::url_has_scheme(&key_url) {
            let mut base = helper::get_directory_path(playlist_url);
            base.push('/');
            base.push_str(&key_url);
            key_url = base;
        }
        encryption.uri = key_url;

        if let Some(iv_attr) = keytag.get_attribute_by_name("IV") {
            encryption.iv = iv_attr.hex_sequence();
        }
        true
    } else {
        encryption.method = EncryptionMethod::None;
        encryption.uri.clear();
        encryption.iv.clear();
        false
    }
}

/// HLS M3U8 playlist parser (`hls::playlist::M3U8Parser`).
pub struct M3u8Parser<'a, R: PlaylistResourceProvider = NullResourceProvider> {
    resources: &'a mut R,
}

impl<'a> M3u8Parser<'a, NullResourceProvider> {
    pub fn with_default_resources(resources: &'a mut NullResourceProvider) -> Self {
        Self { resources }
    }
}

impl<'a, R: PlaylistResourceProvider> M3u8Parser<'a, R> {
    pub fn new(resources: &'a mut R) -> Self {
        Self { resources }
    }

    /// Parses a complete M3U8 playlist from a byte slice (`Parser.cpp::parse`).
    pub fn parse(&mut self, data: &[u8], playlist_url: &str) -> VlcResult<M3u8Playlist> {
        let mut reader = std::io::BufReader::new(data);
        self.parse_reader(&mut reader, playlist_url)
    }

    /// Parses a complete M3U8 playlist from a buffered reader (`Parser.cpp::parse`).
    pub fn parse_reader<B: BufRead>(
        &mut self,
        reader: &mut B,
        playlist_url: &str,
    ) -> VlcResult<M3u8Playlist> {
        let mut first_line = String::new();
        let bytes_read = reader
            .read_line(&mut first_line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if bytes_read == 0 {
            return Err(VlcError::InvalidArg("empty playlist".to_string()));
        }
        let first_trimmed = first_line.trim_end_matches(['\r', '\n']);
        let header_ok = first_trimmed.starts_with("#EXTM3U")
            && (first_trimmed.len() == 7
                || first_trimmed.as_bytes()[7].is_ascii_whitespace());
        if !header_ok {
            return Err(VlcError::InvalidArg(
                "missing #EXTM3U playlist header".to_string(),
            ));
        }

        let mut playlist = M3u8Playlist::new();
        if !playlist_url.is_empty() {
            let mut base = helper::get_directory_path(playlist_url);
            base.push('/');
            playlist.playlist_url = base;
        }

        let mut period = BasePeriod::new();
        let tagslist = self.parse_entries(reader)?;
        let streaminfotags = get_tags_from_list(&tagslist, TagType::ExtXStreamInf);
        let b_masterplaylist = !streaminfotags.is_empty();

        if b_masterplaylist {
            let mut sets_to_add: VecDeque<BaseAdaptationSet> = VecDeque::new();

            // Preload Session Key
            if let Some(session_key) = get_tag_from_list(&tagslist, TagType::ExtXSessionKey) {
                let mut session_encryption = CommonEncryption::default();
                if parse_encryption(
                    session_key,
                    &playlist.playlist_url,
                    &mut session_encryption,
                ) && !session_encryption.uri.is_empty()
                {
                    self.resources.preload_key(&session_encryption.uri);
                }
            }

            const TYPES_CATS: [(&str, EsCategory); 3] = [
                ("AUDIO", EsCategory::Audio),
                ("VIDEO", EsCategory::Video),
                ("SUBTITLES", EsCategory::Spu),
            ];

            #[derive(Clone)]
            struct StreamCodec {
                codec: String,
                cat: EsCategory,
            }

            struct StreamInfos<'t> {
                tag: &'t HlsTag,
                uri: String,
                rep_set_idx: Option<(usize, usize)>,
                codecs: Vec<StreamCodec>,
            }

            struct MediaInfos<'t> {
                tag: &'t HlsTag,
                uri: String,
                group: String,
            }

            let mut groups_map: HashMap<String, HashMap<String, u32>> = HashMap::new();
            let mut media_infos: Vec<MediaInfos<'_>> = Vec::new();
            let mut stream_info_list: Vec<StreamInfos<'_>> = Vec::new();

            // Create group info from EXT-X-MEDIA
            for tag in get_tags_from_list(&tagslist, TagType::ExtXMedia) {
                let Some(group_id) = tag.get_attribute_by_name("GROUP-ID") else {
                    continue;
                };
                let uri = tag
                    .get_attribute_by_name("URI")
                    .map(Attribute::quoted_string)
                    .unwrap_or_default();
                let group = group_id.quoted_string();
                groups_map.entry(group.clone()).or_default();
                media_infos.push(MediaInfos { tag, uri, group });
            }

            // Gather info from EXT-X-STREAM-INF
            for &tag in &streaminfotags {
                let Some(uri_attr) = tag.get_attribute_by_name("URI") else {
                    continue;
                };
                let mut entry = StreamInfos {
                    tag,
                    uri: uri_attr.quoted_string(),
                    rep_set_idx: None,
                    codecs: Vec::new(),
                };

                if let Some(codecs_attr) = tag.get_attribute_by_name("CODECS") {
                    for codec in helper::tokenize(&codecs_attr.quoted_string(), ',') {
                        let cat = format_namespace_category(&codec);
                        entry.codecs.insert(0, StreamCodec { codec, cat });
                    }

                    // Create codec reference count info per group
                    let mut medias_codecs = Vec::new();
                    for &(type_name, cat) in &TYPES_CATS {
                        if let Some(group_attr) = tag.get_attribute_by_name(type_name) {
                            let group_name = group_attr.quoted_string();
                            for codec in &entry.codecs {
                                if codec.cat == cat {
                                    if let Some(stats) = groups_map.get_mut(&group_name) {
                                        stats
                                            .entry(codec.codec.clone())
                                            .and_modify(|count| *count += 1)
                                            .or_insert(0);
                                        medias_codecs.insert(0, codec.codec.clone());
                                    }
                                    break;
                                }
                            }
                        }
                    }

                    // Remove group codecs from streaminfo while keeping at least 1 codec
                    for codec_name in &medias_codecs {
                        let mut i = 0;
                        while i < entry.codecs.len() {
                            if entry.codecs[i].codec == *codec_name && entry.codecs.len() > 1 {
                                entry.codecs.remove(i);
                            } else {
                                i += 1;
                            }
                        }
                    }

                    // Deduplicate codecs by category as variants can have different profiles
                    entry
                        .codecs
                        .sort_by_key(|c| category_sort_key(c.cat));
                    entry.codecs.dedup_by(|a, b| a.cat == b.cat);
                }

                stream_info_list.push(entry);
            }

            // Process all EXT-X-STREAM-INF and add them to primary adaptation set
            let mut primary_adapt_set = BaseAdaptationSet::new();
            for info in &mut stream_info_list {
                if info.uri.is_empty() {
                    continue;
                }
                let mut rep = self.create_representation(info.tag);
                for codec in &info.codecs {
                    rep.codecs.push(codec.codec.clone());
                }
                if primary_adapt_set.description.is_empty()
                    && let Some(name_attr) = info.tag.get_attribute_by_name("NAME")
                {
                    primary_adapt_set.description = name_attr.quoted_string();
                }
                let rep_idx = primary_adapt_set.representations.len();
                primary_adapt_set.add_representation(rep);
                info.rep_set_idx = Some((0, rep_idx));
            }

            let has_primary = !primary_adapt_set.representations.is_empty();
            if has_primary {
                sets_to_add.push_front(primary_adapt_set);
            }

            // Add all EXT-X-MEDIA or propagate their attributes
            for mediainfo in &media_infos {
                let Some(type_attr) = mediainfo.tag.get_attribute_by_name("TYPE") else {
                    continue;
                };
                let mediatype = &type_attr.value;

                let matched_idx = if !mediainfo.uri.is_empty() {
                    stream_info_list
                        .iter()
                        .position(|si| si.uri == mediainfo.uri)
                } else {
                    None
                };

                if mediainfo.uri.is_empty() || matched_idx.is_some() {
                    if mediatype == "AUDIO" || mediatype == "VIDEO" {
                        for (si_idx, si) in stream_info_list.iter().enumerate() {
                            if let Some(m_idx) = matched_idx
                                && m_idx != si_idx
                            {
                                continue;
                            }
                            let Some(group_attr) = si.tag.get_attribute_by_name(mediatype) else {
                                continue;
                            };
                            if group_attr.quoted_string() == mediainfo.group
                                && let Some((_, rep_idx)) = si.rep_set_idx
                                && has_primary
                            {
                                // Primary set was pushed at front before any alt sets;
                                // locate it at the back of sets_to_add.
                                if let Some(adapt_set) = sets_to_add.back_mut() {
                                    self.fill_adaptset_from_mediainfo(
                                        mediainfo.tag,
                                        mediatype,
                                        &mediainfo.group,
                                        adapt_set,
                                    );
                                    if matched_idx.is_none() || matched_idx == Some(si_idx) {
                                        if let Some(rep) = adapt_set.representations.get_mut(rep_idx) {
                                            self.fill_representation_from_mediainfo(
                                                mediainfo.tag,
                                                mediatype,
                                                rep,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    let mut alt_adapt_set = BaseAdaptationSet::new();
                    self.fill_adaptset_from_mediainfo(
                        mediainfo.tag,
                        mediatype,
                        &mediainfo.group,
                        &mut alt_adapt_set,
                    );

                    let mut rep = self.create_representation(mediainfo.tag);
                    self.fill_representation_from_mediainfo(mediainfo.tag, mediatype, &mut rep);

                    // Assign group codecs to alt adaptation set representation
                    if let Some(codec_map) = groups_map.get(&mediainfo.group) {
                        for codec_name in codec_map.keys() {
                            let cat = format_namespace_category(codec_name);
                            for &(type_name, type_cat) in &TYPES_CATS {
                                if cat == type_cat && mediatype == type_name {
                                    rep.codecs.push(codec_name.clone());
                                    break;
                                }
                            }
                        }
                    }

                    alt_adapt_set.add_representation(rep);
                    sets_to_add.push_front(alt_adapt_set);
                }
            }

            // Late add to keep it ordered
            let mut set_id = 1u32;
            for mut set in sets_to_add {
                if set.id.is_none() {
                    set.id = Some(set_id.to_string());
                    set_id += 1;
                }
                period.add_adaptation_set(set);
            }
        } else {
            // Non-master playlist (opened directly subplaylist or HLS v1)
            let mut adapt_set = BaseAdaptationSet::new();
            let synth_tag = HlsTag::Attributes {
                tag_type: TagType::ExtXStreamInf,
                attributes: vec![Attribute::new("URI", playlist_url)],
            };
            self.create_and_fill_representation(
                &mut adapt_set,
                &synth_tag,
                &tagslist,
                &mut playlist.duration,
            );
            if let Some(first_rep) = adapt_set.representations.first_mut() {
                first_rep.schedule_next_update(u64::MAX, true);
                period.add_adaptation_set(adapt_set);
            }
        }

        playlist.periods.push(period);

        // Handle EXT-X-START
        if let Some(xstart) = get_tag_from_list(&tagslist, TagType::ExtXStart)
            && let Some(offset_attr) = xstart.get_attribute_by_name("TIME-OFFSET")
        {
            let offset = offset_attr.floating_point();
            if offset > 0.0 && vlc_tick_from_sec_f64(offset) <= playlist.duration {
                playlist.presentation_start_offset = vlc_tick_from_sec_f64(offset);
            } else if offset < 0.0 && vlc_tick_from_sec_f64(-offset) <= playlist.duration {
                playlist.presentation_start_offset =
                    playlist.duration + vlc_tick_from_sec_f64(offset);
            }
        }

        Ok(playlist)
    }

    /// Fetches a sub-playlist by `rep.playlist_url` and populates segments on `rep`,
    /// matching `M3U8Parser::appendSegmentsFromPlaylistURI`.
    pub fn append_segments_from_playlist_uri(
        &self,
        rep: &mut HlsRepresentation,
        playlist_duration: &mut VlcTick,
    ) -> bool {
        let Some(bytes) = self.resources.retrieve_playlist(&rep.playlist_url) else {
            return false;
        };
        let mut reader = std::io::BufReader::new(bytes.as_slice());
        if let Ok(tagslist) = self.parse_entries(&mut reader) {
            self.parse_segments(rep, &tagslist, playlist_duration);
        }
        true
    }

    /// Creates an `HlsRepresentation` from an `AttributesTag`
    /// (`M3U8Parser::createRepresentation`).
    pub fn create_representation(&self, tag: &HlsTag) -> HlsRepresentation {
        let uri_attr = tag.get_attribute_by_name("URI");
        let bw_attr = tag
            .get_attribute_by_name("AVERAGE-BANDWIDTH")
            .or_else(|| tag.get_attribute_by_name("BANDWIDTH"));
        let res_attr = tag.get_attribute_by_name("RESOLUTION");

        let mut rep = HlsRepresentation::new();
        rep.timescale = Timescale::new(CLOCK_FREQ as u64);

        if let Some(uri_attr) = uri_attr {
            let uri = if tag.get_type() == TagType::ExtXMedia {
                uri_attr.quoted_string()
            } else {
                uri_attr.value.clone()
            };
            rep.id = uri.clone();
            rep.playlist_url = uri.clone();
            if uri.contains('/') {
                let mut dir = helper::get_directory_path(&uri);
                if !dir.is_empty() {
                    dir.push('/');
                    rep.base_url = Some(dir);
                }
            }
        }

        if let Some(bw) = bw_attr {
            rep.bandwidth = bw.decimal();
        }

        if let Some(res) = res_attr {
            let (w, h) = res.resolution();
            if w != 0 && h != 0 {
                rep.width = w;
                rep.height = h;
            }
        }

        if let Some(rate_attr) = tag.get_attribute_by_name("FRAME-RATE") {
            let num_scaled = (rate_attr.floating_point() * 1000.0).max(0.0) as u64;
            rep.frame_rate = vlc_ureduce(num_scaled, 1000, 0);
        }

        rep
    }

    /// Creates a representation, parses its segments, and adds it to `adapt_set`.
    pub fn create_and_fill_representation(
        &self,
        adapt_set: &mut BaseAdaptationSet,
        tag: &HlsTag,
        tagslist: &[HlsTag],
        playlist_duration: &mut VlcTick,
    ) {
        let mut rep = self.create_representation(tag);
        self.parse_segments(&mut rep, tagslist, playlist_duration);
        adapt_set.add_representation(rep);
    }

    /// Applies `EXT-X-MEDIA` properties onto a representation
    /// (`M3U8Parser::fillRepresentationFromMediainfo`).
    pub fn fill_representation_from_mediainfo(
        &self,
        mediatag: &HlsTag,
        media_type: &str,
        rep: &mut HlsRepresentation,
    ) {
        if media_type == "AUDIO"
            && let Some(channels_attr) = mediatag.get_attribute_by_name("CHANNELS")
        {
            let ch_str = channels_attr.quoted_string();
            let end = ch_str
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(ch_str.len());
            rep.channels = ch_str[..end].parse::<u32>().unwrap_or(0);
        }

        if media_type != "AUDIO" && media_type != "VIDEO" && media_type != "SUBTITLES" {
            rep.stream_format = StreamFormat::Unsupported;
        }
    }

    /// Applies `EXT-X-MEDIA` attributes onto an adaptation set
    /// (`M3U8Parser::fillAdaptsetFromMediainfo`).
    pub fn fill_adaptset_from_mediainfo(
        &self,
        mediatag: &HlsTag,
        media_type: &str,
        group: &str,
        alt_adapt_set: &mut BaseAdaptationSet,
    ) {
        let default_attr = mediatag.get_attribute_by_name("DEFAULT");
        if let Some(def) = default_attr {
            if def.value == "YES" {
                alt_adapt_set.role = Some(Role::Main);
            } else {
                alt_adapt_set.role = Some(Role::Alternate);
            }
        }

        if let Some(auto_attr) = mediatag.get_attribute_by_name("AUTOSELECT")
            && auto_attr.value == "NO"
            && default_attr.is_none()
        {
            alt_adapt_set.role = Some(Role::Supplementary);
        }

        if media_type == "SUBTITLES" {
            alt_adapt_set.role = Some(Role::Subtitle);
        }

        if let Some(lang_attr) = mediatag.get_attribute_by_name("LANGUAGE") {
            alt_adapt_set.lang = Some(lang_attr.quoted_string());
        }

        let mut desc = group.to_string();
        if let Some(name_attr) = mediatag.get_attribute_by_name("NAME") {
            if !desc.is_empty() {
                desc.push(' ');
            }
            desc.push_str(&name_attr.quoted_string());
        }

        if !desc.is_empty() {
            alt_adapt_set.description = desc.clone();
            alt_adapt_set.id = Some(desc);
        }
    }

    /// Parses media segment tags into `rep.segment_list` and updates `playlist_duration`
    /// (`M3U8Parser::parseSegments`).
    pub fn parse_segments(
        &self,
        rep: &mut HlsRepresentation,
        tagslist: &[HlsTag],
        playlist_duration: &mut VlcTick,
    ) {
        let b_pdt = tagslist
            .iter()
            .any(|t| t.get_type() == TagType::ExtXProgramDateTime);
        let b_vod = tagslist
            .last()
            .is_some_and(|t| t.get_type() == TagType::ExtXEndList);

        let mut segment_list = SegmentList::new(!b_vod && !b_pdt);
        let timescale = rep.timescale;

        rep.b_loaded = true;
        rep.b_live = !b_vod;

        let mut total_duration: VlcTick = 0;
        let mut nz_start_time: VlcTick = 0;
        let mut abs_reference_time: VlcTick = VLC_TICK_INVALID;
        let mut sequence_number: u64 = 0;
        let mut discontinuity_sequence: u64 = 0;
        let mut discontinuity = false;
        let mut prev_byte_range_offset: usize = 0;
        let mut ctx_byterange: Option<&Attribute> = None;
        let mut encryption = CommonEncryption::default();
        let mut ctx_extinf: Option<&HlsTag> = None;

        let mut segments_to_append: Vec<HlsSegment> = Vec::new();

        for tag in tagslist {
            match tag.get_type() {
                TagType::ExtXMediaSequence => {
                    if let Some(val) = tag.single_value() {
                        sequence_number = val.decimal();
                    }
                }
                TagType::ExtInf => {
                    ctx_extinf = Some(tag);
                }
                TagType::Uri => {
                    let Some(uri_val) = tag.single_value() else {
                        continue;
                    };
                    if uri_val.value.is_empty() {
                        ctx_extinf = None;
                        ctx_byterange = None;
                        continue;
                    }

                    let mut segment = HlsSegment::new(sequence_number);
                    sequence_number += 1;
                    segment.source_url = uri_val.value.clone();

                    // Need to use EXTXTARGETDURATION as default as some can't properly set segment one
                    let mut nz_duration = vlc_tick_from_sec(rep.target_duration as i64);
                    if let Some(extinf_tag) = ctx_extinf {
                        if let Some(dur_attr) = extinf_tag.get_attribute_by_name("DURATION") {
                            nz_duration = vlc_tick_from_sec_f64(dur_attr.floating_point());
                        }
                        ctx_extinf = None;
                    }

                    segment.duration = timescale.to_scaled(nz_duration);
                    segment.start_time = timescale.to_scaled(nz_start_time);
                    nz_start_time += nz_duration;
                    total_duration += nz_duration;
                    if abs_reference_time != VLC_TICK_INVALID {
                        segment.display_time = abs_reference_time;
                        abs_reference_time += nz_duration;
                    }

                    if let Some(br_attr) = ctx_byterange {
                        if let Some((opt_offset, length)) = br_attr.byte_range() {
                            let start = opt_offset.unwrap_or(prev_byte_range_offset);
                            prev_byte_range_offset = start + length;
                            segment.byte_range =
                                Some((start, prev_byte_range_offset.saturating_sub(1)));
                        }
                        ctx_byterange = None;
                    }

                    segment.discontinuity_sequence_number = discontinuity_sequence;
                    segment.discontinuity = discontinuity;
                    discontinuity = false;

                    if encryption.method != EncryptionMethod::None {
                        segment.encryption = Some(encryption.clone());
                    }

                    segments_to_append.push(segment);
                }
                TagType::ExtXTargetDuration => {
                    if let Some(val) = tag.single_value() {
                        rep.target_duration = val.decimal();
                    }
                }
                TagType::ExtXPlaylistType => {
                    if let Some(val) = tag.single_value() {
                        rep.b_live = !b_vod && val.value != "VOD";
                    }
                }
                TagType::ExtXByteRange => {
                    ctx_byterange = tag.single_value();
                }
                TagType::ExtXProgramDateTime => {
                    if let Some(val) = tag.single_value() {
                        abs_reference_time = VLC_TICK_0 + parse_utc_time(&val.value);
                        // Reverse apply UTC timespec from first discont
                        if let Some(last) = segments_to_append.last()
                            && last.display_time == VLC_TICK_INVALID
                        {
                            let mut temp_time = abs_reference_time;
                            for seg in segments_to_append.iter_mut().rev() {
                                let dur = timescale.to_time(seg.duration);
                                if dur < temp_time - VLC_TICK_0 {
                                    temp_time -= dur;
                                } else {
                                    temp_time = VLC_TICK_0;
                                }
                                seg.display_time = temp_time;
                            }
                        }
                    }
                }
                TagType::ExtXKey => {
                    parse_encryption(tag, &rep.playlist_url, &mut encryption);
                }
                TagType::ExtXMap => {
                    if let Some(uri_attr) = tag.get_attribute_by_name("URI")
                        && segment_list.initialisation_segment.is_none()
                    {
                        let byte_range = tag.get_attribute_by_name("BYTERANGE").and_then(|br| {
                            br.unescape_quotes()
                                .byte_range()
                                .map(|(off, len)| {
                                    let start = off.unwrap_or(0);
                                    (start, (start + len).saturating_sub(1))
                                })
                        });
                        segment_list.initialisation_segment = Some(InitSegment {
                            source_url: uri_attr.quoted_string(),
                            byte_range,
                        });
                    }
                }
                TagType::ExtXDiscontinuitySequence => {
                    if let Some(val) = tag.single_value() {
                        discontinuity_sequence = val.decimal();
                    }
                }
                TagType::ExtXDiscontinuity => {
                    discontinuity = true;
                    discontinuity_sequence += 1;
                }
                TagType::ExtXEndList
                | TagType::ExtXIFramesOnly
                | TagType::ExtXVersion
                | TagType::ExtXMedia
                | TagType::ExtXStart
                | TagType::ExtXStreamInf
                | TagType::ExtXSessionKey => {}
            }
        }

        segment_list.segments.extend(segments_to_append);

        if rep.is_live() {
            *playlist_duration = 0;
        } else if total_duration > *playlist_duration {
            *playlist_duration = total_duration;
        }

        rep.segment_list = Some(segment_list);
    }

    /// Reads lines from `reader` into a list of `HlsTag` entries
    /// (`M3U8Parser::parseEntries`).
    pub fn parse_entries<B: BufRead>(&self, reader: &mut B) -> VlcResult<Vec<HlsTag>> {
        let mut entries_list: Vec<HlsTag> = Vec::new();
        let mut pending_stream_inf: Option<HlsTag> = None;
        let mut line = String::new();

        loop {
            line.clear();
            let n = reader
                .read_line(&mut line)
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            let trimmed = line.trim_end_matches(['\r', '\n']);

            if trimmed.starts_with('#') {
                if let Some(prev) = pending_stream_inf.take() {
                    entries_list.push(prev);
                }
                if trimmed.starts_with("#EXT") {
                    let after_hash = &trimmed[1..];
                    let (key, attributes) = match after_hash.find(':') {
                        Some(idx) => (&after_hash[..idx], &after_hash[idx + 1..]),
                        None => (after_hash, ""),
                    };
                    if !key.is_empty()
                        && let Some(tag) = create_tag_by_name(key, attributes)
                    {
                        if tag.get_type() == TagType::ExtXStreamInf {
                            pending_stream_inf = Some(tag);
                        } else {
                            entries_list.push(tag);
                        }
                    }
                }
            } else if !trimmed.is_empty() {
                if let Some(mut stream_inf_tag) = pending_stream_inf.take() {
                    stream_inf_tag.add_attribute(Attribute::new("URI", trimmed));
                    entries_list.push(stream_inf_tag);
                } else if let Some(tag) = create_tag_by_name("", trimmed) {
                    entries_list.push(tag);
                }
            } else if let Some(prev) = pending_stream_inf.take() {
                entries_list.push(prev);
            }
        }

        if let Some(prev) = pending_stream_inf {
            entries_list.push(prev);
        }

        Ok(entries_list)
    }
}

#[inline]
fn category_sort_key(cat: EsCategory) -> u8 {
    match cat {
        EsCategory::Unknown => 0,
        EsCategory::Video => 1,
        EsCategory::Audio => 2,
        EsCategory::Spu => 3,
        EsCategory::Data => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_extm3u_header() {
        let mut res = NullResourceProvider;
        let mut parser = M3u8Parser::with_default_resources(&mut res);
        let err = parser
            .parse(b"#EXTINF:4.0,\nseg0.ts\n", "https://example.com/live.m3u8")
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn parses_vod_media_playlist_with_byterange_key_and_pdt() {
        let m3u8 = "\
#EXTM3U
#EXT-X-VERSION:4
#EXT-X-TARGETDURATION:6
#EXT-X-MEDIA-SEQUENCE:10
#EXT-X-MAP:URI=\"init.mp4\",BYTERANGE=\"720@0\"
#EXT-X-KEY:METHOD=AES-128,URI=\"keys/seg.key\",IV=0x000102030405060708090a0b0c0d0e0f
#EXTINF:5.0,Segment 10
#EXT-X-BYTERANGE:1000@720
seg10.m4s
#EXT-X-PROGRAM-DATE-TIME:2020-01-01T00:00:10.000Z
#EXT-X-DISCONTINUITY
#EXTINF:4.5,
#EXT-X-BYTERANGE:500
seg11.m4s
#EXT-X-ENDLIST
";
        let mut res = NullResourceProvider;
        let mut parser = M3u8Parser::with_default_resources(&mut res);
        let playlist = parser
            .parse(m3u8.as_bytes(), "https://cdn.example.com/video/prog.m3u8")
            .expect("valid VOD playlist");

        assert!(!playlist.is_live());
        assert_eq!(playlist.playlist_url, "https://cdn.example.com/video/");
        assert_eq!(playlist.duration, vlc_tick_from_sec_f64(9.5));

        let rep = &playlist.periods[0].adaptation_sets[0].representations[0];
        assert!(rep.b_loaded);
        assert!(!rep.is_live());
        assert_eq!(rep.target_duration, 6);

        let seg_list = rep.segment_list.as_ref().expect("segment list");
        assert!(!seg_list.relative_timestamps);
        let init = seg_list.initialisation_segment.as_ref().expect("init");
        assert_eq!(init.source_url, "init.mp4");
        assert_eq!(init.byte_range, Some((0, 719)));

        assert_eq!(seg_list.segments.len(), 2);
        let s0 = &seg_list.segments[0];
        let s1 = &seg_list.segments[1];
        assert_eq!(s0.sequence_number, 10);
        assert_eq!(s0.byte_range, Some((720, 1719)));
        assert_eq!(s0.discontinuity_sequence_number, 0);
        assert!(!s0.discontinuity);
        let enc = s0.encryption.as_ref().expect("AES-128 encryption");
        assert_eq!(enc.method, EncryptionMethod::Aes128);
        assert_eq!(enc.uri, "https://cdn.example.com/video/keys/seg.key");
        assert_eq!(enc.iv.len(), 16);

        assert_eq!(s1.sequence_number, 11);
        assert_eq!(s1.byte_range, Some((1720, 2219)));
        assert_eq!(s1.discontinuity_sequence_number, 1);
        assert!(s1.discontinuity);
        // Reverse-applied display time on s0 should precede s1 by s0.duration
        assert_eq!(s1.display_time - s0.display_time, s0.duration);
    }

    #[test]
    fn parses_master_playlist_with_media_groups_and_start_offset() {
        let m3u8 = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aac\",NAME=\"English\",LANGUAGE=\"en\",DEFAULT=YES,AUTOSELECT=YES,URI=\"audio/en.m3u8\"
#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"subs\",NAME=\"English CC\",LANGUAGE=\"en\",URI=\"subs/en.m3u8\"
#EXT-X-STREAM-INF:BANDWIDTH=2500000,AVERAGE-BANDWIDTH=2200000,RESOLUTION=1920x1080,FRAME-RATE=29.970,CODECS=\"avc1.640028,mp4a.40.2\",AUDIO=\"aac\",SUBTITLES=\"subs\"
video/1080p.m3u8
";
        let mut res = NullResourceProvider;
        let mut parser = M3u8Parser::with_default_resources(&mut res);
        let playlist = parser
            .parse(m3u8.as_bytes(), "https://cdn.example.com/master.m3u8")
            .expect("valid master playlist");

        assert_eq!(playlist.periods.len(), 1);
        let sets = &playlist.periods[0].adaptation_sets;
        // Alternative SUBTITLES and AUDIO sets pushed to front, followed by primary video set
        assert_eq!(sets.len(), 3);
        assert_eq!(sets[0].role, Some(Role::Subtitle));
        assert_eq!(sets[0].lang.as_deref(), Some("en"));
        assert!(sets[0].representations[0].codecs.is_empty());

        assert_eq!(sets[1].role, Some(Role::Main));
        assert_eq!(sets[1].lang.as_deref(), Some("en"));
        assert_eq!(sets[1].representations[0].channels, 0);
        assert_eq!(sets[1].representations[0].codecs, vec!["mp4a.40.2"]);

        let primary_rep = &sets[2].representations[0];
        assert_eq!(primary_rep.bandwidth, 2_200_000);
        assert_eq!((primary_rep.width, primary_rep.height), (1920, 1080));
        assert_eq!(primary_rep.frame_rate, VlcRational::new(2997, 100));
        assert_eq!(primary_rep.base_url.as_deref(), Some("video/"));
        assert_eq!(primary_rep.codecs, vec!["avc1.640028"]);
    }

    #[test]
    fn parses_ext_x_start_negative_and_positive_offsets() {
        let m3u8 = "\
#EXTM3U
#EXT-X-TARGETDURATION:10
#EXT-X-START:TIME-OFFSET=-3.5
#EXTINF:10.0,
seg0.ts
#EXT-X-ENDLIST
";
        let mut res = NullResourceProvider;
        let mut parser = M3u8Parser::with_default_resources(&mut res);
        let playlist = parser
            .parse(m3u8.as_bytes(), "https://example.com/vod.m3u8")
            .expect("playlist with EXT-X-START");

        assert_eq!(playlist.duration, vlc_tick_from_sec(10));
        assert_eq!(
            playlist.presentation_start_offset,
            vlc_tick_from_sec_f64(6.5)
        );
    }

    #[test]
    fn parses_utc_time_and_append_segments_callback() {
        struct MockProvider;
        impl PlaylistResourceProvider for MockProvider {
            fn retrieve_playlist(&self, url: &str) -> Option<Vec<u8>> {
                if url == "sub.m3u8" {
                    Some(b"#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\na.ts\n#EXT-X-ENDLIST\n".to_vec())
                } else {
                    None
                }
            }
        }

        let mut provider = MockProvider;
        let parser = M3u8Parser::new(&mut provider);
        let mut rep = HlsRepresentation::new();
        rep.playlist_url = "sub.m3u8".to_string();
        let mut duration = 0;

        assert!(parser.append_segments_from_playlist_uri(&mut rep, &mut duration));
        assert_eq!(duration, vlc_tick_from_sec(4));
        assert_eq!(rep.segment_list.as_ref().unwrap().segments.len(), 1);
        assert_eq!(parse_utc_time("1970-01-01T00:00:01.500Z"), vlc_tick_from_ms(1500));
    }
}
