//! Smooth Streaming MP4 index reader (`modules/demux/smooth/mp4/SmoothIndexReader.hpp`).
//!
//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/mp4/SmoothIndexReader.hpp`
//! (with self-contained `AtomsReader`, MP4 fragment box parsing, `tfrf` UUID box
//! decoding, and `SegmentTimeline` update helpers).
//!
//! Copyright (C) 2015 - VideoLAN and VLC authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// FourCC for the synthetic root box (`ATOM_root`).
pub const ATOM_ROOT: [u8; 4] = *b"root";
/// FourCC for the Movie Fragment box (`moof`).
pub const ATOM_MOOF: [u8; 4] = *b"moof";
/// FourCC for the Movie Fragment Header box (`mfhd`).
pub const ATOM_MFHD: [u8; 4] = *b"mfhd";
/// FourCC for the Track Fragment box (`traf`).
pub const ATOM_TRAF: [u8; 4] = *b"traf";
/// FourCC for the Track Fragment Header box (`tfhd`).
pub const ATOM_TFHD: [u8; 4] = *b"tfhd";
/// FourCC for an Extended / UUID box (`uuid`).
pub const ATOM_UUID: [u8; 4] = *b"uuid";

/// Track ID forced on Smooth Streaming fragments (`0x01`).
pub const SMOOTH_DEFAULT_TRACK_ID: u32 = 0x01;

/// Microsoft Smooth Streaming `TfrfBox` UUID (`d4807ef2-ca39-4695-8e54-26cb9e46a79f`).
pub const TFRF_BOX_UUID: [u8; 16] = [
    0xd4, 0x80, 0x7e, 0xf2, 0xca, 0x39, 0x46, 0x95,
    0x8e, 0x54, 0x26, 0xcb, 0x9e, 0x46, 0xa7, 0x9f,
];

/// Microsoft Smooth Streaming `TfxdBox` UUID (`6d1d9b05-42d5-44e6-80e2-141daff757b2`).
pub const TFXD_BOX_UUID: [u8; 16] = [
    0x6d, 0x1d, 0x9b, 0x05, 0x42, 0xd5, 0x44, 0xe6,
    0x80, 0xe2, 0x14, 0x1d, 0xaf, 0xf7, 0x57, 0xb2,
];

const MAX_BOX_DEPTH: usize = 32;

/// A single fragment entry inside a Smooth Streaming `tfrf` UUID box (`TfrfBoxDataFields_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TfrfDataField {
    pub fragment_duration: u64,
    pub fragment_abs_time: u64,
}

/// Decoded payload of a Smooth Streaming `tfrf` UUID box (`MP4_Box_data_tfrf_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TfrfBoxData {
    pub version: u8,
    pub flags: u32,
    pub fragment_count: u8,
    pub fields: Vec<TfrfDataField>,
}

/// Parsed ISO BMFF / MP4 box node (`MP4_Box_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4Box {
    pub box_type: [u8; 4],
    pub pos: usize,
    pub size: u64,
    pub header_size: usize,
    pub uuid: Option<[u8; 16]>,
    pub tfrf: Option<TfrfBoxData>,
    pub children: Vec<Mp4Box>,
}

impl Mp4Box {
    /// Creates an empty box node with the given FourCC type.
    pub fn new(box_type: [u8; 4], pos: usize, size: u64, header_size: usize) -> Self {
        Self {
            box_type,
            pos,
            size,
            header_size,
            uuid: None,
            tfrf: None,
            children: Vec::new(),
        }
    }

    /// Finds the first descendant matching a slash-separated path (e.g. `"moof/mfhd"`).
    pub fn get(&self, path: &str) -> Option<&Mp4Box> {
        let mut current = self;
        for part in path.split('/').filter(|s| !s.is_empty()) {
            let tag = fourcc_from_str(part)?;
            current = current.children.iter().find(|c| c.box_type == tag)?;
        }
        Some(current)
    }

