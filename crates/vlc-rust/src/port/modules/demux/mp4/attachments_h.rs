//! Pure-Rust port of `videolan/vlc` header `modules/demux/mp4/attachments.h`
//! (and the attachment/cover-art extraction contracts defined for MP4 demuxing).
//!
//! Upstream source: `modules/demux/mp4/attachments.h`
//! Copyright (C) 2001-2015 VLC authors and VideoLAN, 2019 VideoLabs.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// FourCC for the MP4 `data` metadata value atom (`ATOM_data`).
pub const ATOM_DATA: VlcFourcc = VlcFourcc::from_bytes(*b"data");

/// FourCC for the QuickTime `pnot` preview atom (`ATOM_pnot`).
pub const ATOM_PNOT: VlcFourcc = VlcFourcc::from_bytes(*b"pnot");

/// FourCC for the QuickTime lowercase `pict` atom (`ATOM_pict`).
pub const ATOM_PICT_LOWER: VlcFourcc = VlcFourcc::from_bytes(*b"pict");

/// FourCC for the QuickTime uppercase `PICT` atom (`ATOM_PICT`).
pub const ATOM_PICT_UPPER: VlcFourcc = VlcFourcc::from_bytes(*b"PICT");

/// FourCC for the MP4 `thum` thumbnail atom (`ATOM_thum`).
pub const ATOM_THUM: VlcFourcc = VlcFourcc::from_bytes(*b"thum");

/// FourCC for the iTunes `covr` cover-art atom (`ATOM_covr`).
pub const ATOM_COVR: VlcFourcc = VlcFourcc::from_bytes(*b"covr");

/// Metadata key used in [`VlcMeta`] for cover artwork URLs (`vlc_meta_ArtworkURL`).
pub const VLC_META_ARTWORK_URL: &str = "artwork_url";

/// Ordered candidate box paths probed by [`MP4_GetMetaRoot`] (`psz_meta_roots`).
pub const META_ROOTS: [&str; 6] = [
    "/moov/udta/meta/ilst",
    "/moov/meta/ilst",
    "/moov/udta/meta",
    "/moov/udta",
    "/meta/ilst",
    "/udta",
];

/// Well-known data type tags inside an MP4 `data` atom (`e_wellknowntype` from `libmp4.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WellKnownType {
    #[default]
    Reserved,
    Utf8,
    Utf16,
    Sjis,
    Utf8Sort,
    Utf16Sort,
    Jpeg,
    Png,
    BeSigned,
    BeUnsigned,
    BeFloat32,
    BeFloat64,
    Bmp,
    QuickTimeMetadataAtom,
    Other(i32),
}

impl WellKnownType {
    /// Converts a raw integer `e_wellknowntype` value into [`WellKnownType`].
    pub const fn from_raw(value: i32) -> Self {
        match value {
            0 => Self::Reserved,
            1 => Self::Utf8,
            2 => Self::Utf16,
            3 => Self::Sjis,
            4 => Self::Utf8Sort,
            5 => Self::Utf16Sort,
            13 => Self::Jpeg,
            14 => Self::Png,
            21 => Self::BeSigned,
            22 => Self::BeUnsigned,
            23 => Self::BeFloat32,
            24 => Self::BeFloat64,
            27 => Self::Bmp,
            28 => Self::QuickTimeMetadataAtom,
            other => Self::Other(other),
        }
    }

    /// Converts this [`WellKnownType`] back to its raw integer code.
    pub const fn to_raw(self) -> i32 {
        match self {
            Self::Reserved => 0,
            Self::Utf8 => 1,
            Self::Utf16 => 2,
            Self::Sjis => 3,
            Self::Utf8Sort => 4,
            Self::Utf16Sort => 5,
            Self::Jpeg => 13,
            Self::Png => 14,
            Self::BeSigned => 21,
            Self::BeUnsigned => 22,
            Self::BeFloat32 => 23,
            Self::BeFloat64 => 24,
            Self::Bmp => 27,
            Self::QuickTimeMetadataAtom => 28,
            Self::Other(v) => v,
        }
    }
}

/// Detected embedded image format (`enum detectedImageType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DetectedImageType {
    #[default]
    Unknown,
    Jpeg,
    Png,
    Bmp,
}

impl DetectedImageType {
    /// Maps a [`WellKnownType`] to a [`DetectedImageType`] (`wellKnownToimageType`).
    pub const fn from_well_known(wkt: WellKnownType) -> Self {
        match wkt {
            WellKnownType::Jpeg => Self::Jpeg,
            WellKnownType::Png => Self::Png,
            WellKnownType::Bmp => Self::Bmp,
            _ => Self::Unknown,
        }
    }

