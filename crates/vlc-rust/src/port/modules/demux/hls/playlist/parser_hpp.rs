//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/playlist/Parser.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/hls/playlist/Parser.hpp`
//! - Copyright © 2015 - VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::io::BufRead;
use std::sync::Arc;

use crate::prelude::*;

/// Helper function matching `vlc_ureduce`: reduces a fraction `num / den` to lowest terms
/// and optionally clamps the denominator to `max_den` (when `max_den > 0`).
pub fn vlc_ureduce(num: u64, den: u64, max_den: u64) -> VlcRational {
    if den == 0 {
        return VlcRational::new(if num == 0 { 0 } else { 1 }, 0);
    }
    if num == 0 {
        return VlcRational::new(0, 1);
    }

    let mut a = num;
    let mut b = den;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    let gcd = a.max(1);
    let mut rn = num / gcd;
    let mut rd = den / gcd;

    if max_den > 0 && rd > max_den {
        let scaled = ((rn as f64 / rd as f64) * max_den as f64).round() as u64;
        rn = scaled;
        rd = max_den;
        let mut x = rn;
        let mut y = rd;
        while y != 0 {
            let r = x % y;
            x = y;
            y = r;
        }
        let g = x.max(1);
        rn /= g;
        rd /= g;
    }

    VlcRational::new(
        u32::try_from(rn).unwrap_or(u32::MAX),
        u32::try_from(rd).unwrap_or(u32::MAX),
    )
}

/// Adaptive timescale helper (`adaptive::Timescale`).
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

    pub fn to_scaled(self, tick: VlcTick) -> VlcTick {
        if self.scale == CLOCK_FREQ as u64 {
            tick
        } else {
            ((tick as i128 * self.scale as i128) / CLOCK_FREQ as i128) as VlcTick
        }
    }

    pub fn to_time(self, scaled: VlcTick) -> VlcTick {
        if self.scale == 0 || self.scale == CLOCK_FREQ as u64 {
            scaled
        } else {
            ((scaled as i128 * CLOCK_FREQ as i128) / self.scale as i128) as VlcTick
        }
    }
}

/// Adaptation set role (`adaptive::playlist::Role::Value`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Role {
    #[default]
    Main,
    Alternate,
    Supplementary,
    Commentary,
    Dub,
    Subtitle,
    Caption,
}

/// Stream container/format classification (`adaptive::StreamFormat::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormat {
    #[default]
    Unknown,
    Mpeg2Ts,
    Mp4,
    WebVtt,
    PackedAudio,
    Unsupported,
}

/// Optional byte range `(offset, length)` (`hls::playlist::ByteRange`).
pub type ByteRange = (Option<usize>, usize);

/// Playlist resolver callback type used by `SharedResources` to fetch sub-playlists.
pub type PlaylistFetcher = Arc<dyn Fn(&str) -> VlcResult<String> + Send + Sync>;

/// Shared adaptive resources (`adaptive::SharedResources`).
#[derive(Clone, Default)]
pub struct SharedResources {
    pub preloaded_keys: Vec<String>,
    pub playlist_fetcher: Option<PlaylistFetcher>,
}

impl std::fmt::Debug for SharedResources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedResources")
            .field("preloaded_keys", &self.preloaded_keys)
            .field("has_playlist_fetcher", &self.playlist_fetcher.is_some())
            .finish()
    }
}

impl SharedResources {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_fetcher(fetcher: PlaylistFetcher) -> Self {
        Self {
            preloaded_keys: Vec::new(),
            playlist_fetcher: Some(fetcher),
        }
    }

    pub fn register_key(&mut self, uri: impl Into<String>) {
        let u = uri.into();
        if !u.is_empty() && !self.preloaded_keys.contains(&u) {
            self.preloaded_keys.push(u);
        }
    }
}

/// Forward-declared adaptive segment template (`adaptive::playlist::SegmentTemplate`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentTemplate {
    pub media_template: String,
    pub initialization_template: String,
    pub start_number: u64,
    pub timescale: u64,
}

/// Forward-declared adaptive segment information (`adaptive::playlist::SegmentInformation`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentInformation {
    pub base_url: Option<String>,
    pub timescale: Timescale,
    pub segment_template: Option<SegmentTemplate>,
}

/// Encryption method for HLS segments (`CommonEncryption::Method`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EncryptionMethod {
    #[default]
    None,
    Aes128,
    SampleAes,
}

/// Encryption parameters parsed from `#EXT-X-KEY` / `#EXT-X-SESSION-KEY`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EncryptionInfo {
    pub method: EncryptionMethod,
    pub uri: String,
    pub iv: Vec<u8>,
}

/// Initialization segment (`InitSegment`, `#EXT-X-MAP`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InitSegment {
    pub source_url: String,
    pub byte_range: Option<(usize, usize)>,
}

/// Media segment (`hls::playlist::HLSSegment`).
#[derive(Debug, Clone, PartialEq)]
pub struct HLSSegment {
    pub sequence_number: u64,
    pub source_url: String,
    pub duration: VlcTick,
    pub start_time: VlcTick,
    pub display_time: VlcTick,
    pub byte_range: Option<(usize, usize)>,
    pub discontinuity: bool,
    pub discontinuity_sequence: u64,
    pub encryption: EncryptionInfo,
}

impl HLSSegment {
    pub fn new(sequence_number: u64) -> Self {
        Self {
            sequence_number,
            source_url: String::new(),
            duration: 0,
            start_time: 0,
            display_time: VLC_TICK_INVALID,
            byte_range: None,
            discontinuity: false,
            discontinuity_sequence: 0,
            encryption: EncryptionInfo::default(),
        }
    }
}

/// Segment list attached to an `HLSRepresentation`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SegmentList {
    pub relative_timestamps: bool,
    pub initialisation_segment: Option<InitSegment>,
    pub segments: Vec<HLSSegment>,
}

