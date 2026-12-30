//! Pure-Rust port of `videolan/vlc` `modules/misc/playlist/m3u.c` (M3U / M3U8 playlist export).
//!
//! Upstream provenance:
//! - File: `modules/misc/playlist/m3u.c`
//! - Copyright (C) 2004-2009 the VideoLAN team
//! - Author: Clément Stenac <zorglub@videolan.org>
//! - License: GPL-2.0-or-later

use std::io::Write;

use crate::prelude::*;

/// Standard extended M3U header line written at the start of every exported playlist.
pub const M3U_HEADER: &str = "#EXTM3U\n";

/// Playlist export format variant corresponding to `Export_M3U` vs `Export_M3U8`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum M3uFormat {
    /// Legacy M3U export (`Export_M3U`), routing `#EXTINF` / `#EXTVLCOPT` through the
    /// locale/UTF-8 formatter hook (`utf8_fprintf` in upstream C).
    M3u,
    /// UTF-8 M3U8 export (`Export_M3U8`), writing all lines directly as UTF-8.
    M3u8,
}

/// Representation of a VLC `input_item_t` containing the fields inspected by `m3u.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M3uMediaItem {
    /// Media URI (`input_item_GetURI`).
    pub uri: String,
    /// Display name (`input_item_GetName`).
    pub name: Option<String>,
    /// Artist metadata (`input_item_GetArtist`); falls back to `meta` `"artist"`/`"Artist"`.
    pub artist: Option<String>,
    /// Media duration in VLC ticks (`input_item_GetDuration`).
    pub duration: VlcTick,
    /// Per-item VLC options (`media->ppsz_options`).
    pub options: Vec<String>,
    /// Additional metadata fields (`vlc_meta_t`).
    pub meta: VlcMeta,
}

impl M3uMediaItem {
    /// Creates a new media item with the given URI and empty metadata/options.
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: None,
            artist: None,
            duration: VLC_TICK_INVALID,
            options: Vec::new(),
            meta: VlcMeta::new(),
        }
    }

    /// Sets the item's display name.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Sets the item's artist string.
    pub fn with_artist(mut self, artist: impl Into<String>) -> Self {
        self.artist = Some(artist.into());
        self
    }

    /// Sets the item's duration in `VlcTick` units.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Appends a single VLC option string (e.g. `":start-time=10"` or `"no-video"`).
    pub fn with_option(mut self, option: impl Into<String>) -> Self {
        self.options.push(option.into());
        self
    }

    /// Appends multiple VLC option strings.
    pub fn with_options<I, S>(mut self, options: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.options.extend(options.into_iter().map(Into::into));
        self
    }

    /// Returns the item's URI (`input_item_GetURI`).
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Returns the item's display name (`input_item_GetName`).
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the item's artist (`input_item_GetArtist`), checking `self.artist` first and
    /// falling back to `meta` keys `"artist"` or `"Artist"`.
    pub fn artist(&self) -> Option<&str> {
        self.artist
            .as_deref()
            .or_else(|| self.meta.get("artist"))
            .or_else(|| self.meta.get("Artist"))
    }

    /// Returns the item's duration (`input_item_GetDuration`).
    pub fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Returns the item's option list.
    pub fn options(&self) -> &[String] {
        &self.options
    }
}

/// Representation of `struct vlc_playlist_export` for M3U/M3U8 export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M3uPlaylistExport<'a> {
    /// Optional base URL of the exported playlist file (`p_export->base_url`).
    pub base_url: Option<&'a str>,
    /// Playlist items in view order (`p_export->playlist_view`).
    pub items: &'a [M3uMediaItem],
}

impl<'a> M3uPlaylistExport<'a> {
    /// Creates an export request without a base URL.
    pub fn new(items: &'a [M3uMediaItem]) -> Self {
        Self {
            base_url: None,
            items,
        }
    }

    /// Sets the base URL used to compute relative item URIs.
    pub fn with_base_url(mut self, base_url: &'a str) -> Self {
        self.base_url = Some(base_url);
        self
    }
}

