//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/playlist.c`
//! (Playlist import module descriptor, MRL resolver, and stream control).
//!
//! Upstream provenance:
//! - Source: `modules/demux/playlist/playlist.c` (and `playlist.h` declarations)
//! - Copyright (C) 2004 VLC authors and VideoLAN
//! - Author: Clément Stenac <zorglub@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Option name for skipping ads in playlist importers (`"playlist-skip-ads"`).
pub const PLAYLIST_SKIP_ADS_OPTION: &str = "playlist-skip-ads";

/// Default value for [`PLAYLIST_SKIP_ADS_OPTION`].
pub const PLAYLIST_SKIP_ADS_DEFAULT: bool = true;

/// Option label for showing shoutcast adult content (`SHOW_ADULT_TEXT`).
pub const SHOW_ADULT_TEXT: &str = "Show shoutcast adult content";

/// Option help text for showing shoutcast adult content (`SHOW_ADULT_LONGTEXT`).
pub const SHOW_ADULT_LONGTEXT: &str =
    "Show NC17 rated video streams when using shoutcast video playlists.";

/// Option label for skipping ads (`SKIP_ADS_TEXT`).
pub const SKIP_ADS_TEXT: &str = "Skip ads";

/// Option help text for skipping ads (`SKIP_ADS_LONGTEXT`).
pub const SKIP_ADS_LONGTEXT: &str =
    "Use playlist options usually used to prevent ads skipping to detect ads and prevent adding them to the playlist.";

/// VLC module subcategory identifier matching `SUBCAT_INPUT_DEMUX`.
pub const SUBCAT_INPUT_DEMUX: u32 = 202;

/// Input item type matching `enum input_item_type_e` in `vlc_input_item.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum InputItemType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Card = 4,
    Stream = 5,
    Playlist = 6,
    Node = 7,
}

/// Stream control query identifiers matching `enum stream_query_e` in `vlc_stream.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum StreamQuery {
    CanSeek = 0,
    CanFastSeek = 1,
    CanPause = 2,
    CanControlPace = 3,
    CanDownload = 4,
    GetSize = 6,
    GetMtime = 7,
    GetPtsDelay = 0x101,
    GetTitleInfo = 0x102,
    GetTitle = 0x103,
    GetSeekpoint = 0x104,
    GetMeta = 0x105,
    GetContentType = 0x106,
    GetSignal = 0x107,
    GetTags = 0x108,
    GetType = 0x109,
    SetPauseState = 0x200,
    SetTitle = 0x201,
    SetSeekpoint = 0x202,
    SetRecordState = 0x203,
    Other(i32),
}

impl From<i32> for StreamQuery {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::CanSeek,
            1 => Self::CanFastSeek,
            2 => Self::CanPause,
            3 => Self::CanControlPace,
            4 => Self::CanDownload,
            6 => Self::GetSize,
            7 => Self::GetMtime,
            0x101 => Self::GetPtsDelay,
            0x102 => Self::GetTitleInfo,
            0x103 => Self::GetTitle,
            0x104 => Self::GetSeekpoint,
            0x105 => Self::GetMeta,
            0x106 => Self::GetContentType,
            0x107 => Self::GetSignal,
            0x108 => Self::GetTags,
            0x109 => Self::GetType,
            0x200 => Self::SetPauseState,
            0x201 => Self::SetTitle,
            0x202 => Self::SetSeekpoint,
            0x203 => Self::SetRecordState,
            other => Self::Other(other),
        }
    }
}

/// Typed return value produced by [`playlist_control`] and [`access_directory_control_helper`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlaylistControlValue {
    Bool(bool),
    PtsDelay(VlcTick),
    ItemType(InputItemType),
}

/// Playlist submodule descriptor matching each `add_submodule()` entry in `playlist.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaylistSubmoduleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcuts: &'static [&'static str],
    pub file_extensions: &'static [&'static str],
    pub open_symbol: &'static str,
    pub close_symbol: Option<&'static str>,
}

