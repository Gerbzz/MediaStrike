//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/ram.c` (RAM playlist format import).
//!
//! Upstream provenance:
//! - Source: `modules/demux/playlist/ram.c`
//! - Copyright (C) 2009 VLC authors and VideoLAN (Srikanth Raju)
//! - License: LGPL-2.1-or-later

use std::io::BufRead;

use crate::prelude::*;

/// File extensions recognized by the RAM playlist importer (`stream_HasExtension`).
pub const RAM_EXTENSIONS: [&str; 2] = [".ram", ".rm"];

/// Magic bytes for binary RealAudio (`.ra`) files that must not be treated as RAM playlists.
pub const REAL_AUDIO_MAGIC: &[u8; 3] = b".ra";

/// Magic bytes for binary RealMedia (`.RMF`) files that must not be treated as RAM playlists.
pub const REAL_MEDIA_MAGIC: &[u8; 4] = b".RMF";

/// Parsed sub-fields from a RAM `clipinfo="..."` query parameter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RamClipInfo {
    pub artist: Option<String>,
    pub title: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub year: Option<String>,
    pub cdnum: Option<String>,
    pub comments: Option<String>,
}

/// A single media entry produced by the RAM playlist demuxer (`input_item_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RamPlaylistItem {
    pub mrl: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub author: Option<String>,
    pub copyright: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub year: Option<String>,
    pub cdnum: Option<String>,
    pub comments: Option<String>,
    pub start_time_sec: Option<i32>,
    pub stop_time_sec: Option<i32>,
    pub options: Vec<String>,
    pub meta: VlcMeta,
}

impl RamPlaylistItem {
    /// Returns the parsed `:start-time` as a `VlcTick`, or `VLC_TICK_INVALID` if absent.
    pub const fn start_tick(&self) -> VlcTick {
        match self.start_time_sec {
            Some(sec) => vlc_tick_from_sec(sec as i64),
            None => VLC_TICK_INVALID,
        }
    }

    /// Returns the parsed `:stop-time` as a `VlcTick`, or `VLC_TICK_INVALID` if absent.
    pub const fn stop_tick(&self) -> VlcTick {
        match self.stop_time_sec {
            Some(sec) => vlc_tick_from_sec(sec as i64),
            None => VLC_TICK_INVALID,
        }
    }
}

/// RAM playlist demuxer state corresponding to `stream_t` setup in `Import_RAM`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RamDemux {
    pub url: Option<String>,
}

impl RamDemux {
    /// Creates a new `RamDemux` for the given playlist URL.
    pub fn new(url: Option<String>) -> Self {
        Self { url }
    }

    /// Parses RAM playlist text into a list of playlist items (`ReadDir`).
    pub fn read_dir(&self, content: &str) -> VlcResult<Vec<RamPlaylistItem>> {
        read_dir(self.url.as_deref(), content)
    }

    /// Parses RAM playlist data from a buffered reader (`ReadDir`).
    pub fn read_dir_from_reader<R: BufRead>(&self, reader: R) -> VlcResult<Vec<RamPlaylistItem>> {
        read_dir_from_reader(self.url.as_deref(), reader)
    }
}

/// Checks whether a URL or path has a `.ram` or `.rm` extension (case-insensitive),
/// ignoring any trailing `?query` or `#fragment`.
pub fn has_ram_extension(url: &str) -> bool {
    let path_part = url.split(['?', '#']).next().unwrap_or(url);
    let lower = path_part.to_ascii_lowercase();
    RAM_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
}

/// Probes whether the stream is a valid RAM playlist (`Import_RAM`).
///
/// Requires a `.ram` or `.rm` extension, at least 4 peeked bytes, and rejects
/// binary RealMedia/RealAudio headers (`.ra` / `.RMF`).
pub fn import_ram(url: &str, peek: &[u8]) -> VlcResult<RamDemux> {
    if !has_ram_extension(url) {
        return Err(VlcError::Generic(
            "stream does not have .ram or .rm extension".to_string(),
        ));
    }

    if peek.len() < 4 {
        return Err(VlcError::Generic(
            "insufficient header bytes to probe RAM playlist".to_string(),
        ));
    }

    if peek.starts_with(REAL_AUDIO_MAGIC) || peek.starts_with(REAL_MEDIA_MAGIC) {
        return Err(VlcError::Generic(
            "binary RealMedia stream is not a RAM playlist".to_string(),
        ));
    }

    Ok(RamDemux::new(Some(url.to_string())))
}

