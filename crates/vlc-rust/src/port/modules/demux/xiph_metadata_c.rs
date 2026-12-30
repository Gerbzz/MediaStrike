//! Pure-Rust port of `videolan/vlc` `modules/demux/xiph_metadata.c` (Vorbis Comment & Xiph metadata parser).
//!
//! Upstream provenance:
//! - File: `modules/demux/xiph_metadata.c` (with definitions from `modules/demux/xiph_metadata.h`
//!   and `modules/meta_engine/ID3Pictures.h`)
//! - Copyright (C) 2008-2013 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Jean-Baptiste Kempf
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// ID3v2 picture type cover preference scores (from `modules/meta_engine/ID3Pictures.h`).
///
/// Indices correspond to `ID3_PICTURE_*` (`0x00..=0x14`). Higher score indicates a
/// more preferred cover-art picture type (e.g., `FrontCover` = 20, `BackCover` = 19).
pub const ID3V2_COVER_SCORES: [i32; 21] = [
    0,  // 0x00: Other
    1,  // 0x01: File icon (32x32 PNG)
    4,  // 0x02: Other file icon
    20, // 0x03: Front cover
    19, // 0x04: Back cover
    13, // 0x05: Leaflet page
    18, // 0x06: Media
    17, // 0x07: Lead artist / soloist
    16, // 0x08: Artist / performer
    14, // 0x09: Conductor
    15, // 0x0A: Band / orchestra
    9,  // 0x0B: Composer
    8,  // 0x0C: Lyricist / text writer
    7,  // 0x0D: Recording location / studio
    10, // 0x0E: During recording
    11, // 0x0F: During performance
    6,  // 0x10: Movie / video screen capture
    1,  // 0x11: A bright coloured fish
    12, // 0x12: Illustration
    3,  // 0x13: Band / artist logotype
    2,  // 0x14: Publisher / studio logotype
];

/// Bitmask flags tracking extracted Xiph / Vorbis comment metadata fields.
pub const XIPHMETA_TITLE: u32 = 1 << 0;
pub const XIPHMETA_ARTIST: u32 = 1 << 1;
pub const XIPHMETA_GENRE: u32 = 1 << 2;
pub const XIPHMETA_COPYRIGHT: u32 = 1 << 3;
pub const XIPHMETA_ALBUM: u32 = 1 << 4;
pub const XIPHMETA_TRACK_NUM: u32 = 1 << 5;
pub const XIPHMETA_DESCRIPTION: u32 = 1 << 6;
pub const XIPHMETA_RATING: u32 = 1 << 7;
pub const XIPHMETA_DATE: u32 = 1 << 8;
pub const XIPHMETA_LANGUAGE: u32 = 1 << 9;
pub const XIPHMETA_PUBLISHER: u32 = 1 << 10;
pub const XIPHMETA_ENCODED_BY: u32 = 1 << 11;
pub const XIPHMETA_TRACK_TOTAL: u32 = 1 << 12;

/// Kate category tag-to-description mapping table (from `modules/demux/xiph_metadata.h`).
pub const KATE_I18N_CATEGORIES: [(&str, &str); 18] = [
    // From Silvia's Mozilla list
    ("CC", "Closed captions"),
    ("SUB", "Subtitles"),
    ("TAD", "Textual audio descriptions"),
    ("KTV", "Karaoke"),
    ("TIK", "Ticker text"),
    ("AR", "Active regions"),
    ("NB", "Semantic annotations"),
    ("META", "Metadata"),
    ("TRX", "Transcript"),
    ("LRC", "Lyrics"),
    ("LIN", "Linguistic markup"),
    ("CUE", "Cue points"),
    // Grandfathered
    ("subtitles", "Subtitles"),
    ("spu-subtitles", "Subtitles (images)"),
    ("lyrics", "Lyrics"),
    // Kate specific
    ("K-SPU", "Subtitles (images)"),
    ("K-SLD-T", "Slides (text)"),
    ("K-SLD-I", "Slides (images)"),
];

/// Standard VLC metadata field keys (`vlc_meta_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMetaType {
    Title,
    Artist,
    Genre,
    Copyright,
    Album,
    TrackNumber,
    Description,
    Rating,
    Date,
    Language,
    Publisher,
    EncodedBy,
    TrackTotal,
}

