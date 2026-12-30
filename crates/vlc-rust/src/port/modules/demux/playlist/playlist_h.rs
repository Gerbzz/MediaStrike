//! Playlist import module common declarations and helpers (`modules/demux/playlist/playlist.h`).
//!
//! Ported from `videolan/vlc` (`modules/demux/playlist/playlist.h` and its
//! companion common functions in `modules/demux/playlist/playlist.c`).
//!
//! Copyright (C) 2004 VLC authors and VideoLAN
//! Authors: Sigmund Augdal Helberg <dnumgis@videolan.org>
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
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::fmt;

use crate::prelude::*;

/// Input item type classification (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Net,
    Playlist,
    Node,
}

/// Playlist item type constant (`ITEM_TYPE_PLAYLIST`).
pub const ITEM_TYPE_PLAYLIST: ItemType = ItemType::Playlist;

/// Default playlist stream PTS delay (300 ms in VLC ticks).
pub const PLAYLIST_DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Input item representation (`input_item_t`) produced or updated by playlist demuxers.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    /// Item MRL / URI (`psz_uri`).
    pub uri: String,
    /// Human-readable display title (`psz_name`).
    pub name: Option<String>,
    /// Item duration in VLC ticks (`i_duration`), or `VLC_TICK_INVALID` if unknown.
    pub duration: VlcTick,
    /// Item type (`i_type`).
    pub item_type: ItemType,
    /// Metadata dictionary (`p_meta`).
    pub meta: VlcMeta,
    /// Per-item VLC options (`ppsz_options`).
    pub options: Vec<String>,
    /// Child subitems appended when importing a playlist (`input_item_node_t`).
    pub subitems: Vec<InputItem>,
}

impl InputItem {
    /// Creates a new input item with the given URI and optional display name.
    pub fn new(uri: impl Into<String>, name: Option<String>) -> Self {
        Self {
            uri: uri.into(),
            name,
            duration: VLC_TICK_INVALID,
            item_type: ItemType::Unknown,
            meta: VlcMeta::new(),
            options: Vec::new(),
            subitems: Vec::new(),
        }
    }

    /// Appends a child subitem node to this input item.
    pub fn add_subitem(&mut self, item: InputItem) {
        self.subitems.push(item);
    }
}

/// Stream abstraction (`stream_t`) backing a playlist source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistStream {
    /// Canonical or base URL of the stream (`psz_url`).
    pub url: Option<String>,
    /// Optional MIME / content type (`psz_mime`).
    pub content_type: Option<String>,
    /// Buffered stream bytes.
    data: Vec<u8>,
    /// Current read cursor offset.
    pos: usize,
}

impl PlaylistStream {
    /// Creates a new in-memory playlist stream from raw bytes and an optional URL.
    pub fn new(data: Vec<u8>, url: Option<String>) -> Self {
        Self {
            url,
            content_type: None,
            data,
            pos: 0,
        }
    }

    /// Returns the total byte length if known.
    pub fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    /// Returns the current byte offset within the stream.
    pub fn tell(&self) -> usize {
        self.pos
    }

    /// Returns the remaining unread slice of the stream.
    pub fn remaining(&self) -> &[u8] {
        &self.data[self.pos..]
    }

    /// Peeks up to `max_len` bytes without advancing the cursor.
    pub fn peek(&self, max_len: usize) -> &[u8] {
        let rem = self.remaining();
        let len = rem.len().min(max_len);
        &rem[..len]
    }

    /// Reads up to `buf.len()` bytes into `buf`, advancing the cursor.
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        let rem = self.remaining();
        let n = rem.len().min(buf.len());
        buf[..n].copy_from_slice(&rem[..n]);
        self.pos += n;
        n
    }

    /// Reads the next line (stripping trailing `\r`/`\n`), returning `None` at EOF.
    pub fn read_line(&mut self) -> Option<String> {
        if self.pos >= self.data.len() {
            return None;
        }
        let start = self.pos;
        let mut end = start;
        while end < self.data.len() && self.data[end] != b'\n' {
            end += 1;
        }
        let next_pos = if end < self.data.len() { end + 1 } else { end };
        if end > start && self.data[end - 1] == b'\r' {
            end -= 1;
        }
        self.pos = next_pos;
        Some(String::from_utf8_lossy(&self.data[start..end]).into_owned())
    }

    /// Seeks to an absolute byte offset in the stream.
    pub fn seek(&mut self, offset: usize) -> VlcResult<()> {
        if offset > self.data.len() {
            return Err(VlcError::InvalidArg(format!(
                "seek offset {offset} exceeds stream size {}",
                self.data.len()
            )));
        }
        self.pos = offset;
        Ok(())
    }
}