/// Skips leading blank characters (`' '`, `'\t'`, `'\r'`, `'\n'`) (`SkipBlanks`).
pub fn skip_blanks(s: &str) -> &str {
    s.trim_start_matches([' ', '\t', '\r', '\n'])
}

/// Parses a decimal integer prefix with C-style overflow guarding (resets to 0 on `i32` overflow).
fn parse_uint_prefix(s: &str) -> (i32, &str) {
    let mut val: i32 = 0;
    let bytes = s.as_bytes();
    let mut idx = 0;

    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        let digit = (bytes[idx] - b'0') as i32;
        match val.checked_mul(10).and_then(|v| v.checked_add(digit)) {
            Some(new_val) => {
                val = new_val;
                idx += 1;
            }
            None => {
                val = 0;
                break;
            }
        }
    }

    (val, &s[idx..])
}

/// Converts a time string of format `hour:minutes:sec.fraction`, `minutes:sec`,
/// or `sec` into whole seconds (`ParseTime`).
///
/// Sub-second `.fraction` parts are ignored, matching upstream `ram.c`.
pub fn parse_time(s: &str) -> i32 {
    let s = skip_blanks(s);
    let (val, rest) = parse_uint_prefix(s);
    let mut result = val;
    let rest = skip_blanks(rest);

    if let Some(after_colon) = rest.strip_prefix(':') {
        let after_colon = skip_blanks(after_colon);
        let (val2, rest2) = parse_uint_prefix(after_colon);
        result = result.saturating_mul(60).saturating_add(val2);
        let rest2 = skip_blanks(rest2);

        if let Some(after_second_colon) = rest2.strip_prefix(':') {
            let after_second_colon = skip_blanks(after_second_colon);
            let (val3, _) = parse_uint_prefix(after_second_colon);
            result = result.saturating_mul(60).saturating_add(val3);
        }
    }

    result
}

/// Decodes `%XX` percent-encoded sequences and ensures valid UTF-8
/// (`vlc_uri_decode_duplicate` + `EnsureUTF8`).
pub fn uri_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }

    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parses a `clipinfo="..."` value into an existing [`RamClipInfo`] (`ParseClipInfo`).
///
/// The input is expected to contain an opening `"` and `|`-delimited `key=value`
/// sub-options terminated by `"` or end-of-string.
pub fn parse_clip_info_into(clipinfo: &str, info: &mut RamClipInfo) {
    let Some(quote_idx) = clipinfo.find('"') else {
        return;
    };
    let mut cursor = &clipinfo[quote_idx + 1..];

    loop {
        if cursor.is_empty() {
            break;
        }

        let (suboption, next_cursor, hit_closing_quote) = match (cursor.find('|'), cursor.find('"')) {
            (Some(pipe_pos), Some(q_pos)) if q_pos < pipe_pos => (&cursor[..q_pos], "", true),
            (Some(pipe_pos), _) => (&cursor[..pipe_pos], &cursor[pipe_pos + 1..], false),
            (None, Some(q_pos)) => (&cursor[..q_pos], "", true),
            (None, None) => (cursor, "", false),
        };

        if suboption.is_empty() {
            break;
        }

        let Some(eq_pos) = suboption.find('=') else {
            break;
        };

        let param = &suboption[..eq_pos];
        let value = &suboption[eq_pos + 1..];

        match param {
            "artist name" => info.artist = Some(uri_decode_utf8(value)),
            "title" => info.title = Some(uri_decode_utf8(value)),
            "album name" => info.album = Some(uri_decode_utf8(value)),
            "genre" => info.genre = Some(uri_decode_utf8(value)),
            "year" => info.year = Some(uri_decode_utf8(value)),
            "cdnum" => info.cdnum = Some(uri_decode_utf8(value)),
            "comments" => info.comments = Some(uri_decode_utf8(value)),
            _ => {}
        }

        if hit_closing_quote {
            break;
        }
        cursor = next_cursor;
    }
}

