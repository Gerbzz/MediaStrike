//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/playlist/Tags.hpp`.
//!
//! Copyright © 2015 - VideoLAN and VLC Authors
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

#[allow(unused_imports)]
use crate::prelude::*;

/// HLS `EXT-X-BYTERANGE` value: `(optional_offset, length)`.
pub type ByteRange = (Option<usize>, usize);

/// Enumerated HLS playlist tag identifiers matching the upstream C++ enums
/// on `Tag`, `SingleValueTag`, `AttributesTag`, and `ValuesListTag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum TagType {
    ExtXDiscontinuity = Tag::EXTXDISCONTINUITY,
    ExtXEndList = Tag::EXTXENDLIST,
    ExtXIFramesOnly = Tag::EXTXIFRAMESONLY,

    Uri = SingleValueTag::URI,
    ExtXVersion = SingleValueTag::EXTXVERSION,
    ExtXByteRange = SingleValueTag::EXTXBYTERANGE,
    ExtXProgramDateTime = SingleValueTag::EXTXPROGRAMDATETIME,
    ExtXTargetDuration = SingleValueTag::EXTXTARGETDURATION,
    ExtXMediaSequence = SingleValueTag::EXTXMEDIASEQUENCE,
    ExtXDiscontinuitySequence = SingleValueTag::EXTXDISCONTINUITYSEQUENCE,
    ExtXPlaylistType = SingleValueTag::EXTXPLAYLISTTYPE,

    ExtXKey = AttributesTag::EXTXKEY,
    ExtXMap = AttributesTag::EXTXMAP,
    ExtXMedia = AttributesTag::EXTXMEDIA,
    ExtXStart = AttributesTag::EXTXSTART,
    ExtXStreamInf = AttributesTag::EXTXSTREAMINF,
    ExtXSessionKey = AttributesTag::EXTXSESSIONKEY,

    ExtInf = ValuesListTag::EXTINF,
}

impl TryFrom<i32> for TagType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            Tag::EXTXDISCONTINUITY => Ok(Self::ExtXDiscontinuity),
            Tag::EXTXENDLIST => Ok(Self::ExtXEndList),
            Tag::EXTXIFRAMESONLY => Ok(Self::ExtXIFramesOnly),
            SingleValueTag::URI => Ok(Self::Uri),
            SingleValueTag::EXTXVERSION => Ok(Self::ExtXVersion),
            SingleValueTag::EXTXBYTERANGE => Ok(Self::ExtXByteRange),
            SingleValueTag::EXTXPROGRAMDATETIME => Ok(Self::ExtXProgramDateTime),
            SingleValueTag::EXTXTARGETDURATION => Ok(Self::ExtXTargetDuration),
            SingleValueTag::EXTXMEDIASEQUENCE => Ok(Self::ExtXMediaSequence),
            SingleValueTag::EXTXDISCONTINUITYSEQUENCE => Ok(Self::ExtXDiscontinuitySequence),
            SingleValueTag::EXTXPLAYLISTTYPE => Ok(Self::ExtXPlaylistType),
            AttributesTag::EXTXKEY => Ok(Self::ExtXKey),
            AttributesTag::EXTXMAP => Ok(Self::ExtXMap),
            AttributesTag::EXTXMEDIA => Ok(Self::ExtXMedia),
            AttributesTag::EXTXSTART => Ok(Self::ExtXStart),
            AttributesTag::EXTXSTREAMINF => Ok(Self::ExtXStreamInf),
            AttributesTag::EXTXSESSIONKEY => Ok(Self::ExtXSessionKey),
            ValuesListTag::EXTINF => Ok(Self::ExtInf),
            other => Err(VlcError::InvalidArg(format!("unknown HLS tag type: {other}"))),
        }
    }
}

/// Unescapes backslash-escaped characters, matching `adaptive::Helper::unescape`.
fn unescape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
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

/// Parses a C-locale unsigned integer prefix after skipping ASCII whitespace.
fn parse_c_u64_prefix(input: &str) -> Option<(u64, &str)> {
    let s = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let s = s.strip_prefix('+').unwrap_or(s);
    let digit_end = s
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(s.len());
    if digit_end == 0 {
        return None;
    }
    let val = s[..digit_end].parse::<u64>().ok()?;
    Some((val, &s[digit_end..]))
}

