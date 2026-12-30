//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/mp4/SmoothIndexReader.cpp`
//! (with class interface from `modules/demux/smooth/mp4/SmoothIndexReader.hpp`).
//!
//! Copyright (C) 2015 - VideoLAN and VLC authors
//!
//! Upstream provenance: LGPL-2.1-or-later
//! (GNU Lesser General Public License as published by the Free Software Foundation;
//! either version 2.1 of the License, or (at your option) any later version.)

use std::collections::VecDeque;

use crate::prelude::*;

/// Virtual root atom FourCC (`ATOM_root = VLC_FOURCC('r', 'o', 'o', 't')`).
pub const ATOM_ROOT: VlcFourcc = VlcFourcc::from_bytes(*b"root");

/// Extended UUID box FourCC (`ATOM_uuid = VLC_FOURCC('u', 'u', 'i', 'd')`).
pub const ATOM_UUID: VlcFourcc = VlcFourcc::from_bytes(*b"uuid");

/// Movie fragment box FourCC (`moof`).
pub const ATOM_MOOF: VlcFourcc = VlcFourcc::from_bytes(*b"moof");

/// Movie fragment header box FourCC (`mfhd`).
pub const ATOM_MFHD: VlcFourcc = VlcFourcc::from_bytes(*b"mfhd");

/// Track fragment box FourCC (`traf`).
pub const ATOM_TRAF: VlcFourcc = VlcFourcc::from_bytes(*b"traf");

/// Track fragment header box FourCC (`tfhd`).
pub const ATOM_TFHD: VlcFourcc = VlcFourcc::from_bytes(*b"tfhd");

/// Fixed track ID written into `moof/traf/tfhd` (`0x01`).
pub const SMOOTH_TRACK_ID_FIXUP: u32 = 0x01;

/// Microsoft Smooth Streaming Track Fragment Reference Box (`tfrf`) UUID
/// (`TfrfBoxUUID` from `modules/demux/mp4/libmp4.h`).
pub const TFRF_BOX_UUID: [u8; 16] = [
    0xd4, 0x80, 0x7e, 0xf2, 0xca, 0x39, 0x46, 0x95, 0x8e, 0x54, 0x26, 0xcb, 0x9e, 0x46, 0xa7, 0x9f,
];

/// FullBox payload offset past the 8-byte box header and 4-byte version/flags (`8 + 4`).
const FULLBOX_FIELD_OFFSET: usize = 8 + 4;

/// Maximum container nesting depth to guard against cyclic or deeply nested boxes.
const MAX_CONTAINER_DEPTH: usize = 64;

/// Standard ISOBMFF / QuickTime container box types whose payloads hold child boxes.
const CONTAINER_ATOMS: [VlcFourcc; 17] = [
    VlcFourcc::from_bytes(*b"moov"),
    VlcFourcc::from_bytes(*b"trak"),
    VlcFourcc::from_bytes(*b"mdia"),
    VlcFourcc::from_bytes(*b"minf"),
    VlcFourcc::from_bytes(*b"dinf"),
    VlcFourcc::from_bytes(*b"stbl"),
    VlcFourcc::from_bytes(*b"edts"),
    VlcFourcc::from_bytes(*b"mvex"),
    ATOM_MOOF,
    ATOM_TRAF,
    VlcFourcc::from_bytes(*b"mfra"),
    VlcFourcc::from_bytes(*b"udta"),
    VlcFourcc::from_bytes(*b"sinf"),
    VlcFourcc::from_bytes(*b"schi"),
    VlcFourcc::from_bytes(*b"sv3d"),
    VlcFourcc::from_bytes(*b"proj"),
    VlcFourcc::from_bytes(*b"tref"),
];