/// Playlist demuxer object context (`stream_t` / `vlc_object_t`) passed to `Import_*` and `Close_*`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistDemuxContext {
    /// Current playlist input item (`p_input_item`).
    pub p_input_item: Option<InputItem>,
    /// Underlying source stream (`s`).
    pub s: Option<PlaylistStream>,
    /// Base URL for relative MRL resolution (`psz_url`).
    pub base_url: Option<String>,
    /// Whether ad-skipping heuristics are enabled (`playlist-skip-ads`).
    pub skip_ads: bool,
    /// Whether Shoutcast adult content is shown (`shoutcast-show-adult`).
    pub show_adult: bool,
}

impl PlaylistDemuxContext {
    /// Creates a new playlist demux context with a source stream and optional target input item.
    pub fn new(source: Option<PlaylistStream>, input_item: Option<InputItem>) -> Self {
        let base_url = source.as_ref().and_then(|src| src.url.clone());
        Self {
            p_input_item: input_item,
            s: source,
            base_url,
            skip_ads: true,
            show_adult: false,
        }
    }
}

/// Returns the current playlist input item (`GetCurrentItem(obj)` macro in `playlist.h`).
#[inline]
pub fn get_current_item(obj: &PlaylistDemuxContext) -> Option<&InputItem> {
    obj.p_input_item.as_ref()
}

/// Returns a mutable reference to the current playlist input item (`GetCurrentItem(obj)`).
#[inline]
pub fn get_current_item_mut(obj: &mut PlaylistDemuxContext) -> Option<&mut InputItem> {
    obj.p_input_item.as_mut()
}

/// Returns the underlying source stream (`GetSource(obj)` macro in `playlist.h`).
#[inline]
pub fn get_source(obj: &PlaylistDemuxContext) -> Option<&PlaylistStream> {
    obj.s.as_ref()
}

/// Returns a mutable reference to the underlying source stream (`GetSource(obj)`).
#[inline]
pub fn get_source_mut(obj: &mut PlaylistDemuxContext) -> Option<&mut PlaylistStream> {
    obj.s.as_mut()
}

/// Stream control queries handled by [`playlist_control`] (`enum stream_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamQuery {
    GetType,
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    GetContentType,
    SetPauseState(bool),
}

/// Typed return payload for [`playlist_control`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    ItemType(ItemType),
    Bool(bool),
    Size(Option<u64>),
    Tick(VlcTick),
    Text(Option<String>),
}

/// Implements `PlaylistControl(stream_t *p_access, int i_query, va_list args)` from `playlist.h`.
///
/// Responds to `STREAM_GET_TYPE` with [`ITEM_TYPE_PLAYLIST`] and delegates remaining queries
/// according to VLC's directory/playlist stream control defaults.
pub fn playlist_control(
    access: &PlaylistStream,
    query: StreamQuery,
) -> VlcResult<StreamControlValue> {
    match query {
        StreamQuery::GetType => Ok(StreamControlValue::ItemType(ITEM_TYPE_PLAYLIST)),
        StreamQuery::CanSeek
        | StreamQuery::CanFastSeek
        | StreamQuery::CanPause
        | StreamQuery::CanControlPace => Ok(StreamControlValue::Bool(false)),
        StreamQuery::GetSize => Ok(StreamControlValue::Size(access.size())),
        StreamQuery::GetPtsDelay => Ok(StreamControlValue::Tick(PLAYLIST_DEFAULT_PTS_DELAY)),
        StreamQuery::GetContentType => {
            Ok(StreamControlValue::Text(access.content_type.clone()))
        }
        StreamQuery::SetPauseState(_) => Err(VlcError::Unsupported(
            "playlist stream does not support pause state changes".to_owned(),
        )),
    }
}

