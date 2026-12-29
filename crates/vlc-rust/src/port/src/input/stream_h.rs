//! Pure-Rust port of `videolan/vlc` `src/input/stream.h` (Input stream functions).
//!
//! Upstream provenance:
//! - File: `src/input/stream.h`
//! - Copyright (C) 1998-2008 VLC authors and VideoLAN
//! - Copyright (C) 2008 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of automatic stream filters chained by [`stream_filter_auto_new`],
/// matching upstream `stream_FilterAutoNew` (`i < 16`).
pub const STREAM_FILTER_MAX_DEPTH: usize = 16;

/// URI scheme prefix used by internal attachment access MRLs (`attachment://<name>`).
pub const ATTACHMENT_MRL_PREFIX: &str = "attachment://";

/// Lightweight descriptor for a parent VLC object (`vlc_object_t *`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObjectRef {
    pub object_type: String,
    pub name: Option<String>,
}

impl VlcObjectRef {
    pub fn new(object_type: impl Into<String>) -> Self {
        Self {
            object_type: object_type.into(),
            name: None,
        }
    }
}

/// Lightweight descriptor for an input item (`input_item_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItemRef {
    pub uri: String,
    pub name: Option<String>,
}

/// In-memory input attachment (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

impl InputAttachment {
    pub fn new(
        name: impl Into<String>,
        mime: impl Into<String>,
        description: impl Into<String>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            name: name.into(),
            mime: mime.into(),
            description: description.into(),
            data,
        }
    }
}

/// Lightweight context representing an `input_thread_t` with lookupable attachments.
#[derive(Debug, Clone, Default)]
pub struct InputThreadContext {
    pub item: Option<InputItemRef>,
    pub attachments: HashMap<String, Arc<InputAttachment>>,
}

impl InputThreadContext {
    pub fn new(item: Option<InputItemRef>) -> Self {
        Self {
            item,
            attachments: HashMap::new(),
        }
    }

    pub fn add_attachment(&mut self, attachment: Arc<InputAttachment>) {
        self.attachments.insert(attachment.name.clone(), attachment);
    }

    pub fn get_attachment(&self, name: &str) -> Option<Arc<InputAttachment>> {
        self.attachments.get(name).cloned()
    }
}

/// Lightweight descriptor for an elementary stream output (`es_out_t *`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsOutRef {
    pub id: u64,
}

/// Parsed MRL fragment metadata (`struct mrl_info` from `mrl_helpers.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MrlInfo {
    pub identifiers: Vec<String>,
    pub volumes: Vec<String>,
    pub extra: Option<String>,
}

impl MrlInfo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.identifiers.is_empty() && self.volumes.is_empty() && self.extra.is_none()
    }
}

/// Control queries corresponding to `stream_query_e` in `vlc_stream.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    GetContentType,
    GetMeta,
    SetPauseState(bool),
}

/// Typed control responses for [`StreamQuery`].
#[derive(Debug, Clone, PartialEq)]
pub enum StreamQueryResult {
    Bool(bool),
    Size(u64),
    Tick(VlcTick),
    Text(Option<String>),
    Meta(VlcMeta),
    Ack,
}

/// Safe Rust trait modeling `vlc_stream_operations` and legacy `stream_t` callbacks.
pub trait StreamOps: Send {
    /// Returns `true` if this stream supports byte-oriented reading (`pf_read` / `stream.read`).
    fn is_byte_stream(&self) -> bool {
        true
    }

    /// Reads up to `buf.len()` bytes into `buf`, returning bytes read (`0` on EOF).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Reads the next packet/frame block (`pf_block`), returning `None` on EOF.
    fn read_block(&mut self) -> VlcResult<Option<VlcFrame>> {
        let mut buf = vec![0u8; 4096];
        let n = self.read(&mut buf)?;
        if n == 0 {
            return Ok(None);
        }
        buf.truncate(n);
        Ok(Some(VlcFrame::new(buf)))
    }

