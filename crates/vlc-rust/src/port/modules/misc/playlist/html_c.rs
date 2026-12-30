//! Pure-Rust port of `videolan/vlc` `modules/misc/playlist/html.c`
//! (HTML playlist export module).
//!
//! Upstream copyright & provenance:
//! - File: `modules/misc/playlist/html.c`
//! - Copyright (C) 2008-2009 the VideoLAN team
//! - Authors: Rémi Duraffort <ivoire@videolan.org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::io::Write;

use crate::prelude::*;

/// Static XHTML 1.1 document header emitted before playlist `<li>` entries.
pub const HTML_HEADER: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"utf-8\" ?>\n",
    "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.1//EN\" \"http://www.w3.org/TR/xhtml11/DTD/xhtml11.dtd\">\n",
    "<html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"en\">\n",
    "<head>\n",
    "  <meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\" />\n",
    "  <meta name=\"Generator\" content=\"VLC media player\" />\n",
    "  <meta name=\"Author\" content=\"VLC, http://www.videolan.org/vlc/\" />\n",
    "  <title>VLC generated playlist</title>\n",
    "  <style type=\"text/css\">\n",
    "    body {\n",
    "      background-color: #E4F3FF;\n",
    "      font-family: sans-serif, Helvetica, Arial;\n",
    "      font-size: 13px;\n",
    "    }\n",
    "    h1 {\n",
    "      color: #2D58AE;\n",
    "      font-size: 25px;\n",
    "    }\n",
    "    hr {\n",
    "      color: #555555;\n",
    "    }\n",
    "  </style>\n",
    "</head>\n\n",
    "<body>\n",
    "  <h1>Playlist</h1>\n",
    "  <hr />\n",
    "  <ol>\n",
);

/// Static XHTML 1.1 document footer emitted after playlist `<li>` entries.
pub const HTML_FOOTER: &str = concat!(
    "  </ol>\n",
    "  <hr />\n",
    "</body>\n",
    "</html>",
);

/// Media item metadata consumed by the HTML playlist exporter (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HtmlInputItem {
    name: Option<String>,
    artist: Option<String>,
    duration: VlcTick,
}

impl HtmlInputItem {
    /// Creates an input item with an optional display name.
    pub fn new(name: Option<impl Into<String>>) -> Self {
        Self {
            name: name.map(Into::into),
            artist: None,
            duration: VLC_TICK_INVALID,
        }
    }

    /// Sets the artist metadata string (`input_item_GetArtist`).
    pub fn with_artist(mut self, artist: Option<impl Into<String>>) -> Self {
        self.artist = artist.map(Into::into);
        self
    }

    /// Sets the media duration in VLC ticks (`input_item_GetDuration`).
    pub const fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Returns the item name (`input_item_GetName`).
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the item artist (`input_item_GetArtist`).
    pub fn artist(&self) -> Option<&str> {
        self.artist.as_deref()
    }

    /// Returns the item duration (`input_item_GetDuration`).
    pub const fn duration(&self) -> VlcTick {
        self.duration
    }
}

/// Entry within a playlist view (`vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlPlaylistItem {
    media: HtmlInputItem,
}

impl HtmlPlaylistItem {
    /// Wraps an [`HtmlInputItem`] in a playlist item.
    pub fn new(media: HtmlInputItem) -> Self {
        Self { media }
    }

    /// Returns the underlying media item (`vlc_playlist_item_GetMedia`).
    pub const fn media(&self) -> &HtmlInputItem {
        &self.media
    }
}

impl From<HtmlInputItem> for HtmlPlaylistItem {
    fn from(media: HtmlInputItem) -> Self {
        Self::new(media)
    }
}

/// Read-only view of playlist items (`struct vlc_playlist_view`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HtmlPlaylistView {
    items: Vec<HtmlPlaylistItem>,
}

impl HtmlPlaylistView {
    /// Creates an empty playlist view.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a playlist view from a vector of playlist items.
    pub fn from_items(items: Vec<HtmlPlaylistItem>) -> Self {
        Self { items }
    }

    /// Appends a playlist item to the view.
    pub fn push(&mut self, item: HtmlPlaylistItem) {
        self.items.push(item);
    }

    /// Returns the number of items in the view (`vlc_playlist_view_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Returns the item at `index` (`vlc_playlist_view_Get`).
    pub fn get(&self, index: usize) -> Option<&HtmlPlaylistItem> {
        self.items.get(index)
    }
}

impl From<Vec<HtmlPlaylistItem>> for HtmlPlaylistView {
    fn from(items: Vec<HtmlPlaylistItem>) -> Self {
        Self::from_items(items)
    }
}

/// Playlist export context (`struct vlc_playlist_export`).
pub struct VlcPlaylistExport<'a, W: Write> {
    pub base_url: Option<String>,
    pub file: &'a mut W,
    pub playlist_view: &'a HtmlPlaylistView,
}

impl<'a, W: Write> VlcPlaylistExport<'a, W> {
    /// Constructs a new export context targeting `file` for `playlist_view`.
    pub fn new(file: &'a mut W, playlist_view: &'a HtmlPlaylistView) -> Self {
        Self {
            base_url: None,
            file,
            playlist_view,
        }
    }

