//! Pure-Rust port of `videolan/vlc` header `src/preparser/art.h`.
//!
//! Upstream provenance:
//! - File: `src/preparser/art.h`
//! - Copyright (C) 1999-2008 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>, Clément Stenac <zorglub@videolan.org>
//! - License: LGPL-2.1-or-later

use std::collections::HashMap;

use crate::prelude::*;

/// Upstream header guard constant (`#define _INPUT_ART_H 1`).
pub const INPUT_ART_H: i32 = 1;

/// URI scheme prefix used by VLC for demuxer-embedded artwork attachments.
pub const ATTACHMENT_URL_PREFIX: &str = "attachment://";

/// Metadata field keys used by the artwork cache contract.
pub const META_TITLE: &str = "Title";
pub const META_ARTIST: &str = "Artist";
pub const META_ALBUM: &str = "Album";
pub const META_DATE: &str = "Date";
pub const META_ARTWORK_URL: &str = "ArtworkURL";

/// Diagnostic context mirroring the `vlc_object_t *` parameter of `input_SaveArt`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArtObjectContext {
    pub logs: Vec<String>,
}

impl ArtObjectContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("dbg: {}", msg.into()));
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("err: {}", msg.into()));
    }
}

/// C-style alias matching `vlc_object_t` in `src/preparser/art.h`.
pub type vlc_object_t = ArtObjectContext;

/// Pure-Rust representation of `input_item_t` fields relevant to `src/preparser/art.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArtInputItem {
    pub uri: String,
    pub name: String,
    pub meta: VlcMeta,
    pub info: HashMap<(String, String), String>,
}

impl ArtInputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            meta: VlcMeta::new(),
            info: HashMap::new(),
        }
    }

    pub fn art_url(&self) -> Option<&str> {
        self.meta.get(META_ARTWORK_URL)
    }

    pub fn set_art_url(&mut self, url: impl Into<String>) {
        self.meta.set(META_ARTWORK_URL, url);
    }

    pub fn title_or_name(&self) -> &str {
        match self.meta.get(META_TITLE) {
            Some(title) if !title.is_empty() => title,
            _ => &self.name,
        }
    }

    pub fn get_info(&self, category: &str, name: &str) -> Option<&str> {
        self.info
            .get(&(category.to_string(), name.to_string()))
            .map(|s| s.as_str())
    }

    pub fn set_info(
        &mut self,
        category: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) {
        self.info
            .insert((category.into(), name.into()), value.into());
    }
}

/// C-style alias matching `input_item_t` in `src/preparser/art.h`.
pub type input_item_t = ArtInputItem;

/// Returns `true` when `art_url` points to an embedded `attachment://` resource.
pub fn art_url_is_attachment(art_url: Option<&str>) -> bool {
    matches!(art_url, Some(url) if url.starts_with(ATTACHMENT_URL_PREFIX))
}

/// Sanitizes a filename/path component for artwork cache directories and extensions.
pub fn sanitize_art_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_control()
            || matches!(
                ch,
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
            )
        {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "_".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Cache lookup key classes corresponding to VLC's artwork cache hierarchy.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum ArtCacheKey {
    Attachment {
        scope: String,
    },
    ArtistAlbum {
        artist: String,
        date: String,
        album: String,
    },
    ArtUrl {
        url_and_scope: String,
    },
    ItemUid {
        uid_md5: String,
    },
}

/// Stored artwork payload and resolved cache URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedArtEntry {
    pub uri: String,
    pub art_type: Option<String>,
    pub data: Vec<u8>,
}

/// Contract corresponding to the three public functions declared in `src/preparser/art.h`.
pub trait ArtCacheBackend {
    /// Looks up cached artwork for `item` using attachment scope, artist/album, or art URL.
    fn find_art_in_cache(&mut self, item: &mut ArtInputItem) -> VlcResult<()>;

    /// Looks up cached artwork for `item` using its `("uid", "md5")` info key.
    fn find_art_in_cache_using_item_uid(&mut self, item: &mut ArtInputItem) -> VlcResult<()>;