    /// Seeks to absolute byte offset `offset` from the start of the stream.
    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let _ = offset;
        Err(VlcError::Unsupported("seek not supported".to_owned()))
    }

    /// Dispatches a control query (`pf_control` / `vlc_stream_operations`).
    fn control(&mut self, query: StreamQuery) -> VlcResult<StreamQueryResult> {
        match query {
            StreamQuery::CanSeek
            | StreamQuery::CanFastSeek
            | StreamQuery::CanPause
            | StreamQuery::CanControlPace => Ok(StreamQueryResult::Bool(false)),
            StreamQuery::GetPtsDelay => Ok(StreamQueryResult::Tick(0)),
            StreamQuery::GetSize => Err(VlcError::Unsupported("size unknown".to_owned())),
            StreamQuery::GetContentType => Ok(StreamQueryResult::Text(None)),
            StreamQuery::GetMeta => Ok(StreamQueryResult::Meta(VlcMeta::new())),
            StreamQuery::SetPauseState(_) => Err(VlcError::Unsupported("pause unsupported".to_owned())),
        }
    }

    /// Closes underlying resources prior to stream destruction (`ops->close`).
    fn close(&mut self) {}
}

/// Optional destruction callback invoked when a [`Stream`] is torn down (`void (*destroy)(stream_t *)`).
pub type StreamDestroyFn = Box<dyn FnOnce(&mut Stream) + Send>;

/// Pure-Rust representation of VLC's `stream_t` (`stream_priv_t` + `stream_t`).
pub struct Stream {
    pub parent: Option<VlcObjectRef>,
    pub type_name: String,
    pub name: Option<String>,
    pub url: Option<String>,
    pub location: Option<String>,
    pub filepath: Option<String>,
    pub preparsing: bool,
    pub input_item: Option<InputItemRef>,
    pub es_out: Option<EsOutRef>,
    /// Upstream stream when this [`Stream`] is a filter or extractor wrapper (`s->s`).
    pub source: Option<Box<Stream>>,
    pub ops: Option<Box<dyn StreamOps>>,
    offset: u64,
    eof: bool,
    private_data: Option<Box<dyn Any + Send>>,
    destroy: Option<StreamDestroyFn>,
}

impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stream")
            .field("type_name", &self.type_name)
            .field("name", &self.name)
            .field("url", &self.url)
            .field("location", &self.location)
            .field("filepath", &self.filepath)
            .field("preparsing", &self.preparsing)
            .field("offset", &self.offset)
            .field("eof", &self.eof)
            .field("has_source", &self.source.is_some())
            .field("has_ops", &self.ops.is_some())
            .field("has_private_data", &self.private_data.is_some())
            .finish()
    }
}

impl Stream {
    /// Returns the current logical read offset in bytes.
    pub fn tell(&self) -> u64 {
        self.offset
    }

    /// Returns `true` if the stream has reached end-of-stream.
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    /// Returns `true` if this stream implements byte-stream operations.
    pub fn is_byte_stream(&self) -> bool {
        self.ops.as_ref().is_some_and(|ops| ops.is_byte_stream())
    }

