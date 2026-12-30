//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSPasteboardItem+VLCAdditions.m`.
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::BTreeMap;

use crate::prelude::*;

/// UTI string for serialized `VLCMediaLibraryMediaItem` drag payloads (`VLCMediaLibraryMediaItemUTI`).
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.VLCMediaLibraryMediaItem";

/// macOS pasteboard type for UTF-8 plain text (`NSPasteboardTypeString`).
pub const NS_PASTEBOARD_TYPE_STRING: &str = "public.utf8-plain-text";

/// macOS pasteboard type for file URLs (`NSPasteboardTypeFileURL`).
pub const NS_PASTEBOARD_TYPE_FILE_URL: &str = "public.file-url";

/// macOS pasteboard type for generic URLs (`NSPasteboardTypeURL`).
pub const NS_PASTEBOARD_TYPE_URL: &str = "public.url";

/// Legacy macOS pasteboard type for filename arrays (`NSFilenamesPboardType`).
pub const NS_FILENAMES_PBOARD_TYPE: &str = "NSFilenamesPboardType";

const ARCHIVE_MAGIC: &[u8; 8] = b"VLCMI\x01\x00\x00";

/// Value stored in an [`NSPasteboardItem`] slot for a given UTI/pasteboard type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteboardPayload {
    /// Raw archived binary data (`setData:forType:`).
    Data(Vec<u8>),
    /// UTF-8 string payload (`setString:forType:`).
    String(String),
    /// String-array property list payload (`setPropertyList:forType:`).
    PropertyList(Vec<String>),
}

/// Pure-Rust representation of `VLCMediaLibraryMediaItem` fields needed for pasteboard archiving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub mrl: String,
    pub duration: VlcTick,
}

impl VlcMediaLibraryMediaItem {
    pub fn new(library_id: i64, title: impl Into<String>, mrl: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            mrl: mrl.into(),
            duration: VLC_TICK_INVALID,
        }
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    fn write_record(&self, out: &mut Vec<u8>) -> VlcResult<()> {
        out.extend_from_slice(&self.library_id.to_le_bytes());
        out.extend_from_slice(&self.duration.to_le_bytes());
        write_len_prefixed_str(out, &self.title)?;
        write_len_prefixed_str(out, &self.mrl)?;
        Ok(())
    }

    fn read_record(bytes: &[u8], offset: &mut usize) -> VlcResult<Self> {
        let library_id = read_i64(bytes, offset)?;
        let duration = read_i64(bytes, offset)?;
        let title = read_len_prefixed_str(bytes, offset)?;
        let mrl = read_len_prefixed_str(bytes, offset)?;
        Ok(Self {
            library_id,
            title,
            mrl,
            duration,
        })
    }
}

/// Trait mirroring Objective-C `VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItemProtocol {
    /// Iterates all media items belonging to this library item (`iterateMediaItemsWithBlock:`).
    fn iterate_media_items(&self, visitor: &mut dyn FnMut(&VlcMediaLibraryMediaItem));
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryMediaItem {
    fn iterate_media_items(&self, visitor: &mut dyn FnMut(&VlcMediaLibraryMediaItem)) {
        visitor(self);
    }
}

impl VlcMediaLibraryItemProtocol for [VlcMediaLibraryMediaItem] {
    fn iterate_media_items(&self, visitor: &mut dyn FnMut(&VlcMediaLibraryMediaItem)) {
        for item in self {
            visitor(item);
        }
    }
}

impl VlcMediaLibraryItemProtocol for Vec<VlcMediaLibraryMediaItem> {
    fn iterate_media_items(&self, visitor: &mut dyn FnMut(&VlcMediaLibraryMediaItem)) {
        self.as_slice().iterate_media_items(visitor);
    }
}

/// Pure-Rust representation of `VLCInputItem` carrying an MRL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    pub mrl: String,
    pub meta: VlcMeta,
}

impl VlcInputItem {
    pub fn new(mrl: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            meta: VlcMeta::new(),
        }
    }

    pub fn mrl(&self) -> &str {
        &self.mrl
    }
}

/// Parsed URL representation matching the `NSURL` operations used by `NSPasteboardItem (VLCAdditions)`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedUrl {
    absolute_string: String,
    scheme: String,
    path: String,
}

