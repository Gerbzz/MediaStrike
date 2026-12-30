//! Pure-Rust port of `videolan/vlc` `modules/demux/directory.c`.
//!
//! Upstream summary:
//! - Original file: `modules/demux/directory.c` ("Use access readdir to output
//!   folder content to playlist")
//! - Copyright (C) 2014 VLC authors and VideoLAN (Julien 'Lta' BALLET)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements VLC's directory demuxer bridge: upon opening, it
//! verifies that the underlying stream supports `readdir` and that an input
//! item is attached (`VlcError::Timeout` when absent, matching `VLC_ETIMEOUT`),
//! then delegates `read_dir` and `DEMUX_GET_META` / `DEMUX_GET_TYPE` control
//! queries to the underlying stream while reporting `false` for
//! `DEMUX_HAS_UNSUPPORTED_META`.

use crate::prelude::*;

/// VLC module subcategory identifier matching `SUBCAT_INPUT_DEMUX`.
pub const SUBCAT_INPUT_DEMUX: u32 = 302;

/// Short display name registered in `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "Directory";

/// Human-readable description registered in `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Directory import";

/// Module shortcut registered via `add_shortcut("directory")`.
pub const MODULE_SHORTCUT: &str = "directory";

/// Module capability registered via `set_capability("demux", 10)`.
pub const MODULE_CAPABILITY: &str = "demux";

/// Module capability priority score registered via `set_capability("demux", 10)`.
pub const MODULE_CAPABILITY_SCORE: i32 = 10;

/// Static descriptor mirroring the `vlc_module_begin()` metadata block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectoryModuleDescriptor {
    pub subcategory: u32,
    pub shortname: &'static str,
    pub description: &'static str,
    pub shortcut: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Canonical descriptor for the `directory` demux module.
pub const MODULE_DESCRIPTOR: DirectoryModuleDescriptor = DirectoryModuleDescriptor {
    subcategory: SUBCAT_INPUT_DEMUX,
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    shortcut: MODULE_SHORTCUT,
    capability: MODULE_CAPABILITY,
    score: MODULE_CAPABILITY_SCORE,
};

/// Input item classification (`input_item_type_e`) returned by `DEMUX_GET_TYPE`
/// and carried by playlist directory entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Playlist / directory entry corresponding to VLC's `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub item_type: InputItemType,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new input item with default metadata and unknown duration.
    pub fn new(uri: impl Into<String>, name: impl Into<String>, item_type: InputItemType) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            item_type,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Tree node corresponding to VLC's `input_item_node_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a node wrapping the given `InputItem`.
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child item as a leaf node and returns a mutable reference to it.
    pub fn append_item(&mut self, item: InputItem) -> &mut InputItemNode {
        self.children.push(InputItemNode::new(item));
        let last = self.children.len() - 1;
        &mut self.children[last]
    }

    /// Appends an already constructed child subtree node.
    pub fn append_node(&mut self, node: InputItemNode) {
        self.children.push(node);
    }
}

/// Control queries handled by `directory.c`'s `Control()` callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DemuxControlQuery {
    /// `DEMUX_GET_META`: forward metadata retrieval to the underlying stream.
    GetMeta,
    /// `DEMUX_GET_TYPE`: forward item type lookup to the underlying stream.
    GetType,
    /// `DEMUX_HAS_UNSUPPORTED_META`: directory demuxer reports `false`.
    HasUnsupportedMeta,
    /// Any other `DEMUX_*` query code not supported by directory demuxing.
    Other(i32),
}

/// Typed response values corresponding to `Control()` `va_list` outputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DemuxControlResponse {
    Meta(VlcMeta),
    ItemType(InputItemType),
    HasUnsupportedMeta(bool),
}

/// Abstraction over VLC's `stream_t` (`demux->s`) required by `directory.c`.
///
/// Mirrors `pf_readdir` and `vlc_stream_vaControl`.
pub trait DirectoryStream {
    /// Returns `true` when `pf_readdir != NULL`.
    fn supports_readdir(&self) -> bool;

