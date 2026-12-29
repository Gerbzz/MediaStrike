//! Pure-Rust port of `videolan/vlc` `src/input/access.c`.
//!
//! Upstream source: `src/input/access.c` (Copyright (C) 1999-2008 VLC authors and VideoLAN,
//! Author: Laurent Aimar).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), matching upstream `videolan/vlc`.

use std::cmp::min;

use crate::prelude::*;

/// Maximum number of MRL redirections allowed by `access_New` (`MAX_REDIR`).
pub const MAX_REDIR: usize = 20;

/// URI scheme prefix for embedded input attachments (`"attachment://"`).
pub const ATTACHMENT_SCHEME_PREFIX: &str = "attachment://";

/// Default stream filter chain appended by `stream_AccessNew` (`"prefetch,cache"`).
pub const DEFAULT_ACCESS_FILTER_CHAIN: &[&str] = &["prefetch", "cache"];

/// Special redirection status code from `vlc_access.h` (`VLC_ACCESS_REDIRECT = VLC_ETIMEOUT`).
pub fn vlc_access_redirect_error() -> VlcError {
    VlcError::Timeout
}

/// Stream control query identifiers (`enum stream_query_e` from `include/vlc_stream.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum StreamQuery {
    CanSeek = 0,
    CanFastSeek = 1,
    CanPause = 2,
    CanControlPace = 3,
    CanDownload = 4,
    GetSize = 6,
    GetMtime = 7,
    GetPtsDelay = 0x101,
    GetTitleInfo = 0x102,
    GetTitle = 0x103,
    GetSeekpoint = 0x104,
    GetMeta = 0x105,
    GetContentType = 0x106,
    GetSignal = 0x107,
    GetTags = 0x108,
    GetType = 0x109,
    SetPauseState = 0x200,
    SetTitle = 0x201,
    SetSeekpoint = 0x202,
    SetRecordState = 0x203,
    SetPrivateIdState = 0x1000,
    SetPrivateIdCa = 0x1001,
    GetPrivateIdState = 0x1002,
}

/// Typed arguments passed to `AStreamControl` / `pf_control` (safe replacement for `va_list`).
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlArg<'a> {
    None,
    Bool(bool),
    Int(i32),
    PrivateIdState { id: i32, selected: bool },
    RecordState {
        enabled: bool,
        dir_path: Option<&'a str>,
        ext: Option<&'a str>,
    },
}

/// Typed response returned from `AStreamControl` / `access_vaDirectoryControlHelper`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlReply {
    Ack,
    Bool(bool),
    U32(u32),
    U64(u64),
    I32(i32),
    Tick(VlcTick),
    String(String),
    Signal { quality: f64, strength: f64 },
    Meta(VlcMeta),
}

/// Mirror of `struct vlc_access_private` in `src/input/access.c`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcAccessPrivate {
    pub module_name: Option<String>,
}

/// Mirror of `struct vlc_access_stream_private` in `src/input/access.c`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcAccessStreamPrivate {
    pub has_input: bool,
}

/// Input attachment descriptor returned by `input_GetAttachment`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: Option<String>,
    pub data: Vec<u8>,
}

/// Byte-rate statistics updated by `AStreamReadBlock` and `AStreamReadStream`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputStats {
    pub input_bitrate_bytes: u64,
    pub block_count: u64,
    pub stream_read_calls: u64,
}

impl InputStats {
    /// Mirrors `input_rate_Add(&stats->input_bitrate, bytes)`.
    pub fn add_input_bytes(&mut self, bytes: usize) {
        self.input_bitrate_bytes = self.input_bitrate_bytes.saturating_add(bytes as u64);
    }
}

/// Host context abstracting `input_thread_t` interactions used by `access.c`.
pub trait InputContext {
    /// Mirrors `input_GetAttachment(input, name)`.
    fn get_attachment(&self, name: &str) -> Option<InputAttachment>;

    /// Mirrors `input_GetItem(input)` metadata label if present.
    fn input_item_label(&self) -> Option<String> {
        None
    }

    /// Mirrors `vlc_killed()`.
    fn is_killed(&self) -> bool {
        false
    }

    /// Mirrors `input_rate_Add(&input_priv(input)->stats->input_bitrate, bytes)`.
    fn record_input_bytes(&mut self, _bytes: usize) {}
}