    /// Reads bytes from the stream into `buf`, updating the tracked byte offset and EOF state.
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let Some(ops) = self.ops.as_mut() else {
            return Err(VlcError::Unsupported("stream has no read operations".to_owned()));
        };
        let n = ops.read(buf)?;
        if n == 0 && !buf.is_empty() {
            self.eof = true;
        } else {
            self.offset = self.offset.saturating_add(n as u64);
            self.eof = false;
        }
        Ok(n)
    }

    /// Seeks to byte offset `offset` from the start of the stream.
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let Some(ops) = self.ops.as_mut() else {
            return Err(VlcError::Unsupported("stream has no seek operations".to_owned()));
        };
        ops.seek(offset)?;
        self.offset = offset;
        self.eof = false;
        Ok(())
    }

    /// Sends a control query to the underlying stream implementation.
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamQueryResult> {
        let Some(ops) = self.ops.as_mut() else {
            return Err(VlcError::Unsupported("stream has no control operations".to_owned()));
        };
        ops.control(query)
    }

    /// Queries the total stream size in bytes, if known.
    pub fn size(&mut self) -> VlcResult<u64> {
        match self.control(StreamQuery::GetSize)? {
            StreamQueryResult::Size(sz) => Ok(sz),
            _ => Err(VlcError::Generic("unexpected response to GetSize".to_owned())),
        }
    }

    /// Queries whether the stream supports seeking.
    pub fn can_seek(&mut self) -> bool {
        matches!(self.control(StreamQuery::CanSeek), Ok(StreamQueryResult::Bool(true)))
    }

    /// Queries whether the stream supports pausing.
    pub fn can_pause(&mut self) -> bool {
        matches!(self.control(StreamQuery::CanPause), Ok(StreamQueryResult::Bool(true)))
    }

    /// Queries whether the stream supports pace control.
    pub fn can_control_pace(&mut self) -> bool {
        matches!(
            self.control(StreamQuery::CanControlPace),
            Ok(StreamQueryResult::Bool(true))
        )
    }

    /// Queries the stream PTS delay in VLC ticks.
    pub fn pts_delay(&mut self) -> VlcTick {
        match self.control(StreamQuery::GetPtsDelay) {
            Ok(StreamQueryResult::Tick(t)) => t,
            _ => 0,
        }
    }

    /// Returns an immutable reference to typed private state if it matches `T`.
    pub fn private_ref<T: Any + Send>(&self) -> Option<&T> {
        self.private_data.as_deref()?.downcast_ref::<T>()
    }

    /// Returns a mutable reference to typed private state if it matches `T`.
    pub fn private_mut<T: Any + Send>(&mut self) -> Option<&mut T> {
        self.private_data.as_deref_mut()?.downcast_mut::<T>()
    }
}

/// Allocates and initializes a VLC stream object with custom private state and destructor.
///
/// Mirrors `vlc_stream_CustomNew(parent, destroy, extra_size, type_name)`.
pub fn vlc_stream_custom_new<T: Any + Send>(
    parent: Option<VlcObjectRef>,
    destroy: Option<StreamDestroyFn>,
    private_state: T,
    type_name: impl Into<String>,
) -> Stream {
    Stream {
        parent,
        type_name: type_name.into(),
        name: None,
        url: None,
        location: None,
        filepath: None,
        preparsing: false,
        input_item: None,
        es_out: None,
        source: None,
        ops: None,
        offset: 0,
        eof: false,
        private_data: Some(Box::new(private_state)),
        destroy,
    }
}

/// Returns an immutable reference to the stream's private payload (`vlc_stream_Private`).
pub fn vlc_stream_private(stream: &Stream) -> Option<&(dyn Any + Send)> {
    stream.private_data.as_deref()
}

/// Returns a mutable reference to the stream's private payload (`vlc_stream_Private`).
pub fn vlc_stream_private_mut(stream: &mut Stream) -> Option<&mut (dyn Any + Send)> {
    stream.private_data.as_deref_mut()
}

/// Releases a stream object and tears down its upstream chain (`stream_CommonDelete` / `vlc_stream_Delete`).
///
/// Invokes `ops.close()`, runs the custom `destroy` callback if present, clears private state,
/// and recursively deletes any upstream `source` stream.
pub fn stream_common_delete(mut stream: Stream) {
    if let Some(ops) = stream.ops.as_mut() {
        ops.close();
    }
    if let Some(destroy) = stream.destroy.take() {
        destroy(&mut stream);
    }
    stream.ops = None;
    stream.private_data = None;
    if let Some(upstream) = stream.source.take() {
        stream_common_delete(*upstream);
    }
}