    /// Probes raw image bytes for known magic headers (`probeImageType`).
    ///
    /// Matches upstream VLC behavior: requires `data.len() > 4` and checks
    /// JPEG (`\xFF\xD8\xFF`) or `".PNG"` signatures.
    pub fn probe(data: &[u8]) -> Self {
        if data.len() > 4 {
            if data.starts_with(b"\xFF\xD8\xFF") {
                return Self::Jpeg;
            }
            if data.starts_with(b".PNG") {
                return Self::Png;
            }
        }
        Self::Unknown
    }

    /// Returns the MIME type corresponding to this image type (`getMimeType`).
    pub const fn mime_type(self) -> Option<&'static str> {
        match self {
            Self::Jpeg => Some("image/jpeg"),
            Self::Png => Some("image/png"),
            Self::Bmp => Some("image/bmp"),
            Self::Unknown => None,
        }
    }
}

/// Payload of an MP4 `data` box (`MP4_Box_data_data_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Mp4BoxDataData {
    pub country: u16,
    pub locale: u16,
    pub well_known_type: WellKnownType,
    pub blob: Vec<u8>,
}

/// Payload of a QuickTime `pnot` preview box (`MP4_Box_data_pnot_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4BoxDataPnot {
    pub date: u32,
    pub box_type: VlcFourcc,
    pub index: u16,
}

/// Generic binary blob payload (`MP4_Box_data_binary_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Mp4BoxDataBinary {
    pub blob: Vec<u8>,
}

/// Typed payload stored on an [`Mp4Box`] (`MP4_Box_data_t` subset for attachments).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum Mp4BoxData {
    #[default]
    None,
    Data(Mp4BoxDataData),
    Pnot(Mp4BoxDataPnot),
    Binary(Mp4BoxDataBinary),
}

/// Pure-Rust representation of an MP4 box node (`MP4_Box_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mp4Box {
    pub box_type: VlcFourcc,
    pub index: u32,
    pub data: Mp4BoxData,
    pub children: Vec<Mp4Box>,
}

impl Mp4Box {
    /// Creates an empty container box with the given FourCC.
    pub fn new(box_type: VlcFourcc) -> Self {
        Self {
            box_type,
            index: 0,
            data: Mp4BoxData::None,
            children: Vec::new(),
        }
    }

    /// Creates a box holding `data` (`MP4_Box_data_data_t`) payload.
    pub fn with_data(box_type: VlcFourcc, payload: Mp4BoxDataData) -> Self {
        Self {
            box_type,
            index: 0,
            data: Mp4BoxData::Data(payload),
            children: Vec::new(),
        }
    }

    /// Creates a box holding `pnot` (`MP4_Box_data_pnot_t`) payload.
    pub fn with_pnot(box_type: VlcFourcc, payload: Mp4BoxDataPnot) -> Self {
        Self {
            box_type,
            index: 0,
            data: Mp4BoxData::Pnot(payload),
            children: Vec::new(),
        }
    }

    /// Creates a box holding generic binary (`MP4_Box_data_binary_t`) payload.
    pub fn with_binary(box_type: VlcFourcc, blob: Vec<u8>) -> Self {
        Self {
            box_type,
            index: 0,
            data: Mp4BoxData::Binary(Mp4BoxDataBinary { blob }),
            children: Vec::new(),
        }
    }

    /// Attaches child boxes in builder style.
    pub fn with_children(mut self, children: Vec<Mp4Box>) -> Self {
        self.children = children;
        self
    }

    /// Appends a single child box.
    pub fn add_child(&mut self, child: Mp4Box) {
        self.children.push(child);
    }