    /// Populates `node` with directory children (`vlc_stream_ReadDir`).
    fn stream_read_dir(&mut self, node: &mut InputItemNode) -> VlcResult<()>;

    /// Forwards a stream control query (`vlc_stream_vaControl`).
    fn stream_control(&mut self, query: DemuxControlQuery) -> VlcResult<DemuxControlResponse>;
}

/// Opened directory demuxer instance matching `demux_t` after `Import_Dir`
/// succeeds.
#[derive(Debug)]
pub struct DirectoryDemux<S: DirectoryStream> {
    stream: S,
    input_item: InputItem,
    has_demux_cb: bool,
}

impl<S: DirectoryStream> DirectoryDemux<S> {
    /// Ports `Import_Dir(vlc_object_t *p_this)`:
    ///
    /// - Returns `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) if the stream has
    ///   no `readdir` capability (`p_demux->s->pf_readdir == NULL`).
    /// - Returns `Err(VlcError::Timeout)` (`VLC_ETIMEOUT`) if `input_item` is
    ///   `None` (`p_demux->p_input_item == NULL`).
    /// - Otherwise binds `read_dir` and `control` with `pf_demux == NULL`.
    pub fn open(stream: S, input_item: Option<InputItem>) -> VlcResult<Self> {
        if !stream.supports_readdir() {
            return Err(VlcError::Generic(
                "underlying stream does not support readdir".to_owned(),
            ));
        }
        let item = input_item.ok_or(VlcError::Timeout)?;

        // Upstream enforces `assert(p_demux->pf_demux == NULL)`.
        let demux = Self {
            stream,
            input_item: item,
            has_demux_cb: false,
        };
        debug_assert!(!demux.has_demux_cb);
        Ok(demux)
    }

    /// Returns whether a packet-level `pf_demux` callback is installed
    /// (always `false` for `directory.c`).
    pub const fn has_demux_callback(&self) -> bool {
        self.has_demux_cb
    }

    /// Returns the attached `input_item` (`p_demux->p_input_item`).
    pub fn input_item(&self) -> &InputItem {
        &self.input_item
    }

    /// Returns an immutable reference to the underlying stream.
    pub fn stream(&self) -> &S {
        &self.stream
    }

    /// Returns a mutable reference to the underlying stream.
    pub fn stream_mut(&mut self) -> &mut S {
        &mut self.stream
    }

    /// Ports `ReadDir(demux_t *demux, input_item_node_t *node)`.
    pub fn read_dir(&mut self, node: &mut InputItemNode) -> VlcResult<()> {
        self.stream.stream_read_dir(node)
    }

