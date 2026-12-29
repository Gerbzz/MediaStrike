//! Pure-Rust port of `videolan/vlc` `include/vlc_playlist_export.h`.
//!
//! Upstream file: `include/vlc_playlist_export.h`
//! Copyright (C) 2019 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), as published by the Free Software Foundation.
//!
//! This module defines the read-only playlist view and export context passed
//! to VLC playlist export modules (`"playlist export"` capability).

use std::fmt;
use std::io::Write;

use crate::prelude::*;

/// Capability name used by VLC playlist export modules (`"playlist export"`).
pub const VLC_PLAYLIST_EXPORT_CAPABILITY: &str = "playlist export";

/// Metadata header representing `struct vlc_object_t` embedded at the start of
/// `struct vlc_playlist_export`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcExportObject {
    /// Human-readable object type name (e.g. `"playlist export"`).
    pub object_type: String,
    /// Object flags bitmask.
    pub flags: u32,
}

impl Default for VlcExportObject {
    fn default() -> Self {
        Self {
            object_type: VLC_PLAYLIST_EXPORT_CAPABILITY.to_owned(),
            flags: 0,
        }
    }
}

impl VlcExportObject {
    /// Creates a new export object header with the given object type name.
    pub fn new(object_type: impl Into<String>) -> Self {
        Self {
            object_type: object_type.into(),
            flags: 0,
        }
    }
}

/// Read-only representation of a playlist item (`vlc_playlist_item_t`)
/// exposed through [`VlcPlaylistView`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistItem {
    /// Stable item identifier within the playlist.
    pub id: u64,
    /// Media URI (`input_item_GetURI`).
    pub uri: String,
    /// Display name (`input_item_GetName`), if distinct or explicitly set.
    pub name: Option<String>,
    /// Media duration (`input_item_GetDuration`), or [`VLC_TICK_INVALID`] if unknown.
    pub duration: VlcTick,
    /// Associated media metadata (`vlc_meta_t`).
    pub meta: VlcMeta,
    /// Per-item VLC options (`#EXTVLCOPT:...`).
    pub options: Vec<String>,
}

impl VlcPlaylistItem {
    /// Creates a new playlist item with the given identifier and URI.
    pub fn new(id: u64, uri: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            options: Vec::new(),
        }
    }

    /// Sets the display name of this playlist item.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Sets the duration of this playlist item in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the metadata map of this playlist item.
    pub fn with_meta(mut self, meta: VlcMeta) -> Self {
        self.meta = meta;
        self
    }

    /// Adds a per-item VLC option string (leading `':'` is preserved as stored).
    pub fn with_option(mut self, option: impl Into<String>) -> Self {
        self.options.push(option.into());
        self
    }

    /// Returns the item identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the media URI.
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Returns the optional display name.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the media duration in VLC ticks.
    pub fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Returns the item's metadata map.
    pub fn meta(&self) -> &VlcMeta {
        &self.meta
    }

    /// Returns the per-item VLC options slice.
    pub fn options(&self) -> &[String] {
        &self.options
    }
}

/// Opaque read-only view of a playlist (`struct vlc_playlist_view`).
///
/// The lifetime `'a` enforces at compile time the upstream contract:
/// *"The view is only valid until the playlist lock is released."*
#[derive(Debug, Copy, Clone)]
pub struct VlcPlaylistView<'a> {
    items: &'a [VlcPlaylistItem],
}

impl<'a> VlcPlaylistView<'a> {
    /// Creates a read-only playlist view over a locked slice of items.
    pub const fn new(items: &'a [VlcPlaylistItem]) -> Self {
        Self { items }
    }

    /// Returns the number of items in the view (`vlc_playlist_view_Count`).
    pub const fn count(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the view contains no items.
    pub const fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the item at `index`, or `None` if out of bounds.
    pub fn get(&self, index: usize) -> Option<&'a VlcPlaylistItem> {
        self.items.get(index)
    }

    /// Returns the item at `index`, or [`VlcError::InvalidArg`] if `index >= self.count()`.
    pub fn get_checked(&self, index: usize) -> VlcResult<&'a VlcPlaylistItem> {
        self.items.get(index).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "playlist view index {index} out of range (count = {})",
                self.items.len()
            ))
        })
    }

    /// Returns an iterator over all items in the view.
    pub fn iter(&self) -> std::slice::Iter<'a, VlcPlaylistItem> {
        self.items.iter()
    }
}

