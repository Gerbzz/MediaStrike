//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/attachments.c` — MP4 attachments handling.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mp4/attachments.c`
//! - Copyright (C) 2001-2015 VLC authors and VideoLAN, 2019 VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Virtual root box type (`ATOM_root`).
pub const ATOM_ROOT: VlcFourcc = VlcFourcc::from_bytes(*b"root");
/// QuickDraw preview reference atom (`ATOM_pnot`).
pub const ATOM_PNOT: VlcFourcc = VlcFourcc::from_bytes(*b"pnot");
/// QuickDraw lowercase PICT atom (`ATOM_pict`).
pub const ATOM_PICT_LOWER: VlcFourcc = VlcFourcc::from_bytes(*b"pict");
/// QuickDraw uppercase PICT atom (`ATOM_PICT`).
pub const ATOM_PICT_UPPER: VlcFourcc = VlcFourcc::from_bytes(*b"PICT");
/// iTunes metadata `data` atom (`ATOM_data`).
pub const ATOM_DATA: VlcFourcc = VlcFourcc::from_bytes(*b"data");
/// Thumbnail `thum` atom (`ATOM_thum`).
pub const ATOM_THUM: VlcFourcc = VlcFourcc::from_bytes(*b"thum");
/// Cover art `covr` atom (`ATOM_covr`).
pub const ATOM_COVR: VlcFourcc = VlcFourcc::from_bytes(*b"covr");
/// Movie `moov` atom (`ATOM_moov`).
pub const ATOM_MOOV: VlcFourcc = VlcFourcc::from_bytes(*b"moov");
/// User data `udta` atom (`ATOM_udta`).
pub const ATOM_UDTA: VlcFourcc = VlcFourcc::from_bytes(*b"udta");
/// Metadata `meta` atom (`ATOM_meta`).
pub const ATOM_META: VlcFourcc = VlcFourcc::from_bytes(*b"meta");
/// iTunes metadata item list `ilst` atom (`ATOM_ilst`).
pub const ATOM_ILST: VlcFourcc = VlcFourcc::from_bytes(*b"ilst");

/// Well-known data atom type: reserved / unknown (`DATA_WKT_RESERVED`).
pub const DATA_WKT_RESERVED: u32 = 0;
/// Well-known data atom type: JPEG image (`DATA_WKT_JPEG`).
pub const DATA_WKT_JPEG: u32 = 13;
/// Well-known data atom type: PNG image (`DATA_WKT_PNG`).
pub const DATA_WKT_PNG: u32 = 14;
/// Well-known data atom type: BMP image (`DATA_WKT_BMP`).
pub const DATA_WKT_BMP: u32 = 27;

/// Metadata key corresponding to `vlc_meta_ArtworkURL` / `vlc_meta_SetArtURL`.
pub const VLC_META_ARTWORK_URL: &str = "artwork_url";

/// Candidate MP4 metadata root paths in search priority order (`psz_meta_roots`).
pub const META_ROOTS: [&str; 6] = [
    "/moov/udta/meta/ilst",
    "/moov/meta/ilst",
    "/moov/udta/meta",
    "/moov/udta",
    "/meta/ilst",
    "/udta",
];

/// Image type detected from `data` atom well-known type or raw thumbnail bytes (`enum detectedImageType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum DetectedImageType {
    Unknown = DATA_WKT_RESERVED,
    Jpeg = DATA_WKT_JPEG,
    Png = DATA_WKT_PNG,
    Bmp = DATA_WKT_BMP,
}

const IMAGE_TYPE_TO_MIME: [(DetectedImageType, &str); 3] = [
    (DetectedImageType::Jpeg, "image/jpeg"),
    (DetectedImageType::Png, "image/png"),
    (DetectedImageType::Bmp, "image/bmp"),
];

/// Locale header stored inside an MP4 `data` atom (`MP4_Box_data_data_t::locale`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct Mp4DataLocale {
    pub country: u16,
    pub language: u16,
}

/// Payload of an MP4 `data` atom (`MP4_Box_data_data_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Mp4BoxDataData {
    pub well_known_type: u32,
    pub locale: Mp4DataLocale,
    pub blob: Vec<u8>,
}

