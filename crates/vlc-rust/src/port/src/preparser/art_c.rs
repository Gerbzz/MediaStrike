//! Pure-Rust port of `videolan/vlc` `src/preparser/art.c` (and `src/preparser/art.h`).
//!
//! Album art cache lookup, attachment-scoped caching, item-UID art lookup,
//! and art persistence.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `src/preparser/art.c` (and `src/preparser/art.h`)
//! - Copyright (C) 1998-2008 VLC authors and VideoLAN
//! - Authors: Antoine Cellerier <dionoea@videolan.org>,
//!            Clément Stenac <zorglub@videolan.org>,
//!            Samuel Hocevar <sam@zoy.org>
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use crate::prelude::*;

/// URI scheme prefix used by VLC for embedded media attachments (`"attachment://"`).
pub const ATTACHMENT_SCHEME: &str = "attachment://";

/// Canonical `vlc_meta_t` key for track title (`vlc_meta_Title`).
pub const META_TITLE: &str = "Title";
/// Canonical `vlc_meta_t` key for track artist (`vlc_meta_Artist`).
pub const META_ARTIST: &str = "Artist";
/// Canonical `vlc_meta_t` key for album name (`vlc_meta_Album`).
pub const META_ALBUM: &str = "Album";
/// Canonical `vlc_meta_t` key for release date (`vlc_meta_Date`).
pub const META_DATE: &str = "Date";
/// Canonical `vlc_meta_t` key for artwork URL (`vlc_meta_ArtworkURL`).
pub const META_ARTWORK_URL: &str = "Artwork URL";

/// Info category and key used by `input_FindArtInCacheUsingItemUID` and `input_SaveArt`.
pub const INFO_CATEGORY_UID: &str = "uid";
/// Info key within [`INFO_CATEGORY_UID`] storing the input item's MD5 UID.
pub const INFO_KEY_MD5: &str = "md5";

/// Maximum line length read from cached `arturl` files (matching `char sz_cachefile[2049]` in `art.c`).
const MAX_CACHE_URI_LEN: usize = 2048;

/// Thread-safe representation of VLC's `input_item_t` state needed by `src/preparser/art.c`.
#[derive(Debug, Default)]
pub struct ArtInputItem {
    inner: Mutex<ArtInputItemInner>,
}

#[derive(Debug, Default, Clone)]
struct ArtInputItemInner {
    name: Option<String>,
    uri: Option<String>,
    meta: Option<VlcMeta>,
    info: HashMap<String, HashMap<String, String>>,
}

impl ArtInputItem {
    /// Creates a new `ArtInputItem` with optional name and URI.
    pub fn new(name: Option<impl Into<String>>, uri: Option<impl Into<String>>) -> Self {
        Self {
            inner: Mutex::new(ArtInputItemInner {
                name: name.map(Into::into),
                uri: uri.map(Into::into),
                meta: Some(VlcMeta::new()),
                info: HashMap::new(),
            }),
        }
    }

    /// Sets the item display name (`psz_name`).
    pub fn set_name(&self, name: impl Into<String>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.name = Some(name.into());
        }
    }

    /// Sets the item URI (`psz_uri`).
    pub fn set_uri(&self, uri: impl Into<String>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.uri = Some(uri.into());
        }
    }

    /// Returns a clone of the item URI (`psz_uri`).
    pub fn uri(&self) -> Option<String> {
        self.inner.lock().ok().and_then(|g| g.uri.clone())
    }

    /// Returns a clone of the item name (`psz_name`).
    pub fn name(&self) -> Option<String> {
        self.inner.lock().ok().and_then(|g| g.name.clone())
    }

    /// Sets a metadata key on `p_meta`, lazily initializing `VlcMeta` if absent.
    pub fn set_meta(&self, key: impl Into<String>, value: impl Into<String>) {
        if let Ok(mut guard) = self.inner.lock() {
            let meta = guard.meta.get_or_insert_with(VlcMeta::new);
            meta.set(key, value);
        }
    }

    /// Gets a metadata key value from `p_meta`.
    pub fn get_meta(&self, key: &str) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.meta.as_ref().and_then(|m| m.get(key).map(str::to_owned)))
    }

    /// Sets `vlc_meta_ArtworkURL` (`input_item_SetArtURL`).
    pub fn set_art_url(&self, art_url: impl Into<String>) {
        self.set_meta(META_ARTWORK_URL, art_url);
    }

    /// Gets `vlc_meta_ArtworkURL` (`input_item_GetArtURL`).
    pub fn get_art_url(&self) -> Option<String> {
        self.get_meta(META_ARTWORK_URL)
    }

    /// Sets an info entry (`input_item_AddInfo`).
    pub fn set_info(
        &self,
        category: impl Into<String>,
        key: impl Into<String>,
        value: impl Into<String>,
    ) {
        if let Ok(mut guard) = self.inner.lock() {
            guard
                .info
                .entry(category.into())
                .or_default()
                .insert(key.into(), value.into());
        }
    }

    /// Gets an info entry (`input_item_GetInfo`).
    pub fn get_info(&self, category: &str, key: &str) -> Option<String> {
        self.inner.lock().ok().and_then(|g| {
            g.info
                .get(category)
                .and_then(|cat| cat.get(key))
                .cloned()
        })
    }
}