/// Parsed stream/access descriptor fields corresponding to `stream_t` in `access.c`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AccessDescriptor {
    pub name: Option<String>,
    pub url: String,
    pub location: String,
    pub filepath: Option<String>,
    pub preparsing: bool,
    pub input_item_label: Option<String>,
    pub has_es_out: bool,
}

/// Outcome of probing an access module via `module_need(access, "access", name, true)`.
pub enum AccessProbeOutcome {
    Opened {
        module_name: String,
        backend: Box<dyn AccessBackend>,
    },
    Redirect(String),
    Failed(VlcError),
}

/// Trait abstracting VLC's `module_need(..., "access", ...)` plugin loader.
pub trait AccessModuleLoader {
    fn open_access(&mut self, descriptor: &AccessDescriptor) -> AccessProbeOutcome;
}

/// Safe trait representing the underlying `stream_t` callbacks (`pf_read`, `pf_block`,
/// `pf_seek`, `pf_control`, and `ops`).
pub trait AccessBackend {
    /// True if the module uses `struct vlc_stream_operations` (`access->ops != NULL`).
    fn uses_ops_api(&self) -> bool {
        false
    }

    /// True if `access->pf_block != NULL`.
    fn has_block(&self) -> bool {
        false
    }

    /// True if `access->pf_read != NULL`.
    fn has_read(&self) -> bool {
        false
    }

    /// Mirrors `vlc_stream_Eof(access)`.
    fn is_eof(&self) -> bool;

    /// Mirrors `vlc_stream_ReadBlock(access)`.
    fn read_block(&mut self, _eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
        Err(VlcError::Unsupported(
            "block reading not supported by access backend".to_string(),
        ))
    }

    /// Mirrors `vlc_stream_ReadPartial(access, buf, len)`.
    fn read_partial(&mut self, _buf: &mut [u8]) -> VlcResult<usize> {
        Err(VlcError::Unsupported(
            "stream reading not supported by access backend".to_string(),
        ))
    }

    /// Mirrors `vlc_stream_Seek(access, offset)`.
    fn seek(&mut self, _offset: u64) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "seeking not supported by access backend".to_string(),
        ))
    }

    /// Mirrors `vlc_stream_vaControl(access, cmd, args)` / `pf_control`.
    fn control(
        &mut self,
        query: StreamQuery,
        _arg: StreamControlArg<'_>,
    ) -> VlcResult<StreamControlReply>;
}

/// In-memory byte backend created for `attachment://` MRLs (`vlc_stream_AttachmentNew`).
#[derive(Debug, Clone)]
struct AttachmentBackend {
    attachment: InputAttachment,
    offset: usize,
    eof: bool,
}

impl AttachmentBackend {
    fn new(attachment: InputAttachment) -> Self {
        Self {
            attachment,
            offset: 0,
            eof: false,
        }
    }
}

impl AccessBackend for AttachmentBackend {
    fn uses_ops_api(&self) -> bool {
        true
    }

    fn has_read(&self) -> bool {
        true
    }

    fn is_eof(&self) -> bool {
        self.eof
    }

    fn read_partial(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.offset >= self.attachment.data.len() {
            self.eof = true;
            return Ok(0);
        }
        let avail = self.attachment.data.len() - self.offset;
        let to_copy = min(avail, buf.len());
        buf[..to_copy].copy_from_slice(&self.attachment.data[self.offset..self.offset + to_copy]);
        self.offset += to_copy;
        if self.offset >= self.attachment.data.len() {
            self.eof = true;
        }
        Ok(to_copy)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let pos = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("attachment seek offset overflow".to_string()))?;
        if pos > self.attachment.data.len() {
            return Err(VlcError::InvalidArg(
                "attachment seek offset past end of data".to_string(),
            ));
        }
        self.offset = pos;
        self.eof = false;
        Ok(())
    }

    fn control(
        &mut self,
        query: StreamQuery,
        _arg: StreamControlArg<'_>,
    ) -> VlcResult<StreamControlReply> {
        match query {
            StreamQuery::CanSeek
            | StreamQuery::CanFastSeek
            | StreamQuery::CanPause
            | StreamQuery::CanControlPace => Ok(StreamControlReply::Bool(true)),
            StreamQuery::GetSize => Ok(StreamControlReply::U64(self.attachment.data.len() as u64)),
            StreamQuery::GetPtsDelay => Ok(StreamControlReply::Tick(0)),
            StreamQuery::GetContentType => match &self.attachment.mime {
                Some(mime) => Ok(StreamControlReply::String(mime.clone())),
                None => Err(VlcError::Generic("attachment has no MIME type".to_string())),
            },
            _ => Err(VlcError::Generic(format!(
                "unsupported attachment control query: {query:?}"
            ))),
        }
    }
}