/// Top-level playlist module descriptor matching `vlc_module_begin()` in `playlist.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaylistModuleDescriptor {
    pub shortcut: &'static str,
    pub subcategory: u32,
    pub shortname: &'static str,
    pub description: &'static str,
    pub skip_ads_option: &'static str,
    pub skip_ads_default: bool,
    pub submodules: &'static [PlaylistSubmoduleDescriptor],
}

/// All 15 playlist importer submodules declared in `modules/demux/playlist/playlist.c`.
pub const PLAYLIST_SUBMODULES: &[PlaylistSubmoduleDescriptor] = &[
    PlaylistSubmoduleDescriptor {
        description: "M3U playlist import",
        capability: "demux",
        score: 10,
        shortcuts: &["m3u", "m3u8"],
        file_extensions: &["m3u"],
        open_symbol: "Import_M3U",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "RAM playlist import",
        capability: "demux",
        score: 10,
        shortcuts: &[],
        file_extensions: &[],
        open_symbol: "Import_RAM",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "PLS playlist import",
        capability: "demux",
        score: 10,
        shortcuts: &[],
        file_extensions: &[],
        open_symbol: "Import_PLS",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "B4S playlist import",
        capability: "demux",
        score: 10,
        shortcuts: &["shout-b4s"],
        file_extensions: &[],
        open_symbol: "Import_B4S",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "DVB playlist import",
        capability: "demux",
        score: 10,
        shortcuts: &["dvb"],
        file_extensions: &[],
        open_symbol: "Import_DVB",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "Podcast parser",
        capability: "demux",
        score: 10,
        shortcuts: &["podcast"],
        file_extensions: &[],
        open_symbol: "Import_podcast",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "XSPF playlist import",
        capability: "demux",
        score: 10,
        shortcuts: &[],
        file_extensions: &[],
        open_symbol: "Import_xspf",
        close_symbol: Some("Close_xspf"),
    },
    PlaylistSubmoduleDescriptor {
        description: "ASX playlist import",
        capability: "demux",
        score: 10,
        shortcuts: &[],
        file_extensions: &[],
        open_symbol: "Import_ASX",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "Kasenna MediaBase parser",
        capability: "demux",
        score: 10,
        shortcuts: &["sgimb"],
        file_extensions: &[],
        open_symbol: "Import_SGIMB",
        close_symbol: Some("Close_SGIMB"),
    },
    PlaylistSubmoduleDescriptor {
        description: "QuickTime Media Link importer",
        capability: "demux",
        score: 10,
        shortcuts: &["qtl"],
        file_extensions: &[],
        open_symbol: "Import_QTL",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "Dummy IFO demux",
        capability: "demux",
        score: 12,
        shortcuts: &[],
        file_extensions: &[],
        open_symbol: "Import_IFO",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "Dummy BDMV demux",
        capability: "demux",
        score: 12,
        shortcuts: &[],
        file_extensions: &[],
        open_symbol: "Import_BDMV",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "iTunes Music Library importer",
        capability: "demux",
        score: 10,
        shortcuts: &["itml"],
        file_extensions: &[],
        open_symbol: "Import_iTML",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "Windows Media Server metafile import",
        capability: "demux",
        score: 10,
        shortcuts: &[],
        file_extensions: &[],
        open_symbol: "Import_WMS",
        close_symbol: None,
    },
    PlaylistSubmoduleDescriptor {
        description: "WPL playlist import",
        capability: "demux",
        score: 10,
        shortcuts: &["wpl"],
        file_extensions: &[],
        open_symbol: "Import_WPL",
        close_symbol: Some("Close_WPL"),
    },
];

/// Static descriptor for the `playlist` demux plugin module.
pub const PLAYLIST_MODULE_DESCRIPTOR: PlaylistModuleDescriptor = PlaylistModuleDescriptor {
    shortcut: "playlist",
    subcategory: SUBCAT_INPUT_DEMUX,
    shortname: "Playlist",
    description: "Playlist",
    skip_ads_option: PLAYLIST_SKIP_ADS_OPTION,
    skip_ads_default: PLAYLIST_SKIP_ADS_DEFAULT,
    submodules: PLAYLIST_SUBMODULES,
};

