//! Pure-Rust port of `videolan/vlc` `modules/stream_filter/cache_read.c`.
//!
//! Multi-track ring-buffer byte stream cache filter (`cache_read`, shortcut
//! `"cache"`). Buffers sequential reads into one or more sliding ring-buffer
//! tracks to avoid expensive underlying seeks on backward or nearby seeks.
//!
//! Upstream provenance:
//! - Source: `modules/stream_filter/cache_read.c`
//! - Copyright (C) 1999-2004 VLC authors and VideoLAN
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: LGPL-2.1-or-later

use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

/// Module descriptor constants matching `vlc_module_begin ()` in `cache_read.c`.
pub const MODULE_SHORTNAME: &str = "cache_read";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_STREAM_FILTER";
pub const MODULE_CAPABILITY: &str = "stream_filter";
pub const MODULE_PRIORITY: u32 = 0;
pub const MODULE_DESCRIPTION: &str = "Byte stream cache";
pub const MODULE_SHORTCUT: &str = "cache";

/// Number of cache tracks in standard mode (`#ifndef OPTIMIZE_MEMORY`).
pub const STREAM_CACHE_TRACK: usize = 3;
/// Total cache size in standard mode (`4 * STREAM_CACHE_TRACK * 1024 * 1024`, 4 MiB per track).
pub const STREAM_CACHE_SIZE: usize = 4 * STREAM_CACHE_TRACK * 1024 * 1024;
/// Size of each track ring buffer in standard mode (`STREAM_CACHE_SIZE / STREAM_CACHE_TRACK`).
pub const STREAM_CACHE_TRACK_SIZE: usize = STREAM_CACHE_SIZE / STREAM_CACHE_TRACK;

/// Number of cache tracks under `OPTIMIZE_MEMORY`.
pub const STREAM_CACHE_TRACK_OPT_MEM: usize = 1;
/// Total cache size under `OPTIMIZE_MEMORY` (`STREAM_CACHE_TRACK * 1024 * 128`, 128 KiB).
pub const STREAM_CACHE_SIZE_OPT_MEM: usize = STREAM_CACHE_TRACK_OPT_MEM * 1024 * 128;
/// Size of each track ring buffer under `OPTIMIZE_MEMORY`.
pub const STREAM_CACHE_TRACK_SIZE_OPT_MEM: usize =
    STREAM_CACHE_SIZE_OPT_MEM / STREAM_CACHE_TRACK_OPT_MEM;

/// Initial prebuffer threshold (`STREAM_CACHE_PREBUFFER_SIZE`).
pub const STREAM_CACHE_PREBUFFER_SIZE: usize = 128;

/// Nominal underlying read chunk size (`STREAM_READ_ATONCE`).
pub const STREAM_READ_ATONCE: usize = 1024;

// Mirrors `static_assert (STREAM_READ_ATONCE >= 256, "Invalid STREAM_READ_ATONCE value");`
const _: () = assert!(STREAM_READ_ATONCE >= 256);

/// Fast-seek skip threshold in bytes when `STREAM_CAN_FASTSEEK` is true.
const FASTSEEK_SKIP_THRESHOLD: u64 = 128;

/// Returns a monotonic microsecond tick anchored at `VLC_TICK_0`.
fn default_vlc_tick_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = EPOCH.get_or_init(Instant::now);
    let micros = epoch.elapsed().as_micros().min(i64::MAX as u128 - VLC_TICK_0 as u128) as i64;
    VLC_TICK_0 + micros
}

/// Stream control queries handled by `AStreamControl` in `cache_read.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    GetTitleInfo,
    GetTitle,
    GetSeekpoint,
    GetMeta,
    GetContentType,
    GetSignal,
    GetTags,
    GetType,
    SetPauseState(bool),
    SetPrivateIdState { id: i32, selected: bool },
    SetPrivateIdCa(Vec<u8>),
    GetPrivateIdState(i32),
    GetMtime,
    SetTitle(i32),
    SetSeekpoint(i32),
    SetRecordState {
        enabled: bool,
        dir_path: Option<String>,
        ext: Option<String>,
    },
    Other(i32),
}