/// Parsed MP4 box node (`MP4_Box_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4Box {
    /// Byte offset of this box inside the block buffer (`i_pos`).
    pub pos: u64,
    /// Four-character box type (`i_type`).
    pub box_type: VlcFourcc,
    /// 32-bit size field from the box header (`i_shortsize`).
    pub short_size: u32,
    /// 16-byte user type when `box_type == ATOM_UUID` (`i_uuid`).
    pub uuid: Option<[u8; 16]>,
    /// Total declared box size in bytes (`i_size`).
    pub size: u64,
    /// Whether the box or any descendant was truncated during parsing.
    pub incomplete: bool,
    /// Child boxes for container atoms.
    pub children: Vec<Mp4Box>,
    /// Raw payload bytes for leaf boxes.
    pub payload: Vec<u8>,
}

impl Mp4Box {
    /// Creates an empty box node with the given FourCC (`MP4_BoxNew`).
    pub fn new(box_type: VlcFourcc) -> Self {
        Self {
            pos: 0,
            box_type,
            short_size: 0,
            uuid: None,
            size: 0,
            incomplete: false,
            children: Vec::new(),
            payload: Vec::new(),
        }
    }

    /// Returns whether `box_type` is treated as an MP4 container box.
    pub fn is_container(box_type: VlcFourcc) -> bool {
        box_type == ATOM_ROOT || CONTAINER_ATOMS.contains(&box_type)
    }

    /// Looks up a descendant box using a VLC-style slash-delimited path (e.g. `"moof/mfhd"`).
    pub fn get(&self, path: &str) -> Option<&Mp4Box> {
        let trimmed = path.trim_start_matches('/');
        if trimmed.is_empty() || trimmed == "." {
            return Some(self);
        }

        let mut current = self;
        for segment in trimmed.split('/').filter(|s| !s.is_empty() && *s != ".") {
            let (fourcc, idx) = parse_path_segment(segment)?;
            current = current
                .children
                .iter()
                .filter(|child| child.box_type == fourcc)
                .nth(idx)?;
        }
        Some(current)
    }

    /// Finds the first matching `uuid` child box inside `container_path` whose UUID equals
    /// `target_uuid`, walking contiguous `ATOM_UUID` siblings like `MP4_BoxGet` + `p_next`.
    pub fn find_uuid_box(&self, container_path: &str, target_uuid: &[u8; 16]) -> Option<&Mp4Box> {
        let container = self.get(container_path)?;
        container
            .children
            .iter()
            .skip_while(|child| child.box_type != ATOM_UUID)
            .take_while(|child| child.box_type == ATOM_UUID)
            .find(|child| child.uuid.as_ref() == Some(target_uuid))
    }
}

/// Self-contained adaptive MP4 block parser (`adaptive::mp4::AtomsReader`).
#[derive(Debug, Clone, Default)]
pub struct AtomsReader {
    object_name: Option<String>,
    rootbox: Option<Mp4Box>,
}

impl AtomsReader {
    /// Constructs a new `AtomsReader`.
    pub fn new() -> Self {
        Self {
            object_name: None,
            rootbox: None,
        }
    }

    /// Constructs a new `AtomsReader` tagged with a diagnostic object name.
    pub fn with_object(object_name: impl Into<String>) -> Self {
        Self {
            object_name: Some(object_name.into()),
            rootbox: None,
        }
    }

    /// Frees any previously parsed box tree (`AtomsReader::clean`).
    pub fn clean(&mut self) {
        self.rootbox = None;
    }

    /// Parses an in-memory block into the root MP4 box tree (`AtomsReader::parseBlock`).
    pub fn parse_block(&mut self, block: &VlcFrame) -> bool {
        if self.rootbox.is_some() {
            self.clean();
        }

        let buf = block.data.as_slice();
        let mut root = Mp4Box::new(ATOM_ROOT);
        root.size = buf.len() as u64;
        read_box_container_children(buf, 0, &mut root, 0);
        self.rootbox = Some(root);
        true
    }

    /// Returns the parsed `ATOM_ROOT` box tree, if available.
    pub fn root_box(&self) -> Option<&Mp4Box> {
        self.rootbox.as_ref()
    }

