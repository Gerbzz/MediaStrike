//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/playlist/Tags.cpp`.
//!
//! Copyright (C) 2015 VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

#[allow(unused_imports)]
use crate::prelude::*;

/// HLS byte range: `(optional_offset, length)`.
///
/// Mirrors `hls::playlist::ByteRange` (`std::pair<std::optional<std::size_t>, std::size_t>`).
pub type ByteRange = (Option<usize>, usize);

/// Unescapes backslash-escaped characters in an attribute value string.
///
/// Mirrors `adaptive::Helper::unescape` used by `Attribute::quotedString`.
pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let Some(next) = chars.next() else {
                break;
            };
            out.push(next);
        } else {
            out.push(c);
        }
    }
    out
}

/// Skips C-locale whitespace (`' '`, `'\t'`, `'\n'`, `'\r'`, `0x0b`, `0x0c`).
fn skip_c_whitespace(s: &str) -> &str {
    s.trim_start_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'))
}

/// Parses a leading unsigned base-10 integer in C locale, returning `(value, remaining_slice)`.
fn parse_c_prefix_u64(s: &str) -> Option<(u64, &str)> {
    let trimmed = skip_c_whitespace(s);
    let after_sign = trimmed.strip_prefix('+').unwrap_or(trimmed);
    let digit_end = after_sign
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after_sign.len());
    if digit_end == 0 {
        return None;
    }
    let val = after_sign[..digit_end].parse::<u64>().ok()?;
    Some((val, &after_sign[digit_end..]))
}

/// Parses a leading signed base-10 `i32` in C locale, returning `(value, remaining_slice)`.
fn parse_c_prefix_i32(s: &str) -> Option<(i32, &str)> {
    let trimmed = skip_c_whitespace(s);
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut idx = 0;
    if bytes[0] == b'+' || bytes[0] == b'-' {
        idx += 1;
    }
    let digit_start = idx;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == digit_start {
        return None;
    }
    let val = trimmed[..idx].parse::<i32>().ok()?;
    Some((val, &trimmed[idx..]))
}

/// Parses a leading C-locale floating-point number (`double`), returning `None` on failure.
fn parse_c_prefix_f64(s: &str) -> Option<f64> {
    let trimmed = skip_c_whitespace(s);
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return None;
    }

    let mut idx = 0;
    if bytes[idx] == b'+' || bytes[idx] == b'-' {
        idx += 1;
    }

    let int_start = idx;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    let has_int_digits = idx > int_start;

    let mut has_frac_digits = false;
    if idx < bytes.len() && bytes[idx] == b'.' {
        idx += 1;
        let frac_start = idx;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            idx += 1;
        }
        has_frac_digits = idx > frac_start;
    }

    if !has_int_digits && !has_frac_digits {
        return None;
    }

    let mantissa_end = idx;
    if idx < bytes.len() && (bytes[idx] == b'e' || bytes[idx] == b'E') {
        let mut exp_idx = idx + 1;
        if exp_idx < bytes.len() && (bytes[exp_idx] == b'+' || bytes[exp_idx] == b'-') {
            exp_idx += 1;
        }
        let exp_digits_start = exp_idx;
        while exp_idx < bytes.len() && bytes[exp_idx].is_ascii_digit() {
            exp_idx += 1;
        }
        if exp_idx > exp_digits_start {
            idx = exp_idx;
        } else {
            idx = mantissa_end;
        }
    }

    trimmed[..idx].parse::<f64>().ok()
}

/// Single HLS playlist tag attribute (`name=value` or scalar value).
///
/// Mirrors `hls::playlist::Attribute`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Attribute {
    pub name: String,
    pub value: String,
}

impl Attribute {
    /// Creates a new `Attribute` with the given name and raw value.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }

    /// Parses the value as an unsigned base-10 integer, returning `0` on failure.
    pub fn decimal(&self) -> u64 {
        parse_c_prefix_u64(&self.value).map_or(0, |(v, _)| v)
    }

    /// Parses the value as a floating-point number in C locale, returning `0.0` on failure.
    pub fn floating_point(&self) -> f64 {
        parse_c_prefix_f64(&self.value).unwrap_or(0.0)
    }