/// Reply payload returned by `StreamSource::control` / `CacheReadStream::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlReply {
    Unit,
    Bool(bool),
    Int(i32),
    U64(u64),
    Tick(VlcTick),
    String(String),
    TitleInfo(Vec<String>),
    Meta(VlcMeta),
    Signal { quality: f64, strength: f64 },
    Value(VlcValue),
}

/// Underlying byte stream interface (`s->s` in `cache_read.c`).
pub trait StreamSource {
    /// Returns `true` if the upstream stream exposes `pf_read` or `pf_block`.
    fn can_read(&self) -> bool {
        true
    }

    /// Reads up to `buf.len()` bytes (`vlc_stream_Read`).
    ///
    /// - `Ok(0)` indicates EOF.
    /// - `Err(VlcError::Timeout)` models a transient `< 0` read that should be retried.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Seeks the upstream stream to `pos` (`vlc_stream_Seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Dispatches a stream control query (`vlc_stream_vaControl`).
    fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlReply>;

    /// Current clock tick (`vlc_tick_now()`).
    fn tick_now(&self) -> VlcTick {
        default_vlc_tick_now()
    }

    /// Interrupt/cancellation check (`vlc_killed()`).
    fn is_killed(&self) -> bool {
        false
    }
}

/// Configuration parameters for `CacheReadStream`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CacheReadConfig {
    /// Number of independent ring-buffer tracks (`STREAM_CACHE_TRACK`).
    pub track_count: usize,
    /// Capacity in bytes of each track ring buffer (`STREAM_CACHE_TRACK_SIZE`).
    pub track_size: usize,
    /// Initial prebuffer byte count (`STREAM_CACHE_PREBUFFER_SIZE`).
    pub prebuffer_size: usize,
    /// Nominal read chunk size (`STREAM_READ_ATONCE`, must be `>= 256`).
    pub read_atonce: usize,
}

impl Default for CacheReadConfig {
    fn default() -> Self {
        Self {
            track_count: STREAM_CACHE_TRACK,
            track_size: STREAM_CACHE_TRACK_SIZE,
            prebuffer_size: STREAM_CACHE_PREBUFFER_SIZE,
            read_atonce: STREAM_READ_ATONCE,
        }
    }
}

impl CacheReadConfig {
    /// Returns the memory-constrained configuration matching `#ifdef OPTIMIZE_MEMORY`.
    pub const fn optimize_memory() -> Self {
        Self {
            track_count: STREAM_CACHE_TRACK_OPT_MEM,
            track_size: STREAM_CACHE_TRACK_SIZE_OPT_MEM,
            prebuffer_size: STREAM_CACHE_PREBUFFER_SIZE,
            read_atonce: STREAM_READ_ATONCE,
        }
    }

    /// Total cache allocation size across all tracks (`track_count * track_size`).
    pub const fn total_size(&self) -> usize {
        self.track_count.saturating_mul(self.track_size)
    }

    fn validate(&self) -> VlcResult<()> {
        if self.track_count == 0 {
            return Err(VlcError::InvalidArg("track_count must be >= 1".to_string()));
        }
        if self.track_size == 0 {
            return Err(VlcError::InvalidArg("track_size must be >= 1".to_string()));
        }
        if self.read_atonce < 256 {
            return Err(VlcError::InvalidArg(
                "read_atonce must be >= 256".to_string(),
            ));
        }
        Ok(())
    }
}

/// Single ring-buffer cache track (`stream_track_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamTrack {
    /// Timestamp when this track was last deactivated (`date`).
    pub date: VlcTick,
    /// Inclusive stream offset at the start of valid cached data (`i_start`).
    pub start: u64,
    /// Exclusive stream offset at the end of valid cached data (`i_end`).
    pub end: u64,
    /// Backing ring-buffer storage (`STREAM_CACHE_TRACK_SIZE` bytes).
    buffer: Vec<u8>,
}

impl StreamTrack {
    fn new(track_size: usize) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            start: 0,
            end: 0,
            buffer: vec![0u8; track_size],
        }
    }

    /// Number of valid cached bytes currently stored in this track.
    pub fn buffered_len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    /// Returns `true` if `pos` lies within `[start, end]`.
    pub fn contains(&self, pos: u64) -> bool {
        self.start <= pos && pos <= self.end
    }
}