impl ParsedUrl {
    fn parse(raw: &str) -> Option<Self> {
        if raw.is_empty() {
            return None;
        }
        if raw
            .bytes()
            .any(|b| b <= 0x20 || b == 0x7f || !b.is_ascii())
        {
            return None;
        }

        let colon_idx = raw.find(':')?;
        let scheme = &raw[..colon_idx];
        if !is_valid_scheme(scheme) {
            return None;
        }
        let scheme_lower = scheme.to_ascii_lowercase();
        let rest = &raw[colon_idx + 1..];

        // Validate percent-escapes throughout the raw URI string.
        if !has_valid_percent_escapes(raw) {
            return None;
        }

        let without_fragment = rest.split('#').next().unwrap_or(rest);
        let without_query = without_fragment
            .split('?')
            .next()
            .unwrap_or(without_fragment);

        let raw_path = if let Some(after_slashes) = without_query.strip_prefix("//") {
            match after_slashes.find('/') {
                Some(slash_idx) => &after_slashes[slash_idx..],
                None => "",
            }
        } else {
            without_query
        };

        let decoded_path = percent_decode(raw_path)?;
        Some(Self {
            absolute_string: raw.to_string(),
            scheme: scheme_lower,
            path: decoded_path,
        })
    }

    fn is_file_url(&self) -> bool {
        self.scheme == "file"
    }
}

/// Pure-Rust representation of `NSPasteboardItem` with VLC `VLCAdditions` constructors.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NSPasteboardItem {
    entries: BTreeMap<String, PasteboardPayload>,
}

impl NSPasteboardItem {
    /// Creates an empty pasteboard item.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets raw binary data for `pboard_type` (`setData:forType:`).
    pub fn set_data(&mut self, data: Vec<u8>, pboard_type: impl Into<String>) {
        self.entries
            .insert(pboard_type.into(), PasteboardPayload::Data(data));
    }

    /// Sets a UTF-8 string value for `pboard_type` (`setString:forType:`).
    pub fn set_string(&mut self, value: impl Into<String>, pboard_type: impl Into<String>) {
        self.entries
            .insert(pboard_type.into(), PasteboardPayload::String(value.into()));
    }

    /// Sets a string-list property list value for `pboard_type` (`setPropertyList:forType:`).
    pub fn set_property_list(&mut self, list: Vec<String>, pboard_type: impl Into<String>) {
        self.entries
            .insert(pboard_type.into(), PasteboardPayload::PropertyList(list));
    }

    /// Returns stored raw bytes for `pboard_type`, if present as `Data`.
    pub fn data_for_type(&self, pboard_type: &str) -> Option<&[u8]> {
        match self.entries.get(pboard_type) {
            Some(PasteboardPayload::Data(data)) => Some(data.as_slice()),
            _ => None,
        }
    }