impl VlcMetaType {
    /// Canonical POSIX key name matching upstream `vlc_meta_TypeToString`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Genre => "Genre",
            Self::Copyright => "Copyright",
            Self::Album => "Album",
            Self::TrackNumber => "Track number",
            Self::Description => "Description",
            Self::Rating => "Rating",
            Self::Date => "Date",
            Self::Language => "Language",
            Self::Publisher => "Publisher",
            Self::EncodedBy => "Encoded by",
            Self::TrackTotal => "Number of Tracks",
        }
    }

    /// Corresponding `XIPHMETA_*` bitflag.
    pub const fn flag(self) -> u32 {
        match self {
            Self::Title => XIPHMETA_TITLE,
            Self::Artist => XIPHMETA_ARTIST,
            Self::Genre => XIPHMETA_GENRE,
            Self::Copyright => XIPHMETA_COPYRIGHT,
            Self::Album => XIPHMETA_ALBUM,
            Self::TrackNumber => XIPHMETA_TRACK_NUM,
            Self::Description => XIPHMETA_DESCRIPTION,
            Self::Rating => XIPHMETA_RATING,
            Self::Date => XIPHMETA_DATE,
            Self::Language => XIPHMETA_LANGUAGE,
            Self::Publisher => XIPHMETA_PUBLISHER,
            Self::EncodedBy => XIPHMETA_ENCODED_BY,
            Self::TrackTotal => XIPHMETA_TRACK_TOTAL,
        }
    }
}

/// Embedded attachment extracted from a Vorbis/FLAC picture block (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Chapter / cuesheet seekpoint (`seekpoint_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seekpoint {
    pub name: Option<String>,
    pub time_offset: VlcTick,
}

impl Default for Seekpoint {
    fn default() -> Self {
        Self {
            name: None,
            time_offset: VLC_TICK_INVALID,
        }
    }
}

/// Minimal elementary stream format metadata updated by Vorbis comments (`es_format_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsFormat {
    pub language: Option<String>,
}

/// Sparse chapter container matching `chapters_array_t` (bounded at index <= 4096).
#[derive(Debug, Default)]
struct ChaptersArray {
    chapters: Vec<Option<Seekpoint>>,
}

impl ChaptersArray {
    fn get_chapter_entry(&mut self, index: usize) -> Option<&mut Seekpoint> {
        if index > 4096 {
            return None;
        }
        if index >= self.chapters.len() {
            let mut new_size = self.chapters.len();
            while index >= new_size {
                new_size += 50;
            }
            self.chapters.resize_with(new_size, || None);
        }
        if self.chapters[index].is_none() {
            self.chapters[index] = Some(Seekpoint::default());
        }
        self.chapters[index].as_mut()
    }
}

/// Truncates a byte slice at the first NUL byte, mirroring C `strndup` / string boundaries.
fn c_str_bytes(bytes: &[u8]) -> &[u8] {
    match bytes.iter().position(|&b| b == 0) {
        Some(idx) => &bytes[..idx],
        None => bytes,
    }
}

/// Replaces invalid or overlong UTF-8 byte sequences with `'?'`, matching `EnsureUTF8`.
///
/// Returns the sanitized `String` and `true` if the input was already valid UTF-8.
pub fn ensure_utf8(bytes: &[u8]) -> (String, bool) {
    let mut out = String::with_capacity(bytes.len());
    let mut pos = 0;
    let mut all_valid = true;

    while pos < bytes.len() {
        match std::str::from_utf8(&bytes[pos..]) {
            Ok(valid) => {
                out.push_str(valid);
                break;
            }
            Err(err) => {
                let valid_up_to = err.valid_up_to();
                if valid_up_to > 0 {
                    // Safety-by-construction: `valid_up_to` is guaranteed valid UTF-8 by `std::str::from_utf8`.
                    if let Ok(prefix) = std::str::from_utf8(&bytes[pos..pos + valid_up_to]) {
                        out.push_str(prefix);
                    }
                    pos += valid_up_to;
                }
                all_valid = false;
                out.push('?');
                pos += 1;
            }
        }
    }

    (out, all_valid)
}

