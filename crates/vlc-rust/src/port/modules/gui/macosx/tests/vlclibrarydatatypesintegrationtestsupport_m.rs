//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryDataTypesIntegrationTestSupport.m`
//! (and its public interface in `VLCLibraryDataTypesIntegrationTestSupport.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/tests/VLCLibraryDataTypesIntegrationTestSupport.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) / LGPL-2.1-or-later
//!
//! This module provides a self-contained pure-Rust media library integration test
//! lifecycle, fixture preparation (ID3v1/ID3v2 audio tags and Base64 MP4 video
//! fixtures), SQL batch fixture serialization and transactional execution,
//! media-library discovery wait state machine, and entity mutation/cascade deletion
//! helpers.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::prelude::*;

/// Upstream VLC module identifier (`MODULE_NAME`).
pub const MODULE_NAME: &str = "test_macosx_medialibrary_integration";
/// Upstream VLC plugin capability (`set_capability("interface", 0)`).
pub const MODULE_CAPABILITY: &str = "interface";
/// Upstream VLC plugin priority.
pub const MODULE_PRIORITY: i32 = 0;

/// Deadline (seconds) for the out-of-process SQL fixture helper (`30 * NSEC_PER_SEC`).
pub const SQL_HELPER_TIMEOUT_SECS: u64 = 30;
/// Deadline (seconds) for media discovery wait (`45 * NSEC_PER_SEC`).
pub const DISCOVERY_TIMEOUT_SECS: u64 = 45;
/// Deadline (seconds) for integration interface initialization (`15 * NSEC_PER_SEC`).
pub const INTERFACE_TIMEOUT_SECS: u64 = 15;
/// Maximum number of MRLs accepted by a single discovery wait (`6`).
pub const MAX_DISCOVERY_MEDIA_URLS: usize = 6;
/// Fixed byte size of an ID3v1 tag (`128`).
pub const ID3V1_TAG_SIZE: usize = 128;

/// Default LibVLC arguments used when starting the integration test instance.
pub const LIBVLC_INTEGRATION_ARGS: [&str; 8] = [
    "--ignore-config",
    "--no-plugins-scan",
    "--vout=dummy",
    "--aout=dummy",
    "--text-renderer=dummy",
    "--no-auto-preparse",
    "--media-library",
    "--no-ml-network-discovery",
];

/// Base64-encoded minimal MP4/H.264 video fixture from `VLCLibraryDataTypesIntegrationVideoFixtureBase64`.
pub const VIDEO_FIXTURE_BASE64: &str = "AAAAIGZ0eXBpc29tAAACAGlzb21pc28yYXZjMW1wNDEAAAMVbW9vdgAAAGxtdmhkAAAAAAAAAAAAAAAAAAAD6AAAA+gAAQAAAQAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAgAAAj90cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAABAAAAAAAAA+gAAAAAAAAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAABAAAAAQAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAAPoAAAAAAABAAAAAAG3bWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAABAAAAAQABVxAAAAAAALWhkbHIAAAAAAAAAAHZpZGUAAAAAAAAAAAAAAABWaWRlb0hhbmRsZXIAAAABYm1pbmYAAAAUdm1oZAAAAAEAAAAAAAAAAAAAACRkaW5mAAAAHGRyZWYAAAAAAAAAAQAAAAx1cmwgAAAAAQAAASJzdGJsAAAAvnN0c2QAAAAAAAAAAQAAAK5hdmMxAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAAAABAAEABIAAAASAAAAAAAAAABFUxhdmM2Mi4yOC4xMDEgbGlieDI2NAAAAAAAAAAAAAAAGP//AAAANGF2Y0MBZAAK/+EAF2dkAAqs2V7ARAAAAwAEAAADAAg8SJZYAQAGaOvjyyLA/fj4AAAAABBwYXNwAAAAAQAAAAEAAAAUYnRydAAAAAAAABYoAAAAAAAAABhzdHRzAAAAAAAAAAEAAAABAABAAAAAABxzdHNjAAAAAAAAAAEAAAABAAAAAQAAAAEAAAAUc3RzegAAAAAAAALFAAAAAQAAABRzdGNvAAAAAAAAAAEAAANFAAAAYnVkdGEAAABabWV0YQAAAAAAAAAhaGRscgAAAAAAAAAAbWRpcmFwcGwAAAAAAAAAAAAAAAAtaWxzdAAAACWpdG9vAAAAHWRhdGEAAAABAAAAAExhdmY2Mi4xMi4xMDEAAAAIZnJlZQAAAs1tZGF0AAACrQYF//+p3EXpvebZSLeWLNgg2SPu73gyNjQgLSBjb3JlIDE2NSByMzIyMiBiMzU2MDVhIC0gSC4yNjQvTVBFRy00IEFWQyBjb2RlYyAtIENvcHlsZWZ0IDIwMDMtMjAyNSAtIGh0dHA6Ly93d3cudmlkZW9sYW4ub3JnL3gyNjQuaHRtbCAtIG9wdGlvbnM6IGNhYmFjPTEgcmVmPTMgZGVibG9jaz0xOjA6MCBhbmFseXNlPTB4MzoweDExMyBtZT1oZXggc3VibWU9NyBwc3k9MSBwc3lfcmQ9MS4wMDowLjAwIG1peGVkX3JlZj0xIG1lX3JhbmdlPTE2IGNocm9tYV9tZT0xIHRyZWxsaXM9MSA4eDhkY3Q9MSBjcW09MCBkZWFkem9uZT0yMSwxMSBmYXN0X3Bza2lwPTEgY2hyb21hX3FwX29mZnNldD0tMiB0aHJlYWRzPTEgbG9va2FoZWFkX3RocmVhZHM9MSBzbGljZWRfdGhyZWFkcz0wIG5yPTAgZGVjaW1hdGU9MSBpbnRlcmxhY2VkPTAgYmx1cmF5X2NvbXBhdD0wIGNvbnN0cmFpbmVkX2ludHJhPTAgYmZyYW1lcz0zIGJfcHlyYW1pZD0yIGJfYWRhcHQ9MSBiX2JpYXM9MCBkaXJlY3Q9MSB3ZWlnaHRiPTEgb3Blbl9nb3A9MCB3ZWlnaHRwPTIga2V5aW50PTI1MCBrZXlpbnRfbWluPTEgc2NlbmVjdXQ9NDAgaW50cmFfcmVmcmVzaD0wIHJjX2xvb2thaGVhZD00MCByYz1jcmYgbWJ0cmVlPTEgY3JmPTIzLjAgcWNvbXA9MC42MCBxcG1pbj0wIHFwbWF4PTY5IHFwc3RlcD00IGlwX3JhdGlvPTEuNDAgYXE9MToxLjAwAIAAAAAQZYiEABX//vfJ78Cm69vfgQ==";

/// Media-library media category (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Stream = 3,
}

impl VlcMlMediaType {
    /// Converts from a raw SQLite integer value.
    pub const fn from_sql_int(val: i64) -> Option<Self> {
        match val {
            0 => Some(Self::Unknown),
            1 => Some(Self::Video),
            2 => Some(Self::Audio),
            3 => Some(Self::Stream),
            _ => None,
        }
    }

    /// Converts to the corresponding `EsCategory`.
    pub const fn to_es_category(self) -> EsCategory {
        match self {
            Self::Video => EsCategory::Video,
            Self::Audio => EsCategory::Audio,
            Self::Unknown | Self::Stream => EsCategory::Unknown,
        }
    }
}

/// Media-library media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

impl VlcMlMediaSubtype {
    /// Converts from a raw SQLite integer value.
    pub const fn from_sql_int(val: i64) -> Option<Self> {
        match val {
            0 => Some(Self::Unknown),
            1 => Some(Self::ShowEpisode),
            2 => Some(Self::Movie),
            3 => Some(Self::AlbumTrack),
            _ => None,
        }
    }
}

/// Media-library event kind (`enum vlc_ml_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlEventType {
    MediaAdded,
    MediaUpdated,
    MediaDeleted,
    ArtistDeleted,
    AlbumDeleted,
    GenreDeleted,
    BackgroundIdleChanged,
    DiscoveryFailed,
}

/// A file entry attached to a `VlcMlMedia` (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlFile {
    pub mrl: String,
}

/// Media-library media record (`vlc_ml_media_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub import_type: i32,
    pub title: String,
    pub files: Vec<VlcMlFile>,
    pub album_id: i64,
    pub artist_id: i64,
    pub genre_id: i64,
    pub show_id: i64,
    pub group_id: i64,
    pub is_present: bool,
    pub is_external: bool,
    pub duration: VlcTick,
    pub insertion_date: i64,
    pub last_played_date: i64,
    pub summary: String,
    pub imdb_id: String,
    pub meta: VlcMeta,
}

impl Default for VlcMlMedia {
    fn default() -> Self {
        Self {
            id: 0,
            media_type: VlcMlMediaType::Unknown,
            subtype: VlcMlMediaSubtype::Unknown,
            import_type: 0,
            title: String::new(),
            files: Vec::new(),
            album_id: 0,
            artist_id: 0,
            genre_id: 0,
            show_id: 0,
            group_id: 0,
            is_present: true,
            is_external: false,
            duration: VLC_TICK_INVALID,
            insertion_date: 0,
            last_played_date: 0,
            summary: String::new(),
            imdb_id: String::new(),
            meta: VlcMeta::new(),
        }
    }
}

/// Media-library album record (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: String,
    pub artist_id: i64,
    pub duration: i64,
    pub release_year: u32,
}

/// Media-library artist record (`vlc_ml_artist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: String,
}

/// Media-library genre record (`vlc_ml_genre_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGenre {
    pub id: i64,
    pub name: String,
}

/// Media-library show record (`vlc_ml_show_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlShow {
    pub id: i64,
    pub name: String,
    pub short_summary: String,
}

/// Media-library group record (`vlc_ml_group_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGroup {
    pub id: i64,
    pub name: String,
}

/// Media-library playlist record (`vlc_ml_playlist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlPlaylist {
    pub id: i64,
    pub name: String,
}

/// Event emitted by the media library (`vlc_ml_event_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlEvent {
    MediaAdded(VlcMlMedia),
    BackgroundIdleChanged { idle: bool },
    DiscoveryFailed,
}

/// Bound parameter for the fixture SQL helper.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SqlParam {
    Null,
    Int(i64),
    Text(String),
    Bool(bool),
}

impl SqlParam {
    fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            Self::Bool(b) => Some(if *b { 1 } else { 0 }),
            Self::Null | Self::Text(_) => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            Self::Int(v) => Some(*v != 0),
            Self::Null | Self::Text(_) => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    fn write_json(&self, out: &mut String) {
        match self {
            Self::Null => out.push_str("null"),
            Self::Int(v) => out.push_str(&v.to_string()),
            Self::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Self::Text(s) => write_json_string(s, out),
        }
    }
}