/// Parses a `clipinfo="..."` string into a fresh [`RamClipInfo`] (`ParseClipInfo`).
pub fn parse_clip_info(clipinfo: &str) -> RamClipInfo {
    let mut info = RamClipInfo::default();
    parse_clip_info_into(clipinfo, &mut info);
    info
}

fn is_valid_scheme(scheme: &str) -> bool {
    !scheme.is_empty()
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.' | b'/'))
}

fn normalize_path_segments(path: &str) -> String {
    let leading_slash = path.starts_with('/');
    let trailing_slash = path.ends_with('/') && path.len() > 1;
    let mut stack: Vec<&str> = Vec::new();

    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }

    let mut out = String::new();
    if leading_slash {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    if out.is_empty() && leading_slash {
        out.push('/');
    }
    out
}

fn windows_path_to_file_uri(path: &str) -> String {
    let replaced = path.replace('\\', "/");
    let trimmed = replaced.trim_start_matches('/');
    format!("file:///{trimmed}")
}

/// Resolves a playlist entry MRL against the playlist's base URL (`ProcessMRL`).
///
/// Mirrors `modules/demux/playlist/playlist.c`:
/// - Converts Windows UNC (`\\server\share`) and drive-letter (`C:\...`) paths to `file:///` URIs.
/// - Preserves entries that already specify a valid `scheme://` (including query parameters).
/// - Resolves relative or root-relative paths against `base`.
pub fn process_mrl(raw: &str, base: &str) -> Option<String> {
    if raw.is_empty() {
        return None;
    }

    let bytes = raw.as_bytes();
    if raw.starts_with("\\\\") || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
    {
        return Some(windows_path_to_file_uri(raw));
    }

    if let Some(scheme_pos) = raw.find("://") {
        let scheme = &raw[..scheme_pos];
        if is_valid_scheme(scheme) {
            return Some(raw.to_string());
        }
    }

    // Separate optional query/fragment on the relative reference so resolution only touches path.
    let (rel_path, rel_suffix) = match raw.find(['?', '#']) {
        Some(idx) => (&raw[..idx], &raw[idx..]),
        None => (raw, ""),
    };

    let base_no_qf = base.split(['?', '#']).next().unwrap_or(base);
    if let Some(scheme_end) = base_no_qf.find("://") {
        let scheme_and_sep = &base_no_qf[..scheme_end + 3];
        let rest = &base_no_qf[scheme_end + 3..];
        let (authority, base_path) = match rest.find('/') {
            Some(slash) => (&rest[..slash], &rest[slash..]),
            None => (rest, "/"),
        };

        let resolved_path = if rel_path.starts_with('/') {
            normalize_path_segments(rel_path)
        } else if rel_path.is_empty() {
            base_path.to_string()
        } else {
            let dir = match base_path.rfind('/') {
                Some(idx) => &base_path[..=idx],
                None => "/",
            };
            let combined = format!("{dir}{rel_path}");
            normalize_path_segments(&combined)
        };

        return Some(format!("{scheme_and_sep}{authority}{resolved_path}{rel_suffix}"));
    }

    // Fallback when base is itself a local path without scheme.
    if rel_path.starts_with('/') {
        Some(format!("{}{rel_suffix}", normalize_path_segments(rel_path)))
    } else {
        let dir = match base_no_qf.rfind('/') {
            Some(idx) => &base_no_qf[..=idx],
            None => "",
        };
        Some(format!("{dir}{rel_path}{rel_suffix}"))
    }
}

fn push_non_empty_meta(meta: &mut VlcMeta, key: &str, value: Option<&str>) {
    if let Some(v) = value {
        if !v.is_empty() {
            meta.set(key, v);
        }
    }
}