    /// Parses a `0x`/`0X`-prefixed hexadecimal byte sequence.
    pub fn hex_sequence(&self) -> Vec<u8> {
        let bytes = self.value.as_bytes();
        let mut ret = Vec::new();
        if bytes.len() > 2 && (bytes.starts_with(b"0X") || bytes.starts_with(b"0x")) {
            for chunk in bytes[2..].chunks_exact(2) {
                let s = std::str::from_utf8(chunk).unwrap_or("");
                let trimmed = skip_c_whitespace(s);
                let hex_end = trimmed
                    .find(|c: char| !c.is_ascii_hexdigit())
                    .unwrap_or(trimmed.len());
                if hex_end > 0 {
                    if let Ok(val) = u32::from_str_radix(&trimmed[..hex_end], 16) {
                        ret.push((val & 0xFF) as u8);
                    }
                }
            }
        }
        ret
    }

    /// Parses an HLS `length[@offset]` byte-range specification.
    pub fn get_byte_range(&self) -> ByteRange {
        let Some((len_u64, rest)) = parse_c_prefix_u64(&self.value) else {
            return (None, 0);
        };
        let Ok(length) = usize::try_from(len_u64) else {
            return (None, 0);
        };

        if let Some(after_at) = rest.strip_prefix('@') {
            let Some((off_u64, _)) = parse_c_prefix_u64(after_at) else {
                return (None, 0);
            };
            let Ok(offset) = usize::try_from(off_u64) else {
                return (None, 0);
            };
            return (Some(offset), length);
        }

        (None, length)
    }

    /// Parses a `<width>x<height>` resolution specification, defaulting missing parts to `0`.
    pub fn get_resolution(&self) -> (i32, i32) {
        let Some((w, rest)) = parse_c_prefix_i32(&self.value) else {
            return (0, 0);
        };
        if let Some(after_x) = rest.strip_prefix('x') {
            if let Some((h, _)) = parse_c_prefix_i32(after_x) {
                return (w, h);
            }
        }
        (w, 0)
    }

    /// Returns a copy of this attribute with surrounding quotes stripped and escapes unescaped.
    pub fn unescape_quotes(&self) -> Attribute {
        Attribute::new(self.name.clone(), self.quoted_string())
    }

    /// Returns the unquoted and unescaped string value if quoted, otherwise the raw value.
    pub fn quoted_string(&self) -> String {
        if !self.value.is_empty() && !self.value.starts_with('"') {
            return self.value.clone();
        }
        if self.value.len() < 2 {
            return String::new();
        }
        unescape(&self.value[1..self.value.len() - 1])
    }
}

/// Discriminants for all HLS playlist tag kinds across `Tag`, `SingleValueTag`,
/// `AttributesTag`, and `ValuesListTag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum TagType {
    ExtXDiscontinuity = 0,
    ExtXEndList = 1,
    ExtXIFramesOnly = 2,

    Uri = 10,
    ExtXVersion = 11,
    ExtXByteRange = 12,
    ExtXProgramDateTime = 13,
    ExtXTargetDuration = 14,
    ExtXMediaSequence = 15,
    ExtXDiscontinuitySequence = 16,
    ExtXPlaylistType = 17,

    ExtXKey = 20,
    ExtXMap = 21,
    ExtXMedia = 22,
    ExtXStart = 23,
    ExtXStreamInf = 24,
    ExtXSessionKey = 25,

    ExtInf = 30,
}

impl TagType {
    /// Converts a raw integer tag discriminant into a `TagType` if recognized.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::ExtXDiscontinuity),
            1 => Some(Self::ExtXEndList),
            2 => Some(Self::ExtXIFramesOnly),
            10 => Some(Self::Uri),
            11 => Some(Self::ExtXVersion),
            12 => Some(Self::ExtXByteRange),
            13 => Some(Self::ExtXProgramDateTime),
            14 => Some(Self::ExtXTargetDuration),
            15 => Some(Self::ExtXMediaSequence),
            16 => Some(Self::ExtXDiscontinuitySequence),
            17 => Some(Self::ExtXPlaylistType),
            20 => Some(Self::ExtXKey),
            21 => Some(Self::ExtXMap),
            22 => Some(Self::ExtXMedia),
            23 => Some(Self::ExtXStart),
            24 => Some(Self::ExtXStreamInf),
            25 => Some(Self::ExtXSessionKey),
            30 => Some(Self::ExtInf),
            _ => None,
        }
    }

    /// Returns the raw integer discriminant matching C++ `Tag::getType()`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Valueless HLS playlist tag (`EXT-X-DISCONTINUITY`, `EXT-X-ENDLIST`, `EXT-X-I-FRAMES-ONLY`).
