//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/ifo.c`.
//!
//! Dummy IFO playlist demuxer that enables opening DVD-Video and DVD-VR rips
//! directly via `VIDEO_TS.IFO`, `VTS_XX_X.IFO`, or `VR_MANGR.IFO`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/playlist/ifo.c`
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Author: Antoine Cellerier
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Expected file extension for IFO playlist probing (matched case-insensitively).
pub const IFO_EXTENSION: &str = ".IFO";

/// Fixed length of valid IFO filenames (`VIDEO_TS.IFO`, `VTS_XX_X.IFO`, `VR_MANGR.IFO`).
pub const IFO_FILENAME_LEN: usize = 12;

/// Number of leading header bytes peeked to identify the IFO disc format.
pub const IFO_PROBE_LEN: usize = 8;

/// Magic header bytes for DVD-Video IFO files (`VIDEO_TS.IFO`, `VTS_XX_X.IFO`).
pub const DVD_VIDEO_MAGIC: &[u8; IFO_PROBE_LEN] = b"DVDVIDEO";

/// Magic header bytes for DVD-VR IFO files (`VR_MANGR.IFO`).
pub const DVD_VR_MAGIC: &[u8; IFO_PROBE_LEN] = b"DVD_RTR_";

/// Target media file substituted for `VR_MANGR.IFO` in DVD-VR mode.
pub const DVD_VR_MOVIE_FILENAME: &str = "VR_MOVIE.VRO";

/// Demuxer option attached to generated DVD-Video playlist items.
pub const DVD_DEMUX_OPTION: &str = "demux=dvd";

/// Disc variant identified by [`import_ifo`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum IfoKind {
    /// Standard DVD-Video (`VIDEO_TS.IFO` or `VTS_XX_X.IFO`).
    DvdVideo,
    /// DVD-VR (`VR_MANGR.IFO`).
    DvdVr,
}

impl IfoKind {
    /// Returns the expected 8-byte header magic for this IFO variant.
    pub const fn magic(self) -> &'static [u8; IFO_PROBE_LEN] {
        match self {
            Self::DvdVideo => DVD_VIDEO_MAGIC,
            Self::DvdVr => DVD_VR_MAGIC,
        }
    }
}

/// Option attached to an [`InputItem`], mirroring `input_item_AddOption`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputOption {
    pub option: String,
    pub trusted: bool,
}

/// Playlist entry produced by reading an IFO stream, mirroring `input_item_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub options: Vec<InputOption>,
}

impl InputItem {
    /// Creates a new playlist item with the given URI and display name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            options: Vec::new(),
        }
    }

    /// Appends an input option (`VLC_INPUT_OPTION_TRUSTED` when `trusted` is `true`).
    pub fn add_option(&mut self, option: impl Into<String>, trusted: bool) {
        self.options.push(InputOption {
            option: option.into(),
            trusted,
        });
    }
}

/// Playlist tree node collecting expanded items, mirroring `input_item_node_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItemNode {
    pub items: Vec<InputItem>,
}

impl InputItemNode {
    /// Creates an empty playlist item node.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an item to this node, mirroring `input_item_node_AppendItem`.
    pub fn append_item(&mut self, item: InputItem) {
        self.items.push(item);
    }
}

/// Input stream metadata and peeked header bytes supplied to [`import_ifo`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct IfoStreamInfo<'a> {
    pub filepath: Option<&'a str>,
    pub url: Option<&'a str>,
    pub header: &'a [u8],
}

impl<'a> IfoStreamInfo<'a> {
    /// Returns the effective stream location (`StreamLocation` in `ifo.c`),
    /// preferring `filepath` over `url`.
    pub fn stream_location(&self) -> Option<&'a str> {
        stream_location(self.filepath, self.url)
    }
}

/// Returns the effective stream location (`s->psz_filepath ? s->psz_filepath : s->psz_url`).
pub fn stream_location<'a>(filepath: Option<&'a str>, url: Option<&'a str>) -> Option<&'a str> {
    filepath.or(url)
}

/// Checks whether `location` ends with `.IFO` (ASCII case-insensitive),
/// matching `stream_HasExtension(p_stream, ".IFO")` on the path/URL.
pub fn has_ifo_extension(location: &str) -> bool {
    let bytes = location.as_bytes();
    let ext = IFO_EXTENSION.as_bytes();
    bytes.len() >= ext.len() && bytes[bytes.len() - ext.len()..].eq_ignore_ascii_case(ext)
}