/// Playlist importer format identifiers matching every `Import_*` / `Close_*`
/// module declaration in `modules/demux/playlist/playlist.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaylistFormat {
    /// `Import_M3U`
    M3u,
    /// `Import_RAM`
    Ram,
    /// `Import_PLS`
    Pls,
    /// `Import_B4S`
    B4s,
    /// `Import_DVB`
    Dvb,
    /// `Import_podcast`
    Podcast,
    /// `Import_xspf` / `Close_xspf`
    Xspf,
    /// `Import_Shoutcast`
    Shoutcast,
    /// `Import_ASX`
    Asx,
    /// `Import_SGIMB` / `Close_SGIMB`
    Sgimb,
    /// `Import_QTL`
    Qtl,
    /// `Import_IFO` / `Close_IFO`
    Ifo,
    /// `Import_BDMV` / `Close_BDMV`
    Bdmv,
    /// `Import_iTML`
    Itml,
    /// `Import_WMS`
    Wms,
    /// `Import_WPL` / `Close_WPL`
    Wpl,
}

impl PlaylistFormat {
    /// Returns the canonical upstream C import symbol name from `playlist.h`.
    pub const fn import_symbol(self) -> &'static str {
        match self {
            Self::M3u => "Import_M3U",
            Self::Ram => "Import_RAM",
            Self::Pls => "Import_PLS",
            Self::B4s => "Import_B4S",
            Self::Dvb => "Import_DVB",
            Self::Podcast => "Import_podcast",
            Self::Xspf => "Import_xspf",
            Self::Shoutcast => "Import_Shoutcast",
            Self::Asx => "Import_ASX",
            Self::Sgimb => "Import_SGIMB",
            Self::Qtl => "Import_QTL",
            Self::Ifo => "Import_IFO",
            Self::Bdmv => "Import_BDMV",
            Self::Itml => "Import_iTML",
            Self::Wms => "Import_WMS",
            Self::Wpl => "Import_WPL",
        }
    }

    /// Returns the upstream C close symbol name if declared in `playlist.h`.
    pub const fn close_symbol(self) -> Option<&'static str> {
        match self {
            Self::Xspf => Some("Close_xspf"),
            Self::Sgimb => Some("Close_SGIMB"),
            Self::Ifo => Some("Close_IFO"),
            Self::Bdmv => Some("Close_BDMV"),
            Self::Wpl => Some("Close_WPL"),
            _ => None,
        }
    }
}

impl fmt::Display for PlaylistFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.import_symbol())
    }
}

/// Callback signature matching `int Import_*(vlc_object_t *)`.
pub type ImportCallback = fn(&mut PlaylistDemuxContext) -> VlcResult<()>;

/// Callback signature matching `void Close_*(vlc_object_t *)`.
pub type CloseCallback = fn(&mut PlaylistDemuxContext);

/// Trait implemented by playlist format importers declared in `playlist.h`.
pub trait PlaylistImporter {
    /// Identifies the playlist format implemented by this importer.
    fn format(&self) -> PlaylistFormat;

    /// Checks whether the stream matches this playlist format.
    fn probe(&self, stream: &PlaylistStream) -> bool;

    /// Parses the stream and populates `obj.p_input_item` subitems (`Import_*`).
    fn import(&mut self, obj: &mut PlaylistDemuxContext) -> VlcResult<()>;

    /// Releases importer-specific state when closing (`Close_*`).
    fn close(&mut self, _obj: &mut PlaylistDemuxContext) {}
}

/// Static descriptor for each playlist submodule declared in `playlist.h` / `playlist.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaylistModuleDescriptor {
    pub format: PlaylistFormat,
    pub description: &'static str,
    pub shortcuts: &'static [&'static str],
    pub extensions: &'static [&'static str],
    pub priority: u32,
    pub has_close: bool,
}

