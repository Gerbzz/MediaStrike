//! Pure-Rust port of `videolan/vlc` header `modules/demux/dash/mp4/IndexReader.hpp`
//! (DASH MP4 segment index (`sidx`) reader).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/demux/dash/mp4/IndexReader.hpp`
//!   (with corresponding implementation semantics from `IndexReader.cpp` and
//!   base class interface from `modules/demux/adaptive/mp4/AtomsReader.hpp`)
//! - Copyright (C) 2015 - VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Virtual root atom type (`ATOM_root`).
pub const ATOM_ROOT: VlcFourcc = VlcFourcc::from_bytes(*b"root");

/// Segment Index atom type (`ATOM_sidx`, ISO/IEC 14496-12 `sidx`).
pub const ATOM_SIDX: VlcFourcc = VlcFourcc::from_bytes(*b"sidx");

/// Extended UUID atom type (`ATOM_uuid`).
pub const ATOM_UUID: VlcFourcc = VlcFourcc::from_bytes(*b"uuid");

/// Single reference entry inside an MP4 `sidx` box (`MP4_Box_sidx_item_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4BoxSidxItem {
    pub referenced_size: u32,
    pub subsegment_duration: u32,
    pub reference_type: u8,
    pub starts_with_sap: bool,
    pub sap_type: u8,
    pub sap_delta_time: u32,
}

/// Parsed payload of an ISO BMFF Segment Index (`sidx`) box (`MP4_Box_data_sidx_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4BoxDataSidx {
    pub version: u8,
    pub flags: u32,
    pub reference_id: u32,
    pub timescale: u32,
    pub earliest_presentation_time: u64,
    pub first_offset: u64,
    pub reference_count: u16,
    pub items: Vec<Mp4BoxSidxItem>,
}

/// Box-specific parsed payload (`MP4_Box_data_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Mp4BoxData {
    #[default]
    None,
    Sidx(Mp4BoxDataSidx),
    Raw(Vec<u8>),
}

/// Lightweight MP4 atom/box node (`MP4_Box_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4Box {
    pub box_type: VlcFourcc,
    pub pos: u64,
    pub size: u64,
    pub data: Mp4BoxData,
    pub children: Vec<Mp4Box>,
}

impl Mp4Box {
    /// Creates a new box node with empty payload and no children.
    pub fn new(box_type: VlcFourcc, pos: u64, size: u64) -> Self {
        Self {
            box_type,
            pos,
            size,
            data: Mp4BoxData::None,
            children: Vec::new(),
        }
    }

    /// Recursively locates the first box matching `box_type` (`MP4_BoxGet`).
    pub fn find_box(&self, box_type: VlcFourcc) -> Option<&Mp4Box> {
        if self.box_type == box_type {
            return Some(self);
        }
        for child in &self.children {
            if let Some(found) = child.find_box(box_type) {
                return Some(found);
            }
        }
        None
    }

    /// Recursively locates the first box matching a 4-byte ASCII atom name
    /// (e.g., `"sidx"`).
    pub fn get_by_name(&self, atom_name: &str) -> Option<&Mp4Box> {
        let bytes = atom_name.as_bytes();
        if bytes.len() != 4 {
            return None;
        }
        let fourcc = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        self.find_box(fourcc)
    }
}

/// Subsegment split point generated from a `sidx` index
/// (`adaptive::playlist::SegmentInformation::SplitPoint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SplitPoint {
    pub offset: u64,
    pub time: u64,
    pub duration: u64,
}

/// Playlist representation contract consumed by [`IndexReader::parse_index`]
/// (`adaptive::playlist::BaseRepresentation`).
pub trait BaseRepresentation {
    /// Replaces the representation timescale attribute (`TimescaleAttr`).
    fn replace_timescale(&mut self, timescale: u64);

    /// Splits the representation's segment base using parsed index points.
    fn split_using_index(&mut self, split_list: &[SplitPoint]);

    /// Optional debug hook corresponding to `rep->getPlaylist()->debug()`.
    fn on_playlist_debug(&mut self) {}
}

/// Standalone pure-Rust representation state implementing [`BaseRepresentation`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DashRepresentation {
    pub timescale: Option<u64>,
    pub split_points: Vec<SplitPoint>,
    pub debug_invocations: usize,
}

impl BaseRepresentation for DashRepresentation {
    fn replace_timescale(&mut self, timescale: u64) {
        self.timescale = Some(timescale);
    }

