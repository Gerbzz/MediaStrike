//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/mp4/AtomsReader.hpp`
//! (and its matching `AtomsReader.cpp` / `libmp4.h` container-parsing contract).
//!
//! Copyright (C) 2014 - VideoLAN and VLC authors
//!
//! Upstream license: GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! `adaptive::mp4::AtomsReader` wraps ISOBMFF/MP4 memory-block parsing into a
//! hierarchical `Mp4Box` tree rooted at a synthetic `'root'` box, providing
//! clean teardown (`clean` / `Drop`), structured box lookup, and tree dumping.

use std::fmt::{self, Write as _};

use crate::prelude::*;

/// Maximum container nesting depth to guard against malformed cyclic or
/// deeply nested ISOBMFF inputs.
pub const MAX_BOX_DEPTH: usize = 64;

/// Synthetic virtual root atom type (`ATOM_root` = `'root'`).
pub const ATOM_ROOT: VlcFourcc = VlcFourcc::from_bytes(*b"root");

/// Extended UUID box atom type (`ATOM_uuid` = `'uuid'`).
pub const ATOM_UUID: VlcFourcc = VlcFourcc::from_bytes(*b"uuid");

/// Common ISOBMFF / QuickTime container box fourccs.
pub const ATOM_MOOV: VlcFourcc = VlcFourcc::from_bytes(*b"moov");
pub const ATOM_TRAK: VlcFourcc = VlcFourcc::from_bytes(*b"trak");
pub const ATOM_EDTS: VlcFourcc = VlcFourcc::from_bytes(*b"edts");
pub const ATOM_MDIA: VlcFourcc = VlcFourcc::from_bytes(*b"mdia");
pub const ATOM_MINF: VlcFourcc = VlcFourcc::from_bytes(*b"minf");
pub const ATOM_DINF: VlcFourcc = VlcFourcc::from_bytes(*b"dinf");
pub const ATOM_STBL: VlcFourcc = VlcFourcc::from_bytes(*b"stbl");
pub const ATOM_MVEX: VlcFourcc = VlcFourcc::from_bytes(*b"mvex");
pub const ATOM_MOOF: VlcFourcc = VlcFourcc::from_bytes(*b"moof");
pub const ATOM_TRAF: VlcFourcc = VlcFourcc::from_bytes(*b"traf");
pub const ATOM_MFRA: VlcFourcc = VlcFourcc::from_bytes(*b"mfra");
pub const ATOM_UDTA: VlcFourcc = VlcFourcc::from_bytes(*b"udta");
pub const ATOM_TREF: VlcFourcc = VlcFourcc::from_bytes(*b"tref");
pub const ATOM_SINF: VlcFourcc = VlcFourcc::from_bytes(*b"sinf");
pub const ATOM_SCHI: VlcFourcc = VlcFourcc::from_bytes(*b"schi");
pub const ATOM_IREF: VlcFourcc = VlcFourcc::from_bytes(*b"iref");
pub const ATOM_ILST: VlcFourcc = VlcFourcc::from_bytes(*b"ilst");
pub const ATOM_STRK: VlcFourcc = VlcFourcc::from_bytes(*b"strk");

/// Completion flags for a parsed `Mp4Box` (mirrors `MP4_Box_t::e_flags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BoxFlag {
    #[default]
    None,
    Incomplete,
}

/// 128-bit UUID stored on `'uuid'` extended boxes (`UUID_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Mp4Uuid(pub [u8; 16]);

/// Pure-Rust representation of a parsed ISOBMFF/MP4 box (`MP4_Box_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4Box {
    /// Absolute byte offset of this box within the parsed block.
    pub pos: u64,
    /// Four-character box type (`i_type`).
    pub box_type: VlcFourcc,
    /// 32-bit header size field (`i_shortsize`: `1` indicates 64-bit `largesize`,
    /// `0` indicates size-to-EOF).
    pub shortsize: u32,
    /// Optional handler fourcc (`i_handler`).
    pub handler: VlcFourcc,
    /// Optional 1-based index for indexed container lists such as `'ilst'`.
    pub index: u32,
    /// Parse completeness flag (`e_flags`).
    pub flags: BoxFlag,
    /// Extended 16-byte UUID when `box_type == ATOM_UUID`.
    pub uuid: Mp4Uuid,
    /// Total declared box size in bytes (`i_size`).
    pub size: u64,
    /// Raw box payload bytes excluding the box header (empty for pure containers
    /// once children are parsed, or leaf payload bytes for leaf boxes).
    pub payload: Vec<u8>,
    /// Ordered child boxes contained within this box (`p_first`..`p_last`).
    pub children: Vec<Mp4Box>,
}