/// Payload of an MP4 `pnot` atom (`MP4_Box_data_pnot_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct Mp4BoxDataPnot {
    pub date: u32,
    pub box_type: VlcFourcc,
    pub index: u16,
}

/// Generic binary payload of an MP4 atom (`MP4_Box_data_binary_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Mp4BoxDataBinary {
    pub blob: Vec<u8>,
}

/// Typed payload carried by an [`Mp4Box`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub enum Mp4BoxData {
    #[default]
    None,
    Data(Mp4BoxDataData),
    Pnot(Mp4BoxDataPnot),
    Binary(Mp4BoxDataBinary),
}

/// Pure-Rust representation of an MP4 box tree node (`MP4_Box_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mp4Box {
    pub box_type: VlcFourcc,
    pub data: Mp4BoxData,
    pub children: Vec<Mp4Box>,
}

impl Mp4Box {
    /// Creates an empty container box with the given FourCC type.
    pub fn new(box_type: VlcFourcc) -> Self {
        Self {
            box_type,
            data: Mp4BoxData::None,
            children: Vec::new(),
        }
    }

    /// Creates a container box with children.
    pub fn with_children(box_type: VlcFourcc, children: Vec<Mp4Box>) -> Self {
        Self {
            box_type,
            data: Mp4BoxData::None,
            children,
        }
    }

    /// Creates a leaf/payload box with the given data.
    pub fn with_data(box_type: VlcFourcc, data: Mp4BoxData) -> Self {
        Self {
            box_type,
            data,
            children: Vec::new(),
        }
    }

    /// Returns the `data` payload if this box holds [`Mp4BoxData::Data`].
    pub fn as_data(&self) -> Option<&Mp4BoxDataData> {
        match &self.data {
            Mp4BoxData::Data(d) => Some(d),
            _ => None,
        }
    }

    /// Returns the `pnot` payload if this box holds [`Mp4BoxData::Pnot`].
    pub fn as_pnot(&self) -> Option<&Mp4BoxDataPnot> {
        match &self.data {
            Mp4BoxData::Pnot(p) => Some(p),
            _ => None,
        }
    }

    /// Returns the binary payload if this box holds [`Mp4BoxData::Binary`].
    pub fn as_binary(&self) -> Option<&Mp4BoxDataBinary> {
        match &self.data {
            Mp4BoxData::Binary(b) => Some(b),
            _ => None,
        }
    }
}

/// Demuxed input attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: Option<String>,
    pub description: String,
    pub data: Vec<u8>,
}

impl InputAttachment {
    /// Constructs a new attachment (`vlc_input_attachment_New`).
    pub fn new(
        name: impl Into<String>,
        mime: Option<&str>,
        description: impl Into<String>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            name: name.into(),
            mime: mime.map(str::to_string),
            description: description.into(),
            data,
        }
    }
}

/// Maps a [`DetectedImageType`] to its MIME type string (`getMimeType`).
pub fn get_mime_type(image_type: DetectedImageType) -> Option<&'static str> {
    IMAGE_TYPE_TO_MIME
        .iter()
        .find_map(|&(t, mime)| if t == image_type { Some(mime) } else { None })
}

/// Converts an MP4 `data` atom well-known type integer to [`DetectedImageType`] (`wellKnownToimageType`).
pub fn well_known_to_image_type(well_known_type: u32) -> DetectedImageType {
    match well_known_type {
        DATA_WKT_PNG => DetectedImageType::Png,
        DATA_WKT_JPEG => DetectedImageType::Jpeg,
        DATA_WKT_BMP => DetectedImageType::Bmp,
        _ => DetectedImageType::Unknown,
    }
}

/// Probes an image's MIME classification from raw header bytes (`probeImageType`).
pub fn probe_image_type(data: &[u8]) -> DetectedImageType {
    if data.len() > 4 {
        if data.starts_with(b"\xFF\xD8\xFF") {
            return DetectedImageType::Jpeg;
        } else if data.starts_with(b".PNG") {
            // Preserves upstream `attachments.c` signature check (`".PNG"`).
            return DetectedImageType::Png;
        }
    }
    DetectedImageType::Unknown
}