/// Parses a C-locale signed 32-bit integer prefix after skipping ASCII whitespace.
fn parse_c_i32_prefix(input: &str) -> Option<(i32, &str)> {
    let s = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (sign_len, after_sign) = if let Some(rest) = s.strip_prefix('-') {
        (1usize, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (1usize, rest)
    } else {
        (0usize, s)
    };
    let digit_end = after_sign
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after_sign.len());
    if digit_end == 0 {
        return None;
    }
    let total_end = sign_len + digit_end;
    let val = s[..total_end].parse::<i32>().ok()?;
    Some((val, &s[total_end..]))
}

/// Parses a C-locale `usize` prefix after skipping ASCII whitespace.
fn parse_c_usize_prefix(input: &str) -> Option<(usize, &str)> {
    let (val, rest) = parse_c_u64_prefix(input)?;
    let val = usize::try_from(val).ok()?;
    Some((val, rest))
}

/// Parses a C-locale floating-point prefix after skipping ASCII whitespace.
fn parse_c_f64_prefix(input: &str) -> Option<f64> {
    let s = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut i = 0;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        i += 1;
    }
    let mut saw_digit = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        saw_digit = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            saw_digit = true;
            i += 1;
        }
    }
    if !saw_digit {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_start = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exp_digits_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_digits_start {
            // Invalid exponent; backtrack before 'e'/'E' like std::istringstream.
            i = exp_start;
        }
    }
    s[..i].parse::<f64>().ok()
}

/// HLS tag attribute (`hls::playlist::Attribute`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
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

    pub fn unescape_quotes(&self) -> Attribute {
        Attribute::new(self.name.clone(), self.quoted_string())
    }

    pub fn decimal(&self) -> u64 {
        parse_c_u64_prefix(&self.value).map(|(v, _)| v).unwrap_or(0)
    }

    pub fn quoted_string(&self) -> String {
        if !self.value.is_empty() && !self.value.starts_with('"') {
            return self.value.clone();
        }
        if self.value.len() < 2 {
            return String::new();
        }
        let inner = &self.value[1..];
        let end = inner
            .char_indices()
            .next_back()
            .map(|(idx, _)| idx)
            .unwrap_or(0);
        unescape(&inner[..end])
    }

    pub fn floating_point(&self) -> f64 {
        parse_c_f64_prefix(&self.value).unwrap_or(0.0)
    }

    pub fn hex_sequence(&self) -> Vec<u8> {
        let mut ret = Vec::new();
        if self.value.len() > 2
            && (self.value.starts_with("0x") || self.value.starts_with("0X"))
        {
            for chunk in self.value.as_bytes()[2..].chunks_exact(2) {
                if let Ok(hex_pair) = std::str::from_utf8(chunk) {
                    if let Ok(val) = u8::from_str_radix(hex_pair.trim(), 16) {
                        ret.push(val);
                    }
                }
            }
        }
        ret
    }

    pub fn get_byte_range(&self) -> ByteRange {
        let Some((length, rest)) = parse_c_usize_prefix(&self.value) else {
            return (None, 0);
        };
        if let Some(after_at) = rest.strip_prefix('@') {
            match parse_c_usize_prefix(after_at) {
                Some((offset, _)) => (Some(offset), length),
                None => (None, 0),
            }
        } else {
            (None, length)
        }
    }

    pub fn get_resolution(&self) -> (i32, i32) {
        let Some((w, rest)) = parse_c_i32_prefix(&self.value) else {
            return (0, 0);
        };
        if let Some(after_x) = rest.strip_prefix('x') {
            let h = parse_c_i32_prefix(after_x).map(|(v, _)| v).unwrap_or(0);
            (w, h)
        } else {
            (w, 0)
        }
    }
}

/// Base HLS tag without value (`hls::playlist::Tag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Tag {
    tag_type: i32,
}

impl Tag {
    pub const EXTXDISCONTINUITY: i32 = 0;
    pub const EXTXENDLIST: i32 = 1;
    pub const EXTXIFRAMESONLY: i32 = 2;

    pub const fn new(tag_type: i32) -> Self {
        Self { tag_type }
    }

    pub const fn get_type(&self) -> i32 {
        self.tag_type
    }
}

/// HLS tag carrying a single unnamed attribute value (`hls::playlist::SingleValueTag`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SingleValueTag {
    tag_type: i32,
    attr: Attribute,
}