/// Representation inside an adaptation set (`hls::playlist::HLSRepresentation`).
#[derive(Debug, Clone, PartialEq)]
pub struct HLSRepresentation {
    pub id: String,
    pub playlist_url: String,
    pub base_url: Option<String>,
    pub timescale: Timescale,
    pub bandwidth: u64,
    pub width: u32,
    pub height: u32,
    pub frame_rate: Option<VlcRational>,
    pub codecs: Vec<String>,
    pub channels_count: u32,
    pub stream_format: StreamFormat,
    pub target_duration: u64,
    pub loaded: bool,
    pub live: bool,
    pub next_update_scheduled: bool,
    pub segment_list: SegmentList,
    pub segments_duration: VlcTick,
}

impl Default for HLSRepresentation {
    fn default() -> Self {
        Self {
            id: String::new(),
            playlist_url: String::new(),
            base_url: None,
            timescale: Timescale::default(),
            bandwidth: 0,
            width: 0,
            height: 0,
            frame_rate: None,
            codecs: Vec::new(),
            channels_count: 0,
            stream_format: StreamFormat::Unknown,
            target_duration: 0,
            loaded: false,
            live: false,
            next_update_scheduled: false,
            segment_list: SegmentList::default(),
            segments_duration: 0,
        }
    }
}

impl HLSRepresentation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_codec(&mut self, codec: impl Into<String>) {
        let c = codec.into();
        if !c.is_empty() && !self.codecs.contains(&c) {
            self.codecs.push(c);
        }
    }
}

/// Adaptation set (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BaseAdaptationSet {
    pub id: Option<String>,
    pub description: String,
    pub lang: String,
    pub role: Role,
    pub segment_info: SegmentInformation,
    pub representations: Vec<HLSRepresentation>,
}

impl BaseAdaptationSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_representation(&mut self, rep: HLSRepresentation) {
        self.representations.push(rep);
    }
}

/// Parsed M3U8 playlist container (`hls::playlist::M3U8`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct M3U8 {
    pub playlist_url: String,
    pub base_url: String,
    pub duration: VlcTick,
    pub presentation_start_offset: VlcTick,
    pub is_master: bool,
    pub adaptation_sets: Vec<BaseAdaptationSet>,
    pub session_encryption: Option<EncryptionInfo>,
}

impl M3U8 {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_adaptation_set(&mut self, set: BaseAdaptationSet) {
        self.adaptation_sets.push(set);
    }
}

/// Attribute key/value pair (`hls::playlist::Attribute`).
#[derive(Debug, Clone, Eq, PartialEq)]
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

    pub fn quoted_string(&self) -> String {
        let trimmed = self.value.trim();
        if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
            trimmed[1..trimmed.len() - 1].to_string()
        } else {
            trimmed.to_string()
        }
    }

    pub fn unescape_quotes(&self) -> Self {
        Self::new(&self.name, self.quoted_string())
    }

    pub fn decimal(&self) -> u64 {
        self.quoted_string().trim().parse::<u64>().unwrap_or(0)
    }

    pub fn floating_point(&self) -> f64 {
        self.quoted_string().trim().parse::<f64>().unwrap_or(0.0)
    }

    pub fn get_resolution(&self) -> (u32, u32) {
        let s = self.quoted_string();
        if let Some((w, h)) = s.split_once('x').or_else(|| s.split_once('X')) {
            let width = w.trim().parse::<u32>().unwrap_or(0);
            let height = h.trim().parse::<u32>().unwrap_or(0);
            return (width, height);
        }
        (0, 0)
    }

    pub fn get_byte_range(&self) -> ByteRange {
        let s = self.quoted_string();
        if let Some((len_str, off_str)) = s.split_once('@') {
            let len = len_str.trim().parse::<usize>().unwrap_or(0);
            let off = off_str.trim().parse::<usize>().ok();
            (off, len)
        } else {
            let len = s.trim().parse::<usize>().unwrap_or(0);
            (None, len)
        }
    }

    pub fn hex_sequence(&self) -> Vec<u8> {
        let raw = self.quoted_string();
        let hex = raw
            .strip_prefix("0x")
            .or_else(|| raw.strip_prefix("0X"))
            .unwrap_or(&raw);
        let mut bytes = Vec::with_capacity(hex.len() / 2);
        let chars: Vec<char> = hex.chars().collect();
        let mut i = 0;
        if chars.len() % 2 == 1 {
            if let Some(d) = chars[0].to_digit(16) {
                bytes.push(d as u8);
            }
            i = 1;
        }
        while i + 1 < chars.len() {
            if let (Some(hi), Some(lo)) = (chars[i].to_digit(16), chars[i + 1].to_digit(16)) {
                bytes.push(((hi << 4) | lo) as u8);
            }
            i += 2;
        }
        bytes
    }
}

/// Tag classification mirroring `Tag`, `SingleValueTag`, `AttributesTag`, and `ValuesListTag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TagKind {
    ExtXDiscontinuity,
    ExtXEndList,
    ExtXIFramesOnly,
    Uri,
    ExtXVersion,
    ExtXByteRange,
    ExtXProgramDateTime,
    ExtXTargetDuration,
    ExtXMediaSequence,
    ExtXDiscontinuitySequence,
    ExtXPlaylistType,
    ExtXKey,
    ExtXMap,
    ExtXMedia,
    ExtXStart,
    ExtXStreamInf,
    ExtXSessionKey,
    ExtInf,
}

/// Tag holding parsed attributes (`hls::playlist::AttributesTag`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AttributesTag {
    pub kind: TagKind,
    pub attributes: Vec<Attribute>,
}

impl AttributesTag {
    pub fn new(kind: TagKind) -> Self {
        Self {
            kind,
            attributes: Vec::new(),
        }
    }

    pub fn from_attribute_list(kind: TagKind, raw: &str) -> Self {
        let mut tag = Self::new(kind);
        tag.parse_attributes(raw);
        tag
    }

