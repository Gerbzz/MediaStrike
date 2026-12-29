//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mp4/IndexReader.cpp`
//! (and companion interface `modules/demux/dash/mp4/IndexReader.hpp`).
//!
//! Copyright (C) 2015 - VideoLAN and VLC authors
//! SPDX-License-Identifier: LGPL-2.1-or-later
//!
//! Parses ISO BMFF `sidx` (Segment Index) boxes from a DASH initialization or
//! index block, derives byte-range [`SplitPoint`] entries for each referenced
//! subsegment, updates the representation timescale, and invokes
//! [`IndexRepresentation::split_using_index`].

use crate::prelude::*;

/// FourCC for the root virtual container box (`ATOM_root`).
pub const ATOM_ROOT: VlcFourcc = VlcFourcc::from_bytes(*b"root");

/// FourCC for the ISO BMFF Segment Index box (`sidx`).
pub const ATOM_SIDX: VlcFourcc = VlcFourcc::from_bytes(*b"sidx");

/// Wire-order 4-byte tag for the Segment Index box.
pub const SIDX_BOX_TAG: [u8; 4] = *b"sidx";

/// Minimum standard ISO BMFF box header length (4-byte size + 4-byte type).
const MP4_BOX_HEADER_SIZE: usize = 8;

/// Extended 64-bit box header length (`size == 1` followed by 8-byte largesize).
const MP4_BOX_LARGE_HEADER_SIZE: usize = 16;

/// Size in bytes of each `sidx` reference entry (ISO/IEC 14496-12 §8.16.3).
const SIDX_ITEM_WIRE_SIZE: usize = 12;

/// Single subsegment reference entry inside an ISO BMFF `sidx` box
/// (mirrors `MP4_Box_sidx_item_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SidxItem {
    /// Reference type bit (`false` = media, `true` = index / `sidx`).
    pub reference_type: bool,
    /// Size in bytes of the referenced item (31-bit field).
    pub referenced_size: u32,
    /// Duration of the subsegment in the `sidx` timescale.
    pub subsegment_duration: u32,
    /// Whether the referenced subsegment starts with a Stream Access Point.
    pub starts_with_sap: bool,
    /// SAP type bits extracted following `libmp4.c` (`(word >> 24) & 0x70`).
    pub sap_type: u8,
    /// Delta time to the first SAP in the subsegment (28-bit field).
    pub sap_delta_time: u32,
}

/// Parsed payload of an ISO BMFF `sidx` box (mirrors `MP4_Box_data_sidx_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SidxBoxData {
    pub version: u8,
    pub flags: u32,
    pub reference_id: u32,
    pub timescale: u32,
    pub earliest_presentation_time: u64,
    pub first_offset: u64,
    pub reference_count: u16,
    pub items: Vec<SidxItem>,
}

/// Lightweight MP4 box node parsed from an in-memory block (mirrors `MP4_Box_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4Box {
    pub box_type: [u8; 4],
    /// Byte offset of this box relative to the start of the parsed block.
    pub pos: u64,
    /// Total byte size of this box including its header.
    pub size: u64,
    pub sidx: Option<SidxBoxData>,
    pub children: Vec<Mp4Box>,
}

impl Mp4Box {
    fn new_root(total_size: u64) -> Self {
        Self {
            box_type: *b"root",
            pos: 0,
            size: total_size,
            sidx: None,
            children: Vec::new(),
        }
    }

    /// Searches direct children first, then descendants, for `box_type`
    /// (mirrors `MP4_BoxGet`).
    pub fn find_box(&self, box_type: &[u8; 4]) -> Option<&Mp4Box> {
        if let Some(child) = self.children.iter().find(|c| &c.box_type == box_type) {
            return Some(child);
        }
        for child in &self.children {
            if let Some(found) = child.find_box(box_type) {
                return Some(found);
            }
        }
        None
    }
}

/// Byte-range and scaled-time split descriptor produced from `sidx` items
/// (mirrors `adaptive::playlist::SegmentInformation::SplitPoint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SplitPoint {
    pub offset: u64,
    pub time: u64,
    pub duration: u64,
}

/// Target DASH representation interface updated by [`IndexReader::parse_index`]
/// (mirrors `adaptive::playlist::BaseRepresentation` methods used here).
pub trait IndexRepresentation {
    /// Replaces the representation timescale attribute (`TimescaleAttr`).
    fn set_timescale(&mut self, timescale: u32);

    /// Splits the representation's `SegmentBase` using the computed [`SplitPoint`] list.
    fn split_using_index(&mut self, split_list: &[SplitPoint]);

