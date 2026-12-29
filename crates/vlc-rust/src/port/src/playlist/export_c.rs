//! Pure-Rust port of `videolan/vlc` `src/playlist/export.c`.
//!
//! Upstream provenance:
//! - Source file: `src/playlist/export.c` (and public/internal contracts from
//!   `include/vlc_playlist_export.h`, `src/playlist/playlist.h`).
//! - Copyright (C) 2019 VLC authors and VideoLAN.
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use crate::prelude::*;

/// Module capability string passed to `module_need` in `src/playlist/export.c`.
pub const PLAYLIST_EXPORT_CAPABILITY: &str = "playlist export";

/// A single item stored in a [`VlcPlaylist`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub uri: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcPlaylistItem {
    /// Creates a new playlist item with an identifier and media URI.
    pub fn new(id: u64, uri: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Sets an optional display name for the playlist item.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Sets the media duration in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

/// Minimal playlist state required by playlist export (`struct vlc_playlist`).
#[derive(Debug, Clone, Default)]
pub struct VlcPlaylist {
    items: Vec<VlcPlaylistItem>,
    locked: bool,
    idgen: u64,
}

impl VlcPlaylist {
    /// Creates an empty, unlocked playlist.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the playlist as locked or unlocked (mirrors player lock ownership).
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    /// Returns `true` if the playlist is currently locked.
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Appends a new item with the given URI and returns its assigned item ID.
    pub fn push_uri(&mut self, uri: impl Into<String>) -> u64 {
        self.idgen = self.idgen.saturating_add(1);
        let id = self.idgen;
        self.items.push(VlcPlaylistItem::new(id, uri));
        id
    }

    /// Appends a pre-built [`VlcPlaylistItem`] directly.
    pub fn push_item(&mut self, item: VlcPlaylistItem) {
        self.idgen = self.idgen.max(item.id);
        self.items.push(item);
    }

    /// Returns the number of items in the playlist (`vlc_playlist_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Returns the item at `index`, or `None` if out of bounds (`vlc_playlist_Get`).
    pub fn get(&self, index: usize) -> Option<&VlcPlaylistItem> {
        self.items.get(index)
    }
}

/// Verifies that the playlist is locked before accessing or exporting it
/// (`vlc_playlist_AssertLocked` in `src/playlist/playlist.h`).
pub fn vlc_playlist_assert_locked(playlist: &VlcPlaylist) -> VlcResult<()> {
    if playlist.is_locked() {
        Ok(())
    } else {
        Err(VlcError::InvalidArg(
            "playlist must be locked before export".to_owned(),
        ))
    }
}

/// Read-only view of a locked playlist (`struct vlc_playlist_view`).
#[derive(Debug, Copy, Clone)]
pub struct VlcPlaylistView<'a> {
    playlist: &'a VlcPlaylist,
}

impl<'a> VlcPlaylistView<'a> {
    /// Creates a read-only view wrapping `playlist`.
    pub fn new(playlist: &'a VlcPlaylist) -> Self {
        Self { playlist }
    }

    /// Returns the number of items in the view (`vlc_playlist_view_Count`).
    pub fn count(&self) -> usize {
        self.playlist.count()
    }

    /// Returns the item at `index` (`vlc_playlist_view_Get`).
    pub fn get(&self, index: usize) -> Option<&'a VlcPlaylistItem> {
        self.playlist.get(index)
    }

    /// Iterates over all items in the view in order.
    pub fn iter(&self) -> std::slice::Iter<'a, VlcPlaylistItem> {
        self.playlist.items.iter()
    }
}

/// C-style helper mirroring `vlc_playlist_view_Count(struct vlc_playlist_view *)`.
pub fn vlc_playlist_view_count(view: &VlcPlaylistView<'_>) -> usize {
    view.count()
}

/// C-style helper mirroring `vlc_playlist_view_Get(struct vlc_playlist_view *, size_t)`.
pub fn vlc_playlist_view_get<'a>(
    view: &VlcPlaylistView<'a>,
    index: usize,
) -> Option<&'a VlcPlaylistItem> {
    view.get(index)
}

/// Export context passed to a playlist export module (`struct vlc_playlist_export`).
pub struct VlcPlaylistExport<'a, W: Write> {
    pub base_url: Option<String>,
    pub file: W,
    pub playlist_view: VlcPlaylistView<'a>,
}