/// Read throughput statistics (`sys->stat` in `cache_read.c`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct StreamReadStats {
    /// Number of underlying read calls (`i_read_count`).
    pub read_count: u64,
    /// Total bytes read from upstream (`i_bytes`).
    pub bytes: u64,
    /// Accumulated time spent reading upstream (`i_read_time`).
    pub read_time: VlcTick,
}

impl StreamReadStats {
    /// Computes `(CLOCK_FREQ * bytes) / (read_time + 1)` as in `AStreamPrebufferStream`.
    pub fn byterate_bytes_per_sec(&self) -> u64 {
        let denom = self.read_time.max(0) as u128 + 1;
        ((CLOCK_FREQ as u128).saturating_mul(self.bytes as u128) / denom) as u64
    }
}

/// Multi-track ring-buffer byte stream cache (`stream_sys_t`).
#[derive(Debug)]
pub struct CacheReadStream<S: StreamSource> {
    source: S,
    config: CacheReadConfig,
    pos: u64,
    offset: usize,
    tk_idx: usize,
    tracks: Vec<StreamTrack>,
    used: usize,
    read_size: usize,
    stat: StreamReadStats,
}

impl<S: StreamSource> CacheReadStream<S> {
    /// Opens a `CacheReadStream` with default `cache_read.c` sizing (`Open`).
    pub fn open(source: S) -> VlcResult<Self> {
        Self::open_with_config(source, CacheReadConfig::default())
    }

    /// Opens a `CacheReadStream` with an explicit `CacheReadConfig`.
    pub fn open_with_config(source: S, config: CacheReadConfig) -> VlcResult<Self> {
        if !source.can_read() {
            return Err(VlcError::Generic(
                "underlying stream is not readable".to_string(),
            ));
        }
        config.validate()?;

        let mut tracks = Vec::with_capacity(config.track_count);
        for _ in 0..config.track_count {
            tracks.push(StreamTrack::new(config.track_size));
        }

        let mut stream = Self {
            source,
            config,
            pos: 0,
            offset: 0,
            tk_idx: 0,
            tracks,
            used: 0,
            read_size: config.read_atonce,
            stat: StreamReadStats::default(),
        };

        stream.prebuffer_stream()?;

        if stream.tracks[stream.tk_idx].end == 0 {
            return Err(VlcError::Generic("cannot pre fill buffer".to_string()));
        }

        Ok(stream)
    }

    /// Current logical stream byte offset (`i_pos`).
    pub fn tell(&self) -> u64 {
        self.pos
    }

    /// Index of the currently active cache track (`i_tk`).
    pub fn active_track_index(&self) -> usize {
        self.tk_idx
    }

    /// Reference to the currently active cache track.
    pub fn active_track(&self) -> &StreamTrack {
        &self.tracks[self.tk_idx]
    }

    /// Slice of all cache tracks.
    pub fn tracks(&self) -> &[StreamTrack] {
        &self.tracks
    }

    /// Current read statistics (`sys->stat`).
    pub fn stats(&self) -> &StreamReadStats {
        &self.stat
    }

    /// Configuration used by this cache instance.
    pub fn config(&self) -> &CacheReadConfig {
        &self.config
    }

    /// Borrows the underlying stream source.
    pub fn inner(&self) -> &S {
        &self.source
    }

    /// Mutably borrows the underlying stream source.
    pub fn inner_mut(&mut self) -> &mut S {
        &mut self.source
    }

    /// Consumes the cache filter and returns the underlying stream source (`Close`).
    pub fn into_inner(self) -> S {
        self.source
    }