/// Decodes a Base64-encoded string into binary bytes, matching `vlc_b64_decode_binary`.
pub fn vlc_b64_decode_binary(src: &str) -> Vec<u8> {
    const B64: [i8; 256] = [
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,62,-1,-1,-1,63,
        52,53,54,55,56,57,58,59,60,61,-1,-1,-1,-1,-1,-1,
        -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9,10,11,12,13,14,
        15,16,17,18,19,20,21,22,23,24,25,-1,-1,-1,-1,-1,
        -1,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,
        41,42,43,44,45,46,47,48,49,50,51,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
    ];

    let mut out = Vec::with_capacity((src.len() * 3) / 4);
    let mut prev: u8 = 0;
    let mut shift: u32 = 0;

    for &b in src.as_bytes() {
        let cur = B64[b as usize];
        if cur < 0 {
            break;
        }
        let cur_u8 = cur as u8;
        if shift != 0 {
            out.push((prev << shift) | (cur_u8 >> (6 - shift)));
        }
        prev = cur_u8;
        shift = (shift + 2) & 7;
    }

    out
}

/// Converts sample count at `samp_rate` Hz to VLC ticks (`CLOCK_FREQ * samples / samp_rate`).
const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return VLC_TICK_INVALID;
    }
    CLOCK_FREQ.saturating_mul(samples) / (samp_rate as i64)
}

fn read_be_u32(data: &[u8]) -> Option<(u32, &[u8])> {
    if data.len() < 4 {
        return None;
    }
    let val = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
    Some((val, &data[4..]))
}

fn read_le_u32(data: &[u8]) -> Option<(u32, &[u8])> {
    if data.len() < 4 {
        return None;
    }
    let val = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    Some((val, &data[4..]))
}

/// Parses a FLAC `METADATA_BLOCK_PICTURE` payload into an [`InputAttachment`].
///
/// Updates `cover_score` and `cover_idx` when the picture's ID3v2 type has a higher
/// preference score in [`ID3V2_COVER_SCORES`].
pub fn parse_flac_picture(
    data: &[u8],
    i_attachments: usize,
    cover_score: &mut i32,
    cover_idx: &mut Option<usize>,
) -> Option<InputAttachment> {
    let (pic_type, rest) = read_be_u32(data)?;
    let (mime_len, rest) = read_be_u32(rest)?;
    let mime_len = mime_len as usize;
    if rest.len() < mime_len {
        return None;
    }
    let (mime, _) = ensure_utf8(c_str_bytes(&rest[..mime_len]));
    let rest = &rest[mime_len..];

    let (desc_len, rest) = read_be_u32(rest)?;
    let desc_len = desc_len as usize;
    if rest.len() < desc_len {
        return None;
    }
    let (description, _) = ensure_utf8(c_str_bytes(&rest[..desc_len]));
    let rest = &rest[desc_len..];

    // 16 bytes for width, height, depth, color count + 4 bytes for picture data length.
    if rest.len() < 20 {
        return None;
    }
    let rest = &rest[16..];
    let (pic_len, rest) = read_be_u32(rest)?;
    if rest.len() < pic_len as usize {
        return None;
    }

    let ext = if mime.eq_ignore_ascii_case("image/jpeg") {
        ".jpg"
    } else if mime.eq_ignore_ascii_case("image/png") {
        ".png"
    } else {
        ""
    };
    let name = format!("picture{i_attachments}{ext}");

    let attachment = InputAttachment {
        name,
        mime,
        description,
        data: rest.to_vec(),
    };

    if let Some(&score) = ID3V2_COVER_SCORES.get(pic_type as usize) {
        if *cover_score < score {
            *cover_idx = Some(i_attachments);
            *cover_score = score;
        }
    }

    Some(attachment)
}