    fn split_using_index(&mut self, split_list: &[SplitPoint]) {
        self.split_points = split_list.to_vec();
    }

    fn on_playlist_debug(&mut self) {
        self.debug_invocations = self.debug_invocations.saturating_add(1);
    }
}

/// Base MP4 atom reader (`adaptive::mp4::AtomsReader`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AtomsReader {
    object_name: Option<String>,
    rootbox: Option<Mp4Box>,
}

impl AtomsReader {
    /// Constructs a new `AtomsReader` bound to an optional VLC object label.
    pub fn new(object_name: Option<impl Into<String>>) -> Self {
        Self {
            object_name: object_name.map(Into::into),
            rootbox: None,
        }
    }

    /// Returns the optional VLC object label associated with this reader.
    pub fn object_name(&self) -> Option<&str> {
        self.object_name.as_deref()
    }

    /// Releases any previously parsed MP4 box tree (`AtomsReader::clean()`).
    pub fn clean(&mut self) {
        self.rootbox = None;
    }

    /// Returns a reference to the parsed root box, if present.
    pub fn root_box(&self) -> Option<&Mp4Box> {
        self.rootbox.as_ref()
    }

    /// Parses top-level ISO BMFF atoms from `block` into `rootbox`
    /// (`AtomsReader::parseBlock(block_t *)`).
    pub fn parse_block(&mut self, block: &VlcFrame) -> bool {
        if self.rootbox.is_some() {
            self.clean();
        }

        let buf = &block.data;
        let mut root = Mp4Box::new(ATOM_ROOT, 0, buf.len() as u64);
        let mut offset = 0usize;

        while offset < buf.len() {
            let Some((atom, next_offset)) = parse_mp4_box(buf, offset) else {
                break;
            };
            root.children.push(atom);
            if next_offset <= offset {
                break;
            }
            offset = next_offset;
        }

        self.rootbox = Some(root);
        true
    }
}

/// DASH MP4 Segment Index reader (`dash::mp4::IndexReader`).
///
/// Mirrors `class IndexReader : public AtomsReader` from
/// `modules/demux/dash/mp4/IndexReader.hpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IndexReader {
    atoms: AtomsReader,
}

impl IndexReader {
    /// Creates a new `IndexReader` (`IndexReader::IndexReader(vlc_object_t *)`).
    pub fn new(object_name: Option<impl Into<String>>) -> Self {
        Self {
            atoms: AtomsReader::new(object_name),
        }
    }

    /// Returns an immutable reference to the underlying [`AtomsReader`].
    pub fn atoms_reader(&self) -> &AtomsReader {
        &self.atoms
    }

    /// Returns a mutable reference to the underlying [`AtomsReader`].
    pub fn atoms_reader_mut(&mut self) -> &mut AtomsReader {
        &mut self.atoms
    }

    /// Releases any cached MP4 box tree (`AtomsReader::clean()`).
    pub fn clean(&mut self) {
        self.atoms.clean();
    }

    /// Parses raw MP4 boxes from `block` (`AtomsReader::parseBlock()`).
    pub fn parse_block(&mut self, block: &VlcFrame) -> bool {
        self.atoms.parse_block(block)
    }

    /// Parses an MP4 `sidx` index box from `block` and populates `rep`
    /// (`IndexReader::parseIndex(block_t *, BaseRepresentation *, uint64_t)`).
    ///
    /// Returns `false` if `rep` is `None`, block parsing fails, or a `sidx`
    /// box has `timescale == 0` or overflows offset arithmetic. If the block
    /// contains no `sidx` box, returns `true` without modifying `rep`.
    pub fn parse_index<R: BaseRepresentation + ?Sized>(
        &mut self,
        block: &VlcFrame,
        rep: Option<&mut R>,
        file_offset: u64,
    ) -> bool {
        let Some(rep) = rep else {
            return false;
        };

        self.parse_index_checked(block, rep, file_offset).is_ok()
    }