    /// Returns the optional diagnostic object label.
    pub fn object_name(&self) -> Option<&str> {
        self.object_name.as_deref()
    }

    /// Looks up a box by path inside the parsed root box.
    pub fn get_box(&self, path: &str) -> Option<&Mp4Box> {
        self.rootbox.as_ref()?.get(path)
    }
}

impl Drop for AtomsReader {
    fn drop(&mut self) {
        self.clean();
    }
}

/// One fragment entry inside a Smooth Streaming `tfrf` box (`TfrfBoxDataFields_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TfrfBoxDataField {
    pub fragment_abs_time: u64,
    pub fragment_duration: u64,
}

/// Parsed payload of a Smooth Streaming `tfrf` UUID box (`MP4_Box_data_tfrf_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TfrfBoxData {
    pub version: u8,
    pub flags: u32,
    pub fragment_count: u8,
    pub fields: Vec<TfrfBoxDataField>,
}

impl TfrfBoxData {
    /// Parses a `tfrf` FullBox payload (`MP4_ReadBox_tfrf` from `libmp4.c`).
    pub fn parse(payload: &[u8]) -> VlcResult<Self> {
        if payload.len() < 5 {
            return Err(VlcError::Eof);
        }

        let version = payload[0];
        let flags = ((payload[1] as u32) << 16) | ((payload[2] as u32) << 8) | (payload[3] as u32);
        let fragment_count = payload[4];

        let entry_size = if version == 0 { 8usize } else { 16usize };
        let needed = 5usize.saturating_add((fragment_count as usize).saturating_mul(entry_size));
        if payload.len() < needed {
            return Err(VlcError::InvalidArg(format!(
                "truncated tfrf box: need {needed} bytes, got {}",
                payload.len()
            )));
        }

        let mut fields = Vec::with_capacity(fragment_count as usize);
        let mut cursor = 5usize;
        for _ in 0..fragment_count {
            let (fragment_abs_time, fragment_duration) = if version == 0 {
                let abs_time = u64::from(u32::from_be_bytes([
                    payload[cursor],
                    payload[cursor + 1],
                    payload[cursor + 2],
                    payload[cursor + 3],
                ]));
                let duration = u64::from(u32::from_be_bytes([
                    payload[cursor + 4],
                    payload[cursor + 5],
                    payload[cursor + 6],
                    payload[cursor + 7],
                ]));
                cursor += 8;
                (abs_time, duration)
            } else {
                let abs_time = u64::from_be_bytes([
                    payload[cursor],
                    payload[cursor + 1],
                    payload[cursor + 2],
                    payload[cursor + 3],
                    payload[cursor + 4],
                    payload[cursor + 5],
                    payload[cursor + 6],
                    payload[cursor + 7],
                ]);
                let duration = u64::from_be_bytes([
                    payload[cursor + 8],
                    payload[cursor + 9],
                    payload[cursor + 10],
                    payload[cursor + 11],
                    payload[cursor + 12],
                    payload[cursor + 13],
                    payload[cursor + 14],
                    payload[cursor + 15],
                ]);
                cursor += 16;
                (abs_time, duration)
            };

            fields.push(TfrfBoxDataField {
                fragment_abs_time,
                fragment_duration,
            });
        }

        Ok(Self {
            version,
            flags,
            fragment_count,
            fields,
        })
    }
}

/// Entry inside an adaptive [`SegmentTimeline`] (`SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimelineElement {
    pub number: u64,
    pub d: u64,
    pub r: u64,
    pub t: u64,
}

impl SegmentTimelineElement {
    /// Creates a new timeline element.
    pub const fn new(number: u64, d: u64, r: u64, t: u64) -> Self {
        Self { number, d, r, t }
    }

    /// Returns whether `time` falls within `[t, t + (r + 1) * d)`.
    pub fn contains(&self, time: u64) -> bool {
        let span = self.r.saturating_add(1).saturating_mul(self.d);
        let end = self.t.saturating_add(span);
        time >= self.t && time < end
    }
}