fn starts_with_ignore_ascii_case(haystack: &str, prefix: &str) -> bool {
    haystack
        .as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn xiph_extract_cue_sheet_meta(line: &str, tag: &str, quoted: bool) -> Option<String> {
    if !starts_with_ignore_ascii_case(line, tag) {
        return None;
    }
    let rest = &line[tag.len()..];
    if !quoted {
        return Some(rest.to_string());
    }

    let mut out = String::with_capacity(rest.len());
    let mut escaped = false;
    for ch in rest.chars() {
        match ch {
            '\\' => {
                if escaped {
                    escaped = false;
                    out.push(ch);
                } else {
                    escaped = true;
                }
            }
            '"' => {
                if escaped {
                    escaped = false;
                    out.push(ch);
                }
            }
            _ => out.push(ch),
        }
    }
    Some(out)
}

fn parse_scan_u32(s: &str) -> Option<(u32, &str)> {
    let s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut idx = 0;
    let mut neg = false;
    if bytes[idx] == b'+' {
        idx += 1;
    } else if bytes[idx] == b'-' {
        neg = true;
        idx += 1;
    }
    let digit_start = idx;
    let mut val: u32 = 0;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        val = val.wrapping_mul(10).wrapping_add((bytes[idx] - b'0') as u32);
        idx += 1;
    }
    if idx == digit_start {
        return None;
    }
    if neg {
        val = val.wrapping_neg();
    }
    Some((val, &s[idx..]))
}

fn parse_scan_u16_pair_slash(s: &str) -> (usize, u16, u16) {
    let Some((first, rest)) = parse_scan_u32(s) else {
        return (0, 0, 0);
    };
    let track = first as u16;
    if let Some(after_slash) = rest.strip_prefix('/') {
        if let Some((second, _)) = parse_scan_u32(after_slash) {
            return (2, track, second as u16);
        }
    }
    (1, track, 0)
}

fn parse_msf(s: &str) -> Option<(u32, u32, u32)> {
    let (m, rest) = parse_scan_u32(s)?;
    let rest = rest.strip_prefix(':')?;
    let (sec, rest) = parse_scan_u32(rest)?;
    let rest = rest.strip_prefix(':')?;
    let (f, _) = parse_scan_u32(rest)?;
    Some((m, sec, f))
}

fn parse_hms_ms(s: &str) -> Option<(u32, u32, u32, u32)> {
    let (h, rest) = parse_scan_u32(s)?;
    let rest = rest.strip_prefix(':')?;
    let (m, rest) = parse_scan_u32(rest)?;
    let rest = rest.strip_prefix(':')?;
    let (sec, rest) = parse_scan_u32(rest)?;
    let rest = rest.strip_prefix('.')?;
    let (ms, _) = parse_scan_u32(rest)?;
    Some((h, m, sec, ms))
}

fn try_extract_cue_meta(
    flags: &mut u32,
    meta: &mut VlcMeta,
    line: &str,
    meta_type: VlcMetaType,
    tag: &str,
    quoted: bool,
) -> bool {
    let flag = meta_type.flag();
    if (*flags & flag) == 0 {
        if let Some(val) = xiph_extract_cue_sheet_meta(line, tag, quoted) {
            meta.set(meta_type.as_str(), val);
            *flags |= flag;
            return true;
        }
    }
    false
}

fn xiph_parse_cue_sheet_meta(
    flags: &mut u32,
    meta: &mut VlcMeta,
    line: &str,
    seekpoints: &mut Vec<Seekpoint>,
    tmp_point: &mut Option<Seekpoint>,
    valid: &mut bool,
) {
    if try_extract_cue_meta(flags, meta, line, VlcMetaType::Title, "TITLE \"", true)
        || try_extract_cue_meta(flags, meta, line, VlcMetaType::Genre, "REM GENRE ", false)
        || try_extract_cue_meta(flags, meta, line, VlcMetaType::Date, "REM DATE ", false)
        || try_extract_cue_meta(flags, meta, line, VlcMetaType::Artist, "PERFORMER \"", true)
    {
        return;
    }

    if starts_with_ignore_ascii_case(line, "  TRACK ") {
        if let Some(sp) = tmp_point.take() {
            if *valid {
                seekpoints.push(sp);
            }
            *valid = false;
        }
        *tmp_point = Some(Seekpoint::default());
    } else if starts_with_ignore_ascii_case(line, "    INDEX 01 ") {
        if let Some(sp) = tmp_point.as_mut() {
            if let Some((m, s, f)) = parse_msf(&line[13..]) {
                let secs = (m as i64).saturating_mul(60).saturating_add(s as i64);
                sp.time_offset = vlc_tick_from_sec(secs)
                    .saturating_add(vlc_tick_from_samples(f as i64, 75));
                *valid = true;
            }
        }
    } else if let Some(sp) = tmp_point.as_mut() {
        if sp.name.is_none() {
            sp.name = xiph_extract_cue_sheet_meta(line, "    TITLE \"", true);
        }
    }
}