impl<'a, W: Write> VlcPlaylistExport<'a, W> {
    /// Returns the base `file://` URI of the export destination, if available.
    pub fn base_url(&self) -> Option<&str> {
        self.base_url.as_deref()
    }

    /// Returns the read-only playlist view.
    pub fn playlist_view(&self) -> &VlcPlaylistView<'a> {
        &self.playlist_view
    }

    /// Writes raw bytes to the export output stream.
    pub fn write_all(&mut self, bytes: &[u8]) -> VlcResult<()> {
        self.file
            .write_all(bytes)
            .map_err(|e| VlcError::Io(format!("could not write playlist file: {e}")))
    }

    /// Writes a UTF-8 string slice to the export output stream.
    pub fn write_str(&mut self, text: &str) -> VlcResult<()> {
        self.write_all(text.as_bytes())
    }

    /// Flushes the export output stream, surfacing any buffered write failure.
    pub fn flush(&mut self) -> VlcResult<()> {
        self.file
            .flush()
            .map_err(|e| VlcError::Io(format!("could not write playlist file: {e}")))
    }
}

/// Trait implemented by `"playlist export"` modules (`m3u`, `m3u8`, `xspf`, ...).
pub trait PlaylistExporter {
    /// Module name / type identifier (e.g. `"export-m3u"`, `"m3u8"`, `"xspf"`).
    fn export_type(&self) -> &str;

