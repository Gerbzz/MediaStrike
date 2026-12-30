//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/stream.c`.
//!
//! # Upstream Provenance
//! - Source file: `modules/lua/libs/stream.c` (~297 LOC)
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier, Pierre d'Herbemont
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   with core primitives aligned to `LGPL-2.1-or-later` / `GPL-2.0-or-later`.
//!
//! Provides the Lua `stream`, `memory_stream`, and `directory_stream` bindings,
//! metatable registration (`read`, `readline`, `addfilter`, `readdir`, `getsize`,
//! `seek`, and `__gc` / delete), stream filter stacking, and directory listing
//! via `InputItem` / `InputItemNode`.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Metatable name registered for Lua stream userdata (`"stream"`).
pub const STREAM_METATABLE: &str = "stream";

/// Trusted input-item option flag (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x2;

/// Upper bound on automatic filter chaining to prevent runaway filter loops.
pub const MAX_AUTO_FILTERS: usize = 64;

/// Error message pushed by `vlclua_stream_new_inner` when a stream fails to open.
pub const ERR_OPENING_STREAM: &str = "Error when opening stream";

/// Error message raised by `vlclua_stream_getsize` when `vlc_stream_GetSize` fails.
pub const ERR_GET_SIZE_FAILED: &str = "Failed to get stream size";

/// Error message raised by `vlclua_stream_seek` on negative offsets.
pub const ERR_NEGATIVE_SEEK: &str = "Invalid negative seek offset";

/// Methods exposed on the `"stream"` Lua metatable (`vlclua_stream_reg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LuaStreamMethod {
    Read,
    ReadLine,
    AddFilter,
    ReadDir,
    GetSize,
    Seek,
}

/// Top-level stream constructors registered by `luaopen_stream`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LuaStreamConstructor {
    Stream,
    MemoryStream,
    DirectoryStream,
}

/// Entry in a Lua `luaL_Reg`-style function table.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaRegEntry<T> {
    pub name: &'static str,
    pub handler: T,
}

/// Static method table mirroring `vlclua_stream_reg[]`.
pub const VLCLUA_STREAM_REG: &[LuaRegEntry<LuaStreamMethod>] = &[
    LuaRegEntry { name: "read", handler: LuaStreamMethod::Read },
    LuaRegEntry { name: "readline", handler: LuaStreamMethod::ReadLine },
    LuaRegEntry { name: "addfilter", handler: LuaStreamMethod::AddFilter },
    LuaRegEntry { name: "readdir", handler: LuaStreamMethod::ReadDir },
    LuaRegEntry { name: "getsize", handler: LuaStreamMethod::GetSize },
    LuaRegEntry { name: "seek", handler: LuaStreamMethod::Seek },
];

/// Static constructor table mirroring `luaopen_stream`.
pub const LUAOPEN_STREAM_REG: &[LuaRegEntry<LuaStreamConstructor>] = &[
    LuaRegEntry { name: "stream", handler: LuaStreamConstructor::Stream },
    LuaRegEntry { name: "memory_stream", handler: LuaStreamConstructor::MemoryStream },
    LuaRegEntry { name: "directory_stream", handler: LuaStreamConstructor::DirectoryStream },
];

/// Returns the `vlclua_stream_reg` method registration entries.
pub const fn vlclua_stream_reg() -> &'static [LuaRegEntry<LuaStreamMethod>] {
    VLCLUA_STREAM_REG
}

/// Registers stream constructors into a Lua-style module table (`luaopen_stream`).
pub fn luaopen_stream(table: &mut HashMap<String, LuaStreamConstructor>) {
    for entry in LUAOPEN_STREAM_REG {
        table.insert(entry.name.to_string(), entry.handler);
    }
}

/// Input item classification (`input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// Option attached to an `InputItem` (`input_item_AddOption`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputOption {
    pub option: String,
    pub flags: u32,
}

/// Lightweight representation of VLC's `input_item_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: Option<String>,
    pub meta: VlcMeta,
    pub options: Vec<InputOption>,
    pub duration: VlcTick,
    pub item_type: InputItemType,
}