    /// Persists artwork `data` with optional extension/type `art_type` and updates `item`'s art URL.
    fn save_art(
        &mut self,
        obj: Option<&mut ArtObjectContext>,
        item: &mut ArtInputItem,
        data: &[u8],
        art_type: Option<&str>,
    ) -> VlcResult<()>;
}

/// Deterministic 64-bit FNV-1a digest used to derive pure-Rust blob/cache identifiers.
fn fnv1a_hex(parts: &[&str]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        for &byte in part.as_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}

fn fnv1a_bytes_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn attachment_scope(item: &ArtInputItem) -> Option<String> {
    if !item.uri.is_empty() {
        Some(item.uri.clone())
    } else {
        let title = item.title_or_name();
        if !title.is_empty() {
            Some(title.to_string())
        } else {
            None
        }
    }
}

fn resolve_primary_cache_key(item: &ArtInputItem) -> Option<ArtCacheKey> {
    let artist = item.meta.get(META_ARTIST).unwrap_or("");
    let album = item.meta.get(META_ALBUM).unwrap_or("");
    let art_url = item.art_url();
    let date = item.meta.get(META_DATE).unwrap_or("");
    let title = item.title_or_name();

    if (artist.is_empty() || album.is_empty()) && art_url.is_none_or(|u| u.is_empty()) {
        return None;
    }

    if !art_url_is_attachment(art_url) && !artist.is_empty() && !album.is_empty() {
        let sanitized_artist = sanitize_art_component(artist);
        let sanitized_album = sanitize_art_component(album);
        let sanitized_date = if date.is_empty() {
            "0000".to_string()
        } else {
            sanitize_art_component(date)
        };
        return Some(ArtCacheKey::ArtistAlbum {
            artist: sanitized_artist,
            date: sanitized_date,
            album: sanitized_album,
        });
    }

    let url = art_url.unwrap_or("");
    let scope_tail = if art_url_is_attachment(art_url) {
        if !item.uri.is_empty() {
            item.uri.as_str()
        } else {
            title
        }
    } else {
        title
    };
    Some(ArtCacheKey::ArtUrl {
        url_and_scope: fnv1a_hex(&[url, scope_tail]),
    })
}

/// Self-contained pure-Rust in-memory artwork cache implementing `ArtCacheBackend`.
#[derive(Debug, Clone, Default)]
pub struct MemoryArtCache {
    key_to_uri: HashMap<ArtCacheKey, String>,
    blobs_by_uri: HashMap<String, CachedArtEntry>,
}

impl MemoryArtCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_blob(&self, uri: &str) -> Option<&CachedArtEntry> {
        self.blobs_by_uri.get(uri)
    }

    pub fn len(&self) -> usize {
        self.blobs_by_uri.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blobs_by_uri.is_empty()
    }
}

impl ArtCacheBackend for MemoryArtCache {
    fn find_art_in_cache(&mut self, item: &mut ArtInputItem) -> VlcResult<()> {
        if let Some(scope) = attachment_scope(item) {
            let att_key = ArtCacheKey::Attachment {
                scope: fnv1a_hex(&[ATTACHMENT_URL_PREFIX, &scope]),
            };
            if let Some(uri) = self.key_to_uri.get(&att_key) {
                item.set_art_url(uri.clone());
                return Ok(());
            }
        }

        if let Some(key) = resolve_primary_cache_key(item) {
            if let Some(uri) = self.key_to_uri.get(&key) {
                item.set_art_url(uri.clone());
                return Ok(());
            }
        }

        Err(VlcError::NotFound("art not found in cache".to_string()))
    }

    fn find_art_in_cache_using_item_uid(&mut self, item: &mut ArtInputItem) -> VlcResult<()> {
        let Some(uid) = item.get_info("uid", "md5") else {
            return Err(VlcError::NotFound("item uid not set".to_string()));
        };
        if uid.is_empty() {
            return Err(VlcError::NotFound("item uid is empty".to_string()));
        }

        let key = ArtCacheKey::ItemUid {
            uid_md5: uid.to_string(),
        };
        if let Some(uri) = self.key_to_uri.get(&key) {
            item.set_art_url(uri.clone());
            return Ok(());
        }

        Err(VlcError::NotFound(format!(
            "art not found for uid {uid}"
        )))
    }

