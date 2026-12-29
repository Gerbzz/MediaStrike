//! Pure-Rust port of `videolan/vlc` header `include/vlc_access.h`
//! (Access descriptor, queries and methods).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `include/vlc_access.h`
//! - Copyright (C) 1999-2006 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::any::Any;
use std::fmt;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Special redirection error code (`VLC_ACCESS_REDIRECT == VLC_ETIMEOUT`).
///
/// In case of redirection, the access open function cleans up (as in the normal
/// failure case), stores the redirection URL in `AccessStream::psz_url`, and
/// returns this code (or [`VlcError::Timeout`]).
pub const VLC_ETIMEOUT: i32 = -7;
pub const VLC_ACCESS_REDIRECT: i32 = VLC_ETIMEOUT;

/// Maximum number of redirection hops allowed when opening an MRL.
pub const VLC_ACCESS_MAX_REDIR: usize = 20;

/// Standard VLC numeric return codes used by C-compatible control helpers.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = -1;

/// Stream control query identifiers (`enum stream_query_e` from `vlc_stream.h`).
pub const STREAM_CAN_SEEK: i32 = 0;
pub const STREAM_CAN_FASTSEEK: i32 = 1;
pub const STREAM_CAN_PAUSE: i32 = 2;
pub const STREAM_CAN_CONTROL_PACE: i32 = 3;
pub const STREAM_CAN_DOWNLOAD: i32 = 4;
pub const STREAM_GET_SIZE: i32 = 6;
pub const STREAM_GET_MTIME: i32 = 7;
pub const STREAM_GET_PTS_DELAY: i32 = 0x101;
pub const STREAM_GET_TITLE_INFO: i32 = 0x102;
pub const STREAM_GET_TITLE: i32 = 0x103;
pub const STREAM_GET_SEEKPOINT: i32 = 0x104;
pub const STREAM_GET_META: i32 = 0x105;
pub const STREAM_GET_CONTENT_TYPE: i32 = 0x106;
pub const STREAM_GET_SIGNAL: i32 = 0x107;
pub const STREAM_GET_TAGS: i32 = 0x108;
pub const STREAM_GET_TYPE: i32 = 0x109;
pub const STREAM_SET_PAUSE_STATE: i32 = 0x200;
pub const STREAM_SET_TITLE: i32 = 0x201;
pub const STREAM_SET_SEEKPOINT: i32 = 0x202;
pub const STREAM_SET_RECORD_STATE: i32 = 0x203;
pub const STREAM_SET_PRIVATE_ID_STATE: i32 = 0x1000;
pub const STREAM_SET_PRIVATE_ID_CA: i32 = 0x1001;
pub const STREAM_GET_PRIVATE_ID_STATE: i32 = 0x1002;

/// Returns `true` when `code` is [`VLC_ACCESS_REDIRECT`].
pub const fn is_access_redirect_code(code: i32) -> bool {
    code == VLC_ACCESS_REDIRECT
}

/// Returns `true` when `err` represents an access redirection (`VlcError::Timeout`).
pub const fn is_access_redirect_error(err: &VlcError) -> bool {
    matches!(err, VlcError::Timeout)
}

/// Returns the [`VlcError`] corresponding to [`VLC_ACCESS_REDIRECT`].
pub const fn vlc_access_redirect_error() -> VlcError {
    VlcError::Timeout
}

/// Parent VLC object descriptor passed to [`vlc_access_NewMRL`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObjectRef {
    pub object_name: String,
    pub preparsing: bool,
}

impl VlcObjectRef {
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            preparsing: false,
        }
    }
}

/// Typed control queries matching `stream_query_e` and `access_vaDirectoryControlHelper`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetSize,
    GetMtime,
    GetPtsDelay,
    GetTitle,
    GetSeekpoint,
    GetMeta,
    GetContentType,
    GetSignal,
    GetType,
    SetPauseState(bool),
    SetTitle(i32),
    SetSeekpoint(i32),
    SetRecordState {
        enabled: bool,
        dir_path: Option<String>,
        ext: Option<String>,
    },
    SetPrivateIdState {
        id: i32,
        selected: bool,
    },
    GetPrivateIdState(i32),
    Custom(i32),
}

