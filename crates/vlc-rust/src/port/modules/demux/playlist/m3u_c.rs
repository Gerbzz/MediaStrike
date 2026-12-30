//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/m3u.c`.
//!
//! Upstream provenance:
//! - File: `modules/demux/playlist/m3u.c` (M3U / M3U8 playlist format import)
//! - Copyright (C) 2004 VLC authors and VideoLAN
//! - Authors: Clément Stenac <zorglub@videolan.org>,
//!            Sigmund Augdal Helberg <dnumgis@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides M3U/M3U8 probing, encoding detection (`GuessEncoding` vs
//! `CheckUnicode`), `#EXTINF` / `#EXTGRP` / `#EXTVLCOPT` / `#EXTALBUMARTURL` /
//! `#PLAYLIST` directive parsing, IPTV attribute parsing (`tvg-logo`, `tvg-name`,
//! `tvg-language`, `tvg-id`, `group-title`), and relative MRL resolution.

use crate::prelude::*;

/// UTF-8 Byte Order Mark (`\xEF\xBB\xBF`).
pub const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// Minimum peek size required by `Import_M3U` without a BOM.
pub const M3U_MIN_PEEK_BYTES: usize = 8;

/// Minimum peek size required by `Import_M3U` when a UTF-8 BOM is present.
pub const M3U_MIN_BOM_PEEK_BYTES: usize = 12;

/// Maximum peek window inspected by `Import_M3U`.
pub const M3U_MAX_PEEK_BYTES: usize = 1024;

/// Indefinite duration sentinel (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = VLC_TICK_INVALID;

/// Known MIME types recognized by `Import_M3U` (compared ASCII case-insensitively).
pub const M3U_MIME_TYPES: &[&str] = &[
    "application/mpegurl",
    "application/x-mpegurl",
    "audio/mpegurl",
    "vnd.apple.mpegURL",
    "audio/x-mpegurl",
];

/// Known file extensions recognized by `Import_M3U`.
pub const M3U_EXTENSIONS: &[&str] = &[".m3u8", ".m3u", ".vlc"];

/// Metadata priority level (`vlc_meta_priority_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MetaPriority {
    #[default]
    Basic,
    Playlist,
}

/// Line character-encoding strategy corresponding to `pf_dup` in `m3u.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum M3uEncoding {
    /// `GuessEncoding`: accept valid UTF-8 as-is, otherwise convert from ISO-8859-1 (Latin-1).
    #[default]
    GuessEncoding,
    /// `CheckUnicode`: accept valid UTF-8 only; reject non-UTF-8 lines (`None`).
    CheckUnicode,
}

impl M3uEncoding {
    /// Decodes a raw byte slice according to this encoding mode.
    pub fn decode_bytes(self, bytes: &[u8]) -> Option<String> {
        match std::str::from_utf8(bytes) {
            Ok(s) => Some(s.to_owned()),
            Err(_) => match self {
                Self::GuessEncoding => Some(from_latin1(bytes)),
                Self::CheckUnicode => None,
            },
        }
    }
}

/// Converts ISO-8859-1 (Latin-1) bytes into a UTF-8 `String` (`FromLatin1`).
pub fn from_latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

/// Probe context passed to [`import_m3u`] (mirrors the stream metadata inspected by `Import_M3U`).
#[derive(Debug, Clone, Default)]
pub struct M3uProbeInfo<'a> {
    pub force: bool,
    pub url_or_name: Option<&'a str>,
    pub mime_type: Option<&'a str>,
}

/// Result of a successful [`import_m3u`] probe.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct M3uProbeMatch {
    /// Byte offset to skip at the start of the stream (3 when UTF-8 BOM is present, else 0).
    pub bom_offset: usize,
    /// Selected line decoding strategy (`GuessEncoding` or `CheckUnicode`).
    pub encoding: M3uEncoding,
}

/// Intermediate metadata accumulated while parsing directives before an entry URI (`struct entry_meta_s`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EntryMeta {
    pub name: Option<String>,
    pub artist: Option<String>,
    pub album_art: Option<String>,
    pub mrl: Option<String>,
    pub language: Option<String>,
    pub tvgid: Option<String>,
    pub grouptitle: Option<String>,
    pub duration: VlcTick,
    pub options: Vec<String>,
    pub priority: MetaPriority,
}

