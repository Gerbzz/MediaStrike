//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/mp4/AtomsReader.cpp`
//! (with class interface from `modules/demux/adaptive/mp4/AtomsReader.hpp`).
//!
//! Copyright (C) 2014 - VideoLAN and VLC authors
//!
//! Upstream provenance: LGPL-2.1-or-later
//! (GNU Lesser General Public License as published by the Free Software Foundation;
//! either version 2.1 of the License, or (at your option) any later version.)

use std::fmt::{self, Write as _};

use crate::prelude::*;

/// Virtual root atom FourCC (`ATOM_root = VLC_FOURCC('r', 'o', 'o', 't')`).
pub const ATOM_ROOT: VlcFourcc = VlcFourcc::from_bytes(*b"root");

/// Extended UUID box FourCC (`ATOM_uuid = VLC_FOURCC('u', 'u', 'i', 'd')`).
pub const ATOM_UUID: VlcFourcc = VlcFourcc::from_bytes(*b"uuid");

/// Maximum container nesting depth to guard against malformed cyclic or deeply nested streams.
const MAX_CONTAINER_DEPTH: usize = 64;

/// Standard ISOBMFF / QuickTime container box types whose payloads contain child boxes.
const CONTAINER_ATOMS: [VlcFourcc; 17] = [
    VlcFourcc::from_bytes(*b"moov"),
    VlcFourcc::from_bytes(*b"trak"),
    VlcFourcc::from_bytes(*b"mdia"),
    VlcFourcc::from_bytes(*b"minf"),
    VlcFourcc::from_bytes(*b"dinf"),
    VlcFourcc::from_bytes(*b"stbl"),
    VlcFourcc::from_bytes(*b"edts"),
    VlcFourcc::from_bytes(*b"mvex"),
    VlcFourcc::from_bytes(*b"moof"),
    VlcFourcc::from_bytes(*b"traf"),
    VlcFourcc::from_bytes(*b"mfra"),
    VlcFourcc::from_bytes(*b"udta"),
    VlcFourcc::from_bytes(*b"sinf"),
    VlcFourcc::from_bytes(*b"schi"),
    VlcFourcc::from_bytes(*b"sv3d"),
    VlcFourcc::from_bytes(*b"proj"),
    VlcFourcc::from_bytes(*b"tref"),
];

/// Box parsing state flag mirroring `MP4_Box_s::e_flags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BoxFlag {
    #[default]
    None,
    Incomplete,
}

/// Pure-Rust representation of `MP4_Box_t` parsed from an in-memory block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4Box {
    /// Absolute byte offset within the parsed memory buffer (`i_pos`).
    pub pos: u64,
    /// Four-character box type (`i_type`).
    pub box_type: VlcFourcc,
    /// 32-bit size field from the box header (`i_shortsize`).
    pub short_size: u32,
    /// Completion status (`e_flags`).
    pub flags: BoxFlag,
    /// 16-byte user type if `box_type == ATOM_UUID` (`i_uuid`).
    pub uuid: Option<[u8; 16]>,
    /// Total box size in bytes, including header (`i_size`).
    pub size: u64,
    /// Child boxes for container atoms (`p_first` .. `p_last` chain).
    pub children: Vec<Mp4Box>,
    /// Raw payload bytes for non-container leaf boxes.
    pub payload: Vec<u8>,
}

impl Mp4Box {
    /// Allocates a new box initialized with the given FourCC (`MP4_BoxNew`).
    pub fn new(box_type: VlcFourcc) -> Self {
        Self {
            pos: 0,
            box_type,
            short_size: 0,
            flags: BoxFlag::None,
            uuid: None,
            size: 0,
            children: Vec::new(),
            payload: Vec::new(),
        }
    }

    /// Returns the box header size in bytes (`mp4_box_headersize`).
    pub fn header_size(&self) -> usize {
        if self.box_type == ATOM_ROOT {
            return 0;
        }
        8 + if self.short_size == 1 { 8 } else { 0 }
            + if self.box_type == ATOM_UUID { 16 } else { 0 }
    }

    /// Returns whether this box is treated as a container box.
    pub fn is_container(box_type: VlcFourcc) -> bool {
        box_type == ATOM_ROOT || CONTAINER_ATOMS.contains(&box_type)
    }