impl StreamQuery {
    /// Returns the upstream `stream_query_e` integer code for this query.
    pub const fn query_id(&self) -> i32 {
        match self {
            Self::CanSeek => STREAM_CAN_SEEK,
            Self::CanFastSeek => STREAM_CAN_FASTSEEK,
            Self::CanPause => STREAM_CAN_PAUSE,
            Self::CanControlPace => STREAM_CAN_CONTROL_PACE,
            Self::CanDownload => STREAM_CAN_DOWNLOAD,
            Self::GetSize => STREAM_GET_SIZE,
            Self::GetMtime => STREAM_GET_MTIME,
            Self::GetPtsDelay => STREAM_GET_PTS_DELAY,
            Self::GetTitle => STREAM_GET_TITLE,
            Self::GetSeekpoint => STREAM_GET_SEEKPOINT,
            Self::GetMeta => STREAM_GET_META,
            Self::GetContentType => STREAM_GET_CONTENT_TYPE,
            Self::GetSignal => STREAM_GET_SIGNAL,
            Self::GetType => STREAM_GET_TYPE,
            Self::SetPauseState(_) => STREAM_SET_PAUSE_STATE,
            Self::SetTitle(_) => STREAM_SET_TITLE,
            Self::SetSeekpoint(_) => STREAM_SET_SEEKPOINT,
            Self::SetRecordState { .. } => STREAM_SET_RECORD_STATE,
            Self::SetPrivateIdState { .. } => STREAM_SET_PRIVATE_ID_STATE,
            Self::GetPrivateIdState(_) => STREAM_GET_PRIVATE_ID_STATE,
            Self::Custom(id) => *id,
        }
    }

    /// Converts a raw `stream_query_e` integer code (for simple/no-arg queries) into [`StreamQuery`].
    pub const fn from_query_id(id: i32) -> Self {
        match id {
            STREAM_CAN_SEEK => Self::CanSeek,
            STREAM_CAN_FASTSEEK => Self::CanFastSeek,
            STREAM_CAN_PAUSE => Self::CanPause,
            STREAM_CAN_CONTROL_PACE => Self::CanControlPace,
            STREAM_CAN_DOWNLOAD => Self::CanDownload,
            STREAM_GET_SIZE => Self::GetSize,
            STREAM_GET_MTIME => Self::GetMtime,
            STREAM_GET_PTS_DELAY => Self::GetPtsDelay,
            STREAM_GET_TITLE => Self::GetTitle,
            STREAM_GET_SEEKPOINT => Self::GetSeekpoint,
            STREAM_GET_META => Self::GetMeta,
            STREAM_GET_CONTENT_TYPE => Self::GetContentType,
            STREAM_GET_SIGNAL => Self::GetSignal,
            STREAM_GET_TYPE => Self::GetType,
            other => Self::Custom(other),
        }
    }
}

/// Typed result produced by stream/access control callbacks.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamQueryResult {
    Bool(bool),
    Size(u64),
    Mtime(u64),
    PtsDelay(VlcTick),
    UInt(u32),
    Int(i32),
    Text(String),
    Meta(VlcMeta),
    Signal { quality: f64, strength: f64 },
    Ack,
}

/// Read callback (`stream_t::pf_read`): reads up to `buf.len()` bytes into `buf`.
pub type AccessReadFn = fn(&mut AccessStream, &mut [u8]) -> VlcResult<usize>;

/// Block read callback (`stream_t::pf_block`): returns a frame or `None` on EOF/no-data.
pub type AccessBlockFn = fn(&mut AccessStream, &mut bool) -> VlcResult<Option<VlcFrame>>;

/// Control callback (`stream_t::pf_control`): handles a [`StreamQuery`].
pub type AccessControlFn = fn(&mut AccessStream, StreamQuery) -> VlcResult<StreamQueryResult>;