/// Validates the `.IFO` extension, minimum 12-byte length, and filename prefix
/// (`VIDEO_TS`, `VTS_`, or `VR_MANGR`) to determine the [`IfoKind`].
pub fn classify_ifo_filename(location: &str) -> VlcResult<IfoKind> {
    if !has_ifo_extension(location) {
        return Err(VlcError::Generic(
            "stream does not have .IFO extension".to_owned(),
        ));
    }

    let bytes = location.as_bytes();
    if bytes.len() < IFO_FILENAME_LEN {
        return Err(VlcError::Generic(
            "IFO location shorter than 12 bytes".to_owned(),
        ));
    }

    let file = &bytes[bytes.len() - IFO_FILENAME_LEN..];
    if file[..8].eq_ignore_ascii_case(b"VIDEO_TS") || file[..4].eq_ignore_ascii_case(b"VTS_") {
        Ok(IfoKind::DvdVideo)
    } else if file[..8].eq_ignore_ascii_case(b"VR_MANGR") {
        Ok(IfoKind::DvdVr)
    } else {
        Err(VlcError::Generic("unrecognized IFO filename".to_owned()))
    }
}

/// Probed IFO playlist demuxer state ready to emit playlist entries via [`IfoDemux::readdir`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IfoDemux {
    kind: IfoKind,
    location: String,
}

impl IfoDemux {
    /// Returns the detected disc format.
    pub const fn kind(&self) -> IfoKind {
        self.kind
    }

    /// Returns the resolved stream location used for generating target URLs.
    pub fn location(&self) -> &str {
        &self.location
    }

    /// Expands the probed IFO stream into `node`, dispatching to `ReadDVD` or `ReadDVD_VR`.
    pub fn readdir(&self, node: &mut InputItemNode) -> VlcResult<()> {
        match self.kind {
            IfoKind::DvdVideo => read_dvd(&self.location, node),
            IfoKind::DvdVr => read_dvd_vr(&self.location, node),
        }
    }
}

/// Probes an IFO stream, mirroring `Import_IFO` in `modules/demux/playlist/ifo.c`.
pub fn import_ifo(info: &IfoStreamInfo<'_>) -> VlcResult<IfoDemux> {
    let location = info
        .stream_location()
        .ok_or_else(|| VlcError::Generic("missing stream location".to_owned()))?;

    let kind = classify_ifo_filename(location)?;

    if info.header.len() < IFO_PROBE_LEN || &info.header[..IFO_PROBE_LEN] != kind.magic() {
        return Err(VlcError::Generic("IFO header magic mismatch".to_owned()));
    }

    Ok(IfoDemux {
        kind,
        location: location.to_owned(),
    })
}

fn split_ifo_prefix(location: &str) -> VlcResult<&str> {
    if location.len() < IFO_FILENAME_LEN {
        return Err(VlcError::InvalidArg(
            "IFO location shorter than 12 bytes".to_owned(),
        ));
    }
    let split_idx = location.len() - IFO_FILENAME_LEN;
    location.get(..split_idx).ok_or_else(|| {
        VlcError::InvalidArg("IFO filename boundary is not valid UTF-8".to_owned())
    })
}

/// Emits a DVD-Video playlist entry pointing to the parent directory with
/// `demux=dvd` trusted, mirroring `ReadDVD` in `modules/demux/playlist/ifo.c`.
pub fn read_dvd(location: &str, node: &mut InputItemNode) -> VlcResult<()> {
    let prefix = split_ifo_prefix(location)?;
    let mut item = InputItem::new(prefix, prefix);
    item.add_option(DVD_DEMUX_OPTION, true);
    node.append_item(item);
    Ok(())
}