/// Complete table of playlist submodules declared in `modules/demux/playlist/playlist.h`.
pub const PLAYLIST_MODULE_DESCRIPTORS: &[PlaylistModuleDescriptor] = &[
    PlaylistModuleDescriptor {
        format: PlaylistFormat::M3u,
        description: "M3U playlist import",
        shortcuts: &["m3u", "m3u8"],
        extensions: &["m3u", "m3u8"],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Ram,
        description: "RAM playlist import",
        shortcuts: &["ram"],
        extensions: &["ram"],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Pls,
        description: "PLS playlist import",
        shortcuts: &["pls"],
        extensions: &["pls"],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::B4s,
        description: "B4S playlist import",
        shortcuts: &["b4s", "shout-b4s"],
        extensions: &["b4s"],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Dvb,
        description: "DVB playlist import",
        shortcuts: &["dvb"],
        extensions: &[],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Podcast,
        description: "Podcast parser",
        shortcuts: &["podcast"],
        extensions: &[],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Xspf,
        description: "XSPF playlist import",
        shortcuts: &["xspf"],
        extensions: &["xspf"],
        priority: 10,
        has_close: true,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Shoutcast,
        description: "Shoutcast playlist import",
        shortcuts: &["shoutcast"],
        extensions: &[],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Asx,
        description: "ASX playlist import",
        shortcuts: &["asx"],
        extensions: &["asx", "wax", "wvx"],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Sgimb,
        description: "Kasenna MediaBase parser",
        shortcuts: &["sgimb"],
        extensions: &[],
        priority: 10,
        has_close: true,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Qtl,
        description: "QuickTime Media Link importer",
        shortcuts: &["qtl"],
        extensions: &["qtl"],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Ifo,
        description: "Dummy IFO demux",
        shortcuts: &["ifo"],
        extensions: &["ifo"],
        priority: 12,
        has_close: true,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Bdmv,
        description: "Dummy BDMV demux",
        shortcuts: &["bdmv"],
        extensions: &["bdmv"],
        priority: 12,
        has_close: true,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Itml,
        description: "iTunes Music Library importer",
        shortcuts: &["itml"],
        extensions: &["xml"],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Wms,
        description: "Windows Media Server metafile import",
        shortcuts: &["wms"],
        extensions: &[],
        priority: 10,
        has_close: false,
    },
    PlaylistModuleDescriptor {
        format: PlaylistFormat::Wpl,
        description: "WPL playlist import",
        shortcuts: &["wpl"],
        extensions: &["wpl"],
        priority: 10,
        has_close: true,
    },
];

/// Looks up a playlist module descriptor by format enum.
pub fn descriptor_for_format(format: PlaylistFormat) -> &'static PlaylistModuleDescriptor {
    PLAYLIST_MODULE_DESCRIPTORS
        .iter()
        .find(|d| d.format == format)
        .expect("all PlaylistFormat variants are present in PLAYLIST_MODULE_DESCRIPTORS")
}

/// Looks up a playlist module descriptor by case-insensitive shortcut name.
pub fn find_descriptor_by_shortcut(shortcut: &str) -> Option<&'static PlaylistModuleDescriptor> {
    PLAYLIST_MODULE_DESCRIPTORS.iter().find(|d| {
        d.shortcuts
            .iter()
            .any(|s| s.eq_ignore_ascii_case(shortcut))
    })
}

/// Looks up a playlist module descriptor by case-insensitive file extension (without leading dot).
pub fn find_descriptor_by_extension(ext: &str) -> Option<&'static PlaylistModuleDescriptor> {
    let trimmed = ext.strip_prefix('.').unwrap_or(ext);
    PLAYLIST_MODULE_DESCRIPTORS.iter().find(|d| {
        d.extensions
            .iter()
            .any(|e| e.eq_ignore_ascii_case(trimmed))
    })
}