    /// Checked variant of [`Self::parse_index`] returning the number of split
    /// points applied (or `0` when no `sidx` box is present) and descriptive
    /// [`VlcError`] diagnostics on malformed input.
    pub fn parse_index_checked<R: BaseRepresentation + ?Sized>(
        &mut self,
        block: &VlcFrame,
        rep: &mut R,
        file_offset: u64,
    ) -> VlcResult<usize> {
        if !self.atoms.parse_block(block) {
            return Err(VlcError::Generic("failed to parse MP4 atoms block".to_owned()));
        }

        let Some(root) = self.atoms.root_box() else {
            return Err(VlcError::Generic("missing root MP4 box".to_owned()));
        };

        let Some(sidx_box) = root.find_box(ATOM_SIDX) else {
            return Ok(0);
        };

        let Mp4BoxData::Sidx(sidx) = &sidx_box.data else {
            return Err(VlcError::InvalidArg("malformed sidx box payload".to_owned()));
        };

        if sidx.timescale == 0 {
            return Err(VlcError::InvalidArg("sidx box has zero timescale".to_owned()));
        }

        // `sidx` refers to offsets from the end of the `sidx` box in the file + first_offset.
        let initial_offset = sidx
            .first_offset
            .checked_add(file_offset)
            .and_then(|v| v.checked_add(sidx_box.pos))
            .and_then(|v| v.checked_add(sidx_box.size))
            .ok_or_else(|| VlcError::InvalidArg("sidx initial offset overflow".to_owned()))?;

        let mut point = SplitPoint {
            offset: initial_offset,
            time: 0,
            duration: 0,
        };
        let mut split_list = Vec::with_capacity(sidx.items.len());

        for item in &sidx.items {
            split_list.push(point);
            point.offset = point
                .offset
                .checked_add(u64::from(item.referenced_size))
                .ok_or_else(|| VlcError::InvalidArg("sidx referenced offset overflow".to_owned()))?;
            point.duration = u64::from(item.subsegment_duration);
            point.time = point.time.saturating_add(point.duration);
        }

        let count = split_list.len();
        rep.replace_timescale(u64::from(sidx.timescale));
        rep.split_using_index(&split_list);
        rep.on_playlist_debug();

        Ok(count)
    }
}

impl Deref for IndexReader {
    type Target = AtomsReader;

    fn deref(&self) -> &Self::Target {
        &self.atoms
    }
}

impl DerefMut for IndexReader {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.atoms
    }
}

fn read_be_u16(buf: &[u8], off: usize) -> Option<u16> {
    let bytes: [u8; 2] = buf.get(off..off.checked_add(2)?)?.try_into().ok()?;
    Some(u16::from_be_bytes(bytes))
}

fn read_be_u32(buf: &[u8], off: usize) -> Option<u32> {
    let bytes: [u8; 4] = buf.get(off..off.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_be_bytes(bytes))
}

fn read_be_u64(buf: &[u8], off: usize) -> Option<u64> {
    let bytes: [u8; 8] = buf.get(off..off.checked_add(8)?)?.try_into().ok()?;
    Some(u64::from_be_bytes(bytes))
}

fn parse_mp4_box(buf: &[u8], offset: usize) -> Option<(Mp4Box, usize)> {
    let size32 = read_be_u32(buf, offset)?;
    let type_bytes: [u8; 4] = buf.get(offset.checked_add(4)?..offset.checked_add(8)?)?.try_into().ok()?;
    let box_type = VlcFourcc::from_bytes(type_bytes);

    let (box_size, mut header_size) = match size32 {
        0 => ((buf.len() - offset) as u64, 8usize),
        1 => {
            let large = read_be_u64(buf, offset.checked_add(8)?)?;
            (large, 16usize)
        }
        n => (u64::from(n), 8usize),
    };

    if box_type == ATOM_UUID {
        header_size = header_size.checked_add(16)?;
    }

    if box_size < header_size as u64 {
        return None;
    }

    let box_size_usize = usize::try_from(box_size).ok()?;
    let end = offset.checked_add(box_size_usize)?;
    if end > buf.len() {
        return None;
    }

    let payload_start = offset.checked_add(header_size)?;
    let payload = &buf[payload_start..end];

    let mut mp4_box = Mp4Box::new(box_type, offset as u64, box_size);
    if box_type == ATOM_SIDX {
        if let Some(sidx) = parse_sidx_payload(payload) {
            mp4_box.data = Mp4BoxData::Sidx(sidx);
        }
    } else {
        mp4_box.data = Mp4BoxData::Raw(payload.to_vec());
    }

    Some((mp4_box, end))
}