/// Checks whether a string slice is `None` or empty (`EMPTY_STR` in VLC).
#[inline]
fn is_empty_str(s: Option<&str>) -> bool {
    match s {
        None => true,
        Some(v) => v.is_empty(),
    }
}

/// Resolves the default VLC user cache directory (`config_GetUserDir(VLC_CACHE_DIR)`).
pub fn vlc_cache_dir() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("vlc"));
        }
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        if !local_app_data.is_empty() {
            return Some(PathBuf::from(local_app_data).join("vlc"));
        }
    }
    if let Ok(app_data) = std::env::var("APPDATA") {
        if !app_data.is_empty() {
            return Some(PathBuf::from(app_data).join("vlc"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return Some(PathBuf::from(home).join(".cache").join("vlc"));
        }
    }
    Some(std::env::temp_dir().join("vlc-cache"))
}

fn resolve_cache_dir(cache_dir: Option<&Path>) -> VlcResult<PathBuf> {
    match cache_dir {
        Some(dir) => Ok(dir.to_path_buf()),
        None => vlc_cache_dir()
            .ok_or_else(|| VlcError::NotFound("VLC cache directory unavailable".to_string())),
    }
}

/// Sanitizes a filename component in the exact manner of VLC's `filename_sanitize`.
///
/// - Replaces `"."` with `"_"` and `".."` with `"__"`.
/// - Replaces leading and trailing ASCII spaces with `'_'`.
/// - Replaces ASCII control bytes (`< 32`) and `/:\*"?|<>` with `'_'`.
pub fn filename_sanitize(input: &str) -> String {
    if input == "." {
        return "_".to_string();
    }
    if input == ".." {
        return "__".to_string();
    }

    let mut chars: Vec<char> = input.chars().collect();
    if chars.is_empty() {
        return String::new();
    }

    // Avoid leading spaces to please Windows.
    let mut idx = 0;
    while idx < chars.len() && chars[idx] == ' ' {
        chars[idx] = '_';
        idx += 1;
    }

    // Replace control characters and disallowed filename characters.
    for ch in &mut chars[idx..] {
        let code = *ch as u32;
        if code < 32 || matches!(*ch, '/' | ':' | '\\' | '*' | '"' | '?' | '|' | '<' | '>') {
            *ch = '_';
        }
    }

    // Avoid trailing spaces also to please Windows.
    let mut end = chars.len();
    while end > idx {
        end -= 1;
        if chars[end] != ' ' {
            break;
        }
        chars[end] = '_';
    }

    chars.into_iter().collect()
}

/// Converts a filesystem path into a `file://` (or custom scheme) URI (`vlc_path2uri`).
pub fn vlc_path2uri(path: &Path, scheme: Option<&str>) -> VlcResult<String> {
    let scheme = scheme.unwrap_or("file");
    let raw = path.to_str().ok_or_else(|| {
        VlcError::InvalidArg("path contains invalid UTF-8".to_string())
    })?;

    if raw == "-" && scheme == "file" {
        return Ok("fd://0".to_string());
    }

    let mut out = String::new();

    // Handle Windows UNC paths (`\\server\share\...`)
    if let Some(rest) = raw.strip_prefix("\\\\") {
        let normalized = rest.replace('\\', "/");
        out.push_str(scheme);
        out.push_str("://");
        let mut first = true;
        for seg in normalized.split('/') {
            if !first {
                out.push('/');
            }
            first = false;
            encode_uri_component_into(seg, &mut out);
        }
        return Ok(out);
    }

    // Handle Windows drive-letter paths (`C:\...` or `C:/...`)
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = bytes[0] as char;
        let rest = &raw[2..];
        if !rest.starts_with('\\') && !rest.starts_with('/') {
            return Err(VlcError::Unsupported(
                "drive-letter relative paths are not supported".to_string(),
            ));
        }
        out.push_str(scheme);
        out.push_str(":///");
        out.push(drive);
        out.push(':');
        for seg in rest[1..].split(['\\', '/']) {
            out.push('/');
            encode_uri_component_into(seg, &mut out);
        }
        return Ok(out);
    }

    // POSIX-style absolute paths (or component-joined relative paths)
    out.push_str(scheme);
    out.push_str("://");
    let normalized = raw.replace('\\', "/");
    if let Some(stripped) = normalized.strip_prefix('/') {
        for seg in stripped.split('/') {
            out.push('/');
            encode_uri_component_into(seg, &mut out);
        }
    } else {
        for comp in path.components() {
            match comp {
                Component::Normal(s) => {
                    out.push('/');
                    if let Some(seg) = s.to_str() {
                        encode_uri_component_into(seg, &mut out);
                    }
                }
                Component::RootDir => {}
                Component::CurDir => out.push_str("/."),
                Component::ParentDir => out.push_str("/.."),
                Component::Prefix(p) => {
                    if let Some(seg) = p.as_os_str().to_str() {
                        out.push('/');
                        encode_uri_component_into(seg, &mut out);
                    }
                }
            }
        }
    }

    Ok(out)
}