impl InputItem {
    /// Creates a new input item (`input_item_New`).
    pub fn new(uri: impl Into<String>, name: Option<String>) -> Self {
        Self {
            uri: uri.into(),
            name,
            meta: VlcMeta::new(),
            options: Vec::new(),
            duration: VLC_TICK_INVALID,
            item_type: InputItemType::Unknown,
        }
    }

    /// Appends a stream/demux option (`input_item_AddOption`).
    pub fn add_option(&mut self, option: impl Into<String>, flags: u32) {
        self.options.push(InputOption {
            option: option.into(),
            flags,
        });
    }
}

/// Tree node collecting directory items (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a root node wrapping an `InputItem` (`input_item_node_Create`).
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child item as a leaf node (`input_item_node_AppendItem`).
    pub fn append_item(&mut self, item: InputItem) {
        self.children.push(Self::new(item));
    }

    /// Appends an existing child node (`input_item_node_AppendNode`).
    pub fn append_node(&mut self, node: InputItemNode) {
        self.children.push(node);
    }

    /// Returns the direct child items in insertion order.
    pub fn child_items(&self) -> Vec<&InputItem> {
        self.children.iter().map(|c| &c.item).collect()
    }
}

/// Trait abstracting a VLC `stream_t` backend.
pub trait StreamBackend: fmt::Debug {
    /// Returns the stream's source URL/MRL (`psz_url`), if any.
    fn url(&self) -> Option<&str> {
        None
    }

    /// Reads up to `buf.len()` bytes (`vlc_stream_Read`). Returns `0` on EOF.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Reads the next line without trailing `\n` or `\r\n` (`vlc_stream_ReadLine`).
    /// Returns `Ok(None)` when at EOF with zero bytes read.
    fn read_line(&mut self) -> VlcResult<Option<String>> {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            match self.read(&mut byte)? {
                0 => {
                    if line.is_empty() {
                        return Ok(None);
                    }
                    break;
                }
                _ => {
                    if byte[0] == b'\n' {
                        if line.last() == Some(&b'\r') {
                            line.pop();
                        }
                        break;
                    }
                    line.push(byte[0]);
                }
            }
        }
        Ok(Some(String::from_utf8_lossy(&line).into_owned()))
    }

    /// Returns the total stream size in bytes if known (`vlc_stream_GetSize`).
    fn get_size(&self) -> VlcResult<u64>;

    /// Seeks to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Returns `true` if `pf_readdir` is supported by this stream.
    fn supports_readdir(&self) -> bool {
        false
    }

    /// Populates `node` with directory children (`vlc_stream_ReadDir`).
    fn read_dir(&mut self, _node: &mut InputItemNode) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "stream does not support directory reading".into(),
        ))
    }
}

/// Host environment callbacks used by `stream.c` (`vlc_stream_NewMRL`,
/// `vlc_stream_NewURL`, `vlc_stream_directory_Attach`, `vlc_stream_FilterNew`).
pub trait StreamHost {
    /// Opens a stream from an MRL (`vlc_stream_NewMRL`).
    fn new_mrl(&mut self, url: &str) -> Option<Box<dyn StreamBackend>>;

    /// Opens a raw stream from a URL (`vlc_stream_NewURL`).
    fn new_url(&mut self, url: &str) -> Option<Box<dyn StreamBackend>>;

    /// Attaches a directory extractor/filter to `stream` (`vlc_stream_directory_Attach`).
    /// On failure, returns `Err(original_stream)` so the caller can delete it.
    fn directory_attach(
        &mut self,
        stream: Box<dyn StreamBackend>,
    ) -> Result<Box<dyn StreamBackend>, Box<dyn StreamBackend>>;