    /// Emits playlist debug diagnostics (`rep->getPlaylist()->debug()`).
    fn debug_playlist(&self) {}
}

/// Self-contained concrete implementation of [`IndexRepresentation`] useful for
/// callers and unit tests.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DashRepresentationIndex {
    pub timescale: Option<u32>,
    pub split_points: Vec<SplitPoint>,
}

impl IndexRepresentation for DashRepresentationIndex {
    fn set_timescale(&mut self, timescale: u32) {
        self.timescale = Some(timescale);
    }

    fn split_using_index(&mut self, split_list: &[SplitPoint]) {
        self.split_points.clear();
        self.split_points.extend_from_slice(split_list);
    }

    fn debug_playlist(&self) {
        // Pure-Rust trait hook matching `rep->getPlaylist()->debug()`.
    }
}

/// Converts a `sidx` scaled time or duration into microseconds (`VlcTick`)
/// given the box `timescale`. Returns `None` if `timescale == 0` or on overflow.
pub fn sidx_time_to_vlc_tick(scaled: u64, timescale: u32) -> Option<VlcTick> {
    if timescale == 0 {
        return None;
    }
    let ticks = (scaled as u128).checked_mul(CLOCK_FREQ as u128)? / (timescale as u128);
    i64::try_from(ticks).ok()
}

/// Reads a DASH MP4 segment index (`sidx`) from a memory block and updates a
/// representation's split index (mirrors `dash::mp4::IndexReader`).
#[derive(Debug, Clone, Default)]
pub struct IndexReader {
    root_box: Option<Mp4Box>,
}

impl IndexReader {
    /// Creates a new `IndexReader` (mirrors `IndexReader::IndexReader(vlc_object_t *)`).
    pub fn new() -> Self {
        Self { root_box: None }
    }

    /// Releases any previously parsed box tree (mirrors `AtomsReader::clean`).
    pub fn clean(&mut self) {
        self.root_box = None;
    }

    /// Returns the parsed root box tree, if available.
    pub fn root_box(&self) -> Option<&Mp4Box> {
        self.root_box.as_ref()
    }

    /// Looks up a box by 4-byte tag inside the parsed root box (`MP4_BoxGet`).
    pub fn find_box(&self, box_type: &[u8; 4]) -> Option<&Mp4Box> {
        self.root_box.as_ref()?.find_box(box_type)
    }

    /// Parses top-level MP4 boxes from a `VlcFrame` buffer (`AtomsReader::parseBlock`).
    pub fn parse_block(&mut self, block: &VlcFrame) -> VlcResult<()> {
        self.parse_bytes(&block.data)
    }

    /// Parses top-level MP4 boxes from raw bytes (`AtomsReader::parseBlock`).
    pub fn parse_bytes(&mut self, data: &[u8]) -> VlcResult<()> {
        self.clean();
        let mut root = Mp4Box::new_root(data.len() as u64);
        let mut cursor = 0usize;

        while cursor < data.len() {
            let (box_type, box_size, header_size) = parse_box_header(&data[cursor..])?;
            let box_size_usize = usize::try_from(box_size)
                .map_err(|_| VlcError::InvalidArg("MP4 box size overflow".into()))?;
            let box_end = cursor
                .checked_add(box_size_usize)
                .ok_or_else(|| VlcError::InvalidArg("MP4 box size overflow".into()))?;
            if box_end > data.len() {
                return Err(VlcError::Eof);
            }

            let payload = &data[cursor + header_size..box_end];
            let sidx = if box_type == SIDX_BOX_TAG {
                Some(parse_sidx_payload(payload)?)
            } else {
                None
            };

            root.children.push(Mp4Box {
                box_type,
                pos: cursor as u64,
                size: box_size,
                sidx,
                children: Vec::new(),
            });

            cursor = box_end;
        }

        self.root_box = Some(root);
        Ok(())
    }

    /// Parses the `sidx` index box from `block` and updates `rep` with split points
    /// anchored at `file_offset` (mirrors `IndexReader::parseIndex`).
    ///
    /// Returns `true` if parsing succeeded (including when no `sidx` box is present,
    /// matching upstream `IndexReader.cpp`), or `false` if `rep` is `None`, the block
    /// cannot be parsed, `sidx` has `timescale == 0`, or offset calculation overflows.
    pub fn parse_index<R: IndexRepresentation>(
        &mut self,
        block: &VlcFrame,
        rep: Option<&mut R>,
        file_offset: u64,
    ) -> bool {
        let Some(rep) = rep else {
            return false;
        };
        if self.parse_block(block).is_err() {
            return false;
        }

        let Some(sidx_box) = self.find_box(&SIDX_BOX_TAG) else {
            return true;
        };
        let Some(sidx) = sidx_box.sidx.as_ref() else {
            return false;
        };

        let Ok(split_list) = build_split_points(sidx, sidx_box.pos, sidx_box.size, file_offset)
        else {
            return false;
        };

        rep.set_timescale(sidx.timescale);
        rep.split_using_index(&split_list);
        rep.debug_playlist();
        true
    }