/// Computes the directory prefix from `base_url` up to and including its last `'/'`.
///
/// Mirrors the `strrchr(p_export->base_url, '/')` logic in `DoExport`. Returns
/// `Err(VlcError::InvalidArg)` if `base_url` is `Some` and contains no `'/'`.
pub fn compute_base_prefix(base_url: Option<&str>) -> VlcResult<Option<&str>> {
    match base_url {
        None => Ok(None),
        Some(base) => match base.rfind('/') {
            Some(slash_idx) => Ok(Some(&base[..=slash_idx])),
            None => Err(VlcError::InvalidArg(
                "base_url must contain '/' to derive directory prefix".to_string(),
            )),
        },
    }
}

/// Resolves an item URI to a relative path when it shares `base_prefix` (same directory or
/// subdirectory), otherwise returns the full `uri`.
pub fn relative_or_absolute_uri<'a>(uri: &'a str, base_prefix: Option<&str>) -> &'a str {
    match base_prefix {
        Some(prefix) => uri.strip_prefix(prefix).unwrap_or(uri),
        None => uri,
    }
}

/// Formats a single `#EXTVLCOPT:` line, stripping at most one leading `':'` character,
/// matching `media->ppsz_options[j][0] == ':' ? ... + 1 : ...`.
pub fn format_extvlcopt(option: &str) -> String {
    let trimmed = option.strip_prefix(':').unwrap_or(option);
    format!("#EXTVLCOPT:{trimmed}\n")
}

/// Core M3U export routine mirroring `DoExport(p_export, pf_fprintf)`.
///
/// Writes `#EXTM3U\n` and each item's URI directly to `writer` (matching `fputs`/`fprintf`),
/// while routing `#EXTINF` and `#EXTVLCOPT` lines through `meta_writer` (matching `pf_fprintf`).
pub fn do_export<W, F>(
    export: &M3uPlaylistExport<'_>,
    writer: &mut W,
    mut meta_writer: F,
) -> VlcResult<()>
where
    W: Write + ?Sized,
    F: FnMut(&mut W, &str) -> VlcResult<()>,
{
    let base_prefix = compute_base_prefix(export.base_url)?;

    writer
        .write_all(M3U_HEADER.as_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))?;

    for item in export.items {
        let uri = item.uri();

        if let Some(name) = item.name() {
            if name != uri {
                let duration_secs = sec_from_vlc_tick(item.duration()) as u64;
                let extinf = match item.artist() {
                    Some(artist) if !artist.is_empty() => {
                        format!("#EXTINF:{duration_secs},{artist} - {name}\n")
                    }
                    _ => format!("#EXTINF:{duration_secs},{name}\n"),
                };
                meta_writer(writer, &extinf)?;
            }
        }

        for opt in item.options() {
            let line = format_extvlcopt(opt);
            meta_writer(writer, &line)?;
        }

        let out_uri = relative_or_absolute_uri(uri, base_prefix);
        writeln!(writer, "{out_uri}").map_err(|e| VlcError::Io(e.to_string()))?;
    }

    Ok(())
}

fn write_utf8_line<W: Write + ?Sized>(writer: &mut W, line: &str) -> VlcResult<()> {
    writer
        .write_all(line.as_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))
}

/// Exports a playlist in M3U format, mirroring `Export_M3U`.
///
/// Note: upstream C uses `utf8_fprintf` to transcode metadata lines on non-UTF-8 locales;
/// in pure Rust all strings are UTF-8, so UTF-8 bytes are written directly. Use [`do_export`]
/// if a custom byte-encoding formatter is needed.
pub fn Export_M3U<W: Write + ?Sized>(
    export: &M3uPlaylistExport<'_>,
    writer: &mut W,
) -> VlcResult<()> {
    do_export(export, writer, write_utf8_line)
}

/// Exports a playlist in UTF-8 M3U8 format, mirroring `Export_M3U8`.
pub fn Export_M3U8<W: Write + ?Sized>(
    export: &M3uPlaylistExport<'_>,
    writer: &mut W,
) -> VlcResult<()> {
    do_export(export, writer, write_utf8_line)
}

/// Exports a playlist using the selected [`M3uFormat`].
pub fn export_playlist<W: Write + ?Sized>(
    export: &M3uPlaylistExport<'_>,
    writer: &mut W,
    format: M3uFormat,
) -> VlcResult<()> {
    match format {
        M3uFormat::M3u => Export_M3U(export, writer),
        M3uFormat::M3u8 => Export_M3U8(export, writer),
    }
}