    /// Looks up a descendant box using a VLC-style path (e.g. `"/moov/trak[0]/mdia"`).
    pub fn get(&self, path: &str) -> Option<&Mp4Box> {
        let trimmed = path.trim_start_matches('/');
        if trimmed.is_empty() || trimmed == "." {
            return Some(self);
        }

        let mut current = self;
        for segment in trimmed.split('/').filter(|s| !s.is_empty() && *s != ".") {
            let (name, target_idx) = parse_path_segment(segment)?;
            let target_fourcc = VlcFourcc::from_bytes(name);
            current = current
                .children
                .iter()
                .filter(|child| child.box_type == target_fourcc)
                .nth(target_idx)?;
        }
        Some(current)
    }

    /// Counts direct or recursive occurrences of boxes matching `box_type`.
    pub fn count_matching(&self, box_type: VlcFourcc) -> usize {
        let self_match = usize::from(self.box_type == box_type);
        let child_matches: usize = self
            .children
            .iter()
            .map(|c| c.count_matching(box_type))
            .sum();
        self_match + child_matches
    }

    /// Formats the box tree hierarchy (`MP4_BoxDumpStructure`).
    pub fn dump_structure(&self) -> String {
        let mut out = String::new();
        self.write_structure(&mut out, 0);
        out
    }

    fn write_structure(&self, out: &mut String, depth: usize) {
        let indent = "  ".repeat(depth);
        let status = match self.flags {
            BoxFlag::None => "",
            BoxFlag::Incomplete => " [INCOMPLETE]",
        };
        let _ = writeln!(
            out,
            "{}+ '{}' size={} pos={}{}",
            indent, self.box_type, self.size, self.pos, status
        );
        for child in &self.children {
            child.write_structure(out, depth + 1);
        }
    }
}

impl fmt::Display for Mp4Box {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.dump_structure())
    }
}

/// Adaptive MP4 atom block reader (`adaptive::mp4::AtomsReader`).
///
/// Wraps a parsed `ATOM_ROOT` box tree created from raw `VlcFrame` / `block_t`
/// memory buffers and cleans up the previous tree on re-parse or drop.
#[derive(Debug, Clone, Default)]
pub struct AtomsReader {
    /// Optional diagnostic object label corresponding to `vlc_object_t *object`.
    object_name: Option<String>,
    /// Root MP4 box container (`MP4_Box_t *rootbox`).
    rootbox: Option<Mp4Box>,
    /// Cached structure dump captured when debug dumping is enabled.
    last_dump: Option<String>,
}

impl AtomsReader {
    /// Constructs an `AtomsReader` (`AtomsReader::AtomsReader(vlc_object_t *)`).
    pub fn new() -> Self {
        Self {
            object_name: None,
            rootbox: None,
            last_dump: None,
        }
    }

    /// Constructs an `AtomsReader` associated with a named diagnostic context.
    pub fn with_object(object_name: impl Into<String>) -> Self {
        Self {
            object_name: Some(object_name.into()),
            rootbox: None,
            last_dump: None,
        }
    }

    /// Frees any parsed root box tree and resets state (`AtomsReader::clean`).
    pub fn clean(&mut self) {
        self.rootbox = None;
        self.last_dump = None;
    }

    /// Parses an in-memory block into the root MP4 box tree (`AtomsReader::parseBlock`).
    ///
    /// Any previously parsed box tree is released first via [`Self::clean`].
    /// Mirrors upstream behavior by populating `rootbox` as an `ATOM_ROOT`
    /// container of size `block.data.len()` and reading container children from
    /// the memory buffer.
    pub fn parse_block(&mut self, block: &VlcFrame) -> bool {
        if self.rootbox.is_some() {
            self.clean();
        }

        let buf = block.data.as_slice();
        let mut root = Mp4Box::new(ATOM_ROOT);
        root.size = buf.len() as u64;

        let read_ok = read_box_container_children(buf, 0, &mut root, 0);
        if read_ok && cfg!(debug_assertions) {
            self.last_dump = Some(root.dump_structure());
        }
        self.rootbox = Some(root);
        true
    }