    /// Attaches a named filter (`Some(name)`) or next automatic filter (`None`)
    /// (`vlc_stream_FilterNew`). Returns `Err(original_stream)` when no filter applies.
    fn filter_new(
        &mut self,
        stream: Box<dyn StreamBackend>,
        filter_name: Option<&str>,
    ) -> Result<Box<dyn StreamBackend>, Box<dyn StreamBackend>>;
}

/// In-memory byte stream (`vlc_stream_MemoryNew`).
#[derive(Debug, Clone)]
pub struct MemoryStream {
    url: Option<String>,
    data: Vec<u8>,
    pos: usize,
}

impl MemoryStream {
    /// Creates a new memory stream owning a copy of `data`.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            url: None,
            data,
            pos: 0,
        }
    }

    /// Creates a new memory stream with an associated URL/MRL.
    pub fn with_url(url: impl Into<String>, data: Vec<u8>) -> Self {
        Self {
            url: Some(url.into()),
            data,
            pos: 0,
        }
    }

    /// Current byte offset within the memory buffer.
    pub fn position(&self) -> usize {
        self.pos
    }
}

impl StreamBackend for MemoryStream {
    fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.pos >= self.data.len() || buf.is_empty() {
            return Ok(0);
        }
        let avail = self.data.len() - self.pos;
        let to_copy = avail.min(buf.len());
        buf[..to_copy].copy_from_slice(&self.data[self.pos..self.pos + to_copy]);
        self.pos += to_copy;
        Ok(to_copy)
    }

    fn read_line(&mut self) -> VlcResult<Option<String>> {
        if self.pos >= self.data.len() {
            return Ok(None);
        }
        let rest = &self.data[self.pos..];
        let (line_bytes, advance) = match rest.iter().position(|&b| b == b'\n') {
            Some(nl_idx) => {
                let slice = if nl_idx > 0 && rest[nl_idx - 1] == b'\r' {
                    &rest[..nl_idx - 1]
                } else {
                    &rest[..nl_idx]
                };
                (slice, nl_idx + 1)
            }
            None => (rest, rest.len()),
        };
        self.pos += advance;
        Ok(Some(String::from_utf8_lossy(line_bytes).into_owned()))
    }

    fn get_size(&self) -> VlcResult<u64> {
        Ok(self.data.len() as u64)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let len = self.data.len() as u64;
        if offset > len {
            return Err(VlcError::InvalidArg(format!(
                "seek offset {offset} exceeds memory stream size {len}"
            )));
        }
        self.pos = offset as usize;
        Ok(())
    }
}

/// Directory stream backend supporting `pf_readdir` and option filtering.
#[derive(Debug, Clone)]
pub struct DirectoryStream {
    url: String,
    entries: Vec<InputItem>,
    fail_readdir: bool,
}

impl DirectoryStream {
    /// Creates a directory stream for `url` yielding `entries`.
    pub fn new(url: impl Into<String>, entries: Vec<InputItem>) -> Self {
        Self {
            url: url.into(),
            entries,
            fail_readdir: false,
        }
    }

    /// Configures whether `read_dir` returns an error (useful for testing failure paths).
    pub fn with_fail_readdir(mut self, fail: bool) -> Self {
        self.fail_readdir = fail;
        self
    }

    fn parse_readdir_filters(node: &InputItemNode) -> (Vec<String>, bool) {
        let mut ignored_exts = Vec::new();
        let mut show_hidden = false;

        for opt in &node.item.options {
            if opt.option == "show-hiddenfiles" {
                show_hidden = true;
            } else if let Some(val) = opt
                .option
                .strip_prefix(":ignore-filetype=\"")
                .and_then(|s| s.strip_suffix('"'))
            {
                for ext in val.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    ignored_exts.push(ext.trim_start_matches('.').to_ascii_lowercase());
                }
            }
        }

