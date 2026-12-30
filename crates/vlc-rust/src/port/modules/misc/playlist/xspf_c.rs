//! Pure-Rust port of `videolan/vlc` `modules/misc/playlist/xspf.c`
//! (XSPF playlist export functions).
//!
//! Upstream provenance:
//! - File: `modules/misc/playlist/xspf.c`
//! - Copyright (C) 2006-2009 the VideoLAN team
//! - Authors: Daniel Stränger, Yoann Peronneau
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   LGPL-2.1-or-later core helpers (`vlc_xml_encode`, `vlc_playlist_export.h`).

use std::fmt::Write as _;
use std::io::Write;

use crate::prelude::*;

/// Standard XML declaration emitted at the start of an XSPF playlist.
pub const XSPF_XML_DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

/// Default XSPF XML namespace (`xmlns`).
pub const XSPF_PLAYLIST_NS: &str = "http://xspf.org/ns/0/";

/// VLC playlist extension XML namespace (`xmlns:vlc`).
pub const XSPF_VLC_NS: &str = "http://www.videolan.org/vlc/playlist/ns/0/";

/// VLC playlist extension application URI attribute.
pub const XSPF_EXTENSION_APPLICATION: &str = "http://www.videolan.org/vlc/playlist/0";

/// XSPF specification version emitted on `<playlist>`.
pub const XSPF_VERSION: &str = "1";

/// Metadata key for track artist (`input_item_GetArtist`).
pub const META_ARTIST: &str = "artist";
/// Metadata key for track album (`input_item_GetAlbum`).
pub const META_ALBUM: &str = "album";
/// Metadata key for track number (`input_item_GetTrackNum`).
pub const META_TRACK_NUMBER: &str = "track_number";
/// Metadata key for track description (`input_item_GetDescription`).
pub const META_DESCRIPTION: &str = "description";
/// Metadata key for informational URL (`input_item_GetURL`).
pub const META_URL: &str = "url";
/// Metadata key for artwork URL (`input_item_GetArtURL`).
pub const META_ARTWORK_URL: &str = "artwork_url";

/// Port of `input_item_t` fields consumed by `xspf.c`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XspfInputItem {
    pub uri: Option<String>,
    pub title: Option<String>,
    pub meta: Option<VlcMeta>,
    pub duration: VlcTick,
    pub options: Vec<String>,
}

impl XspfInputItem {
    /// Creates a new input item with the given URI.
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: Some(uri.into()),
            title: None,
            meta: None,
            duration: VLC_TICK_INVALID,
            options: Vec::new(),
        }
    }

    /// Sets the item title.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Attaches a metadata map (`p_meta`).
    pub fn with_meta(mut self, meta: VlcMeta) -> Self {
        self.meta = Some(meta);
        self
    }

    /// Sets the duration in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Appends an input option string (with or without a leading `':'`).
    pub fn with_option(mut self, option: impl Into<String>) -> Self {
        self.options.push(option.into());
        self
    }
}

/// Port of `vlc_playlist_item_t` for XSPF export (`vlc_playlist_item_GetMedia`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XspfPlaylistItem {
    media: XspfInputItem,
}

impl XspfPlaylistItem {
    /// Wraps an `XspfInputItem` as a playlist item.
    pub fn new(media: XspfInputItem) -> Self {
        Self { media }
    }

    /// Returns a reference to the underlying media item (`vlc_playlist_item_GetMedia`).
    pub fn media(&self) -> &XspfInputItem {
        &self.media
    }
}

/// Read-only view of a playlist (`struct vlc_playlist_view`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XspfPlaylistView {
    items: Vec<XspfPlaylistItem>,
}

impl XspfPlaylistView {
    /// Creates a playlist view from a list of playlist items.
    pub fn new(items: Vec<XspfPlaylistItem>) -> Self {
        Self { items }
    }

