//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/pls.c`.
//!
//! Upstream source: `videolan/vlc/modules/demux/playlist/pls.c`
//! Copyright (C) 2004 VLC authors and VideoLAN
//! Authors: Clément Stenac <zorglub@videolan.org>,
//!          Sigmund Augdal Helberg <dnumgis@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::io::{BufRead, BufReader, Read};

use crate::prelude::*;

/// Magic header prefix for PLS playlist files (`[playlist]`).
pub const PLS_HEADER: &[u8; 10] = b"[playlist]";

/// File extension recognized by the PLS playlist importer.
pub const PLS_EXTENSION: &str = ".pls";

/// Minimum number of peeked bytes required by `Import_PLS`.
pub const PLS_MIN_PEEK_BYTES: usize = 10;

/// Playlist item type returned by `PlaylistControl(STREAM_GET_TYPE)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamItemType {
    Playlist,
}

/// Control queries supported by the PLS playlist demuxer (`PlaylistControl`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlsControlQuery {
    GetType,
}

/// Diagnostic severity matching VLC `msg_Dbg` / `msg_Warn`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlsLogLevel {
    Debug,
    Warn,
}

/// Diagnostic message emitted during PLS probing or parsing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlsDiagnostic {
    pub level: PlsLogLevel,
    pub message: String,
}

/// A single entry extracted from a PLS playlist (`input_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlsItem {
    /// Numeric entry suffix from `FileN` / `TitleN` / `LengthN`.
    pub item_index: i32,
    /// Resolved Media Resource Locator (`ProcessMRL(psz_value, psz_url)`).
    pub mrl: String,
    /// Optional human-readable entry title (`TitleN`).
    pub title: Option<String>,
    /// Optional duration parsed from `LengthN` (seconds converted to `VlcTick`),
    /// or `VLC_TICK_INVALID` when absent or non-positive.
    pub duration: VlcTick,
    /// Additional metadata associated with the item.
    pub meta: VlcMeta,
}

/// Result of parsing a PLS playlist via `ReadDir`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlsPlaylist {
    /// Parsed `Version=...` value if present.
    pub version: Option<String>,
    /// Parsed `NumberOfEntries=...` value if present.
    pub declared_entries: Option<i32>,
    /// Ordered list of playlist items appended to `p_subitems`.
    pub items: Vec<PlsItem>,
    /// Diagnostics collected during parsing (`msg_Dbg` / `msg_Warn`).
    pub diagnostics: Vec<PlsDiagnostic>,
}

/// Stateful PLS playlist demuxer mirroring `Import_PLS` and `ReadDir`.
#[derive(Debug, Clone)]
pub struct PlsDemux {
    /// Source playlist URL or path (`p_demux->psz_url`).
    pub url: Option<String>,
    /// Diagnostics recorded during `open` (`Import_PLS`).
    pub diagnostics: Vec<PlsDiagnostic>,
}

impl PlsDemux {
    /// Probes an input stream buffer/prefix according to `Import_PLS`.
    ///
    /// Requires at least 10 peekable bytes and either a case-insensitive
    /// `[playlist]` header prefix or a `.pls` extension on `url`.
    pub fn open(peek: &[u8], url: Option<&str>) -> VlcResult<Self> {
        let mut diagnostics = Vec::new();

        if peek.len() < PLS_MIN_PEEK_BYTES {
            diagnostics.push(PlsDiagnostic {
                level: PlsLogLevel::Debug,
                message: "not enough data".to_string(),
            });
            return Err(VlcError::Generic("not enough data".to_string()));
        }

        let has_header = peek[..PLS_MIN_PEEK_BYTES].eq_ignore_ascii_case(PLS_HEADER);
        let has_ext = url.is_some_and(|u| stream_has_extension(u, PLS_EXTENSION));

        if !has_header && !has_ext {
            return Err(VlcError::Generic(
                "not a valid PLS playlist file".to_string(),
            ));
        }

        diagnostics.push(PlsDiagnostic {
            level: PlsLogLevel::Debug,
            message: "found valid PLS playlist file".to_string(),
        });

        Ok(Self {
            url: url.map(ToOwned::to_owned),
            diagnostics,
        })
    }

    /// Handles `PlaylistControl` queries (`STREAM_GET_TYPE`).
    pub fn control(&self, query: PlsControlQuery) -> VlcResult<StreamItemType> {
        match query {
            PlsControlQuery::GetType => Ok(StreamItemType::Playlist),
        }
    }

    /// Parses the PLS playlist stream from `reader`, returning all discovered
    /// items and diagnostics (`ReadDir`).
    pub fn read_dir<R: Read>(&self, reader: R) -> VlcResult<PlsPlaylist> {
        read_pls_dir(reader, self.url.as_deref())
    }
}