/// Finds a playlist submodule descriptor by shortcut or open callback symbol name.
pub fn find_playlist_submodule(name: &str) -> Option<&'static PlaylistSubmoduleDescriptor> {
    PLAYLIST_SUBMODULES.iter().find(|sub| {
        sub.open_symbol == name
            || sub.shortcuts.iter().any(|s| s.eq_ignore_ascii_case(name))
            || sub
                .file_extensions
                .iter()
                .any(|ext| ext.eq_ignore_ascii_case(name))
    })
}

/// Resolves a playlist location (`ProcessMRL`).
///
/// Resolves a resource location within the playlist relative to the playlist
/// base URL.
///
/// On Windows targets (`DIR_SEP_CHAR == '\\'`), UNC paths (`\\host\share\...`)
/// and absolute drive-letter paths (`X:\...`) are converted directly to
/// `file://` URIs via Windows path-to-URI conversion.
pub fn process_mrl(mrl: Option<&str>, base: Option<&str>) -> Option<String> {
    process_mrl_with_platform(mrl, base, cfg!(windows))
}

/// Platform-parameterized implementation of [`process_mrl`] matching `ProcessMRL`
/// for either Windows (`windows_paths = true`, `DIR_SEP_CHAR == '\\'`) or POSIX
/// (`windows_paths = false`).
pub fn process_mrl_with_platform(
    mrl: Option<&str>,
    base: Option<&str>,
    windows_paths: bool,
) -> Option<String> {
    let orig = mrl?;
    let bytes = orig.as_bytes();

    if windows_paths {
        // UNC path prefix (`\\`) or Drive letter prefix (`X:`)
        let is_unc = bytes.starts_with(b"\\\\");
        let is_drive =
            bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
        if is_unc || is_drive {
            return windows_path_to_uri(orig, None);
        }
    }

    let fixed = vlc_uri_fixup(orig);
    let rel = fixed.as_str();

    if let Some(resolved) = vlc_uri_resolve(base, rel) {
        return Some(resolved);
    }

    // Fallback: if the input is not a valid URL, check whether it starts with
    // `<valid_scheme>://` where `valid_chars` includes `/` for VLC scheme
    // extensions.
    if let Some(scheme_end) = orig.find("://") {
        let prefix = &orig.as_bytes()[..scheme_end];
        if prefix.iter().all(|&b| is_vlc_scheme_fallback_char(b)) {
            return Some(orig.to_string());
        }
    }

    None
}

/// Default `pf_control` callback for directory accesses
/// (`access_vaDirectoryControlHelper` in `src/input/access.c`).
pub fn access_directory_control_helper(query: StreamQuery) -> VlcResult<PlaylistControlValue> {
    match query {
        StreamQuery::CanSeek
        | StreamQuery::CanFastSeek
        | StreamQuery::CanPause
        | StreamQuery::CanControlPace => Ok(PlaylistControlValue::Bool(false)),
        StreamQuery::GetPtsDelay => Ok(PlaylistControlValue::PtsDelay(0)),
        _ => Err(VlcError::Generic("unsupported directory control query".into())),
    }
}

/// Playlist stream control handler (`PlaylistControl`).
///
/// Responds to `STREAM_GET_TYPE` with `ITEM_TYPE_PLAYLIST` and delegates all
/// other queries to [`access_directory_control_helper`].
pub fn playlist_control(query: StreamQuery) -> VlcResult<PlaylistControlValue> {
    match query {
        StreamQuery::GetType => Ok(PlaylistControlValue::ItemType(InputItemType::Playlist)),
        other => access_directory_control_helper(other),
    }
}

// ---------------------------------------------------------------------------
// Self-contained URI / path helpers mirroring `src/text/url.c`
// ---------------------------------------------------------------------------

const URI_HEX: &[u8; 16] = b"0123456789ABCDEF";

#[inline]
fn is_uri_alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

#[inline]
fn is_uri_safe(b: u8) -> bool {
    is_uri_alnum(b) || matches!(b, b'-' | b'.' | b'_' | b'~')
}

#[inline]
fn is_uri_subdelim(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

#[inline]
fn is_uri_hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

#[inline]
fn is_vlc_scheme_fallback_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.' | b'/')
}