impl Default for EntryMeta {
    fn default() -> Self {
        Self::new()
    }
}

impl EntryMeta {
    /// Initializes an empty `EntryMeta` (`entry_meta_Init`).
    pub fn new() -> Self {
        Self {
            name: None,
            artist: None,
            album_art: None,
            mrl: None,
            language: None,
            tvgid: None,
            grouptitle: None,
            duration: INPUT_DURATION_INDEFINITE,
            options: Vec::new(),
            priority: MetaPriority::Basic,
        }
    }

    /// Resets all fields back to initial defaults (`entry_meta_Clean` + `entry_meta_Init`).
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

/// A parsed M3U playlist item (`CreateEntry` output).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct M3uItem {
    pub mrl: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub options: Vec<String>,
    pub meta: VlcMeta,
    pub meta_priority: MetaPriority,
    /// Additional XMLTV `tvg-id` info entry (`input_item_AddInfo(p_input, "XMLTV", "tvg-id", ...)`).
    pub xmltv_tvg_id: Option<String>,
}

/// A parsed M3U playlist (`input_item_node_t` result from `ReadDir`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct M3uPlaylist {
    pub title: Option<String>,
    pub items: Vec<M3uItem>,
}

/// Stateful M3U/M3U8 playlist demuxer mirroring `Import_M3U` + `ReadDir`.
#[derive(Debug, Clone)]
pub struct M3uDemuxer {
    encoding: M3uEncoding,
    base_url: Option<String>,
    bom_offset: usize,
}

impl M3uDemuxer {
    /// Probes stream header bytes and stream metadata (`Import_M3U`).
    pub fn probe(peek: &[u8], info: &M3uProbeInfo<'_>) -> VlcResult<Self> {
        let m = import_m3u(peek, info)?;
        Ok(Self {
            encoding: m.encoding,
            base_url: info.url_or_name.map(str::to_owned),
            bom_offset: m.bom_offset,
        })
    }

    /// Creates a demuxer directly with an explicit encoding and optional base URL.
    pub fn with_config(encoding: M3uEncoding, base_url: Option<String>) -> Self {
        Self {
            encoding,
            base_url,
            bom_offset: 0,
        }
    }

    /// Returns the detected encoding strategy (`pf_dup`).
    pub fn encoding(&self) -> M3uEncoding {
        self.encoding
    }

    /// Returns the number of BOM bytes consumed during probing (0 or 3).
    pub fn bom_offset(&self) -> usize {
        self.bom_offset
    }

    /// Parses the full M3U byte stream into a [`M3uPlaylist`] (`ReadDir`).
    ///
    /// If the demuxer was created via [`Self::probe`] and detected a UTF-8 BOM,
    /// leading BOM bytes at the start of `data` are skipped automatically.
    pub fn read_dir(&self, data: &[u8]) -> VlcResult<M3uPlaylist> {
        let slice = if self.bom_offset > 0 && data.starts_with(&UTF8_BOM) {
            &data[self.bom_offset..]
        } else {
            data
        };
        read_dir_with_encoding(slice, self.encoding, self.base_url.as_deref())
    }
}

/// Probes `peek` and stream metadata to determine if the input is an M3U playlist (`Import_M3U`).
pub fn import_m3u(peek: &[u8], info: &M3uProbeInfo<'_>) -> VlcResult<M3uProbeMatch> {
    let peek = &peek[..peek.len().min(M3U_MAX_PEEK_BYTES)];
    if peek.len() < M3U_MIN_PEEK_BYTES {
        return Err(VlcError::Generic("M3U peek buffer shorter than 8 bytes".into()));
    }

    let mut encoding = M3uEncoding::GuessEncoding;
    let mut bom_offset = 0usize;
    let mut body = peek;

    if peek.starts_with(&UTF8_BOM) {
        if peek.len() < M3U_MIN_BOM_PEEK_BYTES {
            return Err(VlcError::Generic("M3U BOM peek buffer shorter than 12 bytes".into()));
        }
        encoding = M3uEncoding::CheckUnicode;
        bom_offset = UTF8_BOM.len();
        body = &peek[bom_offset..];
    }

    if has_extension(info.url_or_name, ".m3u8") || starts_with_ignore_ascii_case(body, b"RTSPtext") {
        encoding = M3uEncoding::CheckUnicode;
    }

    let mime_matches = info
        .mime_type
        .is_some_and(|t| M3U_MIME_TYPES.iter().any(|m| t.eq_ignore_ascii_case(m)));
    let ext_matches = M3U_EXTENSIONS
        .iter()
        .any(|ext| has_extension(info.url_or_name, ext));

    let matched = info.force
        || body.starts_with(b"#EXTM3U")
        || mime_matches
        || ext_matches
        || starts_with_ignore_ascii_case(body, b"RTSPtext")
        || contains_url(body);

    if !matched {
        return Err(VlcError::Generic("input does not match M3U playlist format".into()));
    }

    Ok(M3uProbeMatch {
        bom_offset,
        encoding,
    })
}