    /// Refills the active ring-buffer track up to `used` bytes without
    /// overwriting unread data (`AStreamRefillStream`).
    fn refill_stream(&mut self) -> VlcResult<()> {
        let track_size = self.config.track_size;
        let unread = {
            let tk = &self.tracks[self.tk_idx];
            tk.end
                .saturating_sub(tk.start)
                .saturating_sub(self.offset as u64)
        };
        let max_space = (track_size as u64).saturating_sub(unread);
        let mut to_read = (self.used as u64).min(max_space) as usize;

        if to_read == 0 {
            return Ok(());
        }

        let start = self.source.tick_now();
        while to_read > 0 {
            if self.source.is_killed() {
                return Err(VlcError::Generic("stream killed".to_string()));
            }

            let off = (self.tracks[self.tk_idx].end % track_size as u64) as usize;
            let chunk_len = to_read.min(track_size - off);
            let read_res = {
                let tk = &mut self.tracks[self.tk_idx];
                self.source.read(&mut tk.buffer[off..off + chunk_len])
            };

            let n = match read_res {
                Ok(0) => return Ok(()),
                Ok(n) => n.min(chunk_len),
                Err(VlcError::Timeout) => continue,
                Err(e) => return Err(e),
            };

            let tk = &mut self.tracks[self.tk_idx];
            tk.end = tk.end.saturating_add(n as u64);

            // Slide the STREAM_CACHE_TRACK_SIZE window forward if full.
            if tk.start.saturating_add(track_size as u64) < tk.end {
                let invalid = (tk.end - tk.start - track_size as u64) as usize;
                tk.start = tk.start.saturating_add(invalid as u64);
                self.offset = self.offset.saturating_sub(invalid);
            }

            to_read -= n;
            self.used = self.used.saturating_sub(n);
            self.stat.bytes = self.stat.bytes.saturating_add(n as u64);
            self.stat.read_count = self.stat.read_count.saturating_add(1);
        }

        let elapsed = self.source.tick_now().saturating_sub(start).max(0);
        self.stat.read_time = self.stat.read_time.saturating_add(elapsed);
        Ok(())
    }

    /// Prebuffers initial bytes into the active track (`AStreamPrebufferStream`).
    fn prebuffer_stream(&mut self) -> VlcResult<()> {
        let start = self.source.tick_now();
        let track_size = self.config.track_size;
        let target_prebuffer = self.config.prebuffer_size.min(track_size);

        loop {
            let now = self.source.tick_now();
            let buffered = {
                let tk = &self.tracks[self.tk_idx];
                tk.end.saturating_sub(tk.start) as usize
            };

            if self.source.is_killed() || buffered >= target_prebuffer {
                self.stat.bytes = buffered as u64;
                self.stat.read_time = now.saturating_sub(start).max(0);
                break;
            }

            let remaining_space = track_size.saturating_sub(buffered);
            let to_read = self.read_size.min(remaining_space);
            if to_read == 0 {
                break;
            }

            let read_res = {
                let tk = &mut self.tracks[self.tk_idx];
                self.source.read(&mut tk.buffer[buffered..buffered + to_read])
            };

            let n = match read_res {
                Ok(0) => break,
                Ok(n) => n.min(to_read),
                Err(VlcError::Timeout) => continue,
                Err(e) => return Err(e),
            };

            let tk = &mut self.tracks[self.tk_idx];
            tk.end = tk.end.saturating_add(n as u64);
            self.stat.read_count = self.stat.read_count.saturating_add(1);
        }

        Ok(())
    }

    /// Resets all cache tracks to offset 0 and re-prebuffers (`AStreamControlReset`).
    pub fn reset(&mut self) -> VlcResult<()> {
        self.pos = 0;
        self.offset = 0;
        self.tk_idx = 0;
        self.used = 0;

        for tk in &mut self.tracks {
            tk.date = VLC_TICK_INVALID;
            tk.start = self.pos;
            tk.end = self.pos;
        }

        self.prebuffer_stream()
    }