#[inline]
fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn push_pct_encoded(out: &mut String, b: u8) {
    out.push('%');
    out.push(URI_HEX[(b >> 4) as usize] as char);
    out.push(URI_HEX[(b & 0x0f) as usize] as char);
}

fn encode_uri_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if is_uri_safe(b) {
            out.push(b as char);
        } else {
            push_pct_encoded(&mut out, b);
        }
    }
    out
}

fn vlc_uri_decode_bytes(s: &str) -> Option<Vec<u8>> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_nibble(bytes[i + 1])?;
            let lo = hex_nibble(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(out)
}

fn windows_path_to_uri(path: &str, scheme: Option<&str>) -> Option<String> {
    if path == "-" && scheme.is_none() {
        return Some("fd://0".to_string());
    }
    let scheme = scheme.unwrap_or("file");
    let bytes = path.as_bytes();
    let mut rest: &[u8];
    let mut buf: String;

    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        buf = format!("{scheme}:///{}:", bytes[0] as char);
        rest = &bytes[2..];
        if rest.first().copied() != Some(b'\\') {
            // Drive letter-relative path not implemented in VLC.
            return None;
        }
    } else if bytes.starts_with(b"\\\\") {
        let after = &bytes[2..];
        let host_len = after
            .iter()
            .position(|&b| b == b'\\')
            .unwrap_or(after.len());
        let host = std::str::from_utf8(&after[..host_len]).ok()?;
        buf = format!("file://{host}");
        rest = &after[host_len..];
        if rest.is_empty() {
            return Some(buf);
        }
    } else {
        return None;
    }

    // Consume leading `\` and each `\`-separated component (`do { ... } while (*path)`).
    loop {
        if rest.is_empty() {
            break;
        }
        // Advance past single `\` separator.
        rest = &rest[1..];
        let seg_len = rest
            .iter()
            .position(|&b| b == b'\\')
            .unwrap_or(rest.len());
        let component = encode_uri_bytes(&rest[..seg_len]);
        buf.push('/');
        buf.push_str(&component);
        rest = &rest[seg_len..];
    }

    Some(buf)
}

fn vlc_uri_putc(out: &mut String, b: u8, extras: &[u8]) {
    if is_uri_safe(b) || is_uri_subdelim(b) || extras.contains(&b) {
        out.push(b as char);
    } else {
        push_pct_encoded(out, b);
    }
}

fn vlc_uri_fixup(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut encode_percent = false;
    for i in 0..bytes.len() {
        if bytes[i] == b'%'
            && !(i + 2 < bytes.len() && is_uri_hex(bytes[i + 1]) && is_uri_hex(bytes[i + 2]))
        {
            encode_percent = true;
            break;
        }
    }

    let mut out = String::with_capacity(bytes.len());
    let mut idx = 0;
    let mut absolute = false;
    let mut encode_brackets = true;

    while idx < bytes.len()
        && (is_uri_alnum(bytes[idx]) || matches!(bytes[idx], b'+' | b'-' | b'.'))
    {
        out.push(bytes[idx] as char);
        idx += 1;
    }

    if idx > 0 && idx < bytes.len() && bytes[idx] == b':' {
        out.push(':');
        idx += 1;
        absolute = true;
        encode_brackets = false;
    }

    if (absolute || idx == 0) && bytes[idx..].starts_with(b"//") {
        out.push_str("//");
        idx += 2;
        encode_brackets = true;
        let auth_extras: &[u8] = if encode_percent { b":[]@" } else { b"%:[]@" };
        while idx < bytes.len() && !matches!(bytes[idx], b'/' | b'?' | b'#') {
            vlc_uri_putc(&mut out, bytes[idx], auth_extras);
            idx += 1;
        }
    }

    let path_extras: &[u8] = match (encode_brackets, encode_percent) {
        (true, false) => b"%/?#@",
        (true, true) => b"/?#@",
        (false, false) => b"%:/?#[]@",
        (false, true) => b":/?#[]@",
    };

    while idx < bytes.len() {
        vlc_uri_putc(&mut out, bytes[idx], path_extras);
        idx += 1;
    }

    out
}

fn vlc_iri2uri(iri: &str) -> String {
    let bytes = iri.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 128 {
            out.push(b as char);
        } else {
            push_pct_encoded(&mut out, b);
        }
    }
    out
}