impl<'a> IntoIterator for VlcPlaylistView<'a> {
    type Item = &'a VlcPlaylistItem;
    type IntoIter = std::slice::Iter<'a, VlcPlaylistItem>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

/// Returns the number of items in `view` (`vlc_playlist_view_Count`).
pub const fn vlc_playlist_view_count(view: &VlcPlaylistView<'_>) -> usize {
    view.count()
}

/// Returns the item at `index` in `view` (`vlc_playlist_view_Get`).
///
/// Mirrors the upstream precondition that `index` must be strictly less than
/// `vlc_playlist_view_count(view)`.
pub fn vlc_playlist_view_get<'a>(
    view: &VlcPlaylistView<'a>,
    index: usize,
) -> VlcResult<&'a VlcPlaylistItem> {
    view.get_checked(index)
}

/// Structure received by a playlist export module (`struct vlc_playlist_export`).
pub struct VlcPlaylistExport<'view, 'out, W: Write + ?Sized> {
    /// Embedded VLC object metadata (`struct vlc_object_t obj`).
    pub obj: VlcExportObject,
    /// Optional URI/URL of the destination playlist file (`char *base_url`).
    pub base_url: Option<String>,
    /// Output stream to write the exported playlist to (`FILE *file`).
    pub file: &'out mut W,
    /// Read-only view of the locked playlist (`struct vlc_playlist_view *playlist_view`).
    pub playlist_view: &'view VlcPlaylistView<'view>,
}

impl<'view, 'out, W: Write + ?Sized> VlcPlaylistExport<'view, 'out, W> {
    /// Constructs a new `VlcPlaylistExport` context.
    pub fn new(
        obj: VlcExportObject,
        base_url: Option<String>,
        file: &'out mut W,
        playlist_view: &'view VlcPlaylistView<'view>,
    ) -> Self {
        Self {
            obj,
            base_url,
            file,
            playlist_view,
        }
    }

    /// Returns the number of items in the attached [`VlcPlaylistView`].
    pub const fn count(&self) -> usize {
        self.playlist_view.count()
    }

    /// Retrieves the item at `index` from the attached [`VlcPlaylistView`].
    pub fn get(&self, index: usize) -> VlcResult<&'view VlcPlaylistItem> {
        self.playlist_view.get_checked(index)
    }

    /// Computes the directory prefix of `base_url` up to and including the last `'/'`,
    /// matching the relative-URI heuristic used by VLC playlist exporters.
    pub fn base_url_prefix(&self) -> Option<&str> {
        let url = self.base_url.as_deref()?;
        let slash_idx = url.rfind('/')?;
        Some(&url[..=slash_idx])
    }

    /// Strips the common [`Self::base_url_prefix`] from `uri` when possible,
    /// yielding a relative URI reference; otherwise returns `uri` unchanged.
    pub fn relativize_uri<'u>(&self, uri: &'u str) -> &'u str {
        if let Some(prefix) = self.base_url_prefix() {
            if let Some(stripped) = uri.strip_prefix(prefix) {
                return stripped;
            }
        }
        uri
    }

    /// Writes a UTF-8 string slice to `self.file`, mapping I/O failures to [`VlcError::Io`].
    pub fn write_str(&mut self, text: &str) -> VlcResult<()> {
        self.file
            .write_all(text.as_bytes())
            .map_err(|err| VlcError::Io(err.to_string()))
    }

    /// Writes formatted arguments to `self.file`, mapping I/O failures to [`VlcError::Io`].
    pub fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> VlcResult<()> {
        self.file
            .write_fmt(args)
            .map_err(|err| VlcError::Io(err.to_string()))
    }

    /// Flushes `self.file`, mapping I/O failures to [`VlcError::Io`].
    pub fn flush(&mut self) -> VlcResult<()> {
        self.file
            .flush()
            .map_err(|err| VlcError::Io(err.to_string()))
    }
}