    /// Shared implementation of `AStreamReadStream` supporting optional output copy.
    fn read_inner(&mut self, buf: Option<&mut [u8]>, len: usize) -> VlcResult<usize> {
        let track_size = self.config.track_size;
        let (tk_start, tk_end) = {
            let tk = &self.tracks[self.tk_idx];
            (tk.start, tk.end)
        };

        if tk_start >= tk_end {
            return Ok(0);
        }

        let off = ((tk_start.saturating_add(self.offset as u64)) % track_size as u64) as usize;
        let available = tk_end
            .saturating_sub(tk_start)
            .saturating_sub(self.offset as u64) as usize;
        let current = available.min(track_size - off);
        let copy_len = current.min(len);
        if copy_len == 0 {
            return Ok(0);
        }

        if let Some(dst) = buf {
            let tk = &self.tracks[self.tk_idx];
            dst[..copy_len].copy_from_slice(&tk.buffer[off..off + copy_len]);
        }

        self.offset += copy_len;
        self.pos = self.pos.saturating_add(copy_len as u64);
        self.used = self.used.saturating_add(copy_len);

        if tk_end.saturating_add(copy_len as u64)
            <= tk_start
                .saturating_add(self.offset as u64)
                .saturating_add(len as u64)
        {
            let min_req = self.config.read_atonce / 2;
            let max_req = self.config.read_atonce * 10;
            let read_requested = (len - copy_len).clamp(min_req, max_req);
            if self.used < read_requested {
                self.used = read_requested;
            }
            let _ = self.refill_stream();
        }

        Ok(copy_len)
    }