fn vlc_uri_component_validate(s: &str, extras: &[u8]) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if is_uri_safe(b) || is_uri_subdelim(b) || extras.contains(&b) {
            i += 1;
            continue;
        }
        if b == b'%' && i + 2 < bytes.len() && is_uri_hex(bytes[i + 1]) && is_uri_hex(bytes[i + 2])
        {
            i += 3;
            continue;
        }
        return false;
    }
    true
}

#[derive(Debug, Clone, Default)]
struct ParsedUrl {
    protocol: Option<String>,
    username: Option<String>,
    password: Option<String>,
    host: Option<String>,
    port: u32,
    path: Option<String>,
    option: Option<String>,
    fragment: Option<String>,
}

fn parse_url(s: &str) -> Result<ParsedUrl, ()> {
    let buf = vlc_iri2uri(s);
    let mut cur = buf.as_str();
    let mut url = ParsedUrl::default();

    // Scheme
    let scheme_len = cur
        .as_bytes()
        .iter()
        .position(|&b| !(is_uri_alnum(b) || matches!(b, b'+' | b'-' | b'.')))
        .unwrap_or(cur.len());
    if cur.as_bytes().get(scheme_len) == Some(&b':') {
        url.protocol = Some(cur[..scheme_len].to_string());
        cur = &cur[scheme_len + 1..];
    }

    // Fragment
    if let Some(hash_pos) = cur.find('#') {
        let frag = &cur[hash_pos + 1..];
        cur = &cur[..hash_pos];
        if vlc_uri_component_validate(frag, b"/?") {
            url.fragment = Some(frag.to_string());
        }
    }

    // Query
    if let Some(q_pos) = cur.find('?') {
        let query = &cur[q_pos + 1..];
        cur = &cur[..q_pos];
        if !vlc_uri_component_validate(query, b":@/?") {
            return Err(());
        }
        url.option = Some(query.to_string());
    }

    // Authority
    if let Some(after_slashes) = cur.strip_prefix("//") {
        let (mut auth, path_part) = match after_slashes.find('/') {
            Some(pos) => (&after_slashes[..pos], Some(&after_slashes[pos..])),
            None => (after_slashes, None),
        };
        url.path = path_part.map(str::to_string);

        // Userinfo
        if let Some(at_pos) = auth.rfind('@') {
            let userinfo = &auth[..at_pos];
            auth = &auth[at_pos + 1..];
            let (raw_user, raw_pass) = match userinfo.find(':') {
                Some(colon) => (&userinfo[..colon], Some(&userinfo[colon + 1..])),
                None => (userinfo, None),
            };
            let decoded_user = vlc_uri_decode_bytes(raw_user)
                .and_then(|v| String::from_utf8(v).ok())
                .ok_or(())?;
            url.username = Some(decoded_user);
            if let Some(rp) = raw_pass {
                let decoded_pass = vlc_uri_decode_bytes(rp)
                    .and_then(|v| String::from_utf8(v).ok())
                    .ok_or(())?;
                url.password = Some(decoded_pass);
            }
        }

        // Host & port
        let (host, port_str) = if let Some(rest) = auth.strip_prefix('[') {
            if let Some(close_idx) = rest.rfind(']') {
                let h = rest[..close_idx].to_string();
                let tail = &rest[close_idx + 1..];
                (h, tail.strip_prefix(':'))
            } else {
                decode_ascii_host_and_port(auth)?
            }
        } else {
            decode_ascii_host_and_port(auth)?
        };

        if !vlc_uri_component_validate(&host, b":") {
            return Err(());
        }
        url.host = Some(host);

        if let Some(ps) = port_str.filter(|s| !s.is_empty()) {
            if !ps.as_bytes().iter().all(u8::is_ascii_digit) {
                return Err(());
            }
            url.port = ps.parse().map_err(|_| ())?;
        }
    } else {
        url.path = Some(cur.to_string());
    }

    if let Some(ref p) = url.path {
        if !vlc_uri_component_validate(p, b"/@:[]") {
            return Err(());
        }
    }

    Ok(url)
}