impl Mp4Box {
    /// Allocates a new box with the given atom type (mirrors `MP4_BoxNew`).
    pub fn new(box_type: VlcFourcc) -> Self {
        Self {
            pos: 0,
            box_type,
            shortsize: 0,
            handler: VlcFourcc::default(),
            index: 0,
            flags: BoxFlag::None,
            uuid: Mp4Uuid::default(),
            size: 0,
            payload: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Computes the serialized header size in bytes (`mp4_box_headersize`).
    pub const fn header_size(&self) -> usize {
        8 + if self.shortsize == 1 { 8 } else { 0 }
            + if self.box_type.0 == ATOM_UUID.0 { 16 } else { 0 }
    }

    /// Looks up a descendant box using a slash-delimited path with optional
    /// `[index]` selectors (mirrors `MP4_BoxGet`, e.g. `"moov/trak[1]/mdia"`).
    pub fn get(&self, path: &str) -> Option<&Mp4Box> {
        let trimmed = path.trim_matches('/');
        if trimmed.is_empty() || trimmed == "." {
            return Some(self);
        }

        let mut current = self;
        for segment in trimmed.split('/').filter(|s| !s.is_empty() && *s != ".") {
            let (target_type, target_idx) = parse_path_segment(segment)?;
            current = current
                .children
                .iter()
                .filter(|child| child.box_type == target_type)
                .nth(target_idx)?;
        }
        Some(current)
    }

    /// Counts matching child/descendant boxes at the given path
    /// (mirrors `MP4_BoxCount`, e.g. `"moov/trak"`).
    pub fn count(&self, path: &str) -> usize {
        let trimmed = path.trim_matches('/');
        if trimmed.is_empty() || trimmed == "." {
            return 1;
        }

        let segments: Vec<&str> = trimmed
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .collect();
        let Some((last, prefix)) = segments.split_last() else {
            return 0;
        };
        let Some((target_type, _)) = parse_path_segment(last) else {
            return 0;
        };

        let mut parent = self;
        for seg in prefix {
            let Some((seg_type, seg_idx)) = parse_path_segment(seg) else {
                return 0;
            };
            let Some(next) = parent
                .children
                .iter()
                .filter(|c| c.box_type == seg_type)
                .nth(seg_idx)
            else {
                return 0;
            };
            parent = next;
        }

        parent
            .children
            .iter()
            .filter(|c| c.box_type == target_type)
            .count()
    }

    /// Formats an indented human-readable representation of the box hierarchy
    /// (mirrors `MP4_BoxDumpStructure`).
    pub fn dump_structure(&self) -> String {
        let mut out = String::new();
        self.write_dump(&mut out, 0);
        out
    }

    fn write_dump(&self, out: &mut String, depth: usize) {
        let indent = "  ".repeat(depth);
        let status = match self.flags {
            BoxFlag::None => "",
            BoxFlag::Incomplete => " [incomplete]",
        };
        let _ = writeln!(
            out,
            "{indent}+ '{}' pos={} size={}{}",
            self.box_type, self.pos, self.size, status
        );
        for child in &self.children {
            child.write_dump(out, depth + 1);
        }
    }
}

/// Returns `true` if `box_type` is a standard ISOBMFF/QuickTime container box
/// whose payload consists directly of child boxes.
pub const fn is_container_box(box_type: VlcFourcc) -> bool {
    let t = box_type.0;
    t == ATOM_ROOT.0
        || t == ATOM_MOOV.0
        || t == ATOM_TRAK.0
        || t == ATOM_EDTS.0
        || t == ATOM_MDIA.0
        || t == ATOM_MINF.0
        || t == ATOM_DINF.0
        || t == ATOM_STBL.0
        || t == ATOM_MVEX.0
        || t == ATOM_MOOF.0
        || t == ATOM_TRAF.0
        || t == ATOM_MFRA.0
        || t == ATOM_UDTA.0
        || t == ATOM_TREF.0
        || t == ATOM_SINF.0
        || t == ATOM_SCHI.0
        || t == ATOM_IREF.0
        || t == ATOM_ILST.0
        || t == ATOM_STRK.0
}

/// Parses a single path component such as `"trak"` or `"trak[2]"` into its
/// 4-character box type and 0-based occurrence index.
fn parse_path_segment(segment: &str) -> Option<(VlcFourcc, usize)> {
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
    Some((
        VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        idx,
    ))
}

/// Lightweight handle/tag representing the associated `vlc_object_t *` context
/// passed to `AtomsReader`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcObjectRef {
    pub name: String,
    pub id: usize,
}

impl VlcObjectRef {
    /// Creates a named VLC object reference.
    pub fn new(name: impl Into<String>, id: usize) -> Self {
        Self {
            name: name.into(),
            id,
        }
    }
}

/// Adaptive MP4 atom/box reader (`adaptive::mp4::AtomsReader`).
///
/// Parses an in-memory media segment (`VlcFrame` / `block_t`) into an
/// `Mp4Box` tree rooted at `ATOM_ROOT`, owning and releasing the parsed tree
/// automatically on `clean()` or `Drop`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AtomsReader {
    object: Option<VlcObjectRef>,
    rootbox: Option<Mp4Box>,
}