    /// Resolves the parent container and leaf FourCC for a `/`-separated box path.
    fn resolve_parent_and_leaf<'a>(&'a self, path: &str) -> Option<(&'a Mp4Box, VlcFourcc)> {
        let trimmed = path.trim_start_matches('/');
        if trimmed.is_empty() {
            return None;
        }
        let mut parts = trimmed.split('/').peekable();
        let mut current = self;
        while let Some(seg) = parts.next() {
            let fourcc = parse_fourcc_segment(seg)?;
            if parts.peek().is_none() {
                return Some((current, fourcc));
            }
            current = current.children.iter().find(|c| c.box_type == fourcc)?;
        }
        None
    }

    /// Finds the first box matching a `/`-separated path (`MP4_BoxGet`).
    pub fn get(&self, path: &str) -> Option<&Mp4Box> {
        let (parent, leaf) = self.resolve_parent_and_leaf(path)?;
        parent.children.iter().find(|c| c.box_type == leaf)
    }

    /// Counts direct matching siblings at the end of `path` (`MP4_BoxCount`).
    pub fn count(&self, path: &str) -> usize {
        match self.resolve_parent_and_leaf(path) {
            Some((parent, leaf)) => parent.children.iter().filter(|c| c.box_type == leaf).count(),
            None => 0,
        }
    }

    /// Finds the `nth` (0-based) child box with the given FourCC (`MP4_BoxGetVa(..., "/%4.4s[%u]", ...)`).
    pub fn get_indexed_child(&self, fourcc: VlcFourcc, nth: usize) -> Option<&Mp4Box> {
        self.children
            .iter()
            .filter(|c| c.box_type == fourcc)
            .nth(nth)
    }

    /// Iterates over all matching sibling boxes at the leaf of `path`.
    fn iter_matching<'a>(&'a self, path: &str) -> Box<dyn Iterator<Item = &'a Mp4Box> + 'a> {
        match self.resolve_parent_and_leaf(path) {
            Some((parent, leaf)) => {
                Box::new(parent.children.iter().filter(move |c| c.box_type == leaf))
            }
            None => Box::new(std::iter::empty()),
        }
    }
}

/// Parses a 4-byte FourCC path segment.
fn parse_fourcc_segment(seg: &str) -> Option<VlcFourcc> {
    let bytes = seg.as_bytes();
    if bytes.len() != 4 {
        return None;
    }
    Some(VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Pure-Rust representation of VLC's `input_attachment_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

impl InputAttachment {
    /// Creates a new attachment (`vlc_input_attachment_New`).
    pub fn new(
        name: impl Into<String>,
        mime: impl Into<String>,
        description: impl Into<String>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            name: name.into(),
            mime: mime.into(),
            description: description.into(),
            data,
        }
    }
}

/// Iterates over valid `covr/data` boxes, yielding `(0_based_sibling_index, box_ref, image_type)`.
fn iter_valid_covr_meta<'a>(
    meta_root: &'a Mp4Box,
) -> impl Iterator<Item = (usize, &'a Mp4Box, DetectedImageType)> + 'a {
    meta_root
        .iter_matching("covr/data")
        .enumerate()
        .filter_map(|(idx, data_box)| {
            let Mp4BoxData::Data(ref payload) = data_box.data else {
                return None;
            };
            let img_type = DetectedImageType::from_well_known(payload.well_known_type);
            if img_type == DetectedImageType::Unknown {
                return None;
            }
            Some((idx, data_box, img_type))
        })
}

/// Iterates over valid `pnot` boxes, yielding `(0_based_sibling_index, box_ref, pnot_data)`.
fn iter_valid_pnot_meta<'a>(
    root: &'a Mp4Box,
) -> impl Iterator<Item = (usize, &'a Mp4Box, Mp4BoxDataPnot)> + 'a {
    root.iter_matching("pnot")
        .enumerate()
        .filter_map(|(idx, pnot_box)| {
            let Mp4BoxData::Pnot(pnot) = pnot_box.data else {
                return None;
            };
            if pnot.box_type != ATOM_PICT_UPPER && pnot.box_type != ATOM_PICT_LOWER {
                return None;
            }
            Some((idx, pnot_box, pnot))
        })
}

/// Iterates over valid `thum` boxes, yielding `(0_based_sibling_index, box_ref, image_type, blob)`.
fn iter_valid_thum_meta<'a>(
    root: &'a Mp4Box,
) -> impl Iterator<Item = (usize, &'a Mp4Box, DetectedImageType, &'a [u8])> + 'a {
    root.iter_matching("thum")
        .enumerate()
        .filter_map(|(idx, thum_box)| {
            let Mp4BoxData::Binary(ref bin) = thum_box.data else {
                return None;
            };
            let img_type = DetectedImageType::probe(&bin.blob);
            if img_type == DetectedImageType::Unknown {
                return None;
            }
            Some((idx, thum_box, img_type, bin.blob.as_slice()))
        })
}

/// Finds the MP4 metadata root box and records its matched path (`MP4_GetMetaRoot`).
///
/// Probes [`META_ROOTS`] in priority order and returns the first matching box.
#[allow(non_snake_case)]
pub fn MP4_GetMetaRoot<'a>(
    root: &'a Mp4Box,
    path_out: &mut Option<&'static str>,
) -> Option<&'a Mp4Box> {
    for &candidate in &META_ROOTS {
        if let Some(found) = root.get(candidate) {
            *path_out = Some(candidate);
            return Some(found);
        }
    }
    *path_out = None;
    None
}