/// Private state for an attachment-backed in-memory stream (`vlc_stream_attachment_private`).
#[derive(Debug)]
struct AttachmentStreamOps {
    attachment: Arc<InputAttachment>,
    pos: usize,
}

impl StreamOps for AttachmentStreamOps {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let data = &self.attachment.data;
        if self.pos >= data.len() {
            return Ok(0);
        }
        let avail = data.len() - self.pos;
        let to_copy = avail.min(buf.len());
        buf[..to_copy].copy_from_slice(&data[self.pos..self.pos + to_copy]);
        self.pos += to_copy;
        Ok(to_copy)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let target = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("attachment seek offset overflow".to_owned()))?;
        if target > self.attachment.data.len() {
            return Err(VlcError::InvalidArg(
                "seek offset past end of attachment".to_owned(),
            ));
        }
        self.pos = target;
        Ok(())
    }

    fn control(&mut self, query: StreamQuery) -> VlcResult<StreamQueryResult> {
        match query {
            StreamQuery::GetSize => Ok(StreamQueryResult::Size(self.attachment.data.len() as u64)),
            StreamQuery::CanSeek
            | StreamQuery::CanFastSeek
            | StreamQuery::CanPause
            | StreamQuery::CanControlPace => Ok(StreamQueryResult::Bool(true)),
            StreamQuery::GetPtsDelay => Ok(StreamQueryResult::Tick(0)),
            StreamQuery::GetContentType => {
                let mime = if self.attachment.mime.is_empty() {
                    None
                } else {
                    Some(self.attachment.mime.clone())
                };
                Ok(StreamQueryResult::Text(mime))
            }
            StreamQuery::GetMeta => Ok(StreamQueryResult::Meta(VlcMeta::new())),
            StreamQuery::SetPauseState(_) => Ok(StreamQueryResult::Ack),
        }
    }
}

/// Creates a readable, seekable byte [`Stream`] backed by an [`InputAttachment`].
///
/// Mirrors `vlc_stream_AttachmentNew(p_this, attachment)`.
pub fn vlc_stream_attachment_new(
    parent: Option<VlcObjectRef>,
    attachment: Arc<InputAttachment>,
) -> VlcResult<Stream> {
    let attachment_clone = Arc::clone(&attachment);
    let mut s = vlc_stream_custom_new(parent, None, Arc::clone(&attachment), "stream");
    s.name = Some("attachment".to_owned());
    s.ops = Some(Box::new(AttachmentStreamOps {
        attachment: attachment_clone,
        pos: 0,
    }));
    Ok(s)
}

/// Callback type for resolving non-attachment MRLs into access streams.
pub type AccessResolver<'a> =
    &'a mut dyn FnMut(Option<&VlcObjectRef>, Option<&InputThreadContext>, Option<&EsOutRef>, bool, &str) -> VlcResult<Stream>;