/// Safe pure-Rust representation of `stream_t` created by `access_New` / `stream_AccessNew`.
pub struct AccessStream {
    pub descriptor: AccessDescriptor,
    pub private: VlcAccessPrivate,
    pub stream_private: VlcAccessStreamPrivate,
    pub is_attachment: bool,
    pub is_wrapped_stream: bool,
    pub filter_chain: Vec<String>,
    backend: Box<dyn AccessBackend>,
}

impl AccessStream {
    /// Returns whether the underlying access has reached end-of-stream.
    pub fn is_eof(&self) -> bool {
        self.backend.is_eof()
    }

    /// Reads the next block (`AStreamReadBlock` in `src/input/access.c`).
    pub fn read_block(
        &mut self,
        mut input: Option<&mut dyn InputContext>,
        eof: &mut bool,
    ) -> VlcResult<Option<VlcFrame>> {
        if self.backend.is_eof() {
            *eof = true;
            return Ok(None);
        }
        if input.as_deref().is_some_and(InputContext::is_killed) {
            return Ok(None);
        }

        let block = self.backend.read_block(eof)?;
        if let Some(ref frame) = block {
            if let Some(ctx) = input.as_deref_mut() {
                ctx.record_input_bytes(frame.data.len());
            }
        }
        Ok(block)
    }

    /// Reads partial stream bytes (`AStreamReadStream` in `src/input/access.c`).
    pub fn read_stream(
        &mut self,
        mut input: Option<&mut dyn InputContext>,
        buf: &mut [u8],
    ) -> VlcResult<usize> {
        if self.backend.is_eof() {
            return Ok(0);
        }
        if input.as_deref().is_some_and(InputContext::is_killed) {
            return Err(VlcError::Generic("input killed".to_string()));
        }

        let n = self.backend.read_partial(buf)?;
        if n > 0 {
            if let Some(ctx) = input.as_deref_mut() {
                ctx.record_input_bytes(n);
            }
        }
        Ok(n)
    }

    /// Seeks the stream (`AStreamSeek` in `src/input/access.c`).
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        self.backend.seek(offset)
    }

    /// Dispatches a control command (`AStreamControl` in `src/input/access.c`).
    pub fn control(
        &mut self,
        query: StreamQuery,
        arg: StreamControlArg<'_>,
    ) -> VlcResult<StreamControlReply> {
        self.backend.control(query, arg)
    }

    /// Mirrors `vlc_access_Destroy` / `AStreamDestroy`.
    pub fn destroy(self) {
        drop(self);
    }
}

/// Percent-decodes a URI path segment (`vlc_uri_decode`).
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Pure-Rust equivalent of `vlc_uri2path` (from `src/text/url.c`) used by `access_New`.
pub fn vlc_uri_to_path(url: &str) -> Option<String> {
    let scheme_sep = url.find("://")?;
    let prefix = &url[..scheme_sep];
    let schemelen = prefix.find('/').unwrap_or(scheme_sep);
    let scheme = &url[..schemelen];

    let after_sep = &url[scheme_sep + 3..];
    let end = after_sep.find(['?', '#']).unwrap_or(after_sep.len());
    let decoded = percent_decode(&after_sep[..end]);

    if scheme.eq_ignore_ascii_case("file") {
        if cfg!(windows) {
            if decoded.starts_with(' ') {
                return None;
            }
            let win_path = decoded.replace('/', "\\");
            if let Some(stripped) = win_path.strip_prefix('\\') {
                return Some(stripped.to_string());
            }
            if win_path.len() >= 10 && win_path[..10].eq_ignore_ascii_case("localhost\\") {
                return Some(win_path[10..].to_string());
            }
            if !win_path.is_empty() {
                return Some(format!("\\\\{win_path}"));
            }
            None
        } else {
            if decoded.starts_with('/') {
                return Some(decoded);
            }
            if decoded.len() >= 10 && decoded[..10].eq_ignore_ascii_case("localhost/") {
                return Some(decoded[9..].to_string());
            }
            None
        }
    } else if scheme.eq_ignore_ascii_case("fd") {
        let fd: i64 = decoded.parse().ok()?;
        if fd < 0 {
            return None;
        }
        if cfg!(windows) {
            if fd < 2 {
                Some("CON".to_string())
            } else {
                None
            }
        } else {
            match fd {
                0 => Some("/dev/stdin".to_string()),
                1 => Some("/dev/stdout".to_string()),
                2 => Some("/dev/stderr".to_string()),
                _ => Some(format!("/dev/fd/{fd}")),
            }
        }
    } else {
        None
    }
}