/// Entry point mirroring `Import_PLS` on raw bytes and an optional stream URL.
pub fn import_pls(data: &[u8], url: Option<&str>) -> VlcResult<PlsPlaylist> {
    let demux = PlsDemux::open(data, url)?;
    let mut playlist = demux.read_dir(data)?;
    let mut combined = demux.diagnostics;
    combined.append(&mut playlist.diagnostics);
    playlist.diagnostics = combined;
    Ok(playlist)
}

/// Direct pure-Rust equivalent of `ReadDir` in `modules/demux/playlist/pls.c`.
pub fn read_pls_dir<R: Read>(reader: R, base_url: Option<&str>) -> VlcResult<PlsPlaylist> {
    let mut buf_reader = BufReader::new(reader);
    let mut playlist = PlsPlaylist::default();

    let mut name: Option<String> = None;
    let mut mrl: Option<String> = None;
    let mut length_secs: Option<i64> = None;
    let mut current_item: i32 = -1;
    let mut ascii = true;
    let mut unicode = true;

    let mut raw_line = Vec::new();
    loop {
        raw_line.clear();
        let bytes_read = buf_reader
            .read_until(b'\n', &mut raw_line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if bytes_read == 0 {
            break;
        }

        // Strip trailing CR/LF like `vlc_stream_ReadLine`.
        while matches!(raw_line.last(), Some(b'\n' | b'\r')) {
            raw_line.pop();
        }

        if ascii && !is_ascii(&raw_line) {
            unicode = is_utf8(&raw_line);
            ascii = false;
        }

        let line = if !unicode {
            from_latin1(&raw_line)
        } else {
            String::from_utf8_lossy(&raw_line).into_owned()
        };

        if starts_with_ignore_ascii_case(&line, "[playlist]") {
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            continue;
        };

        if key.eq_ignore_ascii_case("version") {
            playlist.version = Some(value.to_string());
            playlist.diagnostics.push(PlsDiagnostic {
                level: PlsLogLevel::Debug,
                message: format!("pls file version: {value}"),
            });
            continue;
        }

        if key.eq_ignore_ascii_case("numberofentries") {
            let entries = c_atoi(value);
            playlist.declared_entries = Some(entries);
            playlist.diagnostics.push(PlsDiagnostic {
                level: PlsLogLevel::Debug,
                message: format!("pls should have {entries} entries"),
            });
            continue;
        }

        // Find the number part of `file1`, `title1`, `length1`, etc.
        let Some(new_item) = parse_item_number(key) else {
            playlist.diagnostics.push(PlsDiagnostic {
                level: PlsLogLevel::Warn,
                message: "couldn't find number of items".to_string(),
            });
            continue;
        };

        if current_item == -1 {
            current_item = new_item;
        } else if current_item != new_item {
            // We found a new item; insert the previous one.
            flush_item(
                &mut playlist,
                current_item,
                mrl.take(),
                name.take(),
                length_secs.take(),
            );
            current_item = new_item;
        }

        if starts_with_ignore_ascii_case(key, "file") {
            mrl = process_mrl(value, base_url);
        } else if starts_with_ignore_ascii_case(key, "title") {
            name = Some(value.to_string());
        } else if starts_with_ignore_ascii_case(key, "length") {
            // Duration in seconds (ignored for item creation in upstream pls.c,
            // retained here on PlsItem.duration when valid).
            let parsed = c_atoi(value) as i64;
            length_secs = if parsed > 0 { Some(parsed) } else { None };
        } else {
            playlist.diagnostics.push(PlsDiagnostic {
                level: PlsLogLevel::Warn,
                message: format!("unknown key found in pls file: {key}"),
            });
        }
    }

    // Add last object.
    flush_item(
        &mut playlist,
        current_item,
        mrl.take(),
        name.take(),
        length_secs.take(),
    );

    Ok(playlist)
}

fn flush_item(
    playlist: &mut PlsPlaylist,
    item_index: i32,
    mrl: Option<String>,
    title: Option<String>,
    length_secs: Option<i64>,
) {
    if let Some(resolved_mrl) = mrl {
        let mut meta = VlcMeta::new();
        if let Some(ref t) = title {
            meta.set("title", t.clone());
        }
        let duration = length_secs.map(vlc_tick_from_sec).unwrap_or(VLC_TICK_INVALID);
        playlist.items.push(PlsItem {
            item_index,
            mrl: resolved_mrl,
            title,
            duration,
            meta,
        });
    } else {
        playlist.diagnostics.push(PlsDiagnostic {
            level: PlsLogLevel::Warn,
            message: format!("no file= part found for item {item_index}"),
        });
    }
}

/// Checks whether a stream URL or path ends with the given extension
/// (case-insensitive), ignoring query string and fragment (`stream_HasExtension`).
pub fn stream_has_extension(url: &str, ext: &str) -> bool {
    let base = url.split(['?', '#']).next().unwrap_or(url);
    if base.len() < ext.len() {
        return false;
    }
    let tail = &base[base.len() - ext.len()..];
    tail.eq_ignore_ascii_case(ext)
}

/// Returns `true` if all bytes are 7-bit ASCII (`IsASCII`).
fn is_ascii(bytes: &[u8]) -> bool {
    bytes.iter().all(|&b| b < 0x80)
}

/// Returns `true` if the byte slice is valid UTF-8 (`IsUTF8`).
fn is_utf8(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok()
}

/// Converts ISO-8859-1 bytes to a UTF-8 `String` (`FromLatin1`).
fn from_latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

fn starts_with_ignore_ascii_case(s: &str, prefix: &str) -> bool {
    s.get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

/// Mirrors `sscanf(psz_key, "%*[^0-9]%d", &i_new_item) == 1`.
///
/// Requires at least one leading non-ASCII-digit character followed by
/// decimal digits.
fn parse_item_number(key: &str) -> Option<i32> {
    let first_digit = key.bytes().position(|b| b.is_ascii_digit())?;
    if first_digit == 0 {
        return None;
    }
    let digits_slice = &key[first_digit..];
    let end = digits_slice
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(digits_slice.len());
    digits_slice[..end].parse::<i32>().ok()
}

/// Mirrors C `atoi()` behavior for numeric fields like `NumberOfEntries`.
fn c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let mut chars = trimmed.chars().peekable();
    let negative = match chars.peek() {
        Some(&'-') => {
            chars.next();
            true
        }
        Some(&'+') => {
            chars.next();
            false
        }
        _ => false,
    };

    let mut acc: i64 = 0;
    let mut any_digit = false;
    for ch in chars {
        if let Some(d) = ch.to_digit(10) {
            any_digit = true;
            acc = acc.saturating_mul(10).saturating_add(d as i64);
        } else {
            break;
        }
    }
    if !any_digit {
        return 0;
    }
    let signed = if negative { -acc } else { acc };
    signed.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Resolves a playlist resource location relative to the playlist base URL
/// (`ProcessMRL` in `modules/demux/playlist/playlist.c`).
pub fn process_mrl(input: &str, base_url: Option<&str>) -> Option<String> {
    let bytes = input.as_bytes();

    // UNC path (`\\server\share`) or Windows drive path (`C:\...`).
    if input.starts_with("\\\\")
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
    {
        return Some(path_to_file_uri(input));
    }

    let fixed = uri_fixup(input);

    if let Some(base) = base_url {
        if let Some(resolved) = uri_resolve(base, &fixed) {
            return Some(resolved);
        }
    } else if has_valid_uri_scheme(&fixed) {
        return Some(fixed);
    }

    // Back-compatibility fallback for `scheme://...` URLs.
    if has_valid_uri_scheme(input) {
        return Some(input.to_string());
    }

    Some(fixed)
}

fn has_valid_uri_scheme(s: &str) -> bool {
    let Some(pos) = s.find("://") else {
        return false;
    };
    if pos == 0 {
        return false;
    }
    s[..pos]
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.' | b'/'))
}

fn uri_fixup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b' ' => out.push_str("%20"),
            _ if b < 0x20 || b == 0x7f => {
                out.push_str(&format!("%{:02X}", b));
            }
            _ => out.push(b as char),
        }
    }
    out
}