/// Seek callback (`stream_t::pf_seek`): repositions stream to byte `offset`.
pub type AccessSeekFn = fn(&mut AccessStream, u64) -> VlcResult<()>;

/// Demux callback (`stream_t::pf_demux`): cleared to `None` by [`ACCESS_SET_CALLBACKS`].
pub type AccessDemuxFn = fn(&mut AccessStream) -> VlcResult<i32>;

/// Read-only byte stream descriptor (`stream_t` when used as an access module).
pub struct AccessStream {
    pub parent: Option<VlcObjectRef>,
    pub psz_name: Option<String>,
    pub psz_url: Option<String>,
    pub psz_location: Option<String>,
    pub psz_filepath: Option<String>,
    pub b_preparsing: bool,
    pub offset: u64,
    pub eof: bool,
    pub pf_read: Option<AccessReadFn>,
    pub pf_block: Option<AccessBlockFn>,
    pub pf_control: Option<AccessControlFn>,
    pub pf_seek: Option<AccessSeekFn>,
    pub pf_demux: Option<AccessDemuxFn>,
    pub p_sys: Option<Box<dyn Any + Send + Sync>>,
}

impl fmt::Debug for AccessStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessStream")
            .field("parent", &self.parent)
            .field("psz_name", &self.psz_name)
            .field("psz_url", &self.psz_url)
            .field("psz_location", &self.psz_location)
            .field("psz_filepath", &self.psz_filepath)
            .field("b_preparsing", &self.b_preparsing)
            .field("offset", &self.offset)
            .field("eof", &self.eof)
            .field("has_pf_read", &self.pf_read.is_some())
            .field("has_pf_block", &self.pf_block.is_some())
            .field("has_pf_control", &self.pf_control.is_some())
            .field("has_pf_seek", &self.pf_seek.is_some())
            .field("has_pf_demux", &self.pf_demux.is_some())
            .field("has_p_sys", &self.p_sys.is_some())
            .finish()
    }
}

impl Default for AccessStream {
    fn default() -> Self {
        Self::new()
    }
}

impl AccessStream {
    /// Creates an empty, unconfigured [`AccessStream`] with initial `offset = 0`.
    pub fn new() -> Self {
        Self {
            parent: None,
            psz_name: None,
            psz_url: None,
            psz_location: None,
            psz_filepath: None,
            b_preparsing: false,
            offset: 0,
            eof: false,
            pf_read: None,
            pf_block: None,
            pf_control: None,
            pf_seek: None,
            pf_demux: None,
            p_sys: None,
        }
    }

    /// Stores typed private module state in `p_sys`.
    pub fn set_sys<T: Any + Send + Sync>(&mut self, state: T) {
        self.p_sys = Some(Box::new(state));
    }

    /// Immutably borrows private module state of type `T`.
    pub fn sys<T: Any>(&self) -> Option<&T> {
        self.p_sys.as_deref()?.downcast_ref::<T>()
    }

    /// Mutably borrows private module state of type `T`.
    pub fn sys_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.p_sys.as_deref_mut()?.downcast_mut::<T>()
    }

    /// Reads bytes using `pf_read`, advancing [`Self::offset`].
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let Some(read_fn) = self.pf_read else {
            return Err(VlcError::Unsupported(
                "access stream has no pf_read callback".to_owned(),
            ));
        };
        let n = read_fn(self, buf)?;
        if n == 0 && !buf.is_empty() {
            self.eof = true;
        } else {
            self.offset = self.offset.saturating_add(n as u64);
        }
        Ok(n)
    }

    /// Reads a block using `pf_block`, advancing [`Self::offset`].
    pub fn read_block(&mut self) -> VlcResult<Option<VlcFrame>> {
        let Some(block_fn) = self.pf_block else {
            return Err(VlcError::Unsupported(
                "access stream has no pf_block callback".to_owned(),
            ));
        };
        let mut eof = false;
        let frame = block_fn(self, &mut eof)?;
        if eof {
            self.eof = true;
        }
        if let Some(ref f) = frame {
            self.offset = self.offset.saturating_add(f.data.len() as u64);
        }
        Ok(frame)
    }

    /// Seeks to byte `pos` using `pf_seek`, updating [`Self::offset`] and clearing `eof`.
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let Some(seek_fn) = self.pf_seek else {
            return Err(VlcError::Unsupported(
                "access stream is not seekable".to_owned(),
            ));
        };
        seek_fn(self, pos)?;
        self.offset = pos;
        self.eof = false;
        Ok(())
    }

    /// Dispatches a control query through `pf_control`.
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamQueryResult> {
        let Some(control_fn) = self.pf_control else {
            return Err(VlcError::Unsupported(
                "access stream has no pf_control callback".to_owned(),
            ));
        };
        control_fn(self, query)
    }
}