/// Checks whether `peek` begins (after comments/blank lines) with a recognized URL scheme (`ContainsURL`).
pub fn contains_url(peek: &[u8]) -> bool {
    // sizeof("https://") == 9 in C
    const I_MAX: usize = 9;
    if peek.len() < I_MAX + 1 {
        return false;
    }

    let mut idx = 0usize;
    let mut b_newline = true;
    while idx + I_MAX + 1 < peek.len() {
        let byte = peek[idx];
        // Matches C `if (*ps <= 0) return false;` for signed `char` (NUL or non-ASCII high bit).
        if byte == 0 || byte >= 0x80 {
            return false;
        }

        if byte == b'\n' {
            idx += 1;
            b_newline = true;
            continue;
        }

        if b_newline {
            let search_end = (idx + I_MAX).min(peek.len());
            let window = &peek[idx..search_end];
            // Stop at NUL if present inside window (strnstr semantics).
            let effective = match window.iter().position(|&b| b == 0) {
                Some(nul) => &window[..nul],
                None => window,
            };
            if let Some(scheme_len) = find_subslice(effective, b"://") {
                let scheme = &effective[..scheme_len];
                match scheme_len {
                    3 if eq_ignore_ascii_case(scheme, b"mms")
                        || eq_ignore_ascii_case(scheme, b"ftp") =>
                    {
                        return true;
                    }
                    4 if eq_ignore_ascii_case(scheme, b"http")
                        || eq_ignore_ascii_case(scheme, b"rtsp")
                        || eq_ignore_ascii_case(scheme, b"ftps") =>
                    {
                        return true;
                    }
                    5 if eq_ignore_ascii_case(scheme, b"https")
                        || eq_ignore_ascii_case(scheme, b"ftpes") =>
                    {
                        return true;
                    }
                    _ => {}
                }
            }

            if byte != b'#' && byte != b'\n' && byte != b'\r' {
                return false;
            }
            b_newline = false;
        }

        idx += 1;
    }

    false
}

/// Converts a parsed [`EntryMeta`] into an [`M3uItem`] (`CreateEntry`).
pub fn create_entry(meta: &EntryMeta) -> VlcResult<M3uItem> {
    let mrl = meta
        .mrl
        .as_ref()
        .ok_or_else(|| VlcError::Generic("missing entry MRL".into()))?
        .clone();

    let mut vlc_meta = VlcMeta::new();
    if let Some(ref artist) = meta.artist {
        vlc_meta.set("artist", artist.clone());
    }
    if let Some(ref name) = meta.name {
        vlc_meta.set("title", name.clone());
    }
    if let Some(ref album_art) = meta.album_art {
        vlc_meta.set("artwork_url", album_art.clone());
    }
    if let Some(ref language) = meta.language {
        vlc_meta.set("language", language.clone());
    }
    if let Some(ref grouptitle) = meta.grouptitle {
        vlc_meta.set("publisher", grouptitle.clone());
    }

    Ok(M3uItem {
        mrl,
        name: meta.name.clone(),
        duration: meta.duration,
        options: meta.options.clone(),
        meta: vlc_meta,
        meta_priority: meta.priority,
        xmltv_tvg_id: meta.tvgid.clone(),
    })
}

