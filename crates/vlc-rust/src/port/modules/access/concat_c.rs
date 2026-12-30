//! Pure-Rust port of `videolan/vlc` `modules/access/concat.c` (Concatenated inputs).
//!
//! Upstream provenance:
//! - Source: `modules/access/concat.c` (Copyright (C) 2015 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Presents a comma-separated list of input MRLs (`concat-list`) as a single
//! contiguous `access` stream, transparently transitioning across child streams
//! on EOF, aggregating capability/size/PTS-delay queries, and supporting
//! random-access seeking across segment boundaries when all entries support it.

use std::collections::HashMap;

use crate::prelude::*;

/// Upstream module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Concatenation";
/// Upstream module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Concatenated inputs";
/// Upstream module capability (`set_capability`).
pub const MODULE_CAPABILITY: &str = "access";
/// Upstream module priority score (`set_capability("access", 0)`).
pub const MODULE_SCORE: i32 = 0;
/// Upstream module shortcuts (`add_shortcut("concat", "list")`).
pub const MODULE_SHORTCUTS: &[&str] = &["concat", "list"];

/// Configuration variable name holding the comma-separated MRL list.
pub const CFG_CONCAT_LIST: &str = "concat-list";
/// Configuration option label (`INPUT_LIST_TEXT`).
pub const INPUT_LIST_TEXT: &str = "Inputs list";
/// Configuration option description (`INPUT_LIST_LONGTEXT`).
pub const INPUT_LIST_LONGTEXT: &str = "Comma-separated list of input URLs to concatenate.";

/// Sentinel value indicating unknown total stream size (`UINT64_MAX` in C).
pub const UNKNOWN_SIZE: u64 = u64::MAX;

/// Stream callback mode selected during `Open`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AccessMode {
    /// Byte-oriented read callback (`pf_read = Read`).
    Read,
    /// Packet/block-oriented read callback (`pf_block = Block`).
    Block,
}

/// Typed control queries matching `STREAM_*` constants handled in `concat.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlQuery {
    /// `STREAM_CAN_SEEK`
    CanSeek,
    /// `STREAM_CAN_FASTSEEK`
    CanFastSeek,
    /// `STREAM_CAN_PAUSE`
    CanPause,
    /// `STREAM_CAN_CONTROL_PACE`
    CanControlPace,
    /// `STREAM_GET_SIZE`
    GetSize,
    /// `STREAM_GET_PTS_DELAY`
    GetPtsDelay,
    /// `STREAM_GET_SIGNAL`
    GetSignal,
    /// `STREAM_SET_PAUSE_STATE`
    SetPauseState(bool),
}

/// Typed control responses corresponding to [`StreamControlQuery`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum StreamControlReply {
    /// Boolean response for capability queries.
    Bool(bool),
    /// Byte size response for `STREAM_GET_SIZE`.
    Size(u64),
    /// Caching / PTS delay response for `STREAM_GET_PTS_DELAY`.
    PtsDelay(VlcTick),
    /// Signal quality and strength (`quality`, `strength`) for `STREAM_GET_SIGNAL`.
    Signal { quality: f64, strength: f64 },
    /// Acknowledgement with no payload (e.g. `STREAM_SET_PAUSE_STATE`).
    Ack,
}

/// Abstraction over a child `stream_t` / `access_t` instance.
pub trait AccessStream {
    /// Whether the underlying stream provides byte-level reads (`pf_read != NULL`).
    fn supports_read(&self) -> bool;

    /// Whether the underlying stream provides block-level reads (`pf_block != NULL`).
    fn supports_block(&self) -> bool;

    /// Whether the underlying stream has reached end-of-stream (`vlc_stream_Eof`).
    fn is_eof(&self) -> bool;