    /// Returns stored string for `pboard_type`, if present as `String`.
    pub fn string_for_type(&self, pboard_type: &str) -> Option<&str> {
        match self.entries.get(pboard_type) {
            Some(PasteboardPayload::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Returns stored string property list for `pboard_type`, if present as `PropertyList`.
    pub fn property_list_for_type(&self, pboard_type: &str) -> Option<&[String]> {
        match self.entries.get(pboard_type) {
            Some(PasteboardPayload::PropertyList(list)) => Some(list.as_slice()),
            _ => None,
        }
    }

    /// Lists all pasteboard types currently populated on this item.
    pub fn types(&self) -> Vec<&str> {
        self.entries.keys().map(|k| k.as_str()).collect()
    }

    /// Port of `+[NSPasteboardItem pasteboardItemWithLibraryItem:]`.
    ///
    /// Collects all media items via `iterate_media_items`, archives them into a deterministic
    /// secure-coding-equivalent binary payload, and stores it under [`VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI`].
    pub fn pasteboard_item_with_library_item<T: VlcMediaLibraryItemProtocol + ?Sized>(
        library_item: &T,
    ) -> VlcResult<Self> {
        let mut encoded_library_items = Vec::new();
        library_item.iterate_media_items(&mut |media_item| {
            encoded_library_items.push(media_item.clone());
        });

        let data = archive_media_items(&encoded_library_items)?;
        let mut pboard_item = Self::new();
        pboard_item.set_data(data, VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI);
        Ok(pboard_item)
    }

    /// Port of `+[NSPasteboardItem pasteboardItemWithInputItem:]`.
    ///
    /// Populates `NS_PASTEBOARD_TYPE_STRING`, either `NS_PASTEBOARD_TYPE_FILE_URL` or
    /// `NS_PASTEBOARD_TYPE_URL`, and (for non-empty local file paths) `NS_FILENAMES_PBOARD_TYPE`.
    /// Returns `None` if `input_item.mrl` is empty or cannot be parsed as a valid URL.
    pub fn pasteboard_item_with_input_item(input_item: &VlcInputItem) -> Option<Self> {
        if input_item.mrl.is_empty() {
            return None;
        }

        let item_url = ParsedUrl::parse(&input_item.mrl)?;
        let mut pboard_item = Self::new();
        pboard_item.set_string(&item_url.absolute_string, NS_PASTEBOARD_TYPE_STRING);
        pboard_item.set_string(
            &item_url.absolute_string,
            if item_url.is_file_url() {
                NS_PASTEBOARD_TYPE_FILE_URL
            } else {
                NS_PASTEBOARD_TYPE_URL
            },
        );

        if item_url.is_file_url() && !item_url.path.is_empty() {
            pboard_item.set_property_list(vec![item_url.path], NS_FILENAMES_PBOARD_TYPE);
        }

        Some(pboard_item)
    }
}

/// Archives a slice of [`VlcMediaLibraryMediaItem`] into a deterministic binary payload.
pub fn archive_media_items(items: &[VlcMediaLibraryMediaItem]) -> VlcResult<Vec<u8>> {
    let count = u32::try_from(items.len())
        .map_err(|_| VlcError::InvalidArg("too many media items to archive".into()))?;
    let mut out = Vec::with_capacity(ARCHIVE_MAGIC.len() + 4);
    out.extend_from_slice(ARCHIVE_MAGIC);
    out.extend_from_slice(&count.to_le_bytes());
    for item in items {
        item.write_record(&mut out)?;
    }
    Ok(out)
}

/// Decodes a binary payload previously produced by [`archive_media_items`].
pub fn unarchive_media_items(bytes: &[u8]) -> VlcResult<Vec<VlcMediaLibraryMediaItem>> {
    if bytes.len() < ARCHIVE_MAGIC.len() + 4 || &bytes[..ARCHIVE_MAGIC.len()] != ARCHIVE_MAGIC {
        return Err(VlcError::InvalidArg("invalid media item archive header".into()));
    }
    let mut offset = ARCHIVE_MAGIC.len();
    let count = read_u32(bytes, &mut offset)? as usize;
    let mut items = Vec::with_capacity(count.min(1024));
    for _ in 0..count {
        items.push(VlcMediaLibraryMediaItem::read_record(bytes, &mut offset)?);
    }
    if offset != bytes.len() {
        return Err(VlcError::InvalidArg(
            "trailing bytes in media item archive".into(),
        ));
    }
    Ok(items)
}

fn write_len_prefixed_str(out: &mut Vec<u8>, s: &str) -> VlcResult<()> {
    let len = u32::try_from(s.len())
        .map_err(|_| VlcError::InvalidArg("string exceeds u32 archive length".into()))?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn read_u32(bytes: &[u8], offset: &mut usize) -> VlcResult<u32> {
    let end = offset
        .checked_add(4)
        .filter(|&e| e <= bytes.len())
        .ok_or_else(|| VlcError::InvalidArg("unexpected EOF reading u32".into()))?;
    let val = u32::from_le_bytes([
        bytes[*offset],
        bytes[*offset + 1],
        bytes[*offset + 2],
        bytes[*offset + 3],
    ]);
    *offset = end;
    Ok(val)
}

fn read_i64(bytes: &[u8], offset: &mut usize) -> VlcResult<i64> {
    let end = offset
        .checked_add(8)
        .filter(|&e| e <= bytes.len())
        .ok_or_else(|| VlcError::InvalidArg("unexpected EOF reading i64".into()))?;
    let val = i64::from_le_bytes([
        bytes[*offset],
        bytes[*offset + 1],
        bytes[*offset + 2],
        bytes[*offset + 3],
        bytes[*offset + 4],
        bytes[*offset + 5],
        bytes[*offset + 6],
        bytes[*offset + 7],
    ]);
    *offset = end;
    Ok(val)
}

fn read_len_prefixed_str(bytes: &[u8], offset: &mut usize) -> VlcResult<String> {
    let len = read_u32(bytes, offset)? as usize;
    let end = offset
        .checked_add(len)
        .filter(|&e| e <= bytes.len())
        .ok_or_else(|| VlcError::InvalidArg("unexpected EOF reading string".into()))?;
    let s = std::str::from_utf8(&bytes[*offset..end])
        .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in media item archive".into()))?
        .to_string();
    *offset = end;
    Ok(s)
}

fn is_valid_scheme(scheme: &str) -> bool {
    let mut bytes = scheme.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn has_valid_percent_escapes(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len()
                || !bytes[i + 1].is_ascii_hexdigit()
                || !bytes[i + 2].is_ascii_hexdigit()
            {
                return false;
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    true
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = (bytes.get(i + 1).copied()? as char).to_digit(16)?;
            let lo = (bytes.get(i + 2).copied()? as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct AlbumFixture {
        tracks: Vec<VlcMediaLibraryMediaItem>,
    }

    impl VlcMediaLibraryItemProtocol for AlbumFixture {
        fn iterate_media_items(&self, visitor: &mut dyn FnMut(&VlcMediaLibraryMediaItem)) {
            for track in &self.tracks {
                visitor(track);
            }
        }
    }

    #[test]
    fn pasteboard_item_with_library_item_archives_all_iterated_items() {
        let album = AlbumFixture {
            tracks: vec![
                VlcMediaLibraryMediaItem::new(101, "Track One", "file:///Music/track1.flac")
                    .with_duration(vlc_tick_from_sec(185)),
                VlcMediaLibraryMediaItem::new(102, "Track Two", "file:///Music/track2.flac")
                    .with_duration(vlc_tick_from_sec(240)),
            ],
        };

        let pboard = NSPasteboardItem::pasteboard_item_with_library_item(&album)
            .expect("archiving media library items should succeed");

        assert_eq!(pboard.types(), vec![VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI]);
        let raw = pboard
            .data_for_type(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI)
            .expect("UTI payload must exist");
        let decoded = unarchive_media_items(raw).expect("archive must decode");
        assert_eq!(decoded, album.tracks);
    }

    #[test]
    fn pasteboard_item_with_file_input_item_sets_string_file_url_and_filenames() {
        let input = VlcInputItem::new("file:///Users/alice/Movies/Sample%20Clip.mkv");
        let pboard = NSPasteboardItem::pasteboard_item_with_input_item(&input)
            .expect("valid file URL should create pasteboard item");

        assert_eq!(
            pboard.string_for_type(NS_PASTEBOARD_TYPE_STRING),
            Some("file:///Users/alice/Movies/Sample%20Clip.mkv")
        );
        assert_eq!(
            pboard.string_for_type(NS_PASTEBOARD_TYPE_FILE_URL),
            Some("file:///Users/alice/Movies/Sample%20Clip.mkv")
        );
        assert_eq!(pboard.string_for_type(NS_PASTEBOARD_TYPE_URL), None);
        assert_eq!(
            pboard.property_list_for_type(NS_FILENAMES_PBOARD_TYPE),
            Some(&["/Users/alice/Movies/Sample Clip.mkv".to_string()][..])
        );
    }

    #[test]
    fn pasteboard_item_with_remote_input_item_uses_generic_url_without_filenames() {
        let input = VlcInputItem::new("https://streams.videolan.org/live/demo.m3u8");
        let pboard = NSPasteboardItem::pasteboard_item_with_input_item(&input)
            .expect("valid remote URL should create pasteboard item");

        assert_eq!(
            pboard.string_for_type(NS_PASTEBOARD_TYPE_STRING),
            Some("https://streams.videolan.org/live/demo.m3u8")
        );
        assert_eq!(
            pboard.string_for_type(NS_PASTEBOARD_TYPE_URL),
            Some("https://streams.videolan.org/live/demo.m3u8")
        );
        assert_eq!(pboard.string_for_type(NS_PASTEBOARD_TYPE_FILE_URL), None);
        assert_eq!(pboard.property_list_for_type(NS_FILENAMES_PBOARD_TYPE), None);
    }

    #[test]
    fn pasteboard_item_with_invalid_or_empty_mrl_returns_none() {
        assert_eq!(
            NSPasteboardItem::pasteboard_item_with_input_item(&VlcInputItem::new("")),
            None
        );
        assert_eq!(
            NSPasteboardItem::pasteboard_item_with_input_item(&VlcInputItem::new(
                "file:///unescaped space.mp4"
            )),
            None
        );
        assert_eq!(
            NSPasteboardItem::pasteboard_item_with_input_item(&VlcInputItem::new("://no-scheme")),
            None
        );
    }

    #[test]
    fn unarchive_rejects_corrupt_header_or_truncated_payload() {
        assert!(unarchive_media_items(b"BAD").is_err());
        let mut valid = archive_media_items(&[VlcMediaLibraryMediaItem::new(
            7,
            "Clip",
            "file:///clip.mp4",
        )])
        .expect("archive succeeds");
        valid.pop();
        assert!(unarchive_media_items(&valid).is_err());
    }
}