/// Converts a `file://` URI back into a local filesystem `PathBuf` (`vlc_uri2path`).
pub fn vlc_uri2path(uri: &str) -> Option<PathBuf> {
    let scheme_sep = uri.find("://")?;
    let scheme = &uri[..scheme_sep];
    if scheme.contains('/') || !scheme.eq_ignore_ascii_case("file") {
        return None;
    }

    let after_scheme = &uri[scheme_sep + 3..];
    let end = after_scheme.find(['?', '#']).unwrap_or(after_scheme.len());
    let decoded = percent_decode(&after_scheme[..end])?;

    if decoded.starts_with(' ') {
        return None;
    }

    // Windows drive URI: `/C:/...`
    let dec_bytes = decoded.as_bytes();
    if dec_bytes.len() >= 4
        && dec_bytes[0] == b'/'
        && dec_bytes[1].is_ascii_alphabetic()
        && dec_bytes[2] == b':'
        && dec_bytes[3] == b'/'
    {
        if cfg!(windows) {
            return Some(PathBuf::from(decoded[1..].replace('/', "\\")));
        }
        return Some(PathBuf::from(&decoded[1..]));
    }

    if let Some(rest) = decoded.strip_prefix("localhost/") {
        return Some(PathBuf::from(format!("/{rest}")));
    }

    if decoded.starts_with('/') {
        return Some(PathBuf::from(decoded));
    }

    // UNC-style remote host path `file://server/share/...`
    if cfg!(windows) {
        Some(PathBuf::from(format!("\\\\{}", decoded.replace('/', "\\"))))
    } else {
        Some(PathBuf::from(decoded))
    }
}