enum PathSegment {
    Current,
    Child {
        fourcc: VlcFourcc,
        occurrence: usize,
    },
}

fn parse_path(path: &str) -> Option<(bool, Vec<PathSegment>)> {
    if path.is_empty() {
        return None;
    }

    let mut rest = path;
    let from_root = rest.starts_with('/');
    while let Some(stripped) = rest.strip_prefix('/') {
        rest = stripped;
    }

    let mut segments = Vec::new();
    while !rest.is_empty() {
        let split_pos = rest.find(['/', '[']).unwrap_or(rest.len());
        let name = &rest[..split_pos];
        rest = &rest[split_pos..];

        let occurrence = if let Some(after_bracket) = rest.strip_prefix('[') {
            let close_pos = after_bracket.find(']')?;
            let num_str = &after_bracket[..close_pos];
            if num_str.is_empty() {
                return None;
            }
            let num: usize = num_str.parse().ok()?;
            rest = &after_bracket[close_pos + 1..];
            num
        } else {
            0
        };

        while let Some(stripped) = rest.strip_prefix('/') {
            rest = stripped;
        }

        if name == "." {
            segments.push(PathSegment::Current);
        } else {
            let bytes = name.as_bytes();
            if bytes.len() != 4 {
                return None;
            }
            let fourcc = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            segments.push(PathSegment::Child { fourcc, occurrence });
        }
    }

    Some((from_root, segments))
}

fn find_child_slice<'a>(
    children: &'a [Mp4Box],
    fourcc: VlcFourcc,
    mut occurrence: usize,
) -> Option<&'a [Mp4Box]> {
    for (idx, child) in children.iter().enumerate() {
        if child.box_type != fourcc {
            continue;
        }
        if occurrence == 0 {
            return Some(&children[idx..]);
        }
        occurrence -= 1;
    }
    None
}

/// Resolves a path (e.g. `"/moov/udta/meta/ilst"` or `"covr/data"`) and returns
/// the matched box along with the trailing sibling slice starting at that box.
fn mp4_box_get_siblings<'a>(root: &'a Mp4Box, path: &str) -> Option<&'a [Mp4Box]> {
    let (_from_root, segments) = parse_path(path)?;
    if segments.is_empty() {
        return None;
    }

    let mut current = root;
    for (i, seg) in segments.iter().enumerate() {
        let is_last = i + 1 == segments.len();
        match *seg {
            PathSegment::Current => {
                if is_last {
                    return None;
                }
            }
            PathSegment::Child { fourcc, occurrence } => {
                let slice = find_child_slice(&current.children, fourcc, occurrence)?;
                if is_last {
                    return Some(slice);
                }
                current = &slice[0];
            }
        }
    }
    None
}

/// Finds the first MP4 box matching `path` relative to `root` (`MP4_BoxGet`).
pub fn mp4_box_get<'a>(root: &'a Mp4Box, path: &str) -> Option<&'a Mp4Box> {
    if path == "/" || path == "." {
        return Some(root);
    }
    mp4_box_get_siblings(root, path).map(|slice| &slice[0])
}

/// Counts sibling boxes matching the final box type at `path` (`MP4_BoxCount`).
pub fn mp4_box_count(root: &Mp4Box, path: &str) -> usize {
    let Some(slice) = mp4_box_get_siblings(root, path) else {
        return 0;
    };
    let target_type = slice[0].box_type;
    slice.iter().filter(|b| b.box_type == target_type).count()
}

/// Finds the first available MP4 metadata root container and its path (`MP4_GetMetaRoot`).
pub fn mp4_get_meta_root<'a>(root: &'a Mp4Box) -> Option<(&'a Mp4Box, &'static str)> {
    for &path in &META_ROOTS {
        if let Some(meta_box) = mp4_box_get(root, path) {
            return Some((meta_box, path));
        }
    }
    None
}

struct ValidSiblingIter<'a, F> {
    siblings: &'a [Mp4Box],
    cursor: usize,
    atom_type: VlcFourcc,
    type_index: usize,
    is_valid: F,
}