/// Adaptive playlist segment timeline (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimeline {
    elements: Vec<SegmentTimelineElement>,
    total_length: u64,
}

impl SegmentTimeline {
    /// Creates an empty `SegmentTimeline`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a segment element (`SegmentTimeline::addElement`).
    pub fn add_element(&mut self, number: u64, d: u64, r: u64, mut t: u64) {
        if t == 0 {
            if let Some(last) = self.elements.last() {
                t = last
                    .t
                    .saturating_add(last.d.saturating_mul(last.r.saturating_add(1)));
            }
        }
        self.elements.push(SegmentTimelineElement::new(number, d, r, t));
        self.total_length = self
            .total_length
            .saturating_add(d.saturating_mul(r.saturating_add(1)));
    }

    /// Merges elements from `other` into `self`, consuming `other` (`SegmentTimeline::updateWith`).
    pub fn update_with(&mut self, other: &mut SegmentTimeline) {
        if self.elements.is_empty() {
            for el in other.elements.drain(..) {
                self.total_length = self
                    .total_length
                    .saturating_add(el.d.saturating_mul(el.r.saturating_add(1)));
                self.elements.push(el);
            }
            other.total_length = 0;
            return;
        }

        let mut incoming: VecDeque<SegmentTimelineElement> = other.elements.drain(..).collect();
        other.total_length = 0;

        let mut last_idx = self.elements.len() - 1;
        while let Some(mut el) = incoming.pop_front() {
            let last = &mut self.elements[last_idx];
            if last.contains(el.t) {
                let count = if last.d > 0 {
                    (el.t - last.t) / last.d
                } else {
                    0
                };
                self.total_length = self
                    .total_length
                    .saturating_sub(last.d.saturating_mul(last.r.saturating_add(1)));
                last.r = last.r.max(el.r.saturating_add(count));
                self.total_length = self
                    .total_length
                    .saturating_add(last.d.saturating_mul(last.r.saturating_add(1)));
            } else if el.t < last.t {
                continue;
            } else {
                el.number = last.number.saturating_add(last.r).saturating_add(1);
                self.total_length = self
                    .total_length
                    .saturating_add(el.d.saturating_mul(el.r.saturating_add(1)));
                self.elements.push(el);
                last_idx = self.elements.len() - 1;
            }
        }
    }

    /// Returns the timeline elements in chronological order.
    pub fn elements(&self) -> &[SegmentTimelineElement] {
        &self.elements
    }

    /// Returns the cumulative scaled duration of all elements (`getTotalLength`).
    pub fn total_length(&self) -> u64 {
        self.total_length
    }
}

/// Representation context passed to [`SmoothIndexReader::parse_index`]
/// (modeling `adaptive::playlist::BaseRepresentation` and its inherited playlist/timeline).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SmoothRepresentation {
    live: bool,
    segment_timeline: Option<SegmentTimeline>,
}

impl SmoothRepresentation {
    /// Creates a representation with the specified live flag and optional inherited timeline.
    pub fn new(live: bool, segment_timeline: Option<SegmentTimeline>) -> Self {
        Self {
            live,
            segment_timeline,
        }
    }

    /// Returns whether the parent playlist is live (`rep->getPlaylist()->isLive()`).
    pub fn is_live(&self) -> bool {
        self.live
    }

    /// Returns the inherited segment timeline, if any.
    pub fn segment_timeline(&self) -> Option<&SegmentTimeline> {
        self.segment_timeline.as_ref()
    }

    /// Returns a mutable reference to the inherited segment timeline, if any.
    pub fn segment_timeline_mut(&mut self) -> Option<&mut SegmentTimeline> {
        self.segment_timeline.as_mut()
    }
}

/// Smooth Streaming MP4 fragment index reader (`smooth::mp4::SmoothIndexReader`).
///
/// Parses `moof` fragments to fix up `mfhd` sequence numbers and `tfhd` track IDs,
/// and for live playlists extracts `tfrf` lookahead entries into the representation's
/// [`SegmentTimeline`].
#[derive(Debug, Clone, Default)]
pub struct SmoothIndexReader {
    atoms: AtomsReader,
    updated_from_tfrf: bool,
}