/// Port of `ACCESS_SET_CALLBACKS( read, block, control, seek )`.
///
/// Assigns the byte-stream callbacks on `p_access` and clears `pf_demux` to `None`.
pub fn ACCESS_SET_CALLBACKS(
    p_access: &mut AccessStream,
    read: Option<AccessReadFn>,
    block: Option<AccessBlockFn>,
    control: Option<AccessControlFn>,
    seek: Option<AccessSeekFn>,
) {
    p_access.pf_read = read;
    p_access.pf_block = block;
    p_access.pf_control = control;
    p_access.pf_seek = seek;
    p_access.pf_demux = None;
}

/// Idiomatic snake_case alias for [`ACCESS_SET_CALLBACKS`].
pub fn access_set_callbacks(
    access: &mut AccessStream,
    read: Option<AccessReadFn>,
    block: Option<AccessBlockFn>,
    control: Option<AccessControlFn>,
    seek: Option<AccessSeekFn>,
) {
    ACCESS_SET_CALLBACKS(access, read, block, control, seek);
}

/// Port of `access_vaDirectoryControlHelper( stream_t *p_access, int i_query, va_list args )`.
///
/// Default `pf_control` callback for directory accesses:
/// - `STREAM_CAN_SEEK`, `STREAM_CAN_FASTSEEK`, `STREAM_CAN_PAUSE`,
///   `STREAM_CAN_CONTROL_PACE` -> `StreamQueryResult::Bool(false)`
/// - `STREAM_GET_PTS_DELAY` -> `StreamQueryResult::PtsDelay(0)`
/// - All other queries -> `Err(VlcError::Generic(...))` (matching `VLC_EGENERIC`).
pub fn access_vaDirectoryControlHelper(
    _p_access: &mut AccessStream,
    query: StreamQuery,
) -> VlcResult<StreamQueryResult> {
    match query {
        StreamQuery::CanSeek
        | StreamQuery::CanFastSeek
        | StreamQuery::CanPause
        | StreamQuery::CanControlPace => Ok(StreamQueryResult::Bool(false)),
        StreamQuery::GetPtsDelay => Ok(StreamQueryResult::PtsDelay(0)),
        other => Err(VlcError::Generic(format!(
            "unsupported directory access query: {}",
            other.query_id()
        ))),
    }
}

/// Numeric query-ID variant of [`access_vaDirectoryControlHelper`].
pub fn access_directory_control_by_id(
    p_access: &mut AccessStream,
    i_query: i32,
) -> VlcResult<StreamQueryResult> {
    access_vaDirectoryControlHelper(p_access, StreamQuery::from_query_id(i_query))
}

/// Parsed components of a VLC Media Resource Locator (MRL).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedMrl {
    pub scheme: String,
    pub url: String,
    pub location: String,
    pub filepath: Option<String>,
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Converts a `file://` URI into a local filesystem path when applicable.
pub fn vlc_uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let path_part = if let Some(after_host) = rest.strip_prefix("localhost/") {
        after_host
    } else if rest == "localhost" {
        return Some("/".to_owned());
    } else if let Some(stripped) = rest.strip_prefix('/') {
        stripped
    } else {
        rest
    };

    let decoded = percent_decode(path_part);
    let b = decoded.as_bytes();
    // Handle Windows drive paths such as `file:///C:/dir/file` -> `C:/dir/file`
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return Some(decoded);
    }
    if decoded.starts_with('/') {
        Some(decoded)
    } else {
        Some(format!("/{decoded}"))
    }
}