    /// Partial byte read (`vlc_stream_ReadPartial`).
    fn read_partial(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Block read (`vlc_stream_ReadBlock`).
    fn read_block(&mut self) -> VlcResult<Option<VlcFrame>>;

    /// Byte-offset seek (`vlc_stream_Seek`).
    fn seek(&mut self, position: u64) -> VlcResult<()>;

    /// Stream control query (`vlc_stream_Control` / `vlc_stream_vaControl`).
    fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlReply>;

    /// Convenience helper mirroring `vlc_stream_GetSize`.
    fn get_size(&mut self) -> VlcResult<u64> {
        match self.control(StreamControlQuery::GetSize)? {
            StreamControlReply::Size(sz) => Ok(sz),
            _ => Err(VlcError::Generic("unexpected reply for STREAM_GET_SIZE".into())),
        }
    }
}

/// Factory abstraction mirroring `vlc_access_NewMRL`.
pub trait AccessOpener {
    /// Opens a child access stream for the given MRL.
    fn open_mrl(&mut self, mrl: &str) -> VlcResult<Box<dyn AccessStream>>;
}

/// Object variable and diagnostic logging environment mirroring `var_*` and `msg_Err`.
pub trait ConcatEnv {
    /// Mirrors `var_CreateGetNonEmptyString`.
    fn var_create_get_non_empty_string(&mut self, name: &str) -> Option<String>;

    /// Mirrors `var_SetString`.
    fn var_set_string(&mut self, name: &str, value: &str);

    /// Mirrors `var_Destroy`.
    fn var_destroy(&mut self, name: &str);

    /// Mirrors `msg_Err`.
    fn msg_err(&mut self, message: &str);
}

/// Simple in-memory implementation of [`ConcatEnv`] for standalone usage and testing.
#[derive(Debug, Default)]
pub struct InMemoryConcatEnv {
    vars: HashMap<String, VlcValue>,
    errors: Vec<String>,
}

impl InMemoryConcatEnv {
    /// Creates an empty environment.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an environment pre-populated with a `concat-list` string.
    pub fn with_concat_list(list: impl Into<String>) -> Self {
        let mut env = Self::new();
        env.vars
            .insert(CFG_CONCAT_LIST.to_string(), VlcValue::String(list.into()));
        env
    }