    pub fn get_attribute_by_name(&self, name: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|a| a.name == name)
    }

    pub fn add_attribute(&mut self, attr: Attribute) {
        self.attributes.push(attr);
    }

    fn parse_attributes(&mut self, raw: &str) {
        if self.kind == TagKind::ExtInf {
            let trimmed = raw.trim();
            if let Some((dur, title)) = trimmed.split_once(',') {
                self.attributes
                    .push(Attribute::new("DURATION", dur.trim()));
                let t = title.trim();
                if !t.is_empty() {
                    self.attributes.push(Attribute::new("TITLE", t));
                }
            } else if !trimmed.is_empty() {
                self.attributes.push(Attribute::new("DURATION", trimmed));
            }
            return;
        }

        let bytes = raw.as_bytes();
        let len = bytes.len();
        let mut i = 0;

        while i < len {
            while i < len && (bytes[i] == b',' || bytes[i].is_ascii_whitespace()) {
                i += 1;
            }
            if i >= len {
                break;
            }

            let name_start = i;
            while i < len && bytes[i] != b'=' && bytes[i] != b',' {
                i += 1;
            }
            let name = raw[name_start..i].trim();
            if i >= len || bytes[i] != b'=' {
                if i < len && bytes[i] == b',' {
                    i += 1;
                }
                continue;
            }
            i += 1; // skip '='

            let val_start = i;
            let value = if i < len && bytes[i] == b'"' {
                i += 1;
                while i < len {
                    if bytes[i] == b'\\' && i + 1 < len {
                        i += 2;
                    } else if bytes[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
                raw[val_start..i].trim()
            } else {
                while i < len && bytes[i] != b',' {
                    i += 1;
                }
                raw[val_start..i].trim()
            };

            if !name.is_empty() {
                self.attributes.push(Attribute::new(name, value));
            }
        }
    }
}

/// Unified parsed playlist tag (`hls::playlist::Tag`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Tag {
    Simple(TagKind),
    SingleValue { kind: TagKind, value: Attribute },
    Attributes(AttributesTag),
}

impl Tag {
    pub fn kind(&self) -> TagKind {
        match self {
            Self::Simple(k) => *k,
            Self::SingleValue { kind, .. } => *kind,
            Self::Attributes(a) => a.kind,
        }
    }