    /// Strict `VlcResult`-returning variant of [`IndexReader::parse_index`].
    pub fn try_parse_index<R: IndexRepresentation>(
        &mut self,
        block: &VlcFrame,
        rep: &mut R,
        file_offset: u64,
    ) -> VlcResult<Vec<SplitPoint>> {
        self.parse_block(block)?;

        let Some(sidx_box) = self.find_box(&SIDX_BOX_TAG) else {
            return Ok(Vec::new());
        };
        let sidx = sidx_box
            .sidx
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("sidx box missing parsed payload".into()))?;

        let split_list = build_split_points(sidx, sidx_box.pos, sidx_box.size, file_offset)?;
        rep.set_timescale(sidx.timescale);
        rep.split_using_index(&split_list);
        rep.debug_playlist();
        Ok(split_list)
    }
}

/// Builds the [`SplitPoint`] vector from a parsed `sidx` box and its position/size
/// within the stream.
fn build_split_points(
    sidx: &SidxBoxData,
    box_pos: u64,
    box_size: u64,
    file_offset: u64,
) -> VlcResult<Vec<SplitPoint>> {
    if sidx.timescale == 0 {
        return Err(VlcError::InvalidArg(
            "sidx timescale must be non-zero".into(),
        ));
    }

    // `sidx` refers to offsets from the end of the `sidx` box in the file + `first_offset`.
    let initial_offset = sidx
        .first_offset
        .checked_add(file_offset)
        .and_then(|v| v.checked_add(box_pos))
        .and_then(|v| v.checked_add(box_size))
        .ok_or_else(|| VlcError::InvalidArg("sidx initial offset overflow".into()))?;

    let mut point = SplitPoint {
        offset: initial_offset,
        time: 0,
        duration: 0,
    };

    let count = sidx.reference_count as usize;
    if sidx.items.len() < count {
        return Err(VlcError::InvalidArg(
            "sidx item count smaller than reference_count".into(),
        ));
    }

    let mut split_list = Vec::with_capacity(count);
    for item in &sidx.items[..count] {
        split_list.push(point);
        point.offset = point
            .offset
            .checked_add(item.referenced_size as u64)
            .ok_or_else(|| VlcError::InvalidArg("sidx subsegment offset overflow".into()))?;
        point.duration = item.subsegment_duration as u64;
        point.time = point
            .time
            .checked_add(point.duration)
            .ok_or_else(|| VlcError::InvalidArg("sidx subsegment time overflow".into()))?;
    }

    Ok(split_list)
}

fn parse_box_header(buf: &[u8]) -> VlcResult<([u8; 4], u64, usize)> {
    if buf.len() < MP4_BOX_HEADER_SIZE {
        return Err(VlcError::Eof);
    }
    let size32 = read_be_u32(buf, 0)?;
    let box_type: [u8; 4] = [buf[4], buf[5], buf[6], buf[7]];

    match size32 {
        0 => Ok((box_type, buf.len() as u64, MP4_BOX_HEADER_SIZE)),
        1 => {
            if buf.len() < MP4_BOX_LARGE_HEADER_SIZE {
                return Err(VlcError::Eof);
            }
            let size64 = read_be_u64(buf, 8)?;
            if size64 < MP4_BOX_LARGE_HEADER_SIZE as u64 {
                return Err(VlcError::InvalidArg(
                    "invalid 64-bit MP4 box size smaller than header".into(),
                ));
            }
            Ok((box_type, size64, MP4_BOX_LARGE_HEADER_SIZE))
        }
        s if (s as usize) < MP4_BOX_HEADER_SIZE => Err(VlcError::InvalidArg(
            "invalid 32-bit MP4 box size smaller than header".into(),
        )),
        s => Ok((box_type, s as u64, MP4_BOX_HEADER_SIZE)),
    }
}