    /// Reads up to `buf.len()` cached bytes (`AStreamReadStream`).
    ///
    /// Returns `Ok(0)` on EOF. Reads at most up to the ring-buffer wraparound
    /// boundary per call, matching VLC `vlc_stream_Read` partial-read semantics.
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let len = buf.len();
        self.read_inner(Some(buf), len)
    }

    /// Advances the stream without copying out data (`AStreamReadStream(s, NULL, len)`).
    pub fn skip(&mut self, len: usize) -> VlcResult<usize> {
        self.read_inner(None, len)
    }

    /// Seeks to `pos` using cached track reuse, forward skipping, or hard seek
    /// (`AStreamSeekStream`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let cur_start = self.tracks[self.tk_idx].start;
        let cur_end = self.tracks[self.tk_idx].end;

        if cur_start >= cur_end && pos >= cur_end {
            return Ok(());
        }

        let can_seek = matches!(
            self.source.control(StreamQuery::CanSeek),
            Ok(StreamControlReply::Bool(true))
        );
        if !can_seek && pos < cur_start {
            return Err(VlcError::Generic("AStreamSeekStream: can't seek".to_string()));
        }

        let can_fastseek = matches!(
            self.source.control(StreamQuery::CanFastSeek),
            Ok(StreamControlReply::Bool(true))
        );

        let mut skip_threshold: u64 = if can_seek {
            if can_fastseek {
                FASTSEEK_SKIP_THRESHOLD
            } else {
                3 * (self.read_size as u64)
            }
        } else {
            i64::MAX as u64
        };

        // Date the current track before potentially switching away.
        self.tracks[self.tk_idx].date = self.source.tick_now();

        let mut chosen_idx: Option<usize> = None;

        // 1. Prefer the current track if within buffered window + skip threshold.
        if cur_start <= pos && pos <= cur_end.saturating_add(skip_threshold) {
            chosen_idx = Some(self.tk_idx);
        }

        // 2. Otherwise search all tracks for one containing `pos` with maximum `end`.
        if chosen_idx.is_none() {
            let mut best_end = 0u64;
            for (i, t) in self.tracks.iter().enumerate() {
                if t.start > pos || pos > t.end {
                    continue;
                }
                if chosen_idx.is_none() || best_end < t.end {
                    best_end = t.end;
                    chosen_idx = Some(i);
                }
            }
        }

        // 3. Otherwise evict the oldest unused track.
        if chosen_idx.is_none() {
            let mut oldest_date = i64::MAX;
            for (i, t) in self.tracks.iter().enumerate() {
                if chosen_idx.is_none() || oldest_date > t.date {
                    oldest_date = t.date;
                    chosen_idx = Some(i);
                }
            }
        }

        let tk_idx = chosen_idx.ok_or_else(|| VlcError::Generic("no cache tracks".to_string()))?;
        if tk_idx != self.tk_idx {
            skip_threshold = 0;
        }

        let tk_start = self.tracks[tk_idx].start;
        let tk_end = self.tracks[tk_idx].end;

        if tk_start <= pos && pos <= tk_end.saturating_add(skip_threshold) {
            if tk_idx != self.tk_idx {
                self.source.seek(tk_end)?;
            } else if pos > tk_end {
                while self.pos < pos {
                    let remaining = pos - self.pos;
                    let step = remaining.min((10 * self.config.read_atonce) as u64) as usize;
                    let buffered = self.tracks[tk_idx]
                        .end
                        .saturating_sub(self.tracks[tk_idx].start) as usize;
                    if self.offset < buffered {
                        let n = self.read_inner(None, step)?;
                        if n == 0 {
                            return Ok(());
                        }
                    } else {
                        let prev_end = self.tracks[tk_idx].end;
                        let min_req = self.config.read_atonce / 2;
                        let max_req = self.config.read_atonce * 10;
                        let req = step.clamp(min_req, max_req);
                        if self.used < req {
                            self.used = req;
                        }
                        self.refill_stream()?;
                        if self.tracks[tk_idx].end == prev_end {
                            return Ok(());
                        }
                    }
                }
            }
        } else {
            self.source.seek(pos)?;
            let tk = &mut self.tracks[tk_idx];
            tk.start = pos;
            tk.end = pos;
        }

        let new_start = self.tracks[tk_idx].start;
        self.offset = pos.saturating_sub(new_start) as usize;
        self.tk_idx = tk_idx;
        self.pos = pos;

        let tk_end_after = self.tracks[tk_idx].end;
        if tk_end_after
            < new_start
                .saturating_add(self.offset as u64)
                .saturating_add(self.read_size as u64)
        {
            let min_req = self.config.read_atonce / 2;
            if self.used < min_req {
                self.used = min_req;
            }
            self.refill_stream()?;
        }

        Ok(())
    }

    /// Dispatches a control query (`AStreamControl`), resetting the cache on
    /// successful `SetTitle` or `SetSeekpoint`.
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlReply> {
        match query {
            StreamQuery::CanSeek
            | StreamQuery::CanFastSeek
            | StreamQuery::CanPause
            | StreamQuery::CanControlPace
            | StreamQuery::GetSize
            | StreamQuery::GetPtsDelay
            | StreamQuery::GetTitleInfo
            | StreamQuery::GetTitle
            | StreamQuery::GetSeekpoint
            | StreamQuery::GetMeta
            | StreamQuery::GetContentType
            | StreamQuery::GetSignal
            | StreamQuery::GetTags
            | StreamQuery::GetType
            | StreamQuery::SetPauseState(_)
            | StreamQuery::SetPrivateIdState { .. }
            | StreamQuery::SetPrivateIdCa(_)
            | StreamQuery::GetPrivateIdState(_)
            | StreamQuery::GetMtime => self.source.control(query),

            StreamQuery::SetTitle(_) | StreamQuery::SetSeekpoint(_) => {
                let reply = self.source.control(query)?;
                self.reset()?;
                Ok(reply)
            }

            StreamQuery::SetRecordState { .. } | StreamQuery::Other(_) => Err(VlcError::Generic(
                "invalid stream_vaControl query".to_string(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct MockSource {
        data: Vec<u8>,
        pos: usize,
        readable: bool,
        can_seek: bool,
        can_fastseek: bool,
        paused: bool,
        title: i32,
        seek_calls: Vec<u64>,
        tick: Cell<VlcTick>,
        killed: bool,
    }

    impl MockSource {
        fn new(data: Vec<u8>) -> Self {
            Self {
                data,
                pos: 0,
                readable: true,
                can_seek: true,
                can_fastseek: true,
                paused: false,
                title: 0,
                seek_calls: Vec::new(),
                tick: Cell::new(VLC_TICK_0 + 100),
                killed: false,
            }
        }

        fn advance_tick(&self, delta: VlcTick) {
            self.tick.set(self.tick.get() + delta);
        }
    }

    impl StreamSource for MockSource {
        fn can_read(&self) -> bool {
            self.readable
        }

        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let n = buf.len().min(self.data.len() - self.pos);
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }

        fn seek(&mut self, pos: u64) -> VlcResult<()> {
            if !self.can_seek {
                return Err(VlcError::Generic("seek unsupported".to_string()));
            }
            self.seek_calls.push(pos);
            self.pos = (pos as usize).min(self.data.len());
            Ok(())
        }

        fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlReply> {
            match query {
                StreamQuery::CanSeek => Ok(StreamControlReply::Bool(self.can_seek)),
                StreamQuery::CanFastSeek => Ok(StreamControlReply::Bool(self.can_fastseek)),
                StreamQuery::CanPause => Ok(StreamControlReply::Bool(true)),
                StreamQuery::GetSize => Ok(StreamControlReply::U64(self.data.len() as u64)),
                StreamQuery::GetTitle => Ok(StreamControlReply::Int(self.title)),
                StreamQuery::SetPauseState(p) => {
                    self.paused = p;
                    Ok(StreamControlReply::Unit)
                }
                StreamQuery::SetTitle(t) => {
                    self.title = t;
                    self.pos = 0;
                    for b in &mut self.data {
                        *b = b.wrapping_add(1);
                    }
                    Ok(StreamControlReply::Unit)
                }
                _ => Err(VlcError::Unsupported("unhandled mock query".to_string())),
            }
        }

        fn tick_now(&self) -> VlcTick {
            self.tick.get()
        }

        fn is_killed(&self) -> bool {
            self.killed
        }
    }

    fn pattern_bytes(len: usize) -> Vec<u8> {
        (0..len).map(|i| ((i * 31 + 7) & 0xff) as u8).collect()
    }

    fn read_all<S: StreamSource>(stream: &mut CacheReadStream<S>) -> VlcResult<Vec<u8>> {
        let mut out = Vec::new();
        let mut buf = [0u8; 300];
        loop {
            let n = stream.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
        }
        Ok(out)
    }

    #[test]
    fn test_constants_and_open_validation() {
        assert_eq!(STREAM_CACHE_TRACK, 3);
        assert_eq!(STREAM_CACHE_SIZE, 12 * 1024 * 1024);
        assert_eq!(STREAM_CACHE_TRACK_SIZE, 4 * 1024 * 1024);
        assert_eq!(STREAM_CACHE_PREBUFFER_SIZE, 128);
        assert_eq!(STREAM_READ_ATONCE, 1024);

        let opt = CacheReadConfig::optimize_memory();
        assert_eq!(opt.track_count, 1);
        assert_eq!(opt.total_size(), 128 * 1024);

        let mut unreadable = MockSource::new(vec![1, 2, 3]);
        unreadable.readable = false;
        assert!(CacheReadStream::open_with_config(unreadable, opt).is_err());

        let empty = MockSource::new(Vec::new());
        assert!(CacheReadStream::open_with_config(empty, opt).is_err());
    }

    #[test]
    fn test_prebuffer_and_sequential_ring_wrap_read() {
        let expected = pattern_bytes(4096);
        let src = MockSource::new(expected.clone());
        let cfg = CacheReadConfig {
            track_count: 3,
            track_size: 512,
            prebuffer_size: 128,
            read_atonce: 256,
        };

        let mut cache = CacheReadStream::open_with_config(src, cfg).expect("open");
        assert_eq!(cache.active_track().start, 0);
        assert_eq!(cache.active_track().end, 256);
        assert_eq!(cache.tell(), 0);

        let got = read_all(&mut cache).expect("read_all");
        assert_eq!(got, expected);
        assert_eq!(cache.tell(), 4096);
        assert_eq!(cache.read(&mut [0u8; 16]).expect("eof"), 0);
        assert!(cache.stats().read_count > 1);
    }

    #[test]
    fn test_multi_track_cache_hit_and_lru_eviction() {
        let expected = pattern_bytes(40_000);
        let src = MockSource::new(expected.clone());
        let cfg = CacheReadConfig {
            track_count: 3,
            track_size: 1024,
            prebuffer_size: 128,
            read_atonce: 256,
        };

        let mut cache = CacheReadStream::open_with_config(src, cfg).expect("open");
        assert_eq!(cache.active_track_index(), 0);

        // Populate track 1 at 10_000 and track 2 at 20_000 with increasing timestamps.
        cache.inner().advance_tick(1_000);
        cache.seek(10_000).expect("seek 10k");
        assert_eq!(cache.active_track_index(), 1);

        cache.inner().advance_tick(1_000);
        cache.seek(20_000).expect("seek 20k");
        assert_eq!(cache.active_track_index(), 2);

        let seeks_before_hit = cache.inner().seek_calls.len();
        let tk0_end_before_hit = cache.tracks()[0].end;
        // Seek back into track 0's cached prebuffer window: must hit track 0 and seek upstream to track 0's end.
        cache.inner().advance_tick(1_000);
        cache.seek(16).expect("seek back to 16");
        assert_eq!(cache.active_track_index(), 0);
        assert_eq!(cache.inner().seek_calls.len(), seeks_before_hit + 1);
        assert_eq!(
            *cache.inner().seek_calls.last().unwrap(),
            tk0_end_before_hit
        );

        let mut buf = [0u8; 32];
        let n = cache.read(&mut buf).expect("read from track 0");
        assert_eq!(&buf[..n], &expected[16..16 + n]);

        // Now track 1 has the oldest date; seeking to 30_000 must evict track 1.
        cache.inner().advance_tick(1_000);
        cache.seek(30_000).expect("seek 30k");
        assert_eq!(cache.active_track_index(), 1);
        let mut buf2 = [0u8; 64];
        let n2 = cache.read(&mut buf2).expect("read at 30k");
        assert_eq!(&buf2[..n2], &expected[30_000..30_000 + n2]);
    }

    #[test]
    fn test_unseekable_forward_skip_and_backward_rejection() {
        let expected = pattern_bytes(8192);
        let mut src = MockSource::new(expected.clone());
        src.can_seek = false;
        src.can_fastseek = false;
        let cfg = CacheReadConfig {
            track_count: 1,
            track_size: 1024,
            prebuffer_size: 128,
            read_atonce: 256,
        };

        let mut cache = CacheReadStream::open_with_config(src, cfg).expect("open");
        // Forward seek beyond prebuffer skips without calling source.seek().
        cache.seek(3000).expect("forward skip");
        assert!(cache.inner().seek_calls.is_empty());
        assert_eq!(cache.tell(), 3000);

        let mut buf = [0u8; 64];
        let n = cache.read(&mut buf).expect("read after skip");
        assert_eq!(&buf[..n], &expected[3000..3000 + n]);

        // Backward seek before track.start must fail on unseekable stream.
        let start = cache.active_track().start;
        assert!(start > 0);
        assert!(cache.seek(start - 1).is_err());
    }

    #[test]
    fn test_control_forwarding_and_title_reset() {
        let data = vec![10u8; 512];
        let src = MockSource::new(data);
        let cfg = CacheReadConfig {
            track_count: 2,
            track_size: 512,
            prebuffer_size: 128,
            read_atonce: 256,
        };

        let mut cache = CacheReadStream::open_with_config(src, cfg).expect("open");
        assert_eq!(
            cache.control(StreamQuery::GetSize).expect("get size"),
            StreamControlReply::U64(512)
        );
        cache
            .control(StreamQuery::SetPauseState(true))
            .expect("pause");
        assert!(cache.inner().paused);

        // SetRecordState and unknown queries must be rejected.
        assert!(cache
            .control(StreamQuery::SetRecordState {
                enabled: true,
                dir_path: None,
                ext: None,
            })
            .is_err());
        assert!(cache.control(StreamQuery::Other(999)).is_err());

        // Advance read cursor, then SetTitle resets cache and re-prebuffers updated data.
        let mut tmp = [0u8; 64];
        let _ = cache.read(&mut tmp).expect("read");
        assert_eq!(cache.tell(), 64);

        cache.control(StreamQuery::SetTitle(1)).expect("set title");
        assert_eq!(cache.tell(), 0);
        assert_eq!(cache.active_track().start, 0);
        assert_eq!(cache.active_track().end, 256);

        let mut after = [0u8; 16];
        let n = cache.read(&mut after).expect("read after reset");
        assert_eq!(&after[..n], &vec![11u8; n][..]);
    }
}