///
/// Mirrors `hls::playlist::Tag`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseTag {
    tag_type: i32,
}

impl BaseTag {
    pub const EXTXDISCONTINUITY: i32 = TagType::ExtXDiscontinuity as i32;
    pub const EXTXENDLIST: i32 = TagType::ExtXEndList as i32;
    pub const EXTXIFRAMESONLY: i32 = TagType::ExtXIFramesOnly as i32;

    /// Creates a new `BaseTag` with the given tag type code.
    pub const fn new(tag_type: i32) -> Self {
        Self { tag_type }
    }

    /// Returns the integer tag type code.
    pub const fn get_type(&self) -> i32 {
        self.tag_type
    }
}

/// HLS playlist tag carrying a single scalar value (`SingleValueTag`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SingleValueTag {
    tag_type: i32,
    attr: Attribute,
}

impl SingleValueTag {
    pub const URI: i32 = TagType::Uri as i32;
    pub const EXTXVERSION: i32 = TagType::ExtXVersion as i32;
    pub const EXTXBYTERANGE: i32 = TagType::ExtXByteRange as i32;
    pub const EXTXPROGRAMDATETIME: i32 = TagType::ExtXProgramDateTime as i32;
    pub const EXTXTARGETDURATION: i32 = TagType::ExtXTargetDuration as i32;
    pub const EXTXMEDIASEQUENCE: i32 = TagType::ExtXMediaSequence as i32;
    pub const EXTXDISCONTINUITYSEQUENCE: i32 = TagType::ExtXDiscontinuitySequence as i32;
    pub const EXTXPLAYLISTTYPE: i32 = TagType::ExtXPlaylistType as i32;

    /// Creates a new `SingleValueTag` with the given type code and value string.
    pub fn new(tag_type: i32, value: impl Into<String>) -> Self {
        Self {
            tag_type,
            attr: Attribute::new("", value),
        }
    }

    /// Returns the integer tag type code.
    pub const fn get_type(&self) -> i32 {
        self.tag_type
    }

    /// Returns a reference to the underlying `Attribute`.
    pub fn get_value(&self) -> &Attribute {
        &self.attr
    }
}

/// HLS playlist tag containing `KEY=VALUE` attributes (`AttributesTag`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributesTag {
    tag_type: i32,
    attributes: Vec<Attribute>,
}

impl AttributesTag {
    pub const EXTXKEY: i32 = TagType::ExtXKey as i32;
    pub const EXTXMAP: i32 = TagType::ExtXMap as i32;
    pub const EXTXMEDIA: i32 = TagType::ExtXMedia as i32;
    pub const EXTXSTART: i32 = TagType::ExtXStart as i32;
    pub const EXTXSTREAMINF: i32 = TagType::ExtXStreamInf as i32;
    pub const EXTXSESSIONKEY: i32 = TagType::ExtXSessionKey as i32;

    /// Creates a new `AttributesTag` and parses `KEY=VALUE` pairs from `value`.
    pub fn new(tag_type: i32, value: &str) -> Self {
        let mut tag = Self {
            tag_type,
            attributes: Vec::new(),
        };
        tag.parse_attributes(value);
        tag
    }

    /// Creates an empty `AttributesTag` without running `parse_attributes`.
    fn empty(tag_type: i32) -> Self {
        Self {
            tag_type,
            attributes: Vec::new(),
        }
    }

    /// Returns the integer tag type code.
    pub const fn get_type(&self) -> i32 {
        self.tag_type
    }