    /// Serializes `ctx.playlist_view` into `ctx.file`.
    fn export(&self, ctx: &mut VlcPlaylistExport<'_, &mut dyn Write>) -> VlcResult<()>;
}

struct FnExporter<F> {
    export_type: String,
    func: F,
}

impl<F> PlaylistExporter for FnExporter<F>
where
    F: Fn(&mut VlcPlaylistExport<'_, &mut dyn Write>) -> VlcResult<()>,
{
    fn export_type(&self) -> &str {
        &self.export_type
    }

    fn export(&self, ctx: &mut VlcPlaylistExport<'_, &mut dyn Write>) -> VlcResult<()> {
        (self.func)(ctx)
    }
}

/// Registry of `"playlist export"` modules replacing dynamic `module_need` lookup.
#[derive(Default)]
pub struct PlaylistExportRegistry {
    exporters: HashMap<String, Box<dyn PlaylistExporter>>,
}

impl PlaylistExportRegistry {
    /// Creates an empty playlist exporter registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a boxed [`PlaylistExporter`] under its normalized type name.
    pub fn register(&mut self, exporter: Box<dyn PlaylistExporter>) {
        let key = exporter.export_type().trim().to_ascii_lowercase();
        self.exporters.insert(key, exporter);
    }

    /// Registers a closure-based exporter for `export_type`.
    pub fn register_fn<F>(&mut self, export_type: impl Into<String>, func: F)
    where
        F: Fn(&mut VlcPlaylistExport<'_, &mut dyn Write>) -> VlcResult<()> + 'static,
    {
        let export_type = export_type.into();
        self.register(Box::new(FnExporter { export_type, func }));
    }

    /// Looks up a registered exporter matching `export_type` (`module_need(..., b_strict=true)`).
    pub fn find(&self, export_type: &str) -> Option<&dyn PlaylistExporter> {
        let key = export_type.trim().to_ascii_lowercase();
        if key.is_empty() {
            return None;
        }
        self.exporters.get(&key).map(|b| b.as_ref())
    }
}

/// Converts a filesystem path into a `file://` URI (`vlc_path2uri(filename, NULL)`).
pub fn vlc_path_to_uri(path: &Path) -> VlcResult<String> {
    let raw = path
        .to_str()
        .ok_or_else(|| VlcError::InvalidArg("non-UTF-8 playlist path".to_owned()))?;
    if raw.is_empty() {
        return Err(VlcError::InvalidArg("empty playlist path".to_owned()));
    }

    let resolved = resolve_path_string(raw);
    if let Some(unc_rest) = strip_unc_prefix(&resolved) {
        let normalized = unc_rest.replace('\\', "/");
        let encoded = percent_encode_uri_path(&normalized, false);
        return Ok(format!("file://{encoded}"));
    }

    let normalized = resolved.replace('\\', "/");
    if is_windows_drive_path(&normalized) {
        let encoded = percent_encode_uri_path(&normalized, true);
        return Ok(format!("file:///{encoded}"));
    }

    if normalized.starts_with('/') {
        let encoded = percent_encode_uri_path(&normalized, false);
        return Ok(format!("file://{encoded}"));
    }

    let encoded = percent_encode_uri_path(&normalized, false);
    Ok(format!("file:///{encoded}"))
}

fn resolve_path_string(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        return rest.to_owned();
    }
    if raw.starts_with('/')
        || raw.starts_with(r"\\")
        || raw.starts_with("//")
        || is_windows_drive_path(raw)
    {
        return raw.to_owned();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(raw).to_string_lossy().into_owned(),
        Err(_) => raw.to_owned(),
    }
}

fn strip_unc_prefix(s: &str) -> Option<&str> {
    s.strip_prefix(r"\\").or_else(|| s.strip_prefix("//"))
}

fn is_windows_drive_path(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes.len() == 2 || bytes[2] == b'\\' || bytes[2] == b'/')
}

fn percent_encode_uri_path(path: &str, keep_drive_colon: bool) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let bytes = path.as_bytes();
    let mut out = String::with_capacity(bytes.len() + 8);
    for (idx, &b) in bytes.iter().enumerate() {
        let is_drive_colon = keep_drive_colon && idx == 1 && b == b':';
        let is_unreserved =
            b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/');
        if is_unreserved || is_drive_colon {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

/// Exports a locked `playlist` to `filename` using the module registered for `export_type`
/// (`vlc_playlist_Export` in `src/playlist/export.c`).
pub fn vlc_playlist_export(
    playlist: &VlcPlaylist,
    filename: &Path,
    export_type: &str,
    registry: &PlaylistExportRegistry,
) -> VlcResult<()> {
    vlc_playlist_assert_locked(playlist)?;

    let base_url = vlc_path_to_uri(filename).ok();
    let file = File::create(filename).map_err(|e| {
        VlcError::Io(format!(
            "Could not create playlist file {}: {e}",
            filename.display()
        ))
    })?;

    let mut writer = BufWriter::new(file);
    let exporter = registry.find(export_type).ok_or_else(|| {
        VlcError::NotFound(format!(
            "Could not export playlist: no '{PLAYLIST_EXPORT_CAPABILITY}' module for '{export_type}'"
        ))
    })?;

    let result = {
        let mut export_ctx = VlcPlaylistExport {
            base_url,
            file: &mut writer as &mut dyn Write,
            playlist_view: VlcPlaylistView::new(playlist),
        };
        exporter.export(&mut export_ctx)?;
        export_ctx.flush()
    };

    match result {
        Ok(()) => writer
            .flush()
            .map_err(|e| io_error_msg(&e)),
        Err(err) => Err(err),
    }
}

/// Exports a locked `playlist` directly into an arbitrary [`Write`] sink.
pub fn vlc_playlist_export_to_writer<W: Write>(
    playlist: &VlcPlaylist,
    base_url: Option<String>,
    mut writer: W,
    exporter: &dyn PlaylistExporter,
) -> VlcResult<()> {
    vlc_playlist_assert_locked(playlist)?;

    let mut export_ctx = VlcPlaylistExport {
        base_url,
        file: &mut writer as &mut dyn Write,
        playlist_view: VlcPlaylistView::new(playlist),
    };
    exporter.export(&mut export_ctx)?;
    export_ctx.flush()
}

fn io_error_msg(err: &io::Error) -> VlcError {
    VlcError::Io(format!("Could not write playlist file: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn view_count_and_get_reflect_playlist_items() {
        let mut playlist = VlcPlaylist::new();
        let id1 = playlist.push_uri("file:///media/track1.flac");
        playlist.push_item(
            VlcPlaylistItem::new(id1 + 1, "file:///media/track2.opus")
                .with_name("Track 2")
                .with_duration(vlc_tick_from_sec(185)),
        );

        let view = VlcPlaylistView::new(&playlist);
        assert_eq!(vlc_playlist_view_count(&view), 2);
        assert_eq!(
            vlc_playlist_view_get(&view, 0).map(|i| i.uri.as_str()),
            Some("file:///media/track1.flac")
        );
        let second = vlc_playlist_view_get(&view, 1).expect("second item");
        assert_eq!(second.name.as_deref(), Some("Track 2"));
        assert_eq!(second.duration, vlc_tick_from_sec(185));
        assert!(vlc_playlist_view_get(&view, 2).is_none());
    }

    #[test]
    fn export_requires_locked_playlist() {
        let playlist = VlcPlaylist::new();
        let mut registry = PlaylistExportRegistry::new();
        registry.register_fn("m3u", |_| Ok(()));

        let err = vlc_playlist_export(&playlist, Path::new("out.m3u"), "m3u", &registry)
            .expect_err("unlocked playlist must fail export");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn export_to_writer_invokes_matching_module_and_sets_base_url() {
        let mut playlist = VlcPlaylist::new();
        playlist.push_uri("https://example.org/a.mp4");
        playlist.push_uri("https://example.org/b.mp4");
        playlist.set_locked(true);

        let mut registry = PlaylistExportRegistry::new();
        registry.register_fn("M3U8", |ctx| {
            assert_eq!(ctx.base_url(), Some("file:///tmp/out.m3u8"));
            ctx.write_str("#EXTM3U\n")?;
            for idx in 0..vlc_playlist_view_count(ctx.playlist_view()) {
                if let Some(item) = vlc_playlist_view_get(ctx.playlist_view(), idx) {
                    ctx.write_str(&item.uri)?;
                    ctx.write_str("\n")?;
                }
            }
            Ok(())
        });

        let exporter = registry.find("m3u8").expect("case-insensitive lookup");
        let mut buf: Vec<u8> = Vec::new();
        vlc_playlist_export_to_writer(
            &playlist,
            Some("file:///tmp/out.m3u8".to_owned()),
            &mut buf,
            exporter,
        )
        .expect("export succeeds");

        let text = String::from_utf8(buf).expect("valid utf8");
        assert_eq!(
            text,
            "#EXTM3U\nhttps://example.org/a.mp4\nhttps://example.org/b.mp4\n"
        );
    }

    #[test]
    fn export_file_roundtrip_and_error_paths() {
        let mut playlist = VlcPlaylist::new();
        playlist.push_uri("file:///media/song.mp3");
        playlist.set_locked(true);

        let mut registry = PlaylistExportRegistry::new();
        registry.register_fn("m3u", |ctx| {
            for item in ctx.playlist_view().iter() {
                ctx.write_str(&item.uri)?;
                ctx.write_str("\n")?;
            }
            Ok(())
        });

        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_file = std::env::temp_dir().join(format!("vlc_rust_export_{unique}.m3u"));

        vlc_playlist_export(&playlist, &temp_file, "m3u", &registry).expect("file export");
        let written = std::fs::read_to_string(&temp_file).expect("read exported file");
        assert_eq!(written, "file:///media/song.mp3\n");

        let missing_mod = vlc_playlist_export(&playlist, &temp_file, "xspf", &registry)
            .expect_err("unknown export type must fail");
        assert!(matches!(missing_mod, VlcError::NotFound(_)));

        let _ = std::fs::remove_file(&temp_file);

        let bad_path = PathBuf::from("/nonexistent_vlc_dir_4f9b2a/subdir/playlist.m3u");
        let io_err = vlc_playlist_export(&playlist, &bad_path, "m3u", &registry)
            .expect_err("invalid destination directory must fail");
        assert!(matches!(io_err, VlcError::Io(_)));
    }

    #[test]
    fn path_to_uri_handles_posix_windows_unc_and_encoding() {
        assert_eq!(
            vlc_path_to_uri(Path::new("/tmp/my playlist #1.m3u")).unwrap(),
            "file:///tmp/my%20playlist%20%231.m3u"
        );
        assert_eq!(
            vlc_path_to_uri(Path::new(r"C:\Users\Media\my list.m3u8")).unwrap(),
            "file:///C:/Users/Media/my%20list.m3u8"
        );
        assert_eq!(
            vlc_path_to_uri(Path::new(r"\\nas\media\sub dir\out.xspf")).unwrap(),
            "file://nas/media/sub%20dir/out.xspf"
        );
        assert!(matches!(
            vlc_path_to_uri(Path::new("")),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