impl AtomsReader {
    /// Constructs a new `AtomsReader` bound to an optional `vlc_object_t`
    /// context (mirrors `AtomsReader::AtomsReader(vlc_object_t *)`).
    pub fn new(object: Option<VlcObjectRef>) -> Self {
        Self {
            object,
            rootbox: None,
        }
    }

    /// Returns the associated VLC object reference, if any.
    pub fn object(&self) -> Option<&VlcObjectRef> {
        self.object.as_ref()
    }

    /// Returns an immutable reference to the parsed root box (`rootbox`), if
    /// `parse_block` has been run and not yet cleaned.
    pub fn root_box(&self) -> Option<&Mp4Box> {
        self.rootbox.as_ref()
    }

    /// Returns a mutable reference to the parsed root box (`rootbox`).
    pub fn root_box_mut(&mut self) -> Option<&mut Mp4Box> {
        self.rootbox.as_mut()
    }

    /// Releases any previously parsed box tree (`AtomsReader::clean()`).
    pub fn clean(&mut self) {
        self.rootbox = None;
    }

    /// Parses all MP4 container children from `block` into `self.rootbox`
    /// (mirrors `AtomsReader::parseBlock(block_t *)`).
    ///
    /// Any previously held `rootbox` is cleaned before parsing the new block.
    /// Returns `true` when the root box tree is constructed (matching upstream
    /// `AtomsReader::parseBlock` semantics).
    pub fn parse_block(&mut self, block: &VlcFrame) -> bool {
        self.parse_bytes(&block.data)
    }

    /// Parses all MP4 container children from a raw byte slice into
    /// `self.rootbox`.
    pub fn parse_bytes(&mut self, data: &[u8]) -> bool {
        if self.rootbox.is_some() {
            self.clean();
        }

        let mut root = Mp4Box::new(ATOM_ROOT);
        root.size = data.len() as u64;
        let complete = parse_container_children(data, 0, data.len(), &mut root, 0);
        if !complete {
            root.flags = BoxFlag::Incomplete;
        }
        self.rootbox = Some(root);
        true
    }

    /// Strictly parses a `VlcFrame`, returning an error if the input is empty or
    /// contains truncated/malformed boxes.
    pub fn parse_block_checked(&mut self, block: &VlcFrame) -> VlcResult<&Mp4Box> {
        if block.data.is_empty() {
            self.clean();
            return Err(VlcError::InvalidArg("empty MP4 block".to_string()));
        }
        let _ = self.parse_block(block);
        let root = self
            .rootbox
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing root MP4 box".to_string()))?;
        if root.flags == BoxFlag::Incomplete {
            return Err(VlcError::Io("truncated or malformed MP4 box".to_string()));
        }
        Ok(root)
    }
}

impl Drop for AtomsReader {
    fn drop(&mut self) {
        self.clean();
    }
}

impl fmt::Display for AtomsReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.rootbox {
            Some(root) => f.write_str(&root.dump_structure()),
            None => f.write_str("<empty AtomsReader>"),
        }
    }
}