        (ignored_exts, show_hidden)
    }

    fn is_hidden(item: &InputItem) -> bool {
        let label = item
            .name
            .as_deref()
            .unwrap_or_else(|| item.uri.rsplit('/').next().unwrap_or(&item.uri));
        label.starts_with('.')
    }

    fn is_ignored_ext(item: &InputItem, ignored_exts: &[String]) -> bool {
        if ignored_exts.is_empty() {
            return false;
        }
        let target = item.name.as_deref().unwrap_or(&item.uri);
        let Some(ext) = target.rsplit('.').next() else {
            return false;
        };
        if !target.contains('.') {
            return false;
        }
        let lower = ext.to_ascii_lowercase();
        ignored_exts.iter().any(|ignored| ignored == &lower)
    }
}

impl StreamBackend for DirectoryStream {
    fn url(&self) -> Option<&str> {
        Some(&self.url)
    }

    fn read(&mut self, _buf: &mut [u8]) -> VlcResult<usize> {
        Ok(0)
    }

    fn get_size(&self) -> VlcResult<u64> {
        Err(VlcError::Unsupported(
            "directory stream has no byte size".into(),
        ))
    }

    fn seek(&mut self, _offset: u64) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "directory stream is not seekable".into(),
        ))
    }

    fn supports_readdir(&self) -> bool {
        true
    }

    fn read_dir(&mut self, node: &mut InputItemNode) -> VlcResult<()> {
        if self.fail_readdir {
            return Err(VlcError::Io("directory read failed".into()));
        }
        let (ignored_exts, show_hidden) = Self::parse_readdir_filters(node);
        for entry in &self.entries {
            if !show_hidden && Self::is_hidden(entry) {
                continue;
            }
            if Self::is_ignored_ext(entry, &ignored_exts) {
                continue;
            }
            node.append_item(entry.clone());
        }
        Ok(())
    }
}

/// Lua stream handle (`stream_t *` userdata with `"stream"` metatable).
#[derive(Debug)]
pub struct LuaStream {
    inner: Option<Box<dyn StreamBackend>>,
    metatable: &'static str,
    debug_messages: Vec<String>,
}