    /// Creates a playlist view directly from input items.
    pub fn from_input_items(items: impl IntoIterator<Item = XspfInputItem>) -> Self {
        Self {
            items: items.into_iter().map(XspfPlaylistItem::new).collect(),
        }
    }

    /// Returns the number of items in the view (`vlc_playlist_view_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Returns the item at `index` (`vlc_playlist_view_Get`).
    pub fn get(&self, index: usize) -> Option<&XspfPlaylistItem> {
        self.items.get(index)
    }
}

/// Export context passed to `xspf_export_playlist` (`struct vlc_playlist_export`).
#[derive(Debug)]
pub struct XspfPlaylistExport<'a, W: Write> {
    pub base_url: Option<String>,
    pub writer: W,
    pub playlist_view: &'a XspfPlaylistView,
}

impl<'a, W: Write> XspfPlaylistExport<'a, W> {
    /// Creates a new XSPF export context targeting `writer`.
    pub fn new(writer: W, playlist_view: &'a XspfPlaylistView) -> Self {
        Self {
            base_url: None,
            writer,
            playlist_view,
        }
    }
}

/// Encodes XML entities and strips/escapes disallowed control characters.
///
/// Mirrors `vlc_xml_encode` in `src/text/strings.c`:
/// - `"` -> `&quot;`, `&` -> `&amp;`, `'` -> `&#39;`, `<` -> `&lt;`, `>` -> `&gt;`
/// - Preserves U+0009 (TAB), U+000A (LF), U+000D (CR), and U+0085 (NEL)
/// - Drops other C0 control characters (`< 32`)
/// - Escapes C1 control characters (`128..160`, excluding 133) as `&#<cp>;`
pub fn vlc_xml_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let cp = ch as u32;
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' | '\r' | '\u{0085}' => out.push(ch),
            _ if cp < 32 => {}
            _ if (128..160).contains(&cp) => {
                let _ = write!(out, "&#{cp};");
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Minimal `atoi`-compatible integer parser matching `xspf.c`'s trackNum handling.
fn parse_c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let mut chars = trimmed.chars().peekable();
    let mut negative = false;
    if let Some(&sign) = chars.peek() {
        if sign == '+' || sign == '-' {
            negative = sign == '-';
            chars.next();
        }
    }
    let mut value: i64 = 0;
    for ch in chars {
        if let Some(d) = ch.to_digit(10) {
            value = value.saturating_mul(10).saturating_add(i64::from(d));
            if value > i64::from(i32::MAX) + 1 {
                break;
            }
        } else {
            break;
        }
    }
    if negative {
        (-value).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    } else {
        value.min(i64::from(i32::MAX)) as i32
    }
}

fn write_io<W: Write>(writer: &mut W, args: std::fmt::Arguments<'_>) -> VlcResult<()> {
    writer
        .write_fmt(args)
        .map_err(|e| VlcError::Io(e.to_string()))
}

fn encode_optional(val: Option<&str>) -> Option<String> {
    val.map(vlc_xml_encode)
}