    /// Returns the current value of a named variable, if present.
    pub fn get_var(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    /// Returns all logged error messages.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }
}

impl ConcatEnv for InMemoryConcatEnv {
    fn var_create_get_non_empty_string(&mut self, name: &str) -> Option<String> {
        let entry = self
            .vars
            .entry(name.to_string())
            .or_insert_with(|| VlcValue::String(String::new()));
        match entry {
            VlcValue::String(s) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    fn var_set_string(&mut self, name: &str, value: &str) {
        self.vars
            .insert(name.to_string(), VlcValue::String(value.to_string()));
    }

    fn var_destroy(&mut self, name: &str) {
        self.vars.remove(name);
    }

    fn msg_err(&mut self, message: &str) {
        self.errors.push(message.to_string());
    }
}

/// Single entry in the concatenated MRL list (`struct access_entry`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AccessEntry {
    /// Media resource locator string.
    pub mrl: String,
}

/// Concatenated input access module state (`access_sys_t` + `stream_t` callbacks).
pub struct ConcatAccess<O: AccessOpener> {
    access: Option<Box<dyn AccessStream>>,
    entries: Vec<AccessEntry>,
    next_idx: usize,
    can_seek: bool,
    can_seek_fast: bool,
    can_pause: bool,
    can_control_pace: bool,
    size: u64,
    caching: VlcTick,
    mode: AccessMode,
    opener: O,
}

impl<O: AccessOpener> ConcatAccess<O> {
    /// Opens a concatenated access stream using `concat-list` from `env` (`Open`).
    pub fn open(env: &mut dyn ConcatEnv, mut opener: O) -> VlcResult<Self> {
        let Some(list) = env.var_create_get_non_empty_string(CFG_CONCAT_LIST) else {
            return Err(VlcError::Generic(
                "missing or empty 'concat-list' variable".into(),
            ));
        };

        // Prevent infinite recursion if a nested MRL resolves back to concat.
        env.var_set_string(CFG_CONCAT_LIST, "");

        let mut read_cb = true;
        let mut can_seek = true;
        let mut can_seek_fast = true;
        let mut can_pause = true;
        let mut can_control_pace = true;
        let mut total_size: u64 = 0;
        let mut max_caching: VlcTick = 0;
        let mut entries = Vec::new();

        // Mirrors `strtok_r(list, ",", &buf)`: skips empty segments between commas.
        for mrl in list.split(',').filter(|s| !s.is_empty()) {
            let Ok(mut child) = opener.open_mrl(mrl) else {
                env.msg_err(&format!("cannot concatenate location {mrl}"));
                continue;
            };

            if !child.supports_read() {
                if !child.supports_block() {
                    env.msg_err(&format!("cannot concatenate directory {mrl}"));
                    continue;
                }
                read_cb = false;
            }

            if can_seek {
                can_seek = matches!(
                    child.control(StreamControlQuery::CanSeek),
                    Ok(StreamControlReply::Bool(true))
                );
            }
            if can_seek_fast {
                can_seek_fast = matches!(
                    child.control(StreamControlQuery::CanFastSeek),
                    Ok(StreamControlReply::Bool(true))
                );
            }
            if can_pause {
                can_pause = matches!(
                    child.control(StreamControlQuery::CanPause),
                    Ok(StreamControlReply::Bool(true))
                );
            }
            if can_control_pace {
                can_control_pace = matches!(
                    child.control(StreamControlQuery::CanControlPace),
                    Ok(StreamControlReply::Bool(true))
                );
            }

            if total_size != UNKNOWN_SIZE {
                match child.get_size() {
                    Ok(sz) => {
                        total_size = total_size.checked_add(sz).unwrap_or(UNKNOWN_SIZE);
                    }
                    Err(_) => {
                        total_size = UNKNOWN_SIZE;
                    }
                }
            }

            if let Ok(StreamControlReply::PtsDelay(caching)) =
                child.control(StreamControlQuery::GetPtsDelay)
            {
                if caching > max_caching {
                    max_caching = caching;
                }
            }

            entries.push(AccessEntry {
                mrl: mrl.to_string(),
            });
        }

        Ok(Self {
            access: None,
            entries,
            next_idx: 0,
            can_seek,
            can_seek_fast,
            can_pause,
            can_control_pace,
            size: total_size,
            caching: max_caching,
            mode: if read_cb {
                AccessMode::Read
            } else {
                AccessMode::Block
            },
            opener,
        })
    }

    /// Closes the concatenated access stream and destroys `concat-list` (`Close`).
    pub fn close(mut self, env: &mut dyn ConcatEnv) {
        self.access = None;
        self.entries.clear();
        env.var_destroy(CFG_CONCAT_LIST);
    }

    /// Returns the selected read/block callback mode.
    pub fn mode(&self) -> AccessMode {
        self.mode
    }

    /// Returns the validated list of concatenated MRL entries.
    pub fn entries(&self) -> &[AccessEntry] {
        &self.entries
    }

    /// Returns the active child stream, opening the next entry if the current one hit EOF (`GetAccess`).
    fn get_access(&mut self) -> Option<&mut Box<dyn AccessStream>> {
        if let Some(ref child) = self.access {
            if !child.is_eof() {
                return self.access.as_mut();
            }
            self.access = None;
        }

        let entry = self.entries.get(self.next_idx)?;
        let child = self.opener.open_mrl(&entry.mrl).ok()?;
        self.access = Some(child);
        self.next_idx += 1;
        self.access.as_mut()
    }

    /// Reads bytes from the current concatenated stream (`Read`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let Some(child) = self.get_access() else {
            return Ok(0);
        };

        // Since we recreate the underlying access, its capabilities can change
        // (e.g. a path pointing to a file during Open() could now be a directory).
        if !child.supports_read() {
            return Ok(0);
        }

        child.read_partial(buf)
    }