    /// Attaches an optional base URL to the export context.
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }
}

/// Encodes XML character data (`vlc_xml_encode`).
///
/// Substitutes `"`, `&`, `'`, `<`, `>`, strips disallowed C0 control codes
/// (preserving `\t`, `\n`, `\r`), and encodes C1 control codes (`U+0080..=U+009F`,
/// except `U+0085` NEL) as decimal numeric character references.
pub fn vlc_xml_encode(input: &str) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let cp = ch as u32;
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' | '\r' => out.push(ch),
            _ if cp < 32 => {
                // C0 control characters other than HT, LF, CR are omitted in XML.
            }
            _ if (128..160).contains(&cp) && cp != 133 => {
                let _ = write!(out, "&#{cp};");
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Iterates over the playlist view and emits `<li>` items (`DoExport`).
fn do_export<W: Write>(export: &mut VlcPlaylistExport<'_, W>) -> VlcResult<()> {
    let count = export.playlist_view.count();
    for i in 0..count {
        let Some(item) = export.playlist_view.get(i) else {
            continue;
        };
        let media = item.media();

        let Some(raw_name) = media.name() else {
            continue;
        };
        let name = vlc_xml_encode(raw_name);

        let artist = media.artist().map(vlc_xml_encode);

        let duration_secs = sec_from_vlc_tick(media.duration());
        let min = duration_secs / 60;
        let sec = duration_secs - min * 60;

        match artist {
            Some(ref artist) if !artist.is_empty() => {
                writeln!(
                    export.file,
                    "    <li>{artist} - {name} ({min:02}:{sec:02})</li>"
                )
                .map_err(|e| VlcError::Io(e.to_string()))?;
            }
            _ => {
                writeln!(export.file, "    <li>{name} ({min:2}:{sec:2})</li>")
                    .map_err(|e| VlcError::Io(e.to_string()))?;
            }
        }
    }
    Ok(())
}

/// Exports the playlist as an XHTML 1.1 document (`Export_HTML`).
pub fn export_html<W: Write>(export: &mut VlcPlaylistExport<'_, W>) -> VlcResult<()> {
    export
        .file
        .write_all(HTML_HEADER.as_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))?;

    do_export(export)?;

    export
        .file
        .write_all(HTML_FOOTER.as_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))?;

    Ok(())
}

/// Convenience wrapper that exports `playlist_view` into a UTF-8 `String`.
pub fn export_html_to_string(playlist_view: &HtmlPlaylistView) -> VlcResult<String> {
    let mut buf = Vec::new();
    let mut ctx = VlcPlaylistExport::new(&mut buf, playlist_view);
    export_html(&mut ctx)?;
    String::from_utf8(buf).map_err(|e| VlcError::Generic(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_encode_escapes_special_and_control_chars() {
        let raw = "A & B <\"C\" 'D'>\x01\t\u{0080}\u{0085}";
        let encoded = vlc_xml_encode(raw);
        assert_eq!(
            encoded,
            "A &amp; B &lt;&quot;C&quot; &#39;D&#39;&gt;\t&#128;\u{0085}"
        );
    }

    #[test]
    fn export_empty_playlist_emits_valid_xhtml_shell() {
        let view = HtmlPlaylistView::new();
        let html = export_html_to_string(&view).expect("export should succeed");
        assert!(html.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\" ?>\n"));
        assert!(html.contains("  <ol>\n  </ol>\n"));
        assert!(html.ends_with("</body>\n</html>"));
    }

    #[test]
    fn export_formats_artist_and_nameless_items_faithfully() {
        let mut view = HtmlPlaylistView::new();
        view.push(
            HtmlInputItem::new(Some("Track <One>"))
                .with_artist(Some("Artist & Co"))
                .with_duration(vlc_tick_from_sec(185))
                .into(),
        );
        view.push(
            HtmlInputItem::new(Some("Instrumental"))
                .with_duration(vlc_tick_from_sec(65))
                .into(),
        );
        view.push(
            HtmlInputItem::new(Some("Empty Artist"))
                .with_artist(Some(""))
                .with_duration(VLC_TICK_INVALID)
                .into(),
        );
        view.push(
            HtmlInputItem::new(None::<&str>)
                .with_artist(Some("Skipped"))
                .with_duration(vlc_tick_from_sec(10))
                .into(),
        );

        let html = export_html_to_string(&view).expect("export should succeed");
        assert!(html.contains("    <li>Artist &amp; Co - Track &lt;One&gt; (03:05)</li>\n"));
        assert!(html.contains("    <li>Instrumental ( 1: 5)</li>\n"));
        assert!(html.contains("    <li>Empty Artist ( 0: 0)</li>\n"));
        assert!(!html.contains("Skipped"));
    }

    #[test]
    fn export_propagates_io_errors() {
        struct FailingWriter;
        impl Write for FailingWriter {
            fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "pipe closed",
                ))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let view = HtmlPlaylistView::new();
        let mut writer = FailingWriter;
        let mut ctx = VlcPlaylistExport::new(&mut writer, &view);
        let err = export_html(&mut ctx).unwrap_err();
        assert!(matches!(err, VlcError::Io(ref msg) if msg.contains("pipe closed")));
    }
}