impl LuaStream {
    /// Returns the Lua metatable name associated with this userdata (`"stream"`).
    pub fn metatable(&self) -> &'static str {
        self.metatable
    }

    /// Returns `true` if the underlying stream is still open.
    pub fn is_open(&self) -> bool {
        self.inner.is_some()
    }

    /// Returns recorded `msg_Dbg` diagnostics emitted on this stream handle.
    pub fn debug_messages(&self) -> &[String] {
        &self.debug_messages
    }

    /// Provides read-only access to the underlying stream backend.
    pub fn backend(&self) -> Option<&dyn StreamBackend> {
        self.inner.as_deref()
    }

    /// Reads up to `n` bytes (`vlclua_stream_read`).
    ///
    /// Returns `Ok(None)` when `n == 0` or at EOF (`i_read <= 0` pushes `nil` in Lua).
    pub fn read(&mut self, n: i64) -> VlcResult<Option<Vec<u8>>> {
        if n < 0 {
            return Err(VlcError::InvalidArg(
                "stream read length cannot be negative".into(),
            ));
        }
        let stream = self
            .inner
            .as_mut()
            .ok_or_else(|| VlcError::Generic("stream has been deleted".into()))?;

        let count = usize::try_from(n).map_err(|_| VlcError::NoMem)?;
        if count == 0 {
            return Ok(None);
        }

        let mut buf = vec![0u8; count];
        let i_read = stream.read(&mut buf)?;
        if i_read > 0 {
            buf.truncate(i_read);
            Ok(Some(buf))
        } else {
            Ok(None)
        }
    }

    /// Reads one line from the stream (`vlclua_stream_readline`).
    pub fn readline(&mut self) -> VlcResult<Option<String>> {
        let stream = self
            .inner
            .as_mut()
            .ok_or_else(|| VlcError::Generic("stream has been deleted".into()))?;
        stream.read_line()
    }

    /// Attaches either all automatic stream filters (`None` or `Some("")`)
    /// or a named filter (`Some(name)`) (`vlclua_stream_add_filter`).
    pub fn add_filter(
        &mut self,
        host: &mut dyn StreamHost,
        filter: Option<&str>,
    ) -> VlcResult<()> {
        let current = self
            .inner
            .take()
            .ok_or_else(|| VlcError::Generic("stream has been deleted".into()))?;

        let psz_filter = filter.filter(|s| !s.is_empty());
        match psz_filter {
            None => {
                self.debug_messages
                    .push("adding all automatic stream filters".to_string());
                let mut stream = current;
                for _ in 0..MAX_AUTO_FILTERS {
                    match host.filter_new(stream, None) {
                        Ok(filtered) => {
                            self.debug_messages
                                .push("inserted an automatic stream filter".to_string());
                            stream = filtered;
                        }
                        Err(unchanged) => {
                            stream = unchanged;
                            break;
                        }
                    }
                }
                self.inner = Some(stream);
                self.metatable = STREAM_METATABLE;
            }
            Some(name) => match host.filter_new(current, Some(name)) {
                Ok(filtered) => {
                    self.inner = Some(filtered);
                    self.metatable = STREAM_METATABLE;
                }
                Err(unchanged) => {
                    self.debug_messages.push(format!(
                        "Unable to open requested stream filter '{name}'"
                    ));
                    self.inner = Some(unchanged);
                }
            },
        }
        Ok(())
    }

    /// Reads directory entries from a directory stream (`vlclua_stream_readdir`).
    ///
    /// Returns 1-based `(index, InputItem)` pairs matching the Lua table returned
    /// by `vlclua_stream_readdir`.
    pub fn readdir(
        &mut self,
        filter: Option<&str>,
        show_hidden: bool,
    ) -> VlcResult<Vec<(usize, InputItem)>> {
        let stream = self
            .inner
            .as_mut()
            .ok_or_else(|| VlcError::Generic("stream has been deleted".into()))?;

        if !stream.supports_readdir() {
            return Err(VlcError::Unsupported(
                "stream does not implement pf_readdir".into(),
            ));
        }

        let url = stream.url().unwrap_or_default().to_string();
        let mut input = InputItem::new(url, None);
        if let Some(f) = filter {
            input.add_option(
                format!(":ignore-filetype=\"{f}\""),
                VLC_INPUT_OPTION_TRUSTED,
            );
        } else {
            input.add_option("ignore-filetypes=\"\"", VLC_INPUT_OPTION_TRUSTED);
        }
        if show_hidden {
            input.add_option("show-hiddenfiles", VLC_INPUT_OPTION_TRUSTED);
        }

        let mut node = InputItemNode::new(input);
        stream.read_dir(&mut node)?;

        let result = node
            .children
            .into_iter()
            .enumerate()
            .map(|(i, child)| (i + 1, child.item))
            .collect();
        Ok(result)
    }

    /// Queries the byte size of the stream (`vlclua_stream_getsize`).
    pub fn getsize(&self) -> VlcResult<u64> {
        let stream = self
            .inner
            .as_ref()
            .ok_or_else(|| VlcError::Generic("stream has been deleted".into()))?;
        stream
            .get_size()
            .map_err(|_| VlcError::Generic(ERR_GET_SIZE_FAILED.into()))
    }

    /// Seeks to `offset` (`vlclua_stream_seek`).
    ///
    /// Negative offsets return an error (`ERR_NEGATIVE_SEEK`). Non-negative
    /// offsets return `Ok(true)` if `vlc_stream_Seek` succeeds or `Ok(false)`
    /// if the underlying seek fails.
    pub fn seek(&mut self, offset: i64) -> VlcResult<bool> {
        if offset < 0 {
            return Err(VlcError::InvalidArg(ERR_NEGATIVE_SEEK.into()));
        }
        let stream = self
            .inner
            .as_mut()
            .ok_or_else(|| VlcError::Generic("stream has been deleted".into()))?;
        Ok(stream.seek(offset as u64).is_ok())
    }

    /// Deletes and releases the underlying stream (`vlclua_stream_delete`).
    pub fn delete(&mut self) {
        self.inner = None;
    }
}

