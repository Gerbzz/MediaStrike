//! Pure-Rust port of `videolan/vlc` `modules/meta_engine/folder.c`.
//!
//! Copyright (C) 2006 VLC authors and VideoLAN
//! Authors: Antoine Cellerier <dionoea -at- videolan -dot- org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Probes the directory of an input item (or the item itself if it is a
//! directory) for folder-level album art files, checking the configured
//! `album-art-filename` variable first and then falling back to [`COVER_FILES`].

use std::fs;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Module shortname from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "Folder";

/// Module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Folder meta data";

/// Module capability string (`set_capability("art finder", 90)`).
pub const MODULE_CAPABILITY: &str = "art finder";

/// Module priority (`set_capability("art finder", 90)`).
pub const MODULE_PRIORITY: i32 = 90;

/// Configuration option name (`add_loadfile("album-art-filename", ...)`).
pub const OPTION_ALBUM_ART_FILENAME: &str = "album-art-filename";

/// Configuration option label.
pub const OPTION_ALBUM_ART_FILENAME_TEXT: &str = "Album art filename";

/// Configuration option long help text.
pub const OPTION_ALBUM_ART_FILENAME_LONGTEXT: &str =
    "Filename to look for album art in current directory";

/// Metadata key used when storing the discovered artwork URL in [`VlcMeta`].
pub const META_KEY_ARTWORK_URL: &str = "artwork_url";

/// Standard cover art filenames probed in priority order (`cover_files` in `folder.c`).
pub const COVER_FILES: &[&str] = &[
    "Folder.jpg",        // Windows
    "Folder.png",
    "AlbumArtSmall.jpg", // Windows
    "AlbumArt.jpg",      // Windows
    "Album.jpg",
    ".folder.png",       // KDE
    "cover.jpg",         // Rockbox
    "cover.png",
    "cover.gif",
    "front.jpg",
    "front.png",
    "front.gif",
    "front.bmp",
    "thumb.jpg",
];

/// Module descriptor mirroring the `vlc_module_begin()` metadata of `folder.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FolderMetaModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub album_art_option: &'static str,
}

impl Default for FolderMetaModuleDescriptor {
    fn default() -> Self {
        Self::new()
    }
}

impl FolderMetaModuleDescriptor {
    /// Returns the static module descriptor for `folder.c`.
    pub const fn new() -> Self {
        Self {
            shortname: MODULE_SHORTNAME,
            description: MODULE_DESCRIPTION,
            capability: MODULE_CAPABILITY,
            priority: MODULE_PRIORITY,
            album_art_option: OPTION_ALBUM_ART_FILENAME,
        }
    }
}

/// Pure-Rust representation of `input_item_t` fields used by `folder.c`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItem {
    pub uri: Option<String>,
    pub art_url: Option<String>,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new `InputItem` with the given URI.
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: Some(uri.into()),
            art_url: None,
            meta: VlcMeta::new(),
        }
    }

    /// Mirrors `input_item_GetURI`.
    pub fn get_uri(&self) -> Option<&str> {
        self.uri.as_deref()
    }

    /// Mirrors `input_item_SetArtURL`.
    pub fn set_art_url(&mut self, url: impl Into<String>) {
        let url_str = url.into();
        self.meta.set(META_KEY_ARTWORK_URL, url_str.clone());
        self.art_url = Some(url_str);
    }

    /// Returns the currently assigned art URL, if any.
    pub fn art_url(&self) -> Option<&str> {
        self.art_url.as_deref()
    }
}

/// Pure-Rust representation of `meta_fetcher_t` (`p_finder`) passed to `FindMeta`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetaFetcher {
    pub item: Option<InputItem>,
    pub vars: std::collections::HashMap<String, VlcValue>,
}

impl MetaFetcher {
    /// Creates a `MetaFetcher` bound to an [`InputItem`].
    pub fn new(item: InputItem) -> Self {
        Self {
            item: Some(item),
            vars: std::collections::HashMap::new(),
        }
    }

    /// Sets an inherited variable (such as `album-art-filename`).
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Mirrors `var_InheritString(p_this, name)`.
    pub fn inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Percent-decodes a UTF-8 URI component (`%XX` sequences).
fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Percent-encodes a path string for use in a `file://` URI.
fn percent_encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for &b in path.as_bytes() {
        let safe = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/' | b':');
        if safe {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = (b >> 4) & 0x0f;
            let lo = b & 0x0f;
            out.push(char::from_digit(hi as u32, 16).unwrap_or('0').to_ascii_uppercase());
            out.push(char::from_digit(lo as u32, 16).unwrap_or('0').to_ascii_uppercase());
        }
    }
    out
}