/// Recursively parses ISOBMFF boxes in `data[start..end]` as children of
/// `parent`, returning `true` if all bytes formed complete, well-sized boxes.
fn parse_container_children(
    data: &[u8],
    start: usize,
    end: usize,
    parent: &mut Mp4Box,
    depth: usize,
) -> bool {
    let mut offset = start;
    let mut all_complete = true;

    while offset < end {
        if end - offset < 8 {
            all_complete = false;
            break;
        }

        let shortsize = u32::from_be_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]);
        let box_type = VlcFourcc::from_bytes([
            data[offset + 4],
            data[offset + 5],
            data[offset + 6],
            data[offset + 7],
        ]);

        let mut header_len: usize = 8;
        let declared_size: u64 = if shortsize == 0 {
            (end - offset) as u64
        } else if shortsize == 1 {
            if end - offset < 16 {
                all_complete = false;
                break;
            }
            header_len = 16;
            u64::from_be_bytes([
                data[offset + 8],
                data[offset + 9],
                data[offset + 10],
                data[offset + 11],
                data[offset + 12],
                data[offset + 13],
                data[offset + 14],
                data[offset + 15],
            ])
        } else {
            shortsize as u64
        };

        let mut uuid = Mp4Uuid::default();
        if box_type == ATOM_UUID {
            if end - offset < header_len + 16 {
                all_complete = false;
                break;
            }
            uuid.0
                .copy_from_slice(&data[offset + header_len..offset + header_len + 16]);
            header_len += 16;
        }

        if declared_size < header_len as u64 {
            all_complete = false;
            break;
        }

        let available = (end - offset) as u64;
        let (box_end, mut box_flag) = if declared_size > available {
            all_complete = false;
            (end, BoxFlag::Incomplete)
        } else {
            (offset + declared_size as usize, BoxFlag::None)
        };

        let mut child = Mp4Box::new(box_type);
        child.pos = offset as u64;
        child.shortsize = shortsize;
        child.uuid = uuid;
        child.size = declared_size;

        let payload_start = offset + header_len;
        if is_container_box(box_type) && depth < MAX_BOX_DEPTH {
            if !parse_container_children(data, payload_start, box_end, &mut child, depth + 1) {
                box_flag = BoxFlag::Incomplete;
                all_complete = false;
            }
        } else if payload_start < box_end {
            child.payload = data[payload_start..box_end].to_vec();
        }

        child.flags = box_flag;
        parent.children.push(child);
        offset = box_end;
    }

    all_complete
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_box(fourcc: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let total = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(total as usize);
        out.extend_from_slice(&total.to_be_bytes());
        out.extend_from_slice(&fourcc);
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn parse_container_and_lookup_boxes() {
        let tkhd1 = make_box(*b"tkhd", &[1, 2, 3, 4]);
        let tkhd2 = make_box(*b"tkhd", &[5, 6, 7, 8]);
        let trak1 = make_box(*b"trak", &tkhd1);
        let trak2 = make_box(*b"trak", &tkhd2);
        let mut moov_payload = Vec::new();
        moov_payload.extend_from_slice(&trak1);
        moov_payload.extend_from_slice(&trak2);
        let moov = make_box(*b"moov", &moov_payload);
        let ftyp = make_box(*b"ftyp", b"isom\x00\x00\x02\x00");

        let mut segment = Vec::new();
        segment.extend_from_slice(&ftyp);
        segment.extend_from_slice(&moov);

        let frame = VlcFrame::new(segment);
        let mut reader = AtomsReader::new(Some(VlcObjectRef::new("adaptive", 1)));
        assert!(reader.parse_block(&frame));

        let root = reader.root_box().expect("rootbox should be populated");
        assert_eq!(root.box_type, ATOM_ROOT);
        assert_eq!(root.flags, BoxFlag::None);
        assert_eq!(root.count("moov/trak"), 2);

        let second_tkhd = root
            .get("/moov/trak[1]/tkhd")
            .expect("second trak tkhd should exist");
        assert_eq!(second_tkhd.payload, vec![5, 6, 7, 8]);
        assert!(root.dump_structure().contains("moov"));

        reader.clean();
        assert!(reader.root_box().is_none());
    }

    #[test]
    fn parse_largesize_and_uuid_header_sizes() {
        let uuid_bytes = [0x11u8; 16];
        let payload = b"abcd";
        let largesize = (8 + 8 + 16 + payload.len()) as u64;

        let mut raw = Vec::new();
        raw.extend_from_slice(&1u32.to_be_bytes());
        raw.extend_from_slice(b"uuid");
        raw.extend_from_slice(&largesize.to_be_bytes());
        raw.extend_from_slice(&uuid_bytes);
        raw.extend_from_slice(payload);

        let mut reader = AtomsReader::new(None);
        assert!(reader.parse_bytes(&raw));

        let root = reader.root_box().expect("rootbox should exist");
        assert_eq!(root.flags, BoxFlag::None);
        let uuid_box = &root.children[0];
        assert_eq!(uuid_box.box_type, ATOM_UUID);
        assert_eq!(uuid_box.header_size(), 32);
        assert_eq!(uuid_box.uuid.0, uuid_bytes);
        assert_eq!(uuid_box.payload, payload);
    }

    #[test]
    fn detects_truncated_box_as_incomplete() {
        // Box declares 32 bytes but only 12 bytes are present.
        let mut raw = Vec::new();
        raw.extend_from_slice(&32u32.to_be_bytes());
        raw.extend_from_slice(b"moof");
        raw.extend_from_slice(&[0u8; 4]);

        let frame = VlcFrame::new(raw);
        let mut reader = AtomsReader::new(None);
        let err = reader.parse_block_checked(&frame).unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));

        let root = reader.root_box().expect("rootbox kept on parse");
        assert_eq!(root.flags, BoxFlag::Incomplete);
        assert_eq!(root.children.len(), 1);
        assert_eq!(root.children[0].flags, BoxFlag::Incomplete);
    }
}