fn decode_ascii_host_and_port(auth: &str) -> Result<(String, Option<&str>), ()> {
    let (h, p) = match auth.find(':') {
        Some(c) => (&auth[..c], Some(&auth[c + 1..])),
        None => (auth, None),
    };
    let decoded = vlc_uri_decode_bytes(h)
        .and_then(|v| String::from_utf8(v).ok())
        .ok_or(())?;
    if !decoded.is_ascii() {
        return Err(());
    }
    Ok((decoded, p))
}

fn uri_merge_paths(base: Option<&str>, rel: &str) -> String {
    match base {
        None => format!("/{rel}"),
        Some(b) => match b.rfind('/') {
            Some(pos) => format!("{}{rel}", &b[..=pos]),
            None => rel.to_string(),
        },
    }
}

fn uri_remove_dot_segments(path: &str) -> String {
    let mut input = path;
    let mut output = String::with_capacity(path.len());

    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") {
            input = rest;
            continue;
        }
        if let Some(rest) = input.strip_prefix("./") {
            input = rest;
            continue;
        }
        if input.starts_with("/./") {
            // Replace leading "/./" with "/" by skipping "/."
            input = &input[2..];
            continue;
        }
        if input == "/." {
            output.push('/');
            break;
        }
        if input.starts_with("/../") {
            input = &input[3..];
            if let Some(pos) = output.rfind('/') {
                output.truncate(pos);
            } else {
                output.clear();
            }
            continue;
        }
        if input == "/.." {
            if let Some(pos) = output.rfind('/') {
                output.truncate(pos);
            } else {
                output.clear();
            }
            output.push('/');
            break;
        }
        if input == "." || input == ".." {
            break;
        }

        if let Some(rest) = input.strip_prefix('/') {
            output.push('/');
            input = rest;
        }
        let seg_len = input.find('/').unwrap_or(input.len());
        output.push_str(&input[..seg_len]);
        input = &input[seg_len..];
    }

    output
}

fn uri_compose(uri: &ParsedUrl) -> String {
    let mut out = String::new();
    if let Some(ref proto) = uri.protocol {
        out.push_str(proto);
        out.push(':');
    }
    if let Some(ref host) = uri.host {
        out.push_str("//");
        if let Some(ref user) = uri.username {
            out.push_str(&encode_uri_bytes(user.as_bytes()));
            if let Some(ref pass) = uri.password {
                out.push(':');
                out.push_str(&encode_uri_bytes(pass.as_bytes()));
            }
            out.push('@');
        }
        if host.contains(':') {
            out.push('[');
            out.push_str(host);
            out.push(']');
        } else {
            out.push_str(host);
        }
        if uri.port != 0 {
            out.push(':');
            out.push_str(&uri.port.to_string());
        }
    }
    if let Some(ref path) = uri.path {
        out.push_str(path);
    }
    if let Some(ref opt) = uri.option {
        out.push('?');
        out.push_str(opt);
    }
    if let Some(ref frag) = uri.fragment {
        out.push('#');
        out.push_str(frag);
    }
    out
}

