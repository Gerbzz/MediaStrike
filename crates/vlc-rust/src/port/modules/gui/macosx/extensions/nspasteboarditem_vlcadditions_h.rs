//! Pure-Rust port of `videolan/vlc` header
//! `modules/gui/macosx/extensions/NSPasteboardItem+VLCAdditions.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (and compatible with VLC's LGPL-2.1-or-later /
//!   GPL-2.0-or-later dual-licensed codebase)
//!
//! Declares the `VLCAdditions` category on macOS `NSPasteboardItem`, providing
//! factory constructors that serialize `VLCMediaLibraryItemProtocol` objects
//! and `VLCInputItem` URLs/file paths into pasteboard payloads.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Uniform Type Identifier used when archiving `VLCMediaLibraryMediaItem` arrays
/// onto an `NSPasteboardItem`.
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.medialibrary.mediaitem";

/// Standard Cocoa pasteboard type for plain UTF-8 string payloads (`NSPasteboardTypeString`).
pub const NS_PASTEBOARD_TYPE_STRING: &str = "public.utf8-plain-text";

/// Standard Cocoa pasteboard type for URL payloads (`NSPasteboardTypeURL`).
pub const NS_PASTEBOARD_TYPE_URL: &str = "public.url";

/// Standard Cocoa pasteboard type for file URL payloads (`NSPasteboardTypeFileURL`).
pub const NS_PASTEBOARD_TYPE_FILE_URL: &str = "public.file-url";

/// Legacy Cocoa property-list pasteboard type for local file path arrays (`NSFilenamesPboardType`).
pub const NS_FILENAMES_PBOARD_TYPE: &str = "NSFilenamesPboardType";

const ARCHIVE_MAGIC: &[u8; 8] = b"VLCMEDIA";
const ARCHIVE_VERSION: u32 = 1;

/// Value stored for a given pasteboard UTI/type key on [`NsPasteboardItem`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteboardPayload {
    /// Raw archived binary data (`setData:forType:`).
    Data(Vec<u8>),
    /// UTF-8 string value (`setString:forType:`).
    String(String),
    /// String-array property list value (`setPropertyList:forType:`).
    PropertyList(Vec<String>),
}

/// Pure-Rust representation of macOS `NSPasteboardItem`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsPasteboardItem {
    entries: BTreeMap<String, PasteboardPayload>,
}

impl NsPasteboardItem {
    /// Creates an empty pasteboard item.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets raw binary data for `pasteboard_type` (`setData:forType:`).
    pub fn set_data(&mut self, data: Vec<u8>, pasteboard_type: impl Into<String>) {
        self.entries
            .insert(pasteboard_type.into(), PasteboardPayload::Data(data));
    }

    /// Sets a UTF-8 string for `pasteboard_type` (`setString:forType:`).
    pub fn set_string(&mut self, value: impl Into<String>, pasteboard_type: impl Into<String>) {
        self.entries.insert(
            pasteboard_type.into(),
            PasteboardPayload::String(value.into()),
        );
    }

    /// Sets a string-list property list for `pasteboard_type` (`setPropertyList:forType:`).
    pub fn set_property_list(&mut self, list: Vec<String>, pasteboard_type: impl Into<String>) {
        self.entries.insert(
            pasteboard_type.into(),
            PasteboardPayload::PropertyList(list),
        );
    }

    /// Returns the payload associated with `pasteboard_type`, if present.
    pub fn payload_for_type(&self, pasteboard_type: &str) -> Option<&PasteboardPayload> {
        self.entries.get(pasteboard_type)
    }

    /// Returns raw data for `pasteboard_type` if stored as [`PasteboardPayload::Data`].
    pub fn data_for_type(&self, pasteboard_type: &str) -> Option<&[u8]> {
        match self.entries.get(pasteboard_type) {
            Some(PasteboardPayload::Data(bytes)) => Some(bytes.as_slice()),
            _ => None,
        }
    }