/// One SQL statement in a fixture SQL helper batch (`VLCLibraryDataTypesIntegrationSQLStatement`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SqlStatement {
    pub sql: String,
    pub parameters: Vec<SqlParam>,
    pub minimum_changes: usize,
}

/// Constructs a `SqlStatement` mirroring `VLCLibraryDataTypesIntegrationSQLStatement`.
pub fn sql_statement(
    sql: impl Into<String>,
    parameters: Vec<SqlParam>,
    minimum_changes: usize,
) -> SqlStatement {
    SqlStatement {
        sql: sql.into(),
        parameters,
        minimum_changes,
    }
}

/// Serialized request payload sent to the `VLCLibraryFixtureSQL` helper process.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SqlBatchRequest {
    pub database: String,
    pub statements: Vec<SqlStatement>,
}

impl SqlBatchRequest {
    /// Serializes the batch request as compact JSON matching `NSJSONSerialization`.
    pub fn to_json_string(&self) -> String {
        let mut out = String::from("{\"database\":");
        write_json_string(&self.database, &mut out);
        out.push_str(",\"statements\":[");
        for (idx, stmt) in self.statements.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"sql\":");
            write_json_string(&stmt.sql, &mut out);
            out.push_str(",\"parameters\":[");
            for (pidx, param) in stmt.parameters.iter().enumerate() {
                if pidx > 0 {
                    out.push(',');
                }
                param.write_json(&mut out);
            }
            out.push_str("],\"minimumChanges\":");
            out.push_str(&stmt.minimum_changes.to_string());
            out.push('}');
        }
        out.push_str("]}");
        out
    }
}

fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Resolved environment paths for LibVLC plugin/preparser initialization.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntegrationRuntimePaths {
    pub plugin_path: PathBuf,
    pub lib_path: PathBuf,
    pub libexec_path: Option<PathBuf>,
}

/// Computes `VLC_PLUGIN_PATH`, `VLC_LIB_PATH`, and `VLC_LIBEXEC_PATH` from a test bundle path,
/// mirroring `VLCLibraryDataTypesIntegrationStart`.
pub fn resolve_runtime_paths(
    bundle_path: &Path,
    has_packaged_preparser: bool,
) -> IntegrationRuntimePaths {
    let bundle_parent = bundle_path.parent().unwrap_or_else(|| Path::new(""));
    let modules_path = bundle_parent.join(".libs");
    let build_modules_path = modules_path
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .to_path_buf();
    let app_libexec_path = build_modules_path
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join("VLC.app")
        .join("Contents")
        .join("MacOS");

    if has_packaged_preparser {
        IntegrationRuntimePaths {
            plugin_path: build_modules_path,
            lib_path: modules_path,
            libexec_path: Some(app_libexec_path),
        }
    } else {
        IntegrationRuntimePaths {
            plugin_path: build_modules_path.clone(),
            lib_path: build_modules_path,
            libexec_path: None,
        }
    }
}

/// Decodes standard Base64 data (RFC 4648) without external dependencies.
pub fn decode_base64(input: &str) -> VlcResult<Vec<u8>> {
    fn decode_char(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return Err(VlcError::InvalidArg("invalid base64 length".to_string()));
    }

    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for (chunk_idx, chunk) in bytes.chunks_exact(4).enumerate() {
        let is_last = chunk_idx + 1 == bytes.len() / 4;
        let a = decode_char(chunk[0])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 char".to_string()))?;
        let b = decode_char(chunk[1])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 char".to_string()))?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        if (pad2 || pad3) && !is_last {
            return Err(VlcError::InvalidArg("unexpected base64 padding".to_string()));
        }
        if pad2 && !pad3 {
            return Err(VlcError::InvalidArg("malformed base64 padding".to_string()));
        }
        let c = if pad2 {
            0
        } else {
            decode_char(chunk[2])
                .ok_or_else(|| VlcError::InvalidArg("invalid base64 char".to_string()))?
        };
        let d = if pad3 {
            0
        } else {
            decode_char(chunk[3])
                .ok_or_else(|| VlcError::InvalidArg("invalid base64 char".to_string()))?
        };

        out.push((a << 2) | (b >> 4));
        if !pad2 {
            out.push((b << 4) | (c >> 2));
        }
        if !pad3 {
            out.push((c << 6) | d);
        }
    }
    Ok(out)
}

/// Decodes the embedded MP4 video fixture (`VLCLibraryDataTypesIntegrationVideoFixtureBase64`).
pub fn decode_video_fixture() -> VlcResult<Vec<u8>> {
    decode_base64(VIDEO_FIXTURE_BASE64)
}

/// Builds a 128-byte ID3v1 tag (`VLCLibraryDataTypesIntegrationWriteID3v1Tag`).
pub fn build_id3v1_tag(
    title: &str,
    artist: &str,
    album: &str,
    genre: u8,
) -> [u8; ID3V1_TAG_SIZE] {
    let mut tag = [0u8; ID3V1_TAG_SIZE];
    tag[0..3].copy_from_slice(b"TAG");
    let t = title.as_bytes();
    tag[3..3 + t.len().min(30)].copy_from_slice(&t[..t.len().min(30)]);
    let ar = artist.as_bytes();
    tag[33..33 + ar.len().min(30)].copy_from_slice(&ar[..ar.len().min(30)]);
    let al = album.as_bytes();
    tag[63..63 + al.len().min(30)].copy_from_slice(&al[..al.len().min(30)]);
    tag[93..97].copy_from_slice(b"2026");
    tag[97..113].copy_from_slice(b"VLC test fixture");
    tag[127] = genre;
    tag
}

/// Appends a 128-byte ID3v1 tag to `data`.
pub fn append_id3v1_tag(
    data: &mut Vec<u8>,
    title: &str,
    artist: &str,
    album: &str,
    genre: u8,
) {
    let tag = build_id3v1_tag(title, artist, album, genre);
    data.extend_from_slice(&tag);
}

/// Parses an ID3v1 tag at the tail of `data`, if present.
pub fn parse_id3v1_tag(data: &[u8]) -> Option<(String, String, String, u8)> {
    if data.len() < ID3V1_TAG_SIZE {
        return None;
    }
    let tag = &data[data.len() - ID3V1_TAG_SIZE..];
    if &tag[0..3] != b"TAG" {
        return None;
    }
    let read_field = |slice: &[u8]| -> String {
        let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        String::from_utf8_lossy(&slice[..end]).trim().to_string()
    };
    Some((
        read_field(&tag[3..33]),
        read_field(&tag[33..63]),
        read_field(&tag[63..93]),
        tag[127],
    ))
}

/// Computes the total ID3v2 header + tag length (including optional 10-byte footer),
/// matching `VLCLibraryDataTypesIntegrationPrepareFactoryFixtures`.
pub fn parse_id3v2_tag_length(data: &[u8]) -> VlcResult<usize> {
    if data.len() < 10 {
        return Err(VlcError::InvalidArg("audio buffer shorter than 10 bytes".to_string()));
    }
    if &data[0..3] != b"ID3" {
        return Err(VlcError::InvalidArg("missing ID3v2 header".to_string()));
    }
    let mut tag_length = 10usize
        + ((data[6] as usize) << 21)
        + ((data[7] as usize) << 14)
        + ((data[8] as usize) << 7)
        + (data[9] as usize);
    if (data[5] & 0x10) != 0 {
        tag_length += 10;
    }
    if tag_length >= data.len() {
        return Err(VlcError::InvalidArg(
            "ID3v2 tag length exceeds audio payload".to_string(),
        ));
    }
    Ok(tag_length)
}

/// Strips a leading ID3v2 tag from `data` and returns the number of removed bytes.
pub fn strip_id3v2_tag(data: &mut Vec<u8>) -> VlcResult<usize> {
    let tag_length = parse_id3v2_tag_length(data)?;
    data.drain(0..tag_length);
    Ok(tag_length)
}

/// Maps an ID3v1 genre code to its canonical genre name.
pub const fn id3v1_genre_name(genre: u8) -> &'static str {
    match genre {
        0 => "Blues",
        1 => "Classic Rock",
        17 => "Rock",
        _ => "Unknown",
    }
}

/// Builds a synthetic MP3 buffer with a valid ID3v2 header and minimal MPEG frame payload
/// for standalone pure-Rust fixture preparation.
pub fn build_synthetic_mp3_with_id3v2(payload_len: usize) -> Vec<u8> {
    let id3v2_body_len = 16usize;
    let mut out = Vec::with_capacity(10 + id3v2_body_len + payload_len.max(16));
    out.extend_from_slice(b"ID3");
    out.push(3); // ID3v2.3
    out.push(0);
    out.push(0); // flags
    out.push(0);
    out.push(0);
    out.push(0);
    out.push(id3v2_body_len as u8);
    out.resize(10 + id3v2_body_len, 0);
    // Minimal MPEG-1 Layer III frame sync header + padding
    out.extend_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
    out.resize(10 + id3v2_body_len + payload_len.max(16), 0);
    out
}

/// Converts a filesystem path to a `file://` MRL.
pub fn path_to_file_mrl(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    if raw.starts_with('/') {
        format!("file://{raw}")
    } else {
        format!("file:///{raw}")
    }
}

/// Checks if `media` contains a file matching `mrl` (`VLCLibraryDataTypesIntegrationMediaMatchesMRL`).
pub fn media_matches_mrl(media: &VlcMlMedia, mrl: &str) -> bool {
    media.files.iter().any(|f| f.mrl == mrl)
}

/// State machine mirroring `VLCLibraryDataTypesDiscoveryWait` and
/// `VLCLibraryDataTypesIntegrationMediaLibraryEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DiscoveryWaitState {
    pub media_mrls: Vec<String>,
    pub media_added: Vec<bool>,
    pub media_added_count: usize,
    pub failed: bool,
    pub signaled: bool,
}

impl DiscoveryWaitState {
    /// Creates a new wait state for `1..=MAX_DISCOVERY_MEDIA_URLS` MRLs.
    pub fn new(media_mrls: Vec<String>) -> VlcResult<Self> {
        if media_mrls.is_empty() || media_mrls.len() > MAX_DISCOVERY_MEDIA_URLS {
            return Err(VlcError::InvalidArg(format!(
                "discovery wait requires 1..={MAX_DISCOVERY_MEDIA_URLS} MRLs"
            )));
        }
        let len = media_mrls.len();
        Ok(Self {
            media_mrls,
            media_added: vec![false; len],
            media_added_count: 0,
            failed: false,
            signaled: false,
        })
    }