fn vlc_uri_resolve(base: Option<&str>, reference: &str) -> Option<String> {
    let rel_uri = parse_url(reference).ok()?;
    if rel_uri.protocol.is_some() {
        return Some(reference.to_string());
    }

    let base_uri = base.and_then(|b| parse_url(b).ok()).unwrap_or_default();

    let mut tgt = ParsedUrl {
        protocol: base_uri.protocol.clone(),
        option: rel_uri.option.clone(),
        fragment: rel_uri.fragment.clone(),
        ..ParsedUrl::default()
    };

    if rel_uri.host.is_some() {
        tgt.username = rel_uri.username;
        tgt.password = rel_uri.password;
        tgt.host = rel_uri.host;
        tgt.port = rel_uri.port;
        tgt.path = rel_uri.path;
    } else {
        tgt.username = base_uri.username;
        tgt.password = base_uri.password;
        tgt.host = base_uri.host;
        tgt.port = base_uri.port;

        match rel_uri.path.as_deref() {
            None | Some("") => {
                tgt.path = base_uri.path;
                if tgt.option.is_none() {
                    tgt.option = base_uri.option;
                }
            }
            Some(p) if p.starts_with('/') => {
                tgt.path = Some(p.to_string());
            }
            Some(p) => {
                tgt.path = Some(uri_merge_paths(base_uri.path.as_deref(), p));
            }
        }
    }

    if let Some(ref path) = tgt.path {
        tgt.path = Some(uri_remove_dot_segments(path));
    }

    Some(uri_compose(&tgt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_submodules_match_upstream() {
        assert_eq!(PLAYLIST_MODULE_DESCRIPTOR.shortcut, "playlist");
        assert_eq!(PLAYLIST_MODULE_DESCRIPTOR.subcategory, SUBCAT_INPUT_DEMUX);
        assert_eq!(PLAYLIST_MODULE_DESCRIPTOR.skip_ads_option, "playlist-skip-ads");
        assert!(PLAYLIST_MODULE_DESCRIPTOR.skip_ads_default);
        assert_eq!(PLAYLIST_SUBMODULES.len(), 15);

        let m3u = find_playlist_submodule("m3u8").expect("m3u8 submodule");
        assert_eq!(m3u.open_symbol, "Import_M3U");
        assert_eq!(m3u.score, 10);
        assert_eq!(m3u.file_extensions, &["m3u"]);

        let xspf = find_playlist_submodule("Import_xspf").expect("xspf submodule");
        assert_eq!(xspf.close_symbol, Some("Close_xspf"));

        let ifo = find_playlist_submodule("Import_IFO").expect("ifo submodule");
        assert_eq!(ifo.score, 12);
    }

    #[test]
    fn process_mrl_resolves_relative_and_fixes_spaces() {
        assert_eq!(process_mrl(None, Some("http://example.com/list.m3u")), None);

        let resolved = process_mrl_with_platform(
            Some("../media/song one.mp3"),
            Some("http://example.com:8080/playlists/rock/list.m3u"),
            false,
        );
        assert_eq!(
            resolved.as_deref(),
            Some("http://example.com:8080/playlists/media/song%20one.mp3")
        );

        let abs = process_mrl_with_platform(
            Some("https://cdn.example.org/100% pure/track.opus"),
            Some("http://example.com/list.m3u"),
            false,
        );
        assert_eq!(
            abs.as_deref(),
            Some("https://cdn.example.org/100%25%20pure/track.opus")
        );
    }

    #[test]
    fn process_mrl_handles_windows_paths_and_vlc_scheme_fallback() {
        assert_eq!(
            process_mrl_with_platform(Some(r"C:\Music\Track 01.flac"), None, true).as_deref(),
            Some("file:///C:/Music/Track%2001.flac")
        );
        assert_eq!(
            process_mrl_with_platform(Some(r"\\nas\share\film.mkv"), None, true).as_deref(),
            Some("file://nas/share/film.mkv")
        );
        // Drive-relative path (`C:foo`) is rejected (`None`).
        assert_eq!(
            process_mrl_with_platform(Some(r"C:relative.mp3"), None, true),
            None
        );
        // Fallback: valid scheme with unparseable port preserves original URI.
        assert_eq!(
            process_mrl_with_platform(Some("http://host:badport/item"), None, false).as_deref(),
            Some("http://host:badport/item")
        );
        // Authority-relative URI with invalid port has no scheme fallback and returns None.
        assert_eq!(
            process_mrl_with_platform(Some("//host:badport/item"), None, false),
            None
        );
    }

    #[test]
    fn playlist_control_reports_playlist_type_and_delegates() {
        assert_eq!(
            playlist_control(StreamQuery::GetType),
            Ok(PlaylistControlValue::ItemType(InputItemType::Playlist))
        );
        assert_eq!(
            playlist_control(StreamQuery::CanSeek),
            Ok(PlaylistControlValue::Bool(false))
        );
        assert_eq!(
            playlist_control(StreamQuery::CanPause),
            Ok(PlaylistControlValue::Bool(false))
        );
        assert_eq!(
            playlist_control(StreamQuery::GetPtsDelay),
            Ok(PlaylistControlValue::PtsDelay(0))
        );
        assert!(playlist_control(StreamQuery::GetSize).is_err());
    }
}