    /// Looks up the first attribute whose name matches `name`.
    pub fn get_attribute_by_name(&self, name: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|attr| attr.name == name)
    }

    /// Appends an attribute to this tag's attribute list.
    pub fn add_attribute(&mut self, attr: Attribute) {
        self.attributes.push(attr);
    }

    /// Returns all parsed attributes in order.
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// Parses comma-separated `NAME=VALUE` attributes from `field`.
    pub fn parse_attributes(&mut self, field: &str) {
        let bytes = field.as_bytes();
        let mut idx = 0;

        while idx < bytes.len() {
            let mut attrname = String::new();
            while idx < bytes.len() {
                let c = bytes[idx];
                if c.is_ascii_uppercase() || c == b'-' {
                    attrname.push(c as char);
                    idx += 1;
                } else if c == b'=' {
                    idx += 1;
                    break;
                } else {
                    idx += 1;
                }
            }

            let mut attrvalue = Vec::new();
            let mut quoted = false;
            while idx < bytes.len() {
                let c = bytes[idx];
                if c == b'\\' && quoted {
                    idx += 1;
                    if idx < bytes.len() {
                        attrvalue.push(bytes[idx]);
                        idx += 1;
                    }
                    continue;
                } else if c == b',' && !quoted {
                    idx += 1;
                    break;
                } else if c == b'"' {
                    quoted = !quoted;
                    attrvalue.push(b'"');
                    idx += 1;
                    if !quoted {
                        break;
                    }
                    continue;
                } else if !quoted && !(b'-'..=b'z').contains(&c) {
                    idx += 1;
                    continue;
                }

                attrvalue.push(c);
                idx += 1;
            }

            let attrvalue = String::from_utf8_lossy(&attrvalue).into_owned();
            if !attrname.is_empty() {
                self.attributes.push(Attribute::new(attrname, attrvalue));
            }
        }
    }
}

/// HLS `#EXTINF` tag holding positional `DURATION` and optional `TITLE` attributes.
///
/// Mirrors `hls::playlist::ValuesListTag`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValuesListTag {
    inner: AttributesTag,
}

impl ValuesListTag {
    pub const EXTINF: i32 = TagType::ExtInf as i32;

    /// Creates a new `ValuesListTag` and parses `DURATION[,TITLE]` from `value`.
    pub fn new(tag_type: i32, value: &str) -> Self {
        let mut tag = Self {
            inner: AttributesTag::empty(tag_type),
        };
        tag.parse_attributes(value);
        tag
    }

    /// Returns the integer tag type code.
    pub const fn get_type(&self) -> i32 {
        self.inner.get_type()
    }

    /// Looks up the first attribute whose name matches `name`.
    pub fn get_attribute_by_name(&self, name: &str) -> Option<&Attribute> {
        self.inner.get_attribute_by_name(name)
    }

    /// Appends an attribute to this tag.
    pub fn add_attribute(&mut self, attr: Attribute) {
        self.inner.add_attribute(attr);
    }

    /// Returns all attributes in order.
    pub fn attributes(&self) -> &[Attribute] {
        self.inner.attributes()
    }

    /// Parses `<duration>,<title>` (or `<duration>` when the comma is missing).
    pub fn parse_attributes(&mut self, field: &str) {
        if let Some(pos) = field.find(',') {
            self.add_attribute(Attribute::new("DURATION", &field[..pos]));
            self.add_attribute(Attribute::new("TITLE", &field[pos..]));
        } else {
            self.add_attribute(Attribute::new("DURATION", field));
        }
    }
}

/// Polymorphic HLS playlist tag representation returned by [`TagFactory::create_tag_by_name`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tag {
    Simple(BaseTag),
    SingleValue(SingleValueTag),
    Attributes(AttributesTag),
    ValuesList(ValuesListTag),
}

impl Tag {
    pub const EXTXDISCONTINUITY: i32 = BaseTag::EXTXDISCONTINUITY;
    pub const EXTXENDLIST: i32 = BaseTag::EXTXENDLIST;
    pub const EXTXIFRAMESONLY: i32 = BaseTag::EXTXIFRAMESONLY;

    /// Returns the integer tag type code matching C++ `Tag::getType()`.
    pub const fn get_type(&self) -> i32 {
        match self {
            Self::Simple(t) => t.get_type(),
            Self::SingleValue(t) => t.get_type(),
            Self::Attributes(t) => t.get_type(),
            Self::ValuesList(t) => t.get_type(),
        }
    }