impl SingleValueTag {
    pub const URI: i32 = 10;
    pub const EXTXVERSION: i32 = 11;
    pub const EXTXBYTERANGE: i32 = 12;
    pub const EXTXPROGRAMDATETIME: i32 = 13;
    pub const EXTXTARGETDURATION: i32 = 14;
    pub const EXTXMEDIASEQUENCE: i32 = 15;
    pub const EXTXDISCONTINUITYSEQUENCE: i32 = 16;
    pub const EXTXPLAYLISTTYPE: i32 = 17;

    pub fn new(tag_type: i32, value: impl Into<String>) -> Self {
        Self {
            tag_type,
            attr: Attribute::new("", value),
        }
    }

    pub const fn get_type(&self) -> i32 {
        self.tag_type
    }

    pub const fn get_value(&self) -> &Attribute {
        &self.attr
    }
}

/// HLS tag carrying key/value attribute pairs (`hls::playlist::AttributesTag`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AttributesTag {
    tag_type: i32,
    attributes: Vec<Attribute>,
}

impl AttributesTag {
    pub const EXTXKEY: i32 = 20;
    pub const EXTXMAP: i32 = 21;
    pub const EXTXMEDIA: i32 = 22;
    pub const EXTXSTART: i32 = 23;
    pub const EXTXSTREAMINF: i32 = 24;
    pub const EXTXSESSIONKEY: i32 = 25;

    pub fn new(tag_type: i32, value: &str) -> Self {
        let mut tag = Self {
            tag_type,
            attributes: Vec::new(),
        };
        tag.parse_attributes(value);
        tag
    }

    pub const fn get_type(&self) -> i32 {
        self.tag_type
    }

    pub fn get_attribute_by_name(&self, name: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|attr| attr.name == name)
    }

    pub fn add_attribute(&mut self, attr: Attribute) {
        self.attributes.push(attr);
    }

    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    pub fn parse_attributes(&mut self, field: &str) {
        let bytes = field.as_bytes();
        let mut pos = 0;

        while pos < bytes.len() {
            let mut name_buf = Vec::new();
            while pos < bytes.len() {
                let b = bytes[pos];
                if b.is_ascii_uppercase() || b == b'-' {
                    name_buf.push(b);
                    pos += 1;
                } else if b == b'=' {
                    pos += 1;
                    break;
                } else {
                    pos += 1;
                }
            }

            let mut val_buf = Vec::new();
            let mut quoted = false;
            while pos < bytes.len() {
                let b = bytes[pos];
                if b == b'\\' && quoted {
                    pos += 1;
                    if pos < bytes.len() {
                        val_buf.push(bytes[pos]);
                        pos += 1;
                    }
                    continue;
                } else if b == b',' && !quoted {
                    pos += 1;
                    break;
                } else if b == b'"' {
                    quoted = !quoted;
                    val_buf.push(b);
                    pos += 1;
                    if !quoted {
                        break;
                    }
                    continue;
                } else if !quoted && !(b'-'..=b'z').contains(&b) {
                    pos += 1;
                    continue;
                }

                val_buf.push(b);
                pos += 1;
            }

            if !name_buf.is_empty() {
                let attr_name = String::from_utf8_lossy(&name_buf).into_owned();
                let attr_val = String::from_utf8_lossy(&val_buf).into_owned();
                self.attributes.push(Attribute::new(attr_name, attr_val));
            }
        }
    }
}

/// HLS `EXTINF` tag parsing positional duration and title values (`hls::playlist::ValuesListTag`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ValuesListTag {
    inner: AttributesTag,
}

impl ValuesListTag {
    pub const EXTINF: i32 = 30;

    pub fn new(tag_type: i32, value: &str) -> Self {
        let mut tag = Self {
            inner: AttributesTag {
                tag_type,
                attributes: Vec::new(),
            },
        };
        tag.parse_attributes(value);
        tag
    }

    pub const fn get_type(&self) -> i32 {
        self.inner.get_type()
    }

    pub fn get_attribute_by_name(&self, name: &str) -> Option<&Attribute> {
        self.inner.get_attribute_by_name(name)
    }

    pub fn add_attribute(&mut self, attr: Attribute) {
        self.inner.add_attribute(attr);
    }

    pub fn attributes(&self) -> &[Attribute] {
        self.inner.attributes()
    }

    pub const fn as_attributes_tag(&self) -> &AttributesTag {
        &self.inner
    }