/// Parses an M3U/M3U8 stream using the given encoding and optional base URL (`ReadDir`).
pub fn read_dir_with_encoding(
    data: &[u8],
    encoding: M3uEncoding,
    base_url: Option<&str>,
) -> VlcResult<M3uPlaylist> {
    let mut playlist = M3uPlaylist::default();
    let mut group: Option<String> = None;
    let mut meta = EntryMeta::new();

    for raw_line in LineIter::new(data) {
        let mut line = skip_leading_ws_and_crlf(raw_line);
        if line.is_empty() {
            continue;
        }

        if line[0] == b'#' {
            while let Some(&b) = line.first() {
                if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' || b == b'#' {
                    line = &line[1..];
                } else {
                    break;
                }
            }
            if line.is_empty() {
                continue;
            }

            if let Some(rest) = strip_prefix_ignore_ascii_case(line, b"EXTINF:") {
                meta.duration = INPUT_DURATION_INDEFINITE;
                parse_extinf(rest, encoding, &mut meta);
                meta.priority = MetaPriority::Playlist;
            } else if let Some(rest) = strip_prefix_ignore_ascii_case(line, b"EXTGRP:") {
                if !rest.is_empty() {
                    group = encoding.decode_bytes(rest);
                }
            } else if let Some(rest) = strip_prefix_ignore_ascii_case(line, b"EXTVLCOPT:") {
                if !rest.is_empty() {
                    if let Some(opt) = encoding.decode_bytes(rest) {
                        meta.options.push(opt);
                    }
                }
            } else if let Some(rest) = strip_prefix_ignore_ascii_case(line, b"EXTALBUMARTURL:") {
                if !rest.is_empty() {
                    meta.album_art = encoding.decode_bytes(rest);
                    meta.priority = MetaPriority::Playlist;
                }
            } else if let Some(rest) = strip_prefix_ignore_ascii_case(line, b"PLAYLIST:") {
                if let Some(title) = encoding.decode_bytes(rest) {
                    playlist.title = Some(title);
                } else {
                    playlist.title = Some(String::from_utf8_lossy(rest).into_owned());
                }
            }
        } else if starts_with_ignore_ascii_case(line, b"RTSPtext") {
            // Special case to handle QuickTime RTSPtext redirect files.
        } else {
            let decoded = encoding.decode_bytes(line);
            if meta.name.is_none() {
                if let Some(ref text) = decoded {
                    // Use filename/URI as name for entries without #EXTINF title.
                    meta.name = Some(text.clone());
                }
            }
            if meta.grouptitle.is_none() {
                if let Some(ref grp) = group {
                    meta.grouptitle = Some(grp.clone());
                }
            }

            meta.mrl = decoded.as_deref().and_then(|s| process_mrl(s, base_url));
            if let Ok(item) = create_entry(&meta) {
                playlist.items.push(item);
            }
            meta.reset();
        }
    }

    Ok(playlist)
}

/// Parses the title portion after `#EXTINF:<duration>,` (`parseEXTINFTitle`).
pub fn parse_extinf_title(bytes: &[u8], encoding: M3uEncoding, meta: &mut EntryMeta) {
    if let Some(pos) = find_subslice(bytes, b" - ") {
        // "EXTINF:time,artist - name" (0.8.2+ format with artist)
        let artist_bytes = &bytes[..pos];
        let name_bytes = &bytes[pos + 3..];
        if !artist_bytes.is_empty() {
            meta.artist = encoding.decode_bytes(artist_bytes);
        }
        if !name_bytes.is_empty() {
            meta.name = encoding.decode_bytes(name_bytes);
        }
        return;
    }

    if let Some(rest) = bytes.strip_prefix(b",") {
        // "EXTINF:time,,name"
        if !rest.is_empty() {
            meta.name = encoding.decode_bytes(rest);
        }
        return;
    }

    if let Some(comma) = bytes.iter().position(|&b| b == b',') {
        // "EXTINF:time,artist,name" (0.8.1- format)
        let artist_bytes = &bytes[..comma];
        let name_bytes = &bytes[comma + 1..];
        if !artist_bytes.is_empty() {
            meta.artist = encoding.decode_bytes(artist_bytes);
        }
        if !name_bytes.is_empty() {
            meta.name = encoding.decode_bytes(name_bytes);
        }
    } else if !bytes.is_empty() {
        // "EXTINF:time,name"
        meta.name = encoding.decode_bytes(bytes);
    }
}