    /// Returns the strongly typed [`TagType`] if recognized.
    pub const fn tag_type(&self) -> Option<TagType> {
        TagType::from_i32(self.get_type())
    }

    /// Returns the inner [`SingleValueTag`] if this tag is a single-value tag.
    pub const fn as_single_value(&self) -> Option<&SingleValueTag> {
        match self {
            Self::SingleValue(t) => Some(t),
            _ => None,
        }
    }

    /// Returns the inner [`AttributesTag`] if this tag is an attributes tag.
    pub const fn as_attributes(&self) -> Option<&AttributesTag> {
        match self {
            Self::Attributes(t) => Some(t),
            Self::ValuesList(t) => Some(&t.inner),
            _ => None,
        }
    }

    /// Returns the inner [`ValuesListTag`] if this tag is a values-list tag.
    pub const fn as_values_list(&self) -> Option<&ValuesListTag> {
        match self {
            Self::ValuesList(t) => Some(t),
            _ => None,
        }
    }

    /// Convenience helper to look up an attribute on `Attributes` or `ValuesList` tags.
    pub fn get_attribute_by_name(&self, name: &str) -> Option<&Attribute> {
        self.as_attributes()
            .and_then(|t| t.get_attribute_by_name(name))
    }

    /// Convenience helper to retrieve the scalar [`Attribute`] on a `SingleValue` tag.
    pub fn get_value(&self) -> Option<&Attribute> {
        self.as_single_value().map(SingleValueTag::get_value)
    }
}

/// Factory for constructing HLS playlist tags from tag name and raw value strings.
///
/// Mirrors `hls::playlist::TagFactory`.
pub struct TagFactory;