    fn save_art(
        &mut self,
        mut obj: Option<&mut ArtObjectContext>,
        item: &mut ArtInputItem,
        data: &[u8],
        art_type: Option<&str>,
    ) -> VlcResult<()> {
        let is_attachment = art_url_is_attachment(item.art_url());
        let ext = art_type
            .filter(|s| !s.is_empty())
            .map(sanitize_art_component);
        let ext_suffix = ext.as_deref().unwrap_or("");

        let (primary_key, blob_uri) = if is_attachment {
            let scope = attachment_scope(item).ok_or_else(|| {
                VlcError::InvalidArg("attachment item requires uri or title".to_string())
            })?;
            let att_key = ArtCacheKey::Attachment {
                scope: fnv1a_hex(&[ATTACHMENT_URL_PREFIX, &scope]),
            };
            let blob_digest = fnv1a_bytes_hex(data);
            let uri = format!("file:///art/artblob/{blob_digest}/art{ext_suffix}");
            (att_key, uri)
        } else {
            let key = resolve_primary_cache_key(item).ok_or_else(|| {
                VlcError::InvalidArg(
                    "item requires artist+album or artwork url to save art".to_string(),
                )
            })?;
            let uri = match &key {
                ArtCacheKey::ArtistAlbum {
                    artist,
                    date,
                    album,
                } => format!("file:///art/artistalbum/{artist}/{date}/{album}/art{ext_suffix}"),
                ArtCacheKey::ArtUrl { url_and_scope } => {
                    format!("file:///art/arturl/{url_and_scope}/art{ext_suffix}")
                }
                ArtCacheKey::Attachment { scope } => {
                    format!("file:///art/arturl/attachment-{scope}/art{ext_suffix}")
                }
                ArtCacheKey::ItemUid { uid_md5 } => {
                    format!("file:///art/by-iiuid/{uid_md5}/art{ext_suffix}")
                }
            };
            (key, uri)
        };

        self.blobs_by_uri
            .entry(blob_uri.clone())
            .or_insert_with(|| CachedArtEntry {
                uri: blob_uri.clone(),
                art_type: ext,
                data: data.to_vec(),
            });

        self.key_to_uri.insert(primary_key, blob_uri.clone());

        if let Some(ctx) = obj.as_deref_mut() {
            ctx.msg_dbg(format!("album art saved to {blob_uri}"));
        }

        item.set_art_url(blob_uri.clone());

        if let Some(uid) = item.get_info("uid", "md5") {
            if !uid.is_empty() {
                self.key_to_uri.insert(
                    ArtCacheKey::ItemUid {
                        uid_md5: uid.to_string(),
                    },
                    blob_uri,
                );
            }
        }

        Ok(())
    }
}

/// Port of `int input_FindArtInCache( input_item_t * )` from `src/preparser/art.h`.
pub fn input_FindArtInCache<C: ArtCacheBackend>(
    cache: &mut C,
    item: &mut ArtInputItem,
) -> VlcResult<()> {
    cache.find_art_in_cache(item)
}

/// Port of `int input_FindArtInCacheUsingItemUID( input_item_t * )` from `src/preparser/art.h`.
pub fn input_FindArtInCacheUsingItemUID<C: ArtCacheBackend>(
    cache: &mut C,
    item: &mut ArtInputItem,
) -> VlcResult<()> {
    cache.find_art_in_cache_using_item_uid(item)
}

