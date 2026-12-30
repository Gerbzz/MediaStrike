//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/bdmv.c`.
//!
//! Dummy BDMV playlist demuxer: probes `INDEX.BDMV` streams (magic `"INDX0200"`)
//! inside a `BDMV/` directory and emits a Blu-ray playlist item pointing to the
//! parent disc root with the trusted `"demux=bluray"` input option.
//!
//! Upstream provenance:
//! - Source: `modules/demux/playlist/bdmv.c`
//! - Copyright (C) 2018 VLC authors and VideoLAN (Shaya Potter)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Required file extension for BDMV index files (`".BDMV"`).
pub const BDMV_EXTENSION: &str = ".BDMV";

/// Required filename prefix at `len - 10` (`"INDEX"` in `"INDEX.BDMV"`).
pub const BDMV_INDEX_PREFIX: &str = "INDEX";

/// Expected 8-byte header signature at the start of `INDEX.BDMV`.
pub const BDMV_PROBE_MAGIC: &[u8; 8] = b"INDX0200";

/// Minimum location length in bytes: 5 for `"BDMV/"` + 10 for `"INDEX.BDMV"`.
pub const BDMV_MIN_LOCATION_LEN: usize = 15;

/// Length in bytes of the `"INDEX.BDMV"` filename suffix.
pub const BDMV_INDEX_TAIL_LEN: usize = 10;

/// Number of trailing bytes stripped to obtain the Blu-ray root URL/path
/// (10 bytes for `"INDEX.BDMV"` + 5 bytes for `"BDMV/"`).
pub const BDMV_SUFFIX_STRIP_LEN: usize = 15;

/// Trusted input option flag (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x0002;

/// Input option attached to the generated Blu-ray item.
pub const BDMV_DEMUX_OPTION: &str = "demux=bluray";

/// An input option attached to an [`InputItem`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputOption {
    pub option: String,
    pub flags: u32,
}

/// Minimal representation of a VLC `input_item_t` emitted by playlist demuxers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub options: Vec<InputOption>,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Mirrors `input_item_New(psz_uri, psz_name)`.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            options: Vec::new(),
            meta: VlcMeta::new(),
        }
    }

    /// Mirrors `input_item_AddOption(p_input, psz_option, i_flags)`.
    pub fn add_option(&mut self, option: impl Into<String>, flags: u32) {
        self.options.push(InputOption {
            option: option.into(),
            flags,
        });
    }
}

/// Minimal representation of `input_item_node_t` collecting parsed playlist items.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItemNode {
    pub items: Vec<InputItem>,
}

impl InputItemNode {
    /// Creates an empty playlist item node.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Mirrors `input_item_node_AppendItem(node, p_input)`.
    pub fn append_item(&mut self, item: InputItem) {
        self.items.push(item);
    }
}

/// Stream descriptor passed into [`import_bdmv`] for probing.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BdmvStream<'a> {
    pub filepath: Option<&'a str>,
    pub url: Option<&'a str>,
    pub peek: &'a [u8],
}

/// Supported `PlaylistControl` queries for a probed BDMV playlist stream.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlaylistControlQuery {
    IsPlaylist,
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
}

/// Probed BDMV playlist demux instance bound to a validated `INDEX.BDMV` location.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BdmvDemux {
    location: String,
}

impl BdmvDemux {
    /// Probes the stream as `Import_BDMV` and returns an active [`BdmvDemux`] on match.
    pub fn open(stream: &BdmvStream<'_>) -> VlcResult<Self> {
        import_bdmv(stream)
    }

    /// Returns the resolved stream location (`filepath` or `url`).
    pub fn location(&self) -> &str {
        &self.location
    }

    /// Executes `ReadBR`, appending the Blu-ray root [`InputItem`] to `node`.
    pub fn read_dir(&self, node: &mut InputItemNode) -> VlcResult<()> {
        read_br(&self.location, node)
    }