/// Opens an attachment stream (`accessNewAttachment` in `src/input/access.c`).
pub fn access_new_attachment(
    input: Option<&dyn InputContext>,
    mrl: &str,
) -> VlcResult<AccessStream> {
    let ctx = input.ok_or(VlcError::NoObj)?;
    let attachment_name = mrl
        .strip_prefix(ATTACHMENT_SCHEME_PREFIX)
        .ok_or_else(|| VlcError::InvalidArg("MRL does not start with attachment://".to_string()))?;

    let attachment = ctx
        .get_attachment(attachment_name)
        .ok_or_else(|| VlcError::NotFound(format!("attachment not found: {attachment_name}")))?;

    let descriptor = AccessDescriptor {
        name: None,
        url: mrl.to_string(),
        location: attachment_name.to_string(),
        filepath: None,
        preparsing: false,
        input_item_label: ctx.input_item_label(),
        has_es_out: false,
    };

    Ok(AccessStream {
        descriptor,
        private: VlcAccessPrivate::default(),
        stream_private: VlcAccessStreamPrivate { has_input: true },
        is_attachment: true,
        is_wrapped_stream: false,
        filter_chain: Vec::new(),
        backend: Box::new(AttachmentBackend::new(attachment)),
    })
}

/// Opens a raw access stream with MRL parsing and redirection loop detection
/// (`access_New` in `src/input/access.c`).
pub fn access_new(
    input: Option<&dyn InputContext>,
    has_es_out: bool,
    preparsing: bool,
    mrl: &str,
    loader: &mut dyn AccessModuleLoader,
) -> VlcResult<AccessStream> {
    if mrl.starts_with(ATTACHMENT_SCHEME_PREFIX) {
        return access_new_attachment(input, mrl);
    }

    let mut redirv: Vec<String> = Vec::with_capacity(MAX_REDIR);
    let mut current_url = mrl.to_string();
    let input_item_label = input.and_then(InputContext::input_item_label);

    while redirv.len() < MAX_REDIR {
        let Some(colon_idx) = current_url.find(':') else {
            return Err(VlcError::InvalidArg(format!(
                "missing scheme separator ':' in MRL: {current_url}"
            )));
        };

        let name = current_url[..colon_idx].to_string();
        let after_colon = &current_url[colon_idx + 1..];
        let location = after_colon
            .strip_prefix("//")
            .unwrap_or(after_colon)
            .to_string();

        let mut filepath = vlc_uri_to_path(&current_url);
        if filepath.is_none() {
            // Mirrors: asprintf(&file_url, "file://%s", access->psz_location)
            let file_url = format!("file://{location}");
            filepath = vlc_uri_to_path(&file_url);
        }

        let descriptor = AccessDescriptor {
            name: Some(name),
            url: current_url.clone(),
            location,
            filepath,
            preparsing,
            input_item_label: input_item_label.clone(),
            has_es_out,
        };

        match loader.open_access(&descriptor) {
            AccessProbeOutcome::Opened {
                module_name,
                backend,
            } => {
                return Ok(AccessStream {
                    descriptor,
                    private: VlcAccessPrivate {
                        module_name: Some(module_name),
                    },
                    stream_private: VlcAccessStreamPrivate {
                        has_input: input.is_some(),
                    },
                    is_attachment: false,
                    is_wrapped_stream: false,
                    filter_chain: Vec::new(),
                    backend,
                });
            }
            AccessProbeOutcome::Failed(err) => {
                return Err(err);
            }
            AccessProbeOutcome::Redirect(next_url) => {
                if next_url == current_url {
                    return Err(VlcError::Generic("redirection loop".to_string()));
                }
                redirv.push(current_url);
                if redirv.iter().any(|prev| prev == &next_url) {
                    return Err(VlcError::Generic("redirection loop".to_string()));
                }
                current_url = next_url;
            }
        }
    }

    Err(VlcError::Generic("too many redirections".to_string()))
}