    /// Processes a single `VlcMlEvent`, returning `true` when the wait is signaled.
    pub fn handle_event(&mut self, event: &VlcMlEvent) -> bool {
        match event {
            VlcMlEvent::MediaAdded(media) => {
                for (idx, mrl) in self.media_mrls.iter().enumerate() {
                    if !self.media_added[idx] && media_matches_mrl(media, mrl) {
                        self.media_added[idx] = true;
                        self.media_added_count += 1;
                        break;
                    }
                }
            }
            VlcMlEvent::BackgroundIdleChanged { idle } => {
                if *idle && self.media_added_count == self.media_mrls.len() {
                    self.signaled = true;
                }
            }
            VlcMlEvent::DiscoveryFailed => {
                self.failed = true;
                self.signaled = true;
            }
        }
        self.signaled
    }

    /// Returns `true` only when all expected MRLs were added and discovery did not fail.
    pub fn is_completed(&self) -> bool {
        self.signaled && !self.failed && self.media_added_count == self.media_mrls.len()
    }
}

/// In-memory relational media-library store modeling VLC's SQLite media-library schema,
/// triggers, FTS tables, and cascade relationships.
#[derive(Debug, Clone, Default)]
pub struct MediaLibraryStore {
    pub next_media_id: i64,
    pub next_album_id: i64,
    pub next_artist_id: i64,
    pub next_genre_id: i64,
    pub next_show_id: i64,
    pub next_group_id: i64,
    pub next_playlist_id: i64,
    pub media: BTreeMap<i64, VlcMlMedia>,
    pub albums: BTreeMap<i64, VlcMlAlbum>,
    pub artists: BTreeMap<i64, VlcMlArtist>,
    pub genres: BTreeMap<i64, VlcMlGenre>,
    pub shows: BTreeMap<i64, VlcMlShow>,
    pub groups: BTreeMap<i64, VlcMlGroup>,
    pub playlists: BTreeMap<i64, VlcMlPlaylist>,
    /// `MediaArtistRelation`: maps `media_id -> Vec<artist_id>`.
    pub media_artist_relations: BTreeMap<i64, Vec<i64>>,
    pub artist_fts: BTreeMap<i64, String>,
    pub album_fts: BTreeMap<i64, (String, String)>,
    pub genre_fts: BTreeMap<i64, String>,
    pub media_fts: BTreeMap<i64, String>,
}