    /// Handles playlist stream control queries (`PlaylistControl`).
    pub fn control(&self, query: PlaylistControlQuery) -> VlcResult<VlcValue> {
        playlist_control(query)
    }
}

/// Mirrors `StreamLocation(const stream_t *s)`: returns `filepath` if present,
/// otherwise falls back to `url`.
pub fn stream_location<'a>(stream: &BdmvStream<'a>) -> Option<&'a str> {
    stream.filepath.or(stream.url)
}

/// Mirrors `stream_HasExtension(p_stream, ext)` case-insensitively on the stream location.
pub fn stream_has_extension(stream: &BdmvStream<'_>, ext: &str) -> bool {
    let Some(loc) = stream_location(stream) else {
        return false;
    };
    let loc_bytes = loc.as_bytes();
    let ext_bytes = ext.as_bytes();
    if loc_bytes.len() < ext_bytes.len() {
        return false;
    }
    let tail = &loc_bytes[loc_bytes.len() - ext_bytes.len()..];
    tail.eq_ignore_ascii_case(ext_bytes)
}

/// Mirrors `Import_BDMV(vlc_object_t *p_this)`.
///
/// Validates:
/// 1. Stream location has the `.BDMV` extension (case-insensitive).
/// 2. Stream location is at least 15 bytes long (`BDMV/INDEX.BDMV`).
/// 3. The 5 bytes starting at `len - 10` match `"INDEX"` (case-insensitive).
/// 4. At least 8 bytes can be peeked and match `"INDX0200"`.
pub fn import_bdmv(stream: &BdmvStream<'_>) -> VlcResult<BdmvDemux> {
    if !stream_has_extension(stream, BDMV_EXTENSION) {
        return Err(VlcError::Generic(
            "stream does not have .BDMV extension".to_string(),
        ));
    }

    let Some(location) = stream_location(stream) else {
        return Err(VlcError::Generic("missing stream location".to_string()));
    };

    let loc_bytes = location.as_bytes();
    if loc_bytes.len() < BDMV_MIN_LOCATION_LEN {
        return Err(VlcError::Generic(
            "BDMV location shorter than 15 bytes".to_string(),
        ));
    }

    let file_slice = &loc_bytes[loc_bytes.len() - BDMV_INDEX_TAIL_LEN..];
    let prefix_len = BDMV_INDEX_PREFIX.len();
    if !file_slice[..prefix_len].eq_ignore_ascii_case(BDMV_INDEX_PREFIX.as_bytes()) {
        return Err(VlcError::Generic(
            "BDMV filename does not start with INDEX".to_string(),
        ));
    }

    if stream.peek.len() < BDMV_PROBE_MAGIC.len()
        || &stream.peek[..BDMV_PROBE_MAGIC.len()] != BDMV_PROBE_MAGIC
    {
        return Err(VlcError::Generic(
            "BDMV header does not match INDX0200".to_string(),
        ));
    }

    Ok(BdmvDemux {
        location: location.to_string(),
    })
}

/// Mirrors `ReadBR(stream_t *p_stream, input_item_node_t *node)`.
///
/// Strips the trailing 15 bytes (`BDMV/INDEX.BDMV`) from `location`, constructs
/// an [`InputItem`] with both URI and name set to that root location, attaches
/// `"demux=bluray"` with `VLC_INPUT_OPTION_TRUSTED`, and appends it to `node`.
pub fn read_br(location: &str, node: &mut InputItemNode) -> VlcResult<()> {
    let bytes = location.as_bytes();
    if bytes.len() < BDMV_SUFFIX_STRIP_LEN {
        return Err(VlcError::InvalidArg(
            "location shorter than 15-byte BDMV/INDEX.BDMV suffix".to_string(),
        ));
    }

    let cut = bytes.len() - BDMV_SUFFIX_STRIP_LEN;
    if !location.is_char_boundary(cut) {
        return Err(VlcError::InvalidArg(
            "BDMV root boundary does not align to UTF-8 character boundary".to_string(),
        ));
    }

    let root_url = &location[..cut];
    let mut item = InputItem::new(root_url, root_url);
    item.add_option(BDMV_DEMUX_OPTION, VLC_INPUT_OPTION_TRUSTED);
    node.append_item(item);

    Ok(())
}