    /// Finds all direct matches at the leaf of a slash-separated path (e.g. `"moof/traf/uuid"`).
    pub fn get_all(&self, path: &str) -> Vec<&Mp4Box> {
        let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            return Vec::new();
        }
        let mut current = self;
        for &part in &parts[..parts.len() - 1] {
            let Some(tag) = fourcc_from_str(part) else {
                return Vec::new();
            };
            let Some(next) = current.children.iter().find(|c| c.box_type == tag) else {
                return Vec::new();
            };
            current = next;
        }
        let Some(leaf_tag) = fourcc_from_str(parts[parts.len() - 1]) else {
            return Vec::new();
        };
        current
            .children
            .iter()
            .filter(|c| c.box_type == leaf_tag)
            .collect()
    }
}

/// Element inside an adaptive `SegmentTimeline`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SegmentTimelineElement {
    pub number: u64,
    pub duration: u64,
    pub repeat_count: u64,
    pub start_time: u64,
}

impl SegmentTimelineElement {
    /// Returns `true` if `time` falls inside `[start_time, start_time + duration * (repeat_count + 1))`.
    pub fn contains(&self, time: u64) -> bool {
        if time < self.start_time || self.duration == 0 {
            return false;
        }
        let span = self
            .duration
            .saturating_mul(self.repeat_count.saturating_add(1));
        time < self.start_time.saturating_add(span)
    }
}

/// Adaptive playlist `SegmentTimeline` updated from live `tfrf` boxes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentTimeline {
    pub elements: Vec<SegmentTimelineElement>,
    pub total_length: u64,
}

impl SegmentTimeline {
    /// Creates an empty `SegmentTimeline`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a segment element (`SegmentTimeline::addElement`).
    pub fn add_element(
        &mut self,
        number: u64,
        duration: u64,
        repeat_count: u64,
        start_time: u64,
    ) {
        let span = duration.saturating_mul(repeat_count.saturating_add(1));
        self.total_length = self.total_length.saturating_add(span);
        self.elements.push(SegmentTimelineElement {
            number,
            duration,
            repeat_count,
            start_time,
        });
    }

    /// Merges newer timeline elements from `other` (`SegmentTimeline::updateWith`).
    pub fn update_with(&mut self, other: &mut SegmentTimeline) {
        if self.elements.is_empty() {
            while !other.elements.is_empty() {
                let el = other.elements.remove(0);
                let span = el.duration.saturating_mul(el.repeat_count.saturating_add(1));
                self.total_length = self.total_length.saturating_add(span);
                self.elements.push(el);
            }
            other.total_length = 0;
            return;
        }

        while !other.elements.is_empty() {
            let el = other.elements.remove(0);
            let Some(last) = self.elements.last_mut() else {
                break;
            };

            if last.contains(el.start_time) && last.duration > 0 {
                let count = (el.start_time - last.start_time) / last.duration;
                let prev_span = last.duration.saturating_mul(last.repeat_count.saturating_add(1));
                self.total_length = self.total_length.saturating_sub(prev_span);
                last.repeat_count = last.repeat_count.max(el.repeat_count.saturating_add(count));
                let new_span = last.duration.saturating_mul(last.repeat_count.saturating_add(1));
                self.total_length = self.total_length.saturating_add(new_span);
            } else if el.start_time >= last.start_time {
                let span = el.duration.saturating_mul(el.repeat_count.saturating_add(1));
                self.total_length = self.total_length.saturating_add(span);
                self.elements.push(el);
            }
        }
        other.total_length = 0;
    }
}

/// Playlist representation handle mirroring `adaptive::playlist::BaseRepresentation`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseRepresentation {
    live: bool,
    timeline: SegmentTimeline,
}

impl BaseRepresentation {
    /// Creates a representation with the specified live flag.
    pub fn new(is_live: bool) -> Self {
        Self {
            live: is_live,
            timeline: SegmentTimeline::new(),
        }
    }

    /// Returns whether the parent playlist is live (`getPlaylist()->isLive()`).
    pub fn is_live(&self) -> bool {
        self.live
    }

    /// Sets whether the parent playlist is live.
    pub fn set_live(&mut self, live: bool) {
        self.live = live;
    }

    /// Returns an immutable reference to the inherited `SegmentTimeline`.
    pub fn timeline(&self) -> &SegmentTimeline {
        &self.timeline
    }