impl MediaLibraryStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc_media_id(&mut self) -> i64 {
        self.next_media_id += 1;
        self.next_media_id
    }

    fn alloc_album_id(&mut self) -> i64 {
        self.next_album_id += 1;
        self.next_album_id
    }

    fn alloc_artist_id(&mut self) -> i64 {
        self.next_artist_id += 1;
        self.next_artist_id
    }

    fn alloc_genre_id(&mut self) -> i64 {
        self.next_genre_id += 1;
        self.next_genre_id
    }

    fn alloc_show_id(&mut self) -> i64 {
        self.next_show_id += 1;
        self.next_show_id
    }

    fn alloc_group_id(&mut self) -> i64 {
        self.next_group_id += 1;
        self.next_group_id
    }

    fn alloc_playlist_id(&mut self) -> i64 {
        self.next_playlist_id += 1;
        self.next_playlist_id
    }

    /// Creates a new external media entry (`vlc_ml_new_external_media`).
    pub fn new_external_media(&mut self, mrl: &str) -> VlcMlMedia {
        let id = self.alloc_media_id();
        let media = VlcMlMedia {
            id,
            media_type: VlcMlMediaType::Unknown,
            subtype: VlcMlMediaSubtype::Unknown,
            import_type: 1, // external import type
            title: mrl.to_string(),
            files: vec![VlcMlFile {
                mrl: mrl.to_string(),
            }],
            is_present: true,
            is_external: true,
            duration: vlc_tick_from_ms(1_000),
            ..VlcMlMedia::default()
        };
        self.media_fts.insert(id, media.title.clone());
        self.media.insert(id, media.clone());
        media
    }

    /// Removes an external stream entry (`vlc_ml_remove_stream`).
    pub fn remove_stream(&mut self, media_id: i64) -> bool {
        if let Some(m) = self.media.get(&media_id)
            && !m.is_external
        {
            return false;
        }
        self.media_fts.remove(&media_id);
        self.media_artist_relations.remove(&media_id);
        self.media.remove(&media_id).is_some()
    }

    /// Creates a new playlist (`vlc_ml_playlist_create`).
    pub fn create_playlist(&mut self, name: &str) -> VlcMlPlaylist {
        let id = self.alloc_playlist_id();
        let pl = VlcMlPlaylist {
            id,
            name: name.to_string(),
        };
        self.playlists.insert(id, pl.clone());
        pl
    }

    /// Registers a discovered media item from an audio or video file payload.
    pub fn index_discovered_file(
        &mut self,
        file_name: &str,
        mrl: &str,
        bytes: &[u8],
    ) -> VlcMlMedia {
        let id = self.alloc_media_id();
        let mut media = VlcMlMedia {
            id,
            files: vec![VlcMlFile {
                mrl: mrl.to_string(),
            }],
            is_present: true,
            is_external: false,
            duration: vlc_tick_from_ms(1_500),
            ..VlcMlMedia::default()
        };

        if let Some((title, artist_name, album_title, genre_code)) = parse_id3v1_tag(bytes) {
            media.media_type = VlcMlMediaType::Audio;
            media.subtype = VlcMlMediaSubtype::AlbumTrack;
            media.title = if title.is_empty() {
                file_name.to_string()
            } else {
                title
            };
            media.meta.set("title", media.title.clone());
            if !artist_name.is_empty() {
                media.meta.set("artist", artist_name.clone());
                let artist_id = self.ensure_artist(&artist_name);
                media.artist_id = artist_id;
                self.media_artist_relations.insert(id, vec![artist_id]);
            }
            if !album_title.is_empty() {
                media.meta.set("album", album_title.clone());
                let album_id = self.ensure_album(&album_title, media.artist_id, &artist_name);
                media.album_id = album_id;
                if let Some(alb) = self.albums.get_mut(&album_id) {
                    alb.duration += 1_500;
                }
            }
            let genre_name = id3v1_genre_name(genre_code);
            if genre_name != "Unknown" {
                let genre_id = self.ensure_genre(genre_name);
                media.genre_id = genre_id;
                media.meta.set("genre", genre_name);
            }
        } else {
            media.media_type = VlcMlMediaType::Video;
            let stem = file_name
                .rsplit_once('.')
                .map(|(s, _)| s)
                .unwrap_or(file_name);
            media.title = stem.to_string();
            media.meta.set("title", media.title.clone());
            let group_id = self.ensure_group(stem);
            media.group_id = group_id;

            if let Some(show_name) = extract_show_name_from_stem(stem) {
                media.subtype = VlcMlMediaSubtype::ShowEpisode;
                let show_id = self.ensure_show(show_name);
                media.show_id = show_id;
            }
        }

        self.media_fts.insert(id, media.title.clone());
        self.media.insert(id, media.clone());
        media
    }

    fn ensure_artist(&mut self, name: &str) -> i64 {
        if let Some((&id, _)) = self.artists.iter().find(|(_, a)| a.name == name) {
            return id;
        }
        let id = self.alloc_artist_id();
        self.artists.insert(
            id,
            VlcMlArtist {
                id,
                name: name.to_string(),
            },
        );
        self.artist_fts.insert(id, name.to_string());
        id
    }

    fn ensure_album(&mut self, title: &str, artist_id: i64, artist_name: &str) -> i64 {
        if let Some((&id, _)) = self.albums.iter().find(|(_, a)| a.title == title) {
            return id;
        }
        let id = self.alloc_album_id();
        self.albums.insert(
            id,
            VlcMlAlbum {
                id,
                title: title.to_string(),
                artist_id,
                duration: 0,
                release_year: 2026,
            },
        );
        self.album_fts
            .insert(id, (title.to_string(), artist_name.to_string()));
        id
    }

    fn ensure_genre(&mut self, name: &str) -> i64 {
        if let Some((&id, _)) = self.genres.iter().find(|(_, g)| g.name == name) {
            return id;
        }
        let id = self.alloc_genre_id();
        self.genres.insert(
            id,
            VlcMlGenre {
                id,
                name: name.to_string(),
            },
        );
        self.genre_fts.insert(id, name.to_string());
        id
    }

    fn ensure_show(&mut self, name: &str) -> i64 {
        if let Some((&id, _)) = self.shows.iter().find(|(_, s)| s.name == name) {
            return id;
        }
        let id = self.alloc_show_id();
        self.shows.insert(
            id,
            VlcMlShow {
                id,
                name: name.to_string(),
                short_summary: String::new(),
            },
        );
        id
    }

    fn ensure_group(&mut self, name: &str) -> i64 {
        if let Some((&id, _)) = self.groups.iter().find(|(_, g)| g.name == name) {
            return id;
        }
        let id = self.alloc_group_id();
        self.groups.insert(
            id,
            VlcMlGroup {
                id,
                name: name.to_string(),
            },
        );
        id
    }

    pub fn get_media(&self, media_id: i64) -> Option<VlcMlMedia> {
        self.media.get(&media_id).cloned()
    }

    pub fn get_media_by_mrl(&self, mrl: &str) -> Option<VlcMlMedia> {
        self.media
            .values()
            .find(|m| media_matches_mrl(m, mrl))
            .cloned()
    }

    pub fn list_albums(&self) -> Vec<VlcMlAlbum> {
        self.albums.values().cloned().collect()
    }

    pub fn list_genres(&self) -> Vec<VlcMlGenre> {
        self.genres.values().cloned().collect()
    }

    pub fn list_shows(&self) -> Vec<VlcMlShow> {
        self.shows.values().cloned().collect()
    }

    pub fn list_groups(&self) -> Vec<VlcMlGroup> {
        self.groups.values().cloned().collect()
    }

    pub fn get_artist(&self, artist_id: i64) -> Option<VlcMlArtist> {
        self.artists.get(&artist_id).cloned()
    }

    pub fn get_album(&self, album_id: i64) -> Option<VlcMlAlbum> {
        self.albums.get(&album_id).cloned()
    }

    pub fn get_genre(&self, genre_id: i64) -> Option<VlcMlGenre> {
        self.genres.get(&genre_id).cloned()
    }

    pub fn list_artist_tracks(&self, artist_id: i64) -> Vec<VlcMlMedia> {
        self.media
            .values()
            .filter(|m| {
                m.artist_id == artist_id
                    || self
                        .media_artist_relations
                        .get(&m.id)
                        .is_some_and(|rels| rels.contains(&artist_id))
            })
            .cloned()
            .collect()
    }

    pub fn list_album_tracks(&self, album_id: i64) -> Vec<VlcMlMedia> {
        self.media
            .values()
            .filter(|m| m.album_id == album_id)
            .cloned()
            .collect()
    }

    pub fn list_genre_tracks(&self, genre_id: i64) -> Vec<VlcMlMedia> {
        self.media
            .values()
            .filter(|m| m.genre_id == genre_id)
            .cloned()
            .collect()
    }

    /// Executes a batch of fixture SQL statements transactionally, rolling back if any
    /// statement fails or updates fewer than `minimum_changes` rows.
    pub fn execute_statements(&mut self, statements: &[SqlStatement]) -> VlcResult<()> {
        let snapshot = self.clone();
        for stmt in statements {
            match self.execute_single_statement(stmt) {
                Ok(changes) if changes >= stmt.minimum_changes => {}
                Ok(changes) => {
                    *self = snapshot;
                    return Err(VlcError::Generic(format!(
                        "SQL statement '{}' modified {changes} rows, expected >= {}",
                        stmt.sql, stmt.minimum_changes
                    )));
                }
                Err(err) => {
                    *self = snapshot;
                    return Err(err);
                }
            }
        }
        Ok(())
    }

    fn execute_single_statement(&mut self, stmt: &SqlStatement) -> VlcResult<usize> {
        let p = &stmt.parameters;
        match stmt.sql.as_str() {
            "UPDATE Media SET type = ?1, subtype = ?2 WHERE id_media = ?3" => {
                let mtype = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .and_then(VlcMlMediaType::from_sql_int)
                    .ok_or_else(|| VlcError::InvalidArg("invalid media type".to_string()))?;
                let subtype = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .and_then(VlcMlMediaSubtype::from_sql_int)
                    .ok_or_else(|| VlcError::InvalidArg("invalid media subtype".to_string()))?;
                let id = p
                    .get(2)
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.media_type = mtype;
                    m.subtype = subtype;
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "DELETE FROM Movie WHERE media_id = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    let had = !m.summary.is_empty() || !m.imdb_id.is_empty();
                    m.summary.clear();
                    m.imdb_id.clear();
                    Ok(usize::from(had))
                } else {
                    Ok(0)
                }
            }
            "INSERT INTO Movie (media_id, summary, imdb_id) VALUES (?1, ?2, ?3)" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let summary = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing movie summary".to_string()))?;
                let imdb_id = p
                    .get(2)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing imdb_id".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.summary = summary.to_string();
                    m.imdb_id = imdb_id.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Media SET type = ?2, import_type = 0, is_present = 1 WHERE id_media = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let mtype = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .and_then(VlcMlMediaType::from_sql_int)
                    .ok_or_else(|| VlcError::InvalidArg("invalid media type".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.media_type = mtype;
                    m.import_type = 0;
                    m.is_external = false;
                    m.is_present = true;
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Media SET type = ?2, is_present = 1 WHERE id_media = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let mtype = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .and_then(VlcMlMediaType::from_sql_int)
                    .ok_or_else(|| VlcError::InvalidArg("invalid media type".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.media_type = mtype;
                    m.is_present = true;
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Album SET duration = ?2 WHERE id_album = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing album id".to_string()))?;
                let duration = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing duration".to_string()))?;
                if let Some(a) = self.albums.get_mut(&id) {
                    a.duration = duration;
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Album SET release_year = ?2 WHERE id_album = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing album id".to_string()))?;
                let year = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing year".to_string()))?;
                if let Some(a) = self.albums.get_mut(&id) {
                    a.release_year = year.max(0) as u32;
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Artist SET name = ?2 WHERE id_artist = (SELECT artist_id FROM Album WHERE id_album = ?1)" =>
            {
                let album_id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing album id".to_string()))?;
                let name = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist name".to_string()))?;
                if let Some(artist_id) = self.albums.get(&album_id).map(|a| a.artist_id)
                    && let Some(artist) = self.artists.get_mut(&artist_id)
                {
                    artist.name = name.to_string();
                    return Ok(1);
                }
                Ok(0)
            }
            "UPDATE ArtistFts SET name = ?2 WHERE rowid = (SELECT artist_id FROM Album WHERE id_album = ?1)" =>
            {
                let album_id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing album id".to_string()))?;
                let name = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist name".to_string()))?;
                if let Some(artist_id) = self.albums.get(&album_id).map(|a| a.artist_id)
                    && let Some(entry) = self.artist_fts.get_mut(&artist_id)
                {
                    *entry = name.to_string();
                    return Ok(1);
                }
                Ok(0)
            }
            "UPDATE AlbumFts SET artist = ?2 WHERE rowid IN (SELECT id_album FROM Album WHERE artist_id = (SELECT artist_id FROM Album WHERE id_album = ?1))" =>
            {
                let album_id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing album id".to_string()))?;
                let name = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist name".to_string()))?;
                let Some(artist_id) = self.albums.get(&album_id).map(|a| a.artist_id) else {
                    return Ok(0);
                };
                let target_ids: Vec<i64> = self
                    .albums
                    .values()
                    .filter(|a| a.artist_id == artist_id)
                    .map(|a| a.id)
                    .collect();
                let mut count = 0;
                for id in target_ids {
                    if let Some((_, artist_col)) = self.album_fts.get_mut(&id) {
                        *artist_col = name.to_string();
                        count += 1;
                    }
                }
                Ok(count)
            }
            "UPDATE Album SET title = ?2 WHERE id_album = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing album id".to_string()))?;
                let title = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing album title".to_string()))?;
                if let Some(a) = self.albums.get_mut(&id) {
                    a.title = title.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE AlbumFts SET title = ?2 WHERE rowid = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing album id".to_string()))?;
                let title = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing album title".to_string()))?;
                if let Some((t, _)) = self.album_fts.get_mut(&id) {
                    *t = title.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Media SET insertion_date = ?2 WHERE id_media = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let ts = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing insertion date".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.insertion_date = ts;
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Media SET is_present = ?2 WHERE id_media = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let present = p
                    .get(1)
                    .and_then(SqlParam::as_bool)
                    .ok_or_else(|| VlcError::InvalidArg("missing is_present flag".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.is_present = present;
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Artist SET name = ?2 WHERE id_artist = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist id".to_string()))?;
                let name = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist name".to_string()))?;
                if let Some(a) = self.artists.get_mut(&id) {
                    a.name = name.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE ArtistFts SET name = ?2 WHERE rowid = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist id".to_string()))?;
                let name = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist name".to_string()))?;
                if let Some(entry) = self.artist_fts.get_mut(&id) {
                    *entry = name.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE AlbumFts SET artist = ?2 WHERE rowid IN (SELECT id_album FROM Album WHERE artist_id = ?1)" =>
            {
                let artist_id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist id".to_string()))?;
                let name = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist name".to_string()))?;
                let target_ids: Vec<i64> = self
                    .albums
                    .values()
                    .filter(|a| a.artist_id == artist_id)
                    .map(|a| a.id)
                    .collect();
                let mut count = 0;
                for id in target_ids {
                    if let Some((_, artist_col)) = self.album_fts.get_mut(&id) {
                        *artist_col = name.to_string();
                        count += 1;
                    }
                }
                Ok(count)
            }
            "UPDATE Genre SET name = ?2 WHERE id_genre = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing genre id".to_string()))?;
                let name = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing genre name".to_string()))?;
                if let Some(g) = self.genres.get_mut(&id) {
                    g.name = name.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE GenreFts SET name = ?2 WHERE rowid = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing genre id".to_string()))?;
                let name = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing genre name".to_string()))?;
                if let Some(entry) = self.genre_fts.get_mut(&id) {
                    *entry = name.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Media SET title = ?2 WHERE id_media = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let title = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing media title".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.title = title.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE MediaFts SET title = ?2 WHERE rowid = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let title = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing media title".to_string()))?;
                if let Some(entry) = self.media_fts.get_mut(&id) {
                    *entry = title.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Media SET subtype = ?2 WHERE id_media = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let subtype = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .and_then(VlcMlMediaSubtype::from_sql_int)
                    .ok_or_else(|| VlcError::InvalidArg("invalid subtype".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.subtype = subtype;
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Show SET short_summary = ?2 WHERE id_show = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing show id".to_string()))?;
                let summary = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing show summary".to_string()))?;
                if let Some(s) = self.shows.get_mut(&id) {
                    s.short_summary = summary.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Media SET last_played_date = ?2 WHERE id_media = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let ts = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing last_played_date".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.last_played_date = ts;
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "UPDATE Media SET album_id = ?2 WHERE id_media = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let new_album_id = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing album id".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    let old_album_id = m.album_id;
                    let dur_ms = ms_from_vlc_tick(m.duration);
                    m.album_id = new_album_id;
                    if old_album_id != 0
                        && let Some(old_alb) = self.albums.get_mut(&old_album_id)
                    {
                        old_alb.duration = (old_alb.duration - dur_ms).max(0);
                    }
                    if new_album_id != 0
                        && let Some(new_alb) = self.albums.get_mut(&new_album_id)
                    {
                        new_alb.duration += dur_ms;
                    }
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "DELETE FROM MediaArtistRelation WHERE media_id = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                if let Some(rels) = self.media_artist_relations.remove(&id) {
                    Ok(rels.len())
                } else {
                    Ok(0)
                }
            }
            "UPDATE Media SET artist_id = ?2 WHERE id_media = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let artist_id = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist id".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.artist_id = artist_id;
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "INSERT INTO MediaArtistRelation (media_id, artist_id) VALUES (?1, ?2)" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let artist_id = p
                    .get(1)
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing artist id".to_string()))?;
                self.media_artist_relations
                    .entry(id)
                    .or_default()
                    .push(artist_id);
                Ok(1)
            }
            "UPDATE Movie SET summary = ?2 WHERE media_id = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                let summary = p
                    .get(1)
                    .and_then(SqlParam::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("missing movie summary".to_string()))?;
                if let Some(m) = self.media.get_mut(&id) {
                    m.summary = summary.to_string();
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            "DELETE FROM Media WHERE id_media = ?1" => {
                let id = p
                    .first()
                    .and_then(SqlParam::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("missing media id".to_string()))?;
                if let Some(removed) = self.media.remove(&id) {
                    self.media_fts.remove(&id);
                    self.media_artist_relations.remove(&id);
                    self.cleanup_orphaned_entities(&removed);
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            other => Err(VlcError::Unsupported(format!(
                "unsupported fixture SQL statement: {other}"
            ))),
        }
    }

    fn cleanup_orphaned_entities(&mut self, removed: &VlcMlMedia) {
        if removed.album_id != 0
            && !self.media.values().any(|m| m.album_id == removed.album_id)
        {
            self.albums.remove(&removed.album_id);
            self.album_fts.remove(&removed.album_id);
        }
        if removed.artist_id != 0
            && !self
                .media
                .values()
                .any(|m| m.artist_id == removed.artist_id)
            && !self
                .media_artist_relations
                .values()
                .any(|rels| rels.contains(&removed.artist_id))
        {
            self.artists.remove(&removed.artist_id);
            self.artist_fts.remove(&removed.artist_id);
        }
        if removed.genre_id != 0
            && !self.media.values().any(|m| m.genre_id == removed.genre_id)
        {
            self.genres.remove(&removed.genre_id);
            self.genre_fts.remove(&removed.genre_id);
        }
        if removed.show_id != 0
            && !self.media.values().any(|m| m.show_id == removed.show_id)
        {
            self.shows.remove(&removed.show_id);
        }
        if removed.group_id != 0
            && !self.media.values().any(|m| m.group_id == removed.group_id)
        {
            self.groups.remove(&removed.group_id);
        }
    }
}

fn extract_show_name_from_stem(stem: &str) -> Option<&str> {
    let bytes = stem.as_bytes();
    if bytes.len() < 7 {
        return None;
    }
    for i in 0..=bytes.len() - 6 {
        if bytes[i] == b'S'
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3] == b'E'
            && bytes[i + 4].is_ascii_digit()
            && bytes[i + 5].is_ascii_digit()
        {
            let prefix = stem[..i].trim();
            if !prefix.is_empty() {
                return Some(prefix);
            }
        }
    }
    None
}

/// Complete integration test lifecycle state mirroring the static globals of
/// `VLCLibraryDataTypesIntegrationTestSupport.m`.
#[derive(Debug, Clone, Default)]
pub struct IntegrationContext {
    pub started: bool,
    pub intf_ready: bool,
    pub media_library: Option<MediaLibraryStore>,
    pub media_id: i64,
    pub factory_audio_media_id: i64,
    pub factory_video_media_id: i64,
    pub factory_movie_media_id: i64,
    pub sorting_audio_alpha_media_id: i64,
    pub sorting_audio_zulu_media_id: i64,
    pub sorting_video_alpha_media_id: i64,
    pub sorting_video_zulu_media_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub show_id: i64,
    pub group_id: i64,
    pub factory_fixtures_prepared: bool,
    pub user_data_path: Option<PathBuf>,
    /// Virtual/staged fixture files keyed by MRL (and mirrored in memory for fast deterministic runs).
    pub staged_files: HashMap<String, Vec<u8>>,
    /// Counter for deterministic unique fixture directory IDs.
    pub next_uuid_seq: u64,
}

impl IntegrationContext {
    pub fn new() -> Self {
        Self::default()
    }

    fn next_unique_dir_name(&mut self) -> String {
        self.next_uuid_seq += 1;
        format!("fixture-uuid-{:08x}", self.next_uuid_seq)
    }

    /// Starts the media-library integration context (`VLCLibraryDataTypesIntegrationStart`).
    pub fn start(&mut self, user_data_path: Option<PathBuf>) -> bool {
        if self.started {
            return true;
        }
        let root = user_data_path.unwrap_or_else(|| {
            std::env::temp_dir().join("vlc-macosx-medialibrary-integration")
        });
        let mut store = MediaLibraryStore::new();
        let media = store.new_external_media("mock://macosx-datatypes-integration");
        self.user_data_path = Some(root);
        self.media_id = media.id;
        self.media_library = Some(store);
        self.intf_ready = true;
        self.started = true;
        true
    }

    /// Stops and resets the media-library integration context (`VLCLibraryDataTypesIntegrationStop`).
    pub fn stop(&mut self) {
        self.media_library = None;
        self.media_id = 0;
        self.intf_ready = false;
        self.started = false;
        self.factory_audio_media_id = 0;
        self.factory_video_media_id = 0;
        self.factory_movie_media_id = 0;
        self.sorting_audio_alpha_media_id = 0;
        self.sorting_audio_zulu_media_id = 0;
        self.sorting_video_alpha_media_id = 0;
        self.sorting_video_zulu_media_id = 0;
        self.album_id = 0;
        self.genre_id = 0;
        self.show_id = 0;
        self.group_id = 0;
        self.factory_fixtures_prepared = false;
        self.user_data_path = None;
        self.staged_files.clear();
    }

    /// Creates an external media item (`VLCLibraryDataTypesIntegrationCreateExternalMedia`).
    pub fn create_external_media(&mut self, mrl: &str) -> i64 {
        let Some(store) = self.media_library.as_mut() else {
            return 0;
        };
        if mrl.is_empty() {
            return 0;
        }
        store.new_external_media(mrl).id
    }

    /// Creates an external media item of a specific type
    /// (`VLCLibraryDataTypesIntegrationCreateExternalMediaOfType`).
    pub fn create_external_media_of_type(&mut self, mrl: &str, media_type: VlcMlMediaType) -> i64 {
        let media_id = self.create_external_media(mrl);
        if media_id == 0 {
            return 0;
        }
        let ok = self.execute_entity_statement(
            "UPDATE Media SET type = ?2, is_present = 1 WHERE id_media = ?1",
            media_id,
            Some(SqlParam::Int(media_type as i64)),
        );
        if !ok {
            if let Some(store) = self.media_library.as_mut() {
                store.remove_stream(media_id);
            }
            return 0;
        }
        media_id
    }

    /// Creates an integration playlist (`VLCLibraryDataTypesIntegrationCreatePlaylist`).
    pub fn create_playlist(&mut self) -> i64 {
        let Some(store) = self.media_library.as_mut() else {
            return 0;
        };
        store.create_playlist("Integration Playlist").id
    }

    fn execute_statements(&mut self, statements: &[SqlStatement]) -> bool {
        let Some(store) = self.media_library.as_mut() else {
            return false;
        };
        store.execute_statements(statements).is_ok()
    }

    fn execute_entity_statement(
        &mut self,
        sql: &str,
        library_id: i64,
        value: Option<SqlParam>,
    ) -> bool {
        let mut parameters = vec![SqlParam::Int(library_id)];
        if let Some(v) = value {
            parameters.push(v);
        }
        self.execute_statements(&[sql_statement(sql, parameters, 1)])
    }

    fn set_movie_metadata(&mut self, media_id: i64) -> bool {
        self.execute_statements(&[
            sql_statement(
                "UPDATE Media SET type = ?1, subtype = ?2 WHERE id_media = ?3",
                vec![
                    SqlParam::Int(VlcMlMediaType::Video as i64),
                    SqlParam::Int(VlcMlMediaSubtype::Movie as i64),
                    SqlParam::Int(media_id),
                ],
                1,
            ),
            sql_statement(
                "DELETE FROM Movie WHERE media_id = ?1",
                vec![SqlParam::Int(media_id)],
                0,
            ),
            sql_statement(
                "INSERT INTO Movie (media_id, summary, imdb_id) VALUES (?1, ?2, ?3)",
                vec![
                    SqlParam::Int(media_id),
                    SqlParam::Text("Factory movie summary".to_string()),
                    SqlParam::Text("tt1234567".to_string()),
                ],
                1,
            ),
        ])
    }

    fn set_media_type(&mut self, media_id: i64, media_type: VlcMlMediaType) -> bool {
        self.execute_statements(&[sql_statement(
            "UPDATE Media SET type = ?2, import_type = 0, is_present = 1 WHERE id_media = ?1",
            vec![SqlParam::Int(media_id), SqlParam::Int(media_type as i64)],
            1,
        )])
    }

    fn wait_for_media_added(&mut self, items: &[(&str, String, Vec<u8>)]) -> bool {
        let mrls: Vec<String> = items.iter().map(|(_, mrl, _)| mrl.clone()).collect();
        let Ok(mut wait) = DiscoveryWaitState::new(mrls) else {
            return false;
        };
        let Some(store) = self.media_library.as_mut() else {
            return false;
        };
        for (file_name, mrl, bytes) in items {
            let media = store.index_discovered_file(file_name, mrl, bytes);
            self.staged_files.insert(mrl.clone(), bytes.clone());
            wait.handle_event(&VlcMlEvent::MediaAdded(media));
        }
        wait.handle_event(&VlcMlEvent::BackgroundIdleChanged { idle: true });
        wait.is_completed()
    }

    /// Prepares factory audio/video/sorting fixtures using a provided base MP3 sample
    /// (or a synthetic ID3v2 MP3 sample when `None`), mirroring
    /// `VLCLibraryDataTypesIntegrationPrepareFactoryFixtures`.
    pub fn prepare_factory_fixtures_with_sample(&mut self, base_mp3: Option<&[u8]>) -> bool {
        if self.factory_fixtures_prepared {
            return true;
        }
        let Some(user_data_path) = self.user_data_path.clone() else {
            return false;
        };
        if self.media_library.is_none() {
            return false;
        }

        let mut audio_data = match base_mp3 {
            Some(bytes) => bytes.to_vec(),
            None => build_synthetic_mp3_with_id3v2(64),
        };
        if strip_id3v2_tag(&mut audio_data).is_err() {
            return false;
        }
        append_id3v1_tag(
            &mut audio_data,
            "Factory Track",
            "Factory Artist",
            "Factory Album",
            17,
        );

        let Ok(video_data) = decode_video_fixture() else {
            return false;
        };

        let fixture_dir = user_data_path.join("factory-fixtures");
        let audio_path = fixture_dir.join("factory-track.mp3");
        let video_path = fixture_dir.join("Factory Show S01E01.mp4");
        let sorting_audio_alpha_path = fixture_dir.join("vlc-sort-audio-alpha.mp3");
        let sorting_audio_zulu_path = fixture_dir.join("vlc-sort-audio-zulu.mp3");
        let sorting_video_alpha_path = fixture_dir.join("vlc-sort-video-alpha.mp4");
        let sorting_video_zulu_path = fixture_dir.join("vlc-sort-video-zulu.mp4");

        let mut sorting_audio_alpha_data = audio_data[..audio_data.len() - ID3V1_TAG_SIZE].to_vec();
        let mut sorting_audio_zulu_data = sorting_audio_alpha_data.clone();
        append_id3v1_tag(
            &mut sorting_audio_alpha_data,
            "vlc-sort-audio-alpha.mp3",
            "Sorting Artist",
            "Sorting Album",
            0,
        );
        append_id3v1_tag(
            &mut sorting_audio_zulu_data,
            "vlc-sort-audio-zulu.mp3",
            "Sorting Artist",
            "Sorting Album",
            0,
        );

        let audio_mrl = path_to_file_mrl(&audio_path);
        let video_mrl = path_to_file_mrl(&video_path);
        let sorting_audio_alpha_mrl = path_to_file_mrl(&sorting_audio_alpha_path);
        let sorting_audio_zulu_mrl = path_to_file_mrl(&sorting_audio_zulu_path);
        let sorting_video_alpha_mrl = path_to_file_mrl(&sorting_video_alpha_path);
        let sorting_video_zulu_mrl = path_to_file_mrl(&sorting_video_zulu_path);

        let items = [
            ("factory-track.mp3", audio_mrl.clone(), audio_data),
            ("Factory Show S01E01.mp4", video_mrl.clone(), video_data.clone()),
            (
                "vlc-sort-audio-alpha.mp3",
                sorting_audio_alpha_mrl.clone(),
                sorting_audio_alpha_data,
            ),
            (
                "vlc-sort-audio-zulu.mp3",
                sorting_audio_zulu_mrl.clone(),
                sorting_audio_zulu_data,
            ),
            (
                "vlc-sort-video-alpha.mp4",
                sorting_video_alpha_mrl.clone(),
                video_data.clone(),
            ),
            (
                "vlc-sort-video-zulu.mp4",
                sorting_video_zulu_mrl.clone(),
                video_data,
            ),
        ];
        if !self.wait_for_media_added(&items) {
            return false;
        }

        let Some(store) = self.media_library.as_ref() else {
            return false;
        };
        self.album_id = store
            .list_albums()
            .into_iter()
            .find(|a| a.title == "Factory Album")
            .map(|a| a.id)
            .unwrap_or(0);
        self.genre_id = store
            .list_genres()
            .into_iter()
            .find(|g| g.name == "Rock")
            .map(|g| g.id)
            .unwrap_or(0);
        self.show_id = store
            .list_shows()
            .into_iter()
            .find(|s| s.name == "Factory Show")
            .map(|s| s.id)
            .unwrap_or(0);
        self.group_id = store
            .list_groups()
            .into_iter()
            .find(|g| g.name == "Factory Show S01E01")
            .map(|g| g.id)
            .unwrap_or(0);

        self.factory_audio_media_id = store
            .get_media_by_mrl(&audio_mrl)
            .map(|m| m.id)
            .unwrap_or(0);
        self.factory_video_media_id = store
            .get_media_by_mrl(&video_mrl)
            .map(|m| m.id)
            .unwrap_or(0);
        self.sorting_audio_alpha_media_id = store
            .get_media_by_mrl(&sorting_audio_alpha_mrl)
            .map(|m| m.id)
            .unwrap_or(0);
        self.sorting_audio_zulu_media_id = store
            .get_media_by_mrl(&sorting_audio_zulu_mrl)
            .map(|m| m.id)
            .unwrap_or(0);
        self.sorting_video_alpha_media_id = store
            .get_media_by_mrl(&sorting_video_alpha_mrl)
            .map(|m| m.id)
            .unwrap_or(0);
        self.sorting_video_zulu_media_id = store
            .get_media_by_mrl(&sorting_video_zulu_mrl)
            .map(|m| m.id)
            .unwrap_or(0);

        if self.factory_audio_media_id == 0
            || self.factory_video_media_id == 0
            || self.sorting_audio_alpha_media_id == 0
            || self.sorting_audio_zulu_media_id == 0
            || self.sorting_video_alpha_media_id == 0
            || self.sorting_video_zulu_media_id == 0
            || self.album_id == 0
            || self.genre_id == 0
            || self.show_id == 0
            || self.group_id == 0
        {
            return false;
        }

        if !self.set_media_type(self.factory_audio_media_id, VlcMlMediaType::Audio)
            || !self.set_media_type(self.factory_video_media_id, VlcMlMediaType::Video)
            || !self.set_media_type(self.sorting_audio_alpha_media_id, VlcMlMediaType::Audio)
            || !self.set_media_type(self.sorting_audio_zulu_media_id, VlcMlMediaType::Audio)
            || !self.set_media_type(self.sorting_video_alpha_media_id, VlcMlMediaType::Video)
            || !self.set_media_type(self.sorting_video_zulu_media_id, VlcMlMediaType::Video)
        {
            return false;
        }

        self.factory_fixtures_prepared = true;
        true
    }

    /// Prepares factory fixtures (`VLCLibraryDataTypesIntegrationPrepareFactoryFixtures`).
    pub fn prepare_factory_fixtures(&mut self) -> bool {
        self.prepare_factory_fixtures_with_sample(None)
    }

    /// Converts an existing media item into a movie (`VLCLibraryDataTypesIntegrationConvertMediaToMovie`).
    pub fn convert_media_to_movie(&mut self, media_id: i64) -> bool {
        if !self.set_movie_metadata(media_id)
            || !self.set_media_type(media_id, VlcMlMediaType::Video)
        {
            return false;
        }
        self.media_library
            .as_ref()
            .and_then(|s| s.get_media(media_id))
            .is_some_and(|m| m.subtype == VlcMlMediaSubtype::Movie)
    }

    /// Prepares the factory movie fixture (`VLCLibraryDataTypesIntegrationPrepareMovieFixture`).
    pub fn prepare_movie_fixture(&mut self) -> bool {
        let Some(user_data_path) = self.user_data_path.clone() else {
            return false;
        };
        if self.media_library.is_none() {
            return false;
        }

        let movie_path = user_data_path
            .join("movie-fixtures")
            .join("Factory Movie.mp4");
        let movie_mrl = path_to_file_mrl(&movie_path);

        if self.factory_movie_media_id != 0 {
            let is_existing_movie = self
                .media_library
                .as_ref()
                .and_then(|s| s.get_media(self.factory_movie_media_id))
                .is_some_and(|m| m.subtype == VlcMlMediaSubtype::Movie);
            if is_existing_movie && self.staged_files.contains_key(&movie_mrl) {
                return self.set_movie_metadata(self.factory_movie_media_id)
                    && self.set_media_type(self.factory_movie_media_id, VlcMlMediaType::Video);
            }
            self.factory_movie_media_id = 0;
        }

        let Ok(movie_data) = decode_video_fixture() else {
            return false;
        };
        self.staged_files.insert(movie_mrl.clone(), movie_data);

        let movie_id = {
            let Some(store) = self.media_library.as_mut() else {
                return false;
            };
            store.new_external_media(&movie_mrl).id
        };
        if movie_id == 0 {
            return false;
        }
        self.factory_movie_media_id = movie_id;

        if !self.set_movie_metadata(self.factory_movie_media_id)
            || !self.set_media_type(self.factory_movie_media_id, VlcMlMediaType::Video)
        {
            self.factory_movie_media_id = 0;
            return false;
        }

        let is_movie = self
            .media_library
            .as_ref()
            .and_then(|s| s.get_media(self.factory_movie_media_id))
            .is_some_and(|m| m.subtype == VlcMlMediaSubtype::Movie);
        if !is_movie {
            self.factory_movie_media_id = 0;
        }
        is_movie
    }

    /// Creates a scanned audio or video media item (`VLCLibraryDataTypesIntegrationCreateScannedMedia`).
    pub fn create_scanned_media(&mut self, name: &str, media_type: VlcMlMediaType) -> i64 {
        if (media_type != VlcMlMediaType::Audio && media_type != VlcMlMediaType::Video)
            || !self.prepare_factory_fixtures()
        {
            return 0;
        }
        let Some(user_data_path) = self.user_data_path.clone() else {
            return 0;
        };

        let is_audio = media_type == VlcMlMediaType::Audio;
        let source_name = if is_audio {
            "factory-track.mp3"
        } else {
            "Factory Show S01E01.mp4"
        };
        let source_mrl = path_to_file_mrl(&user_data_path.join("factory-fixtures").join(source_name));
        let Some(source_bytes) = self.staged_files.get(&source_mrl).cloned() else {
            return 0;
        };

        let dir_name = self.next_unique_dir_name();
        let file_name = format!("{name}.{}", if is_audio { "mp3" } else { "mp4" });
        let path = user_data_path.join(dir_name).join(&file_name);
        let mrl = path_to_file_mrl(&path);
        if !self.wait_for_media_added(&[(&file_name, mrl.clone(), source_bytes)]) {
            return 0;
        }

        let media_id = self
            .media_library
            .as_ref()
            .and_then(|s| s.get_media_by_mrl(&mrl))
            .map(|m| m.id)
            .unwrap_or(0);
        if media_id == 0 {
            return 0;
        }
        if self.set_media_type(media_id, media_type) {
            media_id
        } else {
            0
        }
    }

    /// Creates a scanned TV show episode and returns its show ID (`VLCLibraryDataTypesIntegrationCreateScannedShow`).
    pub fn create_scanned_show(&mut self, name: &str) -> i64 {
        let Some(user_data_path) = self.user_data_path.clone() else {
            return 0;
        };
        let Ok(video_data) = decode_video_fixture() else {
            return 0;
        };
        let dir_name = self.next_unique_dir_name();
        let file_name = format!("{name} S01E01.mp4");
        let path = user_data_path.join(dir_name).join(&file_name);
        let mrl = path_to_file_mrl(&path);
        if !self.wait_for_media_added(&[(&file_name, mrl.clone(), video_data)]) {
            return 0;
        }

        let (media_id, is_episode) = match self
            .media_library
            .as_ref()
            .and_then(|s| s.get_media_by_mrl(&mrl))
        {
            Some(m) => (m.id, m.subtype == VlcMlMediaSubtype::ShowEpisode),
            None => return 0,
        };
        if !is_episode || !self.set_media_type(media_id, VlcMlMediaType::Video) {
            return 0;
        }

        self.media_library
            .as_ref()
            .map(|s| {
                s.list_shows()
                    .into_iter()
                    .find(|show| show.name == name)
                    .map(|show| show.id)
                    .unwrap_or(0)
            })
            .unwrap_or(0)
    }

    pub fn set_album_duration(&mut self, library_id: i64, duration: i64) -> bool {
        self.execute_entity_statement(
            "UPDATE Album SET duration = ?2 WHERE id_album = ?1",
            library_id,
            Some(SqlParam::Int(duration)),
        )
    }

    pub fn set_album_year(&mut self, library_id: i64, year: u32) -> bool {
        self.execute_entity_statement(
            "UPDATE Album SET release_year = ?2 WHERE id_album = ?1",
            library_id,
            Some(SqlParam::Int(i64::from(year))),
        )
    }

    pub fn rename_album_artist(&mut self, library_id: i64, name: &str) -> bool {
        let val = Some(SqlParam::Text(name.to_string()));
        self.execute_entity_statement(
            "UPDATE Artist SET name = ?2 WHERE id_artist = (SELECT artist_id FROM Album WHERE id_album = ?1)",
            library_id,
            val.clone(),
        ) && self.execute_entity_statement(
            "UPDATE ArtistFts SET name = ?2 WHERE rowid = (SELECT artist_id FROM Album WHERE id_album = ?1)",
            library_id,
            val.clone(),
        ) && self.execute_entity_statement(
            "UPDATE AlbumFts SET artist = ?2 WHERE rowid IN (SELECT id_album FROM Album WHERE artist_id = (SELECT artist_id FROM Album WHERE id_album = ?1))",
            library_id,
            val,
        )
    }

    pub fn rename_album(&mut self, library_id: i64, title: &str) -> bool {
        let val = Some(SqlParam::Text(title.to_string()));
        self.execute_entity_statement(
            "UPDATE Album SET title = ?2 WHERE id_album = ?1",
            library_id,
            val.clone(),
        ) && self.execute_entity_statement(
            "UPDATE AlbumFts SET title = ?2 WHERE rowid = ?1",
            library_id,
            val,
        )
    }

    pub fn set_media_insertion_date(&mut self, media_id: i64, epoch_secs: i64) -> bool {
        self.execute_entity_statement(
            "UPDATE Media SET insertion_date = ?2 WHERE id_media = ?1",
            media_id,
            Some(SqlParam::Int(epoch_secs)),
        )
    }

    pub fn set_media_present(&mut self, library_id: i64, present: bool) -> bool {
        self.execute_entity_statement(
            "UPDATE Media SET is_present = ?2 WHERE id_media = ?1",
            library_id,
            Some(SqlParam::Bool(present)),
        )
    }

    pub fn rename_artist(&mut self, library_id: i64, name: &str) -> bool {
        let val = Some(SqlParam::Text(name.to_string()));
        self.execute_entity_statement(
            "UPDATE Artist SET name = ?2 WHERE id_artist = ?1",
            library_id,
            val.clone(),
        ) && self.execute_entity_statement(
            "UPDATE ArtistFts SET name = ?2 WHERE rowid = ?1",
            library_id,
            val.clone(),
        ) && self.execute_entity_statement(
            "UPDATE AlbumFts SET artist = ?2 WHERE rowid IN (SELECT id_album FROM Album WHERE artist_id = ?1)",
            library_id,
            val,
        )
    }

    pub fn rename_genre(&mut self, library_id: i64, name: &str) -> bool {
        let val = Some(SqlParam::Text(name.to_string()));
        self.execute_entity_statement(
            "UPDATE Genre SET name = ?2 WHERE id_genre = ?1",
            library_id,
            val.clone(),
        ) && self.execute_entity_statement(
            "UPDATE GenreFts SET name = ?2 WHERE rowid = ?1",
            library_id,
            val,
        )
    }

    pub fn rename_media(&mut self, library_id: i64, title: &str) -> bool {
        let val = Some(SqlParam::Text(title.to_string()));
        self.execute_entity_statement(
            "UPDATE Media SET title = ?2 WHERE id_media = ?1",
            library_id,
            val.clone(),
        ) && self.execute_entity_statement(
            "UPDATE MediaFts SET title = ?2 WHERE rowid = ?1",
            library_id,
            val,
        )
    }

    pub fn clear_episode_subtype(&mut self, media_id: i64) -> bool {
        self.execute_entity_statement(
            "UPDATE Media SET subtype = ?2 WHERE id_media = ?1",
            media_id,
            Some(SqlParam::Int(VlcMlMediaSubtype::Unknown as i64)),
        )
    }

    pub fn set_show_summary(&mut self, show_id: i64, summary: &str) -> bool {
        self.execute_entity_statement(
            "UPDATE Show SET short_summary = ?2 WHERE id_show = ?1",
            show_id,
            Some(SqlParam::Text(summary.to_string())),
        )
    }

    pub fn set_media_last_played_date(&mut self, media_id: i64, epoch_secs: i64) -> bool {
        self.execute_entity_statement(
            "UPDATE Media SET last_played_date = ?2 WHERE id_media = ?1",
            media_id,
            Some(SqlParam::Int(epoch_secs)),
        )
    }

    pub fn move_media_to_album(&mut self, media_id: i64, album_id: i64) -> bool {
        self.execute_entity_statement(
            "UPDATE Media SET album_id = ?2 WHERE id_media = ?1",
            media_id,
            Some(SqlParam::Int(album_id)),
        )
    }

    pub fn move_media_to_artist(&mut self, media_id: i64, artist_id: i64) -> bool {
        self.execute_statements(&[
            sql_statement(
                "DELETE FROM MediaArtistRelation WHERE media_id = ?1",
                vec![SqlParam::Int(media_id)],
                1,
            ),
            sql_statement(
                "UPDATE Media SET artist_id = ?2 WHERE id_media = ?1",
                vec![SqlParam::Int(media_id), SqlParam::Int(artist_id)],
                1,
            ),
            sql_statement(
                "INSERT INTO MediaArtistRelation (media_id, artist_id) VALUES (?1, ?2)",
                vec![SqlParam::Int(media_id), SqlParam::Int(artist_id)],
                1,
            ),
        ])
    }

    pub fn set_movie_summary(&mut self, media_id: i64, summary: &str) -> bool {
        self.execute_entity_statement(
            "UPDATE Movie SET summary = ?2 WHERE media_id = ?1",
            media_id,
            Some(SqlParam::Text(summary.to_string())),
        )
    }

    /// Deletes persisted fixture entities and cascades relationships
    /// (`VLCLibraryDataTypesIntegrationDeleteEntity`).
    pub fn delete_entity(&mut self, event_type: VlcMlEventType, library_id: i64) -> bool {
        let track_ids: Vec<i64> = {
            let Some(store) = self.media_library.as_ref() else {
                return false;
            };
            match event_type {
                VlcMlEventType::MediaDeleted => Vec::new(),
                VlcMlEventType::ArtistDeleted => store
                    .list_artist_tracks(library_id)
                    .into_iter()
                    .map(|m| m.id)
                    .collect(),
                VlcMlEventType::AlbumDeleted => store
                    .list_album_tracks(library_id)
                    .into_iter()
                    .map(|m| m.id)
                    .collect(),
                VlcMlEventType::GenreDeleted => store
                    .list_genre_tracks(library_id)
                    .into_iter()
                    .map(|m| m.id)
                    .collect(),
                _ => return false,
            }
        };

        if event_type == VlcMlEventType::MediaDeleted {
            if !self.execute_entity_statement(
                "DELETE FROM Media WHERE id_media = ?1",
                library_id,
                None,
            ) {
                return false;
            }
            return self
                .media_library
                .as_ref()
                .is_some_and(|s| s.get_media(library_id).is_none());
        }

        if track_ids.is_empty() {
            return false;
        }
        for id in track_ids {
            if !self.delete_entity(VlcMlEventType::MediaDeleted, id) {
                return false;
            }
        }

        let Some(store) = self.media_library.as_ref() else {
            return false;
        };
        match event_type {
            VlcMlEventType::ArtistDeleted => store.get_artist(library_id).is_none(),
            VlcMlEventType::AlbumDeleted => store.get_album(library_id).is_none(),
            VlcMlEventType::GenreDeleted => store.get_genre(library_id).is_none(),
            _ => false,
        }
    }
}

static GLOBAL_INTEGRATION: Mutex<Option<IntegrationContext>> = Mutex::new(None);

fn with_ctx<R>(f: impl FnOnce(&mut IntegrationContext) -> R) -> R {
    let mut guard = GLOBAL_INTEGRATION
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let ctx = guard.get_or_insert_with(IntegrationContext::new);
    f(ctx)
}

/// Starts the global integration test lifecycle (`VLCLibraryDataTypesIntegrationStart`).
pub fn vlc_library_data_types_integration_start() -> bool {
    with_ctx(|ctx| ctx.start(None))
}

/// Stops the global integration test lifecycle (`VLCLibraryDataTypesIntegrationStop`).
pub fn vlc_library_data_types_integration_stop() {
    with_ctx(IntegrationContext::stop);
}

/// Returns a snapshot of the active media library store (`VLCLibraryDataTypesIntegrationMediaLibrary`).
pub fn vlc_library_data_types_integration_media_library() -> Option<MediaLibraryStore> {
    with_ctx(|ctx| ctx.media_library.clone())
}

pub fn vlc_library_data_types_integration_media_id() -> i64 {
    with_ctx(|ctx| ctx.media_id)
}

pub fn vlc_library_data_types_integration_create_external_media(mrl: &str) -> i64 {
    with_ctx(|ctx| ctx.create_external_media(mrl))
}

pub fn vlc_library_data_types_integration_create_external_media_of_type(
    mrl: &str,
    media_type: VlcMlMediaType,
) -> i64 {
    with_ctx(|ctx| ctx.create_external_media_of_type(mrl, media_type))
}

pub fn vlc_library_data_types_integration_create_playlist() -> i64 {
    with_ctx(IntegrationContext::create_playlist)
}

pub fn vlc_library_data_types_integration_prepare_factory_fixtures() -> bool {
    with_ctx(IntegrationContext::prepare_factory_fixtures)
}

pub fn vlc_library_data_types_integration_prepare_movie_fixture() -> bool {
    with_ctx(IntegrationContext::prepare_movie_fixture)
}

pub fn vlc_library_data_types_integration_convert_media_to_movie(media_id: i64) -> bool {
    with_ctx(|ctx| ctx.convert_media_to_movie(media_id))
}

pub fn vlc_library_data_types_integration_factory_audio_media_id() -> i64 {
    with_ctx(|ctx| ctx.factory_audio_media_id)
}

pub fn vlc_library_data_types_integration_factory_video_media_id() -> i64 {
    with_ctx(|ctx| ctx.factory_video_media_id)
}

pub fn vlc_library_data_types_integration_factory_movie_media_id() -> i64 {
    with_ctx(|ctx| ctx.factory_movie_media_id)
}

pub fn vlc_library_data_types_integration_sorting_audio_alpha_media_id() -> i64 {
    with_ctx(|ctx| ctx.sorting_audio_alpha_media_id)
}

pub fn vlc_library_data_types_integration_sorting_audio_zulu_media_id() -> i64 {
    with_ctx(|ctx| ctx.sorting_audio_zulu_media_id)
}

pub fn vlc_library_data_types_integration_sorting_video_alpha_media_id() -> i64 {
    with_ctx(|ctx| ctx.sorting_video_alpha_media_id)
}

pub fn vlc_library_data_types_integration_sorting_video_zulu_media_id() -> i64 {
    with_ctx(|ctx| ctx.sorting_video_zulu_media_id)
}

pub fn vlc_library_data_types_integration_album_id() -> i64 {
    with_ctx(|ctx| ctx.album_id)
}

pub fn vlc_library_data_types_integration_genre_id() -> i64 {
    with_ctx(|ctx| ctx.genre_id)
}

pub fn vlc_library_data_types_integration_show_id() -> i64 {
    with_ctx(|ctx| ctx.show_id)
}

pub fn vlc_library_data_types_integration_group_id() -> i64 {
    with_ctx(|ctx| ctx.group_id)
}

pub fn vlc_library_data_types_integration_create_scanned_media(
    name: &str,
    media_type: VlcMlMediaType,
) -> i64 {
    with_ctx(|ctx| ctx.create_scanned_media(name, media_type))
}

pub fn vlc_library_data_types_integration_create_scanned_show(name: &str) -> i64 {
    with_ctx(|ctx| ctx.create_scanned_show(name))
}

pub fn vlc_library_data_types_integration_delete_entity(
    event_type: VlcMlEventType,
    library_id: i64,
) -> bool {
    with_ctx(|ctx| ctx.delete_entity(event_type, library_id))
}

pub fn vlc_library_data_types_integration_set_album_duration(
    library_id: i64,
    duration: i64,
) -> bool {
    with_ctx(|ctx| ctx.set_album_duration(library_id, duration))
}

pub fn vlc_library_data_types_integration_set_album_year(library_id: i64, year: u32) -> bool {
    with_ctx(|ctx| ctx.set_album_year(library_id, year))
}

pub fn vlc_library_data_types_integration_rename_album_artist(
    library_id: i64,
    name: &str,
) -> bool {
    with_ctx(|ctx| ctx.rename_album_artist(library_id, name))
}

pub fn vlc_library_data_types_integration_rename_album(library_id: i64, title: &str) -> bool {
    with_ctx(|ctx| ctx.rename_album(library_id, title))
}

pub fn vlc_library_data_types_integration_rename_artist(library_id: i64, name: &str) -> bool {
    with_ctx(|ctx| ctx.rename_artist(library_id, name))
}

pub fn vlc_library_data_types_integration_rename_genre(library_id: i64, name: &str) -> bool {
    with_ctx(|ctx| ctx.rename_genre(library_id, name))
}

pub fn vlc_library_data_types_integration_rename_media(library_id: i64, title: &str) -> bool {
    with_ctx(|ctx| ctx.rename_media(library_id, title))
}

pub fn vlc_library_data_types_integration_clear_episode_subtype(media_id: i64) -> bool {
    with_ctx(|ctx| ctx.clear_episode_subtype(media_id))
}

pub fn vlc_library_data_types_integration_set_show_summary(show_id: i64, summary: &str) -> bool {
    with_ctx(|ctx| ctx.set_show_summary(show_id, summary))
}

pub fn vlc_library_data_types_integration_set_media_last_played_date(
    media_id: i64,
    epoch_secs: i64,
) -> bool {
    with_ctx(|ctx| ctx.set_media_last_played_date(media_id, epoch_secs))
}

pub fn vlc_library_data_types_integration_move_media_to_album(
    media_id: i64,
    album_id: i64,
) -> bool {
    with_ctx(|ctx| ctx.move_media_to_album(media_id, album_id))
}

pub fn vlc_library_data_types_integration_move_media_to_artist(
    media_id: i64,
    artist_id: i64,
) -> bool {
    with_ctx(|ctx| ctx.move_media_to_artist(media_id, artist_id))
}

pub fn vlc_library_data_types_integration_set_movie_summary(
    media_id: i64,
    summary: &str,
) -> bool {
    with_ctx(|ctx| ctx.set_movie_summary(media_id, summary))
}

pub fn vlc_library_data_types_integration_set_media_present(
    library_id: i64,
    present: bool,
) -> bool {
    with_ctx(|ctx| ctx.set_media_present(library_id, present))
}

pub fn vlc_library_data_types_integration_set_media_insertion_date(
    media_id: i64,
    epoch_secs: i64,
) -> bool {
    with_ctx(|ctx| ctx.set_media_insertion_date(media_id, epoch_secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_id3v2_strip_and_id3v1_tag_layout() {
        let mut mp3_no_footer = build_synthetic_mp3_with_id3v2(32);
        let stripped_no_footer =
            strip_id3v2_tag(&mut mp3_no_footer).expect("ID3v2 strip without footer should succeed");
        assert_eq!(stripped_no_footer, 10 + 16);
        assert_eq!(&mp3_no_footer[0..2], &[0xFF, 0xFB]);

        let mut mp3 = build_synthetic_mp3_with_id3v2(32);
        // Set footer flag (0x10) with an actual 10-byte ID3v2 footer before the MPEG sync bytes
        // and verify +10 bytes are stripped cleanly.
        mp3[5] = 0x10;
        mp3.splice(26..26, *b"3DI\x04\x00\x10\x00\x00\x00\x10");
        let expected_strip = 10 + 16 + 10;
        let stripped = strip_id3v2_tag(&mut mp3).expect("ID3v2 strip should succeed");
        assert_eq!(stripped, expected_strip);
        assert_eq!(&mp3[0..2], &[0xFF, 0xFB]);

        append_id3v1_tag(&mut mp3, "Factory Track", "Factory Artist", "Factory Album", 17);
        let parsed = parse_id3v1_tag(&mp3).expect("ID3v1 tag should parse");
        assert_eq!(
            parsed,
            (
                "Factory Track".to_string(),
                "Factory Artist".to_string(),
                "Factory Album".to_string(),
                17
            )
        );
        let tag = &mp3[mp3.len() - ID3V1_TAG_SIZE..];
        assert_eq!(&tag[93..97], b"2026");
        assert_eq!(&tag[97..113], b"VLC test fixture");
    }

    #[test]
    fn test_video_fixture_base64_and_runtime_paths() {
        let mp4 = decode_video_fixture().expect("embedded MP4 fixture should decode");
        assert!(mp4.len() > 64);
        assert_eq!(&mp4[4..12], b"ftypisom");
        assert!(mp4.windows(4).any(|w| w == b"moov"));
        assert!(mp4.windows(4).any(|w| w == b"mdat"));

        let bundle = Path::new("/build/modules/TestBundle.xctest");
        let packaged = resolve_runtime_paths(bundle, true);
        assert_eq!(packaged.plugin_path, Path::new("/build/modules"));
        assert_eq!(packaged.lib_path, Path::new("/build/modules/.libs"));
        assert_eq!(
            packaged.libexec_path.as_deref(),
            Some(Path::new("/build/VLC.app/Contents/MacOS"))
        );

        let dev_tree = resolve_runtime_paths(bundle, false);
        assert_eq!(dev_tree.lib_path, Path::new("/build/modules"));
        assert!(dev_tree.libexec_path.is_none());
    }

    #[test]
    fn test_discovery_wait_state_machine() {
        assert!(DiscoveryWaitState::new(vec![]).is_err());
        assert!(DiscoveryWaitState::new(vec!["file:///a".into(); 7]).is_err());

        let mut wait = DiscoveryWaitState::new(vec![
            "file:///a.mp3".to_string(),
            "file:///b.mp4".to_string(),
        ])
        .unwrap();

        let mut m1 = VlcMlMedia::default();
        m1.files.push(VlcMlFile {
            mrl: "file:///a.mp3".to_string(),
        });
        assert!(!wait.handle_event(&VlcMlEvent::MediaAdded(m1.clone())));
        // Duplicate add for same MRL must not double-count.
        assert!(!wait.handle_event(&VlcMlEvent::MediaAdded(m1)));
        // Idle before all MRLs arrive must not signal completion.
        assert!(!wait.handle_event(&VlcMlEvent::BackgroundIdleChanged { idle: true }));

        let mut m2 = VlcMlMedia::default();
        m2.files.push(VlcMlFile {
            mrl: "file:///b.mp4".to_string(),
        });
        assert!(!wait.handle_event(&VlcMlEvent::MediaAdded(m2)));
        assert!(wait.handle_event(&VlcMlEvent::BackgroundIdleChanged { idle: true }));
        assert!(wait.is_completed());

        let mut fail_wait = DiscoveryWaitState::new(vec!["file:///c.mp4".to_string()]).unwrap();
        assert!(fail_wait.handle_event(&VlcMlEvent::DiscoveryFailed));
        assert!(!fail_wait.is_completed());
    }

    #[test]
    fn test_factory_movie_and_scanned_fixtures_lifecycle() {
        let mut ctx = IntegrationContext::new();
        assert!(ctx.start(Some(PathBuf::from("/tmp/vlc-test-ml"))));
        assert_ne!(ctx.media_id, 0);
        assert!(ctx.prepare_factory_fixtures());
        assert_ne!(ctx.factory_audio_media_id, 0);
        assert_ne!(ctx.factory_video_media_id, 0);
        assert_ne!(ctx.sorting_audio_alpha_media_id, 0);
        assert_ne!(ctx.sorting_audio_zulu_media_id, 0);
        assert_ne!(ctx.sorting_video_alpha_media_id, 0);
        assert_ne!(ctx.sorting_video_zulu_media_id, 0);
        assert_ne!(ctx.album_id, 0);
        assert_ne!(ctx.genre_id, 0);
        assert_ne!(ctx.show_id, 0);
        assert_ne!(ctx.group_id, 0);

        assert!(ctx.prepare_movie_fixture());
        assert_ne!(ctx.factory_movie_media_id, 0);
        let movie = ctx
            .media_library
            .as_ref()
            .unwrap()
            .get_media(ctx.factory_movie_media_id)
            .unwrap();
        assert_eq!(movie.subtype, VlcMlMediaSubtype::Movie);
        assert_eq!(movie.imdb_id, "tt1234567");

        assert!(ctx.convert_media_to_movie(ctx.factory_video_media_id));
        let scanned_audio = ctx.create_scanned_media("CustomAudio", VlcMlMediaType::Audio);
        assert_ne!(scanned_audio, 0);
        let scanned_show = ctx.create_scanned_show("Integration Show");
        assert_ne!(scanned_show, 0);
        assert!(ctx.set_show_summary(scanned_show, "Show summary"));
        assert!(ctx.create_playlist() > 0);
        ctx.stop();
        assert_eq!(ctx.media_id, 0);
    }

    #[test]
    fn test_sql_mutations_rollback_and_cascade_delete() {
        let mut ctx = IntegrationContext::new();
        assert!(ctx.start(Some(PathBuf::from("/tmp/vlc-test-ml-sql"))));
        assert!(ctx.prepare_factory_fixtures());

        let batch = SqlBatchRequest {
            database: "/tmp/vlc-test-ml-sql/ml/ml.db".to_string(),
            statements: vec![sql_statement(
                "UPDATE Album SET duration = ?2 WHERE id_album = ?1",
                vec![SqlParam::Int(ctx.album_id), SqlParam::Int(42_000)],
                1,
            )],
        };
        let json = batch.to_json_string();
        assert!(json.contains("\"minimumChanges\":1"));
        assert!(json.contains("UPDATE Album SET duration = ?2 WHERE id_album = ?1"));

        assert!(ctx.set_album_duration(ctx.album_id, 42_000));
        assert!(ctx.set_album_year(ctx.album_id, 2025));
        assert!(ctx.rename_album(ctx.album_id, "Renamed Album"));
        assert!(ctx.rename_album_artist(ctx.album_id, "Renamed Artist"));
        assert!(ctx.rename_genre(ctx.genre_id, "Indie Rock"));
        assert!(ctx.rename_media(ctx.factory_audio_media_id, "Renamed Track"));
        assert!(ctx.set_media_present(ctx.factory_audio_media_id, false));
        assert!(ctx.set_media_insertion_date(ctx.factory_audio_media_id, 1_700_000_000));
        assert!(ctx.set_media_last_played_date(ctx.factory_audio_media_id, 1_700_000_500));

        // Non-existent media ID should fail minimum_changes=1 cleanly.
        assert!(!ctx.set_movie_summary(999_999, "Missing"));

        // Deleting the factory album removes its tracks and cascades the album record.
        assert!(ctx.delete_entity(VlcMlEventType::AlbumDeleted, ctx.album_id));
        assert!(ctx
            .media_library
            .as_ref()
            .unwrap()
            .get_album(ctx.album_id)
            .is_none());
    }
}