/// Parses a single `key=value` or `key="value"` IPTV attribute (`parseEXTINFIptvDiots`).
pub fn parse_extinf_iptv_attr(bytes: &[u8], encoding: M3uEncoding, meta: &mut EntryMeta) {
    let Some(eq_pos) = bytes.iter().position(|&b| b == b'=') else {
        return;
    };

    let key = &bytes[..eq_pos];
    let val = &bytes[eq_pos + 1..];

    #[derive(Copy, Clone)]
    enum Target {
        AlbumArt,
        Name,
        Language,
        TvgId,
        GroupTitle,
    }

    let target = if let Some(sub) = strip_prefix_ignore_ascii_case(key, b"tvg-") {
        if eq_ignore_ascii_case(sub, b"logo") {
            Some(Target::AlbumArt)
        } else if eq_ignore_ascii_case(sub, b"name") {
            Some(Target::Name)
        } else if eq_ignore_ascii_case(sub, b"language") {
            Some(Target::Language)
        } else if eq_ignore_ascii_case(sub, b"id") {
            Some(Target::TvgId)
        } else {
            None
        }
    } else if eq_ignore_ascii_case(key, b"group-title") {
        Some(Target::GroupTitle)
    } else {
        None
    };

    let Some(target) = target else {
        return;
    };

    let slot = match target {
        Target::AlbumArt => &mut meta.album_art,
        Target::Name => &mut meta.name,
        Target::Language => &mut meta.language,
        Target::TvgId => &mut meta.tvgid,
        Target::GroupTitle => &mut meta.grouptitle,
    };

    // No overwrite if already populated.
    if slot.is_some() || val.is_empty() {
        return;
    }

    let raw_value = if val[0] == b'"' {
        if val.len() <= 2 {
            return;
        }
        &val[1..val.len() - 1]
    } else {
        val
    };

    *slot = encoding.decode_bytes(raw_value);
}

/// Parses inline `key="val"` IPTV attributes between duration and `,title` (`parseEXTINFIptvDiotsInDuration`).
///
/// Returns the slice immediately following the unescaped `,` title separator when present.
pub fn parse_extinf_iptv_attrs_in_duration<'a>(
    bytes: &'a [u8],
    encoding: M3uEncoding,
    meta: &mut EntryMeta,
) -> Option<&'a [u8]> {
    let mut i = 0usize;
    loop {
        while i < bytes.len() && (bytes[i] == b'\t' || bytes[i] == b' ') {
            i += 1;
        }

        let start = i;
        let mut b_escaped = false;
        let mut b_key = false;
        let mut b_value = false;
        let mut b_next = false;

        while !b_next {
            if i >= bytes.len() {
                if !b_escaped && b_value {
                    parse_extinf_iptv_attr(&bytes[start..i], encoding, meta);
                }
                return None;
            }

            match bytes[i] {
                b',' => {
                    if !b_escaped {
                        if b_value {
                            parse_extinf_iptv_attr(&bytes[start..i], encoding, meta);
                        }
                        return Some(&bytes[i + 1..]);
                    }
                }
                b'"' => {
                    if !b_escaped && b_value {
                        return None;
                    }
                    if !b_key {
                        return None;
                    }
                    if b_escaped {
                        parse_extinf_iptv_attr(&bytes[start..=i], encoding, meta);
                        b_next = true;
                    }
                    b_value = true;
                    b_escaped = !b_escaped;
                }
                b' ' => {
                    if !b_escaped {
                        if b_value {
                            parse_extinf_iptv_attr(&bytes[start..i], encoding, meta);
                        }
                        b_next = true;
                    }
                }
                b'=' => {
                    b_key = true;
                }
                _ => {
                    if b_key {
                        b_value = true;
                    }
                }
            }

            i += 1;
        }
    }
}