    /// Returns a mutable reference to the inherited `SegmentTimeline`.
    pub fn timeline_mut(&mut self) -> &mut SegmentTimeline {
        &mut self.timeline
    }
}

/// Base MP4 atom parser mirroring `adaptive::mp4::AtomsReader`.
#[derive(Debug, Clone, Default)]
pub struct AtomsReader {
    root_box: Option<Mp4Box>,
}

impl AtomsReader {
    /// Creates a new `AtomsReader` with no parsed box tree.
    pub fn new() -> Self {
        Self { root_box: None }
    }

    /// Clears the parsed box tree (`AtomsReader::clean`).
    pub fn clean(&mut self) {
        self.root_box = None;
    }

    /// Parses top-level and container MP4 boxes from `block` (`AtomsReader::parseBlock`).
    pub fn parse_block(&mut self, block: &VlcFrame) -> bool {
        if self.root_box.is_some() {
            self.clean();
        }

        let data = &block.data;
        let mut root = Mp4Box::new(ATOM_ROOT, 0, data.len() as u64, 0);
        root.children = parse_box_children(data, 0, data.len(), 0);
        self.root_box = Some(root);
        true
    }

    /// Returns the parsed root box, if any.
    pub fn root_box(&self) -> Option<&Mp4Box> {
        self.root_box.as_ref()
    }

    /// Looks up the first box matching `path` relative to `root_box`.
    pub fn find_box(&self, path: &str) -> Option<&Mp4Box> {
        self.root_box.as_ref()?.get(path)
    }

    /// Looks up all boxes matching `path` relative to `root_box`.
    pub fn find_boxes(&self, path: &str) -> Vec<&Mp4Box> {
        match &self.root_box {
            Some(root) => root.get_all(path),
            None => Vec::new(),
        }
    }
}

/// Smooth Streaming MP4 index box reader (`smooth::mp4::SmoothIndexReader`).
///
/// Extends [`AtomsReader`] to fix up `moof/mfhd` sequence numbers and
/// `moof/traf/tfhd` track IDs in-place on fragment buffers, and for live
/// playlists extracts `tfrf` lookahead fragment entries into the
/// representation's [`SegmentTimeline`].
#[derive(Debug, Clone, Default)]
pub struct SmoothIndexReader {
    atoms: AtomsReader,
}

impl SmoothIndexReader {
    /// Creates a new `SmoothIndexReader` (`SmoothIndexReader::SmoothIndexReader`).
    pub fn new() -> Self {
        Self {
            atoms: AtomsReader::new(),
        }
    }

    /// Clears the underlying parsed MP4 box tree (`AtomsReader::clean`).
    pub fn clean(&mut self) {
        self.atoms.clean();
    }

    /// Parses an MP4 box tree from `block` (`AtomsReader::parseBlock`).
    pub fn parse_block(&mut self, block: &VlcFrame) -> bool {
        self.atoms.parse_block(block)
    }

    /// Returns the underlying [`AtomsReader`].
    pub fn atoms(&self) -> &AtomsReader {
        &self.atoms
    }

    /// Returns the parsed root box, if any.
    pub fn root_box(&self) -> Option<&Mp4Box> {
        self.atoms.root_box()
    }

    /// Parses and fixes up a Smooth Streaming fragment index (`SmoothIndexReader::parseIndex`).
    ///
    /// Returns `false` if `rep` is `None`, parsing fails, or a live playlist
    /// fragment lacks a valid `tfrf` UUID box.
    pub fn parse_index(
        &mut self,
        block: &mut VlcFrame,
        rep: Option<&mut BaseRepresentation>,
        sequence: u64,
    ) -> bool {
        let Some(rep) = rep else {
            return false;
        };
        self.parse_index_checked(block, rep, sequence).is_ok()
    }