fn parse_sidx_payload(payload: &[u8]) -> VlcResult<SidxBoxData> {
    if payload.len() < 12 {
        return Err(VlcError::Eof);
    }

    let version = payload[0];
    let flags =
        ((payload[1] as u32) << 16) | ((payload[2] as u32) << 8) | (payload[3] as u32);
    let reference_id = read_be_u32(payload, 4)?;
    let timescale = read_be_u32(payload, 8)?;

    let mut pos = 12usize;
    let (earliest_presentation_time, first_offset) = if version == 0 {
        let ept = read_be_u32(payload, pos)? as u64;
        let fo = read_be_u32(payload, pos + 4)? as u64;
        pos += 8;
        (ept, fo)
    } else {
        let ept = read_be_u64(payload, pos)?;
        let fo = read_be_u64(payload, pos + 8)?;
        pos += 16;
        (ept, fo)
    };

    // 2 bytes reserved + 2 bytes reference_count
    if pos + 4 > payload.len() {
        return Err(VlcError::Eof);
    }
    pos += 2; // reserved
    let reference_count = read_be_u16(payload, pos)?;
    pos += 2;

    if reference_count == 0 {
        return Ok(SidxBoxData {
            version,
            flags,
            reference_id,
            timescale,
            earliest_presentation_time,
            first_offset,
            reference_count,
            items: Vec::new(),
        });
    }

    let required_bytes = (reference_count as usize)
        .checked_mul(SIDX_ITEM_WIRE_SIZE)
        .ok_or_else(|| VlcError::InvalidArg("sidx item byte count overflow".into()))?;
    if pos + required_bytes > payload.len() {
        return Err(VlcError::Eof);
    }

    let mut items = Vec::with_capacity(reference_count as usize);
    for _ in 0..reference_count {
        let word0 = read_be_u32(payload, pos)?;
        let subsegment_duration = read_be_u32(payload, pos + 4)?;
        let word2 = read_be_u32(payload, pos + 8)?;
        pos += SIDX_ITEM_WIRE_SIZE;

        items.push(SidxItem {
            reference_type: (word0 >> 31) != 0,
            referenced_size: word0 & 0x7fff_ffff,
            subsegment_duration,
            starts_with_sap: (word2 >> 31) != 0,
            sap_type: ((word2 >> 24) & 0x70) as u8,
            sap_delta_time: word2 & 0x0fff_ffff,
        });
    }

    Ok(SidxBoxData {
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

fn read_be_u16(buf: &[u8], offset: usize) -> VlcResult<u16> {
    let slice = buf.get(offset..offset + 2).ok_or(VlcError::Eof)?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_be_u32(buf: &[u8], offset: usize) -> VlcResult<u32> {
    let slice = buf.get(offset..offset + 4).ok_or(VlcError::Eof)?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_be_u64(buf: &[u8], offset: usize) -> VlcResult<u64> {
    let slice = buf.get(offset..offset + 8).ok_or(VlcError::Eof)?;
    Ok(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_box(tag: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let total_len = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(total_len as usize);
        out.extend_from_slice(&total_len.to_be_bytes());
        out.extend_from_slice(tag);
        out.extend_from_slice(payload);
        out
    }

    fn build_sidx_v0(
        timescale: u32,
        earliest_pts: u32,
        first_offset: u32,
        items: &[(u32, u32)],
    ) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.push(0); // version 0
        payload.extend_from_slice(&[0, 0, 0]); // flags
        payload.extend_from_slice(&1u32.to_be_bytes()); // reference_ID
        payload.extend_from_slice(&timescale.to_be_bytes());
        payload.extend_from_slice(&earliest_pts.to_be_bytes());
        payload.extend_from_slice(&first_offset.to_be_bytes());
        payload.extend_from_slice(&0u16.to_be_bytes()); // reserved
        payload.extend_from_slice(&(items.len() as u16).to_be_bytes());
        for &(ref_size, duration) in items {
            let word0 = ref_size & 0x7fff_ffff;
            let word2 = 0x8000_0000u32; // starts_with_SAP = 1
            payload.extend_from_slice(&word0.to_be_bytes());
            payload.extend_from_slice(&duration.to_be_bytes());
            payload.extend_from_slice(&word2.to_be_bytes());
        }
        build_box(&SIDX_BOX_TAG, &payload)
    }

    #[test]
    fn parses_sidx_v0_and_computes_split_points() {
        let ftyp = build_box(b"ftyp", b"isom\x00\x00\x02\x00isom");
        let sidx = build_sidx_v0(1000, 0, 16, &[(500, 2000), (750, 3000), (900, 1500)]);

        let sidx_pos = ftyp.len() as u64;
        let sidx_size = sidx.len() as u64;

        let mut data = ftyp;
        data.extend_from_slice(&sidx);
        let frame = VlcFrame::new(data);

        let mut reader = IndexReader::new();
        let mut rep = DashRepresentationIndex::default();
        let file_offset = 100u64;

        assert!(reader.parse_index(&frame, Some(&mut rep), file_offset));
        assert_eq!(rep.timescale, Some(1000));

        // Base offset = first_offset(16) + file_offset(100) + sidx_pos + sidx_size
        let base = 16 + file_offset + sidx_pos + sidx_size;
        assert_eq!(
            rep.split_points,
            vec![
                SplitPoint { offset: base, time: 0, duration: 0 },
                SplitPoint { offset: base + 500, time: 2000, duration: 2000 },
                SplitPoint { offset: base + 500 + 750, time: 5000, duration: 3000 },
            ]
        );
        assert_eq!(sidx_time_to_vlc_tick(2000, 1000), Some(2 * CLOCK_FREQ));
    }

    #[test]
    fn parses_sidx_v1_64bit_fields() {
        let mut payload = Vec::new();
        payload.push(1); // version 1
        payload.extend_from_slice(&[0, 0, 1]); // flags
        payload.extend_from_slice(&42u32.to_be_bytes()); // reference_ID
        payload.extend_from_slice(&90_000u32.to_be_bytes()); // timescale
        payload.extend_from_slice(&180_000u64.to_be_bytes()); // earliest_presentation_time
        payload.extend_from_slice(&4_000_000_000u64.to_be_bytes()); // first_offset
        payload.extend_from_slice(&0u16.to_be_bytes()); // reserved
        payload.extend_from_slice(&1u16.to_be_bytes()); // reference_count
        payload.extend_from_slice(&1024u32.to_be_bytes()); // referenced_size
        payload.extend_from_slice(&90_000u32.to_be_bytes()); // subsegment_duration
        payload.extend_from_slice(&0x9000_0010u32.to_be_bytes()); // SAP + type + delta

        let sidx = build_box(&SIDX_BOX_TAG, &payload);
        let sidx_size = sidx.len() as u64;
        let frame = VlcFrame::new(sidx);

        let mut reader = IndexReader::new();
        let mut rep = DashRepresentationIndex::default();
        let points = reader.try_parse_index(&frame, &mut rep, 0).unwrap();

        assert_eq!(rep.timescale, Some(90_000));
        assert_eq!(
            points,
            vec![SplitPoint {
                offset: 4_000_000_000 + sidx_size,
                time: 0,
                duration: 0,
            }]
        );
        let box_data = reader.find_box(&SIDX_BOX_TAG).unwrap().sidx.as_ref().unwrap();
        assert_eq!(box_data.version, 1);
        assert_eq!(box_data.earliest_presentation_time, 180_000);
        assert_eq!(box_data.items[0].sap_delta_time, 0x10);
        assert!(box_data.items[0].starts_with_sap);
    }

    #[test]
    fn rejects_zero_timescale_and_missing_rep_and_accepts_no_sidx() {
        let mut reader = IndexReader::new();
        let mut rep = DashRepresentationIndex::default();

        // Missing representation -> false
        let empty = VlcFrame::new(Vec::new());
        assert!(!reader.parse_index::<DashRepresentationIndex>(&empty, None, 0));

        // Zero timescale -> false / Err
        let zero_ts = VlcFrame::new(build_sidx_v0(0, 0, 0, &[(100, 100)]));
        assert!(!reader.parse_index(&zero_ts, Some(&mut rep), 0));
        assert!(reader.try_parse_index(&zero_ts, &mut rep, 0).is_err());

        // Block without sidx -> true (matching upstream IndexReader.cpp)
        let ftyp_only = VlcFrame::new(build_box(b"ftyp", b"isom\x00\x00\x02\x00"));
        assert!(reader.parse_index(&ftyp_only, Some(&mut rep), 0));
    }

    #[test]
    fn rejects_truncated_sidx_safely() {
        let mut sidx = build_sidx_v0(1000, 0, 0, &[(100, 100), (200, 200)]);
        sidx.truncate(sidx.len() - 5);
        let frame = VlcFrame::new(sidx);

        let mut reader = IndexReader::new();
        let mut rep = DashRepresentationIndex::default();
        assert!(!reader.parse_index(&frame, Some(&mut rep), 0));
        assert_eq!(reader.parse_block(&frame), Err(VlcError::Eof));
    }
}