impl<'a, F> ValidSiblingIter<'a, F>
where
    F: FnMut(&'a Mp4Box) -> bool,
{
    fn new(siblings: &'a [Mp4Box], atom_type: VlcFourcc, is_valid: F) -> Self {
        Self {
            siblings,
            cursor: 0,
            atom_type,
            type_index: 0,
            is_valid,
        }
    }
}

impl<'a, F> Iterator for ValidSiblingIter<'a, F>
where
    F: FnMut(&'a Mp4Box) -> bool,
{
    type Item = (&'a Mp4Box, usize);

    fn next(&mut self) -> Option<Self::Item> {
        while self.cursor < self.siblings.len() {
            let item = &self.siblings[self.cursor];
            self.cursor += 1;
            if item.box_type != self.atom_type {
                continue;
            }
            let current_index = self.type_index;
            self.type_index += 1;
            if (self.is_valid)(item) {
                return Some((item, current_index));
            }
        }
        None
    }
}

fn iter_valid_covr_meta<'a>(
    siblings: &'a [Mp4Box],
) -> impl Iterator<Item = (&'a Mp4Box, usize)> {
    ValidSiblingIter::new(siblings, ATOM_DATA, |b| {
        b.as_data().is_some_and(|d| {
            well_known_to_image_type(d.well_known_type) != DetectedImageType::Unknown
        })
    })
}

fn iter_valid_pnot_meta<'a>(
    siblings: &'a [Mp4Box],
) -> impl Iterator<Item = (&'a Mp4Box, usize)> {
    ValidSiblingIter::new(siblings, ATOM_PNOT, |b| {
        b.as_pnot()
            .is_some_and(|p| p.box_type == ATOM_PICT_UPPER || p.box_type == ATOM_PICT_LOWER)
    })
}

fn iter_valid_thum_meta<'a>(
    siblings: &'a [Mp4Box],
) -> impl Iterator<Item = (&'a Mp4Box, usize)> {
    ValidSiblingIter::new(siblings, ATOM_THUM, |b| {
        b.as_binary()
            .is_some_and(|bin| probe_image_type(&bin.blob) != DetectedImageType::Unknown)
    })
}

/// Resolves the primary cover art attachment URI and writes it to `meta` (`MP4_GetCoverMetaURI`).
///
/// Search priority:
/// 1. `covr/data` under `metaroot` (`attachment://<metapath>/covr/data[<idx>]`)
/// 2. `pnot` under `root` (`attachment://pnot[<idx>]`)
/// 3. `thum` under `root` (`attachment://thum[<idx>]`)
pub fn mp4_get_cover_meta_uri(
    root: &Mp4Box,
    metaroot: Option<&Mp4Box>,
    metapath: Option<&str>,
    meta: &mut VlcMeta,
) -> VlcResult<()> {
    let mut attachment_set = false;

    if let (Some(mr), Some(mp)) = (metaroot, metapath) {
        if let Some(data_siblings) = mp4_box_get_siblings(mr, "covr/data") {
            if let Some((_, idx)) = iter_valid_covr_meta(data_siblings).next() {
                let uri = format!("attachment://{mp}/covr/data[{idx}]");
                meta.set(VLC_META_ARTWORK_URL, uri);
                attachment_set = true;
            }
        }
    }

    if !attachment_set {
        if let Some(pnot_siblings) = mp4_box_get_siblings(root, "pnot") {
            if let Some((_, idx)) = iter_valid_pnot_meta(pnot_siblings).next() {
                let uri = format!("attachment://pnot[{idx}]");
                meta.set(VLC_META_ARTWORK_URL, uri);
                attachment_set = true;
            }
        }
    }

    if !attachment_set {
        if let Some(thum_siblings) = mp4_box_get_siblings(root, "thum") {
            if let Some((_, idx)) = iter_valid_thum_meta(thum_siblings).next() {
                let uri = format!("attachment://thum[{idx}]");
                meta.set(VLC_META_ARTWORK_URL, uri);
                attachment_set = true;
            }
        }
    }

    if !attachment_set {
        return Err(VlcError::NotFound(
            "no valid MP4 cover attachment found".to_string(),
        ));
    }

    Ok(())
}