    pub fn parse_attributes(&mut self, field: &str) {
        if let Some(pos) = field.find(',') {
            self.add_attribute(Attribute::new("DURATION", &field[..pos]));
            // Upstream `Tags.cpp` stores `field.substr(pos)` starting at the comma.
            self.add_attribute(Attribute::new("TITLE", &field[pos..]));
        } else {
            self.add_attribute(Attribute::new("DURATION", field));
        }
    }
}

/// Polymorphic parsed HLS tag returned by [`TagFactory::create_tag_by_name`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ParsedTag {
    Simple(Tag),
    SingleValue(SingleValueTag),
    Attributes(AttributesTag),
    ValuesList(ValuesListTag),
}

impl ParsedTag {
    pub const fn get_type(&self) -> i32 {
        match self {
            Self::Simple(t) => t.get_type(),
            Self::SingleValue(t) => t.get_type(),
            Self::Attributes(t) => t.get_type(),
            Self::ValuesList(t) => t.get_type(),
        }
    }

    pub const fn as_single_value(&self) -> Option<&SingleValueTag> {
        match self {
            Self::SingleValue(t) => Some(t),
            _ => None,
        }
    }

    pub const fn as_attributes(&self) -> Option<&AttributesTag> {
        match self {
            Self::Attributes(t) => Some(t),
            Self::ValuesList(t) => Some(t.as_attributes_tag()),
            _ => None,
        }
    }

    pub const fn as_values_list(&self) -> Option<&ValuesListTag> {
        match self {
            Self::ValuesList(t) => Some(t),
            _ => None,
        }
    }
}

/// Factory constructing HLS playlist tags and attributes (`hls::playlist::TagFactory`).
pub struct TagFactory;

impl TagFactory {
    pub fn create_tag_by_name(name: &str, value: &str) -> Option<ParsedTag> {
        let tag_type = match name {
            "EXT-X-BYTERANGE" => SingleValueTag::EXTXBYTERANGE,
            "EXT-X-DISCONTINUITY" => Tag::EXTXDISCONTINUITY,
            "EXT-X-KEY" => AttributesTag::EXTXKEY,
            "EXT-X-MAP" => AttributesTag::EXTXMAP,
            "EXT-X-PROGRAM-DATE-TIME" => SingleValueTag::EXTXPROGRAMDATETIME,
            "EXT-X-TARGETDURATION" => SingleValueTag::EXTXTARGETDURATION,
            "EXT-X-MEDIA-SEQUENCE" => SingleValueTag::EXTXMEDIASEQUENCE,
            "EXT-X-DISCONTINUITY-SEQUENCE" => SingleValueTag::EXTXDISCONTINUITYSEQUENCE,
            "EXT-X-ENDLIST" => Tag::EXTXENDLIST,
            "EXT-X-PLAYLIST-TYPE" => SingleValueTag::EXTXPLAYLISTTYPE,
            "EXT-X-I-FRAMES-ONLY" => Tag::EXTXIFRAMESONLY,
            "EXT-X-MEDIA" => AttributesTag::EXTXMEDIA,
            "EXT-X-START" => AttributesTag::EXTXSTART,
            "EXT-X-STREAM-INF" => AttributesTag::EXTXSTREAMINF,
            "EXT-X-SESSION-KEY" => AttributesTag::EXTXSESSIONKEY,
            "EXTINF" => ValuesListTag::EXTINF,
            "" => SingleValueTag::URI,
            _ => return None,
        };

        match tag_type {
            Tag::EXTXDISCONTINUITY | Tag::EXTXENDLIST | Tag::EXTXIFRAMESONLY => {
                Some(ParsedTag::Simple(Tag::new(tag_type)))
            }
            SingleValueTag::URI
            | SingleValueTag::EXTXVERSION
            | SingleValueTag::EXTXBYTERANGE
            | SingleValueTag::EXTXPROGRAMDATETIME
            | SingleValueTag::EXTXTARGETDURATION
            | SingleValueTag::EXTXMEDIASEQUENCE
            | SingleValueTag::EXTXDISCONTINUITYSEQUENCE
            | SingleValueTag::EXTXPLAYLISTTYPE => {
                Some(ParsedTag::SingleValue(SingleValueTag::new(tag_type, value)))
            }
            ValuesListTag::EXTINF => {
                Some(ParsedTag::ValuesList(ValuesListTag::new(tag_type, value)))
            }
            AttributesTag::EXTXKEY
            | AttributesTag::EXTXSESSIONKEY
            | AttributesTag::EXTXMAP
            | AttributesTag::EXTXMEDIA
            | AttributesTag::EXTXSTART
            | AttributesTag::EXTXSTREAMINF => {
                Some(ParsedTag::Attributes(AttributesTag::new(tag_type, value)))
            }
            _ => None,
        }
    }