/// Parses `#EXTINF:` payload after the colon (`parseEXTINF`).
pub fn parse_extinf(bytes: &[u8], encoding: M3uEncoding, meta: &mut EntryMeta) {
    meta.name = None;
    meta.artist = None;

    let mut pos = 0usize;
    while pos < bytes.len() && (bytes[pos] == b'\t' || bytes[pos] == b' ') {
        pos += 1;
    }

    let (parsed_duration, consumed) = parse_c_float_prefix(&bytes[pos..]);
    if let Some(secs) = parsed_duration {
        if secs > 0.0 && secs.is_finite() {
            let ticks = secs * (CLOCK_FREQ as f64);
            meta.duration = if ticks >= VlcTick::MAX as f64 {
                VlcTick::MAX
            } else {
                ticks as VlcTick
            };
        }
    }
    pos += consumed;

    while pos < bytes.len() && (bytes[pos] == b'\t' || bytes[pos] == b' ') {
        pos += 1;
    }

    if pos >= bytes.len() {
        return;
    }

    if bytes[pos] == b',' {
        let rest = &bytes[pos + 1..];
        if !rest.is_empty() {
            parse_extinf_title(rest, encoding, meta);
        }
    } else if bytes[pos] >= b'A' && bytes[pos] <= b'z' {
        if let Some(title_bytes) = parse_extinf_iptv_attrs_in_duration(&bytes[pos..], encoding, meta) {
            if !title_bytes.is_empty() {
                meta.name = encoding.decode_bytes(title_bytes);
            }
        }
    }
}

/// Resolves a playlist entry URI/path relative to `base_url` (`ProcessMRL`).
pub fn process_mrl(raw: &str, base_url: Option<&str>) -> Option<String> {
    if raw.is_empty() {
        return None;
    }

    // Windows UNC paths (`\\server\share\file`) or drive-letter paths (`C:\...`).
    if raw.starts_with(r"\\")
        || (raw.len() >= 2
            && raw.as_bytes()[0].is_ascii_alphabetic()
            && raw.as_bytes()[1] == b':')
    {
        return Some(windows_path_to_file_uri(raw));
    }

    let fixed = uri_fixup(raw);
    if has_uri_scheme(&fixed) {
        return Some(fixed);
    }

    if let Some(base) = base_url {
        if let Some(resolved) = resolve_relative_uri(base, &fixed) {
            return Some(resolved);
        }
    }

    // Fallback matching VLC ProcessMRL: allow raw strings with valid `scheme://` prefix.
    if let Some(idx) = raw.find("://") {
        let scheme = &raw[..idx];
        if !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.' | b'/'))
        {
            return Some(raw.to_owned());
        }
    }

    if base_url.is_none() {
        Some(fixed)
    } else {
        None
    }
}

/// Iterator over `\n` / `\r\n` terminated lines, stripping trailing `\r` and `\n` like `vlc_stream_ReadLine`.
struct LineIter<'a> {
    rem: &'a [u8],
}

impl<'a> LineIter<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { rem: data }
    }
}

impl<'a> Iterator for LineIter<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        if self.rem.is_empty() {
            return None;
        }
        match self.rem.iter().position(|&b| b == b'\n') {
            Some(pos) => {
                let mut line = &self.rem[..pos];
                if line.ends_with(b"\r") {
                    line = &line[..line.len() - 1];
                }
                self.rem = &self.rem[pos + 1..];
                Some(line)
            }
            None => {
                let mut line = self.rem;
                if line.ends_with(b"\r") {
                    line = &line[..line.len() - 1];
                }
                self.rem = &[];
                Some(line)
            }
        }
    }
}

fn skip_leading_ws_and_crlf(mut bytes: &[u8]) -> &[u8] {
    while let Some(&b) = bytes.first() {
        if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
            bytes = &bytes[1..];
        } else {
            break;
        }
    }
    bytes
}

fn has_extension(url_or_name: Option<&str>, ext: &str) -> bool {
    let Some(s) = url_or_name else {
        return false;
    };
    let clean = s.split(['?', '#']).next().unwrap_or(s);
    if clean.len() < ext.len() {
        return false;
    }
    clean[clean.len() - ext.len()..].eq_ignore_ascii_case(ext)
}

fn starts_with_ignore_ascii_case(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.len() >= needle.len() && haystack[..needle.len()].eq_ignore_ascii_case(needle)
}

fn strip_prefix_ignore_ascii_case<'a>(haystack: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    if starts_with_ignore_ascii_case(haystack, prefix) {
        Some(&haystack[prefix.len()..])
    } else {
        None
    }
}