/// Convenience helper returning the exported M3U playlist as a UTF-8 `String`.
pub fn export_m3u_to_string(export: &M3uPlaylistExport<'_>) -> VlcResult<String> {
    let mut buf = Vec::new();
    Export_M3U(export, &mut buf)?;
    String::from_utf8(buf).map_err(|e| VlcError::Io(e.to_string()))
}

/// Convenience helper returning the exported M3U8 playlist as a UTF-8 `String`.
pub fn export_m3u8_to_string(export: &M3uPlaylistExport<'_>) -> VlcResult<String> {
    let mut buf = Vec::new();
    Export_M3U8(export, &mut buf)?;
    String::from_utf8(buf).map_err(|e| VlcError::Io(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_m3u8_with_extinf_options_and_relative_uris() {
        let items = [
            M3uMediaItem::new("file:///music/rock/track01.flac")
                .with_name("Track One")
                .with_artist("The Band")
                .with_duration(vlc_tick_from_sec(215))
                .with_options([":start-time=5", "no-video", "::keep-second-colon"]),
            M3uMediaItem::new("file:///music/jazz/track02.mp3")
                .with_name("Track Two")
                .with_artist("")
                .with_duration(vlc_tick_from_sec(180)),
            M3uMediaItem::new("https://example.org/stream.ogg")
                .with_name("https://example.org/stream.ogg")
                .with_artist("Ignored When Name Equals URI")
                .with_duration(vlc_tick_from_sec(60)),
        ];

        let export = M3uPlaylistExport::new(&items)
            .with_base_url("file:///music/playlist.m3u8");
        let output = export_m3u8_to_string(&export).expect("m3u8 export succeeds");

        let expected = "\
#EXTM3U\n\
#EXTINF:215,The Band - Track One\n\
#EXTVLCOPT:start-time=5\n\
#EXTVLCOPT:no-video\n\
#EXTVLCOPT::keep-second-colon\n\
rock/track01.flac\n\
#EXTINF:180,Track Two\n\
jazz/track02.mp3\n\
https://example.org/stream.ogg\n";
        assert_eq!(output, expected);
    }

    #[test]
    fn do_export_separates_meta_writer_from_raw_header_and_uri() {
        let items = [M3uMediaItem::new("file:///media/clip.mkv")
            .with_name("Clip")
            .with_duration(vlc_tick_from_sec(10))
            .with_option(":rate=1.5")];
        let export = M3uPlaylistExport::new(&items);

        let mut raw_buf = Vec::new();
        let mut meta_lines = Vec::new();
        do_export(&export, &mut raw_buf, |w, line| {
            meta_lines.push(line.to_string());
            w.write_all(b"[META]").map_err(|e| VlcError::Io(e.to_string()))
        })
        .expect("do_export succeeds");

        assert_eq!(
            meta_lines,
            vec!["#EXTINF:10,Clip\n", "#EXTVLCOPT:rate=1.5\n"]
        );
        assert_eq!(
            String::from_utf8(raw_buf).unwrap(),
            "#EXTM3U\n[META][META]file:///media/clip.mkv\n"
        );
    }

    #[test]
    fn empty_playlist_and_invalid_base_url_handling() {
        let empty = M3uPlaylistExport::new(&[]);
        assert_eq!(export_m3u_to_string(&empty).unwrap(), "#EXTM3U\n");

        let bad_export = M3uPlaylistExport::new(&[]).with_base_url("playlist.m3u");
        let mut out = Vec::new();
        let err = export_playlist(&bad_export, &mut out, M3uFormat::M3u8).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn meta_artist_fallback_and_tick_truncation() {
        let mut item = M3uMediaItem::new("file:///a.wav")
            .with_name("Song")
            .with_duration(vlc_tick_from_sec(42) + vlc_tick_from_ms(999));
        item.meta.set("artist", "Meta Artist");

        let items = [item];
        let export = M3uPlaylistExport::new(&items);
        let out = export_m3u_to_string(&export).unwrap();
        assert_eq!(
            out,
            "#EXTM3U\n#EXTINF:42,Meta Artist - Song\nfile:///a.wav\n"
        );
    }
}