fn parse_sidx_payload(payload: &[u8]) -> Option<Mp4BoxDataSidx> {
    if payload.len() < 12 {
        return None;
    }

    let version = payload[0];
    if version > 1 {
        return None;
    }
    let flags = (u32::from(payload[1]) << 16) | (u32::from(payload[2]) << 8) | u32::from(payload[3]);
    let reference_id = read_be_u32(payload, 4)?;
    let timescale = read_be_u32(payload, 8)?;

    let (earliest_presentation_time, first_offset, mut cursor) = if version == 0 {
        let ept = u64::from(read_be_u32(payload, 12)?);
        let first_off = u64::from(read_be_u32(payload, 16)?);
        (ept, first_off, 20usize)
    } else {
        let ept = read_be_u64(payload, 12)?;
        let first_off = read_be_u64(payload, 20)?;
        (ept, first_off, 28usize)
    };

    // 2 reserved bytes + 2-byte reference_count
    let _reserved = read_be_u16(payload, cursor)?;
    cursor = cursor.checked_add(2)?;
    let reference_count = read_be_u16(payload, cursor)?;
    cursor = cursor.checked_add(2)?;

    let needed = usize::from(reference_count).checked_mul(12)?;
    if payload.len().saturating_sub(cursor) < needed {
        return None;
    }

    let mut items = Vec::with_capacity(usize::from(reference_count));
    for _ in 0..reference_count {
        let word0 = read_be_u32(payload, cursor)?;
        let subsegment_duration = read_be_u32(payload, cursor + 4)?;
        let word2 = read_be_u32(payload, cursor + 8)?;
        cursor += 12;

        items.push(Mp4BoxSidxItem {
            referenced_size: word0 & 0x7FFF_FFFF,
            subsegment_duration,
            reference_type: ((word0 >> 31) & 1) as u8,
            starts_with_sap: (word2 >> 31) != 0,
            sap_type: ((word2 >> 28) & 0x07) as u8,
            sap_delta_time: word2 & 0x0FFF_FFFF,
        });
    }

    Some(Mp4BoxDataSidx {
        version,
        flags,
        reference_id,
        timescale,
        earliest_presentation_time,
        first_offset,
        reference_count,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_mp4_box(fourcc: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let total_size = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(total_size as usize);
        out.extend_from_slice(&total_size.to_be_bytes());
        out.extend_from_slice(&fourcc);
        out.extend_from_slice(payload);
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn build_sidx_box(
        version: u8,
        flags: u32,
        reference_id: u32,
        timescale: u32,
        earliest_pts: u64,
        first_offset: u64,
        items: &[(u8, u32, u32, bool, u8, u32)],
    ) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.push(version);
        payload.push(((flags >> 16) & 0xFF) as u8);
        payload.push(((flags >> 8) & 0xFF) as u8);
        payload.push((flags & 0xFF) as u8);
        payload.extend_from_slice(&reference_id.to_be_bytes());
        payload.extend_from_slice(&timescale.to_be_bytes());
        if version == 0 {
            payload.extend_from_slice(&(earliest_pts as u32).to_be_bytes());
            payload.extend_from_slice(&(first_offset as u32).to_be_bytes());
        } else {
            payload.extend_from_slice(&earliest_pts.to_be_bytes());
            payload.extend_from_slice(&first_offset.to_be_bytes());
        }
        payload.extend_from_slice(&0u16.to_be_bytes());
        payload.extend_from_slice(&(items.len() as u16).to_be_bytes());
        for &(ref_type, ref_size, duration, sap, sap_type, sap_delta) in items {
            let word0 = (u32::from(ref_type & 1) << 31) | (ref_size & 0x7FFF_FFFF);
            let word2 = (if sap { 1u32 << 31 } else { 0 })
                | (u32::from(sap_type & 0x07) << 28)
                | (sap_delta & 0x0FFF_FFFF);
            payload.extend_from_slice(&word0.to_be_bytes());
            payload.extend_from_slice(&duration.to_be_bytes());
            payload.extend_from_slice(&word2.to_be_bytes());
        }
        build_mp4_box(*b"sidx", &payload)
    }

    #[test]
    fn parse_sidx_v0_splits_representation_accurately() {
        let ftyp = build_mp4_box(*b"ftyp", b"isom\x00\x00\x02\x00isom");
        let sidx = build_sidx_box(
            0,
            0,
            1,
            90_000,
            180_000,
            64,
            &[
                (0, 1024, 90_000, true, 1, 0),
                (0, 2048, 180_000, true, 2, 150),
            ],
        );

        let ftyp_len = ftyp.len() as u64;
        let sidx_len = sidx.len() as u64;
        let mut data = ftyp;
        data.extend_from_slice(&sidx);
        let frame = VlcFrame::new(data);

        let mut reader = IndexReader::new(Some("dash-demux"));
        let mut rep = DashRepresentation::default();
        let file_offset = 500;

        assert!(reader.parse_index(&frame, Some(&mut rep), file_offset));
        assert_eq!(rep.timescale, Some(90_000));
        assert_eq!(rep.debug_invocations, 1);

        let expected_base = 64 + file_offset + ftyp_len + sidx_len;
        assert_eq!(
            rep.split_points,
            vec![
                SplitPoint {
                    offset: expected_base,
                    time: 0,
                    duration: 0,
                },
                SplitPoint {
                    offset: expected_base + 1024,
                    time: 90_000,
                    duration: 90_000,
                },
            ]
        );
    }

    #[test]
    fn parse_sidx_v1_large_offsets_and_sap_fields() {
        let sidx = build_sidx_box(
            1,
            0x00_0003,
            42,
            48_000,
            0x0001_0000_0000_1234,
            0x0000_0001_0000_0000,
            &[(1, 4096, 48_000, true, 3, 12)],
        );
        let sidx_len = sidx.len() as u64;
        let frame = VlcFrame::new(sidx);

        let mut reader = IndexReader::new(None::<String>);
        let mut rep = DashRepresentation::default();
        let count = reader.parse_index_checked(&frame, &mut rep, 0).expect("v1 sidx should parse");
        assert_eq!(count, 1);
        assert_eq!(rep.timescale, Some(48_000));
        assert_eq!(
            rep.split_points,
            vec![SplitPoint {
                offset: 0x0000_0001_0000_0000 + sidx_len,
                time: 0,
                duration: 0,
            }]
        );

        let root = reader.root_box().expect("root box must exist");
        let parsed_sidx = root.get_by_name("sidx").expect("sidx child must exist");
        match &parsed_sidx.data {
            Mp4BoxData::Sidx(data) => {
                assert_eq!(data.version, 1);
                assert_eq!(data.flags, 0x00_0003);
                assert_eq!(data.reference_id, 42);
                assert_eq!(data.earliest_presentation_time, 0x0001_0000_0000_1234);
                assert_eq!(data.items.len(), 1);
                assert_eq!(data.items[0].reference_type, 1);
                assert!(data.items[0].starts_with_sap);
                assert_eq!(data.items[0].sap_type, 3);
                assert_eq!(data.items[0].sap_delta_time, 12);
            }
            other => panic!("unexpected box data: {other:?}"),
        }
    }

    #[test]
    fn parse_index_rejects_zero_timescale_and_missing_rep() {
        let sidx_zero_ts = build_sidx_box(0, 0, 1, 0, 0, 0, &[(0, 512, 100, false, 0, 0)]);
        let frame_zero = VlcFrame::new(sidx_zero_ts);
        let mut reader = IndexReader::new(Some("test"));
        let mut rep = DashRepresentation::default();

        assert!(!reader.parse_index(&frame_zero, None::<&mut DashRepresentation>, 0));
        assert!(!reader.parse_index(&frame_zero, Some(&mut rep), 0));
        assert_eq!(rep.timescale, None);
        assert!(rep.split_points.is_empty());

        let ftyp_only = VlcFrame::new(build_mp4_box(*b"ftyp", b"dash\x00\x00\x00\x00dash"));
        assert!(reader.parse_index(&ftyp_only, Some(&mut rep), 0));
        assert_eq!(rep.timescale, None);
        assert!(rep.split_points.is_empty());
    }

    #[test]
    fn atoms_reader_cleans_and_handles_truncated_sidx() {
        let mut bad_sidx = build_sidx_box(0, 0, 1, 1000, 0, 0, &[(0, 100, 10, false, 0, 0)]);
        bad_sidx.truncate(bad_sidx.len() - 4);
        let bad_frame = VlcFrame::new(bad_sidx);

        let mut reader = IndexReader::new(Some("cleanup-check"));
        let mut rep = DashRepresentation::default();
        assert!(reader.parse_index(&bad_frame, Some(&mut rep), 0));
        assert_eq!(rep.timescale, None);
        assert!(reader.root_box().is_some());

        reader.clean();
        assert!(reader.root_box().is_none());
    }
}