    pub fn create_attribute_by_name(name: &str) -> Attribute {
        Attribute::new(name, "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribute_parsers_match_hls_formats() {
        let dec = Attribute::new("BANDWIDTH", "1280000");
        assert_eq!(dec.decimal(), 1_280_000);
        assert_eq!(Attribute::new("BANDWIDTH", "bad").decimal(), 0);

        let fp = Attribute::new("FRAME-RATE", "29.970");
        assert!((fp.floating_point() - 29.97).abs() < 1e-9);

        let hex = Attribute::new("IV", "0x01020aff");
        assert_eq!(hex.hex_sequence(), vec![0x01, 0x02, 0x0a, 0xff]);
        assert!(Attribute::new("IV", "1234").hex_sequence().is_empty());

        let range = Attribute::new("BYTERANGE", "1024@512");
        assert_eq!(range.get_byte_range(), (Some(512), 1024));
        assert_eq!(Attribute::new("BYTERANGE", "2048").get_byte_range(), (None, 2048));
        assert_eq!(Attribute::new("BYTERANGE", "2048@").get_byte_range(), (None, 0));

        let res = Attribute::new("RESOLUTION", "1920x1080");
        assert_eq!(res.get_resolution(), (1920, 1080));
        assert_eq!(Attribute::new("RESOLUTION", "bad").get_resolution(), (0, 0));
    }

    #[test]
    fn quoted_string_unescapes_properly() {
        let quoted = Attribute::new("URI", "\"seg\\\"1\\\\.ts\"");
        assert_eq!(quoted.quoted_string(), "seg\"1\\.ts");
        assert_eq!(quoted.unescape_quotes().value, "seg\"1\\.ts");

        let unquoted = Attribute::new("METHOD", "AES-128");
        assert_eq!(unquoted.quoted_string(), "AES-128");
        assert_eq!(Attribute::new("EMPTY", "\"").quoted_string(), "");
    }

    #[test]
    fn attributes_tag_parses_key_value_list() {
        let tag = AttributesTag::new(
            AttributesTag::EXTXSTREAMINF,
            "BANDWIDTH=1280000,RESOLUTION=1280x720,CODECS=\"avc1.4d401f,mp4a.40.2\"",
        );
        assert_eq!(tag.get_type(), AttributesTag::EXTXSTREAMINF);
        assert_eq!(tag.get_attribute_by_name("BANDWIDTH").unwrap().decimal(), 1_280_000);
        assert_eq!(
            tag.get_attribute_by_name("RESOLUTION").unwrap().get_resolution(),
            (1280, 720)
        );
        assert_eq!(
            tag.get_attribute_by_name("CODECS").unwrap().quoted_string(),
            "avc1.4d401f,mp4a.40.2"
        );
        assert!(tag.get_attribute_by_name("MISSING").is_none());
    }

    #[test]
    fn tag_factory_creates_expected_variants() {
        let endlist = TagFactory::create_tag_by_name("EXT-X-ENDLIST", "").unwrap();
        assert_eq!(endlist.get_type(), Tag::EXTXENDLIST);
        assert_eq!(TagType::try_from(endlist.get_type()), Ok(TagType::ExtXEndList));

        let uri = TagFactory::create_tag_by_name("", "chunk_01.ts").unwrap();
        assert_eq!(uri.get_type(), SingleValueTag::URI);
        assert_eq!(uri.as_single_value().unwrap().get_value().value, "chunk_01.ts");

        let extinf = TagFactory::create_tag_by_name("EXTINF", "6.006,Segment Title").unwrap();
        let vl = extinf.as_values_list().unwrap();
        assert_eq!(vl.get_type(), ValuesListTag::EXTINF);
        assert!((vl.get_attribute_by_name("DURATION").unwrap().floating_point() - 6.006).abs() < 1e-9);
        assert_eq!(vl.get_attribute_by_name("TITLE").unwrap().value, ",Segment Title");

        assert!(TagFactory::create_tag_by_name("EXT-X-UNKNOWN", "").is_none());
        assert_eq!(TagFactory::create_attribute_by_name("URI"), Attribute::new("URI", ""));
    }
}