impl SmoothIndexReader {
    /// Constructs a `SmoothIndexReader` (`SmoothIndexReader::SmoothIndexReader(vlc_object_t *)`).
    pub fn new() -> Self {
        Self {
            atoms: AtomsReader::new(),
            updated_from_tfrf: false,
        }
    }

    /// Constructs a `SmoothIndexReader` with an optional diagnostic object name.
    pub fn with_object(object_name: impl Into<String>) -> Self {
        Self {
            atoms: AtomsReader::with_object(object_name),
            updated_from_tfrf: false,
        }
    }

    /// Releases any parsed MP4 box state.
    pub fn clean(&mut self) {
        self.atoms.clean();
        self.updated_from_tfrf = false;
    }

    /// Returns the underlying `AtomsReader`.
    pub fn atoms_reader(&self) -> &AtomsReader {
        &self.atoms
    }

    /// Returns whether the last `parse_index` call updated the timeline from a `tfrf` box.
    pub fn updated_from_tfrf(&self) -> bool {
        self.updated_from_tfrf
    }

    /// Parses a Smooth Streaming `moof` block, fixes `mfhd`/`tfhd` headers in place, and
    /// updates live representation timelines from `tfrf` (`SmoothIndexReader::parseIndex`).
    pub fn parse_index(
        &mut self,
        block: &mut VlcFrame,
        rep: Option<&mut SmoothRepresentation>,
        sequence: u64,
    ) -> bool {
        self.updated_from_tfrf = false;

        let Some(rep) = rep else {
            return false;
        };
        if !self.atoms.parse_block(block) {
            return false;
        }

        let Some(root) = self.atoms.root_box() else {
            return false;
        };

        // Fixup moof sequence as they do not monotonically increase
        // nor provide a way to have moof time on implicit discontinuity.
        if let Some(offset) = root
            .get("moof/mfhd")
            .and_then(|mfhd_box| usize::try_from(mfhd_box.pos).ok())
            .and_then(|pos| pos.checked_add(FULLBOX_FIELD_OFFSET))
        {
            write_dw_be(&mut block.data, offset, sequence as u32);
        }

        // Do track ID fixup, must match track #1.
        if let Some(offset) = root
            .get("moof/traf/tfhd")
            .and_then(|tfhd_box| usize::try_from(tfhd_box.pos).ok())
            .and_then(|pos| pos.checked_add(FULLBOX_FIELD_OFFSET))
        {
            write_dw_be(&mut block.data, offset, SMOOTH_TRACK_ID_FIXUP);
        }

        if !rep.is_live() {
            return true;
        }

        let Some(uuid_box) = root.find_uuid_box("moof/traf", &TFRF_BOX_UUID) else {
            return false;
        };

        let Ok(tfrf_data) = TfrfBoxData::parse(&uuid_box.payload) else {
            return false;
        };

        let mut timeline_add = SegmentTimeline::new();
        for (i, field) in tfrf_data.fields.iter().enumerate() {
            timeline_add.add_element(
                (i as u64) + 1,
                field.fragment_duration,
                0,
                field.fragment_abs_time,
            );
        }

        if let Some(timeline) = rep.segment_timeline_mut() {
            timeline.update_with(&mut timeline_add);
            self.updated_from_tfrf = true;
        }

        true
    }
}

/// Writes a 32-bit big-endian value at `offset` if within bounds (`SetDWBE`).
fn write_dw_be(buf: &mut [u8], offset: usize, value: u32) -> bool {
    let Some(end) = offset.checked_add(4) else {
        return false;
    };
    let Some(slice) = buf.get_mut(offset..end) else {
        return false;
    };
    slice.copy_from_slice(&value.to_be_bytes());
    true
}