/// Ergonomic Rust helper for [`MP4_GetMetaRoot`].
pub fn mp4_get_meta_root(root: &Mp4Box) -> Option<(&Mp4Box, &'static str)> {
    let mut path = None;
    MP4_GetMetaRoot(root, &mut path).and_then(|b| path.map(|p| (b, p)))
}

/// Populates [`VLC_META_ARTWORK_URL`] on `meta` with the first valid cover art URI
/// (`MP4_GetCoverMetaURI`).
///
/// Priority matches upstream VLC:
/// 1. `attachment://{meta_path}/covr/data[{idx}]` under `meta_root`
/// 2. `attachment://pnot[{idx}]` under `root`
/// 3. `attachment://thum[{idx}]` under `root`
#[allow(non_snake_case)]
pub fn MP4_GetCoverMetaURI(
    root: &Mp4Box,
    meta_root: Option<&Mp4Box>,
    meta_path: Option<&str>,
    meta: &mut VlcMeta,
) -> VlcResult<()> {
    if let Some(mr) = meta_root {
        let mp = meta_path.ok_or_else(|| {
            VlcError::InvalidArg("meta_path must be provided when meta_root is Some".to_string())
        })?;
        if let Some((idx, _, _)) = iter_valid_covr_meta(mr).next() {
            meta.set(
                VLC_META_ARTWORK_URL,
                format!("attachment://{mp}/covr/data[{idx}]"),
            );
            return Ok(());
        }
    }

    if let Some((idx, _, _)) = iter_valid_pnot_meta(root).next() {
        meta.set(VLC_META_ARTWORK_URL, format!("attachment://pnot[{idx}]"));
        return Ok(());
    }

    if let Some((idx, _, _, _)) = iter_valid_thum_meta(root).next() {
        meta.set(VLC_META_ARTWORK_URL, format!("attachment://thum[{idx}]"));
        return Ok(());
    }

    Err(VlcError::NotFound(
        "no cover art attachment found in MP4 boxes".to_string(),
    ))
}