/// Mirrors `PlaylistControl(stream_t *p_access, int i_query, va_list args)`
/// defaults for playlist stream demuxers.
pub fn playlist_control(query: PlaylistControlQuery) -> VlcResult<VlcValue> {
    match query {
        PlaylistControlQuery::IsPlaylist => Ok(VlcValue::Bool(true)),
        PlaylistControlQuery::CanSeek
        | PlaylistControlQuery::CanFastSeek
        | PlaylistControlQuery::CanPause
        | PlaylistControlQuery::CanControlPace => Ok(VlcValue::Bool(false)),
        PlaylistControlQuery::GetPtsDelay => Ok(VlcValue::Int(0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_and_read_valid_bdmv_filepath() {
        let stream = BdmvStream {
            filepath: Some("/media/movies/MyFilm/BDMV/INDEX.BDMV"),
            url: Some("file:///ignored"),
            peek: b"INDX0200extra",
        };
        let demux = import_bdmv(&stream).expect("valid INDEX.BDMV should probe");
        let mut node = InputItemNode::new();
        demux.read_dir(&mut node).expect("read_dir should succeed");

        assert_eq!(node.items.len(), 1);
        let item = &node.items[0];
        assert_eq!(item.uri, "/media/movies/MyFilm/");
        assert_eq!(item.name, "/media/movies/MyFilm/");
        assert_eq!(
            item.options,
            vec![InputOption {
                option: "demux=bluray".to_string(),
                flags: VLC_INPUT_OPTION_TRUSTED,
            }]
        );
    }

    #[test]
    fn import_uses_url_fallback_and_case_insensitive_filename() {
        let stream = BdmvStream {
            filepath: None,
            url: Some("file:///disc/bdmv/index.bdmv"),
            peek: b"INDX0200",
        };
        let demux = BdmvDemux::open(&stream).expect("lowercase index.bdmv should probe");
        let mut node = InputItemNode::new();
        demux.read_dir(&mut node).expect("read_dir should succeed");

        assert_eq!(node.items[0].uri, "file:///disc/");
        assert_eq!(
            demux.control(PlaylistControlQuery::IsPlaylist),
            Ok(VlcValue::Bool(true))
        );
        assert_eq!(
            demux.control(PlaylistControlQuery::CanSeek),
            Ok(VlcValue::Bool(false))
        );
    }

    #[test]
    fn rejects_invalid_extension_name_length_or_magic() {
        let bad_ext = BdmvStream {
            filepath: Some("/disc/BDMV/INDEX.MPLS"),
            url: None,
            peek: b"INDX0200",
        };
        assert!(import_bdmv(&bad_ext).is_err());

        let bad_name = BdmvStream {
            filepath: Some("/disc/BDMV/MOVIE.BDMV"),
            url: None,
            peek: b"INDX0200",
        };
        assert!(import_bdmv(&bad_name).is_err());

        let too_short = BdmvStream {
            filepath: Some("BDMV/INDX.BDMV"),
            url: None,
            peek: b"INDX0200",
        };
        assert!(import_bdmv(&too_short).is_err());

        let bad_magic = BdmvStream {
            filepath: Some("/disc/BDMV/INDEX.BDMV"),
            url: None,
            peek: b"INDX0100",
        };
        assert!(import_bdmv(&bad_magic).is_err());

        let short_peek = BdmvStream {
            filepath: Some("/disc/BDMV/INDEX.BDMV"),
            url: None,
            peek: b"INDX020",
        };
        assert!(import_bdmv(&short_peek).is_err());
    }
}