/// Opens a new read-only byte stream for an MRL (`vlc_access_NewMRL` in `src/input/access.c`).
pub fn vlc_access_new_mrl(
    mrl: &str,
    loader: &mut dyn AccessModuleLoader,
) -> VlcResult<AccessStream> {
    access_new(None, false, false, mrl, loader)
}

/// Default `pf_control` helper for directory accesses
/// (`access_vaDirectoryControlHelper` in `src/input/access.c`).
pub fn access_va_directory_control_helper(query: StreamQuery) -> VlcResult<StreamControlReply> {
    match query {
        StreamQuery::CanSeek
        | StreamQuery::CanFastSeek
        | StreamQuery::CanPause
        | StreamQuery::CanControlPace => Ok(StreamControlReply::Bool(false)),
        StreamQuery::GetPtsDelay => Ok(StreamControlReply::Tick(0)),
        _ => Err(VlcError::Generic(format!(
            "unsupported directory stream control query: {query:?}"
        ))),
    }
}

/// Creates a stream from an MRL/URL, wrapping legacy `pf_block`/`pf_read` accesses with
/// `AStream*` adapters and the `"prefetch,cache"` filter chain (`stream_AccessNew` in `src/input/access.c`).
pub fn stream_access_new(
    input: Option<&dyn InputContext>,
    has_es_out: bool,
    preparsing: bool,
    url: &str,
    loader: &mut dyn AccessModuleLoader,
) -> VlcResult<AccessStream> {
    let mut access = access_new(input, has_es_out, preparsing, url, loader)?;

    if !access.backend.uses_ops_api() && (access.backend.has_block() || access.backend.has_read()) {
        access.is_wrapped_stream = true;
        access.stream_private = VlcAccessStreamPrivate {
            has_input: input.is_some(),
        };
        access.filter_chain = DEFAULT_ACCESS_FILTER_CHAIN
            .iter()
            .map(|&s| s.to_string())
            .collect();
    }

    Ok(access)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MockInputContext {
        attachments: HashMap<String, InputAttachment>,
        killed: bool,
        stats: InputStats,
    }

    impl MockInputContext {
        fn new() -> Self {
            Self {
                attachments: HashMap::new(),
                killed: false,
                stats: InputStats::default(),
            }
        }
    }

    impl InputContext for MockInputContext {
        fn get_attachment(&self, name: &str) -> Option<InputAttachment> {
            self.attachments.get(name).cloned()
        }

        fn input_item_label(&self) -> Option<String> {
            Some("test-item".to_string())
        }

        fn is_killed(&self) -> bool {
            self.killed
        }

        fn record_input_bytes(&mut self, bytes: usize) {
            self.stats.add_input_bytes(bytes);
        }
    }

    struct MockByteBackend {
        data: Vec<u8>,
        pos: usize,
        eof: bool,
        uses_ops: bool,
        can_read: bool,
        can_block: bool,
    }

    impl AccessBackend for MockByteBackend {
        fn uses_ops_api(&self) -> bool {
            self.uses_ops
        }

        fn has_block(&self) -> bool {
            self.can_block
        }

        fn has_read(&self) -> bool {
            self.can_read
        }

        fn is_eof(&self) -> bool {
            self.eof
        }

        fn read_block(&mut self, eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
            if self.pos >= self.data.len() {
                self.eof = true;
                *eof = true;
                return Ok(None);
            }
            let chunk = self.data[self.pos..].to_vec();
            self.pos = self.data.len();
            self.eof = true;
            *eof = true;
            Ok(Some(VlcFrame::new(chunk)))
        }

        fn read_partial(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            if self.pos >= self.data.len() {
                self.eof = true;
                return Ok(0);
            }
            let n = min(buf.len(), self.data.len() - self.pos);
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            if self.pos >= self.data.len() {
                self.eof = true;
            }
            Ok(n)
        }

        fn seek(&mut self, offset: u64) -> VlcResult<()> {
            let pos = offset as usize;
            if pos > self.data.len() {
                return Err(VlcError::InvalidArg("seek out of range".to_string()));
            }
            self.pos = pos;
            self.eof = false;
            Ok(())
        }

        fn control(
            &mut self,
            query: StreamQuery,
            _arg: StreamControlArg<'_>,
        ) -> VlcResult<StreamControlReply> {
            match query {
                StreamQuery::CanSeek => Ok(StreamControlReply::Bool(true)),
                StreamQuery::GetSize => Ok(StreamControlReply::U64(self.data.len() as u64)),
                StreamQuery::GetPtsDelay => Ok(StreamControlReply::Tick(vlc_tick_from_ms(300))),
                _ => access_va_directory_control_helper(query),
            }
        }
    }

    struct MockLoader {
        redirects: HashMap<String, String>,
        succeed_schemes: Vec<String>,
        uses_ops: bool,
        can_read: bool,
        can_block: bool,
        last_descriptor: Option<AccessDescriptor>,
    }

    impl MockLoader {
        fn new(succeed_schemes: &[&str]) -> Self {
            Self {
                redirects: HashMap::new(),
                succeed_schemes: succeed_schemes.iter().map(|s| (*s).to_string()).collect(),
                uses_ops: false,
                can_read: true,
                can_block: false,
                last_descriptor: None,
            }
        }
    }

    impl AccessModuleLoader for MockLoader {
        fn open_access(&mut self, descriptor: &AccessDescriptor) -> AccessProbeOutcome {
            self.last_descriptor = Some(descriptor.clone());
            if let Some(target) = self.redirects.get(&descriptor.url) {
                return AccessProbeOutcome::Redirect(target.clone());
            }
            if let Some(ref scheme) = descriptor.name {
                if self.succeed_schemes.iter().any(|s| s == scheme) {
                    return AccessProbeOutcome::Opened {
                        module_name: format!("mock_{scheme}"),
                        backend: Box::new(MockByteBackend {
                            data: b"VLC-ACCESS-DATA".to_vec(),
                            pos: 0,
                            eof: false,
                            uses_ops: self.uses_ops,
                            can_read: self.can_read,
                            can_block: self.can_block,
                        }),
                    };
                }
            }
            AccessProbeOutcome::Failed(VlcError::NotFound(descriptor.url.clone()))
        }
    }

    #[test]
    fn directory_control_helper_matches_vlc_defaults() {
        assert_eq!(
            access_va_directory_control_helper(StreamQuery::CanSeek),
            Ok(StreamControlReply::Bool(false))
        );
        assert_eq!(
            access_va_directory_control_helper(StreamQuery::CanFastSeek),
            Ok(StreamControlReply::Bool(false))
        );
        assert_eq!(
            access_va_directory_control_helper(StreamQuery::CanPause),
            Ok(StreamControlReply::Bool(false))
        );
        assert_eq!(
            access_va_directory_control_helper(StreamQuery::CanControlPace),
            Ok(StreamControlReply::Bool(false))
        );
        assert_eq!(
            access_va_directory_control_helper(StreamQuery::GetPtsDelay),
            Ok(StreamControlReply::Tick(0))
        );
        assert!(access_va_directory_control_helper(StreamQuery::GetSize).is_err());
    }

    #[test]
    fn access_new_parses_mrl_and_enforces_redirects() {
        let mut loader = MockLoader::new(&["https"]);
        loader.redirects.insert(
            "http://example.com/live".to_string(),
            "https://cdn.example.com/live%201".to_string(),
        );

        let stream = vlc_access_new_mrl("http://example.com/live", &mut loader)
            .expect("redirect should succeed");
        assert_eq!(stream.descriptor.name.as_deref(), Some("https"));
        assert_eq!(stream.descriptor.location, "cdn.example.com/live%201");
        assert!(vlc_uri_to_path("file:///media/clip%201.ts").is_some());

        // Loop detection: A -> B -> A
        loader.redirects.insert(
            "http://a.test/1".to_string(),
            "http://b.test/2".to_string(),
        );
        loader.redirects.insert(
            "http://b.test/2".to_string(),
            "http://a.test/1".to_string(),
        );
        let loop_err = vlc_access_new_mrl("http://a.test/1", &mut loader)
            .err()
            .expect("loop must fail");
        assert_eq!(loop_err, VlcError::Generic("redirection loop".to_string()));

        // Too many redirections (> MAX_REDIR = 20)
        for i in 0..=MAX_REDIR {
            loader.redirects.insert(
                format!("http://hop.test/{i}"),
                format!("http://hop.test/{}", i + 1),
            );
        }
        let max_err = vlc_access_new_mrl("http://hop.test/0", &mut loader)
            .err()
            .expect("exceeding MAX_REDIR must fail");
        assert_eq!(max_err, VlcError::Generic("too many redirections".to_string()));

        // Missing scheme colon fails
        let no_colon = vlc_access_new_mrl("invalid_mrl_without_colon", &mut loader)
            .err()
            .expect("missing colon must fail");
        assert!(matches!(no_colon, VlcError::InvalidArg(_)));
    }

    #[test]
    fn attachment_mrl_reads_and_seeks_cleanly() {
        let mut ctx = MockInputContext::new();
        ctx.attachments.insert(
            "cover.png".to_string(),
            InputAttachment {
                name: "cover.png".to_string(),
                mime: Some("image/png".to_string()),
                data: b"PNG_HEADER_BYTES".to_vec(),
            },
        );

        let mut loader = MockLoader::new(&[]);
        let mut stream = access_new(Some(&ctx), false, true, "attachment://cover.png", &mut loader)
            .expect("attachment stream should open");

        assert!(stream.is_attachment);
        assert_eq!(stream.descriptor.location, "cover.png");
        assert_eq!(
            stream.control(StreamQuery::GetSize, StreamControlArg::None),
            Ok(StreamControlReply::U64(16))
        );

        let mut buf = [0u8; 3];
        let n = stream.read_stream(Some(&mut ctx), &mut buf).expect("read");
        assert_eq!(n, 3);
        assert_eq!(&buf, b"PNG");
        assert_eq!(ctx.stats.input_bitrate_bytes, 3);

        stream.seek(4).expect("seek should reset position");
        let n2 = stream.read_stream(Some(&mut ctx), &mut buf).expect("read after seek");
        assert_eq!(n2, 3);
        assert_eq!(&buf, b"HEA");

        let missing_input = access_new(None, false, false, "attachment://cover.png", &mut loader);
        assert_eq!(missing_input.err(), Some(VlcError::NoObj));
    }

    #[test]
    fn stream_access_new_wraps_legacy_and_tracks_stats_and_kill() {
        let mut ctx = MockInputContext::new();
        let mut loader = MockLoader::new(&["file"]);

        let mut s = stream_access_new(Some(&ctx), true, false, "file:///media/clip.ts", &mut loader)
            .expect("stream_AccessNew should open file access");
        assert!(s.is_wrapped_stream);
        assert_eq!(s.filter_chain, vec!["prefetch", "cache"]);

        let mut buf = [0u8; 8];
        let n = s.read_stream(Some(&mut ctx), &mut buf).expect("read_stream");
        assert_eq!(n, 8);
        assert_eq!(&buf, b"VLC-ACCE");
        assert_eq!(ctx.stats.input_bitrate_bytes, 8);

        ctx.killed = true;
        assert!(s.read_stream(Some(&mut ctx), &mut buf).is_err());

        // Block-based legacy access also wraps and tracks stats via read_block
        let mut block_ctx = MockInputContext::new();
        let mut block_loader = MockLoader::new(&["file"]);
        block_loader.can_read = false;
        block_loader.can_block = true;
        let mut bs = stream_access_new(
            Some(&block_ctx),
            true,
            false,
            "file:///media/block.ts",
            &mut block_loader,
        )
        .expect("block access should open");
        assert!(bs.is_wrapped_stream);
        assert!(bs.descriptor.filepath.is_some());
        let mut eof = false;
        let frame = bs
            .read_block(Some(&mut block_ctx), &mut eof)
            .expect("read_block")
            .expect("expected frame");
        assert_eq!(frame.data, b"VLC-ACCESS-DATA");
        assert_eq!(block_ctx.stats.input_bitrate_bytes, 15);
        assert!(eof);

        // When ops API is used (ops != NULL), stream_AccessNew returns access directly without wrapping
        let mut ops_loader = MockLoader::new(&["file"]);
        ops_loader.uses_ops = true;
        let direct = stream_access_new(None, false, false, "file:///media/dir", &mut ops_loader)
            .expect("ops access opens directly");
        assert!(!direct.is_wrapped_stream);
        assert!(direct.filter_chain.is_empty());
    }
}