/// Creates a raw access [`Stream`] from a URL / MRL.
///
/// Mirrors `stream_AccessNew(parent, input, out, preparsing, mrl)`:
/// - Handles `attachment://<name>` MRLs directly using [`InputThreadContext::get_attachment`]
///   and [`vlc_stream_attachment_new`].
/// - Delegates all other MRLs to the supplied `resolver` (if provided).
pub fn stream_access_new(
    parent: Option<VlcObjectRef>,
    input: Option<&InputThreadContext>,
    es_out: Option<EsOutRef>,
    preparsing: bool,
    mrl: &str,
    resolver: Option<AccessResolver<'_>>,
) -> VlcResult<Stream> {
    if let Some(attachment_name) = mrl.strip_prefix(ATTACHMENT_MRL_PREFIX) {
        let ctx = input.ok_or_else(|| {
            VlcError::InvalidArg("attachment:// stream requires input context".to_owned())
        })?;
        let attachment = ctx.get_attachment(attachment_name).ok_or_else(|| {
            VlcError::NotFound(format!("attachment not found: {attachment_name}"))
        })?;
        let mut s = vlc_stream_attachment_new(parent, attachment)?;
        s.url = Some(mrl.to_owned());
        s.location = Some(attachment_name.to_owned());
        s.preparsing = preparsing;
        s.input_item = ctx.item.clone();
        s.es_out = es_out;
        return Ok(s);
    }

    let Some(resolve) = resolver else {
        return Err(VlcError::Unsupported(format!(
            "no access module available for MRL: {mrl}"
        )));
    };

    let mut s = resolve(parent.as_ref(), input, es_out.as_ref(), preparsing, mrl)?;
    if s.url.is_none() {
        s.url = Some(mrl.to_owned());
    }
    if s.location.is_none() {
        if let Some((_, loc)) = mrl.split_once("://") {
            s.location = Some(loc.to_owned());
        }
    }
    s.preparsing = preparsing;
    if s.input_item.is_none() {
        s.input_item = input.and_then(|ctx| ctx.item.clone());
    }
    if s.es_out.is_none() {
        s.es_out = es_out;
    }
    Ok(s)
}

/// Filter construction callback used by [`stream_filter_auto_new`] and [`stream_filter_chain_new`].
///
/// Mirrors `vlc_stream_FilterNew(source, filter_name)`:
/// - Returns `Ok(filtered_stream)` when a filter attaches and takes ownership of `source`.
/// - Returns `Err(source)` when no filter applies, returning ownership of the untouched `source`
///   so the caller never loses the stream!
pub type StreamFilterProbe<'a> = &'a mut dyn FnMut(Stream, Option<&str>) -> Result<Stream, Stream>;

/// Helper that validates a stream is a byte stream before wrapping it in a filter,
/// copying `input_item`, `url`, and `filepath` metadata just like `vlc_stream_FilterNew`.
pub fn wrap_stream_filter(
    source: Stream,
    filter_name: impl Into<String>,
    ops: Box<dyn StreamOps>,
) -> Result<Stream, Stream> {
    if !source.is_byte_stream() {
        return Err(source);
    }
    let parent = source.parent.clone();
    let input_item = source.input_item.clone();
    let url = source.url.clone();
    let filepath = source.filepath.clone();
    let name = filter_name.into();

    let mut wrapped = vlc_stream_custom_new(parent, None, (), "stream filter");
    wrapped.name = Some(name);
    wrapped.input_item = input_item;
    wrapped.url = url;
    wrapped.filepath = filepath;
    wrapped.source = Some(Box::new(source));
    wrapped.ops = Some(ops);
    Ok(wrapped)
}

/// Automatically probes and appends applicable stream filters downstream of `source`.
///
/// Mirrors `stream_FilterAutoNew(source)`:
/// - Transfers ownership of `source` into each matching filter up to [`STREAM_FILTER_MAX_DEPTH`] (`16`).
/// - If no filter matches, returns `source` unchanged.
/// - Always returns a valid [`Stream`] (never null).
pub fn stream_filter_auto_new<F>(mut source: Stream, mut probe: F) -> Stream
where
    F: FnMut(Stream, Option<&str>) -> Result<Stream, Stream>,
{
    for _ in 0..STREAM_FILTER_MAX_DEPTH {
        match probe(source, None) {
            Ok(filtered) => source = filtered,
            Err(unchanged) => {
                source = unchanged;
                break;
            }
        }
    }
    source
}