/// Parses a RAM playlist from an in-memory string (`ReadDir`).
///
/// If `base_url` is `None`, returns an empty playlist (`Ok(Vec::new())`),
/// matching `if( unlikely(psz_prefix == NULL) ) return VLC_SUCCESS;` in `ram.c`.
pub fn read_dir(base_url: Option<&str>, content: &str) -> VlcResult<Vec<RamPlaylistItem>> {
    read_dir_from_reader(base_url, std::io::Cursor::new(content.as_bytes()))
}

/// Parses a RAM playlist line-by-line from a buffered reader (`ReadDir`).
pub fn read_dir_from_reader<R: BufRead>(
    base_url: Option<&str>,
    mut reader: R,
) -> VlcResult<Vec<RamPlaylistItem>> {
    let Some(prefix) = base_url else {
        return Ok(Vec::new());
    };

    let mut items = Vec::new();
    let mut line_buf = String::new();

    loop {
        line_buf.clear();
        let bytes_read = reader
            .read_line(&mut line_buf)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if bytes_read == 0 {
            break;
        }

        let trimmed_end = line_buf.trim_end_matches(['\r', '\n']);
        let parse_line = skip_blanks(trimmed_end);

        if parse_line.is_empty() || parse_line.starts_with('#') {
            continue;
        }

        let Some(full_mrl) = process_mrl(parse_line, prefix) else {
            continue;
        };

        let mut clip_info = RamClipInfo::default();
        let mut author: Option<String> = None;
        let mut copyright: Option<String> = None;
        let mut options: Vec<String> = Vec::new();
        let mut start_time_sec: Option<i32> = None;
        let mut stop_time_sec: Option<i32> = None;

        let (mrl, query_opt) = match full_mrl.find('?') {
            Some(q_idx) => (&full_mrl[..q_idx], Some(&full_mrl[q_idx + 1..])),
            None => (full_mrl.as_str(), None),
        };

        if let Some(query) = query_opt {
            for option in query.split('&') {
                if option.is_empty() {
                    break;
                }
                let Some(eq_idx) = option.find('=') else {
                    break;
                };

                let param = &option[..eq_idx];
                let value = &option[eq_idx + 1..];

                match param {
                    "clipinfo" => {
                        parse_clip_info_into(value, &mut clip_info);
                    }
                    "author" => {
                        author = Some(uri_decode_utf8(value));
                    }
                    "start" if !mrl.starts_with("rtsp") => {
                        let start = parse_time(value);
                        if start != 0 {
                            start_time_sec = Some(start);
                            options.push(format!(":start-time={start}"));
                        }
                    }
                    "end" => {
                        let stop = parse_time(value);
                        if stop != 0 {
                            stop_time_sec = Some(stop);
                            options.push(format!(":stop-time={stop}"));
                        }
                    }
                    "title" => {
                        clip_info.title = Some(uri_decode_utf8(value));
                    }
                    "copyright" => {
                        copyright = Some(uri_decode_utf8(value));
                    }
                    _ => {}
                }
            }
        }

        let mut meta = VlcMeta::new();
        push_non_empty_meta(&mut meta, "Artist", clip_info.artist.as_deref());
        push_non_empty_meta(&mut meta, "Publisher", author.as_deref());
        push_non_empty_meta(&mut meta, "Title", clip_info.title.as_deref());
        push_non_empty_meta(&mut meta, "Copyright", copyright.as_deref());
        push_non_empty_meta(&mut meta, "Album", clip_info.album.as_deref());
        push_non_empty_meta(&mut meta, "Genre", clip_info.genre.as_deref());
        push_non_empty_meta(&mut meta, "Date", clip_info.year.as_deref());
        push_non_empty_meta(&mut meta, "TrackNum", clip_info.cdnum.as_deref());
        push_non_empty_meta(&mut meta, "Description", clip_info.comments.as_deref());

        items.push(RamPlaylistItem {
            mrl: mrl.to_string(),
            title: clip_info.title,
            artist: clip_info.artist,
            author,
            copyright,
            album: clip_info.album,
            genre: clip_info.genre,
            year: clip_info.year,
            cdnum: clip_info.cdnum,
            comments: clip_info.comments,
            start_time_sec,
            stop_time_sec,
            options,
            meta,
        });
    }

    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_ram_probes_extensions_and_realmedia_magic() {
        assert!(import_ram("http://example.com/list.ram", b"rtsp").is_ok());
        assert!(import_ram("https://example.com/AUDIO.RM?x=1", b"http").is_ok());

        // Reject binary RealMedia / RealAudio magic bytes and short buffers.
        assert!(import_ram("movie.rm", b".RMF").is_err());
        assert!(import_ram("audio.rm", b".ra\xfd\x00").is_err());
        assert!(import_ram("short.ram", b"rts").is_err());
        assert!(import_ram("playlist.m3u", b"http").is_err());
    }

    #[test]
    fn parse_time_handles_hms_ms_seconds_and_fractions() {
        assert_eq!(parse_time("55"), 55);
        assert_eq!(parse_time("  1:25"), 85);
        assert_eq!(parse_time("01:02:03.500"), 3723);
        assert_eq!(parse_time(" 2 : 05 "), 125);
        assert_eq!(parse_time(""), 0);
        // Overflow resets segment to 0 without panicking.
        assert_eq!(parse_time("999999999999999999"), 0);
    }

    #[test]
    fn parse_clip_info_extracts_all_fields_and_decodes_uri() {
        let raw = r#""title=Artist%20of%20the%20Year|artist name=Your%20Name|album name=My%20Debut|genre=Rock|year=2001|cdnum=4|comments=Rocks%21""#;
        let info = parse_clip_info(raw);
        assert_eq!(info.title.as_deref(), Some("Artist of the Year"));
        assert_eq!(info.artist.as_deref(), Some("Your Name"));
        assert_eq!(info.album.as_deref(), Some("My Debut"));
        assert_eq!(info.genre.as_deref(), Some("Rock"));
        assert_eq!(info.year.as_deref(), Some("2001"));
        assert_eq!(info.cdnum.as_deref(), Some("4"));
        assert_eq!(info.comments.as_deref(), Some("Rocks!"));

        // Missing opening quote produces empty struct.
        assert_eq!(parse_clip_info("title=NoQuotes"), RamClipInfo::default());
    }

    #[test]
    fn read_dir_parses_ram_entries_options_and_rtsp_start_exclusion() {
        let playlist = "\
            # RAM playlist comment\n\
            \n\
            rtsp://helix.example.com/audio1.rm?start=55&end=1:25\n\
            http://example.com/media/video1.rm?start=10&end=0:45&title=Intro%20Vid&author=RealNetworks&copyright=2001\n\
            sub/song1.rm?clipinfo=\"title=Track%20One|artist name=Band|year=2024\"\n\
        ";

        let items = read_dir(Some("http://example.com/lists/mix.ram"), playlist).unwrap();
        assert_eq!(items.len(), 3);

        // rtsp MRL ignores `start`, keeps `end`.
        assert_eq!(items[0].mrl, "rtsp://helix.example.com/audio1.rm");
        assert_eq!(items[0].start_time_sec, None);
        assert_eq!(items[0].stop_time_sec, Some(85));
        assert_eq!(items[0].options, vec![":stop-time=85"]);
        assert_eq!(items[0].stop_tick(), vlc_tick_from_sec(85));

        // http MRL keeps both `start` and `end` and metadata.
        assert_eq!(items[1].mrl, "http://example.com/media/video1.rm");
        assert_eq!(items[1].start_time_sec, Some(10));
        assert_eq!(items[1].stop_time_sec, Some(45));
        assert_eq!(
            items[1].options,
            vec![":start-time=10", ":stop-time=45"]
        );
        assert_eq!(items[1].meta.get("Title"), Some("Intro Vid"));
        assert_eq!(items[1].meta.get("Publisher"), Some("RealNetworks"));
        assert_eq!(items[1].meta.get("Copyright"), Some("2001"));

        // Relative path resolved against base URL + clipinfo populated.
        assert_eq!(items[2].mrl, "http://example.com/lists/sub/song1.rm");
        assert_eq!(items[2].meta.get("Title"), Some("Track One"));
        assert_eq!(items[2].meta.get("Artist"), Some("Band"));
        assert_eq!(items[2].meta.get("Date"), Some("2024"));
    }
}