/// Exports one playlist item as an XSPF `<track>` element (`xspf_export_item`).
pub fn xspf_export_item<W: Write>(
    item: &XspfInputItem,
    writer: &mut W,
    id: u64,
) -> VlcResult<()> {
    write_io(writer, format_args!("\t\t<track>\n"))?;

    // -> the location
    let encoded_uri = encode_optional(item.uri.as_deref());
    if let Some(ref uri) = encoded_uri {
        if !uri.is_empty() {
            write_io(writer, format_args!("\t\t\t<location>{uri}</location>\n"))?;
        }
    }

    // -> the name/title (only if different from uri)
    if let Some(encoded_title) = encode_optional(item.title.as_deref()) {
        if encoded_uri.as_deref() != Some(encoded_title.as_str()) {
            write_io(
                writer,
                format_args!("\t\t\t<title>{encoded_title}</title>\n"),
            )?;
        }
    }

    if let Some(ref meta) = item.meta {
        // -> the artist/creator
        if let Some(artist) = encode_optional(meta.get(META_ARTIST)) {
            if !artist.is_empty() {
                write_io(writer, format_args!("\t\t\t<creator>{artist}</creator>\n"))?;
            }
        }

        // -> the album
        if let Some(album) = encode_optional(meta.get(META_ALBUM)) {
            if !album.is_empty() {
                write_io(writer, format_args!("\t\t\t<album>{album}</album>\n"))?;
            }
        }

        // -> the track number
        if let Some(track_num) = encode_optional(meta.get(META_TRACK_NUMBER)) {
            let parsed = parse_c_atoi(&track_num);
            if parsed > 0 {
                write_io(
                    writer,
                    format_args!("\t\t\t<trackNum>{parsed}</trackNum>\n"),
                )?;
            }
        }

        // -> the description
        if let Some(desc) = encode_optional(meta.get(META_DESCRIPTION)) {
            if !desc.is_empty() {
                write_io(
                    writer,
                    format_args!("\t\t\t<annotation>{desc}</annotation>\n"),
                )?;
            }
        }

        if let Some(url) = encode_optional(meta.get(META_URL)) {
            if !url.is_empty() {
                write_io(writer, format_args!("\t\t\t<info>{url}</info>\n"))?;
            }
        }

        if let Some(art_url) = encode_optional(meta.get(META_ARTWORK_URL)) {
            if !art_url.is_empty() {
                write_io(writer, format_args!("\t\t\t<image>{art_url}</image>\n"))?;
            }
        }
    }

    // -> the duration
    if item.duration > 0 {
        let duration_ms = ms_from_vlc_tick(item.duration) as u64;
        write_io(
            writer,
            format_args!("\t\t\t<duration>{duration_ms}</duration>\n"),
        )?;
    }

    // export the internal id and the input's options (bookmarks, ...) in <extension>
    write_io(
        writer,
        format_args!("\t\t\t<extension application=\"{XSPF_EXTENSION_APPLICATION}\">\n"),
    )?;

    // print the id
    write_io(writer, format_args!("\t\t\t\t<vlc:id>{id}</vlc:id>\n"))?;

    for opt in &item.options {
        let trimmed = opt.strip_prefix(':').unwrap_or(opt.as_str());
        let encoded_opt = vlc_xml_encode(trimmed);
        write_io(
            writer,
            format_args!("\t\t\t\t<vlc:option>{encoded_opt}</vlc:option>\n"),
        )?;
    }

    write_io(writer, format_args!("\t\t\t</extension>\n"))?;
    write_io(writer, format_args!("\t\t</track>\n"))?;
    Ok(())
}

/// Writes the XSPF XML header, exports each track via [`xspf_export_item`],
/// and closes the root `<playlist>` element (`xspf_export_playlist`).
pub fn xspf_export_playlist<W: Write>(export: &mut XspfPlaylistExport<'_, W>) -> VlcResult<()> {
    write_io(&mut export.writer, format_args!("{XSPF_XML_DECLARATION}"))?;
    write_io(
        &mut export.writer,
        format_args!(
            "<playlist xmlns=\"{XSPF_PLAYLIST_NS}\" xmlns:vlc=\"{XSPF_VLC_NS}\" version=\"{XSPF_VERSION}\">\n"
        ),
    )?;
    write_io(&mut export.writer, format_args!("\t<trackList>\n"))?;

    let count = export.playlist_view.count();
    for i in 0..count {
        if let Some(item) = export.playlist_view.get(i) {
            xspf_export_item(item.media(), &mut export.writer, i as u64)?;
        }
    }

    write_io(&mut export.writer, format_args!("\t</trackList>\n"))?;
    write_io(&mut export.writer, format_args!("</playlist>\n"))?;
    Ok(())
}