/// Converts a `file://` URI into a local filesystem [`PathBuf`] (`vlc_uri2path`).
///
/// Non-`file://` URIs and malformed percent-encodings return `None`.
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let prefix = uri.get(..7)?;
    if !prefix.eq_ignore_ascii_case("file://") {
        return None;
    }

    let mut rest = &uri[7..];
    // Strip optional query or fragment.
    if let Some(idx) = rest.find(['?', '#']) {
        rest = &rest[..idx];
    }

    // Handle `file://localhost/...` -> `/...`
    if let Some(after_local) = rest.strip_prefix("localhost") {
        if after_local.is_empty() || after_local.starts_with('/') {
            rest = after_local;
        } else {
            return None;
        }
    } else if !rest.starts_with('/') {
        // Non-empty authority other than `localhost` is not a local path.
        return None;
    }

    let decoded = percent_decode(rest)?;
    if decoded.is_empty() {
        return None;
    }

    // On file:///C:/... strip the leading '/' before the Windows drive letter.
    let bytes = decoded.as_bytes();
    let normalized = if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
    {
        &decoded[1..]
    } else {
        decoded.as_str()
    };

    Some(PathBuf::from(normalized))
}

/// Converts a local filesystem [`Path`] into a `file://` URI (`vlc_path2uri(path, "file")`).
pub fn path_to_file_uri(path: &Path) -> Option<String> {
    let raw = path.to_str()?;
    if raw.is_empty() {
        return None;
    }

    let slash_normalized = raw.replace('\\', "/");
    let encoded = percent_encode_path(&slash_normalized);

    if encoded.starts_with("//") {
        // UNC path: `//server/share` -> `file://server/share`
        Some(format!("file:{encoded}"))
    } else if encoded.starts_with('/') {
        Some(format!("file://{encoded}"))
    } else {
        // Windows drive path (`C:/...`) or relative path.
        Some(format!("file:///{encoded}"))
    }
}

/// Probes `dirpath/filename`; if it is a regular file, sets the item's art URL
/// to its `file://` URI and returns `true` (`ProbeArtFile` in `folder.c`).
pub fn probe_art_file(item: &mut InputItem, dirpath: &Path, filename: &str) -> bool {
    if filename.is_empty() {
        return false;
    }

    let filepath = dirpath.join(filename);
    let Ok(meta) = fs::metadata(&filepath) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }

    if let Some(url) = path_to_file_uri(&filepath) {
        item.set_art_url(url);
        return true;
    }

    false
}