fn xiph_parse_cue_sheet(
    flags: &mut u32,
    meta: &mut VlcMeta,
    data: &[u8],
    seekpoints: &mut Vec<Seekpoint>,
) {
    let mut tmp_point: Option<Seekpoint> = None;
    let mut valid = false;

    let mut head = 0usize;
    let mut tail = 0usize;
    while tail < data.len() {
        if data[tail] == b'\r' {
            let line = String::from_utf8_lossy(&data[head..tail]);
            xiph_parse_cue_sheet_meta(
                flags,
                meta,
                &line,
                seekpoints,
                &mut tmp_point,
                &mut valid,
            );
            tail += 1;
            if data.get(tail) == Some(&b'\n') {
                tail += 1;
            }
            head = tail;
        } else {
            tail += 1;
        }
    }

    if let Some(sp) = tmp_point {
        if valid {
            seekpoints.push(sp);
        }
    }
}

fn extract_meta_tag(
    comment: &str,
    prefix: &str,
    meta_type: VlcMetaType,
    meta: &mut VlcMeta,
    has_meta_flags: &mut u32,
) -> Option<String> {
    if !starts_with_ignore_ascii_case(comment, prefix) {
        return None;
    }
    let val = &comment[prefix.len()..];
    let flag = meta_type.flag();
    let key = meta_type.as_str();
    if (*has_meta_flags & flag) != 0 {
        if let Some(old_val) = meta.get(key) {
            let combined = format!("{old_val},{val}");
            meta.set(key, combined);
        } else {
            meta.set(key, val);
        }
    } else {
        meta.set(key, val);
    }
    *has_meta_flags |= flag;
    Some(val.to_string())
}

fn extract_once_number(
    comment: &str,
    prefix: &str,
    meta_type: VlcMetaType,
    meta: &mut VlcMeta,
    has_meta_flags: &mut u32,
) -> bool {
    let flag = meta_type.flag();
    if (*has_meta_flags & flag) != 0 || !starts_with_ignore_ascii_case(comment, prefix) {
        return false;
    }
    let num_str = &comment[prefix.len()..];
    if num_str.bytes().all(|b| b.is_ascii_digit()) {
        meta.set(meta_type.as_str(), num_str);
        *has_meta_flags |= flag;
    }
    true
}