    /// Reads a block/frame from the current concatenated stream (`Block`).
    ///
    /// Returns `(Some(frame), false)` on data, `(None, false)` if the active
    /// child returned no block without reaching end-of-concatenation, and
    /// `(None, true)` once all entries are exhausted.
    pub fn block(&mut self) -> VlcResult<(Option<VlcFrame>, bool)> {
        let Some(child) = self.get_access() else {
            return Ok((None, true));
        };

        let frame = child.read_block()?;
        Ok((frame, false))
    }

    /// Seeks to an absolute byte `position` across concatenated entries (`Seek`).
    pub fn seek(&mut self, position: u64) -> VlcResult<()> {
        self.access = None;
        self.next_idx = 0;

        let mut offset: u64 = 0;
        loop {
            let Some(child) = self.get_access() else {
                break;
            };

            let can_seek = matches!(
                child.control(StreamControlQuery::CanSeek),
                Ok(StreamControlReply::Bool(true))
            );
            if !can_seek {
                break;
            }

            let Ok(size) = child.get_size() else {
                break;
            };

            let rel = position - offset;
            if rel < size {
                if child.seek(rel).is_err() {
                    break;
                }
                return Ok(());
            }

            let Some(next_offset) = offset.checked_add(size) else {
                break;
            };
            offset = next_offset;
            self.access = None;
        }

        Err(VlcError::Generic(format!(
            "cannot seek concatenated stream to offset {position}"
        )))
    }

    /// Handles stream control queries (`Control`).
    pub fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlReply> {
        match query {
            StreamControlQuery::CanSeek => Ok(StreamControlReply::Bool(self.can_seek)),
            StreamControlQuery::CanFastSeek => Ok(StreamControlReply::Bool(self.can_seek_fast)),
            StreamControlQuery::CanPause => Ok(StreamControlReply::Bool(self.can_pause)),
            StreamControlQuery::CanControlPace => {
                Ok(StreamControlReply::Bool(self.can_control_pace))
            }
            StreamControlQuery::GetSize => {
                if self.size == UNKNOWN_SIZE {
                    Err(VlcError::Generic(
                        "concatenated stream size is unknown".into(),
                    ))
                } else {
                    Ok(StreamControlReply::Size(self.size))
                }
            }
            StreamControlQuery::GetPtsDelay => Ok(StreamControlReply::PtsDelay(self.caching)),
            StreamControlQuery::GetSignal | StreamControlQuery::SetPauseState(_) => {
                match self.access.as_mut() {
                    Some(child) => child.control(query),
                    None => Err(VlcError::Generic(
                        "no active child stream for forwarded control query".into(),
                    )),
                }
            }
        }
    }
}

impl<O: AccessOpener> AccessStream for ConcatAccess<O> {
    fn supports_read(&self) -> bool {
        self.mode == AccessMode::Read
    }

    fn supports_block(&self) -> bool {
        self.mode == AccessMode::Block
    }

    fn is_eof(&self) -> bool {
        let current_done = match &self.access {
            Some(child) => child.is_eof(),
            None => true,
        };
        current_done && self.next_idx >= self.entries.len()
    }

    fn read_partial(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.mode != AccessMode::Read {
            return Ok(0);
        }
        self.read(buf)
    }

    fn read_block(&mut self) -> VlcResult<Option<VlcFrame>> {
        if self.mode != AccessMode::Block {
            return Err(VlcError::Unsupported(
                "concat stream is in byte-read mode".into(),
            ));
        }
        let (frame, _eof) = self.block()?;
        Ok(frame)
    }

    fn seek(&mut self, position: u64) -> VlcResult<()> {
        ConcatAccess::seek(self, position)
    }

    fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlReply> {
        ConcatAccess::control(self, query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Clone)]
    struct MockEntrySpec {
        bytes: Vec<u8>,
        blocks: VecDeque<Vec<u8>>,
        supports_read: bool,
        supports_block: bool,
        can_seek: bool,
        can_seek_fast: bool,
        can_pause: bool,
        can_control_pace: bool,
        known_size: bool,
        caching: VlcTick,
    }