/// Extracts all valid MP4 cover/thumbnail attachments from `root` (`MP4_GetAttachments`).
pub fn mp4_get_attachments(root: &Mp4Box) -> Vec<InputAttachment> {
    let metaroot = mp4_get_meta_root(root);

    let max_count: usize = i32::MAX as usize;
    let mut total_count: usize = 0;

    if let Some((mr, _)) = metaroot {
        let cover_count = mp4_box_count(mr, "covr/data");
        if cover_count > max_count.saturating_sub(total_count) {
            return Vec::new();
        }
        total_count += cover_count;
    }

    let pict_count = mp4_box_count(root, "pnot");
    if pict_count > max_count.saturating_sub(total_count) {
        return Vec::new();
    }
    total_count += pict_count;

    let thmb_count = mp4_box_count(root, "thum");
    if thmb_count > max_count.saturating_sub(total_count) {
        return Vec::new();
    }
    total_count += thmb_count;

    if total_count == 0 {
        return Vec::new();
    }

    let mut attachments = Vec::with_capacity(total_count);

    // First add cover attachments (`covr/data`).
    if let Some((mr, metaroot_path)) = metaroot {
        if let Some(data_siblings) = mp4_box_get_siblings(mr, "covr/data") {
            for (data_box, idx) in iter_valid_covr_meta(data_siblings) {
                if let Some(d) = data_box.as_data() {
                    let image_type = well_known_to_image_type(d.well_known_type);
                    let mime = get_mime_type(image_type);
                    let filename = format!("{metaroot_path}/covr/data[{idx}]");
                    attachments.push(InputAttachment::new(
                        filename,
                        mime,
                        "Cover picture",
                        d.blob.clone(),
                    ));
                }
            }
        }
    }

    // Then QuickDraw PICT attachments (`pnot`).
    if let Some(pnot_siblings) = mp4_box_get_siblings(root, "pnot") {
        for (pnot_box, idx) in iter_valid_pnot_meta(pnot_siblings) {
            if let Some(pnot) = pnot_box.as_pnot() {
                if let Some(pict_idx) = pnot.index.checked_sub(1) {
                    let type_bytes = pnot.box_type.to_bytes();
                    if let Ok(type_str) = std::str::from_utf8(&type_bytes) {
                        let pict_path = format!("/{type_str}[{pict_idx}]");
                        if let Some(pict_box) = mp4_box_get(root, &pict_path) {
                            if let Some(bin) = pict_box.as_binary() {
                                let location = format!("pnot[{idx}]");
                                attachments.push(InputAttachment::new(
                                    location,
                                    Some("image/x-pict"),
                                    "Quickdraw image",
                                    bin.blob.clone(),
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    // Then other thumbnails (`thum`).
    if let Some(thum_siblings) = mp4_box_get_siblings(root, "thum") {
        for (thum_box, idx) in iter_valid_thum_meta(thum_siblings) {
            if let Some(bin) = thum_box.as_binary() {
                let image_type = probe_image_type(&bin.blob);
                let mime = get_mime_type(image_type);
                let location = format!("thum[{idx}]");
                attachments.push(InputAttachment::new(
                    location,
                    mime,
                    "Cover picture",
                    bin.blob.clone(),
                ));
            }
        }
    }

    attachments
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_covr_data(well_known_type: u32, blob: Vec<u8>) -> Mp4Box {
        Mp4Box::with_data(
            ATOM_DATA,
            Mp4BoxData::Data(Mp4BoxDataData {
                well_known_type,
                locale: Mp4DataLocale::default(),
                blob,
            }),
        )
    }

    fn make_pnot(box_type: VlcFourcc, index: u16) -> Mp4Box {
        Mp4Box::with_data(
            ATOM_PNOT,
            Mp4BoxData::Pnot(Mp4BoxDataPnot {
                date: 0,
                box_type,
                index,
            }),
        )
    }

    fn make_binary(box_type: VlcFourcc, blob: Vec<u8>) -> Mp4Box {
        Mp4Box::with_data(
            box_type,
            Mp4BoxData::Binary(Mp4BoxDataBinary { blob }),
        )
    }

    #[test]
    fn test_image_type_detection_and_mime() {
        assert_eq!(well_known_to_image_type(DATA_WKT_JPEG), DetectedImageType::Jpeg);
        assert_eq!(well_known_to_image_type(DATA_WKT_PNG), DetectedImageType::Png);
        assert_eq!(well_known_to_image_type(DATA_WKT_BMP), DetectedImageType::Bmp);
        assert_eq!(well_known_to_image_type(1), DetectedImageType::Unknown);

        assert_eq!(get_mime_type(DetectedImageType::Jpeg), Some("image/jpeg"));
        assert_eq!(get_mime_type(DetectedImageType::Png), Some("image/png"));
        assert_eq!(get_mime_type(DetectedImageType::Bmp), Some("image/bmp"));
        assert_eq!(get_mime_type(DetectedImageType::Unknown), None);

        assert_eq!(
            probe_image_type(b"\xFF\xD8\xFF\xE0\x00"),
            DetectedImageType::Jpeg
        );
        assert_eq!(probe_image_type(b".PNG\r"), DetectedImageType::Png);
        assert_eq!(probe_image_type(b"\xFF\xD8\xFF\xE0"), DetectedImageType::Unknown);
        assert_eq!(probe_image_type(b"GIF89a"), DetectedImageType::Unknown);
    }

    #[test]
    fn test_meta_root_priority_order() {
        let tree = Mp4Box::with_children(
            ATOM_ROOT,
            vec![
                Mp4Box::new(ATOM_UDTA),
                Mp4Box::with_children(
                    ATOM_MOOV,
                    vec![
                        Mp4Box::with_children(
                            ATOM_META,
                            vec![Mp4Box::new(ATOM_ILST)],
                        ),
                        Mp4Box::with_children(
                            ATOM_UDTA,
                            vec![Mp4Box::with_children(
                                ATOM_META,
                                vec![Mp4Box::new(ATOM_ILST)],
                            )],
                        ),
                    ],
                ),
            ],
        );

        let (_, path) = mp4_get_meta_root(&tree).expect("should find meta root");
        assert_eq!(path, "/moov/udta/meta/ilst");

        let fallback_tree = Mp4Box::with_children(
            ATOM_ROOT,
            vec![Mp4Box::with_children(
                ATOM_META,
                vec![Mp4Box::new(ATOM_ILST)],
            )],
        );
        let (_, fallback_path) =
            mp4_get_meta_root(&fallback_tree).expect("should find fallback meta root");
        assert_eq!(fallback_path, "/meta/ilst");
    }

    #[test]
    fn test_cover_meta_uri_precedence_and_indexing() {
        let covr_box = Mp4Box::with_children(
            ATOM_COVR,
            vec![
                make_covr_data(DATA_WKT_RESERVED, vec![0x01]),
                make_covr_data(DATA_WKT_PNG, vec![0x89, 0x50, 0x4E, 0x47, 0x0D]),
            ],
        );
        let ilst = Mp4Box::with_children(ATOM_ILST, vec![covr_box]);
        let root = Mp4Box::with_children(
            ATOM_ROOT,
            vec![
                Mp4Box::with_children(ATOM_META, vec![ilst]),
                make_pnot(ATOM_PICT_UPPER, 1),
                make_binary(ATOM_THUM, b"\xFF\xD8\xFF\xE0\x00".to_vec()),
            ],
        );

        let (mr, mp) = mp4_get_meta_root(&root).unwrap();
        let mut meta = VlcMeta::new();
        mp4_get_cover_meta_uri(&root, Some(mr), Some(mp), &mut meta).unwrap();
        assert_eq!(
            meta.get(VLC_META_ARTWORK_URL),
            Some("attachment:///meta/ilst/covr/data[1]")
        );

        // Fallback to pnot (skipping invalid pnot[0])
        let pnot_root = Mp4Box::with_children(
            ATOM_ROOT,
            vec![
                make_pnot(ATOM_THUM, 1),
                make_pnot(ATOM_PICT_LOWER, 1),
                make_binary(ATOM_THUM, b"\xFF\xD8\xFF\xE0\x00".to_vec()),
            ],
        );
        let mut meta_pnot = VlcMeta::new();
        mp4_get_cover_meta_uri(&pnot_root, None, None, &mut meta_pnot).unwrap();
        assert_eq!(meta_pnot.get(VLC_META_ARTWORK_URL), Some("attachment://pnot[1]"));

        // Fallback to thum (skipping invalid thum[0])
        let thum_root = Mp4Box::with_children(
            ATOM_ROOT,
            vec![
                make_binary(ATOM_THUM, b"bad!".to_vec()),
                make_binary(ATOM_THUM, b"\xFF\xD8\xFF\xE0\x00".to_vec()),
            ],
        );
        let mut meta_thum = VlcMeta::new();
        mp4_get_cover_meta_uri(&thum_root, None, None, &mut meta_thum).unwrap();
        assert_eq!(meta_thum.get(VLC_META_ARTWORK_URL), Some("attachment://thum[1]"));

        // Empty root yields error
        let empty = Mp4Box::new(ATOM_ROOT);
        let mut meta_empty = VlcMeta::new();
        assert!(mp4_get_cover_meta_uri(&empty, None, None, &mut meta_empty).is_err());
    }

    #[test]
    fn test_get_attachments_collects_covr_pnot_thum() {
        let covr_box = Mp4Box::with_children(
            ATOM_COVR,
            vec![
                make_covr_data(DATA_WKT_RESERVED, vec![0x00]),
                make_covr_data(DATA_WKT_JPEG, vec![0xFF, 0xD8, 0xFF, 0xE0, 0x11]),
                make_covr_data(DATA_WKT_BMP, vec![0x42, 0x4D, 0x01, 0x02]),
            ],
        );
        let root = Mp4Box::with_children(
            ATOM_ROOT,
            vec![
                Mp4Box::with_children(
                    ATOM_MOOV,
                    vec![Mp4Box::with_children(
                        ATOM_UDTA,
                        vec![Mp4Box::with_children(
                            ATOM_META,
                            vec![Mp4Box::with_children(ATOM_ILST, vec![covr_box])],
                        )],
                    )],
                ),
                make_pnot(ATOM_DATA, 1),
                make_pnot(ATOM_PICT_UPPER, 1),
                make_binary(ATOM_PICT_UPPER, vec![0xAA, 0xBB, 0xCC]),
                make_binary(ATOM_THUM, b"nope!".to_vec()),
                make_binary(ATOM_THUM, b".PNG\x00\x01".to_vec()),
            ],
        );

        let attachments = mp4_get_attachments(&root);
        assert_eq!(attachments.len(), 4);

        assert_eq!(attachments[0].name, "/moov/udta/meta/ilst/covr/data[1]");
        assert_eq!(attachments[0].mime.as_deref(), Some("image/jpeg"));
        assert_eq!(attachments[0].description, "Cover picture");
        assert_eq!(attachments[0].data, vec![0xFF, 0xD8, 0xFF, 0xE0, 0x11]);

        assert_eq!(attachments[1].name, "/moov/udta/meta/ilst/covr/data[2]");
        assert_eq!(attachments[1].mime.as_deref(), Some("image/bmp"));
        assert_eq!(attachments[1].data, vec![0x42, 0x4D, 0x01, 0x02]);

        assert_eq!(attachments[2].name, "pnot[1]");
        assert_eq!(attachments[2].mime.as_deref(), Some("image/x-pict"));
        assert_eq!(attachments[2].description, "Quickdraw image");
        assert_eq!(attachments[2].data, vec![0xAA, 0xBB, 0xCC]);

        assert_eq!(attachments[3].name, "thum[1]");
        assert_eq!(attachments[3].mime.as_deref(), Some("image/png"));
        assert_eq!(attachments[3].description, "Cover picture");
        assert_eq!(attachments[3].data, b".PNG\x00\x01");
    }
}