fn path_to_file_uri(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    if normalized.starts_with("//") {
        format!("file:{normalized}")
    } else if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

fn uri_resolve(base: &str, rel: &str) -> Option<String> {
    if has_valid_uri_scheme(rel) {
        return Some(rel.to_string());
    }
    let rel_norm = rel.replace('\\', "/");
    let scheme_pos = base.find("://")?;
    let after_scheme = &base[scheme_pos + 3..];
    let (authority, base_path) = match after_scheme.find('/') {
        Some(slash_idx) => (
            &base[..scheme_pos + 3 + slash_idx],
            &after_scheme[slash_idx..],
        ),
        None => (base, "/"),
    };

    if rel_norm.starts_with('/') {
        return Some(format!("{authority}{rel_norm}"));
    }

    let dir = match base_path.rfind('/') {
        Some(last_slash) => &base_path[..=last_slash],
        None => "/",
    };

    let mut segments: Vec<&str> = Vec::new();
    for seg in dir.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    for seg in rel_norm.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }

    let joined = if segments.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", segments.join("/"))
    };
    Some(format!("{authority}{joined}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_accepts_header_or_pls_extension_and_rejects_short_or_unrelated() {
        // Short buffer (< 10 bytes) must fail even with .pls extension.
        assert!(PlsDemux::open(b"[play", Some("file:///list.pls")).is_err());

        // Case-insensitive [playlist] header succeeds without extension.
        let demux = PlsDemux::open(b"[PlayList]\nFile1=a.mp3\n", None).unwrap();
        assert_eq!(
            demux.control(PlsControlQuery::GetType).unwrap(),
            StreamItemType::Playlist
        );

        // .pls extension succeeds when >= 10 bytes even without leading header.
        assert!(PlsDemux::open(b"; comment\nFile1=a.mp3\n", Some("http://host/radio.PLS?x=1")).is_ok());

        // Neither header nor .pls extension fails.
        assert!(PlsDemux::open(b"#EXTM3U\nfoo.mp3\n", Some("http://host/list.m3u")).is_err());
    }

    #[test]
    fn parses_standard_pls_entries_with_reverse_field_order_and_relative_mrl() {
        let pls = concat!(
            "[playlist]\r\n",
            "Version=2\r\n",
            "NumberOfEntries=2\r\n",
            "Title1=First Track\r\n",
            "File1=tracks/song one.mp3\r\n",
            "Length1=185\r\n",
            "File2=https://stream.example.com/live\r\n",
            "Title2=Live Radio\r\n",
            "Length2=-1\r\n",
        );

        let parsed = import_pls(pls.as_bytes(), Some("http://media.local/playlists/top.pls"))
            .expect("valid pls");

        assert_eq!(parsed.version.as_deref(), Some("2"));
        assert_eq!(parsed.declared_entries, Some(2));
        assert_eq!(parsed.items.len(), 2);

        assert_eq!(parsed.items[0].item_index, 1);
        assert_eq!(
            parsed.items[0].mrl,
            "http://media.local/playlists/tracks/song%20one.mp3"
        );
        assert_eq!(parsed.items[0].title.as_deref(), Some("First Track"));
        assert_eq!(parsed.items[0].duration, vlc_tick_from_sec(185));
        assert_eq!(parsed.items[0].meta.get("title"), Some("First Track"));

        assert_eq!(parsed.items[1].item_index, 2);
        assert_eq!(parsed.items[1].mrl, "https://stream.example.com/live");
        assert_eq!(parsed.items[1].title.as_deref(), Some("Live Radio"));
        assert_eq!(parsed.items[1].duration, VLC_TICK_INVALID);
    }

    #[test]
    fn handles_latin1_fallback_and_missing_file_warnings() {
        // Entry 1 has only Title1 (missing File1) -> warning.
        // Entry 2 uses ISO-8859-1 byte 0xE9 ('é') which is invalid UTF-8.
        let mut raw = Vec::new();
        raw.extend_from_slice(b"[playlist]\n");
        raw.extend_from_slice(b"Title1=Orphan\n");
        raw.extend_from_slice(b"File2=http://example.org/stream\n");
        raw.extend_from_slice(b"Title2=Caf\xe9\n");
        raw.extend_from_slice(b"Extra2=ignored\n");
        raw.extend_from_slice(b"BadKey=no_number\n");

        let parsed = import_pls(&raw, None).expect("valid pls");
        assert_eq!(parsed.items.len(), 1);
        assert_eq!(parsed.items[0].item_index, 2);
        assert_eq!(parsed.items[0].title.as_deref(), Some("Café"));

        assert!(parsed
            .diagnostics
            .iter()
            .any(|d| d.level == PlsLogLevel::Warn && d.message.contains("no file= part found for item 1")));
        assert!(parsed
            .diagnostics
            .iter()
            .any(|d| d.level == PlsLogLevel::Warn && d.message.contains("unknown key found in pls file: Extra2")));
        assert!(parsed
            .diagnostics
            .iter()
            .any(|d| d.level == PlsLogLevel::Warn && d.message.contains("couldn't find number of items")));
    }

    #[test]
    fn parse_item_number_matches_c_sscanf_behavior() {
        assert_eq!(parse_item_number("File1"), Some(1));
        assert_eq!(parse_item_number("Title42"), Some(42));
        assert_eq!(parse_item_number("123File"), None);
        assert_eq!(parse_item_number("NoDigits"), None);
        assert_eq!(parse_item_number(""), None);
    }
}