/// Parses a Vorbis Comment header packet and populates metadata, ES language,
/// embedded FLAC picture attachments, cover art selection, and chapter/cuesheet seekpoints.
///
/// Faithfully ports `vorbis_ParseComment` from `modules/demux/xiph_metadata.c`.
pub fn vorbis_parse_comment(
    mut fmt: Option<&mut EsFormat>,
    meta_opt: &mut Option<VlcMeta>,
    data: &[u8],
    mut attachments: Option<&mut Vec<InputAttachment>>,
    cover_score: &mut i32,
    cover_idx: &mut Option<usize>,
    seekpoints: &mut Vec<Seekpoint>,
) {
    if data.len() < 8 {
        return;
    }

    let Some((vendor_length, rest)) = read_le_u32(data) else {
        return;
    };
    let vendor_length = vendor_length as usize;
    if vendor_length > rest.len() {
        return;
    }
    let rest = &rest[vendor_length..];

    let Some((i_comment, mut rest)) = read_le_u32(rest) else {
        return;
    };
    if i_comment as usize > rest.len() || i_comment == 0 {
        return;
    }

    let meta = meta_opt.get_or_insert_with(VlcMeta::new);
    let mut has_meta_flags: u32 = 0;
    let mut chapters_array = ChaptersArray::default();

    for _ in 0..i_comment {
        let Some((comment_size_u32, after_len)) = read_le_u32(rest) else {
            break;
        };
        let comment_size = comment_size_u32 as usize;
        if comment_size > after_len.len() {
            break;
        }
        rest = &after_len[comment_size..];

        if comment_size == 0 {
            continue;
        }

        let raw_comment = c_str_bytes(&after_len[..comment_size]);
        let (comment, _) = ensure_utf8(raw_comment);

        if extract_meta_tag(&comment, "TITLE=", VlcMetaType::Title, meta, &mut has_meta_flags).is_some()
            || extract_meta_tag(&comment, "ARTIST=", VlcMetaType::Artist, meta, &mut has_meta_flags).is_some()
            || extract_meta_tag(&comment, "GENRE=", VlcMetaType::Genre, meta, &mut has_meta_flags).is_some()
            || extract_meta_tag(&comment, "COPYRIGHT=", VlcMetaType::Copyright, meta, &mut has_meta_flags).is_some()
            || extract_meta_tag(&comment, "ALBUM=", VlcMetaType::Album, meta, &mut has_meta_flags).is_some()
        {
            continue;
        }

        if (has_meta_flags & XIPHMETA_TRACK_NUM) == 0
            && starts_with_ignore_ascii_case(&comment, "TRACKNUMBER=")
        {
            let (nb_values, track, total) =
                parse_scan_u16_pair_slash(&comment["TRACKNUMBER=".len()..]);
            if nb_values >= 1 {
                meta.set(VlcMetaType::TrackNumber.as_str(), track.to_string());
                has_meta_flags |= XIPHMETA_TRACK_NUM;
                if nb_values >= 2 {
                    meta.set(VlcMetaType::TrackTotal.as_str(), total.to_string());
                    has_meta_flags |= XIPHMETA_TRACK_TOTAL;
                }
            }
            continue;
        }

        if extract_once_number(&comment, "TRACKTOTAL=", VlcMetaType::TrackTotal, meta, &mut has_meta_flags)
            || extract_once_number(&comment, "TOTALTRACKS=", VlcMetaType::TrackTotal, meta, &mut has_meta_flags)
        {
            continue;
        }

        if extract_meta_tag(&comment, "DESCRIPTION=", VlcMetaType::Description, meta, &mut has_meta_flags).is_some()
            || extract_meta_tag(&comment, "COMMENT=", VlcMetaType::Description, meta, &mut has_meta_flags).is_some()
            || extract_meta_tag(&comment, "COMMENTS=", VlcMetaType::Description, meta, &mut has_meta_flags).is_some()
            || extract_meta_tag(&comment, "RATING=", VlcMetaType::Rating, meta, &mut has_meta_flags).is_some()
            || extract_meta_tag(&comment, "DATE=", VlcMetaType::Date, meta, &mut has_meta_flags).is_some()
        {
            continue;
        }

        if let Some(lang) =
            extract_meta_tag(&comment, "LANGUAGE=", VlcMetaType::Language, meta, &mut has_meta_flags)
        {
            if let Some(ref mut es_fmt) = fmt {
                es_fmt.language = Some(lang);
            }
            continue;
        }

        if extract_meta_tag(&comment, "ORGANIZATION=", VlcMetaType::Publisher, meta, &mut has_meta_flags).is_some()
            || extract_meta_tag(&comment, "ENCODER=", VlcMetaType::EncodedBy, meta, &mut has_meta_flags).is_some()
        {
            continue;
        }

        if starts_with_ignore_ascii_case(&comment, "METADATA_BLOCK_PICTURE=") {
            if let Some(ref mut att_vec) = attachments {
                let decoded = vlc_b64_decode_binary(&comment["METADATA_BLOCK_PICTURE=".len()..]);
                let idx = att_vec.len();
                if let Some(att) = parse_flac_picture(&decoded, idx, cover_score, cover_idx) {
                    att_vec.push(att);
                }
            }
            continue;
        }

        if starts_with_ignore_ascii_case(&comment, "CHAPTER") {
            let eq_pos = comment.find('=');
            let upper_prefix = match eq_pos {
                Some(pos) => comment[..pos].to_ascii_uppercase(),
                None => comment.to_ascii_uppercase(),
            };
            let rest_after_chapter = upper_prefix.strip_prefix("CHAPTER").unwrap_or("");
            if let Some((chapt_u32, after_num)) = parse_scan_u32(rest_after_chapter) {
                let chapt_idx = chapt_u32 as usize;
                if after_num == "NAME" {
                    if let Some(pos) = eq_pos {
                        if let Some(sp) = chapters_array.get_chapter_entry(chapt_idx) {
                            if sp.name.is_none() {
                                sp.name = Some(comment[pos + 1..].to_string());
                            }
                        }
                    }
                } else if after_num.is_empty() {
                    if let Some(pos) = eq_pos {
                        if let Some((h, m, s, ms)) = parse_hms_ms(&comment[pos + 1..]) {
                            if let Some(sp) = chapters_array.get_chapter_entry(chapt_idx) {
                                let secs = (h as i64)
                                    .saturating_mul(3600)
                                    .saturating_add((m as i64).saturating_mul(60))
                                    .saturating_add(s as i64);
                                sp.time_offset = vlc_tick_from_sec(secs)
                                    .saturating_add(vlc_tick_from_ms(ms as i64));
                            }
                        }
                    }
                }
            }
            continue;
        }

        if starts_with_ignore_ascii_case(&comment, "cuesheet=") {
            xiph_parse_cue_sheet(&mut has_meta_flags, meta, &comment.as_bytes()[9..], seekpoints);
            continue;
        }

        if let Some(eq_pos) = comment.find('=') {
            let key = comment[..eq_pos].to_ascii_uppercase();
            let val = &comment[eq_pos + 1..];
            meta.set(key, val);
        }
    }

    for sp in chapters_array.chapters.into_iter().flatten() {
        seekpoints.push(sp);
    }
}