fn encode_uri_component_into(seg: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &b in seg.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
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
    String::from_utf8(out).ok()
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Self-contained pure-Rust MD5 hasher (RFC 1321) matching `vlc_hash_md5_*`.
struct Md5Hasher {
    state: [u32; 4],
    count_bits: u64,
    buffer: [u8; 64],
    buf_len: usize,
}

impl Md5Hasher {
    const fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476],
            count_bits: 0,
            buffer: [0u8; 64],
            buf_len: 0,
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.count_bits = self.count_bits.wrapping_add((data.len() as u64).wrapping_mul(8));
        let mut offset = 0;

        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if data.len() >= need {
                self.buffer[self.buf_len..64].copy_from_slice(&data[..need]);
                let block = self.buffer;
                Self::compress(&mut self.state, &block);
                self.buf_len = 0;
                offset = need;
            } else {
                self.buffer[self.buf_len..self.buf_len + data.len()].copy_from_slice(data);
                self.buf_len += data.len();
                return;
            }
        }

        while offset + 64 <= data.len() {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[offset..offset + 64]);
            Self::compress(&mut self.state, &block);
            offset += 64;
        }

        if offset < data.len() {
            let rem = data.len() - offset;
            self.buffer[..rem].copy_from_slice(&data[offset..]);
            self.buf_len = rem;
        }
    }

    fn finish_hex(mut self) -> String {
        let total_bits = self.count_bits;
        self.update(&[0x80]);

        if self.buf_len > 56 {
            for b in &mut self.buffer[self.buf_len..64] {
                *b = 0;
            }
            let block = self.buffer;
            Self::compress(&mut self.state, &block);
            self.buf_len = 0;
        }

        for b in &mut self.buffer[self.buf_len..56] {
            *b = 0;
        }
        self.buffer[56..64].copy_from_slice(&total_bits.to_le_bytes());
        let block = self.buffer;
        Self::compress(&mut self.state, &block);

        let mut hex = String::with_capacity(32);
        for word in self.state {
            for byte in word.to_le_bytes() {
                use std::fmt::Write as _;
                let _ = write!(&mut hex, "{byte:02x}");
            }
        }
        hex
    }

    fn compress(state: &mut [u32; 4], block: &[u8; 64]) {
        const S: [u32; 64] = [
            7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, //
            5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, //
            4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, //
            6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
        ];
        const K: [u32; 64] = [
            0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
            0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
            0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
            0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
            0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
            0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
            0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
            0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
            0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
            0xeb86d391,
        ];

        let mut m = [0u32; 16];
        for (i, chunk) in block.chunks_exact(4).enumerate() {
            m[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }

        let [mut a, mut b, mut c, mut d] = *state;

        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a
                .wrapping_add(f)
                .wrapping_add(K[i])
                .wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }
}

/// Ensures the art cache directory exists (`ArtCacheCreateDir`).
pub fn art_cache_create_dir(dir: &Path) -> VlcResult<()> {
    fs::create_dir_all(dir).map_err(|e| VlcError::Io(format!("{}: {e}", dir.display())))
}

/// Returns `true` if `art_url` starts with `"attachment://"` (`ArtUrlIsAttachment`).
pub fn art_url_is_attachment(art_url: Option<&str>) -> bool {
    art_url.is_some_and(|u| u.starts_with(ATTACHMENT_SCHEME))
}

/// Computes the item-scoped attachment cache directory path (`ArtCacheGetAttachmentDirPath`):
/// `<cache_dir>/art/arturl/attachment-<md5("attachment://" + (uri | title))>`.
pub fn art_cache_get_attachment_dir_path(
    cache_dir: &Path,
    title: Option<&str>,
    uri: Option<&str>,
) -> Option<PathBuf> {
    if is_empty_str(uri) && is_empty_str(title) {
        return None;
    }

    let mut md5 = Md5Hasher::new();
    md5.update(ATTACHMENT_SCHEME.as_bytes());
    if let Some(u) = uri.filter(|s| !s.is_empty()) {
        md5.update(u.as_bytes());
    } else if let Some(t) = title {
        md5.update(t.as_bytes());
    }
    let hash = md5.finish_hex();

    Some(
        cache_dir
            .join("art")
            .join("arturl")
            .join(format!("attachment-{hash}")),
    )
}

/// Resolves the item-scoped attachment cache directory for `item` (`ArtCacheAttachmentPath`).
pub fn art_cache_attachment_path(cache_dir: &Path, item: &ArtInputItem) -> Option<PathBuf> {
    let guard = item.inner.lock().ok()?;
    let title = guard
        .meta
        .as_ref()
        .and_then(|m| m.get(META_TITLE))
        .or(guard.name.as_deref());
    let uri = guard.uri.as_deref();
    art_cache_get_attachment_dir_path(cache_dir, title, uri)
}