/// Convenience helper that exports a playlist view directly into an XSPF `String`.
pub fn xspf_export_to_string(view: &XspfPlaylistView) -> VlcResult<String> {
    let mut buf = Vec::new();
    let mut export = XspfPlaylistExport::new(&mut buf, view);
    xspf_export_playlist(&mut export)?;
    String::from_utf8(buf).map_err(|e| VlcError::Generic(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_encode_escapes_entities_and_control_chars() {
        let input = "A & B <\"tag\" '1'>\x01\t\n\u{0080}\u{0085}";
        let encoded = vlc_xml_encode(input);
        assert_eq!(
            encoded,
            "A &amp; B &lt;&quot;tag&quot; &#39;1&#39;&gt;\t\n&#128;\u{0085}"
        );
    }

    #[test]
    fn export_empty_playlist_emits_valid_xspf_wrapper() {
        let view = XspfPlaylistView::default();
        let xml = xspf_export_to_string(&view).expect("export empty playlist");
        assert_eq!(
            xml,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <playlist xmlns=\"http://xspf.org/ns/0/\" xmlns:vlc=\"http://www.videolan.org/vlc/playlist/ns/0/\" version=\"1\">\n\
             \t<trackList>\n\
             \t</trackList>\n\
             </playlist>\n"
        );
    }

    #[test]
    fn export_item_with_meta_duration_and_options() {
        let mut meta = VlcMeta::new();
        meta.set(META_ARTIST, "Artist & Co");
        meta.set(META_ALBUM, "Album <1>");
        meta.set(META_TRACK_NUMBER, "04/12");
        meta.set(META_DESCRIPTION, "Live \"session\"");
        meta.set(META_URL, "https://example.com/?a=1&b=2");
        meta.set(META_ARTWORK_URL, "file:///cover.jpg");

        let item = XspfInputItem::new("file:///music/song.flac")
            .with_title("Song 'One'")
            .with_meta(meta)
            .with_duration(vlc_tick_from_ms(125_500))
            .with_option(":start-time=10")
            .with_option("no-video");

        let view = XspfPlaylistView::from_input_items([item]);
        let xml = xspf_export_to_string(&view).expect("export single item");

        assert!(xml.contains("\t\t\t<location>file:///music/song.flac</location>\n"));
        assert!(xml.contains("\t\t\t<title>Song &#39;One&#39;</title>\n"));
        assert!(xml.contains("\t\t\t<creator>Artist &amp; Co</creator>\n"));
        assert!(xml.contains("\t\t\t<album>Album &lt;1&gt;</album>\n"));
        assert!(xml.contains("\t\t\t<trackNum>4</trackNum>\n"));
        assert!(xml.contains("\t\t\t<annotation>Live &quot;session&quot;</annotation>\n"));
        assert!(xml.contains("\t\t\t<info>https://example.com/?a=1&amp;b=2</info>\n"));
        assert!(xml.contains("\t\t\t<image>file:///cover.jpg</image>\n"));
        assert!(xml.contains("\t\t\t<duration>125500</duration>\n"));
        assert!(xml.contains("\t\t\t\t<vlc:id>0</vlc:id>\n"));
        assert!(xml.contains("\t\t\t\t<vlc:option>start-time=10</vlc:option>\n"));
        assert!(xml.contains("\t\t\t\t<vlc:option>no-video</vlc:option>\n"));
    }

    #[test]
    fn export_item_omits_title_when_identical_to_uri_and_skips_nonpositive_tracknum() {
        let mut meta = VlcMeta::new();
        meta.set(META_TRACK_NUMBER, "0");

        let item = XspfInputItem::new("https://example.com/stream.m3u8")
            .with_title("https://example.com/stream.m3u8")
            .with_meta(meta);

        let view = XspfPlaylistView::from_input_items([item]);
        let xml = xspf_export_to_string(&view).expect("export stream item");

        assert!(xml.contains("<location>https://example.com/stream.m3u8</location>"));
        assert!(!xml.contains("<title>"));
        assert!(!xml.contains("<trackNum>"));
        assert!(!xml.contains("<duration>"));
    }
}