/// Resolves a playlist location (`ProcessMRL(const char *, const char *)` in `playlist.h`).
///
/// Resolves a resource location `mrl` within a playlist relative to the playlist `base` URL:
/// - Returns `None` if `mrl` is `None`.
/// - Converts Windows UNC paths (`\\server\share\...`) and drive-letter paths (`C:\...`)
///   into `file://` URIs.
/// - Fixes up unencoded spaces, control bytes, and non-ASCII UTF-8 bytes.
/// - Resolves relative URI references against `base` according to RFC 3986.
/// - Falls back to preserving VLC scheme-extension URLs (`scheme://...` where scheme
///   characters are in `[A-Za-z0-9+-./]`).
pub fn process_mrl(mrl: Option<&str>, base: Option<&str>) -> Option<String> {
    let orig = mrl?;

    if is_windows_unc_path(orig) || is_windows_drive_path(orig) {
        return Some(windows_path_to_file_uri(orig));
    }

    let fixed = uri_fixup(orig);
    if let Some(resolved) = uri_resolve(base, &fixed) {
        return Some(resolved);
    }

    if has_valid_vlc_scheme_extension(orig) {
        return Some(orig.to_owned());
    }

    None
}

fn is_windows_unc_path(s: &str) -> bool {
    s.starts_with("\\\\")
}

fn is_windows_drive_path(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b.len() == 2 || b[2] == b'\\' || b[2] == b'/')
}

fn windows_path_to_file_uri(path: &str) -> String {
    let mut out = String::from("file://");
    let rest = if let Some(unc) = path.strip_prefix("\\\\") {
        unc
    } else {
        out.push('/');
        path
    };

    for &byte in rest.as_bytes() {
        if byte == b'\\' || byte == b'/' {
            out.push('/');
        } else if is_uri_unreserved(byte) || byte == b':' {
            out.push(byte as char);
        } else {
            push_percent_encoded(&mut out, byte);
        }
    }
    out
}

fn is_uri_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

fn is_uri_allowed_in_fixup(b: u8) -> bool {
    is_uri_unreserved(b)
        || matches!(
            b,
            b':' | b'/'
                | b'?'
                | b'#'
                | b'['
                | b']'
                | b'@'
                | b'!'
                | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
        )
}

fn push_percent_encoded(out: &mut String, byte: u8) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    out.push('%');
    out.push(HEX[(byte >> 4) as usize] as char);
    out.push(HEX[(byte & 0x0F) as usize] as char);
}

fn uri_fixup(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' {
            if i + 2 < bytes.len()
                && bytes[i + 1].is_ascii_hexdigit()
                && bytes[i + 2].is_ascii_hexdigit()
            {
                out.push('%');
                out.push(bytes[i + 1] as char);
                out.push(bytes[i + 2] as char);
                i += 3;
                continue;
            }
            push_percent_encoded(&mut out, b);
        } else if is_uri_allowed_in_fixup(b) {
            out.push(b as char);
        } else {
            push_percent_encoded(&mut out, b);
        }
        i += 1;
    }
    out
}