    /// Parses raw bytes with explicit `VlcResult` validation on the child container read.
    pub fn parse_bytes(&mut self, data: &[u8]) -> VlcResult<&Mp4Box> {
        if self.rootbox.is_some() {
            self.clean();
        }

        let mut root = Mp4Box::new(ATOM_ROOT);
        root.size = data.len() as u64;
        if !read_box_container_children(data, 0, &mut root, 0) {
            return Err(VlcError::InvalidArg(
                "failed to parse complete MP4 container children".to_string(),
            ));
        }
        if cfg!(debug_assertions) {
            self.last_dump = Some(root.dump_structure());
        }
        self.rootbox = Some(root);
        self.rootbox
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing root box after parse".to_string()))
    }

    /// Returns a reference to the parsed `ATOM_ROOT` box, if any.
    pub fn root_box(&self) -> Option<&Mp4Box> {
        self.rootbox.as_ref()
    }

    /// Returns the diagnostic object name if set.
    pub fn object_name(&self) -> Option<&str> {
        self.object_name.as_deref()
    }

    /// Returns the structure dump captured during the last debug parse, if any.
    pub fn last_dump(&self) -> Option<&str> {
        self.last_dump.as_deref()
    }

    /// Finds a box inside `rootbox` by path (e.g. `"/moov/trak"`).
    pub fn get_box(&self, path: &str) -> Option<&Mp4Box> {
        self.rootbox.as_ref()?.get(path)
    }
}

impl Drop for AtomsReader {
    /// Releases the parsed box tree (`AtomsReader::~AtomsReader`).
    fn drop(&mut self) {
        self.clean();
    }
}

/// Parses a path segment such as `"trak"` or `"trak[2]"` into `(fourcc_bytes, index)`.
fn parse_path_segment(segment: &str) -> Option<([u8; 4], usize)> {
    let (name, idx) = if let Some(open) = segment.find('[') {
        let close = segment.strip_suffix(']')?;
        let idx_str = &close[open + 1..];
        let idx = idx_str.parse::<usize>().ok()?;
        (&segment[..open], idx)
    } else {
        (segment, 0)
    };

    let bytes = name.as_bytes();
    if bytes.len() != 4 {
        return None;
    }
    Some(([bytes[0], bytes[1], bytes[2], bytes[3]], idx))
}