/// Emits a DVD-VR playlist entry replacing `VR_MANGR.IFO` with `VR_MOVIE.VRO`,
/// mirroring `ReadDVD_VR` in `modules/demux/playlist/ifo.c`.
pub fn read_dvd_vr(location: &str, node: &mut InputItemNode) -> VlcResult<()> {
    let prefix = split_ifo_prefix(location)?;
    let mut target = String::with_capacity(prefix.len() + DVD_VR_MOVIE_FILENAME.len());
    target.push_str(prefix);
    target.push_str(DVD_VR_MOVIE_FILENAME);
    let item = InputItem::new(target.clone(), target);
    node.append_item(item);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_and_read_dvd_video_variants() {
        let info = IfoStreamInfo {
            filepath: Some("/media/dvd_rip/VIDEO_TS/VIDEO_TS.IFO"),
            url: Some("file:///fallback/should_not_be_used"),
            header: b"DVDVIDEO-VTS_01",
        };
        let demux = import_ifo(&info).expect("VIDEO_TS.IFO should probe");
        assert_eq!(demux.kind(), IfoKind::DvdVideo);

        let mut node = InputItemNode::new();
        demux.readdir(&mut node).expect("ReadDVD should succeed");
        assert_eq!(node.items.len(), 1);
        assert_eq!(node.items[0].uri, "/media/dvd_rip/VIDEO_TS/");
        assert_eq!(node.items[0].name, "/media/dvd_rip/VIDEO_TS/");
        assert_eq!(
            node.items[0].options,
            vec![InputOption {
                option: "demux=dvd".to_owned(),
                trusted: true,
            }]
        );

        let vts_info = IfoStreamInfo {
            filepath: Some("vts_01_0.ifo"),
            url: None,
            header: b"DVDVIDEO",
        };
        let vts_demux = import_ifo(&vts_info).expect("lowercase VTS_XX_X.IFO should probe");
        let mut vts_node = InputItemNode::new();
        vts_demux.readdir(&mut vts_node).expect("ReadDVD should succeed");
        assert_eq!(vts_node.items[0].uri, "");
    }

    #[test]
    fn import_and_read_dvd_vr_uses_url_fallback() {
        let info = IfoStreamInfo {
            filepath: None,
            url: Some("file:///mnt/dvdvr/DVD_RTAV/vr_mangr.ifo"),
            header: b"DVD_RTR_VMG0",
        };
        let demux = import_ifo(&info).expect("VR_MANGR.IFO should probe");
        assert_eq!(demux.kind(), IfoKind::DvdVr);

        let mut node = InputItemNode::new();
        demux.readdir(&mut node).expect("ReadDVD_VR should succeed");
        assert_eq!(node.items.len(), 1);
        assert_eq!(
            node.items[0].uri,
            "file:///mnt/dvdvr/DVD_RTAV/VR_MOVIE.VRO"
        );
        assert_eq!(node.items[0].name, node.items[0].uri);
        assert!(node.items[0].options.is_empty());
    }

    #[test]
    fn rejects_invalid_locations_extensions_and_headers() {
        let missing_loc = IfoStreamInfo {
            filepath: None,
            url: None,
            header: b"DVDVIDEO",
        };
        assert!(import_ifo(&missing_loc).is_err());

        let too_short = IfoStreamInfo {
            filepath: Some("SHORT.IFO"),
            url: None,
            header: b"DVDVIDEO",
        };
        assert!(import_ifo(&too_short).is_err());

        let wrong_ext = IfoStreamInfo {
            filepath: Some("/rip/VIDEO_TS.TXT"),
            url: None,
            header: b"DVDVIDEO",
        };
        assert!(import_ifo(&wrong_ext).is_err());

        let unknown_name = IfoStreamInfo {
            filepath: Some("/rip/OTHER_00.IFO"),
            url: None,
            header: b"DVDVIDEO",
        };
        assert!(import_ifo(&unknown_name).is_err());

        let short_header = IfoStreamInfo {
            filepath: Some("/rip/VIDEO_TS.IFO"),
            url: None,
            header: b"DVDVIDE",
        };
        assert!(import_ifo(&short_header).is_err());

        let mismatched_magic = IfoStreamInfo {
            filepath: Some("/rip/VR_MANGR.IFO"),
            url: None,
            header: b"DVDVIDEO",
        };
        assert!(import_ifo(&mismatched_magic).is_err());
    }

    #[test]
    fn handles_utf8_parent_paths_cleanly() {
        let info = IfoStreamInfo {
            filepath: Some("/movies/Café_Été/VIDEO_TS.IFO"),
            url: None,
            header: b"DVDVIDEO",
        };
        let demux = import_ifo(&info).expect("UTF-8 parent path should probe");
        let mut node = InputItemNode::new();
        demux.readdir(&mut node).expect("ReadDVD should succeed");
        assert_eq!(node.items[0].uri, "/movies/Café_Été/");
    }
}