    pub fn as_attributes(&self) -> Option<&AttributesTag> {
        match self {
            Self::Attributes(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_attributes_mut(&mut self) -> Option<&mut AttributesTag> {
        match self {
            Self::Attributes(a) => Some(a),
            _ => None,
        }
    }

    pub fn single_value(&self) -> Option<&Attribute> {
        match self {
            Self::SingleValue { value, .. } => Some(value),
            _ => None,
        }
    }
}

/// HLS M3U8 playlist parser (`hls::playlist::M3U8Parser`).
///
/// Mirrors the public and private API surface declared in
/// `modules/demux/hls/playlist/Parser.hpp`.
#[derive(Debug, Clone, Default)]
pub struct M3U8Parser {
    resources: SharedResources,
}

impl M3U8Parser {
    /// Constructs a new `M3U8Parser` bound to shared adaptive resources.
    pub fn new(resources: SharedResources) -> Self {
        Self { resources }
    }

    /// Returns a reference to the associated `SharedResources`.
    pub fn resources(&self) -> &SharedResources {
        &self.resources
    }

    /// Parses an M3U8 playlist from a buffered reader and returns a populated `M3U8`.
    pub fn parse(&self, stream: &mut dyn BufRead, playlist_url: &str) -> VlcResult<M3U8> {
        let mut first_line = String::new();
        let read = stream
            .read_line(&mut first_line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if read == 0 {
            return Err(VlcError::InvalidArg("empty playlist stream".to_string()));
        }
        let trimmed_first = first_line.trim_end_matches(['\r', '\n']);
        match trimmed_first.strip_prefix("#EXTM3U") {
            Some(rest) if rest.chars().next().is_none_or(|c| c.is_whitespace()) => {}
            _ => return Err(VlcError::InvalidArg("missing #EXTM3U header".to_string())),
        }

        let mut playlist = M3U8::new();
        playlist.playlist_url = playlist_url.to_string();
        if !playlist_url.is_empty() {
            playlist.base_url = directory_base(playlist_url);
        }

        let tags_list = self.parse_entries(stream)?;
        let stream_info_tags: Vec<&AttributesTag> = tags_list
            .iter()
            .filter_map(|t| match t {
                Tag::Attributes(a) if a.kind == TagKind::ExtXStreamInf => Some(a),
                _ => None,
            })
            .collect();

        let is_master = !stream_info_tags.is_empty();
        playlist.is_master = is_master;

        if is_master {
            if let Some(session_key) = tags_list.iter().find_map(|t| match t {
                Tag::Attributes(a) if a.kind == TagKind::ExtXSessionKey => Some(a),
                _ => None,
            }) {
                let mut enc = EncryptionInfo::default();
                if parse_encryption(session_key, playlist_url, &mut enc) && !enc.uri.is_empty() {
                    playlist.session_encryption = Some(enc);
                }
            }

            let media_tags: Vec<&AttributesTag> = tags_list
                .iter()
                .filter_map(|t| match t {
                    Tag::Attributes(a) if a.kind == TagKind::ExtXMedia => Some(a),
                    _ => None,
                })
                .collect();

            struct StreamInfoEntry<'a> {
                tag: &'a AttributesTag,
                uri: String,
                codecs: Vec<(EsCategory, String)>,
                rep_index: Option<usize>,
            }

            struct MediaInfoEntry<'a> {
                tag: &'a AttributesTag,
                uri: String,
                group: String,
            }

            let mut groups_map: HashMap<String, HashMap<String, usize>> = HashMap::new();
            let mut media_infos: Vec<MediaInfoEntry<'_>> = Vec::new();
            for mtag in media_tags {
                let Some(group_attr) = mtag.get_attribute_by_name("GROUP-ID") else {
                    continue;
                };
                let uri = mtag
                    .get_attribute_by_name("URI")
                    .map(Attribute::quoted_string)
                    .unwrap_or_default();
                let group = group_attr.quoted_string();
                groups_map.entry(group.clone()).or_default();
                media_infos.push(MediaInfoEntry {
                    tag: mtag,
                    uri,
                    group,
                });
            }

            let type_cats = [
                ("AUDIO", EsCategory::Audio),
                ("VIDEO", EsCategory::Video),
                ("SUBTITLES", EsCategory::Spu),
            ];

            let mut stream_info_list: Vec<StreamInfoEntry<'_>> = Vec::new();
            for stag in stream_info_tags {
                let Some(uri_attr) = stag.get_attribute_by_name("URI") else {
                    continue;
                };
                let uri = uri_attr.quoted_string();
                let mut codecs: Vec<(EsCategory, String)> = Vec::new();

                if let Some(codecs_attr) = stag.get_attribute_by_name("CODECS") {
                    for raw_codec in codecs_attr.quoted_string().split(',') {
                        let codec = raw_codec.trim();
                        if !codec.is_empty() {
                            codecs.push((classify_codec_category(codec), codec.to_string()));
                        }
                    }

                    let mut media_codecs = Vec::new();
                    for (attr_name, cat) in type_cats {
                        if let Some(group_attr) = stag.get_attribute_by_name(attr_name) {
                            if let Some((_, c_name)) = codecs.iter().find(|(c, _)| *c == cat) {
                                if let Some(stats) = groups_map.get_mut(&group_attr.quoted_string())
                                {
                                    *stats.entry(c_name.clone()).or_insert(0) += 1;
                                    media_codecs.push(c_name.clone());
                                }
                            }
                        }
                    }

                    for mc in media_codecs {
                        if codecs.len() > 1 {
                            let mut remaining = codecs.len();
                            codecs.retain(|(_, c)| {
                                if *c == mc && remaining > 1 {
                                    remaining -= 1;
                                    false
                                } else {
                                    true
                                }
                            });
                        }
                    }

                    let mut seen_cats = Vec::new();
                    codecs.retain(|(cat, _)| {
                        if seen_cats.contains(cat) {
                            false
                        } else {
                            seen_cats.push(*cat);
                            true
                        }
                    });
                }

                stream_info_list.push(StreamInfoEntry {
                    tag: stag,
                    uri,
                    codecs,
                    rep_index: None,
                });
            }

            let mut main_set = BaseAdaptationSet::new();
            for info in &mut stream_info_list {
                if info.uri.is_empty() {
                    continue;
                }
                let mut rep = Self::create_representation(&main_set, info.tag);
                for (_, codec) in &info.codecs {
                    rep.add_codec(codec.clone());
                }
                if main_set.description.is_empty() {
                    if let Some(name_attr) = info.tag.get_attribute_by_name("NAME") {
                        main_set.description = name_attr.quoted_string();
                    }
                }
                info.rep_index = Some(main_set.representations.len());
                main_set.add_representation(rep);
            }

            let mut sets_to_add: Vec<BaseAdaptationSet> = Vec::new();
            let has_main_set = !main_set.representations.is_empty();
            if has_main_set {
                sets_to_add.push(main_set);
            }

            for minfo in media_infos {
                let Some(type_attr) = minfo.tag.get_attribute_by_name("TYPE") else {
                    continue;
                };
                let media_type = type_attr.value.as_str();
                let matched_idx = if !minfo.uri.is_empty() {
                    stream_info_list
                        .iter()
                        .position(|si| si.uri == minfo.uri)
                } else {
                    None
                };

                if minfo.uri.is_empty() || matched_idx.is_some() {
                    if (media_type == "AUDIO" || media_type == "VIDEO") && has_main_set {
                        for (idx, si) in stream_info_list.iter().enumerate() {
                            if let Some(m) = matched_idx {
                                if m != idx {
                                    continue;
                                }
                            }
                            if let Some(g_attr) = si.tag.get_attribute_by_name(media_type) {
                                if g_attr.quoted_string() == minfo.group {
                                    if let Some(rep_idx) = si.rep_index {
                                        Self::fill_adaptset_from_mediainfo(
                                            minfo.tag,
                                            media_type,
                                            &minfo.group,
                                            &mut sets_to_add[0],
                                        );
                                        Self::fill_representation_from_mediainfo(
                                            minfo.tag,
                                            media_type,
                                            &mut sets_to_add[0].representations[rep_idx],
                                        );
                                    }
                                }
                            }
                        }
                    }
                } else {
                    let mut alt_set = BaseAdaptationSet::new();
                    Self::fill_adaptset_from_mediainfo(
                        minfo.tag,
                        media_type,
                        &minfo.group,
                        &mut alt_set,
                    );
                    let mut rep = Self::create_representation(&alt_set, minfo.tag);
                    Self::fill_representation_from_mediainfo(minfo.tag, media_type, &mut rep);

                    if let Some(codec_stats) = groups_map.get(&minfo.group) {
                        for codec_name in codec_stats.keys() {
                            let c_cat = classify_codec_category(codec_name);
                            if type_cats
                                .iter()
                                .any(|(t_name, t_cat)| c_cat == *t_cat && media_type == *t_name)
                            {
                                rep.add_codec(codec_name.clone());
                            }
                        }
                    }

                    alt_set.add_representation(rep);
                    sets_to_add.push(alt_set);
                }
            }

            let mut next_id = 1u64;
            for mut set in sets_to_add {
                if set.id.is_none() {
                    set.id = Some(next_id.to_string());
                    next_id += 1;
                }
                playlist.add_adaptation_set(set);
            }
        } else {
            let mut adapt_set = BaseAdaptationSet::new();
            let mut tag = AttributesTag::new(TagKind::ExtXStreamInf);
            tag.add_attribute(Attribute::new("URI", playlist_url));
            self.create_and_fill_representation(&mut adapt_set, &tag, &tags_list);
            if let Some(first_rep) = adapt_set.representations.first_mut() {
                first_rep.next_update_scheduled = true;
                if !first_rep.live && first_rep.segments_duration > playlist.duration {
                    playlist.duration = first_rep.segments_duration;
                }
                playlist.add_adaptation_set(adapt_set);
            }
        }

        if let Some(xstart) = tags_list.iter().find_map(|t| match t {
            Tag::Attributes(a) if a.kind == TagKind::ExtXStart => Some(a),
            _ => None,
        }) {
            if let Some(offset_attr) = xstart.get_attribute_by_name("TIME-OFFSET") {
                let offset_sec = offset_attr.floating_point();
                let offset_ticks = (offset_sec * CLOCK_FREQ as f64).round() as VlcTick;
                if offset_sec > 0.0 && offset_ticks <= playlist.duration {
                    playlist.presentation_start_offset = offset_ticks;
                } else if offset_sec < 0.0 && (-offset_ticks) <= playlist.duration {
                    playlist.presentation_start_offset = playlist.duration + offset_ticks;
                }
            }
        }

        Ok(playlist)
    }

    /// Convenience wrapper parsing an in-memory UTF-8 playlist string.
    pub fn parse_str(&self, content: &str, playlist_url: &str) -> VlcResult<M3U8> {
        let mut cursor = std::io::Cursor::new(content.as_bytes());
        self.parse(&mut cursor, playlist_url)
    }

    /// Fetches (via `SharedResources`) and appends segments for `rep` from its playlist URI.
    pub fn append_segments_from_playlist_uri(&self, rep: &mut HLSRepresentation) -> VlcResult<bool> {
        let Some(fetcher) = &self.resources.playlist_fetcher else {
            return Ok(false);
        };
        let body = fetcher(&rep.playlist_url)?;
        let mut cursor = std::io::Cursor::new(body.as_bytes());
        let tags_list = self.parse_entries(&mut cursor)?;
        self.parse_segments(rep, &tags_list);
        Ok(true)
    }

    /// Creates an `HLSRepresentation` from an `#EXT-X-STREAM-INF` or `#EXT-X-MEDIA` tag.
    fn create_representation(
        _adapt_set: &BaseAdaptationSet,
        tag: &AttributesTag,
    ) -> HLSRepresentation {
        let uri_attr = tag.get_attribute_by_name("URI");
        let bw_attr = tag
            .get_attribute_by_name("AVERAGE-BANDWIDTH")
            .or_else(|| tag.get_attribute_by_name("BANDWIDTH"));
        let res_attr = tag.get_attribute_by_name("RESOLUTION");

        let mut rep = HLSRepresentation::new();
        rep.timescale = Timescale::new(CLOCK_FREQ as u64);

        if let Some(ua) = uri_attr {
            let uri = if tag.kind == TagKind::ExtXMedia {
                ua.quoted_string()
            } else {
                ua.value.clone()
            };
            rep.id = uri.clone();
            rep.playlist_url = uri.clone();
            if uri.contains('/') {
                let dir = get_directory_path(&uri);
                if !dir.is_empty() {
                    rep.base_url = Some(format!("{dir}/"));
                }
            }
        }

        if let Some(bw) = bw_attr {
            rep.bandwidth = bw.decimal();
        }

        if let Some(res) = res_attr {
            let (w, h) = res.get_resolution();
            if w > 0 && h > 0 {
                rep.width = w;
                rep.height = h;
            }
        }

        if let Some(rate_attr) = tag.get_attribute_by_name("FRAME-RATE") {
            let fps_millis = (rate_attr.floating_point() * 1000.0).round() as u64;
            rep.frame_rate = Some(vlc_ureduce(fps_millis, 1000, 0));
        }

        rep
    }

    /// Creates a representation, parses its segments, and adds it to `adapt_set`.
    fn create_and_fill_representation(
        &self,
        adapt_set: &mut BaseAdaptationSet,
        tag: &AttributesTag,
        tags_list: &[Tag],
    ) {
        let mut rep = Self::create_representation(adapt_set, tag);
        self.parse_segments(&mut rep, tags_list);
        adapt_set.add_representation(rep);
    }

    /// Populates representation properties from an `#EXT-X-MEDIA` tag.
    fn fill_representation_from_mediainfo(
        mediatag: &AttributesTag,
        media_type: &str,
        rep: &mut HLSRepresentation,
    ) {
        if media_type == "AUDIO" {
            if let Some(ch_attr) = mediatag.get_attribute_by_name("CHANNELS") {
                let first_part = ch_attr
                    .quoted_string()
                    .split('/')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                rep.channels_count = first_part.parse::<u32>().unwrap_or(0);
            }
        }

        if media_type != "AUDIO" && media_type != "VIDEO" && media_type != "SUBTITLES" {
            rep.stream_format = StreamFormat::Unsupported;
        }
    }

    /// Populates adaptation set properties from an `#EXT-X-MEDIA` tag.
    fn fill_adaptset_from_mediainfo(
        mediatag: &AttributesTag,
        media_type: &str,
        group: &str,
        alt_adapt_set: &mut BaseAdaptationSet,
    ) {
        if let Some(def_attr) = mediatag.get_attribute_by_name("DEFAULT") {
            if def_attr.value == "YES" {
                alt_adapt_set.role = Role::Main;
            } else {
                alt_adapt_set.role = Role::Alternate;
            }
        }

        if let Some(auto_attr) = mediatag.get_attribute_by_name("AUTOSELECT") {
            if auto_attr.value == "NO" && mediatag.get_attribute_by_name("DEFAULT").is_none() {
                alt_adapt_set.role = Role::Supplementary;
            }
        }

        if media_type == "SUBTITLES" {
            alt_adapt_set.role = Role::Subtitle;
        }

        if let Some(lang_attr) = mediatag.get_attribute_by_name("LANGUAGE") {
            alt_adapt_set.lang = lang_attr.quoted_string();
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

    /// Parses segment tags into an `HLSRepresentation`'s `SegmentList`.
    fn parse_segments(&self, rep: &mut HLSRepresentation, tags_list: &[Tag]) {
        let has_pdt = tags_list
            .iter()
            .any(|t| t.kind() == TagKind::ExtXProgramDateTime);
        let has_endlist = tags_list
            .last()
            .is_some_and(|t| t.kind() == TagKind::ExtXEndList);

        let mut segment_list = SegmentList {
            relative_timestamps: !has_endlist && !has_pdt,
            initialisation_segment: None,
            segments: Vec::new(),
        };
        let timescale = rep.timescale;

        rep.loaded = true;
        rep.live = !has_endlist;

        let mut total_duration: VlcTick = 0;
        let mut nz_start_time: VlcTick = 0;
        let mut abs_reference_time: VlcTick = VLC_TICK_INVALID;
        let mut sequence_number: u64 = 0;
        let mut discontinuity_sequence: u64 = 0;
        let mut discontinuity = false;
        let mut prev_byte_range_offset: usize = 0;
        let mut ctx_byterange: Option<&Attribute> = None;
        let mut ctx_extinf: Option<&AttributesTag> = None;
        let mut encryption = EncryptionInfo::default();
        let mut segments_to_append: Vec<HLSSegment> = Vec::new();

        for tag in tags_list {
            match tag.kind() {
                TagKind::ExtXMediaSequence => {
                    if let Some(v) = tag.single_value() {
                        sequence_number = v.decimal();
                    }
                }
                TagKind::ExtInf => {
                    ctx_extinf = tag.as_attributes();
                }
                TagKind::Uri => {
                    let Some(uri_val) = tag.single_value() else {
                        continue;
                    };
                    if uri_val.value.is_empty() {
                        ctx_extinf = None;
                        ctx_byterange = None;
                        continue;
                    }

                    let mut seg = HLSSegment::new(sequence_number);
                    sequence_number += 1;
                    seg.source_url = uri_val.value.clone();

                    let mut nz_duration = vlc_tick_from_sec(rep.target_duration as i64);
                    if let Some(extinf) = ctx_extinf {
                        if let Some(dur_attr) = extinf.get_attribute_by_name("DURATION") {
                            nz_duration =
                                (dur_attr.floating_point() * CLOCK_FREQ as f64).round() as VlcTick;
                        }
                        ctx_extinf = None;
                    }

                    seg.duration = timescale.to_scaled(nz_duration);
                    seg.start_time = timescale.to_scaled(nz_start_time);
                    nz_start_time += nz_duration;
                    total_duration += nz_duration;

                    if abs_reference_time != VLC_TICK_INVALID {
                        seg.display_time = abs_reference_time;
                        abs_reference_time += nz_duration;
                    }

                    if let Some(br_attr) = ctx_byterange {
                        let (opt_off, len) = br_attr.get_byte_range();
                        let offset = opt_off.unwrap_or(prev_byte_range_offset);
                        prev_byte_range_offset = offset.saturating_add(len);
                        if len > 0 {
                            seg.byte_range = Some((offset, prev_byte_range_offset - 1));
                        }
                        ctx_byterange = None;
                    }

                    seg.discontinuity_sequence = discontinuity_sequence;
                    seg.discontinuity = discontinuity;
                    discontinuity = false;

                    if encryption.method != EncryptionMethod::None {
                        seg.encryption = encryption.clone();
                    }

                    segments_to_append.push(seg);
                }
                TagKind::ExtXTargetDuration => {
                    if let Some(v) = tag.single_value() {
                        rep.target_duration = v.decimal();
                    }
                }
                TagKind::ExtXPlaylistType => {
                    if let Some(v) = tag.single_value() {
                        rep.live = !has_endlist && v.value != "VOD";
                    }
                }
                TagKind::ExtXByteRange => {
                    ctx_byterange = tag.single_value();
                }
                TagKind::ExtXProgramDateTime => {
                    if let Some(v) = tag.single_value() {
                        if let Some(utc_us) = parse_iso8601_utc_ticks(&v.value) {
                            abs_reference_time = VLC_TICK_0 + utc_us;
                            if segments_to_append
                                .last()
                                .is_some_and(|s| s.display_time == VLC_TICK_INVALID)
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
                }
                TagKind::ExtXKey => {
                    if let Some(keytag) = tag.as_attributes() {
                        parse_encryption(keytag, &rep.playlist_url, &mut encryption);
                    }
                }
                TagKind::ExtXMap => {
                    if let Some(maptag) = tag.as_attributes() {
                        if segment_list.initialisation_segment.is_none() {
                            if let Some(uri_attr) = maptag.get_attribute_by_name("URI") {
                                let mut init_seg = InitSegment {
                                    source_url: uri_attr.quoted_string(),
                                    byte_range: None,
                                };
                                if let Some(br_attr) = maptag.get_attribute_by_name("BYTERANGE") {
                                    let (opt_off, len) = br_attr.unescape_quotes().get_byte_range();
                                    let off = opt_off.unwrap_or(0);
                                    if len > 0 {
                                        init_seg.byte_range = Some((off, off + len - 1));
                                    }
                                }
                                segment_list.initialisation_segment = Some(init_seg);
                            }
                        }
                    }
                }
                TagKind::ExtXDiscontinuitySequence => {
                    if let Some(v) = tag.single_value() {
                        discontinuity_sequence = v.decimal();
                    }
                }
                TagKind::ExtXDiscontinuity => {
                    discontinuity = true;
                    discontinuity_sequence += 1;
                }
                TagKind::ExtXEndList => break,
                _ => {}
            }
        }

        segment_list.segments.extend(segments_to_append);
        rep.segments_duration = if rep.live { 0 } else { total_duration };
        rep.segment_list = segment_list;
    }

    /// Reads lines from `stream` and converts M3U8 directives/URIs into `Tag` entries.
    fn parse_entries(&self, stream: &mut dyn BufRead) -> VlcResult<Vec<Tag>> {
        let mut entries: Vec<Tag> = Vec::new();
        let mut last_is_stream_inf = false;
        let mut line = String::new();

        loop {
            line.clear();
            let bytes = stream
                .read_line(&mut line)
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if bytes == 0 {
                break;
            }
            let trimmed = line.trim_end_matches(['\r', '\n']);

            if trimmed.starts_with('#') {
                if trimmed.starts_with("#EXT") {
                    let without_hash = &trimmed[1..];
                    let (key, attrs) = match without_hash.split_once(':') {
                        Some((k, v)) => (k.trim(), v.trim()),
                        None => (without_hash.trim(), ""),
                    };
                    if !key.is_empty() {
                        if let Some(tag) = create_tag_by_name(key, attrs) {
                            last_is_stream_inf = tag.kind() == TagKind::ExtXStreamInf;
                            entries.push(tag);
                        } else {
                            last_is_stream_inf = false;
                        }
                    } else {
                        last_is_stream_inf = false;
                    }
                }
            } else if !trimmed.is_empty() {
                let mut merged_into_stream_inf = false;
                if last_is_stream_inf {
                    if let Some(last) = entries.last_mut() {
                        if let Some(stream_inf) = last.as_attributes_mut() {
                            stream_inf.add_attribute(Attribute::new("URI", trimmed));
                            merged_into_stream_inf = true;
                        }
                    }
                }
                if !merged_into_stream_inf {
                    if let Some(uri_tag) = create_tag_by_name("", trimmed) {
                        entries.push(uri_tag);
                    }
                }
                last_is_stream_inf = false;
            } else {
                last_is_stream_inf = false;
            }
        }

        Ok(entries)
    }
}

fn create_tag_by_name(name: &str, value: &str) -> Option<Tag> {
    match name {
        "" => Some(Tag::SingleValue {
            kind: TagKind::Uri,
            value: Attribute::new("URI", value),
        }),
        "EXT-X-DISCONTINUITY" => Some(Tag::Simple(TagKind::ExtXDiscontinuity)),
        "EXT-X-ENDLIST" => Some(Tag::Simple(TagKind::ExtXEndList)),
        "EXT-X-I-FRAMES-ONLY" => Some(Tag::Simple(TagKind::ExtXIFramesOnly)),
        "EXT-X-VERSION" => Some(Tag::SingleValue {
            kind: TagKind::ExtXVersion,
            value: Attribute::new("VERSION", value),
        }),
        "EXT-X-BYTERANGE" => Some(Tag::SingleValue {
            kind: TagKind::ExtXByteRange,
            value: Attribute::new("BYTERANGE", value),
        }),
        "EXT-X-PROGRAM-DATE-TIME" => Some(Tag::SingleValue {
            kind: TagKind::ExtXProgramDateTime,
            value: Attribute::new("PROGRAM-DATE-TIME", value),
        }),
        "EXT-X-TARGETDURATION" => Some(Tag::SingleValue {
            kind: TagKind::ExtXTargetDuration,
            value: Attribute::new("TARGETDURATION", value),
        }),
        "EXT-X-MEDIA-SEQUENCE" => Some(Tag::SingleValue {
            kind: TagKind::ExtXMediaSequence,
            value: Attribute::new("MEDIA-SEQUENCE", value),
        }),
        "EXT-X-DISCONTINUITY-SEQUENCE" => Some(Tag::SingleValue {
            kind: TagKind::ExtXDiscontinuitySequence,
            value: Attribute::new("DISCONTINUITY-SEQUENCE", value),
        }),
        "EXT-X-PLAYLIST-TYPE" => Some(Tag::SingleValue {
            kind: TagKind::ExtXPlaylistType,
            value: Attribute::new("PLAYLIST-TYPE", value),
        }),
        "EXT-X-KEY" => Some(Tag::Attributes(AttributesTag::from_attribute_list(
            TagKind::ExtXKey,
            value,
        ))),
        "EXT-X-MAP" => Some(Tag::Attributes(AttributesTag::from_attribute_list(
            TagKind::ExtXMap,
            value,
        ))),
        "EXT-X-MEDIA" => Some(Tag::Attributes(AttributesTag::from_attribute_list(
            TagKind::ExtXMedia,
            value,
        ))),
        "EXT-X-START" => Some(Tag::Attributes(AttributesTag::from_attribute_list(
            TagKind::ExtXStart,
            value,
        ))),
        "EXT-X-STREAM-INF" => Some(Tag::Attributes(AttributesTag::from_attribute_list(
            TagKind::ExtXStreamInf,
            value,
        ))),
        "EXT-X-SESSION-KEY" => Some(Tag::Attributes(AttributesTag::from_attribute_list(
            TagKind::ExtXSessionKey,
            value,
        ))),
        "EXTINF" => Some(Tag::Attributes(AttributesTag::from_attribute_list(
            TagKind::ExtInf,
            value,
        ))),
        _ => None,
    }
}

fn parse_encryption(keytag: &AttributesTag, playlist_url: &str, encryption: &mut EncryptionInfo) -> bool {
    let method_ok = keytag
        .get_attribute_by_name("METHOD")
        .is_some_and(|m| m.value == "AES-128");
    if method_ok {
        if let Some(uri_attr) = keytag.get_attribute_by_name("URI") {
            encryption.method = EncryptionMethod::Aes128;
            let raw_uri = uri_attr.quoted_string();
            if raw_uri.contains("://") || playlist_url.is_empty() {
                encryption.uri = raw_uri;
            } else {
                let base = directory_base(playlist_url);
                encryption.uri = format!("{base}{raw_uri}");
            }
            encryption.iv = keytag
                .get_attribute_by_name("IV")
                .map(Attribute::hex_sequence)
                .unwrap_or_default();
            return true;
        }
    }
    encryption.method = EncryptionMethod::None;
    encryption.uri.clear();
    encryption.iv.clear();
    false
}

fn get_directory_path(path: &str) -> String {
    match path.rfind('/') {
        Some(pos) => path[..pos].to_string(),
        None => String::new(),
    }
}

fn directory_base(url: &str) -> String {
    let dir = get_directory_path(url);
    if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    }
}

fn classify_codec_category(codec: &str) -> EsCategory {
    let lower = codec.trim().to_ascii_lowercase();
    if lower.starts_with("mp4a")
        || lower.starts_with("ac-3")
        || lower.starts_with("ec-3")
        || lower.starts_with("opus")
        || lower.starts_with("flac")
        || lower.starts_with("alac")
    {
        EsCategory::Audio
    } else if lower.starts_with("avc")
        || lower.starts_with("hvc")
        || lower.starts_with("hev")
        || lower.starts_with("av01")
        || lower.starts_with("vp09")
        || lower.starts_with("mp4v")
    {
        EsCategory::Video
    } else if lower.starts_with("wvtt") || lower.starts_with("stpp") || lower.starts_with("tx3g") {
        EsCategory::Spu
    } else {
        EsCategory::Unknown
    }
}

fn parse_iso8601_utc_ticks(s: &str) -> Option<VlcTick> {
    let trimmed = s.trim();
    let (date_part, time_part) = trimmed.split_once('T')?;
    let mut d = date_part.split('-');
    let year: i64 = d.next()?.parse().ok()?;
    let month: i64 = d.next()?.parse().ok()?;
    let day: i64 = d.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let time_clean = time_part
        .trim_end_matches('Z')
        .split(['+', '-'])
        .next()
        .unwrap_or("");
    let mut t = time_clean.split(':');
    let hour: i64 = t.next()?.parse().ok()?;
    let min: i64 = t.next()?.parse().ok()?;
    let sec_f64: f64 = t.next()?.parse().ok()?;

    // Civil-from-days (Howard Hinnant's algorithm) converted to Unix epoch seconds.
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;

    let secs_whole = days * 86_400 + hour * 3_600 + min * 60;
    let frac_ticks = (sec_f64 * CLOCK_FREQ as f64).round() as VlcTick;
    Some(vlc_tick_from_sec(secs_whole) + frac_ticks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_or_empty_playlist_header() {
        let parser = M3U8Parser::new(SharedResources::new());
        assert!(parser.parse_str("", "https://example.com/a.m3u8").is_err());
        assert!(
            parser
                .parse_str("#EXT-INVALID\n", "https://example.com/a.m3u8")
                .is_err()
        );
        assert!(
            parser
                .parse_str("#EXTM3U_BAD\n", "https://example.com/a.m3u8")
                .is_err()
        );
    }

    #[test]
    fn parses_media_playlist_segments_encryption_and_byteranges() {
        let playlist = "\
#EXTM3U\n\
#EXT-X-VERSION:7\n\
#EXT-X-TARGETDURATION:6\n\
#EXT-X-MEDIA-SEQUENCE:100\n\
#EXT-X-PLAYLIST-TYPE:VOD\n\
#EXT-X-MAP:URI=\"init.mp4\",BYTERANGE=\"720@0\"\n\
#EXT-X-KEY:METHOD=AES-128,URI=\"keys/k.bin\",IV=0x000102030405060708090a0b0c0d0e0f\n\
#EXTINF:5.5,First\n\
#EXT-X-BYTERANGE:1000@720\n\
seg0.m4s\n\
#EXT-X-DISCONTINUITY\n\
#EXTINF:4.5,Second\n\
#EXT-X-BYTERANGE:500\n\
seg1.m4s\n\
#EXT-X-ENDLIST\n";

        let parser = M3U8Parser::new(SharedResources::new());
        let m3u8 = parser
            .parse_str(playlist, "https://cdn.example.com/live/media.m3u8")
            .expect("media playlist should parse");

        assert!(!m3u8.is_master);
        assert_eq!(m3u8.base_url, "https://cdn.example.com/live/");
        assert_eq!(m3u8.duration, vlc_tick_from_sec(10));
        assert_eq!(m3u8.adaptation_sets.len(), 1);

        let rep = &m3u8.adaptation_sets[0].representations[0];
        assert!(rep.loaded);
        assert!(!rep.live);
        assert!(rep.next_update_scheduled);
        assert_eq!(rep.target_duration, 6);

        let init = rep
            .segment_list
            .initialisation_segment
            .as_ref()
            .expect("init segment");
        assert_eq!(init.source_url, "init.mp4");
        assert_eq!(init.byte_range, Some((0, 719)));

        assert_eq!(rep.segment_list.segments.len(), 2);
        let s0 = &rep.segment_list.segments[0];
        assert_eq!(s0.sequence_number, 100);
        assert_eq!(s0.byte_range, Some((720, 1719)));
        assert_eq!(s0.encryption.method, EncryptionMethod::Aes128);
        assert_eq!(s0.encryption.uri, "https://cdn.example.com/live/keys/k.bin");
        assert_eq!(s0.encryption.iv.len(), 16);

        let s1 = &rep.segment_list.segments[1];
        assert_eq!(s1.sequence_number, 101);
        assert!(s1.discontinuity);
        assert_eq!(s1.discontinuity_sequence, 1);
        assert_eq!(s1.byte_range, Some((1720, 2219)));
        assert_eq!(s1.start_time, 5_500_000);
    }

    #[test]
    fn parses_master_playlist_variants_and_media_groups() {
        let master = "\
#EXTM3U\n\
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aud\",NAME=\"English\",LANGUAGE=\"en\",DEFAULT=YES,CHANNELS=\"2\",URI=\"audio_en.m3u8\"\n\
#EXT-X-STREAM-INF:BANDWIDTH=2400000,AVERAGE-BANDWIDTH=2000000,RESOLUTION=1280x720,FRAME-RATE=29.970,CODECS=\"avc1.64001f,mp4a.40.2\",AUDIO=\"aud\"\n\
video/720p.m3u8\n";

        let parser = M3U8Parser::new(SharedResources::new());
        let m3u8 = parser
            .parse_str(master, "https://cdn.example.com/master.m3u8")
            .expect("master playlist should parse");

        assert!(m3u8.is_master);
        assert_eq!(m3u8.adaptation_sets.len(), 2);

        let video_set = &m3u8.adaptation_sets[0];
        assert_eq!(video_set.representations.len(), 1);
        let vrep = &video_set.representations[0];
        assert_eq!(vrep.bandwidth, 2_000_000);
        assert_eq!(vrep.width, 1280);
        assert_eq!(vrep.height, 720);
        assert_eq!(vrep.base_url.as_deref(), Some("video/"));
        assert_eq!(vrep.frame_rate, Some(VlcRational::new(2997, 100)));

        let audio_set = &m3u8.adaptation_sets[1];
        assert_eq!(audio_set.role, Role::Main);
        assert_eq!(audio_set.lang, "en");
        assert_eq!(audio_set.description, "aud English");
        assert_eq!(audio_set.representations[0].channels_count, 2);
        assert_eq!(audio_set.representations[0].codecs, vec!["mp4a.40.2"]);
    }

    #[test]
    fn appends_segments_via_shared_resources_fetcher() {
        let sub_playlist = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\nchunk0.ts\n#EXT-X-ENDLIST\n";
        let res = SharedResources::with_fetcher(Arc::new(move |uri| {
            if uri == "sub.m3u8" {
                Ok(sub_playlist.to_string())
            } else {
                Err(VlcError::NotFound(uri.to_string()))
            }
        }));
        let parser = M3U8Parser::new(res);
        let mut rep = HLSRepresentation::new();
        rep.playlist_url = "sub.m3u8".to_string();

        let appended = parser
            .append_segments_from_playlist_uri(&mut rep)
            .expect("fetcher succeeds");
        assert!(appended);
        assert_eq!(rep.segment_list.segments.len(), 1);
        assert_eq!(rep.segment_list.segments[0].source_url, "chunk0.ts");
        assert_eq!(rep.segments_duration, vlc_tick_from_sec(4));
    }
}