/// Computes the cache directory path for an item's artwork (`ArtCacheGetDirPath`).
///
/// - When `art_url` is not `"attachment://"` and both `artist` and `album` are non-empty:
///   `<cache_dir>/art/artistalbum/<artist_sanitized>/<date_sanitized_or_0000>/<album_sanitized>`.
/// - Otherwise:
///   `<cache_dir>/art/arturl/<md5(art_url + (uri_if_attachment | title))>`.
pub fn art_cache_get_dir_path(
    cache_dir: &Path,
    art_url: Option<&str>,
    artist: Option<&str>,
    album: Option<&str>,
    date: Option<&str>,
    title: Option<&str>,
    uri: Option<&str>,
) -> Option<PathBuf> {
    if !art_url_is_attachment(art_url) && !is_empty_str(artist) && !is_empty_str(album) {
        let album_sanitized = filename_sanitize(album?);
        let artist_sanitized = filename_sanitize(artist?);
        let date_sanitized = match date {
            Some(d) if !d.is_empty() => filename_sanitize(d),
            _ => "0000".to_string(),
        };

        Some(
            cache_dir
                .join("art")
                .join("artistalbum")
                .join(artist_sanitized)
                .join(date_sanitized)
                .join(album_sanitized),
        )
    } else {
        // If artist or album are missing, cache by art download URL.
        // Embedded artwork ("attachment://") must stay item-specific even when
        // metadata matches across different tracks.
        let mut md5 = Md5Hasher::new();
        md5.update(art_url.unwrap_or("").as_bytes());
        if art_url_is_attachment(art_url) {
            if let Some(u) = uri.filter(|s| !s.is_empty()) {
                md5.update(u.as_bytes());
            } else if let Some(t) = title.filter(|s| !s.is_empty()) {
                md5.update(t.as_bytes());
            }
        } else if let Some(t) = title.filter(|s| !s.is_empty()) {
            md5.update(t.as_bytes());
        }
        let hash = md5.finish_hex();

        Some(cache_dir.join("art").join("arturl").join(hash))
    }
}

/// Computes the artwork cache directory for an `ArtInputItem` (`ArtCachePath`).
pub fn art_cache_path(cache_dir: &Path, item: &ArtInputItem) -> Option<PathBuf> {
    let mut guard = item.inner.lock().ok()?;
    if guard.meta.is_none() {
        guard.meta = Some(VlcMeta::new());
    }

    let artist = guard.meta.as_ref().and_then(|m| m.get(META_ARTIST)).map(str::to_owned);
    let album = guard.meta.as_ref().and_then(|m| m.get(META_ALBUM)).map(str::to_owned);
    let art_url = guard
        .meta
        .as_ref()
        .and_then(|m| m.get(META_ARTWORK_URL))
        .map(str::to_owned);
    let title = guard
        .meta
        .as_ref()
        .and_then(|m| m.get(META_TITLE))
        .map(str::to_owned)
        .or_else(|| guard.name.clone());
    let date = guard.meta.as_ref().and_then(|m| m.get(META_DATE)).map(str::to_owned);
    let uri = guard.uri.clone();
    drop(guard);

    if (is_empty_str(artist.as_deref()) || is_empty_str(album.as_deref())) && art_url.is_none() {
        return None;
    }

    art_cache_get_dir_path(
        cache_dir,
        art_url.as_deref(),
        artist.as_deref(),
        album.as_deref(),
        date.as_deref(),
        title.as_deref(),
        uri.as_deref(),
    )
}

/// Ensures the cache directory for `item` exists and returns `<dir>/art<ext>` (`ArtCacheName`).
pub fn art_cache_name(
    cache_dir: &Path,
    item: &ArtInputItem,
    ext_type: Option<&str>,
) -> Option<PathBuf> {
    let dir_path = art_cache_path(cache_dir, item)?;
    art_cache_name_from_dir_path(&dir_path, ext_type)
}

/// Ensures `dir_path` exists and returns `<dir_path>/art<sanitized_ext>` (`ArtCacheNameFromDirPath`).
pub fn art_cache_name_from_dir_path(dir_path: &Path, ext_type: Option<&str>) -> Option<PathBuf> {
    let _ = art_cache_create_dir(dir_path);
    let ext = filename_sanitize(ext_type.unwrap_or(""));
    Some(dir_path.join(format!("art{ext}")))
}

/// Joins `dir` and `name` (`ArtCacheFilePath`).
pub fn art_cache_file_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
}

/// Reads the first line (trimmed of trailing `\r`/`\n`) from a cache `arturl` file (`ArtCacheReadUriFromFile`).
pub fn art_cache_read_uri_from_file(file: &Path) -> Option<String> {
    let fd = File::open(file).ok()?;
    let mut reader = BufReader::new(fd);
    let mut line = String::new();
    let bytes = reader.read_line(&mut line).ok()?;
    if bytes == 0 {
        return None;
    }
    if line.len() > MAX_CACHE_URI_LEN {
        line.truncate(MAX_CACHE_URI_LEN);
    }
    while line.ends_with('\n') || line.ends_with('\r') {
        line.pop();
    }
    if line.is_empty() {
        None
    } else {
        Some(line)
    }
}