/// Parses an MRL (`scheme:location` or `scheme://location`) following `access_New` semantics.
pub fn parse_mrl(mrl: &str) -> VlcResult<ParsedMrl> {
    if mrl.is_empty() {
        return Err(VlcError::InvalidArg("MRL must not be empty".to_owned()));
    }
    let Some(colon_idx) = mrl.find(':') else {
        return Err(VlcError::InvalidArg(format!(
            "MRL missing scheme separator ':': {mrl}"
        )));
    };
    let scheme = &mrl[..colon_idx];
    if scheme.is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "MRL has empty scheme: {mrl}"
        )));
    }
    let after_colon = &mrl[colon_idx + 1..];
    let location = after_colon.strip_prefix("//").unwrap_or(after_colon);
    let filepath = if scheme.eq_ignore_ascii_case("file") {
        vlc_uri_to_path(mrl)
    } else {
        let synthetic = format!("file://{location}");
        vlc_uri_to_path(&synthetic)
    };

    Ok(ParsedMrl {
        scheme: scheme.to_owned(),
        url: mrl.to_owned(),
        location: location.to_owned(),
        filepath,
    })
}

fn file_access_read(access: &mut AccessStream, buf: &mut [u8]) -> VlcResult<usize> {
    let Some(file) = access.sys_mut::<File>() else {
        return Err(VlcError::NoObj);
    };
    file.read(buf)
        .map_err(|e| VlcError::Io(format!("file access read failed: {e}")))
}

fn file_access_seek(access: &mut AccessStream, pos: u64) -> VlcResult<()> {
    let Some(file) = access.sys_mut::<File>() else {
        return Err(VlcError::NoObj);
    };
    file.seek(SeekFrom::Start(pos))
        .map(|_| ())
        .map_err(|e| VlcError::Io(format!("file access seek failed: {e}")))
}

fn file_access_control(
    access: &mut AccessStream,
    query: StreamQuery,
) -> VlcResult<StreamQueryResult> {
    match query {
        StreamQuery::CanSeek | StreamQuery::CanFastSeek | StreamQuery::CanControlPace => {
            Ok(StreamQueryResult::Bool(true))
        }
        StreamQuery::CanPause => Ok(StreamQueryResult::Bool(true)),
        StreamQuery::GetPtsDelay => Ok(StreamQueryResult::PtsDelay(0)),
        StreamQuery::GetSize => {
            let Some(file) = access.sys::<File>() else {
                return Err(VlcError::NoObj);
            };
            let meta = file
                .metadata()
                .map_err(|e| VlcError::Io(format!("metadata failed: {e}")))?;
            Ok(StreamQueryResult::Size(meta.len()))
        }
        other => Err(VlcError::Unsupported(format!(
            "unsupported file access query: {}",
            other.query_id()
        ))),
    }
}

/// Outcome returned by an access module opener passed to [`vlc_access_new_mrl_with_opener`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessOpenStatus {
    /// Access module attached callbacks/state successfully.
    Opened,
    /// Redirect to a new MRL (`VLC_ACCESS_REDIRECT`).
    Redirect(String),
}