/// Wraps an opened `StreamBackend` in a `LuaStream` (`vlclua_stream_new_inner`).
pub fn vlclua_stream_new_inner(
    stream: Option<Box<dyn StreamBackend>>,
) -> VlcResult<LuaStream> {
    match stream {
        Some(inner) => Ok(LuaStream {
            inner: Some(inner),
            metatable: STREAM_METATABLE,
            debug_messages: Vec::new(),
        }),
        None => Err(VlcError::Io(ERR_OPENING_STREAM.into())),
    }
}

/// Opens a stream from an MRL via `host` (`vlclua_stream_new`).
pub fn vlclua_stream_new(host: &mut dyn StreamHost, url: &str) -> VlcResult<LuaStream> {
    let stream = host.new_mrl(url);
    vlclua_stream_new_inner(stream)
}

/// Opens a stream backed by an in-memory buffer (`vlclua_memory_stream_new`).
pub fn vlclua_memory_stream_new(content: impl AsRef<[u8]>) -> VlcResult<LuaStream> {
    let stream: Box<dyn StreamBackend> = Box::new(MemoryStream::new(content.as_ref().to_vec()));
    vlclua_stream_new_inner(Some(stream))
}

/// Opens a directory stream for `url` via `host` (`vlclua_directory_stream_new`).
pub fn vlclua_directory_stream_new(
    host: &mut dyn StreamHost,
    url: &str,
) -> VlcResult<LuaStream> {
    let stream = host
        .new_url(url)
        .ok_or_else(|| VlcError::Io(ERR_OPENING_STREAM.into()))?;
    match host.directory_attach(stream) {
        Ok(attached) => vlclua_stream_new_inner(Some(attached)),
        Err(original) => {
            // Mirrors `vlc_stream_Delete(p_stream)` on attach failure.
            drop(original);
            Err(VlcError::Generic(
                "failed to attach directory stream extractor".into(),
            ))
        }
    }
}

/// Free-function wrapper for `LuaStream::read` (`vlclua_stream_read`).
pub fn vlclua_stream_read(stream: &mut LuaStream, n: i64) -> VlcResult<Option<Vec<u8>>> {
    stream.read(n)
}

/// Free-function wrapper for `LuaStream::readline` (`vlclua_stream_readline`).
pub fn vlclua_stream_readline(stream: &mut LuaStream) -> VlcResult<Option<String>> {
    stream.readline()
}

/// Free-function wrapper for `LuaStream::add_filter` (`vlclua_stream_add_filter`).
pub fn vlclua_stream_add_filter(
    stream: &mut LuaStream,
    host: &mut dyn StreamHost,
    filter: Option<&str>,
) -> VlcResult<()> {
    stream.add_filter(host, filter)
}

/// Free-function wrapper for `LuaStream::readdir` (`vlclua_stream_readdir`).
pub fn vlclua_stream_readdir(
    stream: &mut LuaStream,
    filter: Option<&str>,
    show_hidden: bool,
) -> VlcResult<Vec<(usize, InputItem)>> {
    stream.readdir(filter, show_hidden)
}

/// Free-function wrapper for `LuaStream::getsize` (`vlclua_stream_getsize`).
pub fn vlclua_stream_getsize(stream: &LuaStream) -> VlcResult<u64> {
    stream.getsize()
}

/// Free-function wrapper for `LuaStream::seek` (`vlclua_stream_seek`).
pub fn vlclua_stream_seek(stream: &mut LuaStream, offset: i64) -> VlcResult<bool> {
    stream.seek(offset)
}