/// Reads child boxes from `slice` (starting at stream offset `base_offset`) into `container`,
/// matching `MP4_ReadBoxContainerChildren(..., nullptr)` semantics.
///
/// Returns `true` when all boxes in `slice` were read cleanly without truncation,
/// or `false` if a malformed or truncated box was encountered (preserving any partial boxes).
fn read_box_container_children(
    slice: &[u8],
    base_offset: u64,
    container: &mut Mp4Box,
    depth: usize,
) -> bool {
    if depth >= MAX_CONTAINER_DEPTH {
        container.flags = BoxFlag::Incomplete;
        return false;
    }

    let mut cursor = 0usize;
    let mut all_complete = true;

    while cursor < slice.len() {
        let remaining = &slice[cursor..];
        if remaining.len() < 8 {
            container.flags = BoxFlag::Incomplete;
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
                container.flags = BoxFlag::Incomplete;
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
                container.flags = BoxFlag::Incomplete;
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
            container.flags = BoxFlag::Incomplete;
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
            child.flags = BoxFlag::Incomplete;
            all_complete = false;
        }

        let payload_slice = &remaining[header_len..actual_len];
        if Mp4Box::is_container(box_type) {
            let child_payload_offset = child.pos.saturating_add(header_len as u64);
            if !read_box_container_children(payload_slice, child_payload_offset, &mut child, depth + 1)
            {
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

    #[test]
    fn parse_block_populates_root_and_cleans_prior_tree() {
        let ftyp = make_box(*b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
        let mvhd = make_box(*b"mvhd", &[0u8; 16]);
        let trak = make_box(*b"trak", &make_box(*b"mdia", &[1, 2, 3, 4]));
        let mut moov_body = Vec::new();
        moov_body.extend_from_slice(&mvhd);
        moov_body.extend_from_slice(&trak);
        let moov = make_box(*b"moov", &moov_body);

        let mut segment = Vec::new();
        segment.extend_from_slice(&ftyp);
        segment.extend_from_slice(&moov);

        let mut reader = AtomsReader::with_object("adaptive-mp4-test");
        let frame = VlcFrame::new(segment.clone());
        assert!(reader.parse_block(&frame));

        let root = reader.root_box().expect("root box must exist");
        assert_eq!(root.box_type, ATOM_ROOT);
        assert_eq!(root.size, segment.len() as u64);
        assert_eq!(root.children.len(), 2);
        assert_eq!(root.children[0].box_type, VlcFourcc::from_bytes(*b"ftyp"));
        assert!(reader.get_box("/moov/trak[0]/mdia").is_some());
        assert_eq!(root.count_matching(VlcFourcc::from_bytes(*b"mdia")), 1);

        // Re-parsing a smaller block must clean the previous box tree.
        let smaller = VlcFrame::new(make_box(*b"styp", b"dash\x00\x00\x00\x00"));
        assert!(reader.parse_block(&smaller));
        let root2 = reader.root_box().expect("new root box must exist");
        assert_eq!(root2.children.len(), 1);
        assert_eq!(root2.children[0].box_type, VlcFourcc::from_bytes(*b"styp"));

        reader.clean();
        assert!(reader.root_box().is_none());
    }

    #[test]
    fn supports_extended_size_and_uuid_boxes() {
        let payload = [0xAAu8, 0xBB, 0xCC, 0xDD];
        let total_ext = (16 + payload.len()) as u64;
        let mut ext_box = Vec::new();
        ext_box.extend_from_slice(&1u32.to_be_bytes());
        ext_box.extend_from_slice(b"free");
        ext_box.extend_from_slice(&total_ext.to_be_bytes());
        ext_box.extend_from_slice(&payload);

        let uuid_bytes = [0x11u8; 16];
        let uuid_total = (8 + 16 + 2) as u32;
        let mut uuid_box = Vec::new();
        uuid_box.extend_from_slice(&uuid_total.to_be_bytes());
        uuid_box.extend_from_slice(b"uuid");
        uuid_box.extend_from_slice(&uuid_bytes);
        uuid_box.extend_from_slice(&[0x42, 0x43]);

        let mut data = Vec::new();
        data.extend_from_slice(&ext_box);
        data.extend_from_slice(&uuid_box);

        let mut reader = AtomsReader::new();
        let root = reader.parse_bytes(&data).expect("valid boxes");
        assert_eq!(root.children.len(), 2);

        let first = &root.children[0];
        assert_eq!(first.short_size, 1);
        assert_eq!(first.header_size(), 16);
        assert_eq!(first.payload, payload);

        let second = &root.children[1];
        assert_eq!(second.box_type, ATOM_UUID);
        assert_eq!(second.header_size(), 24);
        assert_eq!(second.uuid, Some(uuid_bytes));
        assert_eq!(second.payload, vec![0x42, 0x43]);
    }

    #[test]
    fn truncated_and_empty_blocks_behave_safely() {
        let mut reader = AtomsReader::new();

        // Empty block produces an empty ATOM_ROOT box and returns true like upstream.
        let empty = VlcFrame::new(Vec::new());
        assert!(reader.parse_block(&empty));
        let root = reader.root_box().expect("root box present");
        assert_eq!(root.size, 0);
        assert!(root.children.is_empty());

        // Truncated child box is flagged incomplete without panicking.
        let mut truncated = Vec::new();
        truncated.extend_from_slice(&100u32.to_be_bytes());
        truncated.extend_from_slice(b"mdat");
        truncated.extend_from_slice(&[1, 2, 3, 4]);
        let frame = VlcFrame::new(truncated);
        assert!(reader.parse_block(&frame));

        let root_trunc = reader.root_box().expect("root box present");
        assert_eq!(root_trunc.children.len(), 1);
        assert_eq!(root_trunc.children[0].flags, BoxFlag::Incomplete);
        assert!(reader.parse_bytes(&frame.data).is_err());
    }

    #[test]
    fn dump_structure_formats_nested_hierarchy() {
        let mdia = make_box(*b"mdia", &[]);
        let trak = make_box(*b"trak", &mdia);
        let moov = make_box(*b"moov", &trak);

        let mut reader = AtomsReader::new();
        reader.parse_bytes(&moov).expect("parse moov");
        let dump = reader.root_box().unwrap().dump_structure();
        assert!(dump.contains("+ 'root'"));
        assert!(dump.contains("  + 'moov'"));
        assert!(dump.contains("    + 'trak'"));
        assert!(dump.contains("      + 'mdia'"));
    }
}