fn eq_ignore_ascii_case(a: &[u8], b: &[u8]) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Parses a C-locale float prefix (`vlc_strtof_c`) returning `(value, bytes_consumed)`.
fn parse_c_float_prefix(bytes: &[u8]) -> (Option<f64>, usize) {
    let mut i = 0usize;
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    let num_start = i;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }

    let mut has_digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            has_digits = true;
            i += 1;
        }
    }

    if !has_digits {
        return (None, 0);
    }

    // Optional exponent (`e` / `E`).
    let exp_save = i;
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exp_digits_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_digits_start {
            i = exp_save;
        }
    }

    let Ok(s) = std::str::from_utf8(&bytes[num_start..i]) else {
        return (None, 0);
    };
    match s.parse::<f64>() {
        Ok(val) => (Some(val), i),
        Err(_) => (None, 0),
    }
}

fn has_uri_scheme(s: &str) -> bool {
    let Some(colon) = s.find(':') else {
        return false;
    };
    let rest = &s[colon + 1..];
    if !rest.starts_with("//") {
        return false;
    }
    let scheme = &s[..colon];
    let mut chars = scheme.bytes();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn uri_fixup(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b == b' ' {
            out.push_str("%20");
        } else if b < 0x20 || b >= 0x7F {
            out.push('%');
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        } else {
            out.push(b as char);
        }
    }
    out
}

fn windows_path_to_file_uri(path: &str) -> String {
    let replaced = path.replace('\\', "/");
    if let Some(unc) = replaced.strip_prefix("//") {
        format!("file://{}", uri_fixup(unc))
    } else {
        format!("file:///{}", uri_fixup(&replaced))
    }
}

fn resolve_relative_uri(base: &str, rel: &str) -> Option<String> {
    let scheme_end = base.find("://")?;
    let scheme_and_sep = &base[..scheme_end + 3];
    let after_scheme = &base[scheme_end + 3..];

    let path_start = after_scheme.find('/').unwrap_or(after_scheme.len());
    let authority = &after_scheme[..path_start];
    let base_path_full = &after_scheme[path_start..];
    let base_path = base_path_full.split(['?', '#']).next().unwrap_or(base_path_full);

    if rel.starts_with("//") {
        let scheme = &base[..scheme_end];
        return Some(format!("{scheme}:{rel}"));
    }

    if rel.starts_with('/') {
        return Some(format!("{scheme_and_sep}{authority}{}", normalize_uri_path(rel)));
    }

    let (rel_path, rel_suffix) = match rel.find(['?', '#']) {
        Some(idx) => (&rel[..idx], &rel[idx..]),
        None => (rel, ""),
    };

    if rel_path.is_empty() {
        return Some(format!("{scheme_and_sep}{authority}{base_path}{rel_suffix}"));
    }

    let base_dir = match base_path.rfind('/') {
        Some(pos) => &base_path[..=pos],
        None => "/",
    };
    let combined = format!("{base_dir}{rel_path}");
    let normalized = normalize_uri_path(&combined);
    Some(format!("{scheme_and_sep}{authority}{normalized}{rel_suffix}"))
}