/// Probes album art for `finder.item` (`FindMeta` in `folder.c`).
///
/// Resolves `finder.item`'s URI to a filesystem path; if the path is an existing
/// non-directory file, searches inside its parent directory. Checks the
/// `"album-art-filename"` variable first, then iterates [`COVER_FILES`].
pub fn find_meta(finder: &mut MetaFetcher) -> VlcResult<()> {
    let custom_filename = finder
        .inherit_string(OPTION_ALBUM_ART_FILENAME)
        .map(str::to_owned);

    let item = finder
        .item
        .as_mut()
        .ok_or_else(|| VlcError::Generic("missing input item".into()))?;

    let uri = item
        .get_uri()
        .ok_or_else(|| VlcError::Generic("input item has no URI".into()))?;

    let mut basedir = uri_to_path(uri)
        .ok_or_else(|| VlcError::Generic("input item URI is not a local file path".into()))?;

    // If the item is an accessible directory, look for art inside it.
    // Otherwise, look for art in the same directory.
    if let Ok(meta) = fs::metadata(&basedir) {
        if !meta.is_dir() {
            if let Some(parent) = basedir.parent() {
                basedir = parent.to_path_buf();
            }
        }
    }

    if let Some(ref filename) = custom_filename {
        if probe_art_file(item, &basedir, filename) {
            return Ok(());
        }
    }

    for &cover in COVER_FILES {
        if probe_art_file(item, &basedir, cover) {
            return Ok(());
        }
    }

    Err(VlcError::Generic("no folder album art found".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "mediastrike_folder_c_{}_{}_{}",
                label,
                std::process::id(),
                nanos
            ));
            fs::create_dir_all(&dir).expect("create temp dir");
            Self { path: dir }
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn descriptor_and_cover_files_match_upstream() {
        let desc = FolderMetaModuleDescriptor::new();
        assert_eq!(desc.shortname, "Folder");
        assert_eq!(desc.description, "Folder meta data");
        assert_eq!(desc.capability, "art finder");
        assert_eq!(desc.priority, 90);
        assert_eq!(desc.album_art_option, "album-art-filename");

        assert_eq!(COVER_FILES.len(), 14);
        assert_eq!(COVER_FILES[0], "Folder.jpg");
        assert_eq!(COVER_FILES[6], "cover.jpg");
        assert_eq!(COVER_FILES[13], "thumb.jpg");
    }

    #[test]
    fn uri_and_path_conversion_roundtrip_and_reject_remote() {
        assert_eq!(uri_to_path("http://example.com/song.mp3"), None);
        assert_eq!(uri_to_path("/local/path/without/scheme"), None);
        assert_eq!(uri_to_path("file://remote-host/share/song.mp3"), None);

        let guard = TempDirGuard::new("uri_roundtrip");
        let spaced = guard.path.join("My Album");
        fs::create_dir_all(&spaced).expect("create subdir");
        let file = spaced.join("cover art.jpg");
        fs::write(&file, b"img").expect("write file");

        let uri = path_to_file_uri(&file).expect("encode uri");
        assert!(uri.starts_with("file:///"));
        assert!(uri.contains("My%20Album/cover%20art.jpg"));

        let decoded = uri_to_path(&uri).expect("decode uri");
        assert_eq!(decoded, file);
    }

    #[test]
    fn find_meta_probes_cover_for_media_file_and_directory() {
        let guard = TempDirGuard::new("probe_default");
        let media = guard.path.join("track01.flac");
        let cover = guard.path.join("cover.jpg");
        fs::write(&media, b"audio").expect("write media");
        fs::write(&cover, b"jpeg").expect("write cover");

        let expected_uri = path_to_file_uri(&cover).expect("cover uri");

        // Case 1: URI points to a regular file -> looks in parent directory.
        let media_uri = path_to_file_uri(&media).expect("media uri");
        let mut fetcher = MetaFetcher::new(InputItem::new(media_uri));
        assert_eq!(find_meta(&mut fetcher), Ok(()));
        let item = fetcher.item.as_ref().expect("item present");
        assert_eq!(item.art_url(), Some(expected_uri.as_str()));
        assert_eq!(item.meta.get(META_KEY_ARTWORK_URL), Some(expected_uri.as_str()));

        // Case 2: URI points directly to the directory -> looks inside it.
        let dir_uri = path_to_file_uri(&guard.path).expect("dir uri");
        let mut dir_fetcher = MetaFetcher::new(InputItem::new(dir_uri));
        assert_eq!(find_meta(&mut dir_fetcher), Ok(()));
        assert_eq!(
            dir_fetcher.item.as_ref().and_then(InputItem::art_url),
            Some(expected_uri.as_str())
        );
    }

    #[test]
    fn find_meta_prefers_custom_filename_then_falls_back_in_order() {
        let guard = TempDirGuard::new("custom_filename");
        let media = guard.path.join("song.ogg");
        let folder_jpg = guard.path.join("Folder.jpg");
        let cover_jpg = guard.path.join("cover.jpg");
        let custom_png = guard.path.join("custom_art.png");
        fs::write(&media, b"audio").expect("write media");
        fs::write(&folder_jpg, b"folder").expect("write Folder.jpg");
        fs::write(&cover_jpg, b"cover").expect("write cover.jpg");
        fs::write(&custom_png, b"custom").expect("write custom_art.png");

        let media_uri = path_to_file_uri(&media).expect("media uri");

        // Custom filename takes precedence over COVER_FILES.
        let mut fetcher = MetaFetcher::new(InputItem::new(media_uri.clone()));
        fetcher.set_var(
            OPTION_ALBUM_ART_FILENAME,
            VlcValue::String("custom_art.png".into()),
        );
        assert_eq!(find_meta(&mut fetcher), Ok(()));
        assert_eq!(
            fetcher.item.as_ref().and_then(InputItem::art_url),
            path_to_file_uri(&custom_png).as_deref()
        );

        // Missing custom filename falls back to COVER_FILES priority (`Folder.jpg` before `cover.jpg`).
        let mut fallback_fetcher = MetaFetcher::new(InputItem::new(media_uri));
        fallback_fetcher.set_var(
            OPTION_ALBUM_ART_FILENAME,
            VlcValue::String("does_not_exist.png".into()),
        );
        assert_eq!(find_meta(&mut fallback_fetcher), Ok(()));
        assert_eq!(
            fallback_fetcher.item.as_ref().and_then(InputItem::art_url),
            path_to_file_uri(&folder_jpg).as_deref()
        );
    }

    #[test]
    fn find_meta_returns_generic_error_when_missing_or_empty() {
        let mut no_item = MetaFetcher::default();
        assert!(matches!(find_meta(&mut no_item), Err(VlcError::Generic(_))));

        let mut no_uri = MetaFetcher::new(InputItem::default());
        assert!(matches!(find_meta(&mut no_uri), Err(VlcError::Generic(_))));

        let guard = TempDirGuard::new("empty_dir");
        let dir_uri = path_to_file_uri(&guard.path).expect("dir uri");
        let mut empty_fetcher = MetaFetcher::new(InputItem::new(dir_uri));
        assert!(matches!(
            find_meta(&mut empty_fetcher),
            Err(VlcError::Generic(_))
        ));
    }
}