    /// Returns string data for `pasteboard_type` if stored as [`PasteboardPayload::String`].
    pub fn string_for_type(&self, pasteboard_type: &str) -> Option<&str> {
        match self.entries.get(pasteboard_type) {
            Some(PasteboardPayload::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Returns property-list strings for `pasteboard_type` if stored as
    /// [`PasteboardPayload::PropertyList`].
    pub fn property_list_for_type(&self, pasteboard_type: &str) -> Option<&[String]> {
        match self.entries.get(pasteboard_type) {
            Some(PasteboardPayload::PropertyList(list)) => Some(list.as_slice()),
            _ => None,
        }
    }

    /// Returns all pasteboard types currently populated on this item.
    pub fn types(&self) -> Vec<&str> {
        self.entries.keys().map(String::as_str).collect()
    }
}

/// Representation of `VLCMediaLibraryMediaItem` yielded when iterating a media library item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub mrl: String,
    pub title: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a media library item descriptor.
    pub fn new(library_id: i64, mrl: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            library_id,
            mrl: mrl.into(),
            title: title.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Forward-declared protocol `@protocol VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItemProtocol {
    /// Invokes `block` for each underlying media item associated with this library object
    /// (`iterateMediaItemsWithBlock:`).
    fn iterate_media_items_with_block(&self, block: &mut dyn FnMut(&VlcMediaLibraryMediaItem));

    /// Convenience helper collecting all iterated media items into a `Vec`.
    fn collect_media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let mut items = Vec::new();
        self.iterate_media_items_with_block(&mut |item| {
            items.push(item.clone());
        });
        items
    }
}

/// Forward-declared class `@class VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    pub mrl: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcInputItem {
    /// Creates a `VlcInputItem` from its MRL string.
    pub fn new(mrl: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            name: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Creates a `VlcInputItem` with an MRL and display name.
    pub fn with_name(mrl: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            name: Some(name.into()),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Rust counterpart of `@interface NSPasteboardItem (VLCAdditions)`.
pub trait NsPasteboardItemVlcAdditions: Sized {
    /// `+ (instancetype)pasteboardItemWithLibraryItem:(id<VLCMediaLibraryItemProtocol>)libraryItem;`
    fn pasteboard_item_with_library_item<T: VlcMediaLibraryItemProtocol + ?Sized>(
        library_item: &T,
    ) -> VlcResult<Self>;

    /// `+ (nullable instancetype)pasteboardItemWithInputItem:(VLCInputItem *)inputItem;`
    fn pasteboard_item_with_input_item(input_item: &VlcInputItem) -> Option<Self>;
}

impl NsPasteboardItemVlcAdditions for NsPasteboardItem {
    fn pasteboard_item_with_library_item<T: VlcMediaLibraryItemProtocol + ?Sized>(
        library_item: &T,
    ) -> VlcResult<Self> {
        let items = library_item.collect_media_items();
        let archived = archive_media_items(&items)?;
        let mut pboard_item = NsPasteboardItem::new();
        pboard_item.set_data(archived, VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI);
        Ok(pboard_item)
    }

    fn pasteboard_item_with_input_item(input_item: &VlcInputItem) -> Option<Self> {
        let parsed = ParsedMrlUrl::parse(&input_item.mrl)?;

        let mut pboard_item = NsPasteboardItem::new();
        pboard_item.set_string(parsed.absolute_string.clone(), NS_PASTEBOARD_TYPE_STRING);
        pboard_item.set_string(
            parsed.absolute_string,
            if parsed.is_file_url {
                NS_PASTEBOARD_TYPE_FILE_URL
            } else {
                NS_PASTEBOARD_TYPE_URL
            },
        );

        if let Some(local_path) = parsed.local_path.filter(|p| !p.is_empty()) {
            pboard_item.set_property_list(vec![local_path], NS_FILENAMES_PBOARD_TYPE);
        }

        Some(pboard_item)
    }
}

impl NsPasteboardItem {
    /// Inherent wrapper for [`NsPasteboardItemVlcAdditions::pasteboard_item_with_library_item`].
    pub fn with_library_item<T: VlcMediaLibraryItemProtocol + ?Sized>(
        library_item: &T,
    ) -> VlcResult<Self> {
        <Self as NsPasteboardItemVlcAdditions>::pasteboard_item_with_library_item(library_item)
    }

    /// Inherent wrapper for [`NsPasteboardItemVlcAdditions::pasteboard_item_with_input_item`].
    pub fn with_input_item(input_item: &VlcInputItem) -> Option<Self> {
        <Self as NsPasteboardItemVlcAdditions>::pasteboard_item_with_input_item(input_item)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedMrlUrl {
    absolute_string: String,
    is_file_url: bool,
    local_path: Option<String>,
}

impl ParsedMrlUrl {
    fn parse(raw: &str) -> Option<Self> {
        if raw.is_empty() || raw.chars().any(char::is_whitespace) {
            return None;
        }

        let (scheme, rest) = raw.split_once("://")?;
        if !is_valid_url_scheme(scheme) || rest.is_empty() {
            return None;
        }

        let is_file_url = scheme.eq_ignore_ascii_case("file");
        let local_path = if is_file_url {
            extract_file_url_path(rest)
        } else {
            None
        };

        Some(Self {
            absolute_string: raw.to_owned(),
            is_file_url,
            local_path,
        })
    }
}

fn is_valid_url_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn extract_file_url_path(after_scheme_slashes: &str) -> Option<String> {
    let without_query_or_frag = after_scheme_slashes
        .split(['?', '#'])
        .next()
        .unwrap_or(after_scheme_slashes);

    let path_part = if let Some(stripped) = without_query_or_frag.strip_prefix("localhost/") {
        format!("/{stripped}")
    } else if without_query_or_frag == "localhost" {
        return None;
    } else if without_query_or_frag.starts_with('/') {
        without_query_or_frag.to_owned()
    } else if let Some((_, path)) = without_query_or_frag.split_once('/') {
        format!("/{path}")
    } else {
        return None;
    };

    percent_decode_utf8(&path_part)
}

fn percent_decode_utf8(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0;

    while idx < bytes.len() {
        if bytes[idx] == b'%' {
            if idx + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_nibble(bytes[idx + 1])?;
            let lo = hex_nibble(bytes[idx + 2])?;
            out.push((hi << 4) | lo);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }

    String::from_utf8(out).ok()
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Serializes media items into the deterministic binary payload stored under
/// [`VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI`].
pub fn archive_media_items(items: &[VlcMediaLibraryMediaItem]) -> VlcResult<Vec<u8>> {
    let count = u32::try_from(items.len())
        .map_err(|_| VlcError::InvalidArg("too many media items to archive".into()))?;

    let mut buf = Vec::new();
    buf.extend_from_slice(ARCHIVE_MAGIC);
    buf.extend_from_slice(&ARCHIVE_VERSION.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());

    for item in items {
        buf.extend_from_slice(&item.library_id.to_le_bytes());
        buf.extend_from_slice(&item.duration.to_le_bytes());
        write_len_prefixed_str(&mut buf, &item.mrl)?;
        write_len_prefixed_str(&mut buf, &item.title)?;

        let mut meta_entries: Vec<(&String, &String)> = item.meta.fields.iter().collect();
        meta_entries.sort_by(|(ka, _), (kb, _)| ka.cmp(kb));
        let meta_count = u32::try_from(meta_entries.len())
            .map_err(|_| VlcError::InvalidArg("too many metadata entries to archive".into()))?;
        buf.extend_from_slice(&meta_count.to_le_bytes());
        for (k, v) in meta_entries {
            write_len_prefixed_str(&mut buf, k)?;
            write_len_prefixed_str(&mut buf, v)?;
        }
    }

    Ok(buf)
}

/// Decodes a payload produced by [`archive_media_items`].
pub fn unarchive_media_items(data: &[u8]) -> VlcResult<Vec<VlcMediaLibraryMediaItem>> {
    let mut cursor = 0usize;

    let magic = read_exact(data, &mut cursor, ARCHIVE_MAGIC.len())?;
    if magic != ARCHIVE_MAGIC {
        return Err(VlcError::InvalidArg("invalid media item archive magic".into()));
    }

    let version = read_u32_le(data, &mut cursor)?;
    if version != ARCHIVE_VERSION {
        return Err(VlcError::Unsupported(format!(
            "unsupported media item archive version: {version}"
        )));
    }

    let count = read_u32_le(data, &mut cursor)? as usize;
    let mut items = Vec::with_capacity(count.min(1024));

    for _ in 0..count {
        let library_id = read_i64_le(data, &mut cursor)?;
        let duration = read_i64_le(data, &mut cursor)?;
        let mrl = read_len_prefixed_str(data, &mut cursor)?;
        let title = read_len_prefixed_str(data, &mut cursor)?;
        let meta_count = read_u32_le(data, &mut cursor)? as usize;

        let mut meta = VlcMeta::new();
        for _ in 0..meta_count {
            let k = read_len_prefixed_str(data, &mut cursor)?;
            let v = read_len_prefixed_str(data, &mut cursor)?;
            meta.set(k, v);
        }

        items.push(VlcMediaLibraryMediaItem {
            library_id,
            mrl,
            title,
            duration,
            meta,
        });
    }

    if cursor != data.len() {
        return Err(VlcError::InvalidArg("trailing bytes in media item archive".into()));
    }

    Ok(items)
}

fn write_len_prefixed_str(buf: &mut Vec<u8>, s: &str) -> VlcResult<()> {
    let len = u32::try_from(s.len())
        .map_err(|_| VlcError::InvalidArg("string exceeds u32 archive limit".into()))?;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
    Ok(())
}

fn read_exact<'a>(data: &'a [u8], cursor: &mut usize, len: usize) -> VlcResult<&'a [u8]> {
    let end = cursor
        .checked_add(len)
        .filter(|&e| e <= data.len())
        .ok_or_else(|| VlcError::InvalidArg("truncated media item archive".into()))?;
    let slice = &data[*cursor..end];
    *cursor = end;
    Ok(slice)
}

fn read_u32_le(data: &[u8], cursor: &mut usize) -> VlcResult<u32> {
    let bytes: [u8; 4] = read_exact(data, cursor, 4)?
        .try_into()
        .map_err(|_| VlcError::InvalidArg("truncated u32 in archive".into()))?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_i64_le(data: &[u8], cursor: &mut usize) -> VlcResult<i64> {
    let bytes: [u8; 8] = read_exact(data, cursor, 8)?
        .try_into()
        .map_err(|_| VlcError::InvalidArg("truncated i64 in archive".into()))?;
    Ok(i64::from_le_bytes(bytes))
}

fn read_len_prefixed_str(data: &[u8], cursor: &mut usize) -> VlcResult<String> {
    let len = read_u32_le(data, cursor)? as usize;
    let bytes = read_exact(data, cursor, len)?;
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in media item archive".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestAlbum {
        tracks: Vec<VlcMediaLibraryMediaItem>,
    }

    impl VlcMediaLibraryItemProtocol for TestAlbum {
        fn iterate_media_items_with_block(&self, block: &mut dyn FnMut(&VlcMediaLibraryMediaItem)) {
            for track in &self.tracks {
                block(track);
            }
        }
    }

    #[test]
    fn pasteboard_item_with_library_item_archives_and_roundtrips() {
        let mut track1 = VlcMediaLibraryMediaItem::new(42, "file:///Music/track1.flac", "Track 1");
        track1.duration = vlc_tick_from_sec(185);
        track1.meta.set("artist", "VLC Band");

        let track2 = VlcMediaLibraryMediaItem::new(43, "https://example.org/stream.opus", "Live");
        let album = TestAlbum {
            tracks: vec![track1.clone(), track2.clone()],
        };

        let pboard = NsPasteboardItem::with_library_item(&album).expect("archive succeeds");
        assert_eq!(pboard.types(), vec![VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI]);

        let raw = pboard
            .data_for_type(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI)
            .expect("archived bytes present");
        let decoded = unarchive_media_items(raw).expect("unarchive succeeds");
        assert_eq!(decoded, vec![track1, track2]);
    }

    #[test]
    fn pasteboard_item_with_input_item_handles_file_urls_and_filenames() {
        let input = VlcInputItem::with_name("file:///Users/alice/My%20Video.mkv", "My Video");
        let pboard = NsPasteboardItem::with_input_item(&input).expect("valid file URL");

        assert_eq!(
            pboard.string_for_type(NS_PASTEBOARD_TYPE_STRING),
            Some("file:///Users/alice/My%20Video.mkv")
        );
        assert_eq!(
            pboard.string_for_type(NS_PASTEBOARD_TYPE_FILE_URL),
            Some("file:///Users/alice/My%20Video.mkv")
        );
        assert_eq!(pboard.string_for_type(NS_PASTEBOARD_TYPE_URL), None);
        assert_eq!(
            pboard.property_list_for_type(NS_FILENAMES_PBOARD_TYPE),
            Some(&["/Users/alice/My Video.mkv".to_owned()][..])
        );
    }

    #[test]
    fn pasteboard_item_with_input_item_handles_remote_urls_without_filenames() {
        let input = VlcInputItem::new("https://streams.videolan.org/demo.mp4");
        let pboard = NsPasteboardItem::with_input_item(&input).expect("valid https URL");

        assert_eq!(
            pboard.string_for_type(NS_PASTEBOARD_TYPE_STRING),
            Some("https://streams.videolan.org/demo.mp4")
        );
        assert_eq!(
            pboard.string_for_type(NS_PASTEBOARD_TYPE_URL),
            Some("https://streams.videolan.org/demo.mp4")
        );
        assert_eq!(pboard.string_for_type(NS_PASTEBOARD_TYPE_FILE_URL), None);
        assert_eq!(pboard.property_list_for_type(NS_FILENAMES_PBOARD_TYPE), None);
    }

    #[test]
    fn pasteboard_item_with_input_item_rejects_empty_or_malformed_mrls() {
        assert!(NsPasteboardItem::with_input_item(&VlcInputItem::new("")).is_none());
        assert!(NsPasteboardItem::with_input_item(&VlcInputItem::new("not a valid url")).is_none());
        assert!(NsPasteboardItem::with_input_item(&VlcInputItem::new("://missing-scheme")).is_none());
    }

    #[test]
    fn unarchive_rejects_corrupt_or_truncated_payloads() {
        assert!(unarchive_media_items(b"BADMAGIC").is_err());
        let valid = archive_media_items(&[VlcMediaLibraryMediaItem::new(1, "file:///a", "a")])
            .expect("valid archive");
        assert!(unarchive_media_items(&valid[..valid.len() - 1]).is_err());
    }
}