/// Reads the cached URI from `<dir>/arturl` (`ArtCacheReadUriFromDirPath`).
pub fn art_cache_read_uri_from_dir_path(dir: &Path) -> Option<String> {
    let file = art_cache_file_path(dir, "arturl");
    art_cache_read_uri_from_file(&file)
}

/// Writes `uri` into `file` (`ArtCacheWriteUriToFile`).
pub fn art_cache_write_uri_to_file(file: &Path, uri: &str) -> VlcResult<()> {
    let mut f = File::create(file).map_err(|e| VlcError::Io(format!("{}: {e}", file.display())))?;
    f.write_all(uri.as_bytes())
        .map_err(|e| VlcError::Io(format!("Error writing {}: {e}", file.display())))?;
    f.flush()
        .map_err(|e| VlcError::Io(format!("Error flushing {}: {e}", file.display())))?;
    Ok(())
}

/// Computes the content-addressed attachment blob directory (`ArtCacheGetAttachmentBlobDirPath`):
/// `<cache_dir>/art/artblob/<md5(data)>`.
pub fn art_cache_get_attachment_blob_dir_path(cache_dir: &Path, data: &[u8]) -> PathBuf {
    let mut md5 = Md5Hasher::new();
    md5.update(data);
    let hash = md5.finish_hex();
    cache_dir.join("art").join("artblob").join(hash)
}

/// Searches `dir` for a file whose name starts with `"art"` and returns its `file://` URI (`ArtCacheUriInPath`).
pub fn art_cache_uri_in_path(dir: &Path) -> Option<String> {
    let entries = fs::read_dir(dir).ok()?;
    let mut candidates: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        if let Some(name_str) = name.to_str() {
            if name_str.starts_with("art") {
                candidates.push(entry.path());
            }
        }
    }
    candidates.sort();
    for path in candidates {
        if let Ok(uri) = vlc_path2uri(&path, Some("file")) {
            return Some(uri);
        }
    }
    None
}

fn art_cache_find_in_path(item: &ArtInputItem, dir: Option<&Path>) -> VlcResult<()> {
    let Some(dir) = dir else {
        return Err(VlcError::NotFound("art cache directory not resolved".to_string()));
    };
    let Some(uri) = art_cache_uri_in_path(dir) else {
        return Err(VlcError::NotFound(format!(
            "no cached art found in {}",
            dir.display()
        )));
    };
    item.set_art_url(uri);
    Ok(())
}

fn art_cache_find_attachment(cache_dir: &Path, item: &ArtInputItem) -> VlcResult<()> {
    let path = art_cache_attachment_path(cache_dir, item);
    if let Some(ref dir) = path {
        if let Some(uri) = art_cache_read_uri_from_dir_path(dir) {
            item.set_art_url(uri);
            return Ok(());
        }
    }
    art_cache_find_in_path(item, path.as_deref())
}

/// Finds cached artwork for `item` and updates its `Artwork URL` metadata (`input_FindArtInCache`).
///
/// Probes the item-scoped attachment cache first (even before metadata repopulates
/// the current `attachment://` URL), then falls back to the artist/album or URL cache.
pub fn input_find_art_in_cache(item: &ArtInputItem, cache_dir: Option<&Path>) -> VlcResult<()> {
    let cache_dir = resolve_cache_dir(cache_dir)?;
    if art_cache_find_attachment(&cache_dir, item).is_ok() {
        return Ok(());
    }
    let path = art_cache_path(&cache_dir, item);
    art_cache_find_in_path(item, path.as_deref())
}

/// Computes the per-UID cache directory (`GetDirByItemUIDs`): `<cache_dir>/by-iiuid/<uid>`.
pub fn get_dir_by_item_uids(cache_dir: &Path, uid: &str) -> PathBuf {
    cache_dir.join("by-iiuid").join(uid)
}