/// Opens a new read-only byte stream using a caller-supplied module opener callback,
/// supporting [`VLC_ACCESS_REDIRECT`] redirections and redirect loop detection.
pub fn vlc_access_new_mrl_with_opener<F>(
    obj: Option<&VlcObjectRef>,
    mrl: &str,
    mut opener: F,
) -> VlcResult<AccessStream>
where
    F: FnMut(&mut AccessStream) -> VlcResult<AccessOpenStatus>,
{
    let mut access = AccessStream::new();
    access.parent = obj.cloned();
    access.b_preparsing = obj.is_some_and(|o| o.preparsing);
    access.psz_url = Some(mrl.to_owned());

    let mut seen_urls: Vec<String> = Vec::new();

    for _ in 0..VLC_ACCESS_MAX_REDIR {
        let current_url = access
            .psz_url
            .clone()
            .ok_or_else(|| VlcError::InvalidArg("missing access URL".to_owned()))?;
        let parsed = parse_mrl(&current_url)?;
        access.psz_name = Some(parsed.scheme);
        access.psz_location = Some(parsed.location);
        access.psz_filepath = parsed.filepath;

        match opener(&mut access) {
            Ok(AccessOpenStatus::Opened) => {
                if access.pf_control.is_none() {
                    return Err(VlcError::Generic(
                        "opened access module must set pf_control".to_owned(),
                    ));
                }
                access.offset = 0;
                access.eof = false;
                return Ok(access);
            }
            Ok(AccessOpenStatus::Redirect(next_url)) => {
                seen_urls.push(current_url);
                if seen_urls.iter().any(|u| u == &next_url) {
                    return Err(VlcError::Generic(format!(
                        "access redirection loop detected at {next_url}"
                    )));
                }
                access.psz_url = Some(next_url);
                access.psz_name = None;
                access.psz_location = None;
                access.psz_filepath = None;
                access.p_sys = None;
                ACCESS_SET_CALLBACKS(&mut access, None, None, None, None);
            }
            Err(err) => {
                // Honour VLC_ACCESS_REDIRECT convention when opener updated psz_url and returned Timeout.
                if is_access_redirect_error(&err) {
                    if let Some(next_url) = access.psz_url.clone() {
                        if next_url != current_url {
                            seen_urls.push(current_url);
                            if seen_urls.iter().any(|u| u == &next_url) {
                                return Err(VlcError::Generic(format!(
                                    "access redirection loop detected at {next_url}"
                                )));
                            }
                            access.psz_name = None;
                            access.psz_location = None;
                            access.psz_filepath = None;
                            access.p_sys = None;
                            ACCESS_SET_CALLBACKS(&mut access, None, None, None, None);
                            continue;
                        }
                    }
                }
                return Err(err);
            }
        }
    }

    Err(VlcError::Generic(
        "too many access redirections".to_owned(),
    ))
}