fn normalize_uri_path(path: &str) -> String {
    let mut stack: Vec<&str> = Vec::new();
    let trailing_slash = path.ends_with('/') || path.ends_with("/.") || path.ends_with("/..");
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }
    let mut out = String::from("/");
    out.push_str(&stack.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_detects_bom_m3u8_and_mime_types() {
        let mut with_bom = Vec::from(UTF8_BOM);
        with_bom.extend_from_slice(b"#EXTM3U\nhttps://example.org/stream.ts\n");

        let demux = M3uDemuxer::probe(
            &with_bom,
            &M3uProbeInfo {
                force: false,
                url_or_name: Some("http://example.org/live.m3u8?token=1"),
                mime_type: None,
            },
        )
        .expect("BOM + #EXTM3U should match");
        assert_eq!(demux.bom_offset(), 3);
        assert_eq!(demux.encoding(), M3uEncoding::CheckUnicode);

        let by_mime = import_m3u(
            b"track01.mp3\ntrack02.mp3\n",
            &M3uProbeInfo {
                force: false,
                url_or_name: None,
                mime_type: Some("audio/x-mpegurl"),
            },
        )
        .expect("MIME type should match");
        assert_eq!(by_mime.bom_offset, 0);
        assert_eq!(by_mime.encoding, M3uEncoding::GuessEncoding);

        assert!(
            import_m3u(
                b"not a playlist at all",
                &M3uProbeInfo::default(),
            )
            .is_err()
        );
    }

    #[test]
    fn contains_url_recognizes_supported_schemes_after_comments() {
        let ok = b"# comment line\n\r\nhttps://cdn.example.com/live.ts\n";
        assert!(contains_url(ok));

        let rtsp = b"#EXTM3U\nRTSP://media.example.org/stream\n";
        assert!(contains_url(rtsp));

        let non_url = b"# comment\nlocal_file.mp3\nhttps://too-late.example/a\n";
        assert!(!contains_url(non_url));
    }

    #[test]
    fn parses_extm3u_iptv_attributes_groups_options_and_latin1() {
        let mut playlist_bytes = Vec::new();
        playlist_bytes.extend_from_slice(
            b"#EXTM3U\n\
              #PLAYLIST:My Radio Mix\n\
              #EXTGRP:News\n\
              #EXTVLCOPT:http-user-agent=MediaStrike/1.0\n\
              #EXTINF:123.5 tvg-id=\"ch1\" tvg-name=\"Channel One\" tvg-logo=\"https://img.test/1.png\" tvg-language=\"en\" group-title=\"Override\",Ignored Or Fallback Title\n\
              streams/ch1.m3u8\n\
              #EXTALBUMARTURL:https://img.test/cover.jpg\n\
              #EXTINF:45,Artist Name - Track Title\n\
              ",
        );
        // ISO-8859-1 byte 0xE9 ('é') in filename triggers GuessEncoding -> Latin-1 fallback
        playlist_bytes.extend_from_slice(b"caf\xe9.mp3\n");

        let demux = M3uDemuxer::probe(
            &playlist_bytes,
            &M3uProbeInfo {
                force: false,
                url_or_name: Some("https://host.example/lists/master.m3u"),
                mime_type: None,
            },
        )
        .expect("playlist should probe");

        let parsed = demux.read_dir(&playlist_bytes).expect("parse succeeds");
        assert_eq!(parsed.title.as_deref(), Some("My Radio Mix"));
        assert_eq!(parsed.items.len(), 2);

        let first = &parsed.items[0];
        assert_eq!(first.mrl, "https://host.example/lists/streams/ch1.m3u8");
        assert_eq!(first.duration, vlc_tick_from_ms(123_500));
        assert_eq!(first.name.as_deref(), Some("Ignored Or Fallback Title"));
        assert_eq!(first.meta.get("artwork_url"), Some("https://img.test/1.png"));
        assert_eq!(first.meta.get("language"), Some("en"));
        assert_eq!(first.meta.get("publisher"), Some("Override"));
        assert_eq!(first.xmltv_tvg_id.as_deref(), Some("ch1"));
        assert_eq!(first.options, vec!["http-user-agent=MediaStrike/1.0"]);
        assert_eq!(first.meta_priority, MetaPriority::Playlist);

        let second = &parsed.items[1];
        assert_eq!(second.mrl, "https://host.example/lists/caf%C3%A9.mp3");
        assert_eq!(second.duration, vlc_tick_from_sec(45));
        assert_eq!(second.meta.get("artist"), Some("Artist Name"));
        assert_eq!(second.meta.get("title"), Some("Track Title"));
        assert_eq!(second.meta.get("artwork_url"), Some("https://img.test/cover.jpg"));
        assert_eq!(second.meta.get("publisher"), Some("News"));
    }

    #[test]
    fn parses_legacy_extinf_formats_and_iptv_commas_in_quotes() {
        let mut meta = EntryMeta::new();
        parse_extinf(b" -1,,Only Title", M3uEncoding::GuessEncoding, &mut meta);
        assert_eq!(meta.duration, INPUT_DURATION_INDEFINITE);
        assert_eq!(meta.artist, None);
        assert_eq!(meta.name.as_deref(), Some("Only Title"));

        let mut meta2 = EntryMeta::new();
        parse_extinf(
            b"-1 tvg-logo=\"https://a/b,c.png\" ,News, Live",
            M3uEncoding::CheckUnicode,
            &mut meta2,
        );
        assert_eq!(
            meta2.album_art.as_deref(),
            Some("https://a/b,c.png")
        );
        assert_eq!(meta2.name.as_deref(), Some("News, Live"));
    }
}