impl<W: Write + ?Sized> fmt::Debug for VlcPlaylistExport<'_, '_, W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPlaylistExport")
            .field("obj", &self.obj)
            .field("base_url", &self.base_url)
            .field("item_count", &self.playlist_view.count())
            .finish_non_exhaustive()
    }
}

/// Trait implemented by playlist export modules (`"playlist export"`).
pub trait PlaylistExporter {
    /// Returns the exporter format identifier (e.g. `"export-m3u"`, `"export-xspf"`).
    fn format_id(&self) -> &'static str;

    /// Exports all items visible in `ctx.playlist_view` into `ctx.file`.
    fn export(&self, ctx: &mut VlcPlaylistExport<'_, '_, dyn Write>) -> VlcResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_count_and_bounds_check() {
        let items = vec![
            VlcPlaylistItem::new(1, "file:///music/track01.flac")
                .with_name("Track 01")
                .with_duration(vlc_tick_from_sec(185)),
            VlcPlaylistItem::new(2, "file:///music/track02.flac")
                .with_duration(vlc_tick_from_ms(92_500)),
        ];
        let view = VlcPlaylistView::new(&items);

        assert_eq!(vlc_playlist_view_count(&view), 2);
        assert!(!view.is_empty());

        let first = vlc_playlist_view_get(&view, 0).expect("index 0 must exist");
        assert_eq!(first.id(), 1);
        assert_eq!(first.name(), Some("Track 01"));
        assert_eq!(sec_from_vlc_tick(first.duration()), 185);

        let second = vlc_playlist_view_get(&view, 1).expect("index 1 must exist");
        assert_eq!(ms_from_vlc_tick(second.duration()), 92_500);

        let oob = vlc_playlist_view_get(&view, 2);
        assert!(matches!(oob, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn export_base_url_prefix_and_relativize() {
        let items = vec![
            VlcPlaylistItem::new(10, "file:///media/albums/disc1/song.ogg"),
            VlcPlaylistItem::new(11, "https://example.org/stream.opus"),
        ];
        let view = VlcPlaylistView::new(&items);
        let mut output = Vec::new();
        let export = VlcPlaylistExport::new(
            VlcExportObject::default(),
            Some("file:///media/albums/playlist.m3u8".to_owned()),
            &mut output,
            &view,
        );

        assert_eq!(export.base_url_prefix(), Some("file:///media/albums/"));
        assert_eq!(
            export.relativize_uri(export.get(0).unwrap().uri()),
            "disc1/song.ogg"
        );
        assert_eq!(
            export.relativize_uri(export.get(1).unwrap().uri()),
            "https://example.org/stream.opus"
        );
    }

    #[test]
    fn export_writes_and_handles_empty_view() {
        struct SimpleM3uExporter;

        impl PlaylistExporter for SimpleM3uExporter {
            fn format_id(&self) -> &'static str {
                "export-m3u"
            }

            fn export(&self, ctx: &mut VlcPlaylistExport<'_, '_, dyn Write>) -> VlcResult<()> {
                ctx.write_str("#EXTM3U\n")?;
                for idx in 0..ctx.count() {
                    let item = ctx.get(idx)?;
                    let rel = ctx.relativize_uri(item.uri()).to_owned();
                    ctx.write_fmt(format_args!("{rel}\n"))?;
                }
                ctx.flush()
            }
        }

        let items = vec![VlcPlaylistItem::new(1, "file:///media/a.mp3")];
        let view = VlcPlaylistView::new(&items);
        let mut buf: Vec<u8> = Vec::new();
        let exporter = SimpleM3uExporter;

        {
            let mut ctx = VlcPlaylistExport::new(
                VlcExportObject::new(VLC_PLAYLIST_EXPORT_CAPABILITY),
                Some("file:///media/list.m3u".to_owned()),
                &mut buf as &mut dyn Write,
                &view,
            );
            assert_eq!(exporter.format_id(), "export-m3u");
            exporter.export(&mut ctx).expect("export should succeed");
        }

        assert_eq!(String::from_utf8(buf).unwrap(), "#EXTM3U\na.mp3\n");

        let empty_view = VlcPlaylistView::new(&[]);
        assert!(empty_view.is_empty());
        assert_eq!(vlc_playlist_view_count(&empty_view), 0);
    }
}