/// Resolves a Kate stream category tag to its human-readable description.
///
/// Faithfully ports `FindKateCategoryName` from `modules/demux/xiph_metadata.c`.
pub fn find_kate_category_name(tag: &str) -> &'static str {
    for &(entry_tag, i18n) in &KATE_I18N_CATEGORIES {
        if entry_tag == tag {
            return i18n;
        }
    }
    "Unknown category"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_vorbis_packet(vendor: &str, comments: &[&str]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
        out.extend_from_slice(vendor.as_bytes());
        out.extend_from_slice(&(comments.len() as u32).to_le_bytes());
        for c in comments {
            out.extend_from_slice(&(c.len() as u32).to_le_bytes());
            out.extend_from_slice(c.as_bytes());
        }
        out
    }

    fn build_flac_picture(pic_type: u32, mime: &str, desc: &str, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&pic_type.to_be_bytes());
        out.extend_from_slice(&(mime.len() as u32).to_be_bytes());
        out.extend_from_slice(mime.as_bytes());
        out.extend_from_slice(&(desc.len() as u32).to_be_bytes());
        out.extend_from_slice(desc.as_bytes());
        // width, height, depth, colors
        out.extend_from_slice(&[0u8; 16]);
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn b64_encode(input: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in input.chunks(3) {
            let b0 = chunk[0];
            let b1 = *chunk.get(1).unwrap_or(&0);
            let b2 = *chunk.get(2).unwrap_or(&0);
            let v = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);
            out.push(TABLE[((v >> 18) & 0x3f) as usize] as char);
            out.push(TABLE[((v >> 12) & 0x3f) as usize] as char);
            out.push(if chunk.len() > 1 {
                TABLE[((v >> 6) & 0x3f) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                TABLE[(v & 0x3f) as usize] as char
            } else {
                '='
            });
        }
        out
    }

    #[test]
    fn parses_standard_tags_tracknumber_language_and_extras() {
        let pkt = build_vorbis_packet(
            "Xiph.Org libVorbis",
            &[
                "TITLE=First",
                "title=Second",
                "ARTIST=Test Artist",
                "TRACKNUMBER=3/12",
                "TRACKTOTAL=99",
                "LANGUAGE=eng",
                "replaygain_track_gain=-6.50 dB",
            ],
        );

        let mut fmt = EsFormat::default();
        let mut meta = None;
        let mut attachments = Vec::new();
        let mut cover_score = 0;
        let mut cover_idx = None;
        let mut seekpoints = Vec::new();

        vorbis_parse_comment(
            Some(&mut fmt),
            &mut meta,
            &pkt,
            Some(&mut attachments),
            &mut cover_score,
            &mut cover_idx,
            &mut seekpoints,
        );

        let meta = meta.expect("metadata should be initialized");
        assert_eq!(meta.get("Title"), Some("First,Second"));
        assert_eq!(meta.get("Artist"), Some("Test Artist"));
        assert_eq!(meta.get("Track number"), Some("3"));
        assert_eq!(meta.get("Number of Tracks"), Some("12"));
        assert_eq!(meta.get("Language"), Some("eng"));
        assert_eq!(meta.get("REPLAYGAIN_TRACK_GAIN"), Some("-6.50 dB"));
        assert_eq!(fmt.language.as_deref(), Some("eng"));
    }

    #[test]
    fn parses_chapters_and_cuesheet_seekpoints() {
        let cue = "cuesheet=TITLE \"Album \\\"Quoted\\\"\"\r\nPERFORMER \"Cue Artist\"\r\n  TRACK 01 AUDIO\r\n    TITLE \"Track One\"\r\n    INDEX 01 01:02:15\r\n";
        let pkt = build_vorbis_packet(
            "libvorbis",
            &[
                "CHAPTER001=00:01:30.250",
                "chapter001name=Intro",
                cue,
            ],
        );

        let mut meta = None;
        let mut cover_score = 0;
        let mut cover_idx = None;
        let mut seekpoints = Vec::new();

        vorbis_parse_comment(
            None,
            &mut meta,
            &pkt,
            None,
            &mut cover_score,
            &mut cover_idx,
            &mut seekpoints,
        );

        let meta = meta.expect("metadata should exist");
        assert_eq!(meta.get("Title"), Some("Album \"Quoted\""));
        assert_eq!(meta.get("Artist"), Some("Cue Artist"));

        assert_eq!(seekpoints.len(), 2);
        // Cuesheet track is appended during comment parsing, chapters after loop.
        assert_eq!(seekpoints[0].name.as_deref(), Some("Track One"));
        assert_eq!(
            seekpoints[0].time_offset,
            vlc_tick_from_sec(62) + vlc_tick_from_samples(15, 75)
        );
        assert_eq!(seekpoints[1].name.as_deref(), Some("Intro"));
        assert_eq!(
            seekpoints[1].time_offset,
            vlc_tick_from_sec(90) + vlc_tick_from_ms(250)
        );
    }

    #[test]
    fn parses_flac_picture_and_cover_scoring() {
        let back_pic = build_flac_picture(4, "image/png", "Back", &[0x89, 0x50, 0x4E, 0x47]);
        let front_pic = build_flac_picture(3, "image/jpeg", "Front", &[0xFF, 0xD8, 0xFF]);

        let c1 = format!("METADATA_BLOCK_PICTURE={}", b64_encode(&back_pic));
        let c2 = format!("METADATA_BLOCK_PICTURE={}", b64_encode(&front_pic));
        let pkt = build_vorbis_packet("flac", &[&c1, &c2]);

        let mut meta = None;
        let mut attachments = Vec::new();
        let mut cover_score = 0;
        let mut cover_idx = None;
        let mut seekpoints = Vec::new();

        vorbis_parse_comment(
            None,
            &mut meta,
            &pkt,
            Some(&mut attachments),
            &mut cover_score,
            &mut cover_idx,
            &mut seekpoints,
        );

        assert_eq!(attachments.len(), 2);
        assert_eq!(attachments[0].name, "picture0.png");
        assert_eq!(attachments[0].description, "Back");
        assert_eq!(attachments[1].name, "picture1.jpg");
        assert_eq!(attachments[1].description, "Front");
        assert_eq!(cover_score, 20);
        assert_eq!(cover_idx, Some(1));
    }

    #[test]
    fn lookup_kate_category_and_utf8_sanitization() {
        assert_eq!(find_kate_category_name("SUB"), "Subtitles");
        assert_eq!(find_kate_category_name("K-SLD-I"), "Slides (images)");
        assert_eq!(find_kate_category_name("NOPE"), "Unknown category");

        let (sanitized, valid) = ensure_utf8(b"abc\xffdef");
        assert!(!valid);
        assert_eq!(sanitized, "abc?def");
    }
}