/// Builds an explicit colon-separated chain of stream filters upstream-first.
///
/// Mirrors `stream_FilterChainNew(source, list)`:
/// - Splits `list` on `':'` (skipping empty segments, matching `strtok_r(chain, ":")`).
/// - Probes each named filter in order; if a filter fails to attach, skips it and keeps
///   the current stream.
/// - If `list` is empty or all probes fail, returns `source` unchanged.
pub fn stream_filter_chain_new<F>(mut source: Stream, list: &str, mut probe: F) -> Stream
where
    F: FnMut(Stream, Option<&str>) -> Result<Stream, Stream>,
{
    for name in list.split(':').filter(|segment| !segment.is_empty()) {
        match probe(source, Some(name)) {
            Ok(filtered) => source = filtered,
            Err(unchanged) => source = unchanged,
        }
    }
    source
}

/// Attaches stream extractors for every identifier in [`MrlInfo::identifiers`].
///
/// Mirrors `stream_extractor_AttachParsed(stream_t **stream, const struct mrl_info *mrli)`:
/// - Iterates `mrli.identifiers` in order, invoking `attacher` with `mrli.volumes`.
/// - Stops immediately and returns `Err` on the first failed attachment.
/// - Preserves upstream's warning contract: `*stream` may already have been replaced
///   by earlier successful attachments even if a subsequent identifier fails, so the
///   caller remains responsible for cleaning up `*stream` via [`stream_common_delete`].
pub fn stream_extractor_attach_parsed<F>(
    stream: &mut Option<Stream>,
    mrli: &MrlInfo,
    mut attacher: F,
) -> VlcResult<()>
where
    F: FnMut(&mut Option<Stream>, &str, &[String]) -> VlcResult<()>,
{
    if stream.is_none() {
        return Err(VlcError::InvalidArg(
            "cannot attach stream extractors to empty stream".to_owned(),
        ));
    }

    for identifier in &mrli.identifiers {
        attacher(stream, identifier.as_str(), &mrli.volumes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Debug, Default, Clone)]
    struct StreamLifecycleLog {
        events: Arc<Mutex<Vec<String>>>,
    }

    impl StreamLifecycleLog {
        fn new() -> Self {
            Self::default()
        }

        fn push(&self, msg: impl Into<String>) {
            if let Ok(mut guard) = self.events.lock() {
                guard.push(msg.into());
            }
        }

        fn snapshot(&self) -> Vec<String> {
            self.events.lock().map(|g| g.clone()).unwrap_or_default()
        }
    }

    struct TestSliceOps {
        data: Vec<u8>,
        pos: usize,
    }

    impl StreamOps for TestSliceOps {
        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let n = (self.data.len() - self.pos).min(buf.len());
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }

        fn seek(&mut self, offset: u64) -> VlcResult<()> {
            let off = usize::try_from(offset)
                .map_err(|_| VlcError::InvalidArg("offset overflow".to_owned()))?;
            if off > self.data.len() {
                return Err(VlcError::InvalidArg("seek past EOF".to_owned()));
            }
            self.pos = off;
            Ok(())
        }
    }

    struct XorFilterOps {
        key: u8,
        upstream_bytes: Vec<u8>,
        pos: usize,
    }

    impl XorFilterOps {
        fn from_stream(mut source: Stream, key: u8) -> Result<(Stream, Box<dyn StreamOps>), Stream> {
            let mut buf = Vec::new();
            let mut chunk = [0u8; 64];
            loop {
                match source.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => buf.extend_from_slice(&chunk[..n]),
                    Err(_) => return Err(source),
                }
            }
            Ok((
                source,
                Box::new(Self {
                    key,
                    upstream_bytes: buf,
                    pos: 0,
                }),
            ))
        }
    }

    impl StreamOps for XorFilterOps {
        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            if self.pos >= self.upstream_bytes.len() {
                return Ok(0);
            }
            let n = (self.upstream_bytes.len() - self.pos).min(buf.len());
            for (dst, &src) in buf[..n]
                .iter_mut()
                .zip(&self.upstream_bytes[self.pos..self.pos + n])
            {
                *dst = src ^ self.key;
            }
            self.pos += n;
            Ok(n)
        }
    }

    #[test]
    fn custom_new_private_and_common_delete() {
        let log = StreamLifecycleLog::new();
        let log_destroy = log.clone();

        #[derive(Debug)]
        struct CustomState {
            counter: u32,
        }

        let mut s = vlc_stream_custom_new(
            Some(VlcObjectRef::new("input")),
            Some(Box::new(move |stream| {
                let count = stream.private_ref::<CustomState>().map_or(0, |st| st.counter);
                log_destroy.push(format!("destroy:{}:{count}", stream.type_name));
            })),
            CustomState { counter: 41 },
            "custom_access",
        );

        assert!(vlc_stream_private(&s).is_some());
        if let Some(st) = vlc_stream_private_mut(&mut s).and_then(|a| a.downcast_mut::<CustomState>()) {
            st.counter += 1;
        }
        assert_eq!(s.private_ref::<CustomState>().map(|st| st.counter), Some(42));

        stream_common_delete(s);
        assert_eq!(log.snapshot(), vec!["destroy:custom_access:42".to_owned()]);
    }

    #[test]
    fn attachment_stream_and_access_new() {
        let mut ctx = InputThreadContext::new(Some(InputItemRef {
            uri: "file:///movie.mkv".to_owned(),
            name: Some("movie.mkv".to_owned()),
        }));
        ctx.add_attachment(Arc::new(InputAttachment::new(
            "cover.png",
            "image/png",
            "Album art",
            b"PNGDATA123".to_vec(),
        )));

        let mut stream = stream_access_new(
            Some(VlcObjectRef::new("input")),
            Some(&ctx),
            Some(EsOutRef { id: 7 }),
            true,
            "attachment://cover.png",
            None,
        )
        .expect("attachment stream should open");

        assert_eq!(stream.name.as_deref(), Some("attachment"));
        assert_eq!(stream.location.as_deref(), Some("cover.png"));
        assert!(stream.preparsing);
        assert!(stream.can_seek());
        assert!(stream.can_pause());
        assert!(stream.can_control_pace());
        assert_eq!(stream.size().unwrap(), 10);
        assert_eq!(stream.pts_delay(), 0);

        let mut buf = [0u8; 3];
        assert_eq!(stream.read(&mut buf).unwrap(), 3);
        assert_eq!(&buf, b"PNG");
        assert_eq!(stream.tell(), 3);

        stream.seek(7).unwrap();
        assert_eq!(stream.read(&mut buf).unwrap(), 3);
        assert_eq!(&buf, b"123");
        assert_eq!(stream.read(&mut buf).unwrap(), 0);
        assert!(stream.is_eof());
    }

    #[test]
    fn filter_auto_new_caps_at_max_depth_and_handles_no_match() {
        let mut base = vlc_stream_custom_new(None, None, (), "access");
        base.ops = Some(Box::new(TestSliceOps {
            data: b"hello".to_vec(),
            pos: 0,
        }));

        // No filter matches -> returns unchanged source.
        let mut unchanged = stream_filter_auto_new(base, |src, _| Err(src));
        let mut out = [0u8; 5];
        assert_eq!(unchanged.read(&mut out).unwrap(), 5);
        assert_eq!(&out, b"hello");

        // Always matching filter stops at STREAM_FILTER_MAX_DEPTH (16).
        let mut base2 = vlc_stream_custom_new(None, None, (), "access");
        base2.ops = Some(Box::new(TestSliceOps {
            data: b"abc".to_vec(),
            pos: 0,
        }));
        let mut probes = 0usize;
        let filtered = stream_filter_auto_new(base2, |src, _| {
            probes += 1;
            let (src, ops) = XorFilterOps::from_stream(src, 0x01)?;
            wrap_stream_filter(src, "xor", ops)
        });
        assert_eq!(probes, STREAM_FILTER_MAX_DEPTH);
        stream_common_delete(filtered);
    }

    #[test]
    fn filter_chain_new_applies_ordered_filters_and_skips_failures() {
        let mut base = vlc_stream_custom_new(None, None, (), "access");
        base.url = Some("file:///test.bin".to_owned());
        base.ops = Some(Box::new(TestSliceOps {
            data: b"VLC!".to_vec(),
            pos: 0,
        }));

        let mut probed_names = Vec::new();
        let mut chained = stream_filter_chain_new(base, "xor_a::missing:xor_b", |src, name| {
            let filter_name = name.unwrap_or_default();
            probed_names.push(filter_name.to_owned());
            match filter_name {
                "xor_a" => {
                    let (src, ops) = XorFilterOps::from_stream(src, 0x0F)?;
                    wrap_stream_filter(src, "xor_a", ops)
                }
                "xor_b" => {
                    let (src, ops) = XorFilterOps::from_stream(src, 0x0F)?;
                    wrap_stream_filter(src, "xor_b", ops)
                }
                _ => Err(src),
            }
        });

        assert_eq!(probed_names, vec!["xor_a", "missing", "xor_b"]);
        // Applying XOR 0x0F twice restores the original bytes.
        let mut buf = [0u8; 4];
        assert_eq!(chained.read(&mut buf).unwrap(), 4);
        assert_eq!(&buf, b"VLC!");
        assert_eq!(chained.url.as_deref(), Some("file:///test.bin"));
    }

    #[test]
    fn extractor_attach_parsed_success_and_partial_failure() {
        let mut base = vlc_stream_custom_new(None, None, (), "access");
        base.ops = Some(Box::new(TestSliceOps {
            data: b"archive".to_vec(),
            pos: 0,
        }));

        let mut mrli = MrlInfo::new();
        mrli.identifiers = vec!["outer.zip".to_owned(), "inner.tar".to_owned()];
        mrli.volumes = vec!["part1.rar".to_owned()];

        let mut stream_opt = Some(base);
        let mut attached = Vec::new();
        stream_extractor_attach_parsed(&mut stream_opt, &mrli, |slot, id, vols| {
            attached.push((id.to_owned(), vols.to_vec()));
            let prev = slot.take().ok_or(VlcError::NoObj)?;
            let mut next = vlc_stream_custom_new(None, None, (), "stream_extractor");
            next.name = Some(id.to_owned());
            next.source = Some(Box::new(prev));
            *slot = Some(next);
            Ok(())
        })
        .expect("all extractors should attach");

        assert_eq!(
            attached,
            vec![
                ("outer.zip".to_owned(), vec!["part1.rar".to_owned()]),
                ("inner.tar".to_owned(), vec!["part1.rar".to_owned()]),
            ]
        );
        assert_eq!(
            stream_opt.as_ref().and_then(|s| s.name.as_deref()),
            Some("inner.tar")
        );

        // Partial attachment failure must preserve the partially-attached stream in `*stream_opt`
        // so the caller can still free it cleanly.
        let fail_mrli = MrlInfo {
            identifiers: vec!["ok_layer".to_owned(), "bad_layer".to_owned()],
            volumes: Vec::new(),
            extra: None,
        };
        let err = stream_extractor_attach_parsed(&mut stream_opt, &fail_mrli, |slot, id, _| {
            if id == "bad_layer" {
                return Err(VlcError::NotFound(id.to_owned()));
            }
            let prev = slot.take().ok_or(VlcError::NoObj)?;
            let mut next = vlc_stream_custom_new(None, None, (), "stream_extractor");
            next.name = Some(id.to_owned());
            next.source = Some(Box::new(prev));
            *slot = Some(next);
            Ok(())
        })
        .unwrap_err();

        assert_eq!(err, VlcError::NotFound("bad_layer".to_owned()));
        assert_eq!(
            stream_opt.as_ref().and_then(|s| s.name.as_deref()),
            Some("ok_layer")
        );
        if let Some(s) = stream_opt {
            stream_common_delete(s);
        }
    }
}