    /// Checked variant of [`Self::parse_index`] returning a descriptive [`VlcResult`].
    pub fn parse_index_checked(
        &mut self,
        block: &mut VlcFrame,
        rep: &mut BaseRepresentation,
        sequence: u64,
    ) -> VlcResult<()> {
        if !self.atoms.parse_block(block) {
            return Err(VlcError::Generic(
                "failed to parse MP4 atoms from Smooth fragment block".to_owned(),
            ));
        }

        // Fixup moof sequence as they do not monotonically increase
        // nor provide a way to have moof time on implicit discontinuity.
        if let Some((pos, hdr, box_size)) = self
            .atoms
            .find_box("moof/mfhd")
            .map(|b| (b.pos, b.header_size, b.size))
        {
            write_fullbox_u32(&mut block.data, pos, hdr, box_size, sequence as u32)?;
        }

        // Do track ID fixup, must match track #1.
        if let Some((pos, hdr, box_size)) = self
            .atoms
            .find_box("moof/traf/tfhd")
            .map(|b| (b.pos, b.header_size, b.size))
        {
            write_fullbox_u32(
                &mut block.data,
                pos,
                hdr,
                box_size,
                SMOOTH_DEFAULT_TRACK_ID,
            )?;
        }

        if !rep.is_live() {
            return Ok(());
        }

        let tfrf_data = self
            .atoms
            .find_boxes("moof/traf/uuid")
            .into_iter()
            .find(|b| b.uuid == Some(TFRF_BOX_UUID))
            .and_then(|b| b.tfrf.as_ref())
            .cloned()
            .ok_or_else(|| {
                VlcError::NotFound("missing Smooth Streaming tfrf UUID box in live fragment".to_owned())
            })?;

        let mut timeline_add = SegmentTimeline::new();
        for (idx, field) in tfrf_data.fields.iter().enumerate() {
            timeline_add.add_element(
                (idx as u64).saturating_add(1),
                field.fragment_duration,
                0,
                field.fragment_abs_time,
            );
        }

        rep.timeline_mut().update_with(&mut timeline_add);
        Ok(())
    }
}

fn fourcc_from_str(s: &str) -> Option<[u8; 4]> {
    let bytes = s.as_bytes();
    if bytes.len() == 4 {
        Some([bytes[0], bytes[1], bytes[2], bytes[3]])
    } else {
        None
    }
}

fn is_container_box(box_type: [u8; 4]) -> bool {
    matches!(
        &box_type,
        b"moof" | b"traf" | b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"mvex" | b"edts"
    )
}

fn parse_box_children(data: &[u8], start: usize, end: usize, depth: usize) -> Vec<Mp4Box> {
    if depth >= MAX_BOX_DEPTH || start >= end || end > data.len() {
        return Vec::new();
    }

    let mut children = Vec::new();
    let mut pos = start;

    while pos.saturating_add(8) <= end {
        let size32 = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
        let box_type = [data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]];

        let (size, header_size) = if size32 == 1 {
            if pos.saturating_add(16) > end {
                break;
            }
            let size64 = u64::from_be_bytes([
                data[pos + 8],
                data[pos + 9],
                data[pos + 10],
                data[pos + 11],
                data[pos + 12],
                data[pos + 13],
                data[pos + 14],
                data[pos + 15],
            ]);
            (size64, 16usize)
        } else if size32 == 0 {
            ((end - pos) as u64, 8usize)
        } else {
            (u64::from(size32), 8usize)
        };

        if size < header_size as u64 {
            break;
        }
        let Ok(size_usize) = usize::try_from(size) else {
            break;
        };
        let Some(box_end) = pos.checked_add(size_usize) else {
            break;
        };
        if box_end > end {
            break;
        }

        let mut mp4_box = Mp4Box::new(box_type, pos, size, header_size);
        let payload_start = pos + header_size;

        if box_type == ATOM_UUID && payload_start.saturating_add(16) <= box_end {
            let mut uuid = [0u8; 16];
            uuid.copy_from_slice(&data[payload_start..payload_start + 16]);
            if uuid == TFRF_BOX_UUID {
                mp4_box.tfrf = parse_tfrf_payload(&data[payload_start + 16..box_end]);
            }
            mp4_box.uuid = Some(uuid);
        } else if is_container_box(box_type) {
            mp4_box.children = parse_box_children(data, payload_start, box_end, depth + 1);
        }

        children.push(mp4_box);
        pos = box_end;
    }

    children
}