    impl MockEntrySpec {
        fn byte_stream(data: &[u8]) -> Self {
            Self {
                bytes: data.to_vec(),
                blocks: VecDeque::new(),
                supports_read: true,
                supports_block: false,
                can_seek: true,
                can_seek_fast: true,
                can_pause: true,
                can_control_pace: true,
                known_size: true,
                caching: vlc_tick_from_ms(100),
            }
        }
    }

    struct MockStream {
        spec: MockEntrySpec,
        pos: usize,
    }

    impl AccessStream for MockStream {
        fn supports_read(&self) -> bool {
            self.spec.supports_read
        }

        fn supports_block(&self) -> bool {
            self.spec.supports_block
        }

        fn is_eof(&self) -> bool {
            if self.spec.supports_read {
                self.pos >= self.spec.bytes.len()
            } else {
                self.spec.blocks.is_empty()
            }
        }

        fn read_partial(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            let rem = self.spec.bytes.len().saturating_sub(self.pos);
            let n = rem.min(buf.len());
            buf[..n].copy_from_slice(&self.spec.bytes[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }

        fn read_block(&mut self) -> VlcResult<Option<VlcFrame>> {
            if let Some(pkt) = self.spec.blocks.pop_front() {
                return Ok(Some(VlcFrame::new(pkt)));
            }
            if self.spec.supports_read && self.pos < self.spec.bytes.len() {
                let data = self.spec.bytes[self.pos..].to_vec();
                self.pos = self.spec.bytes.len();
                return Ok(Some(VlcFrame::new(data)));
            }
            Ok(None)
        }

        fn seek(&mut self, position: u64) -> VlcResult<()> {
            if !self.spec.can_seek {
                return Err(VlcError::Generic("unseekable".into()));
            }
            let pos = usize::try_from(position).map_err(|_| VlcError::InvalidArg("overflow".into()))?;
            if pos > self.spec.bytes.len() {
                return Err(VlcError::Generic("past eof".into()));
            }
            self.pos = pos;
            Ok(())
        }

        fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlReply> {
            match query {
                StreamControlQuery::CanSeek => Ok(StreamControlReply::Bool(self.spec.can_seek)),
                StreamControlQuery::CanFastSeek => {
                    Ok(StreamControlReply::Bool(self.spec.can_seek_fast))
                }
                StreamControlQuery::CanPause => Ok(StreamControlReply::Bool(self.spec.can_pause)),
                StreamControlQuery::CanControlPace => {
                    Ok(StreamControlReply::Bool(self.spec.can_control_pace))
                }
                StreamControlQuery::GetSize => {
                    if self.spec.known_size {
                        Ok(StreamControlReply::Size(self.spec.bytes.len() as u64))
                    } else {
                        Err(VlcError::Generic("unknown size".into()))
                    }
                }
                StreamControlQuery::GetPtsDelay => {
                    Ok(StreamControlReply::PtsDelay(self.spec.caching))
                }
                StreamControlQuery::GetSignal => Ok(StreamControlReply::Signal {
                    quality: 0.9,
                    strength: 0.75,
                }),
                StreamControlQuery::SetPauseState(_) => Ok(StreamControlReply::Ack),
            }
        }
    }

    struct MockOpener {
        map: HashMap<String, MockEntrySpec>,
    }

    impl MockOpener {
        fn new() -> Self {
            Self {
                map: HashMap::new(),
            }
        }

        fn insert(&mut self, mrl: &str, spec: MockEntrySpec) {
            self.map.insert(mrl.to_string(), spec);
        }
    }

    impl AccessOpener for MockOpener {
        fn open_mrl(&mut self, mrl: &str) -> VlcResult<Box<dyn AccessStream>> {
            let Some(spec) = self.map.get(mrl).cloned() else {
                return Err(VlcError::NotFound(mrl.to_string()));
            };
            Ok(Box::new(MockStream { spec, pos: 0 }))
        }
    }

    fn read_all_bytes<O: AccessOpener>(concat: &mut ConcatAccess<O>) -> Vec<u8> {
        let mut out = Vec::new();
        let mut buf = [0u8; 4];
        loop {
            if concat.is_eof() {
                break;
            }
            let n = concat.read(&mut buf).expect("read should succeed");
            if n > 0 {
                out.extend_from_slice(&buf[..n]);
            }
        }
        out
    }

    #[test]
    fn open_requires_non_empty_concat_list_and_clears_recursion_guard() {
        let mut empty_env = InMemoryConcatEnv::new();
        assert!(ConcatAccess::open(&mut empty_env, MockOpener::new()).is_err());

        let mut blank_env = InMemoryConcatEnv::with_concat_list("");
        assert!(ConcatAccess::open(&mut blank_env, MockOpener::new()).is_err());

        let mut opener = MockOpener::new();
        opener.insert("mem://a", MockEntrySpec::byte_stream(b"abc"));
        let mut env = InMemoryConcatEnv::with_concat_list("mem://a");
        let concat = ConcatAccess::open(&mut env, opener).expect("open should succeed");
        assert_eq!(env.get_var(CFG_CONCAT_LIST), Some(&VlcValue::String(String::new())));

        concat.close(&mut env);
        assert_eq!(env.get_var(CFG_CONCAT_LIST), None);
    }

    #[test]
    fn concatenates_multiple_read_streams_and_aggregates_controls() {
        let mut opener = MockOpener::new();
        let mut s1 = MockEntrySpec::byte_stream(b"Hello, ");
        s1.caching = vlc_tick_from_ms(150);
        let mut s2 = MockEntrySpec::byte_stream(b"VLC");
        s2.can_seek_fast = false;
        s2.caching = vlc_tick_from_ms(300);
        let mut s3 = MockEntrySpec::byte_stream(b"!");
        s3.can_control_pace = false;
        s3.caching = vlc_tick_from_ms(200);

        opener.insert("mem://1", s1);
        opener.insert("mem://2", s2);
        opener.insert("mem://3", s3);

        let mut env = InMemoryConcatEnv::with_concat_list(",mem://1,,mem://2,mem://3,");
        let mut concat = ConcatAccess::open(&mut env, opener).expect("open should succeed");

        assert_eq!(concat.mode(), AccessMode::Read);
        assert_eq!(concat.entries().len(), 3);
        assert_eq!(
            concat.control(StreamControlQuery::CanSeek).unwrap(),
            StreamControlReply::Bool(true)
        );
        assert_eq!(
            concat.control(StreamControlQuery::CanFastSeek).unwrap(),
            StreamControlReply::Bool(false)
        );
        assert_eq!(
            concat.control(StreamControlQuery::CanPause).unwrap(),
            StreamControlReply::Bool(true)
        );
        assert_eq!(
            concat.control(StreamControlQuery::CanControlPace).unwrap(),
            StreamControlReply::Bool(false)
        );
        assert_eq!(
            concat.control(StreamControlQuery::GetSize).unwrap(),
            StreamControlReply::Size(11)
        );
        assert_eq!(
            concat.control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlReply::PtsDelay(vlc_tick_from_ms(300))
        );

        assert_eq!(read_all_bytes(&mut concat), b"Hello, VLC!");
        assert!(concat.is_eof());
        assert_eq!(concat.read(&mut [0u8; 8]).unwrap(), 0);
    }

    #[test]
    fn seek_across_concatenated_streams_and_out_of_bounds() {
        let mut opener = MockOpener::new();
        opener.insert("mem://1", MockEntrySpec::byte_stream(b"AAAA"));
        opener.insert("mem://2", MockEntrySpec::byte_stream(b"BBBBBB"));
        opener.insert("mem://3", MockEntrySpec::byte_stream(b"CC"));

        let mut env = InMemoryConcatEnv::with_concat_list("mem://1,mem://2,mem://3");
        let mut concat = ConcatAccess::open(&mut env, opener).expect("open should succeed");

        // Seek into the middle of the second segment (offset 6 = 4 + 2).
        concat.seek(6).expect("seek to second segment");
        assert_eq!(read_all_bytes(&mut concat), b"BBBBCC");

        // Seek backward into the first segment.
        concat.seek(2).expect("seek backward to first segment");
        assert_eq!(read_all_bytes(&mut concat), b"AABBBBBBCC");

        // Seek to exact last byte in third segment.
        concat.seek(11).expect("seek to last byte");
        assert_eq!(read_all_bytes(&mut concat), b"C");

        // Seeking at or past total size fails cleanly.
        assert!(concat.seek(12).is_err());
    }

    #[test]
    fn block_mode_skips_directories_and_missing_locations() {
        let mut opener = MockOpener::new();

        // Directory: neither pf_read nor pf_block.
        let dir_spec = MockEntrySpec {
            bytes: Vec::new(),
            blocks: VecDeque::new(),
            supports_read: false,
            supports_block: false,
            can_seek: false,
            can_seek_fast: false,
            can_pause: false,
            can_control_pace: false,
            known_size: false,
            caching: 0,
        };
        opener.insert("mem://dir", dir_spec);

        // Read-only stream followed by a block-only stream switches mode to Block.
        opener.insert("mem://r", MockEntrySpec::byte_stream(b"r1"));
        let block_spec = MockEntrySpec {
            bytes: Vec::new(),
            blocks: VecDeque::from([b"pkt1".to_vec(), b"pkt2".to_vec()]),
            supports_read: false,
            supports_block: true,
            can_seek: false,
            can_seek_fast: false,
            can_pause: true,
            can_control_pace: true,
            known_size: false,
            caching: 0,
        };
        opener.insert("mem://blk", block_spec);

        let mut env =
            InMemoryConcatEnv::with_concat_list("mem://missing,mem://dir,mem://r,mem://blk");
        let mut concat = ConcatAccess::open(&mut env, opener).expect("open should succeed");

        assert_eq!(concat.mode(), AccessMode::Block);
        assert_eq!(concat.entries().len(), 2);
        assert_eq!(env.errors().len(), 2);
        assert!(env.errors()[0].contains("cannot concatenate location mem://missing"));
        assert!(env.errors()[1].contains("cannot concatenate directory mem://dir"));

        let (f0, eof0) = concat.block().unwrap();
        assert!(!eof0);
        assert_eq!(f0.unwrap().data, b"r1");
        let (f1, eof1) = concat.block().unwrap();
        assert!(!eof1);
        assert_eq!(f1.unwrap().data, b"pkt1");
        let (f2, eof2) = concat.block().unwrap();
        assert!(!eof2);
        assert_eq!(f2.unwrap().data, b"pkt2");
        assert_eq!(concat.block().unwrap(), (None, true));
    }

    #[test]
    fn unknown_size_and_forwarded_controls() {
        let mut opener = MockOpener::new();
        let mut s = MockEntrySpec::byte_stream(b"stream");
        s.known_size = false;
        opener.insert("mem://live", s);

        let mut env = InMemoryConcatEnv::with_concat_list("mem://live");
        let mut concat = ConcatAccess::open(&mut env, opener).expect("open should succeed");

        assert!(concat.control(StreamControlQuery::GetSize).is_err());
        // No active child stream yet before first read.
        assert!(concat.control(StreamControlQuery::GetSignal).is_err());

        let mut buf = [0u8; 2];
        assert_eq!(concat.read(&mut buf).unwrap(), 2);
        assert_eq!(&buf, b"st");

        assert_eq!(
            concat.control(StreamControlQuery::GetSignal).unwrap(),
            StreamControlReply::Signal {
                quality: 0.9,
                strength: 0.75
            }
        );
        assert_eq!(
            concat
                .control(StreamControlQuery::SetPauseState(true))
                .unwrap(),
            StreamControlReply::Ack
        );
    }
}