/// Finds cached artwork using the item's `("uid", "md5")` info entry (`input_FindArtInCacheUsingItemUID`).
pub fn input_find_art_in_cache_using_item_uid(
    item: &ArtInputItem,
    cache_dir: Option<&Path>,
) -> VlcResult<()> {
    let uid = item.get_info(INFO_CATEGORY_UID, INFO_KEY_MD5);
    let Some(uid) = uid.filter(|s| !s.is_empty()) else {
        return Err(VlcError::NotFound("input item has no uid/md5".to_string()));
    };

    let cache_dir = resolve_cache_dir(cache_dir)?;
    let by_uid_dir = get_dir_by_item_uids(&cache_dir, &uid);
    let by_uid_file = art_cache_file_path(&by_uid_dir, "arturl");
    if let Some(uri) = art_cache_read_uri_from_file(&by_uid_file) {
        item.set_art_url(uri);
        return Ok(());
    }

    Err(VlcError::NotFound(format!(
        "no cached arturl for item uid {uid}"
    )))
}

/// Persists artwork bytes `data` into the VLC art cache and updates `item`'s `Artwork URL`
/// (`input_SaveArt`).
///
/// Returns the resulting `file://` URI on success.
pub fn input_save_art(
    item: &ArtInputItem,
    data: &[u8],
    ext_type: Option<&str>,
    cache_dir: Option<&Path>,
) -> VlcResult<String> {
    let cache_dir = resolve_cache_dir(cache_dir)?;
    let art_url = item.get_art_url();
    let is_attachment = art_url_is_attachment(art_url.as_deref());

    let mut attachment_dir: Option<PathBuf> = None;
    let mut attachment_urlfile: Option<PathBuf> = None;
    let mut existing_uri: Option<String> = None;
    let filename: Option<PathBuf>;

    if is_attachment {
        let att_dir = art_cache_attachment_path(&cache_dir, item);
        if let Some(ref d) = att_dir {
            attachment_urlfile = Some(art_cache_file_path(d, "arturl"));
        }
        attachment_dir = att_dir;

        let blob_dir = art_cache_get_attachment_blob_dir_path(&cache_dir, data);
        if let Some(uri) = art_cache_uri_in_path(&blob_dir) {
            filename = vlc_uri2path(&uri);
            existing_uri = Some(uri);
        } else {
            filename = art_cache_name_from_dir_path(&blob_dir, ext_type);
        }
    } else {
        filename = art_cache_name(&cache_dir, item, ext_type);
    }

    let filename = filename
        .ok_or_else(|| VlcError::Generic("could not determine art cache filename".to_string()))?;

    let uri = match existing_uri {
        Some(u) => u,
        None => vlc_path2uri(&filename, Some("file"))?,
    };

    // Check if we already dumped it
    if !filename.exists() {
        let mut f = File::create(&filename)
            .map_err(|e| VlcError::Io(format!("{}: {e}", filename.display())))?;
        if let Err(e) = f.write_all(data).and_then(|()| f.flush()) {
            drop(f);
            let _ = fs::remove_file(&filename);
            return Err(VlcError::Io(format!("{}: {e}", filename.display())));
        }
    }

    if is_attachment {
        if let (Some(att_dir), Some(att_urlfile)) = (attachment_dir, attachment_urlfile) {
            let _ = art_cache_create_dir(&att_dir);
            let _ = art_cache_write_uri_to_file(&att_urlfile, &uri);
        }
    }

    item.set_art_url(&uri);

    if let Some(uid) = item.get_info(INFO_CATEGORY_UID, INFO_KEY_MD5).filter(|s| !s.is_empty()) {
        let by_uid_dir = get_dir_by_item_uids(&cache_dir, &uid);
        let by_uid_file = art_cache_file_path(&by_uid_dir, "arturl");
        let _ = art_cache_create_dir(&by_uid_dir);
        let _ = art_cache_write_uri_to_file(&by_uid_file, &uri);
    }

    Ok(uri)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_cache_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "vlc_rust_art_test_{tag}_{}_{}",
            std::process::id(),
            nanos
        ));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn test_filename_sanitize_and_attachment_detection() {
        assert_eq!(filename_sanitize("."), "_");
        assert_eq!(filename_sanitize(".."), "__");
        assert_eq!(filename_sanitize("  AC/DC: Live?  "), "__AC_DC_ Live___");
        assert_eq!(filename_sanitize("a\x07b<c>d|e*f\"g"), "a_b_c_d_e_f_g");

        assert!(art_url_is_attachment(Some("attachment://0")));
        assert!(!art_url_is_attachment(Some("https://example.com/art.jpg")));
        assert!(!art_url_is_attachment(None));
    }

    #[test]
    fn test_md5_and_cache_dir_paths() {
        let mut h = Md5Hasher::new();
        h.update(b"attachment://file:///music/track1.flac");
        let digest = h.finish_hex();
        assert_eq!(digest.len(), 32);

        let mut rfc = Md5Hasher::new();
        rfc.update(b"abc");
        assert_eq!(rfc.finish_hex(), "900150983cd24fb0d6963f7d28e17f72");

        let root = Path::new("/cache/vlc");
        let artist_album_dir = art_cache_get_dir_path(
            root,
            Some("https://example.com/cover.png"),
            Some("Miles Davis"),
            Some("Kind of Blue"),
            None,
            Some("So What"),
            None,
        )
        .expect("artist/album path");
        assert_eq!(
            artist_album_dir,
            root.join("art")
                .join("artistalbum")
                .join("Miles Davis")
                .join("0000")
                .join("Kind of Blue")
        );

        let att_dir_1 = art_cache_get_attachment_dir_path(
            root,
            Some("Track"),
            Some("file:///a.mp3"),
        )
        .unwrap();
        let att_dir_2 = art_cache_get_attachment_dir_path(
            root,
            Some("Track"),
            Some("file:///b.mp3"),
        )
        .unwrap();
        assert_ne!(att_dir_1, att_dir_2);
    }

    #[test]
    fn test_save_and_find_art_for_artist_album_and_uid() {
        let cache = make_temp_cache_dir("artist_album");

        let item = ArtInputItem::new(Some("Track 1"), Some("file:///music/t1.mp3"));
        item.set_meta(META_ARTIST, "Artist/One");
        item.set_meta(META_ALBUM, "Album:Two");
        item.set_meta(META_DATE, "2024");
        item.set_info(INFO_CATEGORY_UID, INFO_KEY_MD5, "deadbeefcafebabe");

        let saved_uri = input_save_art(&item, b"\x89PNG\r\n\x1a\nDATA", Some(".png"), Some(&cache))
            .expect("save art");
        assert!(saved_uri.starts_with("file:///"));

        // Clear artwork URL and verify cache lookup restores it
        let item2 = ArtInputItem::new(Some("Track 1"), Some("file:///music/t1.mp3"));
        item2.set_meta(META_ARTIST, "Artist/One");
        item2.set_meta(META_ALBUM, "Album:Two");
        item2.set_meta(META_DATE, "2024");
        input_find_art_in_cache(&item2, Some(&cache)).expect("find art in cache");
        assert_eq!(item2.get_art_url().as_deref(), Some(saved_uri.as_str()));

        // Verify lookup by UID
        let item3 = ArtInputItem::new(None::<&str>, None::<&str>);
        item3.set_info(INFO_CATEGORY_UID, INFO_KEY_MD5, "deadbeefcafebabe");
        input_find_art_in_cache_using_item_uid(&item3, Some(&cache)).expect("find art by uid");
        assert_eq!(item3.get_art_url().as_deref(), Some(saved_uri.as_str()));

        let _ = fs::remove_dir_all(&cache);
    }

    #[test]
    fn test_save_and_find_attachment_art_dedup_blob() {
        let cache = make_temp_cache_dir("attachment");
        let blob = b"\xff\xd8\xff\xe0JPEG_BYTES";

        let item_a = ArtInputItem::new(Some("Song A"), Some("file:///music/a.flac"));
        item_a.set_art_url("attachment://0");
        let uri_a = input_save_art(&item_a, blob, Some(".jpg"), Some(&cache)).expect("save A");

        let item_b = ArtInputItem::new(Some("Song B"), Some("file:///music/b.flac"));
        item_b.set_art_url("attachment://0");
        let uri_b = input_save_art(&item_b, blob, Some(".jpg"), Some(&cache)).expect("save B");

        // Identical embedded artwork blobs share the content-addressed artblob file
        assert_eq!(uri_a, uri_b);

        // Fresh item without Artwork URL populated yet still finds item-scoped attachment art
        let lookup_a = ArtInputItem::new(Some("Song A"), Some("file:///music/a.flac"));
        input_find_art_in_cache(&lookup_a, Some(&cache)).expect("find attachment art");
        assert_eq!(lookup_a.get_art_url().as_deref(), Some(uri_a.as_str()));

        let _ = fs::remove_dir_all(&cache);
    }
}