fn parse_tfrf_payload(payload: &[u8]) -> Option<TfrfBoxData> {
    if payload.len() < 5 {
        return None;
    }
    let version = payload[0];
    let flags = (u32::from(payload[1]) << 16) | (u32::from(payload[2]) << 8) | u32::from(payload[3]);
    let fragment_count = payload[4];

    let entry_size = if version == 0 { 8usize } else { 16usize };
    let required = 5usize.checked_add(usize::from(fragment_count).checked_mul(entry_size)?)?;
    if payload.len() < required {
        return None;
    }

    let mut fields = Vec::with_capacity(usize::from(fragment_count));
    let mut off = 5usize;
    for _ in 0..fragment_count {
        if version == 0 {
            let abs_time = u64::from(u32::from_be_bytes([
                payload[off],
                payload[off + 1],
                payload[off + 2],
                payload[off + 3],
            ]));
            let duration = u64::from(u32::from_be_bytes([
                payload[off + 4],
                payload[off + 5],
                payload[off + 6],
                payload[off + 7],
            ]));
            fields.push(TfrfDataField {
                fragment_duration: duration,
                fragment_abs_time: abs_time,
            });
            off += 8;
        } else {
            let abs_time = u64::from_be_bytes([
                payload[off],
                payload[off + 1],
                payload[off + 2],
                payload[off + 3],
                payload[off + 4],
                payload[off + 5],
                payload[off + 6],
                payload[off + 7],
            ]);
            let duration = u64::from_be_bytes([
                payload[off + 8],
                payload[off + 9],
                payload[off + 10],
                payload[off + 11],
                payload[off + 12],
                payload[off + 13],
                payload[off + 14],
                payload[off + 15],
            ]);
            fields.push(TfrfDataField {
                fragment_duration: duration,
                fragment_abs_time: abs_time,
            });
            off += 16;
        }
    }

    Some(TfrfBoxData {
        version,
        flags,
        fragment_count,
        fields,
    })
}