/// Parses a VLC box path segment like `"traf"` or `"traf[1]"` into `(VlcFourcc, index)`.
fn parse_path_segment(segment: &str) -> Option<(VlcFourcc, usize)> {
    let (name, idx) = if let Some(open) = segment.find('[') {
        let without_close = segment.strip_suffix(']')?;
        let idx = without_close[open + 1..].parse::<usize>().ok()?;
        (&segment[..open], idx)
    } else {
        (segment, 0)
    };

    let bytes = name.as_bytes();
    if bytes.len() != 4 {
        return None;
    }
    Some((
        VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        idx,
    ))
}

/// Recursively reads MP4 child boxes from `slice` starting at `base_offset` (`MP4_ReadBoxContainerChildren`).
fn read_box_container_children(
    slice: &[u8],
    base_offset: u64,
    container: &mut Mp4Box,
    depth: usize,
) -> bool {
    if depth >= MAX_CONTAINER_DEPTH {
        container.incomplete = true;
        return false;
    }

    let mut cursor = 0usize;
    let mut all_complete = true;

    while cursor < slice.len() {
        let remaining = &slice[cursor..];
        if remaining.len() < 8 {
            container.incomplete = true;
            all_complete = false;
            break;
        }

        let short_size = u32::from_be_bytes([
            remaining[0],
            remaining[1],
            remaining[2],
            remaining[3],
        ]);
        let box_type = VlcFourcc::from_bytes([
            remaining[4],
            remaining[5],
            remaining[6],
            remaining[7],
        ]);

        let mut header_len = 8usize;
        let declared_size: u64 = if short_size == 1 {
            if remaining.len() < 16 {
                container.incomplete = true;
                all_complete = false;
                break;
            }
            header_len = 16;
            u64::from_be_bytes([
                remaining[8],
                remaining[9],
                remaining[10],
                remaining[11],
                remaining[12],
                remaining[13],
                remaining[14],
                remaining[15],
            ])
        } else if short_size == 0 {
            remaining.len() as u64
        } else {
            u64::from(short_size)
        };

        let uuid = if box_type == ATOM_UUID {
            if remaining.len() < header_len + 16 {
                container.incomplete = true;
                all_complete = false;
                break;
            }
            let mut u = [0u8; 16];
            u.copy_from_slice(&remaining[header_len..header_len + 16]);
            header_len += 16;
            Some(u)
        } else {
            None
        };

        if declared_size < header_len as u64 {
            container.incomplete = true;
            all_complete = false;
            break;
        }

        let available = remaining.len() as u64;
        let (actual_len, incomplete) = if declared_size > available {
            (remaining.len(), true)
        } else {
            (declared_size as usize, false)
        };

        let mut child = Mp4Box::new(box_type);
        child.pos = base_offset.saturating_add(cursor as u64);
        child.short_size = short_size;
        child.size = declared_size;
        child.uuid = uuid;
        if incomplete {
            child.incomplete = true;
            all_complete = false;
        }

        let payload_slice = &remaining[header_len..actual_len];
        if Mp4Box::is_container(box_type) {
            let child_payload_offset = child.pos.saturating_add(header_len as u64);
            if !read_box_container_children(
                payload_slice,
                child_payload_offset,
                &mut child,
                depth + 1,
            ) {
                all_complete = false;
            }
        } else {
            child.payload.extend_from_slice(payload_slice);
        }

        container.children.push(child);
        cursor = cursor.saturating_add(actual_len);

        if incomplete {
            break;
        }
    }

    all_complete
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_box(fourcc: [u8; 4], body: &[u8]) -> Vec<u8> {
        let total = (8 + body.len()) as u32;
        let mut out = Vec::with_capacity(total as usize);
        out.extend_from_slice(&total.to_be_bytes());
        out.extend_from_slice(&fourcc);
        out.extend_from_slice(body);
        out
    }

    fn make_full_box(fourcc: [u8; 4], version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
        let mut full_body = Vec::with_capacity(4 + body.len());
        let vf = ((version as u32) << 24) | (flags & 0x00ff_ffff);
        full_body.extend_from_slice(&vf.to_be_bytes());
        full_body.extend_from_slice(body);
        make_box(fourcc, &full_body)
    }

    fn make_uuid_box(uuid: [u8; 16], body: &[u8]) -> Vec<u8> {
        let total = (8 + 16 + body.len()) as u32;
        let mut out = Vec::with_capacity(total as usize);
        out.extend_from_slice(&total.to_be_bytes());
        out.extend_from_slice(b"uuid");
        out.extend_from_slice(&uuid);
        out.extend_from_slice(body);
        out
    }

    fn make_tfrf_payload(version: u8, entries: &[(u64, u64)]) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.push(version);
        payload.extend_from_slice(&[0u8; 3]); // flags
        payload.push(entries.len() as u8);
        for &(abs_time, duration) in entries {
            if version == 0 {
                payload.extend_from_slice(&(abs_time as u32).to_be_bytes());
                payload.extend_from_slice(&(duration as u32).to_be_bytes());
            } else {
                payload.extend_from_slice(&abs_time.to_be_bytes());
                payload.extend_from_slice(&duration.to_be_bytes());
            }
        }
        payload
    }

    #[test]
    fn parse_index_fixes_mfhd_sequence_and_tfhd_track_id_for_vod() {
        let mfhd = make_full_box(*b"mfhd", 0, 0, &99u32.to_be_bytes());
        let tfhd = make_full_box(*b"tfhd", 0, 0, &7u32.to_be_bytes());
        let traf = make_box(*b"traf", &tfhd);
        let mut moof_body = Vec::new();
        moof_body.extend_from_slice(&mfhd);
        moof_body.extend_from_slice(&traf);
        let moof = make_box(*b"moof", &moof_body);

        let mut frame = VlcFrame::new(moof);
        let mut rep = SmoothRepresentation::new(false, None);
        let mut reader = SmoothIndexReader::with_object("smooth-vod-test");

        assert!(reader.parse_index(&mut frame, Some(&mut rep), 42));
        assert!(!reader.updated_from_tfrf());

        let root = reader.atoms_reader().root_box().expect("root box");
        let mfhd_pos = root.get("moof/mfhd").expect("mfhd").pos as usize;
        let tfhd_pos = root.get("moof/traf/tfhd").expect("tfhd").pos as usize;

        let seq = u32::from_be_bytes(
            frame.data[mfhd_pos + 12..mfhd_pos + 16]
                .try_into()
                .expect("4 bytes"),
        );
        let track_id = u32::from_be_bytes(
            frame.data[tfhd_pos + 12..tfhd_pos + 16]
                .try_into()
                .expect("4 bytes"),
        );

        assert_eq!(seq, 42);
        assert_eq!(track_id, SMOOTH_TRACK_ID_FIXUP);
    }

    #[test]
    fn parse_index_live_updates_timeline_from_tfrf_v1_after_other_uuid() {
        let mfhd = make_full_box(*b"mfhd", 0, 0, &1u32.to_be_bytes());
        let tfhd = make_full_box(*b"tfhd", 0, 0, &3u32.to_be_bytes());

        // Non-tfrf UUID box (e.g. tfxd) preceding the tfrf UUID box.
        let other_uuid = make_uuid_box([0x6d; 16], &[0u8; 20]);
        let tfrf_payload = make_tfrf_payload(
            1,
            &[(10_000_000, 2_000_000), (12_000_000, 2_000_000)],
        );
        let tfrf_uuid = make_uuid_box(TFRF_BOX_UUID, &tfrf_payload);

        let mut traf_body = Vec::new();
        traf_body.extend_from_slice(&tfhd);
        traf_body.extend_from_slice(&other_uuid);
        traf_body.extend_from_slice(&tfrf_uuid);
        let traf = make_box(*b"traf", &traf_body);

        let mut moof_body = Vec::new();
        moof_body.extend_from_slice(&mfhd);
        moof_body.extend_from_slice(&traf);
        let moof = make_box(*b"moof", &moof_body);

        let mut timeline = SegmentTimeline::new();
        timeline.add_element(1, 2_000_000, 0, 8_000_000);
        let mut rep = SmoothRepresentation::new(true, Some(timeline));
        let mut frame = VlcFrame::new(moof);
        let mut reader = SmoothIndexReader::new();

        assert!(reader.parse_index(&mut frame, Some(&mut rep), 10));
        assert!(reader.updated_from_tfrf());

        let tl = rep.segment_timeline().expect("timeline");
        assert_eq!(tl.elements().len(), 3);
        assert_eq!(tl.elements()[0], SegmentTimelineElement::new(1, 2_000_000, 0, 8_000_000));
        assert_eq!(tl.elements()[1], SegmentTimelineElement::new(2, 2_000_000, 0, 10_000_000));
        assert_eq!(tl.elements()[2], SegmentTimelineElement::new(3, 2_000_000, 0, 12_000_000));
        assert_eq!(tl.total_length(), 6_000_000);
    }

    #[test]
    fn parse_index_live_returns_false_without_tfrf_or_rep() {
        let mfhd = make_full_box(*b"mfhd", 0, 0, &5u32.to_be_bytes());
        let tfhd = make_full_box(*b"tfhd", 0, 0, &9u32.to_be_bytes());
        let traf = make_box(*b"traf", &tfhd);
        let mut moof_body = Vec::new();
        moof_body.extend_from_slice(&mfhd);
        moof_body.extend_from_slice(&traf);
        let moof = make_box(*b"moof", &moof_body);

        let mut frame = VlcFrame::new(moof);
        let mut reader = SmoothIndexReader::new();

        // Missing representation returns false immediately.
        assert!(!reader.parse_index(&mut frame, None, 1));

        // Live representation without a tfrf UUID box returns false, after still applying fixups.
        let mut live_rep = SmoothRepresentation::new(true, Some(SegmentTimeline::new()));
        assert!(!reader.parse_index(&mut frame, Some(&mut live_rep), 77));
        assert!(!reader.updated_from_tfrf());

        let root = reader.atoms_reader().root_box().expect("root");
        let mfhd_pos = root.get("moof/mfhd").expect("mfhd").pos as usize;
        assert_eq!(
            u32::from_be_bytes(frame.data[mfhd_pos + 12..mfhd_pos + 16].try_into().unwrap()),
            77
        );
    }

    #[test]
    fn tfrf_v0_parse_and_timeline_repeat_merge() {
        let payload = make_tfrf_payload(0, &[(100, 25), (125, 25)]);
        let parsed = TfrfBoxData::parse(&payload).expect("valid v0 tfrf");
        assert_eq!(parsed.version, 0);
        assert_eq!(parsed.fragment_count, 2);
        assert_eq!(
            parsed.fields,
            vec![
                TfrfBoxDataField {
                    fragment_abs_time: 100,
                    fragment_duration: 25,
                },
                TfrfBoxDataField {
                    fragment_abs_time: 125,
                    fragment_duration: 25,
                },
            ]
        );

        let mut base = SegmentTimeline::new();
        base.add_element(1, 25, 1, 75); // covers [75, 125)
        let mut update = SegmentTimeline::new();
        update.add_element(1, 25, 0, 100); // overlaps base[0] at repeat count 1
        update.add_element(2, 25, 0, 125); // new element at 125

        base.update_with(&mut update);
        assert_eq!(base.elements().len(), 2);
        assert_eq!(base.elements()[0], SegmentTimelineElement::new(1, 25, 1, 75));
        assert_eq!(base.elements()[1], SegmentTimelineElement::new(3, 25, 0, 125));
        assert_eq!(base.total_length(), 75);

        // Truncated tfrf payload fails cleanly.
        assert!(TfrfBoxData::parse(&[0, 0, 0]).is_err());
        assert!(TfrfBoxData::parse(&payload[..payload.len() - 1]).is_err());
    }
}