/// Port of `int input_SaveArt( vlc_object_t *, input_item_t *, const void *, size_t, const char *psz_type )`
/// from `src/preparser/art.h`.
pub fn input_SaveArt<C: ArtCacheBackend>(
    cache: &mut C,
    obj: Option<&mut ArtObjectContext>,
    item: &mut ArtInputItem,
    data: &[u8],
    art_type: Option<&str>,
) -> VlcResult<()> {
    cache.save_art(obj, item, data, art_type)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_helpers_match_header_contract() {
        assert_eq!(INPUT_ART_H, 1);
        assert!(art_url_is_attachment(Some("attachment://0")));
        assert!(!art_url_is_attachment(Some("https://example.com/cover.jpg")));
        assert!(!art_url_is_attachment(None));
        assert_eq!(sanitize_art_component("AC/DC: Live*"), "AC_DC_ Live_");
        assert_eq!(sanitize_art_component(".."), "_");
    }

    #[test]
    fn save_and_find_art_by_artist_album() {
        let mut cache = MemoryArtCache::new();
        let mut ctx = ArtObjectContext::new();
        let mut item = ArtInputItem::new("file:///music/track1.flac", "Track 1");
        item.meta.set(META_ARTIST, "Artist/Name");
        item.meta.set(META_ALBUM, "Album Title");
        item.meta.set(META_DATE, "2024");

        let jpeg_bytes = b"\xff\xd8\xff\xe0TESTJPEG";
        input_SaveArt(&mut cache, Some(&mut ctx), &mut item, jpeg_bytes, Some(".jpg"))
            .expect("save_art should succeed");

        let saved_url = item.art_url().expect("art URL should be populated").to_string();
        assert!(saved_url.ends_with("/art.jpg"));
        assert_eq!(ctx.logs.len(), 1);
        assert_eq!(cache.get_blob(&saved_url).unwrap().data, jpeg_bytes);

        let mut query_item = ArtInputItem::new("file:///music/track2.flac", "Track 2");
        query_item.meta.set(META_ARTIST, "Artist/Name");
        query_item.meta.set(META_ALBUM, "Album Title");
        query_item.meta.set(META_DATE, "2024");

        input_FindArtInCache(&mut cache, &mut query_item)
            .expect("find_art_in_cache should hit");
        assert_eq!(query_item.art_url(), Some(saved_url.as_str()));
    }

    #[test]
    fn attachment_art_stays_item_scoped_and_deduplicates_blobs() {
        let mut cache = MemoryArtCache::new();
        let payload = b"\x89PNG\r\n\x1a\nEMBEDDED";

        let mut item_a = ArtInputItem::new("file:///a.mkv", "Episode A");
        item_a.meta.set(META_ARTIST, "Shared Artist");
        item_a.meta.set(META_ALBUM, "Shared Album");
        item_a.set_art_url("attachment://cover.png");

        input_SaveArt(&mut cache, None, &mut item_a, payload, Some(".png"))
            .expect("saving attachment art for item A should succeed");

        let mut item_b = ArtInputItem::new("file:///b.mkv", "Episode B");
        item_b.meta.set(META_ARTIST, "Shared Artist");
        item_b.meta.set(META_ALBUM, "Shared Album");

        // Item B must not inherit Item A's embedded attachment artwork.
        let miss = input_FindArtInCache(&mut cache, &mut item_b);
        assert!(matches!(miss, Err(VlcError::NotFound(_))));

        // Saving identical payload for item B deduplicates the stored blob while creating B's entry.
        item_b.set_art_url("attachment://cover.png");
        input_SaveArt(&mut cache, None, &mut item_b, payload, Some(".png"))
            .expect("saving attachment art for item B should succeed");
        assert_eq!(cache.len(), 1);
        assert_eq!(item_a.art_url(), item_b.art_url());
    }

    #[test]
    fn save_and_find_art_using_item_uid() {
        let mut cache = MemoryArtCache::new();
        let mut item = ArtInputItem::new("file:///unknown.mp3", "Unknown");
        item.set_art_url("https://cdn.example.com/art.webp");
        item.set_info("uid", "md5", "d41d8cd98f00b204e9800998ecf8427e");

        input_SaveArt(&mut cache, None, &mut item, b"WEBP_DATA", Some(".webp"))
            .expect("save_art with UID should succeed");
        let saved = item.art_url().unwrap().to_string();

        let mut lookup = ArtInputItem::new("file:///moved.mp3", "Moved");
        assert!(matches!(
            input_FindArtInCacheUsingItemUID(&mut cache, &mut lookup),
            Err(VlcError::NotFound(_))
        ));

        lookup.set_info("uid", "md5", "d41d8cd98f00b204e9800998ecf8427e");
        input_FindArtInCacheUsingItemUID(&mut cache, &mut lookup)
            .expect("UID cache lookup should succeed");
        assert_eq!(lookup.art_url(), Some(saved.as_str()));
    }
}