fn write_fullbox_u32(
    buf: &mut [u8],
    box_pos: usize,
    header_size: usize,
    box_size: u64,
    value: u32,
) -> VlcResult<()> {
    // FullBox body begins at `box_pos + header_size`, followed by 4 bytes of version/flags,
    // then the 32-bit field (e.g. `mfhd.sequence_number` or `tfhd.track_ID`).
    let field_offset = box_pos
        .checked_add(header_size)
        .and_then(|v| v.checked_add(4))
        .ok_or_else(|| VlcError::InvalidArg("MP4 box offset overflow".to_owned()))?;
    let field_end = field_offset
        .checked_add(4)
        .ok_or_else(|| VlcError::InvalidArg("MP4 box end overflow".to_owned()))?;
    let box_end = usize::try_from(box_size)
        .ok()
        .and_then(|s| box_pos.checked_add(s))
        .ok_or_else(|| VlcError::InvalidArg("MP4 box size overflow".to_owned()))?;

    if field_end > box_end || field_end > buf.len() {
        return Err(VlcError::InvalidArg(
            "MP4 FullBox too small for 32-bit header fixup".to_owned(),
        ));
    }

    buf[field_offset..field_end].copy_from_slice(&value.to_be_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_box(box_type: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let total_len = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(total_len as usize);
        out.extend_from_slice(&total_len.to_be_bytes());
        out.extend_from_slice(&box_type);
        out.extend_from_slice(payload);
        out
    }

    fn make_tfrf_uuid_box_v1(entries: &[(u64, u64)]) -> Vec<u8> {
        let mut payload = Vec::with_capacity(16 + 5 + entries.len() * 16);
        payload.extend_from_slice(&TFRF_BOX_UUID);
        payload.push(1); // version 1 (64-bit timestamps/durations)
        payload.extend_from_slice(&[0, 0, 0]); // flags
        payload.push(entries.len() as u8);
        for &(abs_time, duration) in entries {
            payload.extend_from_slice(&abs_time.to_be_bytes());
            payload.extend_from_slice(&duration.to_be_bytes());
        }
        make_box(ATOM_UUID, &payload)
    }

    fn build_smooth_moof(seq: u32, track_id: u32, tfrf_entries: Option<&[(u64, u64)]>) -> Vec<u8> {
        let mut mfhd_payload = Vec::with_capacity(8);
        mfhd_payload.extend_from_slice(&[0, 0, 0, 0]); // version + flags
        mfhd_payload.extend_from_slice(&seq.to_be_bytes());
        let mfhd = make_box(ATOM_MFHD, &mfhd_payload);

        let mut tfhd_payload = Vec::with_capacity(8);
        tfhd_payload.extend_from_slice(&[0, 0, 0, 0]); // version + flags
        tfhd_payload.extend_from_slice(&track_id.to_be_bytes());
        let tfhd = make_box(ATOM_TFHD, &tfhd_payload);

        let mut traf_payload = tfhd;
        // Include a non-TFRF UUID box first to verify UUID scanning skips unrelated UUIDs.
        let mut other_uuid_payload = Vec::new();
        other_uuid_payload.extend_from_slice(&TFXD_BOX_UUID);
        other_uuid_payload.extend_from_slice(&[0u8; 8]);
        traf_payload.extend_from_slice(&make_box(ATOM_UUID, &other_uuid_payload));

        if let Some(entries) = tfrf_entries {
            traf_payload.extend_from_slice(&make_tfrf_uuid_box_v1(entries));
        }
        let traf = make_box(ATOM_TRAF, &traf_payload);

        let mut moof_payload = mfhd;
        moof_payload.extend_from_slice(&traf);
        make_box(ATOM_MOOF, &moof_payload)
    }

    #[test]
    fn vod_fixups_update_sequence_and_track_id() {
        let moof = build_smooth_moof(99, 7, None);
        let mut frame = VlcFrame::new(moof);
        let mut rep = BaseRepresentation::new(false);
        let mut reader = SmoothIndexReader::new();

        assert!(reader.parse_index(&mut frame, Some(&mut rep), 42));

        let mfhd = reader.atoms().find_box("moof/mfhd").unwrap();
        let mfhd_seq = u32::from_be_bytes(
            frame.data[mfhd.pos + 12..mfhd.pos + 16].try_into().unwrap(),
        );
        assert_eq!(mfhd_seq, 42);

        let tfhd = reader.atoms().find_box("moof/traf/tfhd").unwrap();
        let tfhd_track = u32::from_be_bytes(
            frame.data[tfhd.pos + 12..tfhd.pos + 16].try_into().unwrap(),
        );
        assert_eq!(tfhd_track, SMOOTH_DEFAULT_TRACK_ID);
        assert!(rep.timeline().elements.is_empty());
    }

    #[test]
    fn live_tfrf_populates_and_merges_segment_timeline() {
        let moof1 = build_smooth_moof(1, 5, Some(&[(1_000, 200), (1_200, 200)]));
        let mut frame1 = VlcFrame::new(moof1);
        let mut rep = BaseRepresentation::new(true);
        let mut reader = SmoothIndexReader::new();

        assert!(reader.parse_index(&mut frame1, Some(&mut rep), 1));
        assert_eq!(rep.timeline().elements.len(), 2);
        assert_eq!(rep.timeline().elements[0].start_time, 1_000);
        assert_eq!(rep.timeline().elements[1].start_time, 1_200);
        assert_eq!(rep.timeline().total_length, 400);

        // Second live fragment repeats 1_200 and appends 1_400; older entry is ignored.
        let moof2 = build_smooth_moof(2, 5, Some(&[(1_000, 200), (1_400, 200)]));
        let mut frame2 = VlcFrame::new(moof2);
        assert!(reader.parse_index(&mut frame2, Some(&mut rep), 2));
        assert_eq!(rep.timeline().elements.len(), 3);
        assert_eq!(rep.timeline().elements[2].start_time, 1_400);
        assert_eq!(rep.timeline().total_length, 600);
    }

    #[test]
    fn live_without_tfrf_and_null_rep_fail_cleanly() {
        let moof = build_smooth_moof(1, 2, None);
        let mut frame = VlcFrame::new(moof);
        let mut reader = SmoothIndexReader::new();

        assert!(!reader.parse_index(&mut frame, None, 1));

        let mut live_rep = BaseRepresentation::new(true);
        let err = reader
            .parse_index_checked(&mut frame, &mut live_rep, 1)
            .unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }
}
