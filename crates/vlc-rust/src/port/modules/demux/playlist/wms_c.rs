//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/wms.c`.
//!
//! Windows Media Server metafile (`[Reference]`) playlist demuxer.
//!
//! Upstream provenance:
//! - Source: `modules/demux/playlist/wms.c`
//! - Copyright (C) 2004-2019 VLC authors and VideoLAN
//! - Authors: Clément Stenac <zorglub@videolan.org>,
//!   Sigmund Augdal Helberg <dnumgis@videolan.org>
//! - License: LGPL-2.1-or-later

use std::fmt;
use std::io::{BufRead, BufReader, Cursor};

use crate::prelude::*;

/// Expected magic header line at the start of a WMS metafile.
pub const WMS_REFERENCE_HEADER: &str = "[Reference]";

/// Minimum peek length checked by upstream `Import_WMS` (`vlc_stream_Peek(..., 10)`).
pub const WMS_PEEK_MIN_LEN: usize = 10;

/// HTTP URL scheme prefix rewritten to MMSH by `ReadDir`.
pub const HTTP_SCHEME_PREFIX: &str = "http://";

/// MMSH scheme name substituted over `"http"` to force MMSH access/demux.
pub const MMSH_SCHEME_PREFIX: &str = "mmsh";

/// A parsed playlist entry produced by the WMS metafile demuxer (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WmsItem {
    /// Numeric reference index parsed from `Ref<id>`.
    pub id: u32,
    /// Rewritten media URI (`http://` forced to `mmsh://`).
    pub uri: String,
    /// Item display name (mirrors `input_item_New(value, value)`).
    pub name: String,
}

/// Non-fatal diagnostic emitted while parsing lines in `read_dir` (`msg_Warn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WmsWarning {
    /// Line did not contain `'='`.
    UnexpectedEntry { line: String },
    /// Key before `'='` did not match `"Ref%u"`.
    UnexpectedEntryKey { key: String },
}

impl fmt::Display for WmsWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEntry { line } => write!(f, "unexpected entry \"{line}\""),
            Self::UnexpectedEntryKey { key } => write!(f, "unexpected entry key \"{key}\""),
        }
    }
}

/// Parsed playlist output from `read_dir`, containing subitems and non-fatal warnings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WmsPlaylist {
    pub items: Vec<WmsItem>,
    pub warnings: Vec<WmsWarning>,
}

/// Opened WMS metafile demuxer instance (mirrors `Import_WMS` binding `ReadDir`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WmsDemuxer {
    data: Vec<u8>,
}

impl WmsDemuxer {
    /// Probes and opens a WMS metafile from raw stream bytes (`Import_WMS`).
    pub fn open(data: &[u8]) -> VlcResult<Self> {
        import_wms(data)
    }

    /// Reads and parses all playlist entries (`ReadDir`).
    pub fn read_dir(&self) -> VlcResult<WmsPlaylist> {
        read_dir(&self.data)
    }

    /// Returns whether this demuxer represents a playlist (`PlaylistControl`).
    pub const fn is_playlist(&self) -> bool {
        true
    }