/// Free-function wrapper for `LuaStream::delete` (`vlclua_stream_delete`).
pub fn vlclua_stream_delete(stream: &mut LuaStream) {
    stream.delete();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockHost {
        mrl_streams: HashMap<String, Vec<u8>>,
        dir_entries: HashMap<String, Vec<InputItem>>,
        attach_should_fail: bool,
        auto_filters: VecDeque<String>,
        named_filters: HashMap<String, Box<dyn Fn(Box<dyn StreamBackend>) -> Box<dyn StreamBackend>>>,
    }

    impl MockHost {
        fn new() -> Self {
            Self {
                mrl_streams: HashMap::new(),
                dir_entries: HashMap::new(),
                attach_should_fail: false,
                auto_filters: VecDeque::new(),
                named_filters: HashMap::new(),
            }
        }
    }

    #[derive(Debug)]
    struct UppercaseFilter {
        inner: Box<dyn StreamBackend>,
    }

    impl StreamBackend for UppercaseFilter {
        fn url(&self) -> Option<&str> {
            self.inner.url()
        }

        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            let n = self.inner.read(buf)?;
            for b in &mut buf[..n] {
                b.make_ascii_uppercase();
            }
            Ok(n)
        }

        fn get_size(&self) -> VlcResult<u64> {
            self.inner.get_size()
        }

        fn seek(&mut self, offset: u64) -> VlcResult<()> {
            self.inner.seek(offset)
        }
    }

    impl StreamHost for MockHost {
        fn new_mrl(&mut self, url: &str) -> Option<Box<dyn StreamBackend>> {
            self.mrl_streams
                .get(url)
                .map(|bytes| Box::new(MemoryStream::with_url(url, bytes.clone())) as Box<dyn StreamBackend>)
        }

        fn new_url(&mut self, url: &str) -> Option<Box<dyn StreamBackend>> {
            if self.dir_entries.contains_key(url) {
                Some(Box::new(MemoryStream::with_url(url, Vec::new())))
            } else {
                None
            }
        }

        fn directory_attach(
            &mut self,
            stream: Box<dyn StreamBackend>,
        ) -> Result<Box<dyn StreamBackend>, Box<dyn StreamBackend>> {
            if self.attach_should_fail {
                return Err(stream);
            }
            let url = stream.url().unwrap_or_default().to_string();
            match self.dir_entries.get(&url) {
                Some(entries) => Ok(Box::new(DirectoryStream::new(url, entries.clone()))),
                None => Err(stream),
            }
        }

        fn filter_new(
            &mut self,
            stream: Box<dyn StreamBackend>,
            filter_name: Option<&str>,
        ) -> Result<Box<dyn StreamBackend>, Box<dyn StreamBackend>> {
            match filter_name {
                None => {
                    if let Some(name) = self.auto_filters.pop_front() {
                        if name == "uppercase" {
                            return Ok(Box::new(UppercaseFilter { inner: stream }));
                        }
                    }
                    Err(stream)
                }
                Some(name) => {
                    if let Some(factory) = self.named_filters.get(name) {
                        Ok(factory(stream))
                    } else {
                        Err(stream)
                    }
                }
            }
        }
    }

    #[test]
    fn memory_stream_read_readline_getsize_seek_and_delete() {
        let mut s = vlclua_memory_stream_new("first\r\nsecond\nlast").unwrap();
        assert_eq!(s.metatable(), STREAM_METATABLE);
        assert!(s.is_open());
        assert_eq!(vlclua_stream_getsize(&s).unwrap(), 18);

        assert_eq!(vlclua_stream_readline(&mut s).unwrap().as_deref(), Some("first"));
        assert_eq!(vlclua_stream_readline(&mut s).unwrap().as_deref(), Some("second"));
        assert_eq!(vlclua_stream_read(&mut s, 4).unwrap(), Some(b"last".to_vec()));
        assert_eq!(vlclua_stream_read(&mut s, 4).unwrap(), None);
        assert_eq!(vlclua_stream_readline(&mut s).unwrap(), None);

        // Seek back to start, verify true; out-of-bounds returns Ok(false); negative returns Err.
        assert!(vlclua_stream_seek(&mut s, 0).unwrap());
        assert_eq!(vlclua_stream_read(&mut s, 5).unwrap(), Some(b"first".to_vec()));
        assert!(!vlclua_stream_seek(&mut s, 9999).unwrap());
        assert_eq!(
            vlclua_stream_seek(&mut s, -1),
            Err(VlcError::InvalidArg(ERR_NEGATIVE_SEEK.into()))
        );

        vlclua_stream_delete(&mut s);
        assert!(!s.is_open());
        assert!(vlclua_stream_read(&mut s, 1).is_err());
    }

    #[test]
    fn registration_tables_match_upstream_names() {
        let methods: Vec<&str> = vlclua_stream_reg().iter().map(|e| e.name).collect();
        assert_eq!(
            methods,
            vec!["read", "readline", "addfilter", "readdir", "getsize", "seek"]
        );

        let mut mod_table = HashMap::new();
        luaopen_stream(&mut mod_table);
        assert_eq!(mod_table.get("stream"), Some(&LuaStreamConstructor::Stream));
        assert_eq!(
            mod_table.get("memory_stream"),
            Some(&LuaStreamConstructor::MemoryStream)
        );
        assert_eq!(
            mod_table.get("directory_stream"),
            Some(&LuaStreamConstructor::DirectoryStream)
        );
    }

    #[test]
    fn stream_add_filter_automatic_and_named() {
        let mut host = MockHost::new();
        host.mrl_streams
            .insert("http://example.com/a".into(), b"hello world".to_vec());
        host.auto_filters.push_back("uppercase".into());
        host.named_filters.insert(
            "upper".into(),
            Box::new(|inner| Box::new(UppercaseFilter { inner })),
        );

        // Automatic filter chain
        let mut s_auto = vlclua_stream_new(&mut host, "http://example.com/a").unwrap();
        vlclua_stream_add_filter(&mut s_auto, &mut host, None).unwrap();
        assert_eq!(
            vlclua_stream_read(&mut s_auto, 11).unwrap(),
            Some(b"HELLO WORLD".to_vec())
        );
        assert!(s_auto
            .debug_messages()
            .iter()
            .any(|m| m == "inserted an automatic stream filter"));

        // Missing named filter logs diagnostic and preserves underlying stream
        let mut s_named = vlclua_stream_new(&mut host, "http://example.com/a").unwrap();
        vlclua_stream_add_filter(&mut s_named, &mut host, Some("missing")).unwrap();
        assert!(s_named
            .debug_messages()
            .iter()
            .any(|m| m == "Unable to open requested stream filter 'missing'"));
        vlclua_stream_add_filter(&mut s_named, &mut host, Some("upper")).unwrap();
        assert_eq!(
            vlclua_stream_read(&mut s_named, 5).unwrap(),
            Some(b"HELLO".to_vec())
        );
    }

    #[test]
    fn directory_stream_readdir_filtering_and_error_cases() {
        let mut host = MockHost::new();
        host.dir_entries.insert(
            "file:///media".into(),
            vec![
                InputItem::new("file:///media/song.mp3", Some("song.mp3".into())),
                InputItem::new("file:///media/cover.jpg", Some("cover.jpg".into())),
                InputItem::new("file:///media/.hidden.mp3", Some(".hidden.mp3".into())),
            ],
        );

        let mut dir = vlclua_directory_stream_new(&mut host, "file:///media").unwrap();
        // Exclude jpg, hide dotfiles
        let visible = vlclua_stream_readdir(&mut dir, Some("jpg"), false).unwrap();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].0, 1);
        assert_eq!(visible[0].1.uri, "file:///media/song.mp3");

        // Include hidden files, no filetype filter
        let all = vlclua_stream_readdir(&mut dir, None, true).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[2].0, 3);
        assert_eq!(all[2].1.uri, "file:///media/.hidden.mp3");

        // Non-existent URL fails with ERR_OPENING_STREAM
        let err = vlclua_stream_new(&mut host, "file:///missing").unwrap_err();
        assert_eq!(err, VlcError::Io(ERR_OPENING_STREAM.into()));

        // Attach failure cleans up stream and returns error
        host.attach_should_fail = true;
        assert!(vlclua_directory_stream_new(&mut host, "file:///media").is_err());
    }
}