fn is_rfc3986_scheme(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b[0].is_ascii_alphabetic()
        && b[1..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.'))
}

fn has_valid_vlc_scheme_extension(s: &str) -> bool {
    let Some(idx) = s.find("://") else {
        return false;
    };
    if idx == 0 {
        return false;
    }
    s[..idx]
        .as_bytes()
        .iter()
        .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.' | b'/'))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedUri<'a> {
    scheme: Option<&'a str>,
    authority: Option<&'a str>,
    path: &'a str,
    query: Option<&'a str>,
    fragment: Option<&'a str>,
}

fn parse_uri_ref(input: &str) -> ParsedUri<'_> {
    let (before_frag, fragment) = match input.find('#') {
        Some(idx) => (&input[..idx], Some(&input[idx + 1..])),
        None => (input, None),
    };
    let (before_query, query) = match before_frag.find('?') {
        Some(idx) => (&before_frag[..idx], Some(&before_frag[idx + 1..])),
        None => (before_frag, None),
    };

    let (scheme, after_scheme) = match before_query.find(':') {
        Some(colon) => {
            let candidate = &before_query[..colon];
            let delim_pos = before_query.find(['/', '?', '#']).unwrap_or(usize::MAX);
            if colon < delim_pos && is_rfc3986_scheme(candidate) {
                (Some(candidate), &before_query[colon + 1..])
            } else {
                (None, before_query)
            }
        }
        None => (None, before_query),
    };

    let (authority, path) = if let Some(rest) = after_scheme.strip_prefix("//") {
        match rest.find('/') {
            Some(slash) => (Some(&rest[..slash]), &rest[slash..]),
            None => (Some(rest), ""),
        }
    } else {
        (None, after_scheme)
    };

    ParsedUri {
        scheme,
        authority,
        path,
        query,
        fragment,
    }
}

fn remove_dot_segments(path: &str) -> String {
    let mut buf = path.to_owned();
    let mut out = String::with_capacity(path.len());

    while !buf.is_empty() {
        if buf.starts_with("../") {
            buf.drain(..3);
        } else if buf.starts_with("./") {
            buf.drain(..2);
        } else if buf.starts_with("/./") {
            buf.replace_range(..3, "/");
        } else if buf == "/." {
            buf.replace_range(..2, "/");
        } else if buf.starts_with("/../") {
            buf.replace_range(..4, "/");
            pop_last_segment(&mut out);
        } else if buf == "/.." {
            buf.replace_range(..3, "/");
            pop_last_segment(&mut out);
        } else if buf == "." || buf == ".." {
            buf.clear();
        } else {
            let next_slash = if buf.starts_with('/') {
                buf[1..].find('/').map(|i| i + 1)
            } else {
                buf.find('/')
            };
            match next_slash {
                Some(idx) => {
                    out.push_str(&buf[..idx]);
                    buf.drain(..idx);
                }
                None => {
                    out.push_str(&buf);
                    buf.clear();
                }
            }
        }
    }

    out
}

fn pop_last_segment(out: &mut String) {
    if let Some(pos) = out.rfind('/') {
        out.truncate(pos);
    } else {
        out.clear();
    }
}

fn merge_paths(base_has_authority: bool, base_path: &str, rel_path: &str) -> String {
    if base_has_authority && base_path.is_empty() {
        let mut merged = String::with_capacity(1 + rel_path.len());
        merged.push('/');
        merged.push_str(rel_path);
        merged
    } else if let Some(last_slash) = base_path.rfind('/') {
        let mut merged = String::with_capacity(last_slash + 1 + rel_path.len());
        merged.push_str(&base_path[..=last_slash]);
        merged.push_str(rel_path);
        merged
    } else {
        rel_path.to_owned()
    }
}

fn format_uri(
    scheme: Option<&str>,
    authority: Option<&str>,
    path: &str,
    query: Option<&str>,
    fragment: Option<&str>,
) -> String {
    let mut result = String::new();
    if let Some(sc) = scheme {
        result.push_str(sc);
        result.push(':');
    }
    if let Some(auth) = authority {
        result.push_str("//");
        result.push_str(auth);
    }
    result.push_str(path);
    if let Some(q) = query {
        result.push('?');
        result.push_str(q);
    }
    if let Some(frag) = fragment {
        result.push('#');
        result.push_str(frag);
    }
    result
}

fn uri_resolve(base: Option<&str>, reference: &str) -> Option<String> {
    let r = parse_uri_ref(reference);

    if r.scheme.is_some() {
        let path = remove_dot_segments(r.path);
        return Some(format_uri(r.scheme, r.authority, &path, r.query, r.fragment));
    }

    let base_str = base?;
    let b = parse_uri_ref(base_str);
    b.scheme?;

    let (t_scheme, t_authority, t_path, t_query) = if r.authority.is_some() {
        (
            b.scheme,
            r.authority,
            remove_dot_segments(r.path),
            r.query,
        )
    } else if r.path.is_empty() {
        (
            b.scheme,
            b.authority,
            b.path.to_owned(),
            r.query.or(b.query),
        )
    } else if r.path.starts_with('/') {
        (
            b.scheme,
            b.authority,
            remove_dot_segments(r.path),
            r.query,
        )
    } else {
        let merged = merge_paths(b.authority.is_some(), b.path, r.path);
        (
            b.scheme,
            b.authority,
            remove_dot_segments(&merged),
            r.query,
        )
    };

    Some(format_uri(
        t_scheme,
        t_authority,
        &t_path,
        t_query,
        r.fragment,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_mrl_resolves_relative_and_absolute_urls() {
        assert_eq!(process_mrl(None, Some("https://example.com/list.m3u")), None);
        assert_eq!(
            process_mrl(
                Some("https://cdn.example.net/stream.aac"),
                Some("https://example.com/list.m3u")
            ),
            Some("https://cdn.example.net/stream.aac".to_owned())
        );
        assert_eq!(
            process_mrl(
                Some("tracks/01 intro.flac"),
                Some("https://example.com/albums/rock/list.m3u")
            ),
            Some("https://example.com/albums/rock/tracks/01%20intro.flac".to_owned())
        );
        assert_eq!(
            process_mrl(
                Some("../shared/bonus.ogg"),
                Some("file:///media/music/pop/playlist.m3u")
            ),
            Some("file:///media/music/shared/bonus.ogg".to_owned())
        );
        assert_eq!(
            process_mrl(
                Some("/root/live.ts"),
                Some("http://example.com/sub/dir/list.m3u")
            ),
            Some("http://example.com/root/live.ts".to_owned())
        );
    }

    #[test]
    fn process_mrl_handles_windows_paths_and_vlc_scheme_extensions() {
        assert_eq!(
            process_mrl(Some("C:\\Music\\Track 01.mp3"), None),
            Some("file:///C:/Music/Track%2001.mp3".to_owned())
        );
        assert_eq!(
            process_mrl(Some("\\\\nas01\\share\\clip.mkv"), None),
            Some("file://nas01/share/clip.mkv".to_owned())
        );
        assert_eq!(
            process_mrl(Some("dvd/simple:///dev/sr0"), None),
            Some("dvd/simple:///dev/sr0".to_owned())
        );
        assert_eq!(process_mrl(Some("relative_only.mp3"), None), None);
    }

    #[test]
    fn playlist_control_and_context_accessors() {
        let stream = PlaylistStream::new(b"#EXTM3U\n".to_vec(), Some("file:///test.m3u".into()));
        assert_eq!(
            playlist_control(&stream, StreamQuery::GetType),
            Ok(StreamControlValue::ItemType(ITEM_TYPE_PLAYLIST))
        );
        assert_eq!(
            playlist_control(&stream, StreamQuery::CanSeek),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            playlist_control(&stream, StreamQuery::GetSize),
            Ok(StreamControlValue::Size(Some(8)))
        );
        assert_eq!(
            playlist_control(&stream, StreamQuery::GetPtsDelay),
            Ok(StreamControlValue::Tick(PLAYLIST_DEFAULT_PTS_DELAY))
        );

        let item = InputItem::new("file:///test.m3u", Some("Test".into()));
        let mut ctx = PlaylistDemuxContext::new(Some(stream), Some(item));
        assert_eq!(get_current_item(&ctx).map(|i| i.uri.as_str()), Some("file:///test.m3u"));
        assert_eq!(get_source(&ctx).and_then(|s| s.size()), Some(8));

        let mut line_buf = Vec::new();
        if let Some(src) = get_source_mut(&mut ctx) {
            assert_eq!(src.read_line(), Some("#EXTM3U".to_owned()));
            assert_eq!(src.read_line(), None);
            src.seek(0).expect("seek to 0 should succeed");
            line_buf.resize(4, 0);
            assert_eq!(src.read(&mut line_buf), 4);
            assert_eq!(&line_buf, b"#EXT");
        }
    }

    #[test]
    fn descriptor_table_covers_all_upstream_formats() {
        assert_eq!(PLAYLIST_MODULE_DESCRIPTORS.len(), 16);
        assert_eq!(PlaylistFormat::M3u.import_symbol(), "Import_M3U");
        assert_eq!(PlaylistFormat::Xspf.close_symbol(), Some("Close_xspf"));
        assert_eq!(PlaylistFormat::M3u.close_symbol(), None);

        let xspf = descriptor_for_format(PlaylistFormat::Xspf);
        assert!(xspf.has_close);
        assert_eq!(
            find_descriptor_by_shortcut("M3U8").map(|d| d.format),
            Some(PlaylistFormat::M3u)
        );
        assert_eq!(
            find_descriptor_by_extension(".B4S").map(|d| d.format),
            Some(PlaylistFormat::B4s)
        );
        assert_eq!(
            descriptor_for_format(PlaylistFormat::Bdmv).priority,
            12
        );
    }
}