    /// Returns the underlying raw stream bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

/// Checks whether a stream prefix matches the WMS `[Reference]` metafile header.
///
/// Mirrors `Import_WMS` checking at least `WMS_PEEK_MIN_LEN` (10) bytes and
/// comparing against `"[Reference]"` (11 bytes) without any out-of-bounds read.
pub fn is_wms_metafile(peek: &[u8]) -> bool {
    peek.len() >= WMS_PEEK_MIN_LEN && peek.starts_with(WMS_REFERENCE_HEADER.as_bytes())
}

/// Probes raw stream bytes and constructs a [`WmsDemuxer`] if it is a WMS metafile (`Import_WMS`).
pub fn import_wms(data: &[u8]) -> VlcResult<WmsDemuxer> {
    if !is_wms_metafile(data) {
        return Err(VlcError::Generic("not a WMS metafile".to_owned()));
    }
    Ok(WmsDemuxer {
        data: data.to_vec(),
    })
}

/// Parses a `"Ref%u"` key as matched by `sscanf(key, "Ref%u", &id) == 1`.
pub fn parse_ref_key(key: &str) -> Option<u32> {
    let rest = key.strip_prefix("Ref")?.trim_start();
    let digit_len = rest
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_len == 0 {
        return None;
    }
    rest[..digit_len].parse::<u32>().ok()
}

/// Rewrites a leading case-insensitive `"http://"` scheme to `"mmsh://"` to force MMSH access/demux.
pub fn rewrite_wms_url(value: &str) -> String {
    if value
        .get(..HTTP_SCHEME_PREFIX.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(HTTP_SCHEME_PREFIX))
    {
        let mut rewritten = String::with_capacity(value.len());
        rewritten.push_str(MMSH_SCHEME_PREFIX);
        rewritten.push_str(&value[MMSH_SCHEME_PREFIX.len()..]);
        rewritten
    } else {
        value.to_owned()
    }
}

/// Parses WMS metafile entries from a buffered byte reader (`ReadDir`).
pub fn read_dir_from_reader<R: BufRead>(reader: &mut R) -> VlcResult<WmsPlaylist> {
    let mut playlist = WmsPlaylist::default();
    let mut raw_line = Vec::new();

    loop {
        raw_line.clear();
        let bytes_read = reader
            .read_until(b'\n', &mut raw_line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if bytes_read == 0 {
            break;
        }

        if raw_line.last() == Some(&b'\n') {
            raw_line.pop();
            if raw_line.last() == Some(&b'\r') {
                raw_line.pop();
            }
        }

        let Ok(line) = std::str::from_utf8(&raw_line) else {
            continue;
        };

        if line == WMS_REFERENCE_HEADER {
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            playlist.warnings.push(WmsWarning::UnexpectedEntry {
                line: line.to_owned(),
            });
            continue;
        };

        let Some(id) = parse_ref_key(key) else {
            playlist.warnings.push(WmsWarning::UnexpectedEntryKey {
                key: key.to_owned(),
            });
            continue;
        };

        let uri = rewrite_wms_url(value);
        playlist.items.push(WmsItem {
            id,
            name: uri.clone(),
            uri,
        });
    }

    Ok(playlist)
}

/// Parses WMS metafile entries from raw stream bytes (`ReadDir`).
pub fn read_dir(data: &[u8]) -> VlcResult<WmsPlaylist> {
    let mut reader = BufReader::new(Cursor::new(data));
    read_dir_from_reader(&mut reader)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_import_wms_probe() {
        assert!(!is_wms_metafile(b""));
        assert!(!is_wms_metafile(b"[Reference"));
        assert!(!is_wms_metafile(b"[playlist]\nFile1=http://example.com"));
        assert!(import_wms(b"[playlist]").is_err());

        let valid = b"[Reference]\r\nRef1=http://example.com/stream\r\n";
        assert!(is_wms_metafile(valid));
        let demux = import_wms(valid).expect("valid WMS header should open");
        assert!(demux.is_playlist());
    }

    #[test]
    fn test_read_dir_parses_refs_and_rewrites_http() {
        let input = b"[Reference]\r\n\
            Ref1=http://stream.example.com/live\r\n\
            Ref2=HTTP://backup.example.com:8080/live\r\n\
            Ref3=https://secure.example.com/live\r\n\
            Ref4=mms://media.example.com/live\r\n";

        let demux = WmsDemuxer::open(input).expect("open WMS");
        let playlist = demux.read_dir().expect("read_dir");

        assert!(playlist.warnings.is_empty());
        assert_eq!(
            playlist.items,
            vec![
                WmsItem {
                    id: 1,
                    uri: "mmsh://stream.example.com/live".to_owned(),
                    name: "mmsh://stream.example.com/live".to_owned(),
                },
                WmsItem {
                    id: 2,
                    uri: "mmsh://backup.example.com:8080/live".to_owned(),
                    name: "mmsh://backup.example.com:8080/live".to_owned(),
                },
                WmsItem {
                    id: 3,
                    uri: "https://secure.example.com/live".to_owned(),
                    name: "https://secure.example.com/live".to_owned(),
                },
                WmsItem {
                    id: 4,
                    uri: "mms://media.example.com/live".to_owned(),
                    name: "mms://media.example.com/live".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn test_read_dir_skips_non_utf8_and_warns_on_malformed_entries() {
        let mut input = Vec::new();
        input.extend_from_slice(b"[Reference]\n");
        input.extend_from_slice(b"Ref1=\xff\xfe\xfd\n");
        input.extend_from_slice(b"dangling_line_without_equals\n");
        input.extend_from_slice(b"Title=My Stream\n");
        input.extend_from_slice(b"Ref=http://missing-id.example.com\n");
        input.extend_from_slice(b"Ref10=Http://ok.example.com/path?a=b\n");

        let playlist = read_dir(&input).expect("read_dir should succeed with warnings");
        assert_eq!(
            playlist.items,
            vec![WmsItem {
                id: 10,
                uri: "mmsh://ok.example.com/path?a=b".to_owned(),
                name: "mmsh://ok.example.com/path?a=b".to_owned(),
            }]
        );
        assert_eq!(
            playlist.warnings,
            vec![
                WmsWarning::UnexpectedEntry {
                    line: "dangling_line_without_equals".to_owned(),
                },
                WmsWarning::UnexpectedEntryKey {
                    key: "Title".to_owned(),
                },
                WmsWarning::UnexpectedEntryKey {
                    key: "Ref".to_owned(),
                },
            ]
        );
        assert_eq!(
            playlist.warnings[0].to_string(),
            "unexpected entry \"dangling_line_without_equals\""
        );
        assert_eq!(
            playlist.warnings[1].to_string(),
            "unexpected entry key \"Title\""
        );
    }

    #[test]
    fn test_rewrite_url_and_parse_ref_key_edges() {
        assert_eq!(rewrite_wms_url("http://"), "mmsh://");
        assert_eq!(rewrite_wms_url("hTtP://host/a"), "mmsh://host/a");
        assert_eq!(rewrite_wms_url("https://host/a"), "https://host/a");
        assert_eq!(rewrite_wms_url("http"), "http");

        assert_eq!(parse_ref_key("Ref0"), Some(0));
        assert_eq!(parse_ref_key("Ref42"), Some(42));
        assert_eq!(parse_ref_key("Ref"), None);
        assert_eq!(parse_ref_key("Refabc"), None);
        assert_eq!(parse_ref_key("Foo1"), None);
    }
}