impl TagFactory {
    /// Creates the corresponding [`Tag`] for a known HLS tag `name` (or `""` for a URI line).
    pub fn create_tag_by_name(name: &str, value: &str) -> Option<Tag> {
        const EXT_TAG_MAPPING: &[(&str, TagType)] = &[
            ("EXT-X-BYTERANGE", TagType::ExtXByteRange),
            ("EXT-X-DISCONTINUITY", TagType::ExtXDiscontinuity),
            ("EXT-X-KEY", TagType::ExtXKey),
            ("EXT-X-MAP", TagType::ExtXMap),
            ("EXT-X-PROGRAM-DATE-TIME", TagType::ExtXProgramDateTime),
            ("EXT-X-TARGETDURATION", TagType::ExtXTargetDuration),
            ("EXT-X-MEDIA-SEQUENCE", TagType::ExtXMediaSequence),
            (
                "EXT-X-DISCONTINUITY-SEQUENCE",
                TagType::ExtXDiscontinuitySequence,
            ),
            ("EXT-X-ENDLIST", TagType::ExtXEndList),
            ("EXT-X-PLAYLIST-TYPE", TagType::ExtXPlaylistType),
            ("EXT-X-I-FRAMES-ONLY", TagType::ExtXIFramesOnly),
            ("EXT-X-MEDIA", TagType::ExtXMedia),
            ("EXT-X-START", TagType::ExtXStart),
            ("EXT-X-STREAM-INF", TagType::ExtXStreamInf),
            ("EXT-X-SESSION-KEY", TagType::ExtXSessionKey),
            ("EXTINF", TagType::ExtInf),
            ("", TagType::Uri),
        ];

        for &(tag_name, tag_type) in EXT_TAG_MAPPING {
            if name != tag_name {
                continue;
            }
            return match tag_type {
                TagType::ExtXDiscontinuity | TagType::ExtXEndList | TagType::ExtXIFramesOnly => {
                    Some(Tag::Simple(BaseTag::new(tag_type.as_i32())))
                }
                TagType::Uri
                | TagType::ExtXVersion
                | TagType::ExtXByteRange
                | TagType::ExtXProgramDateTime
                | TagType::ExtXTargetDuration
                | TagType::ExtXMediaSequence
                | TagType::ExtXDiscontinuitySequence
                | TagType::ExtXPlaylistType => {
                    Some(Tag::SingleValue(SingleValueTag::new(tag_type.as_i32(), value)))
                }
                TagType::ExtInf => {
                    Some(Tag::ValuesList(ValuesListTag::new(tag_type.as_i32(), value)))
                }
                TagType::ExtXKey
                | TagType::ExtXSessionKey
                | TagType::ExtXMap
                | TagType::ExtXMedia
                | TagType::ExtXStart
                | TagType::ExtXStreamInf => {
                    Some(Tag::Attributes(AttributesTag::new(tag_type.as_i32(), value)))
                }
            };
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribute_scalar_and_compound_parsers() {
        assert_eq!(Attribute::new("BW", "1280000").decimal(), 1_280_000);
        assert_eq!(Attribute::new("BW", "invalid").decimal(), 0);
        assert!((Attribute::new("DUR", "10.25").floating_point() - 10.25).abs() < 1e-9);
        assert_eq!(
            Attribute::new("IV", "0x00010aFF").hex_sequence(),
            vec![0x00, 0x01, 0x0a, 0xFF]
        );
        assert_eq!(Attribute::new("IV", "1234").hex_sequence(), Vec::<u8>::new());
        assert_eq!(
            Attribute::new("BR", "1024@512").get_byte_range(),
            (Some(512), 1024)
        );
        assert_eq!(Attribute::new("BR", "2048").get_byte_range(), (None, 2048));
        assert_eq!(Attribute::new("BR", "2048@").get_byte_range(), (None, 0));
        assert_eq!(
            Attribute::new("RES", "1920x1080").get_resolution(),
            (1920, 1080)
        );
        assert_eq!(Attribute::new("RES", "720").get_resolution(), (720, 0));
    }

    #[test]
    fn attribute_quotes_and_unescape() {
        let quoted = Attribute::new("URI", r#""seg\"01\\a.ts""#);
        assert_eq!(quoted.quoted_string(), r#"seg"01\a.ts"#);
        assert_eq!(quoted.unescape_quotes().value, r#"seg"01\a.ts"#);

        let unquoted = Attribute::new("METHOD", "AES-128");
        assert_eq!(unquoted.quoted_string(), "AES-128");
        assert_eq!(Attribute::new("EMPTY", "\"").quoted_string(), "");
    }

    #[test]
    fn attributes_tag_parses_quoted_and_unquoted_fields() {
        let tag = AttributesTag::new(
            AttributesTag::EXTXSTREAMINF,
            r#"BANDWIDTH=2500000,RESOLUTION=1280x720,CODECS="avc1.4d401f,mp4a.40.2",AUDIO="aac""#,
        );
        assert_eq!(tag.get_type(), AttributesTag::EXTXSTREAMINF);
        assert_eq!(
            tag.get_attribute_by_name("BANDWIDTH").unwrap().decimal(),
            2_500_000
        );
        assert_eq!(
            tag.get_attribute_by_name("RESOLUTION")
                .unwrap()
                .get_resolution(),
            (1280, 720)
        );
        assert_eq!(
            tag.get_attribute_by_name("CODECS")
                .unwrap()
                .quoted_string(),
            "avc1.4d401f,mp4a.40.2"
        );
        assert_eq!(
            tag.get_attribute_by_name("AUDIO").unwrap().quoted_string(),
            "aac"
        );
    }

    #[test]
    fn tag_factory_constructs_expected_variants() {
        let extinf = TagFactory::create_tag_by_name("EXTINF", "9.009,Segment Title").unwrap();
        assert_eq!(extinf.get_type(), ValuesListTag::EXTINF);
        assert!(
            (extinf
                .get_attribute_by_name("DURATION")
                .unwrap()
                .floating_point()
                - 9.009)
                .abs()
                < 1e-6
        );
        assert_eq!(
            extinf.get_attribute_by_name("TITLE").unwrap().value,
            ",Segment Title"
        );

        let uri = TagFactory::create_tag_by_name("", "https://example.com/seg1.ts").unwrap();
        assert_eq!(uri.get_type(), SingleValueTag::URI);
        assert_eq!(uri.get_value().unwrap().value, "https://example.com/seg1.ts");

        let endlist = TagFactory::create_tag_by_name("EXT-X-ENDLIST", "").unwrap();
        assert_eq!(endlist.get_type(), Tag::EXTXENDLIST);
        assert!(TagFactory::create_tag_by_name("EXT-X-UNKNOWN", "").is_none());
    }
}