    /// Ports `Control(demux_t *demux, int query, va_list args)`.
    pub fn control(&mut self, query: DemuxControlQuery) -> VlcResult<DemuxControlResponse> {
        match query {
            DemuxControlQuery::GetMeta | DemuxControlQuery::GetType => {
                self.stream.stream_control(query)
            }
            DemuxControlQuery::HasUnsupportedMeta => {
                Ok(DemuxControlResponse::HasUnsupportedMeta(false))
            }
            DemuxControlQuery::Other(code) => Err(VlcError::Generic(format!(
                "unsupported demux control query {code}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct MockDirStream {
        can_readdir: bool,
        entries: Vec<InputItem>,
        meta: VlcMeta,
        item_type: InputItemType,
    }

    impl DirectoryStream for MockDirStream {
        fn supports_readdir(&self) -> bool {
            self.can_readdir
        }

        fn stream_read_dir(&mut self, node: &mut InputItemNode) -> VlcResult<()> {
            if !self.can_readdir {
                return Err(VlcError::Unsupported("readdir".to_owned()));
            }
            for entry in &self.entries {
                node.append_item(entry.clone());
            }
            Ok(())
        }

        fn stream_control(&mut self, query: DemuxControlQuery) -> VlcResult<DemuxControlResponse> {
            match query {
                DemuxControlQuery::GetMeta => Ok(DemuxControlResponse::Meta(self.meta.clone())),
                DemuxControlQuery::GetType => Ok(DemuxControlResponse::ItemType(self.item_type)),
                DemuxControlQuery::HasUnsupportedMeta | DemuxControlQuery::Other(_) => {
                    Err(VlcError::Generic("unexpected stream control".to_owned()))
                }
            }
        }
    }

    #[test]
    fn import_dir_rejects_missing_readdir_and_missing_input_item() {
        let no_readdir = MockDirStream {
            can_readdir: false,
            entries: Vec::new(),
            meta: VlcMeta::new(),
            item_type: InputItemType::Directory,
        };
        let root_item = InputItem::new("file:///media", "media", InputItemType::Directory);
        let err = DirectoryDemux::open(no_readdir, Some(root_item)).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let missing_item_stream = MockDirStream {
            can_readdir: true,
            entries: Vec::new(),
            meta: VlcMeta::new(),
            item_type: InputItemType::Directory,
        };
        let err = DirectoryDemux::open(missing_item_stream, None).unwrap_err();
        assert_eq!(err, VlcError::Timeout);
    }

    #[test]
    fn read_dir_populates_input_item_node_children() {
        let stream = MockDirStream {
            can_readdir: true,
            entries: vec![
                InputItem::new("file:///media/track01.flac", "track01.flac", InputItemType::File),
                InputItem::new("file:///media/extras", "extras", InputItemType::Directory),
            ],
            meta: VlcMeta::new(),
            item_type: InputItemType::Directory,
        };
        let root_item = InputItem::new("file:///media", "media", InputItemType::Directory);
        let mut demux = DirectoryDemux::open(stream, Some(root_item.clone())).unwrap();
        assert!(!demux.has_demux_callback());

        let mut root_node = InputItemNode::new(root_item);
        demux.read_dir(&mut root_node).unwrap();

        assert_eq!(root_node.children.len(), 2);
        assert_eq!(root_node.children[0].item.name, "track01.flac");
        assert_eq!(root_node.children[0].item.item_type, InputItemType::File);
        assert_eq!(root_node.children[1].item.item_type, InputItemType::Directory);
    }

    #[test]
    fn control_forwards_meta_and_type_and_handles_unsupported_meta() {
        let mut meta = VlcMeta::new();
        meta.set("title", "Albums");
        let stream = MockDirStream {
            can_readdir: true,
            entries: Vec::new(),
            meta: meta.clone(),
            item_type: InputItemType::Directory,
        };
        let root_item = InputItem::new("file:///albums", "albums", InputItemType::Directory);
        let mut demux = DirectoryDemux::open(stream, Some(root_item)).unwrap();

        assert_eq!(
            demux.control(DemuxControlQuery::GetMeta).unwrap(),
            DemuxControlResponse::Meta(meta)
        );
        assert_eq!(
            demux.control(DemuxControlQuery::GetType).unwrap(),
            DemuxControlResponse::ItemType(InputItemType::Directory)
        );
        assert_eq!(
            demux.control(DemuxControlQuery::HasUnsupportedMeta).unwrap(),
            DemuxControlResponse::HasUnsupportedMeta(false)
        );
        assert!(matches!(
            demux.control(DemuxControlQuery::Other(999)),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn module_descriptor_matches_vlc_metadata() {
        assert_eq!(MODULE_DESCRIPTOR.subcategory, SUBCAT_INPUT_DEMUX);
        assert_eq!(MODULE_DESCRIPTOR.shortname, "Directory");
        assert_eq!(MODULE_DESCRIPTOR.description, "Directory import");
        assert_eq!(MODULE_DESCRIPTOR.shortcut, "directory");
        assert_eq!(MODULE_DESCRIPTOR.capability, "demux");
        assert_eq!(MODULE_DESCRIPTOR.score, 10);
    }
}