/// Port of `vlc_access_NewMRL(vlc_object_t *obj, const char *mrl)`.
///
/// Opens a new read-only byte stream for `mrl` with initial `offset = 0`.
/// Built-in support opens `file://` MRLs directly as read-only [`AccessStream`]s.
pub fn vlc_access_NewMRL(obj: Option<&VlcObjectRef>, mrl: &str) -> VlcResult<AccessStream> {
    vlc_access_new_mrl_with_opener(obj, mrl, |access| {
        let scheme = access.psz_name.as_deref().unwrap_or_default();
        if scheme.eq_ignore_ascii_case("file") {
            let path = access
                .psz_filepath
                .as_deref()
                .ok_or_else(|| VlcError::InvalidArg("file MRL missing local path".to_owned()))?;
            let file = File::open(path)
                .map_err(|e| VlcError::Io(format!("unable to open '{path}': {e}")))?;
            access.set_sys(file);
            ACCESS_SET_CALLBACKS(
                access,
                Some(file_access_read),
                None,
                Some(file_access_control),
                Some(file_access_seek),
            );
            Ok(AccessOpenStatus::Opened)
        } else {
            Err(VlcError::NotFound(format!(
                "no built-in access module for scheme '{scheme}'"
            )))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn directory_control_helper_defaults_and_rejections() {
        let mut access = AccessStream::new();
        assert_eq!(
            access_vaDirectoryControlHelper(&mut access, StreamQuery::CanSeek),
            Ok(StreamQueryResult::Bool(false))
        );
        assert_eq!(
            access_vaDirectoryControlHelper(&mut access, StreamQuery::CanFastSeek),
            Ok(StreamQueryResult::Bool(false))
        );
        assert_eq!(
            access_vaDirectoryControlHelper(&mut access, StreamQuery::CanPause),
            Ok(StreamQueryResult::Bool(false))
        );
        assert_eq!(
            access_vaDirectoryControlHelper(&mut access, StreamQuery::CanControlPace),
            Ok(StreamQueryResult::Bool(false))
        );
        assert_eq!(
            access_vaDirectoryControlHelper(&mut access, StreamQuery::GetPtsDelay),
            Ok(StreamQueryResult::PtsDelay(0))
        );
        assert!(matches!(
            access_vaDirectoryControlHelper(&mut access, StreamQuery::GetSize),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn access_set_callbacks_clears_demux() {
        fn dummy_demux(_a: &mut AccessStream) -> VlcResult<i32> {
            Ok(1)
        }
        fn dummy_read(_a: &mut AccessStream, _buf: &mut [u8]) -> VlcResult<usize> {
            Ok(0)
        }

        let mut access = AccessStream::new();
        access.pf_demux = Some(dummy_demux);

        ACCESS_SET_CALLBACKS(
            &mut access,
            Some(dummy_read),
            None,
            Some(access_vaDirectoryControlHelper),
            None,
        );

        assert!(access.pf_read.is_some());
        assert!(access.pf_block.is_none());
        assert!(access.pf_control.is_some());
        assert!(access.pf_seek.is_none());
        assert!(access.pf_demux.is_none());
    }

    #[test]
    fn redirect_constants_and_loop_detection() {
        assert_eq!(VLC_ACCESS_REDIRECT, VLC_ETIMEOUT);
        assert!(is_access_redirect_code(VLC_ACCESS_REDIRECT));
        assert!(is_access_redirect_error(&vlc_access_redirect_error()));

        let res = vlc_access_new_mrl_with_opener(None, "http://example.org/a", |access| {
            let next = if access.psz_url.as_deref() == Some("http://example.org/a") {
                "http://example.org/b".to_owned()
            } else {
                "http://example.org/a".to_owned()
            };
            access.psz_url = Some(next);
            Err(vlc_access_redirect_error())
        });
        assert!(matches!(res, Err(VlcError::Generic(msg)) if msg.contains("loop")));
    }

    #[test]
    fn new_mrl_parses_and_rejects_invalid_mrls() {
        assert!(matches!(
            vlc_access_NewMRL(None, ""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_access_NewMRL(None, "no_scheme_here"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_access_NewMRL(None, "rtsp://example.com/stream"),
            Err(VlcError::NotFound(_))
        ));

        let parsed = parse_mrl("file:///C:/media/sample%20clip.ts").unwrap();
        assert_eq!(parsed.scheme, "file");
        assert_eq!(parsed.location, "/C:/media/sample%20clip.ts");
        assert_eq!(parsed.filepath.as_deref(), Some("C:/media/sample clip.ts"));
    }

    #[test]
    fn file_mrl_open_read_seek_and_size() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp_path = std::env::temp_dir().join(format!("vlc_access_h_test_{nanos}.bin"));
        {
            let mut f = File::create(&tmp_path).unwrap();
            f.write_all(b"MediaStrike-VLC-Access").unwrap();
        }

        let norm = tmp_path.to_string_lossy().replace('\\', "/");
        let mrl = if norm.starts_with('/') {
            format!("file://{norm}")
        } else {
            format!("file:///{norm}")
        };

        let parent = VlcObjectRef::new("test_input");
        let mut access = vlc_access_NewMRL(Some(&parent), &mrl).unwrap();
        assert_eq!(access.offset, 0);
        assert_eq!(
            access.control(StreamQuery::GetSize),
            Ok(StreamQueryResult::Size(22))
        );

        let mut buf = [0u8; 11];
        assert_eq!(access.read(&mut buf), Ok(11));
        assert_eq!(&buf, b"MediaStrike");
        assert_eq!(access.offset, 11);

        access.seek(12).unwrap();
        assert_eq!(access.offset, 12);
        let mut tail = [0u8; 10];
        assert_eq!(access.read(&mut tail), Ok(10));
        assert_eq!(&tail, b"VLC-Access");

        drop(access);
        let _ = std::fs::remove_file(&tmp_path);
    }
}