/// Extracts all cover-art, QuickDraw `pnot`, and `thum` attachments from an MP4 box tree
/// (`MP4_GetAttachments`).
#[allow(non_snake_case)]
pub fn MP4_GetAttachments(root: &Mp4Box) -> Vec<InputAttachment> {
    let mut attachments = Vec::new();

    if let Some((meta_root, meta_root_path)) = mp4_get_meta_root(root) {
        for (idx, data_box, img_type) in iter_valid_covr_meta(meta_root) {
            if let (Mp4BoxData::Data(payload), Some(mime)) =
                (&data_box.data, img_type.mime_type())
            {
                let name = format!("{meta_root_path}/covr/data[{idx}]");
                attachments.push(InputAttachment::new(
                    name,
                    mime,
                    "Cover picture",
                    payload.blob.clone(),
                ));
            }
        }
    }

    for (idx, _, pnot) in iter_valid_pnot_meta(root) {
        let Some(pict_idx) = usize::from(pnot.index).checked_sub(1) else {
            continue;
        };
        if let Some(pict_box) = root.get_indexed_child(pnot.box_type, pict_idx) {
            if let Mp4BoxData::Binary(ref bin) = pict_box.data {
                let location = format!("pnot[{idx}]");
                attachments.push(InputAttachment::new(
                    location,
                    "image/x-pict",
                    "Quickdraw image",
                    bin.blob.clone(),
                ));
            }
        }
    }

    for (idx, _, img_type, blob) in iter_valid_thum_meta(root) {
        if let Some(mime) = img_type.mime_type() {
            let location = format!("thum[{idx}]");
            attachments.push(InputAttachment::new(
                location,
                mime,
                "Cover picture",
                blob.to_vec(),
            ));
        }
    }

    attachments
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fourcc(tag: &[u8; 4]) -> VlcFourcc {
        VlcFourcc::from_bytes(*tag)
    }

    #[test]
    fn meta_root_priority_order() {
        let root = Mp4Box::new(fourcc(b"root")).with_children(vec![
            Mp4Box::new(fourcc(b"udta")),
            Mp4Box::new(fourcc(b"moov")).with_children(vec![
                Mp4Box::new(fourcc(b"meta")).with_children(vec![Mp4Box::new(fourcc(b"ilst"))]),
                Mp4Box::new(fourcc(b"udta")).with_children(vec![
                    Mp4Box::new(fourcc(b"meta")).with_children(vec![Mp4Box::new(fourcc(b"ilst"))]),
                ]),
            ]),
        ]);

        let mut path = None;
        let found = MP4_GetMetaRoot(&root, &mut path);
        assert!(found.is_some());
        assert_eq!(path, Some("/moov/udta/meta/ilst"));
    }

    #[test]
    fn cover_meta_uri_skips_invalid_covr_and_indexes_correctly() {
        let invalid_data = Mp4Box::with_data(
            ATOM_DATA,
            Mp4BoxDataData {
                well_known_type: WellKnownType::Utf8,
                blob: b"not-an-image".to_vec(),
                ..Default::default()
            },
        );
        let valid_png = Mp4Box::with_data(
            ATOM_DATA,
            Mp4BoxDataData {
                well_known_type: WellKnownType::Png,
                blob: vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A],
                ..Default::default()
            },
        );
        let root = Mp4Box::new(fourcc(b"root")).with_children(vec![
            Mp4Box::new(fourcc(b"moov")).with_children(vec![Mp4Box::new(fourcc(b"meta"))
                .with_children(vec![Mp4Box::new(fourcc(b"ilst")).with_children(vec![
                    Mp4Box::new(ATOM_COVR).with_children(vec![invalid_data, valid_png]),
                ])])]),
        ]);

        let (mr, mp) = mp4_get_meta_root(&root).expect("meta root");
        let mut meta = VlcMeta::new();
        MP4_GetCoverMetaURI(&root, Some(mr), Some(mp), &mut meta).expect("cover URI");
        assert_eq!(
            meta.get(VLC_META_ARTWORK_URL),
            Some("attachment:///moov/meta/ilst/covr/data[1]")
        );
    }

    #[test]
    fn attachments_extracts_covr_pnot_and_thum() {
        let jpeg_blob = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        let pict_blob = vec![0x00, 0x11, 0x22, 0x33];
        let thum_png_blob = b".PNG\x0D\x0A".to_vec();

        let root = Mp4Box::new(fourcc(b"root")).with_children(vec![
            Mp4Box::new(fourcc(b"udta")).with_children(vec![
                Mp4Box::new(ATOM_COVR).with_children(vec![Mp4Box::with_data(
                    ATOM_DATA,
                    Mp4BoxDataData {
                        well_known_type: WellKnownType::Jpeg,
                        blob: jpeg_blob.clone(),
                        ..Default::default()
                    },
                )]),
            ]),
            Mp4Box::with_pnot(
                ATOM_PNOT,
                Mp4BoxDataPnot {
                    date: 0,
                    box_type: ATOM_PICT_UPPER,
                    index: 1,
                },
            ),
            Mp4Box::with_binary(ATOM_PICT_UPPER, pict_blob.clone()),
            Mp4Box::with_binary(ATOM_THUM, thum_png_blob.clone()),
        ]);

        let attachments = MP4_GetAttachments(&root);
        assert_eq!(attachments.len(), 3);

        assert_eq!(attachments[0].name, "/udta/covr/data[0]");
        assert_eq!(attachments[0].mime, "image/jpeg");
        assert_eq!(attachments[0].description, "Cover picture");
        assert_eq!(attachments[0].data, jpeg_blob);

        assert_eq!(attachments[1].name, "pnot[0]");
        assert_eq!(attachments[1].mime, "image/x-pict");
        assert_eq!(attachments[1].description, "Quickdraw image");
        assert_eq!(attachments[1].data, pict_blob);

        assert_eq!(attachments[2].name, "thum[0]");
        assert_eq!(attachments[2].mime, "image/png");
        assert_eq!(attachments[2].description, "Cover picture");
        assert_eq!(attachments[2].data, thum_png_blob);
    }

    #[test]
    fn cover_meta_uri_falls_back_to_pnot_and_thum_or_returns_err() {
        let empty_root = Mp4Box::new(fourcc(b"root"));
        let mut meta = VlcMeta::new();
        assert!(matches!(
            MP4_GetCoverMetaURI(&empty_root, None, None, &mut meta),
            Err(VlcError::NotFound(_))
        ));

        let thum_root = Mp4Box::new(fourcc(b"root"))
            .with_children(vec![Mp4Box::with_binary(ATOM_THUM, vec![0xFF, 0xD8, 0xFF, 0xDB, 0x01])]);
        MP4_GetCoverMetaURI(&thum_root, None, None, &mut meta).expect("thum fallback");
        assert_eq!(meta.get(VLC_META_ARTWORK_URL), Some("attachment://thum[0]"));
    }
}
